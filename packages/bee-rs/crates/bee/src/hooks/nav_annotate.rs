use crate::hooks::adapter::{bee_installed, read_hook_context};
use crate::hooks::Outcome;
use crate::verbs::nav::{hook_context, hook_wanted, Hit};
use serde_json::{json, Value};
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;
use std::sync::mpsc;
use std::time::{Duration, Instant};

const HOOK_NAME: &str = "nav-annotate";
const LIMIT: Duration = Duration::from_millis(400);
const SCANNED_LINES: usize = 2000;

pub fn run(_argv: &[String], stdin: &str) -> Outcome {
    if let Some(output) = evaluate(stdin, Instant::now()) {
        let _ = std::io::stdout().write_all(output.as_bytes());
    }
    Outcome::Done(ExitCode::SUCCESS)
}

fn evaluate(stdin: &str, started: Instant) -> Option<String> {
    let ctx = read_hook_context(HOOK_NAME, &[], stdin);
    let root = ctx.root.as_deref().filter(|root| ctx.event == "PostToolUse" && bee_installed(root))?;
    let tool = ctx.payload.get("tool_name").and_then(Value::as_str)?;
    let hits = hits(tool, ctx.payload.get("tool_input"), ctx.payload.get("tool_response")?, &ctx.cwd);
    if hits.is_empty() || !hook_wanted(root) {
        return None;
    }
    let (sender, receiver) = mpsc::channel();
    let cwd = ctx.cwd.clone();
    std::thread::spawn(move || sender.send(hook_context(&cwd, hits)));
    let context = receiver.recv_timeout(LIMIT.saturating_sub(started.elapsed())).ok()??;
    Some(json!({"hookSpecificOutput": {"hookEventName": "PostToolUse", "additionalContext": context}}).to_string())
}

fn hits(tool: &str, input: Option<&Value>, response: &Value, cwd: &Path) -> Vec<Hit> {
    let only = match tool {
        "Bash" => None,
        "Grep" => input.and_then(|i| i["path"].as_str()).filter(|path| cwd.join(path).is_file()),
        _ => return Vec::new(),
    };
    let text = response.as_str().or_else(|| ["stdout", "content", "output"].iter().find_map(|key| response[*key].as_str()));
    let lines = text.unwrap_or_default().lines().take(SCANNED_LINES);
    match only {
        Some(file) => lines.filter_map(|line| numbered(file, line)).collect(),
        None => lines.filter_map(located).collect(),
    }
}

fn numbered(file: &str, rest: &str) -> Option<Hit> {
    let (number, text) = rest.split_once(':')?;
    if !number.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let line = number.parse().ok().filter(|n| *n > 0)?;
    Some(Hit { file: file.to_string(), line, text: text.to_string() })
}

fn located(row: &str) -> Option<Hit> {
    row.match_indices(':').filter(|(colon, _)| *colon > 0).find_map(|(colon, _)| numbered(&row[..colon], &row[colon + 1..]))
}
