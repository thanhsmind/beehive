use super::citations::has_plain_evidence;
use super::is_turn_boundary;
use serde_json::Value;
use std::path::Path;

const AGREEMENT_PHRASES: &[&str] = &[
    "you're right",
    "you are right",
    "good idea",
    "great idea",
    "sounds good",
    "sounds right",
    "makes sense",
    "i agree",
    "agreed",
    "đúng rồi",
    "bạn đúng",
    "anh đúng",
    "chị đúng",
    "hợp lý",
    "đồng ý",
    "ý hay",
    "chuẩn rồi",
];

const CONDITIONAL_MARKERS: &[&str] = &[
    "checking",
    "check first",
    "kiểm tra trước",
    "để em kiểm tra",
    "để tôi kiểm tra",
];

const OPENING: &str = "bee: fix these findings from this turn.";

const REPLY_WITH_ONLY_THE_FIX: &str = "Reply with only the fix; the human already has the answer, so do not repeat it.";

pub(crate) fn one_message(findings: &[String]) -> Option<String> {
    (!findings.is_empty()).then(|| format!("{OPENING}\n- {}\n{REPLY_WITH_ONLY_THE_FIX}", findings.join("\n- ")))
}

const WARNING: &str = "this reply agrees with a proposal but shows no evidence — rule agents-verify-before-agreeing: check the key assumption, then name the `path:line` or the command that ran, or say \"checking first\".";

pub(crate) fn unverified_agreement_warning(root: &Path, events: &[Value]) -> Option<String> {
    let reply = last_turn_assistant_text(events);
    let text = reply.to_lowercase();
    let agrees = AGREEMENT_PHRASES.iter().any(|p| text.contains(p));
    let conditional = CONDITIONAL_MARKERS.iter().any(|m| text.contains(m));
    if !agrees || conditional || text.contains("[verified") {
        return None;
    }
    let cited = citation_gap(&text).is_none() || has_plain_evidence(root, &reply, events);
    (!cited).then(|| WARNING.to_string())
}

const UNCITED_WARNING: &str = "this reply reports checked results from tool calls but shows no evidence — rule agents-verify-before-agreeing: name a `path:line` or a command that ran beside each checked fact, or mark it [unverified].";

const NO_MARKER_WARNING: &str = "this reply lists Sources entries but no inline marker matches one — rule agents-verify-before-agreeing: put the [n] next to the claim it supports, with the same number as its Sources entry, or mark the claim [unverified].";

const NO_SOURCES_WARNING: &str = "this reply has inline [n] markers but no Sources entries — rule agents-verify-before-agreeing: add a Sources block under a Sources or Nguồn heading with one [n] entry for each marker, or mark the claim [unverified].";

const UNCITED_MIN_CHARS: usize = 400;

pub(crate) fn uncited_checked_reply_warning(root: &Path, events: &[Value]) -> Option<String> {
    let start = events.iter().rposition(is_turn_boundary).map_or(0, |i| i + 1);
    let turn = &events[start..];
    if !turn.iter().any(ran_tool_call) {
        return None;
    }
    let reply = last_turn_assistant_text(turn);
    let text = reply.to_lowercase();
    let unmarked = text
        .lines()
        .filter(|line| !line.contains("[unverified"))
        .collect::<Vec<_>>()
        .join("\n");
    let long = unmarked.chars().count() >= UNCITED_MIN_CHARS;
    if !long {
        return None;
    }
    let gap = citation_gap(&text)?;
    (!has_plain_evidence(root, &reply, events)).then(|| gap.to_string())
}

fn ran_tool_call(event: &Value) -> bool {
    match event.get("type").and_then(Value::as_str) {
        Some("assistant") => event
            .get("message")
            .and_then(|m| m.get("content"))
            .and_then(Value::as_array)
            .is_some_and(|blocks| blocks.iter().any(|b| b.get("type").and_then(Value::as_str) == Some("tool_use"))),
        Some("response_item") => event
            .get("payload")
            .and_then(|p| p.get("type"))
            .and_then(Value::as_str)
            .is_some_and(|t| t == "function_call"),
        _ => false,
    }
}

fn heading_tail(line: &str) -> Option<&str> {
    let t = line.trim().trim_start_matches(['#', '*', ' ']);
    ["sources", "nguồn"].iter().find_map(|word| {
        let end = t.char_indices().nth(word.chars().count()).map_or(t.len(), |(i, _)| i);
        if t[..end].to_lowercase() != *word {
            return None;
        }
        let rest = t[end..].trim_start_matches(['*', ' ']);
        if rest.is_empty() {
            return Some("");
        }
        rest.strip_prefix(':').map(|tail| tail.trim_start_matches(['*', ' ']))
    })
}

fn digits_of(s: &str) -> Option<&str> {
    (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())).then_some(s)
}

