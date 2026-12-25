// bee dev render-prompt — the prompt template loader/renderer.
//
// There are TWO implementations of this one grammar:
//   * this module (`bee dev render-prompt`), and
//   * packages/bee-rs/crates/bee/src/verbs/drivers.rs — the FIRST one, landed
//     with `bee dispatch prepare`.
//
// HOW THE TWO STAY PINNED. `grammar_corpus_pins_both_ports` runs every case
// through BOTH implementations and asserts they produce the same answer, so a
// divergence between them is caught directly. `drivers.rs::render` and
// `::normalize_template` are `pub(crate)` for exactly this.
//
// Three pins:
//
//   1. `grammar_corpus_pins_both_ports` — the shared semantic corpus, run
//      through this port AND drivers.rs, output compared. This is the pin.
//   2. `c4_embedded_prompts_match_disk` — contract C4 restated: the four
//      templates compiled in here are the checked-out prompts/*.md bytes,
//      via the same include_str! paths drivers.rs uses.
//   3. `real_templates_render_end_to_end` — every real template renders.
//
// CLI shape:
//
//   bee dev render-prompt <name> [--var NAME=VALUE]...
//
// stdout is EXACTLY the rendered bytes, no added trailing newline.

use super::bee_source_root;
use std::process::ExitCode;

// ─── embedded templates (contract C4) ──────────────────────────────────────
// Same four include_str! paths verbs/drivers.rs uses, so both ports hash and
// render identical bytes.

const PROMPT_WORKER_CELL: &str = include_str!("../../../../../bee/prompts/worker-cell.md");
const PROMPT_GATHER: &str = include_str!("../../../../../bee/prompts/gather.md");
const PROMPT_REVIEWER: &str = include_str!("../../../../../bee/prompts/reviewer.md");
const PROMPT_ADVISOR: &str = include_str!("../../../../../bee/prompts/advisor.md");

const PROMPT_NAMES: [&str; 4] = ["advisor", "gather", "reviewer", "worker-cell"];

fn embedded_prompt(name: &str) -> Option<&'static str> {
    match name {
        "worker-cell" => Some(PROMPT_WORKER_CELL),
        "gather" => Some(PROMPT_GATHER),
        "reviewer" => Some(PROMPT_REVIEWER),
        "advisor" => Some(PROMPT_ADVISOR),
        _ => None,
    }
}

// ─── loadPrompt ────────────────────────────────────────────────────────────

/// CRLF normalized to LF and ONE trailing newline stripped.
fn normalize_template(raw: &str) -> String {
    let lf = raw.replace("\r\n", "\n");
    match lf.strip_suffix('\n') {
        Some(s) => s.to_string(),
        None => lf,
    }
}

/// Resolved relative to the source checkout, i.e. `packages/bee/prompts/`.
/// This dev tool only ever runs in the source checkout, so that is the only
/// arm; the vendored `.bee/bin/prompts/` arm belongs to drivers.rs (which
/// serves host repos) and is deliberately absent here.
fn prompts_dir(root: &std::path::Path) -> std::path::PathBuf {
    root.join("packages").join("bee").join("prompts")
}

// ─── render ────────────────────────────────────────────────────────────────

