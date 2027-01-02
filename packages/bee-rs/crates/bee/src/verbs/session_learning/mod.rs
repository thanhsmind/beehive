mod claims;
mod cost;
mod filter;
mod recall;
mod sources;
mod store;
pub(crate) mod verification;

use crate::fsutil::write_json_atomic;
use crate::jsjson;
use crate::roots::{resolve_store_root_worktree, RootsWt};
use crate::verbs::record_timing;
use crate::verbs::reservations::{keys_known, parse_flags, FlagV, Flags};
use serde_json::{json, Map, Value};
use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::Instant;

pub(super) const UPKEEP_FEATURE: &str = "session-learning";
const GUIDANCE: &str = include_str!("prompt.txt");
const ANSWER: &str = "To answer: reply in the chat with your own words. The leader logs them with `bee decisions log` for this feature and quotes them exactly.";

struct Config {
    enabled: bool,
    features: Vec<String>,
    max_bytes: usize,
}

fn config(main: &Path) -> Config {
    let value = crate::state::read_config_value(main);
    let block = value.get("session_learning");
    let field = |name: &str| block.and_then(|b| b.get(name));
    Config {
        enabled: field("enabled").and_then(Value::as_bool).unwrap_or(false),
        features: field("features")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|f| slug(f))
            .map(str::to_string)
            .collect(),
        max_bytes: field("max_packet_bytes")
            .and_then(Value::as_u64)
            .filter(|n| *n > 0)
            .map_or(sources::DEFAULT_MAX_BYTES, |n| n as usize),
    }
}

fn slug(feature: &str) -> bool {
    feature.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
        && feature.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn main_root(start: &Path) -> Option<PathBuf> {
    match resolve_store_root_worktree(start) {
        RootsWt::Go(roots) => Some(roots.main_root()),
        _ => None,
    }
}

fn delivered_words(root: &Path, feature: &str) -> Vec<recall::Confirmed> {
    let Some(main) = main_root(root) else { return Vec::new() };
    let config = config(&main);
    if !config.enabled || !config.features.iter().any(|f| f == feature) {
        return Vec::new();
    }
    let Ok(store) = store::load(&main, feature) else { return Vec::new() };
    recall::recall(&main, feature, &store).confirmed
}

pub(crate) fn secret_kind(line: &str) -> Option<&'static str> {
    filter::hit(line, true)
}

pub(crate) fn owner_words(root: &Path, feature: &str) -> Option<(String, Value)> {
    let confirmed = delivered_words(root, feature);
    Some((recall::block(&confirmed)?, serde_json::to_value(&confirmed).ok()?))
}

pub(crate) struct SessionsUpkeep {
    pub(crate) enabled: bool,
    pub(crate) last: Option<(String, String)>,
    pub(crate) due: Option<String>,
}

pub(crate) fn upkeep(root: &Path) -> SessionsUpkeep {
    let main = main_root(root).unwrap_or_else(|| root.to_path_buf());
    let config = config(&main);
    let mut out = SessionsUpkeep { enabled: config.enabled, last: None, due: None };
    if !config.enabled {
        return out;
    }
    for feature in &config.features {
        let store = match store::load(&main, feature) {
            Ok(store) => store,
            Err(why) => {
                eprintln!("bee upkeep due: warning: {why}");
                continue;
            }
        };
        if let Some(run) = store.runs.last() {
            let text = |key: &str| run.get(key).and_then(Value::as_str).unwrap_or_default().to_string();
            let at = text("at");
            if out.last.as_ref().is_none_or(|(newest, _)| *newest < at) {
                out.last = Some((at, format!("feature {feature}, packet {}", text("packet"))));
            }
        }
        if out.due.is_none() && sources::gather(&main, feature, &store, config.max_bytes).new {
            out.due = Some(feature.clone());
        }
    }
    out
}

struct Done {
    text: String,
    json: Map<String, Value>,
}

fn done(text: String, json: Value) -> Done {
    Done { text, json: json.as_object().cloned().unwrap_or_default() }
}

struct Pack {
    prompt: Option<PathBuf>,
    stale_only: bool,
    out: Done,
}

fn counts(map: &std::collections::BTreeMap<String, usize>) -> String {
    if map.is_empty() {
        return "none".to_string();
    }
    map.iter().map(|(k, v)| format!("{k} {v}")).collect::<Vec<_>>().join(", ")
}

