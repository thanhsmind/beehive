// the pure guards.mjs ports and the command tokenizer
//
// Split out of the single 5.9k-line hooks/write_guard.rs. Code unchanged; only module placement and item visibility moved.
#![allow(unused_imports)]

use super::*;
use crate::config_layers::{global_config_dir, merge_layers, Layer, LayerSet};
use crate::hooks::adapter::{append_hook_log, now_iso, read_hook_context, HookContext};
use crate::hooks::Outcome;
use crate::jsjson;
use crate::state::hook_enabled;
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

// ─── guards.mjs pure ports ─────────────────────────────────────────────────

/// provenance: guards.mjs normalizeRel.
pub(crate) fn normalize_rel(rel: &str) -> String {
    let s = rel.replace('\\', "/");
    if s.starts_with("./") {
        s[1..].trim_start_matches('/').to_string()
    } else {
        s
    }
}

/// trun-5: the gated-phase boundary's allow-list — consumed ONLY at
/// `checks.rs`'s `is_gated_phase` branch (phase `exploring`/`planning`,
/// execution not yet approved). Drops the blanket `docs/` that let a
/// docs-lane session write anywhere under `docs/` before approval; keeps
/// exactly what bee itself must write before Gate 2 clears — its own brief
/// and plan (`docs/history/<feature>/`), `.bee/`, `plans/`, `AGENTS.md`.
pub(crate) const GATE_ALLOWED_PREFIXES_GATED: [&str; 4] =
    [".bee/", "docs/history/", "plans/", "AGENTS.md"];

/// trun-5: the intake-gate allow-list — consumed at `checks.rs`'s
/// terminal-phase (idle/compounding-complete) idle gate, at the git-bookkeeping
/// arm of `evaluate_git_invocation` (also terminal-phase only), and at
/// `hook_local.rs`'s `worktree_first_exempt_rel`. Unchanged from the
/// pre-split behavior: a docs-lane session outside a gated phase still writes
/// freely under blanket `docs/`.
pub(crate) const GATE_ALLOWED_PREFIXES_INTAKE: [&str; 4] =
    [".bee/", "docs/", "plans/", "AGENTS.md"];

pub(crate) const SKILL_PROJECTION_PREFIXES: [&str; 3] =
    [".claude/skills/", ".agents/skills/", ".opencode/skills/"];

pub(crate) fn skill_projection_path(rel: &str) -> bool {
    under_prefix_list(rel, &SKILL_PROJECTION_PREFIXES)
}

fn under_prefix_list(rel: &str, prefixes: &[&str]) -> bool {
    let normalized = normalize_rel(rel);
    prefixes.iter().any(|prefix| {
        if let Some(bare) = prefix.strip_suffix('/') {
            normalized == bare || normalized.starts_with(prefix)
        } else {
            normalized == *prefix
        }
    })
}

/// provenance: guards.mjs underAllowedPrefix, split for the gated-phase list (trun-5).
pub(crate) fn under_allowed_prefix_gated(rel: &str) -> bool {
    under_prefix_list(rel, &GATE_ALLOWED_PREFIXES_GATED)
}

/// provenance: guards.mjs underAllowedPrefix, split for the intake list (trun-5).
pub(crate) fn under_allowed_prefix_intake(rel: &str) -> bool {
    under_prefix_list(rel, &GATE_ALLOWED_PREFIXES_INTAKE)
}

/// provenance: guards.mjs DIRECT_EDIT_DENY. E2 (guard-hardening) extends the
/// set to the cells/lanes stores and the onboarding marker.
pub(crate) fn direct_edit_message(normalized: &str, verb: &str) -> String {
    format!(
        "bee direct-edit guard: \"{}\" is CLI-owned — direct edits are blocked in every phase. \
Hand-edited state files reintroduce schema drift (the exact class the CLI validates away). \
FIX: use {} instead of editing this file directly.",
        normalized, verb
    )
}

pub(crate) fn store_write_verb(normalized: &str) -> Option<&'static str> {
    if normalized.starts_with(".bee/lanes/") && normalized.ends_with(".json") {
        return Some("bee state start-feature --as-lane / bee state set --lane");
    }
    if normalized == ".bee/audit.jsonl" {
        return Some("the bee verb that records the event (bee gate, bee uat, bee verdict ...): audit rows are appended by the CLI only, never by hand");
    }
    if normalized.starts_with(".bee/runtime/workflows/") {
        return Some("bee gate / bee state / bee workflow verbs: workflow records change through the CLI only, never by hand");
    }
    None
}

pub(crate) fn direct_edit_verb(normalized: &str) -> Option<&'static str> {
    // E2: whole CLI-owned stores — any .json under the prefix is owned.
    let prefix_json =
        |prefix: &str| normalized.starts_with(prefix) && normalized.ends_with(".json");
    if prefix_json(".bee/cells/") {
        return Some("bee cells add/finish");
    }
    if let Some(verb) = store_write_verb(normalized) {
        return Some(verb);
    }
    match normalized {
        ".bee/state.json" => Some("bee state set --owner <selected pre-mutation phase>, or the dedicated state gate/worker/scribing-run verb"),
        ".bee/backlog.jsonl" => Some("bee backlog add"),
        "docs/backlog.md" => Some("bee backlog pbi add / bee backlog pbi status / bee backlog pbi amend to change data, or bee backlog render --write to regenerate the view"),
        ".bee/runtime/cross-worktree-holds.json" => Some("bee reservations reserve/release (holds are mirrored into the ledger automatically)"),
        ".bee/runtime/worktree-grants.json" => Some("bee worktree register / unregister"),
        ".bee/companion-session.json" => Some("bee worktree new --with-companion (started/ended automatically by the companion lifecycle)"),
        ".bee/onboarding.json" => Some("bee onboard"),
        _ => None,
    }
}

pub(crate) fn stage_only_target(rel: &str) -> bool {
    let normalized = normalize_rel(rel);
    direct_edit_verb(&normalized).is_some()
        || project_config_layer(&normalized) == Some(Layer::Tracked)
        || project_config_layer(&normalized) == Some(Layer::Team)
        || plan_freeze_feature(&normalized).is_some()
}

pub(crate) fn git_content_pathspecs(verb: &str, rest: &[String]) -> Vec<String> {
    let positionals = |tokens: &[String]| -> Vec<String> {
        tokens
            .iter()
            .filter(|t| !t.starts_with('-') && !is_separator(t))
            .cloned()
            .collect()
    };
    let positional = positionals(rest);
    match rest.iter().position(|t| t == "--") {
        Some(idx) => positionals(&rest[idx + 1..]),
        None if verb == "restore" => positional,
        None if positional.len() >= 2 => positional[1..].to_vec(),
        None => positional.into_iter().filter(|p| stage_only_target(p)).collect(),
    }
}

/// provenance: guards.mjs HISTORY_CODE_EXTENSIONS — also the "is this a code
/// file" test for the credentials-prefix secret arm and the scratch
/// verdict-/probe-/digest- prefix rule, both of which must not fire on a
/// real source file that merely starts with a matching word.
pub(crate) const CODE_FILE_EXTENSIONS: [&str; 22] = [
    ".sh", ".bash", ".zsh", ".fish", ".ps1", ".bat", ".cmd", ".mjs", ".cjs", ".js", ".jsx", ".ts",
    ".tsx", ".py", ".rb", ".go", ".rs", ".java", ".php", ".pl", ".lua", ".r",
];

/// provenance: guards.mjs docsHistoryCodeDeny.
pub(crate) fn docs_history_code_deny(normalized: &str) -> Option<String> {
    if !normalized.starts_with("docs/history/") {
        return None;
    }
    let dot = normalized.rfind('.')?;
    let ext = normalized[dot..].to_lowercase();
    if CODE_FILE_EXTENSIONS.contains(&ext.as_str()) {
        Some(ext)
    } else {
        None
    }
}

/// provenance: guards.mjs SCRATCH_* / scratchShapeDeny.
pub(crate) fn scratch_shape_deny(normalized: &str) -> Option<String> {
    let under_any = |prefixes: &[&str]| {
        prefixes.iter().any(|p| normalized == &p[..p.len() - 1] || normalized.starts_with(p))
    };
    if under_any(&[".bee/tmp/", ".bee/spikes/", ".bee/logs/", ".bee/workers/", ".bee/mailbox/"]) {
        return None;
    }
    if normalized == ".bee/decisions.jsonl" {
        return None;
    }
    if under_any(&[
        "docs/", ".bee/cells/", ".claude-plugin/skills/", ".codex-plugin/skills/",
        ".claude/skills/", ".agents/skills/",
    ]) {
        return None;
    }
    let basename = &normalized[normalized.rfind('/').map(|i| i + 1).unwrap_or(0)..];
    let lower = basename.to_lowercase();
    // SCRATCH_DOTFILE_RE: ^\.[^/]*(?:debug|stress|scratch)[^/]*$ (i)
    if lower.starts_with('.')
        && (lower.contains("debug") || lower.contains("stress") || lower.contains("scratch"))
    {
        return Some("a dotfile named like a debug/stress/scratch script".to_string());
    }
    // SCRATCH_PREFIX_RE: ^(?:verdict|probe|digest)- (i), exempted when the
    // extension marks it a real source file rather than a scratch payload.
    if lower.starts_with("verdict-") || lower.starts_with("probe-") || lower.starts_with("digest-") {
        let is_code_file = lower
            .rfind('.')
            .map(|dot| CODE_FILE_EXTENSIONS.contains(&&lower[dot..]))
            .unwrap_or(false);
        if !is_code_file {
            return Some("a verdict-/probe-/digest- style scratch payload".to_string());
        }
    }
    // SCRATCH_EXT_RE: \.(tmp|log|bak)$ (i), exempted in test/fixture dirs.
    let ext_hit = [".tmp", ".log", ".bak"].iter().any(|e| lower.ends_with(e));
    if ext_hit && !in_test_fixture_dir(normalized) {
        let dot = basename.rfind('.').unwrap();
        return Some(format!("a {} scratch file", &basename[dot..]));
    }
    None
}

