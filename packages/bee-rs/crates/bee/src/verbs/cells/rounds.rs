use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

use serde_json::{json, Map, Value};

use super::{read_cell, Delegate};
use crate::herding::rounds::{fold, read_rows, signal, CellRounds, Signal};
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
        Ok(Some((cell, found))) => {
            let mut result = to_json(id, &cell, &found);
            let mut text = to_text(id, &cell, &found);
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

fn report(root: &Path, id: &str) -> Result<Option<(CellRounds, Signal)>, Delegate> {
    let cell = read_cell(root, id)?;
    let rows = read_rows(root, id);
    if cell.is_none() && rows.is_empty() {
        return Ok(None);
    }
    let attempts = cell.as_ref().and_then(|c| c.pointer("/trace/attempts")).and_then(Value::as_array);
    let lane = cell.as_ref().and_then(|c| c.get("lane")).and_then(Value::as_str);
    let found = signal(&rows, lane);
    Ok(Some((fold(rows, attempts.map_or(0, Vec::len)), found)))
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
        "{id}: runs {}, rounds {}, done {}, blocked {}, hard_failures {}, open {}, tokens {tokens}, ledger_attempts {}",
        cell.runs, cell.rounds, cell.done, cell.blocked, cell.hard_failures, cell.open, cell.ledger_attempts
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cell_rounds_trace_attempts_are_printed_apart_and_not_added() {
        let dir = tempfile::tempdir().unwrap();
        let bee = dir.path().join(".bee");
        std::fs::create_dir_all(bee.join("cells")).unwrap();
        std::fs::create_dir_all(bee.join("mailbox/job-a")).unwrap();
        let record = json!({"id": "c-1", "lane": "small", "trace": {"attempts": [{}, {}, {}]}});
        std::fs::write(bee.join("cells/c-1.json"), record.to_string()).unwrap();
        std::fs::write(bee.join("mailbox/job-a/job.json"), json!({"cell_id": "c-1"}).to_string()).unwrap();
        std::fs::write(bee.join("mailbox/job-a/result-1.json"), json!({"status": "blocked"}).to_string()).unwrap();

        let (cell, found) = report(dir.path(), "c-1").unwrap().unwrap();
        let out = to_json("c-1", &cell, &found);

        assert_eq!((&out["runs"], &out["blocked"], &out["ledger_attempts"]), (&json!(1), &json!(1), &json!(3)));
        assert!(out.get("tokens").is_none());
        assert!(report(dir.path(), "c-9").unwrap().is_none());
    }
}
