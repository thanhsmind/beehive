// onboard::merge — the two marker-splice merges (AGENTS.md and .gitignore).
//
// Provenance: onboard_bee.mjs renderAgentsBlock (l. 2077),
// renderGitignoreBlock (l. 2082), agentsBlockPresent (l. 2088),
// extractAgentsBlock (l. 2092), mergeAgentsContent (l. 2101),
// gitignoreBlockPresent (l. 2137), findGitignoreMarkers (l. 2141),
// extractGitignoreBlock (l. 2150), normalizeGitignoreForCompare (l. 2162)
// and mergeGitignoreContent (l. 2166).
//
// The gitignore marker match is WHOLE-LINE anchored (review P2/P3): a user
// comment like `# BEE:START custom notes` must never be adopted as the
// managed block, and everything outside the two marker lines is copied
// through byte-for-byte, never re-normalized.

use super::templates::{
    GITATTRIBUTES_BLOCK_PATTERNS, GITIGNORE_BLOCK_PATTERNS, GITIGNORE_MARKER_END,
    GITIGNORE_MARKER_START, MARKER_END, MARKER_START,
};
use super::util::{read_text_if_exists, trim_trailing_ws};
use std::path::Path;

/// renderAgentsBlock (l. 2077).
///
/// `windows_template` is `Some` only when the resolved host shell is
/// PowerShell (`host_shell_is_powershell`); its body is appended INSIDE the
/// same managed block, so the shell doctrine is replaced and removed by the
/// same splice as the rest. `None` renders byte-identically to the
/// single-template form.
pub fn render_agents_block(agents_block_template: &Path, windows_template: Option<&Path>) -> String {
    let body_text = read_text_if_exists(agents_block_template);
    let body = trim_trailing_ws(&body_text);
    let extra_text = windows_template.map(read_text_if_exists).unwrap_or_default();
    let extra = match trim_trailing_ws(&extra_text) {
        s if s.trim().is_empty() => String::new(),
        s => format!("\n\n{s}"),
    };
    format!("{MARKER_START}\n{body}{extra}\n{MARKER_END}\n")
}

/// Does this repository's agent doctrine describe a PowerShell host?
///
/// The repository decides before the machine does: `.bee/config.json`'s
/// `host_shell` — `"powershell"` or `"posix"` — is a property of the PROJECT,
/// recorded once, so a Linux teammate running onboarding on a Windows project
/// does not strip the section that the next Windows run puts back. Absent or
/// unrecognised, the running host answers, which is what makes the key
/// optional: no project has to set anything.
pub fn host_shell_is_powershell(repo_root: &Path) -> bool {
    let text = read_text_if_exists(&repo_root.join(".bee").join("config.json"));
    let declared = serde_json::from_str::<serde_json::Value>(&text)
        .ok()
        .and_then(|v| v.get("host_shell").and_then(|s| s.as_str()).map(str::to_string));
    match declared.as_deref().map(str::trim) {
        Some("powershell") => true,
        Some("posix") => false,
        _ => cfg!(windows),
    }
}

/// renderGitignoreBlock (l. 2082).
pub fn render_gitignore_block() -> String {
    format!(
        "{GITIGNORE_MARKER_START}\n{}\n{GITIGNORE_MARKER_END}\n",
        GITIGNORE_BLOCK_PATTERNS.join("\n")
    )
}

pub fn render_gitattributes_block() -> String {
    format!(
        "{GITIGNORE_MARKER_START}\n{}\n{GITIGNORE_MARKER_END}\n",
        GITATTRIBUTES_BLOCK_PATTERNS.join("\n")
    )
}

// ── AGENTS.md ──────────────────────────────────────────────────────────────

pub fn agents_block_present(text: &str) -> bool {
    text.contains(MARKER_START) && text.contains(MARKER_END)
}

/// extractAgentsBlock (l. 2092).
pub fn extract_agents_block(text: &str) -> Option<String> {
    let start = text.find(MARKER_START)?;
    let end = text.find(MARKER_END)?;
    if end < start {
        return None;
    }
    Some(format!("{}\n", &text[start..end + MARKER_END.len()]))
}

pub struct MergeResult {
    pub text: String,
    /// "created" | "appended" | "updated" — the .mjs returns it and the
    /// suite pins it, but the apply path only ever writes `text` (the plan
    /// item already names which of the three happened).
    #[allow(dead_code)]
    pub status: &'static str,
}