/// provenance: guards.mjs TEST_FIXTURE_DIR_RE — (^|/)(test|tests|__tests__|
/// fixtures|__fixtures__|testdata|examples)(/|$) case-insensitive.
pub(crate) fn in_test_fixture_dir(normalized: &str) -> bool {
    const NAMES: [&str; 7] = ["test", "tests", "__tests__", "fixtures", "__fixtures__", "testdata", "examples"];
    let lower = normalized.to_lowercase();
    let segments: Vec<&str> = lower.split('/').collect();
    segments.iter().any(|s| NAMES.contains(s))
}

/// provenance: guards.mjs SECRET_PATTERNS + checkRead privacy half.
pub(crate) fn is_secret_path(normalized: &str) -> bool {
    let lower = normalized.to_lowercase();
    let base = &lower[lower.rfind(['/', '\\']).map(|i| i + 1).unwrap_or(0)..];
    // /(^|[\\/])\.env(\.[A-Za-z0-9._-]+)?$/i
    if base == ".env" {
        return true;
    }
    if let Some(rest) = base.strip_prefix(".env.")
        && !rest.is_empty()
            && rest.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
        {
            return true;
        }
    if lower.ends_with(".pem") || lower.ends_with(".key") || lower.ends_with(".p12") {
        return true;
    }
    if base.starts_with("id_rsa") {
        return true;
    }
    // "credentials*" is secret unless the extension marks it a real source
    // file (src/credentials.rs, credentials_test.go, credentials.py, ...).
    if base.starts_with("credentials") {
        let is_code_file = base
            .rfind('.')
            .map(|dot| CODE_FILE_EXTENSIONS.contains(&&base[dot..]))
            .unwrap_or(false);
        if !is_code_file {
            return true;
        }
    }
    // /(^|[\\/])secrets\.[^\\/]+$/i
    if let Some(rest) = base.strip_prefix("secrets.")
        && !rest.is_empty() {
            return true;
        }
    false
}

pub(crate) const SCOUT_DIRS: [&str; 8] = [
    "node_modules/", "dist/", "build/", ".git/objects", "vendor/", "coverage/", ".next/",
    "__pycache__/",
];

pub(crate) enum ReadVerdict {
    Allow,
    Deny { reason: String, marker: Option<String> },
}

/// provenance: guards.mjs checkRead.
pub(crate) fn check_read(rel: &str) -> ReadVerdict {
    let normalized = normalize_rel(rel);
    if is_secret_path(&normalized) {
        let question = format!(
            "\"{}\" looks like a secret/credential file. Ask the user before reading it.",
            normalized
        );
        let mut obj = Map::new();
        obj.insert("file".into(), Value::String(normalized.clone()));
        obj.insert("question".into(), Value::String(question.clone()));
        let marker = format!("@@BEE_PRIVACY@@{}@@END@@", jsjson::stringify(&Value::Object(obj)));
        return ReadVerdict::Deny {
            reason: format!("bee privacy guard: {}", question),
            marker: Some(marker),
        };
    }
    if let Some(hit) = SCOUT_DIRS
        .iter()
        .find(|dir| normalized.starts_with(*dir) || normalized.contains(&format!("/{}", dir)))
    {
        return ReadVerdict::Deny {
            reason: format!(
                "bee scout guard: \"{}\" is inside \"{}\" — generated/vendored content. Read the source or lockfile instead.",
                normalized, hit
            ),
            marker: None,
        };
    }
    ReadVerdict::Allow
}

// ─── tokenizer (provenance: hooks/tokenize-command.mjs == guards.mjs
// tokenize — byte-identical algorithm, hand-synced there, single port here) ──

pub(crate) fn tokenize(command: &str) -> Vec<String> {
    tokenize_for(command, false)
}

fn backslash_escapes(literal: bool, next: char) -> bool {
    !literal || next.is_whitespace() || next == '"' || next == '\''
}

pub(crate) fn tokenize_for(command: &str, literal: bool) -> Vec<String> {
    let chars: Vec<char> = command.chars().collect();
    let mut tokens: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut has_current = false;
    let mut i = 0usize;
    macro_rules! flush {
        () => {
            if has_current {
                tokens.push(std::mem::take(&mut current));
                #[allow(unused_assignments)]
                {
                    has_current = false;
                }
            }
        };
    }
    while i < chars.len() {
        let ch = chars[i];
        if ch == ' ' || ch == '\t' || ch == '\n' || ch == '\r' {
            flush!();
            i += 1;
            continue;
        }
        if ch == '\\' && i + 1 < chars.len() {
            if backslash_escapes(literal, chars[i + 1]) {
                current.push(chars[i + 1]);
                i += 2;
            } else {
                current.push(ch);
                i += 1;
            }
            has_current = true;
            continue;
        }
        if ch == '"' || ch == '\'' {
            let close = chars[i + 1..].iter().position(|&c| c == ch).map(|p| p + i + 1);
            let end = close.unwrap_or(chars.len());
            for &c in &chars[i + 1..end] {
                current.push(c);
            }
            has_current = true;
            i = end + 1;
            continue;
        }
        if (ch == '&' && chars.get(i + 1) == Some(&'&')) || (ch == '|' && chars.get(i + 1) == Some(&'|')) {
            flush!();
            tokens.push(format!("{}{}", ch, ch));
            i += 2;
            continue;
        }
        if ch == '|' && current.ends_with('>') && !current.ends_with(">>") {
            current.push(ch);
            i += 1;
            continue;
        }
        if ch == ';' || ch == '&' || ch == '|' {
            flush!();
            tokens.push(ch.to_string());
            i += 1;
            continue;
        }
        current.push(ch);
        has_current = true;
        i += 1;
    }
    flush!();
    tokens
}

pub(crate) fn is_separator(t: &str) -> bool {
    matches!(t, "&&" | "||" | ";" | "|" | "&")
}

// ─── deep tokenizer: sees through sh/bash/dash/zsh/ksh -c and eval wrappers ─
//
// `tokenize` folds a quoted span into one token and stops there — it never
// learns that `sh -c '<payload>'` or `eval '<payload>'` hands that payload to
// the shell to execute. `tokenize_deep` re-tokenizes and splices in every
// wrapper payload it finds, so every consumer that reasons over the token
// list (git classification, bash target extraction, the node inline-eval
// detector) sees the commands a wrapper hides.
//
// A wrapper is either a token whose BASENAME equals sh/bash/dash/zsh/ksh
// immediately followed by `-c` and one payload token, or the token `eval`
// followed by its arguments up to the next separator (joined the way a real
// shell joins eval's argv before re-parsing it). The payload is tokenized
// and spliced in fenced by `;` on both sides, so a wrapper can never merge
// two separator-delimited segments into one — `a && sh -c 'b; c' && d`
// still keeps `a` and `d` as their own segments.
//
// Recursion is bounded: a wrapper is only unwrapped `WRAPPER_MAX_DEPTH`
// levels deep. A wrapper nested past the bound is left as an unexpanded,
// still-quoted token and `truncated` is set — every consumer treats that as
// an undecidable payload and fails open (delegates) rather than silently
// allowing a command it could not fully see through.

pub(crate) const WRAPPER_MAX_DEPTH: usize = 4;

const WRAPPER_SHELL_NAMES: [&str; 5] = ["sh", "bash", "dash", "zsh", "ksh"];

fn wrapper_basename(token: &str) -> String {
    let normalized = token.replace('\\', "/");
    normalized.rsplit('/').next().unwrap_or("").to_string()
}

fn is_wrapper_shell_name(basename: &str) -> bool {
    WRAPPER_SHELL_NAMES.contains(&basename)
}

/// True when `tokens` (a single separator-delimited segment or a whole
/// token list — separators inside are simply skipped) starts a wrapper shape
/// this module recognizes. Used only to decide whether hitting the depth
/// bound left something genuinely undecided.
fn contains_wrapper_shape(tokens: &[String]) -> bool {
    let mut i = 0usize;
    while i < tokens.len() {
        let token = &tokens[i];
        if is_separator(token) {
            i += 1;
            continue;
        }
        let base = wrapper_basename(token);
        if is_wrapper_shell_name(&base)
            && tokens.get(i + 1).map(String::as_str) == Some("-c")
            && tokens.get(i + 2).is_some()
        {
            return true;
        }
        if token == "eval" && tokens.get(i + 1).is_some() && !is_separator(&tokens[i + 1]) {
            return true;
        }
        i += 1;
    }
    false
}

pub(crate) struct DeepTokens {
    pub(crate) tokens: Vec<String>,
    /// True when a wrapper nested past `WRAPPER_MAX_DEPTH` was left
    /// unexpanded — the token list may hide a command no consumer can see.
    pub(crate) truncated: bool,
}

