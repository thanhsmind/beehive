// the prompt renderer (contract C4)
//
// Split out of the single 4.9k-line verbs/drivers.rs. Code unchanged; only module placement and item visibility moved.
#![allow(unused_imports)]

use super::*;
use crate::fsutil::{ensure_dir, read_json, write_json_atomic, ReadJson};
use crate::jsjson;
use crate::roots::{resolve_store_root, Roots};
use crate::state::read_config_raw;
use crate::verbs::reservations::{
    finish, js_is_ws, parse_flags, prelude, pseudo_uuid_v4, truthy, FlagV, Flags, Out, Pre, R2,
};
use crate::verbs::{emit_no_root_error, emit_unsupported_root};
use crate::verbs::reservations::{
    release_reservations_for_agent, reserve_path_atomic, Err2, ReserveOutcome,
};
use serde_json::{Map, Number, Value};
use std::collections::HashSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::Instant;

// ═══ prompt renderer (lib/prompt-renderer.mjs — contract C4) ═══════════════
//
// The templates are embedded at BUILD time from the canonical checkout, the
// same way crate::registry embeds the command-manifest payload: both runtimes
// then hash/render identical bytes. loadPrompt's normalization (CRLF -> LF,
// ONE trailing newline stripped) is applied here at load, exactly as Node
// applies it after readFileSync.

pub(crate) const PROMPT_WORKER_CELL: &str = include_str!("../../../../../../bee/prompts/worker-cell.md");

pub(crate) const PROMPT_GATHER: &str = include_str!("../../../../../../bee/prompts/gather.md");

pub(crate) const PROMPT_REVIEWER: &str = include_str!("../../../../../../bee/prompts/reviewer.md");

pub(crate) const PROMPT_ADVISOR: &str = include_str!("../../../../../../bee/prompts/advisor.md");

pub(crate) const AGENT_WORKER: &str = include_str!("../../../../../../bee/agents/bee-worker.md.tmpl");

pub(crate) const AGENT_COMB: &str = include_str!("../../../../../../bee/agents/bee-comb.md.tmpl");

pub(crate) const DESIGN_CELL_PREAMBLE: &str = "Design cell: before you write UI, load the `bee-design` skill and every installed `bee-design-*` pack, and follow its workflow. The design check is `bee design gate`; record it as your proof. It needs Node 20 or newer; without it, it prints `design gate: not run — Node 20 or newer is missing`, the proof reason must carry `design gate not run`, and you never write that it ran. With no `bee-design` skill installed, say the design taste is absent and execute the cell as a plain cell executor.";

pub(crate) const AGENT_FORAGER: &str = include_str!("../../../../../../bee/agents/bee-forager.md.tmpl");

pub(crate) const AGENT_SCOUT: &str = include_str!("../../../../../../bee/agents/bee-scout.md.tmpl");

pub(crate) const AGENT_GUARD: &str = include_str!("../../../../../../bee/agents/bee-guard.md.tmpl");

pub(crate) const AGENT_ELDER: &str = include_str!("../../../../../../bee/agents/bee-elder.md.tmpl");

pub(crate) fn embedded_agent_body(agent_name: &str) -> Option<&'static str> {
    let source = match agent_name {
        "bee-worker" => AGENT_WORKER,
        "bee-comb" => AGENT_COMB,
        "bee-forager" => AGENT_FORAGER,
        "bee-scout" => AGENT_SCOUT,
        "bee-guard" => AGENT_GUARD,
        "bee-elder" => AGENT_ELDER,
        _ => return None,
    };
    let (_front, body) = crate::textutil::split_frontmatter(source);
    Some(body.trim())
}

pub(crate) fn embedded_prompt(name: &str) -> Option<&'static str> {
    match name {
        "worker-cell" => Some(PROMPT_WORKER_CELL),
        "gather" => Some(PROMPT_GATHER),
        "reviewer" => Some(PROMPT_REVIEWER),
        "advisor" => Some(PROMPT_ADVISOR),
        _ => None,
    }
}

/// provenance: prompt-renderer.mjs loadPrompt — CRLF normalized to LF and ONE
/// trailing newline stripped.
pub(crate) fn normalize_template(raw: &str) -> String {
    let lf = raw.replace("\r\n", "\n");
    match lf.strip_suffix('\n') {
        Some(s) => s.to_string(),
        None => lf,
    }
}

