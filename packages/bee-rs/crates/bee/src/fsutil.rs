// fsutil — Rust port of lib/fsutil.mjs's primitives. Readers distinguish
// `Corrupt` from `Missing` because the two mean different things to a caller:
// an absent file is a normal state, a present-but-unparseable one is a defect
// the user must hear about.
//
// CUTOVER (2026-08-01). While contract C2 bound the port to byte-identical
// output, every `Corrupt` arm returned to Node, because Node's warning
// interpolated V8's own `JSON.parse` message and no Rust string could match
// it. Node is gone, so C2 no longer binds and those arms are native. The
// warning below carries the SAME information Node's did — which file, that it
// could not be parsed, that a fallback was used instead — in our own words,
// plus the position, which V8's message buried in prose. The fail-open
// SEMANTICS are unchanged: a caller that fell back still falls back, a caller
// that refused still refuses.

use crate::jsjson;
use crate::textutil::truncate_chars_tail;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

pub enum ReadJson {
    Missing,
    /// Present but unreadable/unparseable. Callers warn via
    /// [`warn_corrupt_json`] and take the fallback Node's readJson would have
    /// returned.
    Corrupt,
    Parsed(Value),
}

/// The native replacement for `readJson`'s fail-open warn. Node printed
///
/// ```text
/// bee: could not parse JSON at <file> — <V8 message>. Using fallback; fix the file.
/// ```
///
/// and returned the caller's fallback. This prints the same sentence with our
/// own reason in place of the interpreter's, and the caller still falls back.
/// stderr, never stdout — stdout is reserved for `--json` output.
pub fn warn_corrupt_json(file: &Path) {
    eprintln!(
        "bee: could not parse JSON at {} — {}. Using fallback; fix the file.",
        file.display(),
        corrupt_json_reason(file)
    );
}

/// Why the file would not parse, in bee's words. Re-reads the file (it is
/// already known bad, and this runs once per corrupt file) so `ReadJson`
/// stays a payload-free enum every caller can match without churn.
fn corrupt_json_reason(file: &Path) -> String {
    let Ok(bytes) = std::fs::read(file) else {
        return "the file could not be read".to_string();
    };
    let text = String::from_utf8_lossy(&bytes);
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    match serde_json::from_str::<Value>(text) {
        // Raced: it parses now. Say only what is still true.
        Ok(_) => "invalid JSON".to_string(),
        Err(e) if e.line() > 0 => {
            format!("invalid JSON at line {} column {}", e.line(), e.column())
        }
        Err(_) => "invalid JSON".to_string(),
    }
}

/// The JSONL sibling: one bad LINE inside an otherwise readable file. Node's
/// readers skipped such a line silently or warned with the V8 message
/// depending on the store; every native caller that skips says so here.
pub fn warn_corrupt_jsonl_line(file: &Path, line_no: usize) {
    eprintln!(
        "bee: could not parse JSON at {} line {} — invalid JSON. Skipping that line; fix the file.",
        file.display(),
        line_no
    );
}

pub fn read_json(file: &Path) -> ReadJson {
    let bytes = match std::fs::read(file) {
        Ok(b) => b,
        Err(_) => return ReadJson::Missing,
    };
    // Node reads utf8 (lossy for invalid sequences) then strips one BOM.
    let mut text: &str = &String::from_utf8_lossy(&bytes);
    let owned;
    if let Some(stripped) = text.strip_prefix('\u{feff}') {
        owned = stripped.to_string();
        text = &owned;
    }
    match serde_json::from_str::<Value>(text) {
        Ok(v) => ReadJson::Parsed(v),
        Err(_) => ReadJson::Corrupt,
    }
}

pub fn ensure_dir(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)
}

static WRITE_COUNTER: AtomicU64 = AtomicU64::new(0);

fn to_base36(mut n: u64) -> String {
    const DIGITS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    if n == 0 {
        return "0".to_string();
    }
    let mut out = Vec::new();
    while n > 0 {
        out.push(DIGITS[(n % 36) as usize]);
        n /= 36;
    }
    out.reverse();
    String::from_utf8(out).unwrap()
}

fn tmp_path_for(file: &Path) -> PathBuf {
    // Same collision-immunity shape as writeJsonAtomic's `pid-counter-random`
    // tmp naming; the random tail here derives from the monotonic clock,
    // which is unique-enough alongside pid+counter (the counter alone already
    // makes same-process collisions impossible).
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    let unique = format!(
        "{}-{}-{:08x}",
        std::process::id(),
        to_base36(WRITE_COUNTER.fetch_add(1, Ordering::Relaxed)),
        nanos
    );
    let mut name = file.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{unique}.tmp"));
    file.with_file_name(name)
}

/// writeJsonAtomic: `JSON.stringify(obj, null, 2) + "\n"` to a unique tmp in
/// the same directory, then rename over `file`. On failure the tmp is removed
/// best-effort and the original error propagates.
pub fn write_json_atomic(file: &Path, value: &Value) -> std::io::Result<()> {
    write_text_atomic(file, &format!("{}\n", jsjson::stringify_pretty(value)))
}

/// The text sibling of [`write_json_atomic`]: no JSON encoding, no shape —
/// write the caller's exact bytes to a unique tmp in the same directory,
/// then rename over `file`. Same atomic temp-then-rename shape, same
/// failure handling: on error the tmp is removed best-effort and the
/// original error propagates.
pub fn write_text_atomic(file: &Path, content: &str) -> std::io::Result<()> {
    if let Some(dir) = file.parent() {
        ensure_dir(dir)?;
    }
    let tmp = tmp_path_for(file);
    let result = write_synced(&tmp, content.as_bytes()).and_then(|()| std::fs::rename(&tmp, file));
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
        return result;
    }
    sync_parent_dir(file).map_err(|e| {
        std::io::Error::new(
            e.kind(),
            format!("{} was renamed into place, but syncing its directory failed: {e}", file.display()),
        )
    })
}