fn pack(main: &Path, feature: &str) -> Result<Pack, String> {
    let store = store::load(main, feature)?;
    let gathered = sources::gather(main, feature, &store, config(main).max_bytes);
    let packet = gathered.packet;
    let mut info = json!({
        "feature": feature,
        "nothing_new": !gathered.new,
        "model_calls": 0,
        "skipped": packet.skipped,
        "dropped": packet.dropped,
        "filtered": packet.filtered,
        "left": packet.left,
        "unparseable": packet.unparseable,
        "rewritten": packet.rewritten,
    });
    let mut text = format!(
        "skipped: {}; dropped: {}; filtered: {}; left: {}; unparseable lines: {}; rewritten: {}",
        counts(&packet.skipped),
        counts(&packet.dropped),
        counts(&packet.filtered),
        counts(&packet.left),
        packet.unparseable,
        if packet.rewritten.is_empty() { "none".to_string() } else { packet.rewritten.join(", ") },
    );
    if !gathered.new {
        text = format!("nothing_new: {feature}; model_calls: 0\n{text}");
        return Ok(Pack { prompt: None, stale_only: false, out: done(text, info) });
    }
    let value = serde_json::to_value(&packet).map_err(|e| e.to_string())?;
    let packet_file = store::path(main, feature, ".packet.json");
    let prompt_file = store::path(main, feature, ".prompt.md");
    write_json_atomic(&packet_file, &value).map_err(|e| format!("cannot write {}: {e}", packet_file.display()))?;
    if !gathered.needs_model {
        info["stale_only"] = json!(true);
        info["stale"] = json!(packet.stale);
        info["packet_id"] = json!(packet.id);
        info["packet"] = json!(packet_file.display().to_string());
        text = format!(
            "no model needed for {feature}: {} stale proposal(s), no turn or record to read; model_calls: 0; run saves the marks\n{text}",
            packet.stale.len()
        );
        return Ok(Pack { prompt: None, stale_only: true, out: done(text, info) });
    }
    let shown = json!({
        "id": packet.id, "feature": feature, "sources": packet.sources, "left": packet.left,
    });
    let prompt = format!(
        "bee-session-learning/1 packet {}\n\n{}\n## Packet\n\n```json\n{}\n```\n",
        packet.id,
        GUIDANCE.replace("<feature>", feature),
        jsjson::stringify_pretty(&shown)
    );
    std::fs::write(&prompt_file, prompt).map_err(|e| format!("cannot write {}: {e}", prompt_file.display()))?;
    info["packet_id"] = json!(packet.id);
    info["sources"] = json!(packet.sources.len());
    info["packet"] = json!(packet_file.display().to_string());
    info["prompt"] = json!(prompt_file.display().to_string());
    text = format!(
        "packet {} for {feature}: {} source(s)\n{}\n{}\n{text}",
        packet.id,
        packet.sources.len(),
        packet_file.display(),
        prompt_file.display()
    );
    Ok(Pack { prompt: Some(prompt_file), stale_only: false, out: done(text, info) })
}

struct Call {
    job: Option<String>,
    wall_ms: Option<u64>,
}

fn save(main: &Path, feature: &str, reply: &str, call: Call) -> Result<Done, String> {
    let items = serde_json::from_str::<Value>(reply)
        .ok()
        .and_then(|v| v.get("items").and_then(Value::as_array).cloned())
        .ok_or_else(|| "the input is not a JSON object {\"items\": [...]}".to_string())?;
    let packet_file = store::path(main, feature, ".packet.json");
    let packet: sources::Packet = std::fs::read(&packet_file)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .filter(|p: &sources::Packet| p.schema == store::SCHEMA && p.feature == feature)
        .ok_or_else(|| format!("no valid packet at {}; run pack first", packet_file.display()))?;
    let before = store::load(main, feature)?;
    let confirmed = recall::recall(main, feature, &before).confirmed;
    let checked = claims::check(main, &packet, &confirmed, &before.proposals, &items);
    let at = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let accepted: Vec<Value> = checked
        .accepted
        .iter()
        .map(|p| {
            let mut p = p.clone();
            p["created_at"] = json!(at);
            p["packet"] = json!(packet.id);
            p
        })
        .collect();
    let run = json!({
        "at": at,
        "packet": packet.id,
        "job_id": call.job,
        "wall_ms": call.wall_ms,
        "accepted": accepted.len(),
        "refused_count": checked.refused.len(),
        "refused": checked.refused,
        "unknown": checked.unknown,
    });
    store::update(main, feature, packet.base_revision, |file| {
        file.marks.extend(packet.marks.clone());
        file.records_sent.extend(packet.records_sent.clone());
        for proposal in &mut file.proposals {
            if proposal.get("id").and_then(Value::as_str).is_some_and(|id| packet.stale.iter().any(|s| s == id)) {
                proposal["status"] = json!("stale");
            }
        }
        file.proposals.extend(accepted.clone());
        file.runs.push(run.clone());
    })?;

    let text_of = |v: &Value, key: &str| v.get(key).and_then(Value::as_str).unwrap_or_default().to_string();
    let mut lines = vec![format!(
        "saved: {} accepted, {} refused, {} unknown, {} stale",
        accepted.len(),
        checked.refused.len(),
        checked.unknown.len(),
        packet.stale.len()
    )];
    for p in &accepted {
        lines.push(format!("{} [{} {}] {}", text_of(p, "id"), text_of(p, "kind"), text_of(p, "action"), text_of(p, "claim")));
        for e in p.get("evidence").and_then(Value::as_array).into_iter().flatten() {
            lines.push(format!(
                "  \"{}\" — {} ({}, {})",
                text_of(e, "quote"),
                text_of(e, "id"),
                text_of(e, "origin"),
                text_of(e, "at")
            ));
        }
    }
    for r in &checked.refused {
        lines.push(format!("refused item {}: {}", r.get("item").and_then(Value::as_u64).unwrap_or(0), text_of(r, "reason")));
    }
    if !accepted.is_empty() {
        lines.push(ANSWER.to_string());
    }
    let after = store::load(main, feature)?;
    Ok(done(
        lines.join("\n"),
        json!({
            "feature": feature,
            "accepted": accepted,
            "refused": checked.refused,
            "unknown": checked.unknown,
            "stale": packet.stale,
            "answer": ANSWER,
            "cost": cost::cost(main, feature, &after),
        }),
    ))
}