thread_local! {
    static LAST_PROMPT_ROOT: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

pub(crate) fn set_last_prompt_root(root: &Path) {
    LAST_PROMPT_ROOT.with(|cell| {
        *cell.borrow_mut() = Some(root.to_path_buf());
    });
}

fn supported_vars_for(name: &str) -> Option<&'static [&'static str]> {
    match name {
        "worker-cell" => Some(&[
            "worker",
            "cell_id",
            "feature",
            "cell_json",
            "owner_words",
            "learned_context",
            "principles",
            "expertise",
            "advisor",
            "prior_rounds",
            "upstream",
            "upstream_after_risks",
            "feature_page",
            "worktree_root",
            "control_root",
            "original_request",
            "native_bookkeeping",
            "herding",
            "native_worktree_check",
            "knowledge_rules",
            "role_build",
            "role_test",
            "execute_contract",
        ]),
        "gather" | "reviewer" => Some(&[
            "brief",
            "expertise",
            "purpose",
            "original_request",
            "seat",
            "review_head",
            "review_guide",
        ]),
        "advisor" => Some(&[
            "brief",
            "expertise",
            "purpose",
            "original_request",
            "seat",
            "learned_context",
            "review_guide",
        ]),
        _ => None,
    }
}

fn can_render_prompt(name: &str, template: &str) -> bool {
    let Some(supported) = supported_vars_for(name) else {
        return false;
    };
    let mut rest = template;
    while let Some(p) = rest.find("{{") {
        let after = &rest[p + 2..];
        let Some(close) = after.find("}}") else {
            return false;
        };
        let raw = &after[..close];
        if raw.starts_with('/') {
            if raw != "/if" {
                return false;
            }
        } else {
            let var = raw.strip_prefix("#if ").unwrap_or(raw);
            if !var.is_empty() && var.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                && !supported.contains(&var) {
                    return false;
                }
        }
        rest = &after[close + 2..];
    }
    let vars_nonempty: Vec<(&str, &str)> = supported.iter().map(|k| (*k, "1")).collect();
    let vars_empty: Vec<(&str, &str)> = supported.iter().map(|k| (*k, "")).collect();
    render(template, &vars_nonempty).is_ok() && render(template, &vars_empty).is_ok()
}

