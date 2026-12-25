use crate::hooks::adapter::HookContext;
use serde_json::Value;

const PHRASES: &[&str] = &[
    "open a new session",
    "start a new session",
    "open a fresh session",
    "start a fresh session",
    "new chat",
    "run /clear",
    "type /clear",
    "please run",
    "you can run",
    "you need to run",
    "you should run",
    "can you run",
    "then run",
    "mở session mới",
    "mở một session mới",
    "mở phiên mới",
    "tạo session mới",
    "bắt đầu session mới",
    "mở chat mới",
    "hãy chạy",
    "anh chạy",
    "bạn chạy",
    "chị chạy",
    "vui lòng chạy",
];

pub(crate) enum OwnerAskOutcome {
    Pass,
    Advisory(String),
}

pub(crate) fn owner_ask_match(text: &str) -> Option<&'static str> {
    let lower = text.to_lowercase();
    PHRASES.iter().copied().find(|phrase| lower.contains(phrase))
}

fn advisory_line(phrase: &str) -> String {
    format!(
        "bee: the reply asks the owner to {phrase}. The owner never opens sessions; \
write the handoff with bee state handoff write and continue in this session."
    )
}

fn push_tool_result_texts(event: &Value, out: &mut Vec<String>) {
    let collect_blocks = |blocks: &[Value], out: &mut Vec<String>| {
        for block in blocks {
            if block.get("type").and_then(Value::as_str) == Some("tool_result") {
                out.push(super::claims::result_text(block.get("content")));
            }
        }
    };
    if let Some(content) = event.get("message").and_then(|m| m.get("content")).and_then(Value::as_array) {
        collect_blocks(content, out);
    }
    if let Some(content) = event.get("content").and_then(Value::as_array) {
        collect_blocks(content, out);
    }
    if let Some(content) = event.get("payload").and_then(|p| p.get("content")).and_then(Value::as_array) {
        collect_blocks(content, out);
    }
    if event.get("type").and_then(Value::as_str) == Some("tool_result") {
        out.push(super::claims::result_text(event.get("content")));
    }
    if let Some(payload) = event.get("payload") {
        match payload.get("type").and_then(Value::as_str) {
            Some("tool_result") => out.push(super::claims::result_text(payload.get("content"))),
            Some("function_call_output") => out.push(super::claims::result_text(payload.get("output"))),
            _ => {}
        }
    }
}

fn extract_owner_only_targets(text: &str, targets: &mut Vec<String>) {
    const PREFIX: &str = "[owner-only: ";
    let mut rest = text;
    while let Some(start) = rest.find(PREFIX) {
        let after = &rest[start + PREFIX.len()..];
        let Some(end) = after.find(']') else {
            break;
        };
        let target = after[..end].trim();
        if !target.is_empty() {
            targets.push(target.to_string());
        }
        rest = &after[end + 1..];
    }
}

fn collect_owner_only_targets(events: &[Value]) -> Vec<String> {
    let mut texts = Vec::new();
    for event in events {
        push_tool_result_texts(event, &mut texts);
    }
    let mut targets = Vec::new();
    for text in texts {
        extract_owner_only_targets(&text, &mut targets);
    }
    targets
}

fn reply_names_owner_only_target(reply: &str, events: &[Value]) -> bool {
    let targets = collect_owner_only_targets(events);
    if targets.is_empty() {
        return false;
    }
    let home = super::node_homedir();
    targets.iter().any(|target| {
        if reply.contains(target.as_str()) {
            return true;
        }
        if !home.is_empty()
            && let Some(rest) = target.strip_prefix(&home)
            && (rest.starts_with('/') || rest.starts_with('\\'))
        {
            return reply.contains(&format!("~{rest}"));
        }
        false
    })
}

pub(crate) fn evaluate_with(
    ctx: &HookContext,
    events: &[Value],
    is_herding_worker: bool,
) -> OwnerAskOutcome {
    if ctx.event != "Stop" {
        return OwnerAskOutcome::Pass;
    }
    if ctx.payload.get("stop_hook_active").and_then(Value::as_bool).unwrap_or(false) {
        return OwnerAskOutcome::Pass;
    }
    if is_herding_worker {
        return OwnerAskOutcome::Pass;
    }
    let text = super::last_turn_assistant_text(events);
    let Some(phrase) = owner_ask_match(&text) else {
        return OwnerAskOutcome::Pass;
    };
    if reply_names_owner_only_target(&text, events) {
        return OwnerAskOutcome::Pass;
    }
    OwnerAskOutcome::Advisory(advisory_line(phrase))
}

pub(crate) fn evaluate(ctx: &HookContext, events: &[Value]) -> OwnerAskOutcome {
    evaluate_with(ctx, events, crate::hooks::herding_worker_marker_set())
}
