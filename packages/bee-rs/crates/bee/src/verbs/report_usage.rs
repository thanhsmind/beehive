use crate::hooks::session_close::{aggregate_usage, ModelAcc, claude_projects_root, event_ms, js_date_parse, ms_to_iso, read_jsonl};
use crate::fsutil::{read_json, ReadJson};
use crate::jsjson;
use crate::roots::{resolve_store_root_any as resolve_store_root, Roots};
use crate::verbs::{emit_no_root_error, emit_unsupported_root, record_timing};
use serde_json::{json, Map, Value};
use std::collections::HashSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

const CMD: &str = "report usage";
const SESSION_ENV: &str = "CLAUDE_CODE_SESSION_ID";
const ACCOUNTING_SOURCE: &str = "provider_telemetry";
const VALUE_FLAGS: [&str; 6] = ["session", "transcript", "corr", "since", "until", "task"];

struct Opts {
    values: Vec<(&'static str, String)>,
    json: bool,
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
    let mut i = 0;
    while i < toks.len() {
        let tok = toks[i];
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
    Some(Opts { values, json })
}

pub fn try_native(args: &[OsString], t0: Instant) -> Option<ExitCode> {
    if args.first()?.to_str()? != "report" || args.get(1)?.to_str()? != "usage" {
        return None;
    }
    let opts = parse(&args[2..])?;
    Some(run(&opts, t0))
}

fn run(opts: &Opts, t0: Instant) -> ExitCode {
    let cwd = match std::env::current_dir() {
        Ok(c) => c,
        Err(e) => return fail(Path::new("."), opts.json, "bad_cwd", format!("bee {CMD}: {e}"), t0),
    };
    let root = match resolve_store_root(&cwd) {
        Roots::Ordinary(r) => r,
        Roots::Unsupported(why) => {
            return emit_unsupported_root(&cwd, CMD, opts.json, t0, &why)
        }
        Roots::None => return emit_no_root_error(&cwd, CMD, opts.json, t0),
    };
    let now_ms = chrono::Utc::now().timestamp_millis() as f64;
    let control = crate::hooks::session_init::control_root_for(&root);
    let built = resolve_transcript(opts).and_then(|path| {
        let herded = herded_transcripts(&control, &path);
        build(&path, &herded, opts, now_ms)
    });
    match built {
        Ok(report) => {
            if opts.json {
                println!("{}", jsjson::stringify_pretty(&render_json(&report)));
            } else {
                println!("{}", render_text(&report));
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

fn fail(root: &Path, use_json: bool, kind: &'static str, msg: String, t0: Instant) -> ExitCode {
    emit(root, use_json, &Fail { kind, msg }, t0)
}

#[derive(Debug)]
struct Fail {
    kind: &'static str,
    msg: String,
}

fn resolve_transcript(opts: &Opts) -> Result<PathBuf, Fail> {
    if let Some(raw) = opts.get("transcript") {
        let path = PathBuf::from(raw);
        if !path.is_file() {
            return Err(Fail {
                kind: "transcript_not_found",
                msg: format!(
                    "bee {CMD}: refused — --transcript {} is not a readable file. FIX: name the session transcript JSONL that holds the task's events.",
                    path.display()
                ),
            });
        }
        return Ok(path);
    }
    let sid = opts
        .get("session")
        .map(str::to_string)
        .or_else(|| std::env::var(SESSION_ENV).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let Some(sid) = sid else {
        return Err(Fail {
            kind: "session_missing",
            msg: format!(
                "bee {CMD}: refused — no transcript to read: neither --transcript nor --session was given and {SESSION_ENV} is unset. FIX: pass --transcript <path> or --session <id>."
            ),
        });
    };
    find_session_transcript(&claude_projects_root(), &sid).ok_or_else(|| Fail {
        kind: "session_transcript_not_found",
        msg: format!(
            "bee {CMD}: refused — no {sid}.jsonl under {}. FIX: pass --transcript <path> or start the session through Claude Code, which writes that file.",
            claude_projects_root().display()
        ),
    })
}

pub(crate) fn find_session_transcript(projects_root: &Path, sid: &str) -> Option<PathBuf> {
    let wanted = format!("{sid}.jsonl");
    let mut dirs = vec![projects_root.to_path_buf()];
    let mut found: Vec<(PathBuf, f64)> = Vec::new();
    while let Some(dir) = dirs.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            let Ok(ft) = entry.file_type() else { continue };
            let path = entry.path();
            if ft.is_dir() {
                dirs.push(path);
            } else if ft.is_file() && entry.file_name().to_string_lossy() == wanted {
                let mtime = entry
                    .metadata()
                    .ok()
                    .and_then(|m| m.modified().ok())
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_secs_f64())
                    .unwrap_or(0.0);
                found.push((path, mtime));
            }
        }
    }
    found.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    found.into_iter().next().map(|(p, _)| p)
}

struct Row {
    model: String,
    input: f64,
    cache: f64,
    output: f64,
    total: f64,
    split: Split,
}

const SPLIT_KEYS: [&str; 5] = ["new_input", "cache_read", "cache_write", "model_turns", "tool_calls"];

type Split = [Option<f64>; 5];

fn add_split(into: &mut Split, from: Split) {
    for (sum, part) in into.iter_mut().zip(from) {
        *sum = sum.zip(part).map(|(a, b)| a + b);
    }
}

fn split_of(acc: &ModelAcc) -> Split {
    [
        (!acc.lacks_input).then_some(acc.input),
        (!acc.lacks_cache_read).then_some(acc.cache_read),
        (!acc.lacks_cache_write).then_some(acc.cache_write),
        Some(acc.turns as f64),
        acc.has_tool_source.then_some(acc.tool_calls as f64),
    ]
}

struct UsageReport {
    transcript: PathBuf,
    corr: Option<String>,
    task: Option<String>,
    start_ms: f64,
    end_ms: f64,
    rows: Vec<Row>,
    subagent_files: usize,
    herding_sessions: usize,
}

impl UsageReport {
    fn totals(&self) -> Row {
        let split = [(!self.rows.is_empty()).then_some(0.0); 5];
        let mut t = Row { model: String::new(), input: 0.0, cache: 0.0, output: 0.0, total: 0.0, split };
        for r in &self.rows {
            t.input += r.input;
            t.cache += r.cache;
            t.output += r.output;
            t.total += r.total;
            add_split(&mut t.split, r.split);
        }
        t
    }
}

fn bad_time(flag: &str, raw: &str) -> Fail {
    Fail {
        kind: "bad_time",
        msg: format!(
            "bee {CMD}: refused — --{flag} {raw:?} is not an ISO-8601 timestamp. FIX: pass a value like 2026-10-23T01:00:00Z."
        ),
    }
}

fn build(transcript: &Path, herded: &[PathBuf], opts: &Opts, now_ms: f64) -> Result<UsageReport, Fail> {
    let main_events = read_jsonl(transcript);
    let corr = opts.get("corr").map(str::to_string);
    let end_ms = match opts.get("until") {
        Some(raw) => js_date_parse(raw).ok_or_else(|| bad_time("until", raw))?,
        None => now_ms,
    };
    let start_ms = match opts.get("since") {
        Some(raw) => js_date_parse(raw).ok_or_else(|| bad_time("since", raw))?,
        None => corr
            .as_deref()
            .and_then(|c| corr_start_ms(&main_events, c))
            .or_else(|| main_events.iter().find_map(event_ms))
            .ok_or_else(|| Fail {
                kind: "empty_transcript",
                msg: format!(
                    "bee {CMD}: refused — {} holds no dated event, so no task window can be measured.",
                    transcript.display()
                ),
            })?,
    };
    if end_ms < start_ms {
        return Err(Fail {
            kind: "empty_window",
            msg: format!("bee {CMD}: refused — the window ends before it starts ({start_ms} > {end_ms})."),
        });
    }

    let mut rows: Vec<(String, Row)> = Vec::new();
    let mut subagent_files = 0usize;
    for (i, path) in std::iter::once(transcript).chain(herded.iter().map(PathBuf::as_path)).enumerate() {
        let events = if i == 0 { main_events.clone() } else { read_jsonl(path) };
        merge_into(&mut rows, &windowed(&events, start_ms, end_ms));
        for file in subagent_paths(path) {
            let events = read_jsonl(&file);
            if !events.is_empty() {
                subagent_files += 1;
            }
            merge_into(&mut rows, &windowed(&events, start_ms, end_ms));
        }
    }

    Ok(UsageReport {
        transcript: transcript.to_path_buf(),
        corr,
        task: opts.get("task").map(str::to_string),
        start_ms,
        end_ms,
        rows: rows.into_iter().map(|(_, r)| r).collect(),
        subagent_files,
        herding_sessions: herded.len(),
    })
}

fn herded_transcripts(control: &Path, leader: &Path) -> Vec<PathBuf> {
    let Some(leader_id) = leader.file_stem().map(|s| s.to_string_lossy().into_owned()) else { return Vec::new() };
    let Ok(entries) = std::fs::read_dir(control.join(".bee").join("mailbox")) else { return Vec::new() };
    let mut jobs: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    jobs.sort();
    let canonical = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    let mut seen: HashSet<PathBuf> = HashSet::from([canonical(leader)]);
    let mut paths: Vec<PathBuf> = Vec::new();
    for job in jobs {
        let ReadJson::Parsed(meta) = read_json(&job.join("job.json")) else { continue };
        if meta.get("leader_session").and_then(Value::as_str) != Some(leader_id.as_str()) {
            continue;
        }
        let ReadJson::Parsed(activity) = read_json(&job.join("activity.json")) else { continue };
        let Some(path) = activity
            .get("transcript_path")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .filter(|p| p.is_file())
        else {
            continue;
        };
        if seen.insert(canonical(&path)) {
            paths.push(path);
        }
    }
    paths
}

fn windowed(events: &[Value], start_ms: f64, end_ms: f64) -> Vec<Value> {
    events
        .iter()
        .filter(|e| event_ms(e).is_some_and(|t| t >= start_ms && t <= end_ms))
        .cloned()
        .collect()
}

fn merge_into(rows: &mut Vec<(String, Row)>, events: &[Value]) {
    for (model, acc) in aggregate_usage(events).models.0 {
        let row = match rows.iter().position(|(m, _)| *m == model) {
            Some(pos) => &mut rows[pos].1,
            None => {
                rows.push((
                    model.clone(),
                    Row { model: model.clone(), input: 0.0, cache: 0.0, output: 0.0, total: 0.0, split: [Some(0.0); 5] },
                ));
                let last = rows.len() - 1;
                &mut rows[last].1
            }
        };
        let cache = acc.cache_write + acc.cache_read;
        let input = acc.input + cache;
        row.input += input;
        row.cache += cache;
        row.output += acc.output;
        row.total += input + acc.output;
        add_split(&mut row.split, split_of(&acc));
    }
}

fn subagent_paths(transcript: &Path) -> Vec<PathBuf> {
    let dir = transcript.with_extension("").join("subagents");
    let Ok(entries) = std::fs::read_dir(&dir) else { return Vec::new() };
    let mut names: Vec<String> =
        entries.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
        .into_iter()
        .filter(|n| n.ends_with(".jsonl"))
        .map(|n| dir.join(n))
        .collect()
}

fn corr_start_ms(events: &[Value], corr: &str) -> Option<f64> {
    events
        .iter()
        .filter(|e| e.get("type").and_then(Value::as_str) == Some("user"))
        .find(|e| event_text(e).is_some_and(|t| t.contains(corr)))
        .and_then(event_ms)
}

fn event_text(ev: &Value) -> Option<String> {
    let content = ev
        .get("message")
        .and_then(|m| m.get("content"))
        .or_else(|| ev.get("content"))?;
    match content {
        Value::String(s) => Some(s.clone()),
        Value::Array(blocks) => {
            let parts: Vec<String> = blocks
                .iter()
                .filter_map(|b| b.get("text").and_then(Value::as_str).map(str::to_string))
                .collect();
            (!parts.is_empty()).then(|| parts.join("\n"))
        }
        Value::Object(o) => o.get("text").and_then(Value::as_str).map(str::to_string),
        _ => None,
    }
}

fn n(v: f64) -> u64 {
    if v.is_finite() && v > 0.0 {
        v.round() as u64
    } else {
        0
    }
}

fn recorded(v: Option<f64>) -> String {
    v.map_or_else(|| "not recorded".to_string(), |v| n(v).to_string())
}

fn with_split(mut object: Value, split: Split) -> Value {
    for (key, v) in SPLIT_KEYS.iter().zip(split) {
        object[*key] = v.map_or(Value::Null, |v| Value::from(n(v)));
    }
    object
}

fn hhmmss(ms: f64) -> String {
    let total = if ms.is_finite() && ms > 0.0 { (ms / 1000.0).round() as u64 } else { 0 };
    format!("{:02}:{:02}:{:02}", total / 3600, (total % 3600) / 60, total % 60)
}

fn iso(ms: f64) -> String {
    ms_to_iso(ms).unwrap_or_else(|_| "not recorded".to_string())
}

fn render_text(r: &UsageReport) -> String {
    let t = r.totals();
    let mut out = String::new();
    out.push_str(&format!(
        "### [COMPLETION-REPORT] Task: {} / {}\n",
        r.task.as_deref().unwrap_or("(no task name)"),
        r.corr.as_deref().unwrap_or("(no correlation id)")
    ));
    out.push_str(&format!(
        "- **Correlation ID:** {}\n",
        r.corr.as_deref().unwrap_or("not recorded")
    ));
    out.push_str("- **Status:** COMPLETED\n");
    out.push_str(&format!(
        "- **Wall-Clock Duration:** {} (Start: {} | End: {})\n",
        hhmmss(r.end_ms - r.start_ms),
        iso(r.start_ms),
        iso(r.end_ms)
    ));
    out.push_str(&format!(
        "- **Total Tokens:** {} (Input: {} | Output: {} | Cache: {})\n",
        n(t.total),
        n(t.input),
        n(t.output),
        n(t.cache)
    ));
    let [new_input, cache_read, cache_write, model_turns, tool_calls] = t.split.map(recorded);
    out.push_str(&format!(
        "- **Input Split:** New: {new_input} | Cache Read: {cache_read} | Cache Write: {cache_write}\n"
    ));
    out.push_str(&format!("- **Model Turns:** {model_turns} | **Tool Calls:** {tool_calls}\n"));
    out.push_str(&format!("- **Herded Sessions:** {}\n\n", r.herding_sessions));
    out.push_str("#### Token Breakdown by Model:\n");
    out.push_str("| Model Name | Input Tokens | Output Tokens | Total Tokens | Accounting Source | New Input | Cache Read | Cache Write | Model Turns | Tool Calls |\n");
    out.push_str("| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |\n");
    if r.rows.is_empty() {
        out.push_str(&format!("| no usage in the window | 0 | 0 | 0 | {ACCOUNTING_SOURCE} |{}", " not recorded |".repeat(SPLIT_KEYS.len())));
    } else {
        for row in &r.rows {
            out.push_str(&format!(
                "| {} | {} | {} | {} | {ACCOUNTING_SOURCE} | {} |\n",
                row.model,
                n(row.input),
                n(row.output),
                n(row.total),
                row.split.map(recorded).join(" | ")
            ));
        }
        out.pop();
    }
    out
}

fn render_json(r: &UsageReport) -> Value {
    let t = r.totals();
    let mut m = Map::new();
    m.insert("correlation_id".into(), opt_str(&r.corr));
    m.insert("task".into(), opt_str(&r.task));
    m.insert("status".into(), Value::String("COMPLETED".into()));
    m.insert(
        "window".into(),
        json!({
            "start": iso(r.start_ms),
            "end": iso(r.end_ms),
            "duration_ms": (r.end_ms - r.start_ms).max(0.0),
            "duration": hhmmss(r.end_ms - r.start_ms),
        }),
    );
    m.insert(
        "models".into(),
        Value::Array(
            r.rows
                .iter()
                .map(|row| {
                    let object = json!({
                        "model": row.model,
                        "input": n(row.input),
                        "cache": n(row.cache),
                        "output": n(row.output),
                        "total": n(row.total),
                        "accounting_source": ACCOUNTING_SOURCE,
                    });
                    with_split(object, row.split)
                })
                .collect(),
        ),
    );
    m.insert(
        "total".into(),
        with_split(json!({
            "input": n(t.input),
            "cache": n(t.cache),
            "output": n(t.output),
            "total": n(t.total),
            "accounting_source": ACCOUNTING_SOURCE,
        }), t.split),
    );
    m.insert("transcript".into(), Value::String(r.transcript.display().to_string()));
    m.insert("subagent_files".into(), Value::from(r.subagent_files));
    m.insert("herding_sessions".into(), Value::from(r.herding_sessions));
    Value::Object(m)
}

fn opt_str(v: &Option<String>) -> Value {
    v.clone().map(Value::String).unwrap_or(Value::Null)
}