fn entry_of(line: &str) -> Option<(String, String)> {
    let mut t = line.trim();
    if let Some(rest) = t.strip_prefix(['-', '*', '+']) {
        t = rest.trim_start();
    }
    if let Some(after) = t.strip_prefix('[') {
        let (n, rest) = after.split_once(']')?;
        let rest = rest.strip_prefix(':').unwrap_or(rest);
        return digits_of(n).map(|n| (n.to_string(), rest.trim().to_string()));
    }
    let end = t.find(|c: char| !c.is_ascii_digit())?;
    let n = digits_of(&t[..end])?;
    let rest = t[end..].strip_prefix(['.', ')'])?;
    (rest.is_empty() || rest.starts_with(char::is_whitespace)).then(|| (n.to_string(), rest.trim().to_string()))
}

fn same_line_entries(tail: &str) -> Vec<(String, String)> {
    let mut marks: Vec<(usize, usize, &str)> = Vec::new();
    for (start, _) in tail.match_indices('[') {
        if let Some((n, _)) = tail[start + 1..].split_once(']')
            && let Some(n) = digits_of(n)
        {
            marks.push((start, start + n.len() + 2, n));
        }
    }
    marks
        .iter()
        .enumerate()
        .map(|(i, &(_, end, n))| {
            let stop = marks.get(i + 1).map_or(tail.len(), |m| m.0);
            let rest = tail[end..stop].trim_start_matches(':').trim().trim_end_matches(['·', ';', ',', '|', ' ']);
            (n.to_string(), rest.to_string())
        })
        .collect()
}

pub(crate) fn parse_sources(text: &str) -> (Vec<&str>, Vec<(String, String)>) {
    let mut in_sources = false;
    let mut reply_lines = Vec::new();
    let mut entries = Vec::new();
    for line in text.lines() {
        if in_sources {
            if let Some(entry) = entry_of(line) {
                entries.push(entry);
                continue;
            }
        } else if let Some(tail) = heading_tail(line) {
            in_sources = true;
            entries.extend(same_line_entries(tail));
            continue;
        }
        reply_lines.push(line);
    }
    (reply_lines, entries)
}

pub(crate) fn inline_numbers(line: &str) -> Vec<&str> {
    line.split('[')
        .skip(1)
        .filter_map(|part| part.split_once(']').map(|(inner, _)| inner))
        .filter(|inner| !inner.is_empty() && inner.bytes().all(|b| b.is_ascii_digit()))
        .collect()
}

fn citation_gap(text: &str) -> Option<&'static str> {
    let (reply_lines, entries) = parse_sources(text);
    let inline: Vec<&str> = reply_lines.iter().flat_map(|line| inline_numbers(line)).collect();
    if entries.is_empty() {
        return Some(if inline.is_empty() { UNCITED_WARNING } else { NO_SOURCES_WARNING });
    }
    (!entries.iter().any(|(n, _)| inline.contains(&n.as_str()))).then_some(NO_MARKER_WARNING)
}

const PRINCIPLE_WARNING: &str = "this routed reply names no bee-principle- slug and states no principle changed anything — rule agents-name-applied-principles: name each applied principle and the decision it changed, or say plainly that none did.";

const PLAYBOOK_WARNING: &str = "bee orient named a situation file and this turn never opened a playbooks/ file — open the situation whose triggers match and make the todo list from its numbered steps.";

const NO_PRINCIPLE_STATEMENTS: &[&str] = &["no principle", "không principle", "không có principle"];

#[derive(Default)]
struct TurnTools {
    orient_ids: Vec<String>,
    orient_without_id: bool,
    outputs: Vec<(String, String)>,
    opened_playbook: bool,
}

pub(crate) fn routed_reply_warnings(events: &[Value]) -> Vec<String> {
    let start = events.iter().rposition(is_turn_boundary).map_or(0, |i| i + 1);
    let turn = &events[start..];
    let mut tools = TurnTools::default();
    for event in turn {
        collect_tool_activity(event, &mut tools);
    }
    let orient_outputs: Vec<&str> = tools
        .outputs
        .iter()
        .filter(|(id, _)| tools.orient_ids.contains(id) || (id.is_empty() && tools.orient_without_id))
        .map(|(_, text)| text.as_str())
        .collect();
    let listed_principles = orient_outputs.iter().any(|t| t.contains("Principles (class="));
    let listed_situation = orient_outputs.iter().any(|t| t.lines().any(|l| l.trim_start().starts_with("situation:")));
    let text = last_turn_assistant_text(turn).to_lowercase();
    let names_principle =
        text.contains("bee-principle-") || NO_PRINCIPLE_STATEMENTS.iter().any(|s| text.contains(s));
    let mut warnings = Vec::new();
    if listed_principles && !names_principle {
        warnings.push(PRINCIPLE_WARNING.to_string());
    }
    if listed_situation && !tools.opened_playbook {
        warnings.push(PLAYBOOK_WARNING.to_string());
    }
    warnings
}

