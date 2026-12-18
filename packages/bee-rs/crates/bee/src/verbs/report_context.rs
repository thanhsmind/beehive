use crate::fsutil::{read_json, ReadJson};
use crate::hooks::session_preamble::PreambleLayer;
use crate::hooks::prompt_context::DEFAULT_HANDOFF_MARK;
use crate::hooks::session_close::{claude_projects_root, encode_project_dir, event_ms, js_date_parse, read_jsonl};
use crate::jsjson;
use crate::roots::{resolve_store_root_any as resolve_store_root, Roots};
use crate::verbs::{emit_no_root_error, emit_unsupported_root, record_timing};
use serde_json::{json, Map, Value};
use std::collections::HashSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

const CMD: &str = "report context";
const VALUE_FLAGS: [&str; 2] = ["since", "projects-dir"];
const REWORK_WINDOW_CALLS: usize = 40;
const REWORK_NEEDLES: [&str; 2] = ["cells reopen", "mailbox reflect"];
const HANDOFF_PROMPT_NEEDLES: [&str; 2] = ["handoff", "follow-up"];

struct Opts {
    values: Vec<(&'static str, String)>,
    json: bool,
    preamble: bool,
}

impl Opts {
    fn get(&self, name: &str) -> Option<&str> {
        self.values.iter().find(|(k, _)| *k == name).map(|(_, v)| v.as_str())
    }
}

fn parse(tokens: &[OsString]) -> Option<Opts> {
    let toks: Vec<&str> = tokens.iter().map(|t| t.to_str()).collect::<Option<_>>()?;
    let mut values: Vec<(&'static str, String)> = Vec::new();
    let mut json = false;
    let mut preamble = false;
    let mut i = 0;
    while i < toks.len() {
        let tok = toks[i];
        if tok == "--preamble" {
            preamble = true;
            i += 1;
            continue;
        }
        if tok == "--json" {
            json = true;
            i += 1;
            continue;
        }
        let body = tok.strip_prefix("--")?;
        let (name, inline) = match body.split_once('=') {
            Some((n, v)) => (n, Some(v)),
            None => (body, None),
        };
        let key = *VALUE_FLAGS.iter().find(|f| **f == name)?;
        let value = match inline {
            Some(v) => v.to_string(),
            None => {
                i += 1;
                toks.get(i)?.to_string()
            }
        };
        values.retain(|(k, _)| *k != key);
        values.push((key, value));
        i += 1;
    }
    Some(Opts { values, json, preamble })
}

pub fn try_native(args: &[OsString], t0: Instant) -> Option<ExitCode> {
    if args.first()?.to_str()? != "report" || args.get(1)?.to_str()? != "context" {
        return None;
    }
    let opts = parse(&args[2..])?;
    Some(run(&opts, t0))
}

#[derive(Debug)]
struct Fail {
    kind: &'static str,
    msg: String,
}

fn run(opts: &Opts, t0: Instant) -> ExitCode {
    let cwd = match std::env::current_dir() {
        Ok(c) => c,
        Err(e) => {
            return emit(Path::new("."), opts.json, &Fail { kind: "bad_cwd", msg: format!("bee {CMD}: {e}") }, t0)
        }
    };
    let root = match resolve_store_root(&cwd) {
        Roots::Ordinary(r) => r,
        Roots::Unsupported(why) => return emit_unsupported_root(&cwd, CMD, opts.json, t0, &why),
        Roots::None => return emit_no_root_error(&cwd, CMD, opts.json, t0),
    };
    if opts.preamble {
        let report = preamble_report(&root);
        if opts.json {
            println!("{}", jsjson::stringify_pretty(&report.to_json()));
        } else {
            println!("{}", report.to_text());
        }
        record_timing(&root, CMD, t0, true);
        return ExitCode::SUCCESS;
    }
    let control = crate::hooks::session_init::control_root_for(&root);
    match measure(&control, opts) {
        Ok(stats) => {
            if opts.json {
                println!("{}", jsjson::stringify_pretty(&render_json(&stats)));
            } else {
                println!("{}", render_text(&stats));
            }
            record_timing(&root, CMD, t0, true);
            ExitCode::SUCCESS
        }
        Err(f) => emit(&root, opts.json, &f, t0),
    }
}

fn emit(root: &Path, use_json: bool, f: &Fail, t0: Instant) -> ExitCode {
    if use_json {
        println!("{}", jsjson::stringify(&json!({"error": f.msg, "kind": f.kind})));
    } else {
        eprintln!("{}", f.msg);
    }
    record_timing(root, CMD, t0, false);
    ExitCode::FAILURE
}

fn measure(control: &Path, opts: &Opts) -> Result<Stats, Fail> {
    let since_ms = match opts.get("since") {
        Some(raw) => Some(js_date_parse(raw).ok_or_else(|| Fail {
            kind: "bad_time",
            msg: format!(
                "bee {CMD}: refused — --since {raw:?} is not an ISO-8601 timestamp. FIX: pass a value like 2026-10-23T01:00:00Z."
            ),
        })?),
        None => None,
    };
    let dir = match opts.get("projects-dir") {
        Some(raw) => PathBuf::from(raw),
        None => claude_projects_root().join(encode_project_dir(&control.to_string_lossy())),
    };
    if !dir.is_dir() {
        return Err(Fail {
            kind: "projects_dir_not_found",
            msg: format!(
                "bee {CMD}: refused — {} is not a directory. FIX: pass --projects-dir <path> naming the folder that holds the session transcripts.",
                dir.display()
            ),
        });
    }
    let claimed = claimed_session_ids(control);
    let mark = handoff_mark(control);
    let sessions: Vec<Session> = leader_transcripts(&dir, &claimed)
        .iter()
        .map(|path| parse_session(&read_jsonl(path), since_ms))
        .collect();
    Ok(aggregate(&sessions, mark))
}

fn handoff_mark(control: &Path) -> u64 {
    match read_json(&control.join(".bee").join("config.json")) {
        ReadJson::Parsed(cfg) => match cfg.get("handoff_context_tokens") {
            Some(Value::Number(n)) => n.as_u64().unwrap_or(DEFAULT_HANDOFF_MARK),
            _ => DEFAULT_HANDOFF_MARK,
        },
        _ => DEFAULT_HANDOFF_MARK,
    }
}

fn stem(path: &Path) -> Option<String> {
    path.file_stem().map(|s| s.to_string_lossy().into_owned())
}

fn claimed_session_ids(control: &Path) -> HashSet<String> {
    let Ok(entries) = std::fs::read_dir(control.join(".bee").join("mailbox")) else { return HashSet::new() };
    entries
        .flatten()
        .filter_map(|job| match read_json(&job.path().join("activity.json")) {
            ReadJson::Parsed(activity) => activity
                .get("transcript_path")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .and_then(|p| stem(Path::new(p))),
            _ => None,
        })
        .collect()
}

fn leader_transcripts(dir: &Path, claimed: &HashSet<String>) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut paths: Vec<PathBuf> = entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "jsonl"))
        .filter(|p| stem(p).is_some_and(|s| !claimed.contains(&s)))
        .collect();
    paths.sort();
    paths
}