pub(crate) fn load_prompt(name: &str) -> Option<String> {
    if let Some(root) = LAST_PROMPT_ROOT.with(|cell| cell.borrow().clone()) {
        let candidates = [
            root.join("packages").join("bee").join("prompts").join(format!("{name}.md")),
            root.join(".bee").join("bin").join("prompts").join(format!("{name}.md")),
        ];
        for file in candidates {
            if let Ok(bytes) = std::fs::read(&file) {
                let disk = String::from_utf8_lossy(&bytes);
                return Some(normalize_template(&disk));
            }
        }
    }
    if let Some(source_root) = crate::devtools::bee_source_root() {
        let candidates = [
            source_root.join("packages").join("bee").join("prompts").join(format!("{name}.md")),
            source_root.join(".bee").join("bin").join("prompts").join(format!("{name}.md")),
        ];
        for file in candidates {
            if let Ok(bytes) = std::fs::read(&file) {
                let disk = String::from_utf8_lossy(&bytes);
                return Some(normalize_template(&disk));
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        let roots_to_check = match resolve_store_root(&cwd) {
            Roots::Ordinary(r) => vec![r],
            Roots::Unsupported(crate::roots::Unsupported::GrantedWorktree { main_root }) => {
                vec![cwd.clone(), main_root]
            }
            _ => vec![cwd],
        };
        for r in roots_to_check {
            let candidates = [
                r.join("packages").join("bee").join("prompts").join(format!("{name}.md")),
                r.join(".bee").join("bin").join("prompts").join(format!("{name}.md")),
            ];
            for file in candidates {
                if let Ok(bytes) = std::fs::read(&file) {
                    let disk = String::from_utf8_lossy(&bytes);
                    return Some(normalize_template(&disk));
                }
            }
        }
    }
    embedded_prompt(name).map(normalize_template)
}

#[derive(Debug)]
pub(crate) enum PromptSkew {
    Disk(std::path::PathBuf),
}

pub(crate) fn prompt_skew(root: &Path, name: &str) -> Option<PromptSkew> {
    set_last_prompt_root(root);
    let embedded = embedded_prompt(name)?;
    let source_file = root.join("packages").join("bee").join("prompts").join(format!("{name}.md"));
    let vendored_file = root.join(".bee").join("bin").join("prompts").join(format!("{name}.md"));

    let source_bytes = std::fs::read(&source_file).ok();
    let vendored_bytes = std::fs::read(&vendored_file).ok();

    match (source_bytes, vendored_bytes) {
        (None, None) => None,
        (Some(src), Some(vnd)) => {
            let src_text = normalize_template(&String::from_utf8_lossy(&src));
            let vnd_text = normalize_template(&String::from_utf8_lossy(&vnd));
            if src_text != vnd_text {
                return Some(PromptSkew::Disk(source_file));
            }
            if !can_render_prompt(name, &src_text) {
                return Some(PromptSkew::Disk(source_file));
            }
            None
        }
        (Some(src), None) => {
            let src_text = normalize_template(&String::from_utf8_lossy(&src));
            if src_text == normalize_template(embedded) {
                None
            } else {
                Some(PromptSkew::Disk(source_file))
            }
        }
        (None, Some(vnd)) => {
            let vnd_text = normalize_template(&String::from_utf8_lossy(&vnd));
            if vnd_text == normalize_template(embedded) {
                None
            } else {
                Some(PromptSkew::Disk(vendored_file))
            }
        }
    }
}

/// The refusal a skew earns. Skew used to `return None` — "delegate to the
/// Node renderer" — and the dispatcher turned that into its generic
/// "unsupported argument shape" message, which blames the caller's flags for
/// a stale binary. The Node runtime was deleted at R6, so there is nothing to
/// delegate TO: name the file, the cause, and the remedy.
pub(crate) fn prompt_skew_message(cmd: &str, name: &str, skew: &PromptSkew) -> String {
    match skew {
        PromptSkew::Disk(path) => format!(
            "bee {cmd}: prompt skew — {} does not match the `{name}` template compiled into \
             this binary (bee {}), so a worker would be handed a prompt that is not the one on \
             disk. Nothing is dispatched. FIX: re-vendor the binary from this source tree \
             (`cargo build --release --manifest-path packages/bee-rs/Cargo.toml -p bee`, then \
             copy the built `bee` over `.bee/bin/bee`), or restore that file to the bytes this \
             binary was built from.",
            path.display(),
            crate::version::BEE_VERSION
        ),
    }
}

/// provenance: prompt-renderer.mjs render(template, vars) — the whole minimal
/// grammar, byte-faithful:
///   * `\n{{#if NAME}}<inner>\n{{/if}}` blocks are consumed WITH the newline
///     that precedes the opening marker; a truthy var splices `<inner>` in
///     verbatim (substitution still runs over it afterwards), a falsy var
///     leaves zero residue bytes. Non-greedy `[\s\S]*?` == first following
///     `\n{{/if}}`.
///   * a `{{#if ` inside an inner block is a loud refusal (nesting), as is any
///     surviving `{{#if `/`{{/if}}` after the block pass.
///   * `{{NAME}}` placeholders substitute String(vars[NAME]); an
///     undefined/null value is a loud refusal.
///     Names are `[A-Za-z0-9_]+` in both markers.
pub(crate) fn render(template: &str, vars: &[(&str, &str)]) -> Result<String, String> {
    let lookup = |name: &str| -> Option<&str> {
        vars.iter().find(|(k, _)| *k == name).map(|(_, v)| *v)
    };

    // ── pass 1: conditional blocks ────────────────────────────────────────
    let mut out = String::with_capacity(template.len());
    let bytes = template.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        // Match /\n\{\{#if ([A-Za-z0-9_]+)\}\}/ at i.
        let Some(rest) = template.get(i..) else {
            out.push_str(&template[i..]);
            break;
        };
        if !rest.starts_with("\n{{#if ") {
            let ch = template[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
            continue;
        }
        let name_start = i + "\n{{#if ".len();
        let name_end = match template[name_start..].find("}}") {
            Some(p) => name_start + p,
            None => {
                let ch = template[i..].chars().next().unwrap();
                out.push(ch);
                i += ch.len_utf8();
                continue;
            }
        };
        let name = &template[name_start..name_end];
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            let ch = template[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
            continue;
        }
        let inner_start = name_end + 2;
        let Some(close_rel) = template[inner_start..].find("\n{{/if}}") else {
            let ch = template[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
            continue;
        };
        let inner = &template[inner_start..inner_start + close_rel];
        if inner.contains("{{#if ") {
            return Err(format!(
                "prompt-renderer: nested {{{{#if}}}} inside block \"{name}\" — nesting is not supported."
            ));
        }
        // JS truthiness of the substituted var: only a non-empty string here
        // (dispatch-prepare passes joined line lists), undefined -> falsy.
        if lookup(name).map(|v| !v.is_empty()).unwrap_or(false) {
            out.push_str(inner);
        }
        i = inner_start + close_rel + "\n{{/if}}".len();
    }
    if out.contains("{{#if ") || out.contains("{{/if}}") {
        return Err("prompt-renderer: unmatched or malformed {{#if}}/{{/if}} marker in template.".to_string());
    }

    // ── pass 2: {{name}} substitution (a substituted value is never
    //    re-scanned — the scan walks the PRE-substitution text) ────────────
    let mut result = String::with_capacity(out.len());
    let mut i = 0usize;
    while i < out.len() {
        let rest = &out[i..];
        if let Some(after) = rest.strip_prefix("{{")
            && let Some(close) = after.find("}}") {
                let name = &after[..close];
                if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                    match lookup(name) {
                        Some(v) => result.push_str(v),
                        None => {
                            return Err(format!(
                                "prompt-renderer: no value supplied for placeholder {{{{{name}}}}}."
                            ))
                        }
                    }
                    i += 2 + close + 2;
                    continue;
                }
            }
        let ch = rest.chars().next().unwrap();
        result.push(ch);
        i += ch.len_utf8();
    }
    Ok(result)
}
