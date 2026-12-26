use crate::jsjson;
use crate::roots::{resolve_store_root_worktree, RootsWt};
use crate::storage::reclaim::{self, Actor};
use crate::storage::record::Outcome;
use crate::storage::run::{self, Data, Ended, EXIT_STOPPED, EXIT_STORAGE_LIMIT};
use crate::storage::cache::{self, Key, Source};
use crate::storage::{audit, growth, logs, status, Feature, KeepPath, Refusal, Store};
use crate::verbs::{emit_no_root_error, emit_unsupported_root, record_timing};
use serde_json::{json, Value};
use std::ffi::OsString;
use std::path::PathBuf;
use std::process::{Command, ExitCode, Stdio};
use std::time::Instant;

enum Asked {
    Status { physical: bool },
    MeasureScratch,
    Audit,
    Cache(CacheAsked),
    Clean { run: Option<String>, apply: bool },
    NewBaseline { apply: bool },
    Run { feature: String, keep: Vec<String>, command: Vec<OsString> },
}

impl Asked {
    fn name(&self) -> &'static str {
        match self {
            Asked::Status { .. } | Asked::MeasureScratch => "storage status",
            Asked::Audit => "storage audit",
            Asked::Cache(_) => "storage cache",
            Asked::Clean { .. } | Asked::NewBaseline { .. } => "storage clean",
            Asked::Run { .. } => "storage run",
        }
    }
}

enum CacheAsked {
    Put { key: String, from: Option<PathBuf>, command: Vec<OsString> },
    Path { key: String, copy: Option<String> },
    Release { key: String },
    List,
}

fn parse_cache(args: &[OsString]) -> Option<(Asked, bool)> {
    let verb = args.first()?.to_str()?;
    let split = args.iter().position(|a| a == "--");
    let (flags, command) = match split {
        Some(at) => (&args[1..at], args[at + 1..].to_vec()),
        None => (&args[1..], Vec::new()),
    };
    let (mut json, mut key, mut from, mut copy) = (false, None, None, None);
    let mut tokens = flags.iter();
    while let Some(token) = tokens.next() {
        match (verb, token.to_str()?) {
            (_, "--json") => json = true,
            ("put" | "path" | "release", "--key") => key = Some(tokens.next()?.to_str()?.to_string()),
            ("put", "--from") => from = Some(PathBuf::from(tokens.next()?)),
            ("path", "--copy") => copy = Some(tokens.next()?.to_str()?.to_string()),
            _ => return None,
        }
    }
    let asked = match verb {
        "put" if from.is_some() == command.is_empty() => CacheAsked::Put { key: key?, from, command },
        "path" if split.is_none() => CacheAsked::Path { key: key?, copy },
        "release" if split.is_none() => CacheAsked::Release { key: key? },
        "list" if split.is_none() => CacheAsked::List,
        _ => return None,
    };
    Some((Asked::Cache(asked), json))
}

fn parse(args: &[OsString]) -> Option<(Asked, bool)> {
    if args.first()?.to_str()? != "storage" {
        return None;
    }
    let verb = args.get(1)?.to_str()?;
    if verb == "cache" {
        return parse_cache(&args[2..]);
    }
    let rest = &args[2..];
    let split = rest.iter().position(|a| a == "--");
    let (flags, command) = match split {
        Some(at) => (&rest[..at], rest[at + 1..].to_vec()),
        None => (rest, Vec::new()),
    };
    if verb == "status" && args[2..] == [growth::BACKGROUND_FLAG] {
        return Some((Asked::MeasureScratch, false));
    }
    let (mut json, mut apply, mut physical, mut baseline, mut run, mut feature, mut keep) = (false, false, false, false, None, None, Vec::new());
    let mut tokens = flags.iter().map(|a| a.to_str());
    while let Some(token) = tokens.next() {
        let token = token?;
        let (name, inline) = token.split_once('=').map_or((token, None), |(name, value)| (name, Some(value.to_string())));
        let mut value = || inline.clone().or_else(|| tokens.next().flatten().map(str::to_string));
        match (verb, name) {
            (_, "--json") if inline.is_none() => json = true,
            ("status", "--physical") if inline.is_none() => physical = true,
            ("clean", "--apply") if inline.is_none() => apply = true,
            ("clean", "--new-baseline") if inline.is_none() => baseline = true,
            ("clean", "--run") => run = Some(value()?),
            ("run", "--feature") => feature = Some(value()?),
            ("run", "--keep") => keep.push(value()?),
            _ => return None,
        }
    }
    let asked = match verb {
        "status" if split.is_none() => Asked::Status { physical },
        "audit" if split.is_none() => Asked::Audit,
        "clean" if split.is_none() && !baseline => Asked::Clean { run, apply },
        "clean" if split.is_none() && run.is_none() => Asked::NewBaseline { apply },
        "run" if !command.is_empty() => Asked::Run { feature: feature?, keep, command },
        _ => return None,
    };
    Some((asked, json))
}