/// mergeAgentsContent (l. 2101).
pub fn merge_agents_content(existing: &str, rendered_block: &str) -> MergeResult {
    if existing.trim().is_empty() {
        return MergeResult { text: rendered_block.to_string(), status: "created" };
    }
    if agents_block_present(existing) {
        let start = existing.find(MARKER_START).unwrap();
        let mut end = existing.find(MARKER_END).unwrap() + MARKER_END.len();
        if existing.as_bytes().get(end) == Some(&b'\n') {
            end += 1;
        }
        let updated = format!("{}{rendered_block}{}", &existing[..start], &existing[end..]);
        return MergeResult {
            text: format!("{}\n", trim_trailing_ws(&updated)),
            status: "updated",
        };
    }
    MergeResult {
        text: format!("{}\n\n{rendered_block}", trim_trailing_ws(existing)),
        status: "appended",
    }
}

// ── .gitignore ─────────────────────────────────────────────────────────────

/// One whole-line-anchored marker match: `^# BEE:START[ \t]*\r?$`. Returns
/// (byte offset of the line start, byte length of the match — the line
/// content INCLUDING a CRLF's `\r`, excluding the `\n`).
fn find_marker_line(text: &str, marker: &str) -> Option<(usize, usize)> {
    let bytes = text.as_bytes();
    let mut line_start = 0usize;
    loop {
        let line_end = bytes[line_start..]
            .iter()
            .position(|b| *b == b'\n')
            .map(|i| line_start + i)
            .unwrap_or(bytes.len());
        let line = &text[line_start..line_end];
        if let Some(tail) = line.strip_prefix(marker) {
            let tail = tail.strip_suffix('\r').unwrap_or(tail);
            if tail.chars().all(|c| c == ' ' || c == '\t') {
                return Some((line_start, line_end - line_start));
            }
        }
        if line_end >= bytes.len() {
            return None;
        }
        line_start = line_end + 1;
    }
}

pub fn gitignore_block_present(text: &str) -> bool {
    find_marker_line(text, GITIGNORE_MARKER_START).is_some()
        && find_marker_line(text, GITIGNORE_MARKER_END).is_some()
}

/// findGitignoreMarkers (l. 2141): (start offset, end offset-after-marker).
fn find_gitignore_markers(text: &str) -> Option<(usize, usize)> {
    let (start_idx, _) = find_marker_line(text, GITIGNORE_MARKER_START)?;
    let (end_idx, end_len) = find_marker_line(text, GITIGNORE_MARKER_END)?;
    if end_idx < start_idx {
        return None;
    }
    Some((start_idx, end_idx + end_len))
}

/// extractGitignoreBlock (l. 2150).
pub fn extract_gitignore_block(text: &str) -> Option<String> {
    let (start, end) = find_gitignore_markers(text)?;
    Some(format!("{}\n", &text[start..end]))
}

/// normalizeGitignoreForCompare (l. 2162): CRLF→LF for the equality check
/// ONLY — writes always stay LF.
pub fn normalize_gitignore_for_compare(text: &str) -> String {
    text.replace("\r\n", "\n")
}

/// mergeGitignoreContent (l. 2166).
pub fn merge_gitignore_content(existing: &str, rendered_block: &str) -> MergeResult {
    if existing.trim().is_empty() {
        return MergeResult { text: rendered_block.to_string(), status: "created" };
    }
    if let Some((start, markers_end)) = find_gitignore_markers(existing) {
        let mut end = markers_end;
        if existing.as_bytes().get(end) == Some(&b'\n') {
            end += 1;
        }
        return MergeResult {
            text: format!("{}{rendered_block}{}", &existing[..start], &existing[end..]),
            status: "updated",
        };
    }
    MergeResult {
        text: format!("{}\n\n{rendered_block}", trim_trailing_ws(existing)),
        status: "appended",
    }
}

/// The CLAUDE.md `@AGENTS.md` import probe: `/^@AGENTS\.md\s*$/m`. With the
/// `m` flag `$` matches before any `\n`, so the test reduces to "a line that
/// starts with @AGENTS.md and whose remainder is whitespace".
pub fn claude_md_imports_agents(text: &str) -> bool {
    super::util::split_lines(text)
        .into_iter()
        .any(|line| line.strip_prefix("@AGENTS.md").is_some_and(|t| t.trim().is_empty()))
}

pub fn claude_md_has_dispatch_section(text: &str) -> bool {
    super::util::split_lines(text)
        .into_iter()
        .any(|line| line.trim_end() == "## Dispatch is asked for here")
}