/// Renders `template` against `vars` in two passes.
///
/// Pass 1 is JS `template.replace(/\n\{\{#if ([A-Za-z0-9_]+)\}\}([\s\S]*?)\n\{\{\/if\}\}/g, cb)`:
/// the match consumes the newline BEFORE the opening marker and the whole
/// `\n{{/if}}` line-start after it, so a dropped block leaves zero residue
/// bytes and a kept block splices `inner` (which still begins with its own
/// `\n`) in exactly. `[\s\S]*?` being lazy makes the block end at the FIRST
/// following `\n{{/if}}`. A `{{#if ` inside `inner` is a loud refusal, and so
/// is any `{{#if `/`{{/if}}` surviving the pass.
///
/// Pass 2 is `out.replace(/\{\{([A-Za-z0-9_]+)\}\}/g, cb)` over the
/// POST-block text: a substituted value is never re-scanned, and an
/// absent/null value is a loud refusal. A `{{…}}` whose name leaves
/// `[A-Za-z0-9_]+` is not a placeholder at all and passes through literally.
fn render(template: &str, vars: &[(String, String)]) -> Result<String, String> {
    let lookup = |name: &str| -> Option<&str> {
        vars.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    };

    // ── pass 1: conditional blocks ────────────────────────────────────────
    let mut out = String::with_capacity(template.len());
    let mut i = 0usize;
    while i < template.len() {
        let rest = &template[i..];
        let Some(after_open) = rest.strip_prefix("\n{{#if ") else {
            let ch = rest.chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
            continue;
        };
        // `([A-Za-z0-9_]+)\}\}` — greedy name run that must land on `}}`.
        let matched = after_open.find("}}").and_then(|close| {
            let name = &after_open[..close];
            let valid = !name.is_empty()
                && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
            if !valid {
                return None;
            }
            let inner_start = close + 2;
            let end_rel = after_open[inner_start..].find("\n{{/if}}")?;
            Some((name, &after_open[inner_start..inner_start + end_rel], inner_start + end_rel))
        });
        let Some((name, inner, end_rel)) = matched else {
            let ch = rest.chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
            continue;
        };
        if inner.contains("{{#if ") {
            return Err(format!(
                "prompt-renderer: nested {{{{#if}}}} inside block \"{name}\" — nesting is not supported."
            ));
        }
        // JS truthiness of a string var: only a non-empty string is truthy;
        // an absent var is `undefined`, i.e. falsy.
        if lookup(name).map(|v| !v.is_empty()).unwrap_or(false) {
            out.push_str(inner);
        }
        i += "\n{{#if ".len() + end_rel + "\n{{/if}}".len();
    }
    if out.contains("{{#if ") || out.contains("{{/if}}") {
        return Err(
            "prompt-renderer: unmatched or malformed {{#if}}/{{/if}} marker in template.".to_string(),
        );
    }

    // ── pass 2: {{name}} substitution ─────────────────────────────────────
    let mut result = String::with_capacity(out.len());
    let mut i = 0usize;
    while i < out.len() {
        let rest = &out[i..];
        let hit = rest.strip_prefix("{{").and_then(|after| {
            let close = after.find("}}")?;
            let name = &after[..close];
            let valid = !name.is_empty()
                && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
            if valid { Some((name, close)) } else { None }
        });
        match hit {
            Some((name, close)) => {
                match lookup(name) {
                    Some(v) => result.push_str(v),
                    None => {
                        return Err(format!(
                            "prompt-renderer: no value supplied for placeholder {{{{{name}}}}}."
                        ))
                    }
                }
                i += 2 + close + 2;
            }
            None => {
                let ch = rest.chars().next().unwrap();
                result.push(ch);
                i += ch.len_utf8();
            }
        }
    }
    Ok(result)
}

// ─── CLI ───────────────────────────────────────────────────────────────────

fn usage() -> ExitCode {
    eprintln!(
        "usage: bee dev render-prompt <{}> [--var NAME=VALUE]...",
        PROMPT_NAMES.join("|")
    );
    ExitCode::FAILURE
}

pub(super) fn run(args: &[&str]) -> Option<ExitCode> {
    let root = bee_source_root()?;

    let mut name: Option<&str> = None;
    let mut vars: Vec<(String, String)> = Vec::new();
    let mut i = 0usize;
    while i < args.len() {
        match args[i] {
            "--var" => {
                let Some(pair) = args.get(i + 1) else { return Some(usage()) };
                let Some((k, v)) = pair.split_once('=') else { return Some(usage()) };
                vars.push((k.to_string(), v.to_string()));
                i += 2;
            }
            other if other.starts_with("--") => return Some(usage()),
            other if name.is_none() => {
                name = Some(other);
                i += 1;
            }
            _ => return Some(usage()),
        }
    }
    let Some(name) = name else { return Some(usage()) };
    if embedded_prompt(name).is_none() {
        eprintln!("bee dev render-prompt: unknown prompt \"{name}\" (known: {})", PROMPT_NAMES.join(", "));
        return Some(ExitCode::FAILURE);
    }

    // loadPrompt reads from DISK; the embedded copy is the C4 pin, not the
    // source of truth for this tool. A checkout whose template drifted from
    // the binary renders what the checkout says — and the C4 test is what
    // makes that drift loud.
    let file = prompts_dir(&root).join(format!("{name}.md"));
    let raw = match std::fs::read(&file) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("bee dev render-prompt: cannot read {}: {e}", file.display());
            return Some(ExitCode::FAILURE);
        }
    };
    let template = normalize_template(&String::from_utf8_lossy(&raw));

    match render(&template, &vars) {
        Ok(text) => {
            use std::io::Write;
            let mut stdout = std::io::stdout();
            let _ = stdout.write_all(text.as_bytes());
            let _ = stdout.flush();
            Some(ExitCode::SUCCESS)
        }
        Err(message) => {
            eprintln!("bee dev render-prompt: {message}");
            Some(ExitCode::FAILURE)
        }
    }
}