fn output_of(command: &mut Command, input: &[u8]) -> Result<std::process::Output, String> {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot start the command: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(input).map_err(|e| format!("cannot send the input: {e}"))?;
    }
    child.wait_with_output().map_err(|e| format!("cannot wait for the command: {e}"))
}

fn last_json_block(text: &str) -> Option<&str> {
    let start = text.rfind("```json")? + "```json".len();
    let rest = &text[start..];
    rest.find("```").map(|end| rest[..end].trim())
}

fn model_turn(main: &Path, role: &str, prompt: &Path) -> Result<(String, Option<String>), String> {
    let exe = std::env::current_exe().map_err(|e| format!("cannot find the bee program: {e}"))?;
    let mut prepare = Command::new(exe);
    prepare.current_dir(main).args([
        "dispatch", "prepare", "--runtime", "claude", "--kind", "gather", "--role", role, "--feature", UPKEEP_FEATURE, "--json",
    ]);
    let prepared = output_of(&mut prepare, b"")?;
    let failed = |what: &str, out: &std::process::Output| {
        let err = String::from_utf8_lossy(&out.stderr);
        let said = if err.trim().is_empty() { String::from_utf8_lossy(&out.stdout) } else { err };
        format!("{what}: {}", said.trim().chars().take(400).collect::<String>())
    };
    if !prepared.status.success() {
        return Err(failed("dispatch prepare failed", &prepared));
    }
    let envelope: Value = serde_json::from_slice(&prepared.stdout).map_err(|e| format!("dispatch prepare gave no JSON: {e}"))?;
    if envelope.get("ok").and_then(Value::as_bool) == Some(false) {
        let said = |key: &str| envelope.get(key).and_then(Value::as_str).unwrap_or("none given");
        return Err(format!("dispatch prepare refused: {}; {}", said("reason"), said("fix")));
    }
    let payload = envelope.get("payload");
    let part = |key: &str| payload.and_then(|p| p.get(key)).and_then(Value::as_str);
    let (Some("Bash"), Some(command), Some(_)) = (envelope.get("tool").and_then(Value::as_str), part("command"), part("stdin")) else {
        return Err(format!(
            "role \"{role}\" does not give a Bash command that reads the prompt from stdin; set a role with a session or a command model"
        ));
    };
    let input = std::fs::read(prompt).map_err(|e| format!("cannot read {}: {e}", prompt.display()))?;
    let mut shell = Command::new("sh");
    shell.arg("-c").arg(command).current_dir(main);
    let ran = output_of(&mut shell, &input)?;
    if !ran.status.success() {
        return Err(failed("the model call failed", &ran));
    }
    let stdout = String::from_utf8_lossy(&ran.stdout).into_owned();
    let result = serde_json::from_str::<Value>(stdout.trim()).ok();
    let field = |key: &str| result.as_ref().and_then(|r| r.get(key)).and_then(Value::as_str);
    if let Some(outcome) = field("outcome").filter(|o| *o != "done") {
        return Err(format!("the model job ended {outcome}: {}", field("error").unwrap_or("no cause given")));
    }
    let report = field("report_path").and_then(|p| std::fs::read_to_string(main.join(p)).ok());
    let said = report
        .as_deref()
        .and_then(last_json_block)
        .or_else(|| field("summary").and_then(|s| last_json_block(s).or(Some(s))))
        .or_else(|| last_json_block(&stdout))
        .ok_or_else(|| "the model reply has no fenced json block".to_string())?;
    Ok((said.to_string(), field("job_id").map(str::to_string)))
}