#[derive(Debug, Default)]
struct Call {
    context: u64,
    bash: Vec<String>,
}

#[derive(Debug, Default)]
struct Session {
    first_prompt: Option<String>,
    calls: Vec<Call>,
}

#[derive(Debug, PartialEq)]
struct Stats {
    sessions: usize,
    calls: usize,
    mean_context: u64,
    p90_context: u64,
    handoff_mark: u64,
    above_mark_calls: usize,
    above_mark_share: Option<f64>,
    handoff_started_sessions: usize,
    rework_commands: usize,
}

fn token(usage: &Value, key: &str) -> u64 {
    usage.get(key).and_then(Value::as_u64).unwrap_or(0)
}

fn message_text(ev: &Value) -> Option<String> {
    match ev.get("message")?.get("content")? {
        Value::String(s) => Some(s.clone()),
        Value::Array(blocks) => {
            let parts: Vec<&str> = blocks
                .iter()
                .filter(|b| b.get("type").and_then(Value::as_str) == Some("text"))
                .filter_map(|b| b.get("text").and_then(Value::as_str))
                .collect();
            (!parts.is_empty()).then(|| parts.join("\n"))
        }
        _ => None,
    }
}

fn bash_commands(ev: &Value) -> Vec<String> {
    let Some(blocks) = ev.get("message").and_then(|m| m.get("content")).and_then(Value::as_array) else {
        return Vec::new();
    };
    blocks
        .iter()
        .filter(|b| b.get("type").and_then(Value::as_str) == Some("tool_use"))
        .filter(|b| b.get("name").and_then(Value::as_str) == Some("Bash"))
        .filter_map(|b| b.get("input")?.get("command")?.as_str().map(str::to_string))
        .collect()
}