fn say(value: &Value, use_json: bool, text: impl FnOnce() -> String) {
    if use_json {
        println!("{}", jsjson::stringify(value));
    } else {
        println!("{}", text());
    }
}

fn refuse(refusal: &Refusal, use_json: bool) -> u8 {
    let kind = format!("{}: ", refusal.kind);
    let message = format!("bee storage: {kind}{}", refusal.message.strip_prefix(&kind).unwrap_or(&refusal.message));
    if use_json {
        println!("{}", jsjson::stringify(&json!({"error": message, "kind": refusal.kind})));
    } else {
        eprintln!("{message}");
    }
    crate::errors::note_refusal(&format!("[{}] {message}", refusal.kind));
    if refusal.kind == "storage_limit" { EXIT_STORAGE_LIMIT } else { 1 }
}

fn rows(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

fn word(value: &Value) -> &str {
    value.as_str().unwrap_or("-")
}

fn status_text(report: &Value) -> String {
    let mut lines = vec![format!(
        "scope: {}; limit of test data for each feature: {} bytes; this caller may remove: {}",
        word(&report["scope"]),
        report["limits"]["test_data_bytes"],
        report["may_remove"],
    )];
    if let Some(reason) = report["degraded_reason"].as_str() {
        lines.push(format!("degraded: {reason}"));
    }
    lines.extend(rows(&report["ignored"]).map(|note| format!("ignored: {}", word(note))));
    for log in rows(&report["logs"]) {
        let state = if log["waits_for_owner"] == true { "waits_for_owner" } else { "full" };
        lines.push(format!("log {}: {} of {} bytes; {state}: {}", word(&log["path"]), log["bytes"], log["limit"], word(&log["command"])));
    }
    for feature in rows(&report["features"]) {
        let usage = &feature["usage"];
        lines.push(format!(
            "{}: charge {} of {} bytes; files {}; logical bytes {}; physical estimate {}; freed not measured{}{}",
            word(&feature["feature"]),
            usage["charge"],
            feature["limit"],
            usage["files"],
            usage["logical_bytes"],
            usage["physical_estimate"].as_u64().map_or_else(|| "not measured".to_string(), |bytes| format!("{bytes} bytes")),
            if usage["incomplete"] == true { "; incomplete" } else { "" },
            if feature["test_clock"] == true { "; test_clock" } else { "" },
        ));
        lines.extend(rows(&usage["unreadable"]).map(|path| format!("  unreadable: {}", word(path))));
        for run in rows(&feature["runs"]) {
            lines.push(format!("  {} {} free_at {}", word(&run["path"]), word(&run["state"]), word(&run["free_at"])));
            if let Some(reason) = run["reason"].as_str() {
                lines.push(format!("    kept: {reason}"));
            }
            if let Some(command) = run["command"].as_str() {
                lines.push(format!("    waits_for_owner: {command}"));
            }
            for key in ["left", "keep_problems", "foreign"] {
                lines.extend(rows(&run[key]).map(|item| format!("    {key}: {}", word(item))));
            }
        }
    }
    let scratch = &report["scratch"];
    lines.push(format!(
        ".bee/tmp and .bee/spikes: {}; baseline {}; charge {}; growth {}; limit {}; measured {}{}",
        word(&scratch["state"]),
        scratch["baseline"],
        scratch["charge"],
        scratch["growth"],
        scratch["limit"],
        word(&scratch["measured_at"]),
        if scratch["incomplete"] == true { "; incomplete" } else { "" },
    ));
    lines.extend(rows(&scratch["unreadable"]).map(|path| format!("  unreadable: {}", word(path))));
    if scratch["unmeasured"] == true {
        lines.push(format!("  unmeasured: the guard passed its time limit at {} and judges the stored charge", word(&scratch["guard_timed_out_at"])));
    }
    if let Some(file) = scratch["baseline_lost"].as_str() {
        lines.push(format!("  baseline_lost: {file} is missing or unreadable; a person can set a new one: bee storage clean --new-baseline --apply"));
    }
    lines.extend(scratch["not_stored"].as_str().map(|why| format!("  not stored: {why}")));
    lines.push(format!("  {}", word(&scratch["not_seen"])));
    lines.join("\n")
}

fn new_baseline(store: &Store, apply: bool, use_json: bool) -> u8 {
    match growth::set_baseline(store, &Actor::current(), apply) {
        Ok(report) => {
            say(&report, use_json, || {
                let lost = if report["baseline_lost"] == true { " (baseline_lost)" } else { "" };
                let preview = if apply { "" } else { "\npreview only; --apply sets it" };
                format!("baseline {}: {} before{lost}, {} bytes now{preview}", word(&report["decision"]), report["baseline_before"], report["charge"])
            });
            0
        }
        Err(why) => refuse(&why, use_json),
    }
}

fn clean(store: &Store, only: Option<&str>, apply: bool, use_json: bool) -> u8 {
    let actor = Actor::current();
    let sweep = reclaim::sweep(store, &store.features(), only, apply, &actor);
    if let Some(run) = only
        && sweep.runs.is_empty()
    {
        return refuse(&Refusal::new("unknown_run", format!("no run {run} of this repository has data/")), use_json);
    }
    let mut waits = sweep.waits;
    let mut turned = Vec::new();
    for checkout in store.checkouts().iter().filter(|_| only.is_none()) {
        for log in logs::dropping(checkout) {
            let mut row = json!({"path": log.file.to_string_lossy(), "bytes": log.bytes});
            if !actor.may_remove() {
                waits += 1;
                row["decision"] = json!("waits_for_owner");
                row["command"] = json!(logs::owner_command(checkout));
            } else if !apply {
                row["decision"] = json!("would turn");
            } else {
                row["decision"] = json!(if logs::turn_dropping(checkout, &log.file, &actor) { "turned" } else { "kept" });
            }
            turned.push(row);
        }
    }
    let scratch = if only.is_none() { growth::measure_now(store) } else { Value::Null };
    let report = json!({"apply": apply, "actor": actor.name(), "runs": sweep.runs, "logs": turned, "waits_for_owner": waits, "scratch": scratch});
    say(&report, use_json, || {
        let mut lines: Vec<String> = rows(&report["runs"])
            .chain(rows(&report["logs"]))
            .map(|row| {
                let why = row["command"].as_str().or_else(|| row["reason"].as_str()).unwrap_or("");
                format!("{} {} {why}", word(&row["decision"]), word(&row["path"]))
            })
            .collect();
        if lines.is_empty() {
            lines.push("no run has data/ to remove".to_string());
        }
        if let Some(state) = report["scratch"]["state"].as_str() {
            lines.push(format!(".bee/tmp and .bee/spikes: {state}; bee removes none of this data"));
        }
        if !apply {
            lines.push("preview only; --apply removes".to_string());
        }
        lines.join("\n")
    });
    u8::from(apply && (waits > 0 || (only.is_some() && sweep.refused > 0)))
}

fn shell_word(word: &str) -> String {
    format!("'{}'", word.replace('\'', "'\\''"))
}

fn put_command(store: &Store, key: &Key, source: &Source) -> String {
    let cwd = std::env::current_dir().unwrap_or_else(|_| store.checkout.clone());
    let rest = match source {
        Source::Folder(from) => format!("--from {}", shell_word(&from.to_string_lossy())),
        Source::Build(argv) => {
            let words: Vec<String> = argv.iter().map(|a| shell_word(&a.to_string_lossy())).collect();
            format!("-- {}", words.join(" "))
        }
    };
    format!("cd {} && bee storage cache put --key {} {rest}", shell_word(&cwd.to_string_lossy()), key.as_str())
}

fn cache_answer(store: &Store, asked: &CacheAsked, use_json: bool) -> Result<Value, Refusal> {
    match asked {
        CacheAsked::Put { key, from, command } => {
            let key = Key::parse(key)?;
            let source = match from {
                Some(from) => Source::Folder(
                    dunce::canonicalize(from).map_err(|e| Refusal::new("unreadable", format!("bee cannot read {}: {e}", from.display())))?,
                ),
                None => Source::Build(command.clone()),
            };
            cache::put(store, &key, &source, use_json, &put_command(store, &key, &source))
        }
        CacheAsked::Path { key, copy } => {
            let key = Key::parse(key)?;
            let copy = copy.as_deref().map(KeepPath::parse).transpose()?;
            let owner = put_command(store, &key, &Source::Build(vec![OsString::from("true")]));
            cache::path(store, &key, copy.as_ref(), &owner)
        }
        CacheAsked::Release { key } => cache::release(store, &Key::parse(key)?),
        CacheAsked::List => {
            let (scope, degraded) = status::scope(store);
            let mut listed = cache::list(store)?;
            listed["scope"] = json!(scope);
            listed["degraded_reason"] = json!(degraded);
            Ok(listed)
        }
    }
}

fn cache_text(asked: &CacheAsked, report: &Value) -> String {
    match asked {
        CacheAsked::Put { .. } | CacheAsked::Path { .. } => word(&report["path"]).to_string(),
        CacheAsked::Release { key } => format!("{} {key}", if report["released"] == true { "released" } else { "not held" }),
        CacheAsked::List => {
            let mut lines = vec![format!(
                "scope: {}; cache {}: {} of {} bytes; this project {} of {} bytes",
                word(&report["scope"]),
                word(&report["cache_dir"]),
                report["charge"],
                report["limit"],
                report["project_charge"],
                report["project_limit"],
            )];
            if let Some(reason) = report["degraded_reason"].as_str() {
                lines.push(format!("degraded: {reason}"));
            }
            for entry in rows(&report["entries"]) {
                let users = rows(&entry["users"]).map(word).collect::<Vec<_>>().join(", ");
                lines.push(format!("{} {} bytes; used {}; users: {}", word(&entry["key"]), entry["charge"], word(&entry["used"]), if users.is_empty() { "none" } else { &users }));
            }
            lines.extend(rows(&report["stopped_builds"]).map(|path| format!("stopped build: {}", word(path))));
            lines.join("\n")
        }
    }
}

fn exit_code(ended: &Ended, child: i32) -> u8 {
    match ended.outcome {
        Outcome::Passed => 0,
        Outcome::StorageLimit => EXIT_STORAGE_LIMIT,
        Outcome::Stopped => EXIT_STOPPED,
        Outcome::Failed | Outcome::Crashed => u8::try_from(child).ok().filter(|code| *code > 0).unwrap_or(1),
    }
}

#[cfg(unix)]
fn onto_stderr() -> std::io::Result<Stdio> {
    use std::os::fd::AsFd;
    Ok(Stdio::from(std::io::stderr().as_fd().try_clone_to_owned()?))
}

#[cfg(windows)]
fn onto_stderr() -> std::io::Result<Stdio> {
    use std::os::windows::io::AsHandle;
    Ok(Stdio::from(std::io::stderr().as_handle().try_clone_to_owned()?))
}

fn managed_run(store: &Store, feature: &str, keep: &[String], argv: &[OsString], use_json: bool) -> Result<u8, Refusal> {
    let feature = Feature::parse(feature)?;
    let keep = keep.iter().map(|path| KeepPath::parse(path)).collect::<Result<Vec<_>, _>>()?;
    let mut command = Command::new(&argv[0]);
    command.args(&argv[1..]);
    if use_json {
        command.stdout(onto_stderr().map_err(|e| Refusal::new("degraded", format!("bee cannot pass on the output: {e}")))?);
    }
    let mut run = run::start(store, feature, keep)?;
    let run_id = run.id().to_string();
    let (child, not_started) = match run.execute(&mut command) {
        Ok(output) => (output.status.code().unwrap_or(1), None),
        Err(e) => (127, Some(format!("bee cannot run {}: {e}", argv[0].to_string_lossy()))),
    };
    let ended = run.end()?;
    let code = exit_code(&ended, child);
    let (data, detail) = match &ended.data {
        Data::Freed(removed) => ("freed", removed.clone()),
        Data::WaitsForOwner(command) => ("waits_for_owner", json!({"command": command})),
        Data::Retained(until) => ("retained", json!({"free_at": until})),
        Data::Refused(why) => ("kept", json!({"kind": why.kind, "reason": why.message})),
    };
    let report = json!({
        "run_id": run_id,
        "result": ended.outcome.as_str(),
        "exit_code": code,
        "command_exit_code": child,
        "data": data,
        "data_detail": detail,
        "keep_problems": ended.keep_problems,
        "error": not_started.clone().or_else(|| ended.limit_text.clone()),
    });
    if use_json {
        println!("{}", jsjson::stringify(&report));
    } else {
        for line in [not_started, ended.limit_text].into_iter().flatten() {
            eprintln!("{line}");
        }
        for problem in &ended.keep_problems {
            eprintln!("bee storage: kept path {problem}");
        }
        eprintln!("bee storage: run {run_id} {}; data {data} {}", ended.outcome.as_str(), jsjson::stringify(&report["data_detail"]));
    }
    if code != 0 {
        crate::errors::note_refusal(&format!("[{}] storage run {run_id}", ended.outcome.as_str()));
    }
    Ok(code)
}

fn serve(store: &Store, asked: &Asked, use_json: bool) -> u8 {
    match asked {
        Asked::Status { physical } => {
            let report = status::report(store, *physical);
            say(&report, use_json, || status_text(&report));
            0
        }
        Asked::MeasureScratch => {
            growth::measure_alone(store);
            0
        }
        Asked::Audit => match audit::rows(store) {
            Ok(found) => {
                say(&json!({"rows": found}), use_json, || found.iter().map(jsjson::stringify).collect::<Vec<_>>().join("\n"));
                0
            }
            Err(e) => refuse(&Refusal::new("unreadable", format!("{} cannot be read: {e}", store.audit_file().display())), use_json),
        },
        Asked::Cache(asked) => match cache_answer(store, asked, use_json) {
            Ok(report) => {
                say(&report, use_json, || cache_text(asked, &report));
                0
            }
            Err(why) => refuse(&why, use_json),
        },
        Asked::Clean { run, apply } => clean(store, run.as_deref(), *apply, use_json),
        Asked::NewBaseline { apply } => new_baseline(store, *apply, use_json),
        Asked::Run { feature, keep, command } => managed_run(store, feature, keep, command, use_json).unwrap_or_else(|why| refuse(&why, use_json)),
    }
}

pub fn try_native(args: &[OsString], t0: Instant) -> Option<ExitCode> {
    let (asked, use_json) = parse(args)?;
    let cwd = std::env::current_dir().ok()?;
    let cmd = asked.name();
    let roots = match resolve_store_root_worktree(&cwd) {
        RootsWt::Go(roots) => roots,
        RootsWt::Unsupported(why) => return Some(emit_unsupported_root(&cwd, cmd, use_json, t0, &why)),
        RootsWt::None => return Some(emit_no_root_error(&cwd, cmd, use_json, t0)),
    };
    let code = serve(&Store::of(&roots.work_root), &asked, use_json);
    record_timing(&roots.work_root, cmd, t0, code == 0);
    Some(ExitCode::from(code))
}