fn run_pilot(main: &Path, feature: &str, role: &str) -> Result<Done, String> {
    let packed = pack(main, feature)?;
    if packed.stale_only {
        let mut saved = save(main, feature, r#"{"items":[]}"#, Call { job: None, wall_ms: None })?;
        saved.json.insert("model_calls".into(), json!(0));
        saved.text = format!("model_calls: 0\n{}", saved.text);
        return Ok(saved);
    }
    let Some(prompt) = packed.prompt else {
        let mut out = packed.out;
        out.json.insert("cost".into(), cost::cost(main, feature, &store::load(main, feature)?));
        return Ok(out);
    };
    let started = Instant::now();
    let (reply, job) = model_turn(main, role, &prompt)?;
    let wall_ms = Some(started.elapsed().as_millis() as u64);
    let mut saved = save(main, feature, &reply, Call { job, wall_ms })?;
    saved.json.insert("model_calls".into(), json!(1));
    saved.text = format!("model_calls: 1\n{}", saved.text);
    Ok(saved)
}

fn recall_verb(main: &Path, feature: &str) -> Result<Done, String> {
    let store = store::load(main, feature)?;
    let found = recall::recall(main, feature, &store);
    let block = recall::block(&found.confirmed).unwrap_or_else(|| "no confirmed owner words".to_string());
    Ok(done(
        format!("{block}\nunproven decision rows: {}", found.unproven),
        json!({
            "feature": feature,
            "confirmed": found.confirmed,
            "unproven": found.unproven,
            "cost": cost::cost(main, feature, &store),
        }),
    ))
}

fn value<'a>(flags: &'a Flags, name: &str) -> Option<&'a str> {
    match flags.get(name) {
        Some(FlagV::S(s)) if !s.is_empty() => Some(s),
        _ => None,
    }
}

fn dispatch(main: &Path, cwd: &Path, verb: &str, toks: &[&str]) -> Result<Done, String> {
    let (flags, _) = parse_flags(toks).ok_or_else(|| "cannot read the flags".to_string())?;
    let known: &[&str] = match verb {
        "save" => &["feature", "from"],
        "run" => &["feature", "role"],
        _ => &["feature"],
    };
    if !keys_known(&flags, known) {
        return Err(format!("unknown flag; {verb} takes --{} and --json", known.join(", --")));
    }
    let feature = value(&flags, "feature").filter(|f| slug(f)).ok_or_else(|| "--feature <slug> is required; a slug matches ^[a-z0-9][a-z0-9-]*$".to_string())?;
    match verb {
        "pack" => pack(main, feature).map(|p| p.out),
        "run" => run_pilot(main, feature, value(&flags, "role").unwrap_or("generation")),
        "save" => {
            let from = value(&flags, "from").ok_or_else(|| "--from <file> is required".to_string())?;
            let reply = std::fs::read_to_string(cwd.join(from)).map_err(|e| format!("cannot read {from}: {e}"))?;
            save(main, feature, &reply, Call { job: None, wall_ms: None })
        }
        _ => recall_verb(main, feature),
    }
}

pub fn try_native(args: &[OsString], t0: Instant) -> Option<ExitCode> {
    if args.first()?.to_str()? != "session-learning" {
        return None;
    }
    let verb = args.get(1)?.to_str()?;
    if !["pack", "run", "save", "recall"].contains(&verb) {
        return None;
    }
    let toks: Vec<&str> = args[2..].iter().map(|a| a.to_str()).collect::<Option<Vec<_>>>()?;
    if toks.contains(&"--help") {
        return None;
    }
    let as_json = toks.contains(&"--json");
    let cmd = format!("session-learning {verb}");
    let cwd = std::env::current_dir().ok()?;
    let main = match resolve_store_root_worktree(&cwd) {
        RootsWt::Go(roots) => roots.main_root(),
        RootsWt::Unsupported(why) => return Some(crate::verbs::emit_unsupported_root(&cwd, &cmd, as_json, t0, &why)),
        RootsWt::None => return Some(crate::verbs::emit_no_root_error(&cwd, &cmd, as_json, t0)),
    };
    let reply = dispatch(&main, &cwd, verb, &toks);
    let ok = reply.is_ok();
    match reply {
        Ok(out) if as_json => println!("{}", jsjson::stringify_pretty(&Value::Object(out.json))),
        Ok(out) => println!("{}", out.text),
        Err(why) => {
            let message = format!("bee {cmd}: {why}");
            if as_json {
                println!("{}", jsjson::stringify(&json!({"error": message})));
            } else {
                eprintln!("{message}");
            }
            crate::errors::note_refusal(&message);
        }
    }
    record_timing(&main, &cmd, t0, ok);
    Some(if ok { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}