fn write_synced(path: &Path, content: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut f = std::fs::File::create(path)?;
    f.write_all(content)?;
    f.sync_all()
}

#[cfg(unix)]
fn sync_parent_dir(file: &Path) -> std::io::Result<()> {
    let dir = match file.parent() {
        Some(d) if !d.as_os_str().is_empty() => d,
        _ => Path::new("."),
    };
    std::fs::File::open(dir)?.sync_all()
}

#[cfg(not(unix))]
fn sync_parent_dir(_file: &Path) -> std::io::Result<()> {
    Ok(())
}

/// appendJsonl: compact stringify + "\n", appended (creating parents).
pub fn append_jsonl(file: &Path, value: &Value) -> std::io::Result<()> {
    if let Some(dir) = file.parent() {
        ensure_dir(dir)?;
    }
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(file)?;
    f.write_all(format!("{}\n", jsjson::stringify(value)).as_bytes())?;
    f.sync_data()
}

pub fn remove_file_if_exists(file: &Path) {
    let _ = std::fs::remove_file(file);
}

/// The bound every failure excerpt below shares (provenance `lib/test-runner.mjs`
/// FAILURE_EXCERPT_MAX_CHARS; decision D2 of full-failure-evidence keeps it
/// unraised). Counts `char`s, not UTF-16 units (js-parity-cleanup D3).
pub(crate) const FAILURE_EXCERPT_MAX_CHARS: usize = 500;

/// The tail-of-output excerpt for one failing declared command: the last
/// [`FAILURE_EXCERPT_MAX_CHARS`] characters of `trimmed_output` (already
/// JS-trimmed by the caller — `bee test`, `bee cells finish` and `bee close`
/// each spawn their own command and trim its output before calling this), or
/// `(no output; exit N)` when nothing survives the trim.
pub(crate) fn failure_excerpt(trimmed_output: &str, exit: Option<i64>) -> String {
    let tail = truncate_chars_tail(trimmed_output, FAILURE_EXCERPT_MAX_CHARS);
    if tail.is_empty() {
        format!(
            "(no output; exit {})",
            exit.map(|e| e.to_string()).unwrap_or_else(|| "null".to_string())
        )
    } else {
        tail
    }
}

/// full-failure-evidence D1/D3: the complete output of a failing declared
/// command survives past the ≤500-char `failure_excerpt` above, on disk,
/// named for the runner (`test`, `finish` or `close` — the three runners
/// that are never serialized against each other, plan.md Discovery 6, so a
/// shared root never collides on one filename) and the command's position
/// in the run. A later failure at the same (runner, index) overwrites its
/// predecessor rather than accumulating (D3's retention story); the value
/// returned is relative and portable, the same shape `TEST_RESULTS_RELATIVE`
/// already uses for the sibling record, not an absolute path tied to one
/// checkout.
pub(crate) fn failure_log_relative(runner: &str, index: usize) -> String {
    format!(".bee/logs/test-failure-{runner}-{index}.log")
}

/// Write a failing command's complete, untrimmed output to its log file
/// under `log_root` (the same root the run's `test-results.json` uses).
/// Best-effort and a DELIBERATE divergence from every adjacent write in
/// this area (finish_support.rs, close.rs, test_runner.rs all abort the run
/// on a write failure here): losing the evidence log must never turn a red
/// into an error that hides which command failed, so a write failure is
/// swallowed and `None` returned — the caller's `failure_log` record key
/// stays `null`, the excerpt and the verdict are untouched.
pub(crate) fn write_failure_log(log_root: &Path, runner: &str, index: usize, full_output: &str) -> Option<String> {
    let rel = failure_log_relative(runner, index);
    write_text_atomic(&log_root.join(&rel), full_output).ok().map(|()| rel)
}

/// The D3 half of retention: a command that just passed leaves no evidence
/// behind of a failure that no longer reproduces. Best-effort, like
/// [`remove_file_if_exists`]; never touches the run's verdict.
pub(crate) fn clear_failure_log(log_root: &Path, runner: &str, index: usize) {
    remove_file_if_exists(&log_root.join(failure_log_relative(runner, index)));
}

pub(crate) fn retry_executable_busy<T>(mut spawn: impl FnMut() -> std::io::Result<T>) -> std::io::Result<T> {
    let mut attempt = 1;
    loop {
        match spawn() {
            Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy && attempt < 10 => {
                attempt += 1;
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            result => return result,
        }
    }
}

pub(crate) fn absent(e: &std::io::Error) -> bool {
    matches!(e.kind(), std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory)
}

pub(crate) fn strict_value(bytes: &[u8]) -> serde_json::Result<serde_json::Value> {
    serde_json::from_slice(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes))
}

pub(crate) fn strict_object(path: &std::path::Path) -> Result<Option<serde_json::Map<String, serde_json::Value>>, String> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if absent(&e) => return Ok(None),
        Err(e) => return Err(format!("cannot be read: {e}")),
    };
    let text = std::str::from_utf8(&bytes).map_err(|e| format!("is no text: {e}"))?;
    match strict_value(text.as_bytes()) {
        Ok(serde_json::Value::Object(map)) => Ok(Some(map)),
        Ok(_) => Err("is no JSON object".to_string()),
        Err(e) => Err(format!("is not JSON: {e}")),
    }
}