/// `tokenize`, then expand every `sh`/`bash`/`dash`/`zsh`/`ksh -c` and `eval`
/// wrapper payload in place and re-scan, bounded at `WRAPPER_MAX_DEPTH`.
pub(crate) fn tokenize_deep(command: &str) -> DeepTokens {
    tokenize_deep_for(command, false)
}

fn tokenize_deep_for(command: &str, literal: bool) -> DeepTokens {
    let mut truncated = false;
    let tokens = expand_wrappers(tokenize_for(command, literal), 0, &mut truncated, literal);
    DeepTokens { tokens, truncated }
}

fn expand_wrappers(tokens: Vec<String>, depth: usize, truncated: &mut bool, literal: bool) -> Vec<String> {
    if depth >= WRAPPER_MAX_DEPTH {
        if contains_wrapper_shape(&tokens) {
            *truncated = true;
        }
        return tokens;
    }
    let mut out: Vec<String> = Vec::with_capacity(tokens.len());
    let mut i = 0usize;
    while i < tokens.len() {
        let token = &tokens[i];
        if is_separator(token) {
            out.push(token.clone());
            i += 1;
            continue;
        }
        let base = wrapper_basename(token);
        if is_wrapper_shell_name(&base) && tokens.get(i + 1).map(String::as_str) == Some("-c")
            && let Some(payload) = tokens.get(i + 2) {
                let inner = expand_wrappers(tokenize_for(payload, literal), depth + 1, truncated, literal);
                out.push(";".to_string());
                out.extend(inner);
                out.push(";".to_string());
                i += 3;
                continue;
            }
        if token == "eval" {
            let mut j = i + 1;
            while j < tokens.len() && !is_separator(&tokens[j]) {
                j += 1;
            }
            if j > i + 1 {
                let payload = tokens[i + 1..j].join(" ");
                let inner = expand_wrappers(tokenize_for(&payload, literal), depth + 1, truncated, literal);
                out.push(";".to_string());
                out.extend(inner);
                out.push(";".to_string());
                i = j;
                continue;
            }
        }
        out.push(token.clone());
        i += 1;
    }
    out
}

// ─── heredoc fencing ─────────────────────────────────────────────────────
//
// `tokenize` has no notion of a heredoc: `<<EOF ... EOF` hands the shell a
// multi-line BODY that is not command syntax at all — it is data the target
// command reads on stdin. Without fencing, a body word lands on the same
// tee/mv/cp/redirect branches that classify real command arguments, and the
// guard denies real work naming a word that only ever appeared as heredoc
// CONTENT (e.g. the bare word "it" inside a `git commit -F - <<'EOF'` body).
//
// `fence_heredocs` runs before tokenization and removes every heredoc body
// (through its terminator line) from the text, leaving every token outside
// a body — including a real redirect that sits next to the operator, as in
// `cat > out.txt <<EOF` — byte-identical to what `tokenize` would have seen
// without this pass. `<<<` (here-string) is a single token already inert
// for target extraction and is left untouched; only `<<` and `<<-` are
// heredoc operators.
pub(crate) fn fence_heredocs(command: &str) -> String {
    let chars: Vec<char> = command.chars().collect();
    let n = chars.len();
    let mut out = String::with_capacity(command.len());
    let mut i = 0usize;
    // Pending heredoc terminators for the current line, in operator order —
    // bash queues bodies after the newline in the order the operators
    // appeared on the command line.
    let mut pending: Vec<(String, bool)> = Vec::new();

    while i < n {
        let ch = chars[i];
        if ch == '"' || ch == '\'' {
            let close = chars[i + 1..].iter().position(|&c| c == ch).map(|p| p + i + 1);
            let end = close.map(|e| e + 1).unwrap_or(n);
            out.extend(&chars[i..end]);
            i = end;
            continue;
        }
        if ch == '\\' && i + 1 < n {
            out.push(ch);
            out.push(chars[i + 1]);
            i += 2;
            continue;
        }
        if ch == '<' {
            // Count the run of consecutive `<` so a here-string (`<<<`, or
            // longer) is consumed whole rather than re-scanned two chars at
            // a time — otherwise the trailing pair of a 3-`<` run would be
            // mistaken for a fresh `<<` heredoc operator.
            let mut run_end = i;
            while run_end < n && chars[run_end] == '<' {
                run_end += 1;
            }
            let run_len = run_end - i;
            if run_len != 2 {
                out.extend(&chars[i..run_end]);
                i = run_end;
                continue;
            }
            let op_start = i;
            let mut j = i + 2;
            let strip_tabs = chars.get(j) == Some(&'-');
            if strip_tabs {
                j += 1;
            }
            while j < n && (chars[j] == ' ' || chars[j] == '\t') {
                j += 1;
            }
            let mut term = String::new();
            let mut has_term = false;
            if j < n && (chars[j] == '\'' || chars[j] == '"') {
                let q = chars[j];
                let close = chars[j + 1..].iter().position(|&c| c == q).map(|p| p + j + 1);
                let end = close.unwrap_or(n);
                term = chars[j + 1..end.min(n)].iter().collect();
                j = if end < n { end + 1 } else { n };
                has_term = true;
            } else {
                let start = j;
                while j < n && !chars[j].is_whitespace() && !matches!(chars[j], ';' | '&' | '|') {
                    j += 1;
                }
                if j > start {
                    term = chars[start..j].iter().collect();
                    has_term = true;
                }
            }
            // The operator and its terminator word ride through unchanged —
            // `<<` itself is already inert for redirect matching, so leaving
            // it in the token stream cannot create a spurious target.
            out.extend(&chars[op_start..j]);
            i = j;
            if has_term {
                pending.push((term, strip_tabs));
            }
            continue;
        }
        if ch == '\n' {
            out.push('\n');
            i += 1;
            if !pending.is_empty() {
                let ops = std::mem::take(&mut pending);
                for (term, strip_tabs) in ops {
                    loop {
                        if i >= n {
                            // Unterminated heredoc: fail safe — nothing left
                            // to consume, nothing left to extract from.
                            break;
                        }
                        let line_start = i;
                        let mut k = i;
                        while k < n && chars[k] != '\n' {
                            k += 1;
                        }
                        let line: String = chars[line_start..k].iter().collect();
                        let compare: &str =
                            if strip_tabs { line.trim_start_matches('\t') } else { &line };
                        let is_term_line = compare == term;
                        let ran_out = k >= n;
                        i = if ran_out { k } else { k + 1 };
                        if is_term_line || ran_out {
                            break;
                        }
                    }
                }
            }
            continue;
        }
        out.push(ch);
        i += 1;
    }
    out
}

pub(crate) struct HeredocWrite {
    pub(crate) target: String,
    pub(crate) append: bool,
    pub(crate) body: String,
}

pub(crate) fn heredoc_writes(command: &str) -> Vec<HeredocWrite> {
    let chars: Vec<char> = command.chars().collect();
    let n = chars.len();
    let mut out: Vec<HeredocWrite> = Vec::new();
    let mut redirects: Vec<(usize, String, bool)> = Vec::new();
    let mut pending: Vec<(String, bool, usize)> = Vec::new();
    let mut segment: usize = 0;
    let mut i = 0usize;

    while i < n {
        let ch = chars[i];
        if ch == '"' || ch == '\'' {
            let close = chars[i + 1..].iter().position(|&c| c == ch).map(|p| p + i + 1);
            i = close.map(|e| e + 1).unwrap_or(n);
            continue;
        }
        if ch == '\\' && i + 1 < n {
            i += 2;
            continue;
        }
        if matches!(ch, ';' | '&' | '|') {
            segment += 1;
            i += 1;
            continue;
        }
        if ch == '>' {
            let mut j = i;
            while j < n && chars[j] == '>' {
                j += 1;
            }
            let append = j - i > 1;
            while j < n && (chars[j] == ' ' || chars[j] == '\t') {
                j += 1;
            }
            let start = j;
            while j < n
                && !chars[j].is_whitespace()
                && !matches!(chars[j], ';' | '&' | '|' | '<' | '>')
            {
                j += 1;
            }
            if j > start {
                let word: String = chars[start..j].iter().collect();
                redirects.push((segment, word.trim_matches(['"', '\'']).to_string(), append));
            }
            i = j;
            continue;
        }
        if ch == '<' {
            let mut run_end = i;
            while run_end < n && chars[run_end] == '<' {
                run_end += 1;
            }
            if run_end - i != 2 {
                i = run_end;
                continue;
            }
            let mut j = i + 2;
            let strip_tabs = chars.get(j) == Some(&'-');
            if strip_tabs {
                j += 1;
            }
            while j < n && (chars[j] == ' ' || chars[j] == '\t') {
                j += 1;
            }
            let mut term = String::new();
            let mut has_term = false;
            if j < n && (chars[j] == '\'' || chars[j] == '"') {
                let q = chars[j];
                let close = chars[j + 1..].iter().position(|&c| c == q).map(|p| p + j + 1);
                let end = close.unwrap_or(n);
                term = chars[j + 1..end.min(n)].iter().collect();
                j = if end < n { end + 1 } else { n };
                has_term = true;
            } else {
                let start = j;
                while j < n && !chars[j].is_whitespace() && !matches!(chars[j], ';' | '&' | '|') {
                    j += 1;
                }
                if j > start {
                    term = chars[start..j].iter().collect();
                    has_term = true;
                }
            }
            i = j;
            if has_term {
                pending.push((term, strip_tabs, segment));
            }
            continue;
        }
        if ch == '\n' {
            i += 1;
            for (term, strip_tabs, seg) in std::mem::take(&mut pending) {
                let mut body = String::new();
                while i < n {
                    let line_start = i;
                    let mut k = i;
                    while k < n && chars[k] != '\n' {
                        k += 1;
                    }
                    let line: String = chars[line_start..k].iter().collect();
                    let compare: &str =
                        if strip_tabs { line.trim_start_matches('\t') } else { &line };
                    let is_term_line = compare == term;
                    let ran_out = k >= n;
                    i = if ran_out { k } else { k + 1 };
                    if is_term_line {
                        break;
                    }
                    body.push_str(compare);
                    body.push('\n');
                    if ran_out {
                        break;
                    }
                }
                if let Some((_, target, append)) = redirects.iter().rev().find(|(s, _, _)| *s == seg)
                {
                    out.push(HeredocWrite {
                        target: target.clone(),
                        append: *append,
                        body,
                    });
                }
            }
            segment += 1;
            continue;
        }
        i += 1;
    }
    out
}

