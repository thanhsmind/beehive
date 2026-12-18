use crate::jsjson;
use crate::roots::{resolve_store_root_worktree, RootsWt};
use crate::verbs::cells::{code_cap_check, CapProofRule};
use crate::verbs::knowledge::{cwd_store_root, emit_no_root_error_at};
use crate::verbs::report_outcomes::find_cell_files;
use crate::verbs::{emit_no_root_error, emit_unsupported_root, record_timing};
use serde_json::{json, Map, Value};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

const CMD: &str = "report cap-proof";
const SCHEMA: &str = "bee-cap-proof-replay/1";

struct Opts {
    root: Option<PathBuf>,
    json: bool,
}

fn parse(tokens: &[OsString]) -> Option<Opts> {
    let toks: Vec<&str> = tokens.iter().map(|t| t.to_str()).collect::<Option<_>>()?;
    let mut root = None;
    let mut json = false;
    let mut i = 0;
    while i < toks.len() {
        match toks[i] {
            "--json" => json = true,
            "--root" => {
                i += 1;
                root = Some(PathBuf::from(toks.get(i)?));
            }
            tok => root = Some(PathBuf::from(tok.strip_prefix("--root=")?)),
        }
        i += 1;
    }
    Some(Opts { root, json })
}

pub fn try_native(args: &[OsString], t0: Instant) -> Option<ExitCode> {
    if args.first()?.to_str()? != "report" || args.get(1)?.to_str()? != "cap-proof" {
        return None;
    }
    let opts = parse(&args[2..])?;
    Some(run(&opts, t0))
}

fn run(opts: &Opts, t0: Instant) -> ExitCode {
    let cwd = match std::env::current_dir() {
        Ok(c) => c,
        Err(e) => return fail(Path::new("."), opts.json, format!("bee {CMD}: {e}"), t0),
    };
    let start = match &opts.root {
        Some(r) => cwd.join(r),
        None => cwd.clone(),
    };
    let roots = match resolve_store_root_worktree(&start) {
        RootsWt::Go(r) => r,
        RootsWt::Unsupported(why) => return emit_unsupported_root(&cwd, CMD, opts.json, t0, &why),
        RootsWt::None => {
            return match &opts.root {
                Some(target) => emit_no_root_error_at(&cwd, target, CMD, opts.json, t0),
                None => emit_no_root_error(&cwd, CMD, opts.json, t0),
            }
        }
    };
    let report = replay(&roots.main_root());
    if opts.json {
        println!("{}", jsjson::stringify_pretty(&report));
    } else {
        println!("{}", render_text(&report));
    }
    let timing_root = match &opts.root {
        Some(_) => cwd_store_root(&cwd),
        None => Some(roots.root.clone()),
    };
    if let Some(root) = timing_root {
        record_timing(&root, CMD, t0, true);
    }
    ExitCode::SUCCESS
}

fn fail(root: &Path, use_json: bool, msg: String, t0: Instant) -> ExitCode {
    if use_json {
        println!("{}", jsjson::stringify(&json!({"error": msg, "kind": "bad_cwd"})));
    } else {
        eprintln!("{msg}");
    }
    record_timing(root, CMD, t0, false);
    ExitCode::FAILURE
}

fn proof_record(cell: &Value) -> Option<(String, String)> {
    let trace = cell.get("trace")?;
    let command = trace.get("verify_command").and_then(Value::as_str)?;
    let line = trace
        .get("report")
        .and_then(|r| r.get("tests"))
        .and_then(Value::as_str)
        .unwrap_or(command);
    Some((command.to_string(), line.to_string()))
}

pub(crate) fn replay(root: &Path) -> Value {
    let mut scanned = 0usize;
    let mut capped = 0usize;
    let mut replayed = 0usize;
    let mut no_record: Vec<String> = Vec::new();
    let mut would_refuse: Vec<Value> = Vec::new();
    let mut by_rule: Map<String, Value> = CapProofRule::ALL.iter().map(|r| (r.as_str().to_string(), json!(0))).collect();
    let mut files = find_cell_files(root);
    files.sort();
    for file in files {
        let Some(cell) = std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else {
            continue;
        };
        scanned += 1;
        if cell.get("status").and_then(Value::as_str) != Some("capped") {
            continue;
        }
        capped += 1;
        let id = cell.get("id").and_then(Value::as_str).unwrap_or("?").to_string();
        let Some((command, line)) = proof_record(&cell) else {
            no_record.push(id);
            continue;
        };
        replayed += 1;
        let verify = cell.get("verify").and_then(Value::as_str).unwrap_or("");
        if let Some((rule, _)) = code_cap_check(root, &id, &cell, &command, &line, verify) {
            let n = by_rule.get(rule.as_str()).and_then(Value::as_u64).unwrap_or(0);
            by_rule.insert(rule.as_str().to_string(), json!(n + 1));
            would_refuse.push(json!({"cell": id, "rule": rule.as_str(), "proof": line}));
        }
    }
    json!({
        "schema": SCHEMA,
        "cells_scanned": scanned,
        "capped": capped,
        "replayed": replayed,
        "no_proof_record": no_record,
        "would_refuse_count": would_refuse.len(),
        "by_rule": Value::Object(by_rule),
        "would_refuse": would_refuse,
    })
}

fn render_text(report: &Value) -> String {
    let num = |k: &str| report.get(k).and_then(Value::as_u64).unwrap_or(0);
    let mut out = format!(
        "cap-proof replay: {} capped cell(s) of {} scanned, {} replayed, {} would refuse\n",
        num("capped"),
        num("cells_scanned"),
        num("replayed"),
        num("would_refuse_count")
    );
    if let Some(Value::Object(rules)) = report.get("by_rule") {
        for (rule, n) in rules {
            out.push_str(&format!("  {rule}: {}\n", n.as_u64().unwrap_or(0)));
        }
    }
    if let Some(Value::Array(rows)) = report.get("would_refuse") {
        for row in rows {
            let field = |k: &str| row.get(k).and_then(Value::as_str).unwrap_or("");
            out.push_str(&format!("  {} [{}] {}\n", field("cell"), field("rule"), field("proof")));
        }
    }
    out.trim_end().to_string()
}