fn parse_session(events: &[Value], since_ms: Option<f64>) -> Session {
    let mut session = Session::default();
    let mut index: Vec<String> = Vec::new();
    for ev in events {
        if since_ms.is_some_and(|s| !event_ms(ev).is_some_and(|t| t >= s)) {
            continue;
        }
        match ev.get("type").and_then(Value::as_str) {
            Some("user") => {
                if session.first_prompt.is_none() && ev.get("isMeta").and_then(Value::as_bool) != Some(true) {
                    session.first_prompt = message_text(ev).filter(|t| !t.trim().is_empty());
                }
            }
            Some("assistant") => {
                let Some(message) = ev.get("message") else { continue };
                if message.get("model").and_then(Value::as_str) == Some("<synthetic>") {
                    continue;
                }
                let Some(usage) = message.get("usage").filter(|u| u.is_object()) else { continue };
                let context = token(usage, "input_tokens")
                    + token(usage, "cache_creation_input_tokens")
                    + token(usage, "cache_read_input_tokens");
                let id = message.get("id").and_then(Value::as_str).map(str::to_string);
                let pos = match id.as_ref().and_then(|i| index.iter().position(|k| k == i)) {
                    Some(pos) => pos,
                    None => {
                        index.push(id.unwrap_or_else(|| format!("#{}", index.len())));
                        session.calls.push(Call { context, bash: Vec::new() });
                        session.calls.len() - 1
                    }
                };
                session.calls[pos].bash.extend(bash_commands(ev));
            }
            _ => {}
        }
    }
    session.calls.retain(|c| c.context > 0);
    session
}

fn p90(sorted: &[u64]) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    let rank = (sorted.len() * 9).div_ceil(10);
    sorted[rank.saturating_sub(1)]
}

fn handoff_started(session: &Session) -> bool {
    session.first_prompt.as_ref().is_some_and(|p| {
        let lower = p.to_lowercase();
        HANDOFF_PROMPT_NEEDLES.iter().any(|n| lower.contains(n))
    })
}

fn rework_in_first_calls(session: &Session) -> usize {
    session
        .calls
        .iter()
        .take(REWORK_WINDOW_CALLS)
        .flat_map(|c| c.bash.iter())
        .filter(|cmd| REWORK_NEEDLES.iter().any(|n| cmd.contains(n)))
        .count()
}

fn aggregate(sessions: &[Session], mark: u64) -> Stats {
    let live: Vec<&Session> = sessions.iter().filter(|s| !s.calls.is_empty()).collect();
    let mut contexts: Vec<u64> = live.iter().flat_map(|s| s.calls.iter().map(|c| c.context)).collect();
    contexts.sort_unstable();
    let total: u64 = contexts.iter().sum();
    let above: Vec<u64> = contexts.iter().copied().filter(|c| mark > 0 && *c >= mark).collect();
    let above_sum: u64 = above.iter().sum();
    let started: Vec<&&Session> = live.iter().filter(|s| handoff_started(s)).collect();
    Stats {
        sessions: live.len(),
        calls: contexts.len(),
        mean_context: if contexts.is_empty() { 0 } else { (total as f64 / contexts.len() as f64).round() as u64 },
        p90_context: p90(&contexts),
        handoff_mark: mark,
        above_mark_calls: above.len(),
        above_mark_share: (mark > 0 && total > 0).then(|| above_sum as f64 / total as f64),
        handoff_started_sessions: started.len(),
        rework_commands: started.iter().map(|s| rework_in_first_calls(s)).sum(),
    }
}

fn share_text(share: Option<f64>) -> String {
    share.map_or_else(|| "n/a (mark is 0)".to_string(), |s| format!("{:.1}%", s * 100.0))
}