// ─── bash target extraction (provenance: guards.mjs extractBashTargets) ────

pub(crate) struct BashTargets {
    pub(crate) paths: Vec<String>,
    pub(crate) broad_write: bool,
    /// D4: parallel to `paths` (same index, same length) — true when this
    /// target was extracted after a `cd` was seen earlier in the command.
    /// This extractor has no way to know where `cd` actually leaves the
    /// shell (a relative argument, a variable, `-` for OLDPWD are all
    /// invisible to it), so ANY write-verb target appearing anywhere after
    /// a `cd` token is conservatively marked opaque — fail-closed, never
    /// fail-open, and a target before the `cd` is left exactly as before.
    pub(crate) cd_opaque: Vec<bool>,
}

pub(crate) fn is_flag(t: &str) -> bool {
    t.starts_with('-')
}

/// provenance: guards.mjs isBroad + BROAD_TARGETS.
pub(crate) fn is_broad(target: &str) -> bool {
    const BROAD: [&str; 7] = [".", "..", "/", "~", "*", "./*", "/*"];
    let normalized = normalize_rel(target);
    BROAD.contains(&target)
        || BROAD.contains(&normalized.as_str())
        || normalized.ends_with("/*")
        || normalized.ends_with("/.")
        || normalized == "*"
}

/// provenance: guards.mjs hasGitShortFlag.
pub(crate) fn has_git_short_flag(tokens: &[String], letter: char) -> bool {
    tokens.iter().any(|t| {
        t.len() >= 2
            && t.starts_with('-')
            && !t[1..].is_empty()
            && t[1..].chars().all(|c| c.is_ascii_alphabetic())
            && t[1..].contains(letter)
    })
}

fn is_head_prefix(tokens: &[String], i: usize) -> bool {
    let token = tokens[i].as_str();
    if matches!(
        token,
        "then" | "do" | "else" | "elif" | "if" | "while" | "until" | "!" | "{" | "time" | "nohup"
            | "exec" | "command"
    ) {
        return true;
    }
    if let Some((name, _)) = token.split_once('=') {
        return !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    }
    if is_head_wrapper(token) {
        return true;
    }
    let Some(prev) = i.checked_sub(1).map(|p| tokens[p].as_str()) else {
        return false;
    };
    if token.starts_with('-') {
        return is_head_wrapper(prev) || prev.starts_with('-');
    }
    matches!(prev, "-u" | "-g" | "-h" | "-p" | "-C" | "-r" | "-t" | "-U" | "-S")
}

fn is_head_wrapper(token: &str) -> bool {
    matches!(token.rsplit('/').next().unwrap_or(""), "env" | "sudo")
}

const INTERPRETER_HEADS: [&str; 10] =
    ["node", "nodejs", "ruby", "perl", "php", "deno", "bun", "lua", "awk", "gawk"];

const INTERPRETER_WRITE_MARKERS: [&str; 22] = [
    ",'a", ",'w", ", 'a", ", 'w", ",\"a", ",\"w", ", \"a", ", \"w", ",'r+", ", 'r+", "mode=",
    "write", "append", "rename", "replace", "unlink", "remove", "copy", "move", "truncate", "dump",
    ">",
];

const STORE_NAME_HITS: [(&str, &str); 3] = [
    ("audit.jsonl", ".bee/audit.jsonl"),
    ("runtime/workflows", ".bee/runtime/workflows/state.json"),
    (".bee/lanes/", ".bee/lanes/lane.json"),
];

fn is_interpreter_head(token: &str) -> bool {
    let base = token.replace('\\', "/");
    let base = base.rsplit('/').next().unwrap_or("");
    INTERPRETER_HEADS.contains(&base)
        || base
            .strip_prefix("python")
            .is_some_and(|rest| rest.chars().all(|c| c.is_ascii_digit() || c == '.'))
}

fn store_path_extent(command: &str, at: usize) -> String {
    let delimiter = |c: char| {
        c.is_whitespace() || matches!(c, '\'' | '"' | '(' | ')' | '=' | ',' | ';' | '|' | '&' | '<' | '>' | '`')
    };
    let start = command[..at].rfind(delimiter).map(|i| i + 1).unwrap_or(0);
    let end = command[at..].find(delimiter).map(|i| at + i).unwrap_or(command.len());
    command[start..end].to_string()
}