fn collect_tool_activity(event: &Value, tools: &mut TurnTools) {
    let ev_type = event.get("type").and_then(Value::as_str).unwrap_or("");
    match ev_type {
        "assistant" | "user" => {
            let blocks = event.get("message").and_then(|m| m.get("content")).and_then(Value::as_array);
            for block in blocks.into_iter().flatten() {
                match block.get("type").and_then(Value::as_str) {
                    Some("tool_use") => {
                        let id = block.get("id").and_then(Value::as_str).unwrap_or("");
                        let name = block.get("name").and_then(Value::as_str).unwrap_or("");
                        let input = block.get("input");
                        let arg = |k: &str| input.and_then(|i| i.get(k)).and_then(Value::as_str).unwrap_or("");
                        let path = if arg("file_path").is_empty() { arg("path") } else { arg("file_path") };
                        record_call(tools, id, name, arg("command"), path);
                    }
                    Some("tool_result") => {
                        let id = block.get("tool_use_id").and_then(Value::as_str).unwrap_or("");
                        tools.outputs.push((id.to_string(), result_text(block.get("content"))));
                    }
                    _ => {}
                }
            }
        }
        "response_item" => {
            let Some(payload) = event.get("payload") else { return };
            let id = payload.get("call_id").and_then(Value::as_str).unwrap_or("");
            match payload.get("type").and_then(Value::as_str) {
                Some("function_call") => {
                    let name = payload.get("name").and_then(Value::as_str).unwrap_or("");
                    let args = payload.get("arguments").and_then(Value::as_str).unwrap_or("");
                    record_call(tools, id, name, args, "");
                }
                Some("function_call_output") => {
                    tools.outputs.push((id.to_string(), result_text(payload.get("output"))));
                }
                _ => {}
            }
        }
        _ => {}
    }
}

fn record_call(tools: &mut TurnTools, id: &str, name: &str, command: &str, path: &str) {
    if command.contains("bee orient") && command.contains("--class") {
        if id.is_empty() {
            tools.orient_without_id = true;
        } else {
            tools.orient_ids.push(id.to_string());
        }
    }
    let reads_file = name == "Read" && path.contains("/playbooks/");
    let shows_file = command.contains("/playbooks/")
        && command.split(|c: char| !c.is_alphanumeric()).any(|w| matches!(w, "cat" | "sed" | "head"));
    tools.opened_playbook |= reads_file || shows_file;
}

pub(super) fn result_text(content: Option<&Value>) -> String {
    match content {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(blocks)) => {
            blocks.iter().filter_map(|b| b.get("text").and_then(Value::as_str)).collect::<Vec<_>>().join("\n")
        }
        Some(other) => other.to_string(),
        None => String::new(),
    }
}

pub(crate) fn last_turn_assistant_text(events: &[Value]) -> String {
    let mut texts: Vec<&str> = Vec::new();
    for event in events.iter().rev() {
        if is_turn_boundary(event) {
            break;
        }
        collect_assistant_text(event, &mut texts);
    }
    texts.join("\n")
}

fn collect_assistant_text<'a>(event: &'a Value, out: &mut Vec<&'a str>) {
    let ev_type = event.get("type").and_then(Value::as_str).unwrap_or("");
    let payload = event.get("payload");
    match ev_type {
        "assistant" => {
            let blocks = event.get("message").and_then(|m| m.get("content")).and_then(Value::as_array);
            out.extend(blocks.into_iter().flatten().filter_map(|b| text_of(b, &["text"])));
        }
        "response_item" => {
            let Some(payload) = payload else { return };
            if payload.get("type").and_then(Value::as_str) != Some("message")
                || payload.get("role").and_then(Value::as_str) != Some("assistant")
            {
                return;
            }
            match payload.get("content") {
                Some(Value::Array(blocks)) => {
                    out.extend(blocks.iter().filter_map(|b| text_of(b, &["output_text", "text"])));
                }
                Some(Value::String(s)) => out.push(s),
                _ => out.extend(payload.get("text").and_then(Value::as_str)),
            }
        }
        "event_msg" => {
            if let Some(p) = payload
                && p.get("type").and_then(Value::as_str) == Some("task_complete") {
                    out.extend(p.get("last_agent_message").and_then(Value::as_str));
                }
        }
        _ => {}
    }
}

fn text_of<'a>(block: &'a Value, kinds: &[&str]) -> Option<&'a str> {
    let kind = block.get("type").and_then(Value::as_str)?;
    kinds.contains(&kind).then(|| block.get("text").and_then(Value::as_str)).flatten()
}