fn render_text(s: &Stats) -> String {
    [
        format!("Leader sessions: {}", s.sessions),
        format!("Calls: {}", s.calls),
        format!("Context per call: mean {} | p90 {}", s.mean_context, s.p90_context),
        format!(
            "Above the handoff mark ({}): {} of summed context, {} calls",
            s.handoff_mark,
            share_text(s.above_mark_share),
            s.above_mark_calls
        ),
        format!(
            "Handoff-started sessions: {} | rework commands in their first {REWORK_WINDOW_CALLS} calls: {}",
            s.handoff_started_sessions, s.rework_commands
        ),
    ]
    .join("\n")
}

fn render_json(s: &Stats) -> Value {
    let mut m = Map::new();
    m.insert("sessions".into(), Value::from(s.sessions));
    m.insert("calls".into(), Value::from(s.calls));
    m.insert("mean_context".into(), Value::from(s.mean_context));
    m.insert("p90_context".into(), Value::from(s.p90_context));
    m.insert("handoff_mark".into(), Value::from(s.handoff_mark));
    m.insert("above_mark_calls".into(), Value::from(s.above_mark_calls));
    m.insert("above_mark_share".into(), s.above_mark_share.map_or(Value::Null, Value::from));
    m.insert("handoff_started_sessions".into(), Value::from(s.handoff_started_sessions));
    m.insert("rework_commands".into(), Value::from(s.rework_commands));
    Value::Object(m)
}

const PROBES_JSON: &str = include_str!("../../tests/fixtures/preamble_probes.json");

struct Probe {
    question: String,
    verb: String,
}

fn load_probes(raw: &str) -> Vec<Probe> {
    let Ok(Value::Array(items)) = serde_json::from_str::<Value>(raw) else { return Vec::new() };
    items
        .iter()
        .filter_map(|item| {
            Some(Probe {
                question: item.get("question")?.as_str()?.to_string(),
                verb: item.get("verb")?.as_str()?.to_string(),
            })
        })
        .collect()
}

fn verb_in_text(text: &str, verb: &str) -> bool {
    let spoken = verb.replace('.', " ");
    if text.contains(&format!("bee {spoken}")) {
        return true;
    }
    let Some((head, rest)) = verb.split_once('.') else {
        return text.lines().any(|l| l.trim() == verb);
    };
    let rest = rest.replace('.', " ");
    text.lines().any(|l| {
        l.strip_prefix(&format!("{head}: "))
            .is_some_and(|items| items.split(", ").any(|item| item == rest))
    })
}

fn markdown_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            markdown_files(&path, out);
        } else if path.extension().is_some_and(|x| x == "md") {
            out.push(path);
        }
    }
}

fn corpus(root: &Path, dirs: &[&str], files: &[&str]) -> String {
    let mut paths: Vec<PathBuf> = Vec::new();
    for dir in dirs {
        markdown_files(&root.join(dir), &mut paths);
    }
    paths.extend(files.iter().map(|f| root.join(f)));
    paths.iter().filter_map(|p| std::fs::read_to_string(p).ok()).collect::<Vec<_>>().join("\n")
}

fn tokens_of(bytes: usize) -> usize {
    bytes / 4
}

struct LayerSize {
    layer: &'static str,
    bytes: usize,
    tokens: usize,
}

struct ModeHits {
    mode: &'static str,
    layers: Vec<&'static str>,
    bytes: usize,
    tokens: usize,
    hits: usize,
    rendered_hits: usize,
}

struct ProbeRow {
    question: String,
    verb: String,
    full_rendered: bool,
    layered_rendered: bool,
    via_route: bool,
    via_knowledge: bool,
}

struct PreambleReport {
    layers: Vec<LayerSize>,
    modes: Vec<ModeHits>,
    probes: Vec<ProbeRow>,
}

fn render_layers(root: &Path, layers: &[PreambleLayer]) -> String {
    crate::hooks::session_preamble::build_session_preamble_layered(root, None, None, "claude", usize::MAX, Some(layers))
}