fn interpreter_store_targets(command: &str, tokens: &[String]) -> Vec<String> {
    if !tokens.iter().any(|t| is_interpreter_head(t)) {
        return Vec::new();
    }
    let lower = command.to_lowercase();
    if !INTERPRETER_WRITE_MARKERS.iter().any(|m| lower.contains(m)) {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (needle, canonical) in STORE_NAME_HITS {
        let mut from = 0usize;
        while let Some(pos) = command[from..].find(needle) {
            let at = from + pos;
            out.push(store_path_extent(command, at));
            out.push(canonical.to_string());
            from = at + needle.len();
        }
    }
    out
}

fn names_store_record(operand: &str) -> bool {
    operand.ends_with(".json")
        || operand.ends_with(".jsonl")
        || STORE_NAME_HITS.iter().any(|(needle, _)| operand.contains(needle))
}

fn perl_in_place_flag(token: &str) -> bool {
    let Some(cluster) = token.strip_prefix('-').filter(|c| !c.starts_with('-')) else {
        return false;
    };
    for c in cluster.chars() {
        match c {
            'i' => return true,
            'e' | 'E' | 'M' | 'm' | 'I' | 'x' | 'C' | 'd' | 'D' | 'V' | 'F' => return false,
            _ => {}
        }
    }
    false
}

fn shell_write_operands(cmd: &str, args: &[String]) -> Vec<String> {
    let flagless = |skip_script: bool| -> Vec<String> {
        let mut out = Vec::new();
        let mut j = 0usize;
        while j < args.len() {
            let t = &args[j];
            if skip_script && matches!(t.as_str(), "-e" | "-E") {
                j += 2;
                continue;
            }
            if !t.starts_with('-') {
                out.push(t.clone());
            }
            j += 1;
        }
        out
    };
    match cmd {
        "perl" if args.iter().any(|t| perl_in_place_flag(t)) => flagless(true),
        "dd" => args
            .iter()
            .filter_map(|t| t.strip_prefix("of=").map(str::to_string))
            .collect(),
        "truncate" => flagless(false),
        "install" | "rsync" | "ln" => {
            let mut out = Vec::new();
            let mut j = 0usize;
            while j < args.len() {
                let t = &args[j];
                if matches!(t.as_str(), "-t" | "--target-directory") {
                    if let Some(dir) = args.get(j + 1) {
                        out.push(dir.clone());
                    }
                    j += 2;
                    continue;
                }
                if let Some(dir) = t.strip_prefix("--target-directory=") {
                    out.push(dir.to_string());
                }
                j += 1;
            }
            let operands = flagless(false);
            if let Some(last) = operands.last() {
                out.push(last.clone());
            }
            out
        }
        _ => Vec::new(),
    }
}

const STORE_CONTAINERS: [(&str, &str); 4] = [
    (".bee", ".bee/audit.jsonl"),
    (".bee/runtime", ".bee/runtime/workflows/directory-write"),
    (".bee/runtime/workflows", ".bee/runtime/workflows/directory-write"),
    (".bee/lanes", ".bee/lanes/directory-write.json"),
];

#[derive(Clone, PartialEq)]
pub(crate) enum Cwd {
    Start,
    At(String),
    Lost,
}

fn lex_join(base: &str, arg: &str) -> String {
    let full = if is_absolute_operand(arg) || base.is_empty() {
        arg.to_string()
    } else {
        format!("{base}/{arg}")
    };
    let lead = full.starts_with('/');
    let mut parts: Vec<&str> = Vec::new();
    for comp in full.split('/') {
        match comp {
            "" | "." => {}
            ".." => {
                if parts.last().is_some_and(|last| *last != "..") {
                    parts.pop();
                } else if !lead {
                    parts.push("..");
                }
            }
            other => parts.push(other),
        }
    }
    let joined = parts.join("/");
    match (lead, joined.is_empty()) {
        (true, _) => format!("/{joined}"),
        (false, true) => ".".to_string(),
        (false, false) => joined,
    }
}

fn resolve_in(cwd: &Cwd, path: &str) -> Option<String> {
    match cwd {
        Cwd::Start => Some(lex_join("", path)),
        Cwd::At(dir) => Some(lex_join(dir, path)),
        Cwd::Lost => is_absolute_operand(path).then(|| lex_join("", path)),
    }
}

fn store_dir_probe(path: &str) -> Option<String> {
    let normalized = lex_join("", path);
    STORE_CONTAINERS.iter().find_map(|(dir, probe)| {
        if normalized == *dir {
            Some(probe.to_string())
        } else if is_absolute_operand(&normalized) && normalized.ends_with(&format!("/{dir}")) {
            Some(format!("{}{}", &normalized[..normalized.len() - dir.len()], probe))
        } else {
            None
        }
    })
}

pub(crate) fn dir_probe(cwd: &Cwd, dest: &str, extras: &mut Vec<String>) {
    if let Some(resolved) = resolve_in(cwd, dest)
        && let Some(probe) = store_dir_probe(&resolved)
    {
        extras.push(probe);
    }
}

fn cd_destination(cwd: &Cwd, args: &[String]) -> Cwd {
    let Some(arg) = args.iter().find(|t| !t.starts_with('-') && match_redirect(t).is_none()) else {
        return Cwd::Lost;
    };
    if arg.contains('$') || arg.contains('`') || arg.starts_with('~') {
        return Cwd::Lost;
    }
    match resolve_in(cwd, arg) {
        Some(path) => Cwd::At(path),
        None => Cwd::Lost,
    }
}

fn archive_extract_dirs(cmd: &str, args: &[String]) -> Option<Vec<String>> {
    let mut dirs: Vec<String> = Vec::new();
    if cmd == "unzip" {
        let mut j = 0usize;
        while j < args.len() {
            let t = &args[j];
            if t == "-d" {
                if let Some(dir) = args.get(j + 1) {
                    dirs.push(dir.clone());
                }
                j += 2;
                continue;
            }
            if let Some(dir) = t.strip_prefix("-d").filter(|d| !d.is_empty()) {
                dirs.push(dir.to_string());
            } else if t.starts_with('-')
                && !t.starts_with("--")
                && t.chars().skip(1).any(|c| matches!(c, 'l' | 'p' | 't' | 'Z' | 'v'))
            {
                return None;
            }
            j += 1;
        }
        return Some(dirs);
    }
    let mut extract = false;
    let mut j = 0usize;
    while j < args.len() {
        let t = &args[j];
        if t == "--extract" || t == "--get" {
            extract = true;
        } else if t == "--directory" {
            if let Some(dir) = args.get(j + 1) {
                dirs.push(dir.clone());
            }
            j += 1;
        } else if let Some(dir) = t.strip_prefix("--directory=") {
            dirs.push(dir.to_string());
        } else if !t.starts_with("--") && (t.starts_with('-') || j == 0) {
            let old_style = !t.starts_with('-');
            let cluster: Vec<char> = t.trim_start_matches('-').chars().collect();
            let mut next = j + 1;
            for (ci, c) in cluster.iter().enumerate() {
                match c {
                    'x' => extract = true,
                    'C' | 'f' => {
                        let rest: String = cluster[ci + 1..].iter().collect();
                        let value = if !old_style && !rest.is_empty() {
                            Some(rest)
                        } else {
                            let v = args.get(next).cloned();
                            next += 1;
                            v
                        };
                        if *c == 'C'
                            && let Some(dir) = value
                        {
                            dirs.push(dir);
                        }
                        if !old_style && ci + 1 < cluster.len() {
                            break;
                        }
                    }
                    _ => {}
                }
            }
            j = next - 1;
        }
        j += 1;
    }
    extract.then_some(dirs)
}

pub(crate) fn extract_bash_targets(command: &str) -> BashTargets {
    let mut base = extract_bash_targets_for(command, false);
    if command.contains('\\') {
        let literal = extract_bash_targets_for(command, true);
        for (path, opaque) in literal.paths.into_iter().zip(literal.cd_opaque) {
            if is_drive_absolute(&path) && !base.paths.contains(&path) {
                base.paths.push(path);
                base.cd_opaque.push(opaque);
            }
        }
    }
    base
}

pub(crate) fn normalize_store_token(raw: &str) -> String {
    let mut folded = super::hook_local::strip_verbatim_prefix(raw).replace('\\', "/");
    let drive = folded.as_bytes();
    if drive.len() >= 2 && drive[0].is_ascii_alphabetic() && drive[1] == b':' {
        folded[..1].make_ascii_uppercase();
    }
    folded
}

fn is_drive_absolute(path: &str) -> bool {
    let b = path.as_bytes();
    b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'/'
}

fn is_absolute_operand(path: &str) -> bool {
    path.starts_with('/') || is_drive_absolute(path)
}

fn extract_bash_targets_for(command: &str, literal: bool) -> BashTargets {
    let fenced = fence_heredocs(command);
    let deep = tokenize_deep_for(&fenced, literal);
    let tokens: Vec<String> = if literal {
        deep.tokens.iter().map(|t| normalize_store_token(t)).collect()
    } else {
        deep.tokens
    };
    let mut paths: Vec<String> = Vec::new();
    for t in interpreter_store_targets(command, &tokens) {
        paths.push(t);
    }
    // A wrapper nested past the depth bound could hide a redirect we cannot
    // see — treat it as broad/opaque rather than silently finding no target.
    let mut broad_write = deep.truncated;
    // D4: index into `paths` at the moment a `cd` command token was first
    // seen — every target pushed at or after this index is cd-opaque.
    // `paths` fills strictly in left-to-right token order, so this single
    // marker is enough to classify every target without threading a flag
    // through `add_target` and every one of its call sites.
    let mut cd_marker: Option<usize> = None;
    let mut cwd = Cwd::Start;
    let mut cwd_marks: Vec<(usize, Cwd)> = Vec::new();
    let mut extras: Vec<String> = Vec::new();
    let add_target = |target: &str, broad: &mut bool, paths: &mut Vec<String>| {
        if target.is_empty() || target == "/dev/null" || target == "NUL" {
            return;
        }
        if is_broad(target) {
            *broad = true;
        }
        paths.push(target.to_string());
    };
    let mut at_head = true;
    let mut i = 0usize;
    while i < tokens.len() {
        let token = &tokens[i];
        // Redirection: /^\d?>{1,2}(.*)$/ — fd-duplication (&-target) excluded.
        if let Some(inline) = match_redirect(token) {
            if !inline.is_empty() {
                if !inline.starts_with('&') {
                    add_target(&inline, &mut broad_write, &mut paths);
                }
            } else if let Some(next) = tokens.get(i + 1)
                && !is_separator(next) && !next.starts_with('&') {
                    add_target(next, &mut broad_write, &mut paths);
                    i += 1;
                }
            i += 1;
            continue;
        }
        if is_separator(token) {
            at_head = true;
            i += 1;
            continue;
        }
        let cmd = token.replace('\\', "/");
        let cmd = cmd.rsplit('/').next().unwrap_or("");
        if at_head && is_head_prefix(&tokens, i) {
            i += 1;
            continue;
        }
        if cmd == "cd" {
            // D4: mark every target from here on cd-opaque (once set, never
            // cleared — a second `cd` changes nothing already opaque) and
            // consume the rest of this segment the same way the git-commit
            // and sed branches below do; `cd`'s own argument is never a
            // write target.
            //
            // P1-2: bash sets up redirections before it runs a builtin, so
            // `cd . > probe.json` truncates probe.json for real regardless
            // of where `cd` actually lands — a redirect glued into this
            // segment must still be extracted (same match_redirect path the
            // top-level loop uses), and it is extracted BEFORE cd_marker is
            // set so it is never itself classified cd-opaque. Consumption
            // stops at the first redirect operator found.
            let mut end = i + 1;
            while end < tokens.len() && !is_separator(&tokens[end]) {
                if let Some(inline) = match_redirect(&tokens[end]) {
                    if !inline.is_empty() {
                        if !inline.starts_with('&') {
                            add_target(&inline, &mut broad_write, &mut paths);
                        }
                    } else if let Some(next) = tokens.get(end + 1)
                        && !is_separator(next) && !next.starts_with('&') {
                            add_target(next, &mut broad_write, &mut paths);
                            end += 1;
                        }
                    end += 1;
                    break;
                }
                end += 1;
            }
            while end < tokens.len() && !is_separator(&tokens[end]) {
                end += 1;
            }
            if cd_marker.is_none() {
                cd_marker = Some(paths.len());
            }
            cwd = cd_destination(&cwd, &tokens[i + 1..end]);
            cwd_marks.push((paths.len(), cwd.clone()));
            i = end;
            continue;
        }
        if cmd == "git" && matches!(tokens.get(i + 1).map(String::as_str), Some("add") | Some("mv") | Some("rm")) {
            let git_verb = tokens[i + 1].clone();
            let mut end = i + 2;
            while end < tokens.len() && !is_separator(&tokens[end]) {
                end += 1;
            }
            let segment: Vec<String> = tokens[i + 2..end].to_vec();
            let operands: Vec<&String> = segment.iter().filter(|t| !is_flag(t)).collect();
            let staging_projection = (git_verb == "add"
                || (git_verb == "rm" && segment.iter().any(|t| t == "--cached")))
                && !operands.is_empty()
                && operands.iter().all(|t| skill_projection_path(t));
            if git_verb == "add"
                && !staging_projection
                && (segment.iter().any(|t| t == "--all")
                    || segment.iter().any(|t| t == "--update")
                    || has_git_short_flag(&segment, 'A')
                    || has_git_short_flag(&segment, 'u'))
            {
                broad_write = true;
            }
            for t in &segment {
                if !is_flag(t) {
                    let stage_only = (git_verb == "add" && stage_only_target(t))
                        || (staging_projection && skill_projection_path(t));
                    if !stage_only {
                        add_target(t, &mut broad_write, &mut paths);
                    }
                }
            }
            i = end;
            continue;
        }
        if cmd == "git"
            && matches!(
                tokens.get(i + 1).map(String::as_str),
                Some("checkout") | Some("restore")
            )
        {
            let git_verb = tokens[i + 1].clone();
            let mut end = i + 2;
            while end < tokens.len() && !is_separator(&tokens[end]) {
                end += 1;
            }
            let segment: Vec<String> = tokens[i + 2..end].to_vec();
            for t in git_content_pathspecs(&git_verb, &segment) {
                add_target(&t, &mut broad_write, &mut paths);
                dir_probe(&cwd, &t, &mut extras);
            }
            i = end;
            continue;
        }
        if cmd == "git" && tokens.get(i + 1).map(String::as_str) == Some("commit") {
            let mut end = i + 2;
            while end < tokens.len() && !is_separator(&tokens[end]) {
                end += 1;
            }
            let segment: Vec<String> = tokens[i + 2..end].to_vec();
            if segment.iter().any(|t| t == "--all") || has_git_short_flag(&segment, 'a') {
                broad_write = true;
            }
            i = end;
            continue;
        }
        if cmd == "sed" {
            let mut in_place = false;
            let mut last = i;
            let mut args: Vec<String> = Vec::new();
            let mut j = i + 1;
            while j < tokens.len() && !is_separator(&tokens[j]) {
                if tokens[j].starts_with("-i") {
                    in_place = true;
                } else if !is_flag(&tokens[j]) {
                    args.push(tokens[j].clone());
                }
                last = j;
                j += 1;
            }
            if in_place {
                for file in args.iter().skip(1) {
                    add_target(file, &mut broad_write, &mut paths);
                }
            }
            i = last + 1;
            continue;
        }
        if at_head && matches!(cmd, "rm" | "mv" | "cp" | "mkdir" | "touch" | "tee") {
            let is_cp = cmd == "cp";
            let is_mv = cmd == "mv";
            let is_cp_mv = is_cp || is_mv;
            let mut saw_any = false;
            let mut last = i;
            let mut j = i + 1;
            // D1 (cp): SOURCE operands are reads, only the LAST non-flag
            // operand (or the -t/--target-directory argument) is a write
            // target.
            // P1-1 (mv): mv unlinks its source — every operand mv touches is
            // a write, so both the source(s) and the destination extract
            // (and with -t/--target-directory, the directory plus every
            // source). rm/mkdir/touch/tee are unchanged: every non-flag,
            // non-redirect operand is a target.
            let mut operands: Vec<String> = Vec::new();
            let mut target_dir: Option<String> = None;
            let mut mv_last: Option<String> = None;
            while j < tokens.len() && !is_separator(&tokens[j]) {
                let t = &tokens[j];
                // A redirect glued into this same argv (`2>/dev/null`,
                // `&>/dev/null`, split or attached) is never an operand —
                // route it through the same add_target/dev-null-skip path
                // the top-level loop uses instead of collecting it as a file.
                if let Some(inline) = match_redirect(t) {
                    if !inline.is_empty() {
                        if !inline.starts_with('&') {
                            add_target(&inline, &mut broad_write, &mut paths);
                        }
                        last = j;
                        j += 1;
                    } else if let Some(next) = tokens.get(j + 1) {
                        if !is_separator(next) && !next.starts_with('&') {
                            add_target(next, &mut broad_write, &mut paths);
                            last = j + 1;
                            j += 2;
                        } else {
                            last = j;
                            j += 1;
                        }
                    } else {
                        last = j;
                        j += 1;
                    }
                    continue;
                }
                if is_cp_mv && (t == "-t" || t == "--target-directory")
                    && let Some(dir) = tokens.get(j + 1) {
                        // P1-3: a separator right after -t/--target-directory
                        // is never its argument — that would swallow the
                        // separator and merge the NEXT command's tokens into
                        // this one's operand list. Leave it unconsumed so the
                        // operand loop below stops there instead.
                        if !is_separator(dir) {
                            target_dir = Some(dir.clone());
                            saw_any = true;
                            last = j + 1;
                            j += 2;
                            continue;
                        }
                    }
                if is_cp_mv
                    && let Some(dir) = t.strip_prefix("--target-directory=") {
                        target_dir = Some(dir.to_string());
                        saw_any = true;
                        last = j;
                        j += 1;
                        continue;
                    }
                if !is_flag(t) {
                    if is_cp {
                        operands.push(t.clone());
                    } else {
                        // mv: every operand is a write target (source and
                        // destination alike). rm/mkdir/touch/tee: unchanged.
                        add_target(t, &mut broad_write, &mut paths);
                        mv_last = Some(t.clone());
                    }
                    saw_any = true;
                }
                last = j;
                j += 1;
            }
            if is_cp {
                if let Some(dir) = target_dir {
                    // Every operand is a source when -t/--target-directory
                    // names the write target explicitly.
                    add_target(&dir, &mut broad_write, &mut paths);
                    dir_probe(&cwd, &dir, &mut extras);
                } else if let Some(dst) = operands.last() {
                    add_target(dst, &mut broad_write, &mut paths);
                    dir_probe(&cwd, dst, &mut extras);
                }
            } else if is_mv
                && let Some(dir) = target_dir {
                    // mv -t/--target-directory: the directory is also a
                    // write target — every source operand was already
                    // extracted above.
                    add_target(&dir, &mut broad_write, &mut paths);
                    dir_probe(&cwd, &dir, &mut extras);
                }
            if let Some(dst) = &mv_last {
                dir_probe(&cwd, dst, &mut extras);
            }
            if cmd == "rm" && !saw_any {
                broad_write = true;
            }
            i = last + 1;
            continue;
        }
        if at_head && matches!(cmd, "perl" | "dd" | "truncate" | "install" | "rsync" | "ln") {
            let mut end = i + 1;
            while end < tokens.len() && !is_separator(&tokens[end]) {
                end += 1;
            }
            for t in shell_write_operands(cmd, &tokens[i + 1..end]) {
                if names_store_record(&t) {
                    add_target(&t, &mut broad_write, &mut paths);
                }
                dir_probe(&cwd, &t, &mut extras);
                if matches!(cwd, Cwd::At(_))
                    && !t.starts_with('/')
                    && let Some(joined) = resolve_in(&cwd, &t)
                    && store_write_verb(&normalize_rel(&joined)).is_some()
                {
                    extras.push(joined);
                }
            }
            i = end;
            continue;
        }
        if at_head && matches!(cmd, "tar" | "bsdtar" | "gtar" | "unzip") {
            let mut end = i + 1;
            while end < tokens.len() && !is_separator(&tokens[end]) {
                end += 1;
            }
            if let Some(dirs) = archive_extract_dirs(cmd, &tokens[i + 1..end]) {
                if dirs.is_empty() {
                    dir_probe(&cwd, ".", &mut extras);
                }
                for dir in &dirs {
                    dir_probe(&cwd, dir, &mut extras);
                }
            }
            i = end;
            continue;
        }
        at_head = false;
        i += 1;
    }
    let cd_opaque = match cd_marker {
        Some(marker) => paths
            .iter()
            .enumerate()
            .map(|(idx, target)| idx >= marker && !std::path::Path::new(target).is_absolute())
            .collect(),
        None => vec![false; paths.len()],
    };
    let mut cd_opaque = cd_opaque;
    for (idx, path) in paths.iter().enumerate() {
        if path.starts_with('/') {
            continue;
        }
        let state = cwd_marks.iter().rev().find(|(mark, _)| *mark <= idx).map(|(_, c)| c);
        if let Some(Cwd::At(dir)) = state {
            let joined = lex_join(dir, path);
            if store_write_verb(&normalize_rel(&joined)).is_some() {
                extras.push(joined);
            }
        }
    }
    for extra in extras {
        paths.push(extra);
        cd_opaque.push(false);
    }
    BashTargets { paths, broad_write, cd_opaque }
}

/// /^(\d|&)?>{1,2}(.*)$/ → Some(captured tail) when the token is a redirect.
/// D1: the `&` branch is the combined stdout+stderr form (`&>`, `&>>`) — a
/// standalone `&` (background operator) never reaches here since it has no
/// following `>` and falls through to `None`, same as before this cell.
pub(crate) fn match_redirect(token: &str) -> Option<String> {
    let chars: Vec<char> = token.chars().collect();
    let mut idx = 0usize;
    if chars.first() == Some(&'&') {
        idx = 1;
    } else if idx < chars.len() && chars[idx].is_ascii_digit() {
        // optional single digit — but only if a '>' follows it or starts the token
        if chars.get(idx + 1) == Some(&'>') {
            idx += 1;
        } else {
            return None;
        }
    }
    if chars.get(idx) != Some(&'>') {
        return None;
    }
    idx += 1;
    if matches!(chars.get(idx), Some(&'>') | Some(&'|')) {
        idx += 1;
    }
    Some(chars[idx..].iter().collect())
}

// ─── config-role-key-guard (crkg-1) ──────────────────────────────────────────

/// Builds the governed view of a config file:
/// 1. The role table (normalized models with null slots dropped).
/// 2. `herding.agents` and `herding.agent_command` verbatim.
/// 3. The `hooks` subtree verbatim.
pub(crate) fn config_governed_view(text: &str) -> Option<Value> {
    let parsed: Value = serde_json::from_str(text).ok()?;
    let root_obj = parsed.as_object()?;

    let mut view = Map::new();

    // 1. The role table: fold_team_key on a clone, normalize_models on team,
    // and drop every slot whose normalized value is Value::Null.
    //
    // The fallback when neither `team` nor `models` is present is NOT an empty
    // table: model_guard.rs:532-539 reads the WHOLE config object as the table
    // in that shape (`Some(&cfg_val)`), so a host config that never wrote a
    // `team` wrapper still resolves `claude`/`codex`/`opencode`/`pi` from its
    // top level. Projecting an empty table here instead would leave exactly
    // that config shape unguarded — the arm must see what the dispatcher sees.
    let mut folded = root_obj.clone();
    crate::verbs::drivers::fold_team_key(&mut folded);
    let whole = Value::Object(root_obj.clone());
    let team_val = match folded.get("team") {
        Some(v) => Some(v),
        None => Some(&whole),
    };
    let mut team_map = crate::verbs::drivers::normalize_models(team_val);
    for (_rt, rt_val) in team_map.iter_mut() {
        if let Value::Object(slots) = rt_val {
            slots.retain(|_slot, val| !val.is_null());
        }
    }
    view.insert("team".to_string(), Value::Object(team_map));

    // 2. herding.agents and herding.agent_command verbatim:
    if let Some(Value::Object(herding_obj)) = root_obj.get("herding") {
        let mut herding_view = Map::new();
        if let Some(agents) = herding_obj.get("agents") {
            herding_view.insert("agents".to_string(), agents.clone());
        }
        if let Some(agent_cmd) = herding_obj.get("agent_command") {
            herding_view.insert("agent_command".to_string(), agent_cmd.clone());
        }
        view.insert("herding".to_string(), Value::Object(herding_view));
    }

    // 3. hooks subtree verbatim:
    if let Some(hooks_val) = root_obj.get("hooks") {
        view.insert("hooks".to_string(), hooks_val.clone());
    }

    let guards_obj = root_obj.get("guards");
    let allow = guards_obj.and_then(|g| g.get("cross_project_allow"));
    let supervises = guards_obj.and_then(|g| g.get("supervises"));
    if allow.is_some() || supervises.is_some() {
        let mut guards_view = Map::new();
        for (key, val) in [("cross_project_allow", allow), ("supervises", supervises)] {
            if let Some(v) = val {
                guards_view.insert(key.to_string(), v.clone());
            }
        }
        view.insert("guards".to_string(), Value::Object(guards_view));
    }

    if let Some(handoff_auto) = root_obj.get("handoff_auto") {
        view.insert("handoff_auto".to_string(), handoff_auto.clone());
    }

    Some(Value::Object(view))
}

pub(crate) fn project_config_layer(normalized: &str) -> Option<Layer> {
    match normalized {
        ".bee/config.json" => Some(Layer::Tracked),
        ".bee/team.json" => Some(Layer::Team),
        ".bee/config.local.json" => Some(Layer::Local),
        _ => None,
    }
}

pub(crate) fn config_merged_text(layers: &[(Layer, Option<&str>)]) -> Option<String> {
    let mut set: LayerSet = Vec::with_capacity(layers.len());
    for (layer, text) in layers {
        let parsed = match text.map(serde_json::from_str::<Value>) {
            Some(Ok(Value::Object(m))) => Some(layer.restrict(m)),
            Some(_) if *layer == Layer::Tracked => return None,
            _ => None,
        };
        set.push((*layer, parsed));
    }
    serde_json::to_string(&Value::Object(merge_layers(&set))).ok()
}

fn spelled_variants(token: &str, global_dir: &str) -> Vec<String> {
    let home = crate::hooks::session_close::node_homedir();
    let global_parent = Path::new(global_dir)
        .parent()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    let references: [(&str, Vec<String>); 3] = [
        ("HOME", vec![home.clone()]),
        (
            "XDG_CONFIG_HOME",
            [std::env::var("XDG_CONFIG_HOME").unwrap_or_default(), global_parent]
                .into_iter()
                .filter(|v| !v.is_empty())
                .collect(),
        ),
        (
            "BEEHIVE_CONFIG_DIR",
            [std::env::var("BEEHIVE_CONFIG_DIR").unwrap_or_default(), global_dir.to_string()]
                .into_iter()
                .filter(|v| !v.is_empty())
                .collect(),
        ),
    ];
    let body = token.trim_start_matches(['<', '>', '&']);
    let body = body.rsplit('=').next().unwrap_or(body);
    let mut variants = vec![match body.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => format!("{home}{rest}"),
        _ => body.to_string(),
    }];
    for (name, values) in &references {
        let mut next = Vec::new();
        for variant in &variants {
            next.push(variant.clone());
            for value in values {
                let swapped = variant
                    .replace(&format!("${{{name}}}"), value)
                    .replace(&format!("${name}"), value);
                if swapped != *variant {
                    next.push(swapped);
                }
            }
        }
        variants = next;
    }
    variants
}

