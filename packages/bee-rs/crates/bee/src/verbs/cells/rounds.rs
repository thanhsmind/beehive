use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

use serde_json::{json, Map, Value};

use super::{read_cell, Delegate};
use crate::herding::rounds::{arm_line, fold, read_rows, signal, trial_arm, CellRounds, Signal};
use crate::jsjson;
use crate::roots::Roots;
use crate::verbs::{emit_no_root_error, emit_unsupported_root};

const CMD: &str = "cells rounds";

pub(super) fn run(id: &str, use_json: bool, t0: Instant) -> Option<ExitCode> {
    let cwd = std::env::current_dir().ok()?;
    let (roots, here) = crate::verbs::drivers::resolve_root_serving_granted(&cwd);
    let root = match roots {
        Roots::Ordinary(r) => r,
        Roots::Unsupported(why) => return Some(emit_unsupported_root(&cwd, CMD, use_json, t0, &why)),
        Roots::None => return Some(emit_no_root_error(&cwd, CMD, use_json, t0)),
    };
    match report(&root, id) {
        Err(Delegate) => None,
        Ok(None) => {
            let message = format!("Cell \"{id}\" not found and no job names it.");
            if use_json {
                println!("{}", jsjson::stringify(&json!({ "error": message })));
            } else {
                eprintln!("{message}");
            }
            Some(ExitCode::FAILURE)
        }
        Ok(Some((cell, found, arm))) => {
            let mut result = to_json(id, &cell, &found);
            let mut text = to_text(id, &cell, &found);
            if let Some(arm) = arm {
                let line = arm_line(arm);
                text.push('\n');
                text.push_str(&line);
                result["signal"]["model_trial"] = json!(line);
            }
            if here.is_some() {
                crate::verbs::drivers::augment_served_output(&mut result, &mut text, &root);
            }
            if use_json {
                println!("{}", jsjson::stringify_pretty(&result));
            } else {
                println!("{text}");
            }
            Some(ExitCode::SUCCESS)
        }
    }
}

type Report = (CellRounds, Signal, Option<&'static str>);

fn report(root: &Path, id: &str) -> Result<Option<Report>, Delegate> {
    let cell = read_cell(root, id)?;
    let rows = read_rows(root, id);
    if cell.is_none() && rows.is_empty() {
        return Ok(None);
    }
    let attempts = cell.as_ref().and_then(|c| c.pointer("/trace/attempts")).and_then(Value::as_array);
    let lane = cell.as_ref().and_then(|c| c.get("lane")).and_then(Value::as_str);
    let found = signal(&rows, lane);
    let arm = trial_arm(&crate::state::read_config_raw(root), cell.as_ref(), id, &found);
    Ok(Some((fold(rows, attempts.map_or(0, Vec::len)), found, arm)))
}

fn to_json(id: &str, cell: &CellRounds, found: &Signal) -> Value {
    let rows: Vec<Value> = cell
        .rows
        .iter()
        .map(|r| {
            json!({
                "job_id": r.job_id,
                "round": r.round,
                "role": r.role,
                "time": r.time,
                "status": r.status.label(),
                "findings": r.findings,
            })
        })
        .collect();
    let mut out = Map::new();
    out.insert("cell".into(), json!(id));
    for (key, count) in [
        ("runs", cell.runs),
        ("rounds", cell.rounds),
        ("done", cell.done),
        ("blocked", cell.blocked),
        ("hard_failures", cell.hard_failures),
        ("open", cell.open),
    ] {
        out.insert(key.into(), json!(count));
    }
    if let Some(tokens) = cell.tokens {
        out.insert("tokens".into(), json!(tokens));
    }
    out.insert("jobs".into(), json!(cell.runs));
    out.insert("token_jobs".into(), json!(cell.token_jobs));
    out.insert("ledger_attempts".into(), json!(cell.ledger_attempts));
    out.insert("rows".into(), Value::Array(rows));
    out.insert(
        "signal".into(),
        json!({
            "name": found.name(),
            "rounds": found.rounds(),
            "phrases": found.phrases(),
            "next_step": found.next_step(),
        }),
    );
    Value::Object(out)
}

fn to_text(id: &str, cell: &CellRounds, found: &Signal) -> String {
    let tokens = cell.tokens.map_or_else(|| "absent".to_string(), |t| t.to_string());
    let mut lines = vec![format!(
        "{id}: runs {}, rounds {}, done {}, blocked {}, hard_failures {}, open {}, tokens {tokens} ({} of {} jobs), ledger_attempts {}",
        cell.runs, cell.rounds, cell.done, cell.blocked, cell.hard_failures, cell.open, cell.token_jobs, cell.runs, cell.ledger_attempts
    )];
    for (i, r) in cell.rows.iter().enumerate() {
        lines.push(format!(
            "{}. {} {} round {} role {} {} findings {}",
            i + 1,
            r.time,
            r.job_id,
            r.round,
            r.role.as_deref().unwrap_or("-"),
            r.status.label(),
            r.findings
        ));
    }
    lines.push(found.line().unwrap_or_else(|| "signal: none".to_string()));
    lines.join("\n")
}