fn preamble_report_with(root: &Path, probes: &[Probe]) -> PreambleReport {
    let mut layers: Vec<LayerSize> = Vec::new();
    let mut renders: Vec<String> = Vec::new();
    let mut previous = 0usize;
    for upto in 1..=PreambleLayer::ALL.len() {
        let text = render_layers(root, &PreambleLayer::ALL[..upto]);
        let delta = text.len().saturating_sub(previous);
        layers.push(LayerSize { layer: PreambleLayer::ALL[upto - 1].name(), bytes: delta, tokens: tokens_of(delta) });
        previous = text.len();
        renders.push(text);
    }
    let full_text = renders[3].clone();
    let layered_text = renders[2].clone();
    let knowledge = corpus(root, &["docs/knowledge"], &[]);
    let routed = corpus(root, &[".bee/playbooks"], &[".bee/LEADER.md", "LEADER.md"]);
    let rows: Vec<ProbeRow> = probes
        .iter()
        .map(|p| {
            let spoken = format!("bee {}", p.verb.replace('.', " "));
            ProbeRow {
                question: p.question.clone(),
                verb: p.verb.clone(),
                full_rendered: verb_in_text(&full_text, &p.verb),
                layered_rendered: verb_in_text(&layered_text, &p.verb),
                via_route: routed.contains(&spoken),
                via_knowledge: knowledge.contains(&spoken),
            }
        })
        .collect();
    let mode = |mode: &'static str, set: &[PreambleLayer], text: &str, rendered: fn(&ProbeRow) -> bool| ModeHits {
        mode,
        layers: set.iter().map(|l| l.name()).collect(),
        bytes: text.len(),
        tokens: tokens_of(text.len()),
        hits: rows.iter().filter(|r| rendered(r) || r.via_route || r.via_knowledge).count(),
        rendered_hits: rows.iter().filter(|r| rendered(r)).count(),
    };
    let modes = vec![
        mode("full", &PreambleLayer::ALL, &full_text, |r| r.full_rendered),
        mode("layered", &PreambleLayer::DEFAULT, &layered_text, |r| r.layered_rendered),
    ];
    PreambleReport { layers, modes, probes: rows }
}

fn preamble_report(root: &Path) -> PreambleReport {
    preamble_report_with(root, &load_probes(PROBES_JSON))
}

impl PreambleReport {
    fn to_json(&self) -> Value {
        json!({
            "layers": self.layers.iter().map(|l| json!({"layer": l.layer, "bytes": l.bytes, "tokens": l.tokens})).collect::<Vec<_>>(),
            "modes": self.modes.iter().map(|m| json!({
                "mode": m.mode,
                "layers": m.layers,
                "bytes": m.bytes,
                "tokens": m.tokens,
                "probes": self.probes.len(),
                "hits": m.hits,
                "rendered_hits": m.rendered_hits,
            })).collect::<Vec<_>>(),
            "probes": self.probes.iter().map(|p| json!({
                "question": p.question,
                "verb": p.verb,
                "full_rendered": p.full_rendered,
                "layered_rendered": p.layered_rendered,
                "via_route": p.via_route,
                "via_knowledge": p.via_knowledge,
            })).collect::<Vec<_>>(),
        })
    }