pub(crate) fn global_config_write_denial(
    tool_name: &str,
    tool_input: &Map<String, Value>,
    root: &str,
    cwd: &str,
) -> Option<String> {
    let global_s = global_config_dir()
        .and_then(|dir| Layer::Global.path(Path::new(root), Some(&dir)))
        .map(|file| file.to_string_lossy().into_owned())
        .unwrap_or_default();
    let global_dir_s = global_config_dir()
        .map(|dir| dir.to_string_lossy().into_owned())
        .unwrap_or_default();
    let refuse = || {
        let marker = if global_s.is_empty() {
            String::new()
        } else {
            format!(" [owner-only: {global_s}]")
        };
        Some(format!(
            "bee config guard: the global config file {global_s} is written only by waggledance, never by an agent — it changes every project at once. FIX: ask the user to change it through waggledance.{marker}"
        ))
    };
    let resolves_to_global = |raw: &str| {
        lexical_abs_target(root, cwd, raw)
            .is_ok_and(|abs| !global_s.is_empty() && abs == global_s)
    };
    match tool_name {
        "Edit" | "Write" | "MultiEdit" => {
            let raw = tool_input.get("file_path").and_then(Value::as_str)?;
            if resolves_to_global(raw) { refuse() } else { None }
        }
        "apply_patch" | "ApplyPatch" => {
            let patch = apply_patch_text(tool_input)?;
            if extract_apply_patch_targets(&patch).iter().any(|t| resolves_to_global(t)) {
                refuse()
            } else {
                None
            }
        }
        "Bash" | "exec" => {
            let command = match first_truthy(tool_input, &["command", "cmd"]) {
                Some(Value::String(s)) => s.as_str(),
                _ => return None,
            };
            let names_global = (!global_s.is_empty() && command.contains(&global_s))
                || command.contains("BEEHIVE_CONFIG_DIR=")
                || command.contains("XDG_CONFIG_HOME=")
                || tokenize(command).iter().any(|token| {
                    spelled_variants(token, &global_dir_s).iter().any(|v| resolves_to_global(v))
                });
            if names_global { refuse() } else { None }
        }
        _ => None,
    }
}

fn format_diff_val(val: Option<&Value>) -> String {
    match val {
        Some(Value::String(s)) => format!("\"{}\"", s),
        Some(Value::Bool(b)) => b.to_string(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Null) => "null".to_string(),
        Some(other) => other.to_string(),
        None => "(removed)".to_string(),
    }
}

fn format_diff_old(val: Option<&Value>) -> String {
    match val {
        Some(v) => format_diff_val(Some(v)),
        None => "(absent)".to_string(),
    }
}

fn build_config_denial(rel: &str, address: &str, old_str: &str, new_str: &str) -> String {
    format!(
        "bee config guard: \"{}\" changes governed config key {}: {} -> {}. \
FIX: ask the user to edit this mapping directly in {}; agents may not alter resolved role models or guard configuration. [owner-only: {}]",
        rel, address, old_str, new_str, rel, rel
    )
}

fn diff_slot_values(prefix: &str, old_val: &Value, new_val: &Value) -> (String, String, String) {
    if let (Some(o_map), Some(n_map)) = (old_val.as_object(), new_val.as_object()) {
        let mut keys: Vec<&String> = o_map.keys().chain(n_map.keys()).collect();
        keys.sort();
        keys.dedup();
        for k in keys {
            match (o_map.get(k), n_map.get(k)) {
                (Some(ov), None) => {
                    return (
                        format!("{}.{}", prefix, k),
                        format_diff_val(Some(ov)),
                        "(removed)".to_string(),
                    );
                }
                (None, Some(nv)) => {
                    return (
                        format!("{}.{}", prefix, k),
                        "(absent)".to_string(),
                        format_diff_val(Some(nv)),
                    );
                }
                (Some(ov), Some(nv)) if ov != nv => {
                    if ov.is_object() && nv.is_object() {
                        return diff_slot_values(&format!("{}.{}", prefix, k), ov, nv);
                    }
                    return (
                        format!("{}.{}", prefix, k),
                        format_diff_val(Some(ov)),
                        format_diff_val(Some(nv)),
                    );
                }
                _ => {}
            }
        }
    }
    (
        prefix.to_string(),
        format_diff_val(Some(old_val)),
        format_diff_val(Some(new_val)),
    )
}