    fn to_text(&self) -> String {
        let mut out: Vec<String> = vec!["Preamble size per layer (tokens = bytes/4):".to_string()];
        for l in &self.layers {
            out.push(format!("  {}: {} bytes, ~{} tokens", l.layer, l.bytes, l.tokens));
        }
        out.push(format!("Retrieval probes ({}):", self.probes.len()));
        for m in &self.modes {
            out.push(format!(
                "  {} [{}]: {} bytes, ~{} tokens, {}/{} found ({} in the rendered text)",
                m.mode,
                m.layers.join(","),
                m.bytes,
                m.tokens,
                m.hits,
                self.probes.len(),
                m.rendered_hits
            ));
        }
        out.join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assistant(id: &str, context: u64, bash: Option<&str>) -> String {
        let mut content = vec![json!({"type": "text", "text": "step"})];
        if let Some(cmd) = bash {
            content.push(json!({"type": "tool_use", "name": "Bash", "input": {"command": cmd}}));
        }
        json!({
            "type": "assistant",
            "message": {
                "id": id,
                "model": "claude-opus",
                "content": content,
                "usage": {
                    "input_tokens": 1000,
                    "cache_creation_input_tokens": 2000,
                    "cache_read_input_tokens": context - 3000,
                    "output_tokens": 99_999
                }
            }
        })
        .to_string()
    }

    fn user(text: &str) -> String {
        json!({"type": "user", "message": {"content": text}}).to_string()
    }

    fn handoff_leader() -> String {
        let mut lines = vec![user("Continue from the handoff record.")];
        for i in 1..=42u64 {
            let context = if i == 2 { 150_000 } else { 10_000 };
            let bash = match i {
                1 => Some("bee cells reopen lcx-1 --reason early"),
                41 => Some("bee cells reopen lcx-2 --reason late"),
                _ => None,
            };
            lines.push(assistant(&format!("a{i}"), context, bash));
        }
        lines.join("\n")
    }

    fn plain_leader() -> String {
        [user("Fix the parser."), assistant("b1", 50_000, None), assistant("b2", 130_000, None)].join("\n")
    }

    fn worker() -> String {
        [user("Do the cell."), assistant("w1", 900_000, Some("bee cells reopen lcx-3"))].join("\n")
    }

    fn measure_fixtures() -> Stats {
        let tmp = tempfile::tempdir().unwrap();
        let control = tmp.path().join("control");
        let projects = tmp.path().join("projects");
        let job = control.join(".bee").join("mailbox").join("job-1");
        std::fs::create_dir_all(&job).unwrap();
        std::fs::create_dir_all(&projects).unwrap();
        let worker_path = projects.join("worker-sess.jsonl");
        std::fs::write(
            job.join("activity.json"),
            json!({"transcript_path": worker_path.to_string_lossy()}).to_string(),
        )
        .unwrap();
        std::fs::write(projects.join("leader-a.jsonl"), handoff_leader()).unwrap();
        std::fs::write(projects.join("leader-b.jsonl"), plain_leader()).unwrap();
        std::fs::write(&worker_path, worker()).unwrap();
        let opts = Opts { values: vec![("projects-dir", projects.to_string_lossy().into_owned())], json: false, preamble: false };
        measure(&control, &opts).unwrap_or_else(|f| panic!("{}", f.msg))
    }

    fn preamble_repo() -> tempfile::TempDir {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join(".bee")).unwrap();
        std::fs::write(
            tmp.path().join(".bee/onboarding.json"),
            format!(r#"{{"bee_version":"{}"}}"#, crate::version::BEE_VERSION),
        )
        .unwrap();
        std::fs::write(tmp.path().join(".bee/state.json"), r#"{"phase":"idle"}"#).unwrap();
        tmp
    }

    #[test]
    fn preamble_probe_fixture_names_twenty_verbs_the_catalog_knows() {
        let probes = load_probes(PROBES_JSON);
        assert_eq!(probes.len(), 20);
        let names: Vec<&str> = crate::catalog::entries().iter().map(|e| e.name.as_str()).collect();
        for p in &probes {
            assert!(names.contains(&p.verb.as_str()), "{} is not a catalog verb", p.verb);
            assert!(!p.question.is_empty());
        }
    }

    #[test]
    fn preamble_report_has_a_size_row_per_layer_and_hits_for_both_modes() {
        let tmp = preamble_repo();
        let report = preamble_report(tmp.path());
        let layers: Vec<&str> = report.layers.iter().map(|l| l.layer).collect();
        assert_eq!(layers, vec!["core", "project", "task", "reference"]);
        for l in &report.layers {
            assert_eq!(l.tokens, l.bytes / 4);
        }
        let reference = report.layers.iter().find(|l| l.layer == "reference").unwrap();
        assert!(reference.bytes > 1000, "{}", reference.bytes);
        let modes: Vec<&str> = report.modes.iter().map(|m| m.mode).collect();
        assert_eq!(modes, vec!["full", "layered"]);
        let (full, layered) = (&report.modes[0], &report.modes[1]);
        assert!(full.bytes > layered.bytes);
        assert_eq!(full.rendered_hits, 20);
        assert_eq!(layered.rendered_hits, full.rendered_hits);
        assert!(layered.hits >= layered.rendered_hits);
        let value = report.to_json();
        assert_eq!(value["probes"].as_array().unwrap().len(), 20);
        assert_eq!(value["modes"][0]["probes"], 20);
        assert!(value["layers"][0]["tokens"].is_u64());
        let text = report.to_text();
        assert!(text.contains("reference:") && text.contains("full [") && text.contains("layered ["), "{text}");
    }

    #[test]
    fn preamble_probe_finds_a_verb_through_knowledge_or_route_text() {
        let tmp = preamble_repo();
        std::fs::create_dir_all(tmp.path().join("docs/knowledge/areas")).unwrap();
        std::fs::write(tmp.path().join("docs/knowledge/areas/a.md"), "Run `bee cells claim` first.").unwrap();
        std::fs::create_dir_all(tmp.path().join(".bee/playbooks")).unwrap();
        std::fs::write(tmp.path().join(".bee/playbooks/p.md"), "then bee worktree merge").unwrap();
        let probes = vec![
            Probe { question: "q1".into(), verb: "cells.claim".into() },
            Probe { question: "q2".into(), verb: "worktree.merge".into() },
        ];
        let report = preamble_report_with(tmp.path(), &probes);
        assert!(report.probes[0].via_knowledge && !report.probes[0].via_route);
        assert!(report.probes[1].via_route && !report.probes[1].via_knowledge);
        assert_eq!(report.modes[1].hits, 2);
    }

    #[test]
    fn verb_in_text_reads_grouped_names_and_spoken_commands() {
        assert!(verb_in_text("cells: claim, cap", "cells.claim"));
        assert!(!verb_in_text("cells: claim-next, cap", "cells.claim"));
        assert!(verb_in_text("use bee cells claim now", "cells.claim"));
        assert!(verb_in_text("status\ntest", "test"));
        assert!(!verb_in_text("status", "test"));
    }

    #[test]
    fn report_context_parse_accepts_the_preamble_flag() {
        let toks: Vec<OsString> = ["--preamble", "--json"].iter().map(OsString::from).collect();
        let opts = parse(&toks).unwrap();
        assert!(opts.preamble && opts.json);
    }

    #[test]
    fn the_project_layer_gates_standard_commands_and_doc_links() {
        let tmp = preamble_repo();
        std::fs::write(
            tmp.path().join(".bee/config.json"),
            r#"{"commands":{"test":"npm test"},"doc_viewer":{"base_url":"http://host:7700","project":"p"}}"#,
        )
        .unwrap();
        let without = render_layers(tmp.path(), &[PreambleLayer::Core, PreambleLayer::Task]);
        assert!(!without.contains("### Standard commands"), "{without}");
        assert!(!without.contains("### Doc links"), "{without}");
        let with = render_layers(tmp.path(), &PreambleLayer::DEFAULT);
        assert!(with.contains("### Standard commands"), "{with}");
        assert!(with.contains("### Doc links"), "{with}");
        assert!(with.len() > without.len());
    }

    #[test]
    fn the_preamble_measure_renders_its_own_layer_sets_whatever_the_repo_config_lists() {
        for listed in [r#"["core"]"#, r#"["core","project","task","reference"]"#] {
            let tmp = preamble_repo();
            std::fs::write(tmp.path().join(".bee/config.json"), format!(r#"{{"preamble":{{"layers":{listed}}}}}"#))
                .unwrap();
            let report = preamble_report(tmp.path());
            let (full, layered) = (&report.modes[0], &report.modes[1]);
            assert_eq!(full.layers, vec!["core", "project", "task", "reference"], "{listed}");
            assert_eq!(layered.layers, vec!["core", "project", "task"], "{listed}");
            assert_eq!(full.rendered_hits, 20, "{listed}");
            assert_eq!(layered.rendered_hits, full.rendered_hits, "{listed}");
            assert!(layered.bytes < full.bytes, "{listed}");
            let reference = report.layers.iter().find(|l| l.layer == "reference").unwrap();
            assert!(reference.bytes > 1000, "{listed}: {}", reference.bytes);
        }
    }

    #[test]
    fn report_context_counts_only_the_leader_transcripts() {
        let stats = measure_fixtures();
        assert_eq!(stats.sessions, 2);
        assert_eq!(stats.calls, 44);
        assert_eq!(stats.p90_context, 10_000);
    }

    #[test]
    fn report_context_mean_comes_from_message_usage() {
        let stats = measure_fixtures();
        assert_eq!(stats.mean_context, 16_818);
    }

    #[test]
    fn report_context_above_mark_calls_land_in_the_share() {
        let stats = measure_fixtures();
        assert_eq!(stats.handoff_mark, 120_000);
        assert_eq!(stats.above_mark_calls, 2);
        let share = stats.above_mark_share.unwrap();
        assert!((share - 280_000.0 / 740_000.0).abs() < 1e-9);
    }

    #[test]
    fn report_context_counts_reopen_inside_the_first_40_calls_only() {
        let stats = measure_fixtures();
        assert_eq!(stats.handoff_started_sessions, 1);
        assert_eq!(stats.rework_commands, 1);
    }
}