fn diff_governed_views(rel: &str, old_view: &Value, new_view: &Value) -> Option<String> {
    // Section 1: Role table (team)
    let old_team = old_view.get("team").and_then(Value::as_object);
    let new_team = new_view.get("team").and_then(Value::as_object);

    for rt in crate::verbs::drivers::RUNTIMES {
        let empty_map = Map::new();
        let old_slots = old_team
            .and_then(|t| t.get(rt))
            .and_then(Value::as_object)
            .unwrap_or(&empty_map);
        let new_slots = new_team
            .and_then(|t| t.get(rt))
            .and_then(Value::as_object)
            .unwrap_or(&empty_map);

        let mut slot_keys: Vec<&String> = old_slots.keys().chain(new_slots.keys()).collect();
        slot_keys.sort();
        slot_keys.dedup();

        for slot in slot_keys {
            match (old_slots.get(slot), new_slots.get(slot)) {
                (None, Some(_)) => {
                    // ADD inside role table passes
                }
                (Some(ov), None) => {
                    // REMOVAL inside role table refuses
                    let address = format!("team.{}.{}", rt, slot);
                    return Some(build_config_denial(
                        rel,
                        &address,
                        &format_diff_val(Some(ov)),
                        "(removed)",
                    ));
                }
                (Some(ov), Some(nv)) if ov != nv => {
                    // CHANGE inside role table refuses
                    let (addr, old_str, new_str) =
                        diff_slot_values(&format!("team.{}.{}", rt, slot), ov, nv);
                    return Some(build_config_denial(rel, &addr, &old_str, &new_str));
                }
                _ => {}
            }
        }
    }

    // Section 2: herding.agents and herding.agent_command
    let old_herding = old_view.get("herding").and_then(Value::as_object);
    let new_herding = new_view.get("herding").and_then(Value::as_object);

    let empty_map = Map::new();
    let old_agents = old_herding
        .and_then(|h| h.get("agents"))
        .and_then(Value::as_object)
        .unwrap_or(&empty_map);
    let new_agents = new_herding
        .and_then(|h| h.get("agents"))
        .and_then(Value::as_object)
        .unwrap_or(&empty_map);

    let mut agent_names: Vec<&String> = old_agents.keys().chain(new_agents.keys()).collect();
    agent_names.sort();
    agent_names.dedup();
    for name in agent_names {
        match (old_agents.get(name), new_agents.get(name)) {
            (None, Some(_)) => {
                // ADD inside herding.agents passes
            }
            (Some(oa), None) => {
                // REMOVAL inside herding.agents refuses
                let address = format!("herding.agents.{}", name);
                return Some(build_config_denial(
                    rel,
                    &address,
                    &format_diff_val(Some(oa)),
                    "(removed)",
                ));
            }
            (Some(oa), Some(na)) if oa != na => {
                // CHANGE inside herding.agents refuses
                let address = format!("herding.agents.{}", name);
                return Some(build_config_denial(
                    rel,
                    &address,
                    &format_diff_val(Some(oa)),
                    &format_diff_val(Some(na)),
                ));
            }
            _ => {}
        }
    }

    let old_cmd = old_herding.and_then(|h| h.get("agent_command"));
    let new_cmd = new_herding.and_then(|h| h.get("agent_command"));
    if old_cmd != new_cmd {
        let address = "herding.agent_command";
        return Some(build_config_denial(
            rel,
            address,
            &format_diff_old(old_cmd),
            &format_diff_val(new_cmd),
        ));
    }

    // Section 3: hooks subtree
    let old_hooks = old_view.get("hooks");
    let new_hooks = new_view.get("hooks");
    if old_hooks != new_hooks {
        if let (Some(o_map), Some(n_map)) = (
            old_hooks.and_then(Value::as_object),
            new_hooks.and_then(Value::as_object),
        ) {
            let mut keys: Vec<&String> = o_map.keys().chain(n_map.keys()).collect();
            keys.sort();
            keys.dedup();
            for k in keys {
                match (o_map.get(k), n_map.get(k)) {
                    (Some(ov), None) => {
                        let address = format!("hooks.{}", k);
                        return Some(build_config_denial(
                            rel,
                            &address,
                            &format_diff_val(Some(ov)),
                            "(removed)",
                        ));
                    }
                    (None, Some(nv)) => {
                        let address = format!("hooks.{}", k);
                        return Some(build_config_denial(
                            rel,
                            &address,
                            "(absent)",
                            &format_diff_val(Some(nv)),
                        ));
                    }
                    (Some(ov), Some(nv)) if ov != nv => {
                        let address = format!("hooks.{}", k);
                        return Some(build_config_denial(
                            rel,
                            &address,
                            &format_diff_val(Some(ov)),
                            &format_diff_val(Some(nv)),
                        ));
                    }
                    _ => {}
                }
            }
        }
        let address = "hooks";
        return Some(build_config_denial(
            rel,
            address,
            &format_diff_old(old_hooks),
            &format_diff_val(new_hooks),
        ));
    }

    let old_allow = old_view.get("guards").and_then(|g| g.get("cross_project_allow"));
    let new_allow = new_view.get("guards").and_then(|g| g.get("cross_project_allow"));
    if old_allow != new_allow {
        return Some(build_config_denial(
            rel,
            "guards.cross_project_allow",
            &format_diff_old(old_allow),
            &format_diff_val(new_allow),
        ));
    }

    let old_sup = old_view.get("guards").and_then(|g| g.get("supervises"));
    let new_sup = new_view.get("guards").and_then(|g| g.get("supervises"));
    if old_sup != new_sup {
        return Some(build_config_denial(
            rel,
            "guards.supervises",
            &format_diff_old(old_sup),
            &format_diff_val(new_sup),
        ));
    }

    let old_handoff_auto = old_view.get("handoff_auto");
    let new_handoff_auto = new_view.get("handoff_auto");
    if old_handoff_auto != new_handoff_auto {
        return Some(build_config_denial(
            rel,
            "handoff_auto",
            &format_diff_old(old_handoff_auto),
            &format_diff_val(new_handoff_auto),
        ));
    }

    None
}

/// Refuses a config write that changes the resolved model table or disables the guard.
pub(crate) fn config_governed_change_deny(
    rel: &str,
    old_text: Option<&str>,
    new_text: &str,
) -> Option<String> {
    let normalized = normalize_rel(rel);
    project_config_layer(&normalized)?;

    let Some(old_raw) = old_text else {
        // Old text absent (first write) passes
        return None;
    };

    let new_view = config_governed_view(new_text)?;
    let old_view = match config_governed_view(old_raw) {
        Some(v) => v,
        None => {
            // Old unparseable while new parses passes (repair)
            return None;
        }
    };

    diff_governed_views(&normalized, &old_view, &new_view)
}

#[cfg(test)]
mod heredoc_write_tests {
    use super::heredoc_writes;

    fn pairs(command: &str) -> Vec<(String, bool, String)> {
        heredoc_writes(command)
            .into_iter()
            .map(|w| (w.target, w.append, w.body))
            .collect()
    }

    #[test]
    fn a_heredoc_with_a_redirect_target_yields_the_target_and_the_body() {
        let command = "cat > scripts/x.sh <<'EOF'\n#!/usr/bin/env bash\necho hi\nEOF\n";
        assert_eq!(
            pairs(command),
            vec![(
                "scripts/x.sh".to_string(),
                false,
                "#!/usr/bin/env bash\necho hi\n".to_string()
            )]
        );
    }

    #[test]
    fn the_operator_order_does_not_matter_and_append_is_reported() {
        let command = "cat <<EOF >> scripts/x.sh\necho hi\nEOF\n";
        assert_eq!(
            pairs(command),
            vec![("scripts/x.sh".to_string(), true, "echo hi\n".to_string())]
        );
    }

    #[test]
    fn a_heredoc_without_a_target_and_a_target_without_a_heredoc_yield_nothing() {
        assert_eq!(pairs("git commit -F - <<'EOF'\nsubject\nEOF\n"), Vec::new());
        assert_eq!(pairs("echo '# x' > scripts/x.sh\n"), Vec::new());
    }

    #[test]
    fn two_heredocs_keep_their_own_targets_and_bodies() {
        let command = "cat > a.sh <<'A'\nfirst\nA\ncat >> b.sh <<'B'\nsecond\nB\n";
        assert_eq!(
            pairs(command),
            vec![
                ("a.sh".to_string(), false, "first\n".to_string()),
                ("b.sh".to_string(), true, "second\n".to_string()),
            ]
        );
    }

    #[test]
    fn an_unterminated_heredoc_still_reports_what_it_carried() {
        let command = "cat > scripts/x.sh <<'EOF'\n# note\necho hi\n";
        assert_eq!(
            pairs(command),
            vec![(
                "scripts/x.sh".to_string(),
                false,
                "# note\necho hi\n".to_string()
            )]
        );
    }
}

