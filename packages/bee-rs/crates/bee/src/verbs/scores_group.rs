use crate::jsjson;
use crate::roots::{resolve_store_root_worktree, RootsWt};
use crate::scores::{self, CalibrationStatus, L1Input, ScoreRow, Scorer};
use crate::verbs::{emit_no_root_error, emit_unsupported_root, record_timing};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

const DEFAULT_RUN: &str = "manual";
const DEFAULT_BY: &str = "leader";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Verb {
    Record,
    CalibrationAdd,
    CalibrationStatus,
}

impl Verb {
    fn cmd(self) -> &'static str {
        match self {
            Verb::Record => "scores record",
            Verb::CalibrationAdd => "scores calibration add",
            Verb::CalibrationStatus => "scores calibration status",
        }
    }

    fn value_flags(self) -> &'static [&'static str] {
        match self {
            Verb::Record => &["scorer", "subject", "label", "reason", "model", "run", "from-text"],
            Verb::CalibrationAdd => &["scorer", "cell", "label", "by"],
            Verb::CalibrationStatus => &["scorer"],
        }
    }

    fn bool_flags(self) -> &'static [&'static str] {
        match self {
            Verb::Record => &["calibration", "json"],
            Verb::CalibrationAdd | Verb::CalibrationStatus => &["json"],
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Opts {
    verb: Verb,
    values: BTreeMap<String, String>,
    flags: BTreeSet<String>,
}

impl Opts {
    fn value(&self, key: &str) -> Option<&str> {
        self.values.get(key).map(String::as_str)
    }

    fn json(&self) -> bool {
        self.flags.contains("json")
    }
}

fn parse(args: &[OsString]) -> Option<Opts> {
    if args.first()?.to_str()? != "scores" {
        return None;
    }
    let (verb, rest) = match (args.get(1)?.to_str()?, args.get(2).and_then(|a| a.to_str())) {
        ("record", _) => (Verb::Record, &args[2..]),
        ("calibration", Some("add")) => (Verb::CalibrationAdd, &args[3..]),
        ("calibration", Some("status")) => (Verb::CalibrationStatus, &args[3..]),
        _ => return None,
    };
    let mut opts = Opts { verb, values: BTreeMap::new(), flags: BTreeSet::new() };
    let mut i = 0;
    while i < rest.len() {
        let name = rest[i].to_str()?.strip_prefix("--")?;
        if verb.bool_flags().contains(&name) {
            opts.flags.insert(name.to_string());
        } else if verb.value_flags().contains(&name) {
            i += 1;
            opts.values.insert(name.to_string(), rest.get(i)?.to_str()?.to_string());
        } else {
            return None;
        }
        i += 1;
    }
    Some(opts)
}

fn need<'a>(opts: &'a Opts, key: &str) -> Result<&'a str, String> {
    opts.value(key).filter(|v| !v.trim().is_empty()).ok_or_else(|| format!("--{key} is required"))
}

fn record_one(root: &Path, opts: &Opts, ts: &str) -> Result<Vec<ScoreRow>, String> {
    let scorer = Scorer::load(root, need(opts, "scorer")?)?;
    let row = scores::l1_row(
        &scorer,
        &L1Input {
            subject: need(opts, "subject")?,
            label: need(opts, "label")?,
            reason: need(opts, "reason")?,
            model: need(opts, "model")?,
            run: opts.value("run").unwrap_or(DEFAULT_RUN),
            calibration: opts.flags.contains("calibration"),
            ts,
        },
    )?;
    Ok(vec![row])
}

fn block_row(root: &Path, opts: &Opts, block: &str, ts: &str) -> Result<ScoreRow, String> {
    let value: Value = serde_json::from_str(block).map_err(|e| format!("not valid JSON: {e}"))?;
    let text = |key: &str| value.get(key).and_then(Value::as_str);
    let scorer = Scorer::load(root, text("scorer").ok_or("no `scorer`")?)?;
    let calibration = value.get("calibration").and_then(Value::as_bool).unwrap_or(false) || opts.flags.contains("calibration");
    scores::l1_row(
        &scorer,
        &L1Input {
            subject: text("subject").ok_or("no `subject`")?,
            label: text("label").ok_or("no `label`")?,
            reason: text("reason").ok_or("no `reason`")?,
            model: text("model").or(opts.value("model")).ok_or("no `model` in the block and no --model")?,
            run: text("run").or(opts.value("run")).unwrap_or(DEFAULT_RUN),
            calibration,
            ts,
        },
    )
}

fn record_from_text(root: &Path, opts: &Opts, reply: &str, ts: &str) -> Result<Vec<ScoreRow>, String> {
    let blocks = scores::score_blocks(reply)?;
    if blocks.is_empty() {
        return Err("the reply holds no ```json score block".to_string());
    }
    blocks
        .iter()
        .enumerate()
        .map(|(i, block)| block_row(root, opts, block, ts).map_err(|why| format!("score block {}: {why}; nothing was written", i + 1)))
        .collect()
}

fn plan_record(root: &Path, opts: &Opts, ts: &str) -> Result<Vec<ScoreRow>, String> {
    match opts.value("from-text") {
        Some(path) => {
            let reply = std::fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))?;
            record_from_text(root, opts, &reply, ts)
        }
        None => record_one(root, opts, ts),
    }
}

fn execute_record(root: &Path, opts: &Opts, ts: &str) -> Result<Value, String> {
    let rows = plan_record(root, opts, ts)?;
    for row in &rows {
        scores::append(root, row)?;
    }
    Ok(json!({"recorded": rows}))
}

fn execute_add(root: &Path, opts: &Opts, ts: &str) -> Result<Value, String> {
    let id = need(opts, "scorer")?;
    let scorer = Scorer::load(root, id)?;
    let row = scores::calibration_row(&scorer, need(opts, "cell")?, need(opts, "label")?, opts.value("by").unwrap_or(DEFAULT_BY), ts)?;
    scores::append_calibration(root, id, &row)?;
    Ok(json!({"labeled": row}))
}

fn status(root: &Path, id: &str) -> Result<CalibrationStatus, String> {
    let scorer = Scorer::load(root, id)?;
    Ok(scores::calibration_status(&scorer, &scores::read_calibration(root, id), &scores::read_rows(root)))
}

fn execute_status(root: &Path, opts: &Opts) -> Result<Value, String> {
    Ok(status(root, need(opts, "scorer")?)?.to_json())
}

fn execute(root: &Path, opts: &Opts, ts: &str) -> Result<Value, String> {
    match opts.verb {
        Verb::Record => execute_record(root, opts, ts),
        Verb::CalibrationAdd => execute_add(root, opts, ts),
        Verb::CalibrationStatus => execute_status(root, opts),
    }
}

fn render_text(verb: Verb, out: &Value) -> String {
    match verb {
        Verb::Record => {
            let rows = out["recorded"].as_array().cloned().unwrap_or_default();
            let mut lines = vec![format!("recorded {} score row(s)", rows.len())];
            for row in &rows {
                lines.push(format!(
                    "  {} {} {} score {} {}",
                    row["check"].as_str().unwrap_or_default(),
                    row["subject"].as_str().unwrap_or_default(),
                    row["label"].as_str().unwrap_or_default(),
                    row["score"],
                    if row["passed"] == true { "passed" } else { "failed" },
                ));
            }
            lines.join("\n")
        }
        Verb::CalibrationAdd => format!(
            "labeled {} as {} by {}",
            out["labeled"]["cell"].as_str().unwrap_or_default(),
            out["labeled"]["label"].as_str().unwrap_or_default(),
            out["labeled"]["by"].as_str().unwrap_or_default(),
        ),
        Verb::CalibrationStatus => format!(
            "scorer {} (rubric_sha {}): {} — labeled {}, scored {}, agree {}, false_fail {}, owner_labels {}\ncalibrated needs {} scored, {} agreeing and at most {} false fails",
            out["scorer"].as_str().unwrap_or_default(),
            out["rubric_sha"].as_str().unwrap_or_default(),
            out["status"].as_str().unwrap_or_default(),
            out["labeled"],
            out["scored"],
            out["agree"],
            out["false_fail"],
            out["owner_labels"],
            scores::CALIBRATION_LABELED,
            scores::CALIBRATION_AGREE,
            scores::CALIBRATION_FALSE_FAIL,
        ),
    }
}

pub fn try_native(args: &[OsString], t0: Instant) -> Option<ExitCode> {
    let opts = parse(args)?;
    Some(run(&opts, t0))
}

fn run(opts: &Opts, t0: Instant) -> ExitCode {
    let cmd = opts.verb.cmd();
    let Ok(cwd) = std::env::current_dir() else {
        eprintln!("bee {cmd}: no current directory");
        return ExitCode::FAILURE;
    };
    let roots = match resolve_store_root_worktree(&cwd) {
        RootsWt::Go(r) => r,
        RootsWt::Unsupported(why) => return emit_unsupported_root(&cwd, cmd, opts.json(), t0, &why),
        RootsWt::None => return emit_no_root_error(&cwd, cmd, opts.json(), t0),
    };
    let root = roots.main_root();
    match execute(&root, opts, &crate::hooks::adapter::now_iso()) {
        Ok(out) => {
            if opts.json() {
                println!("{}", jsjson::stringify_pretty(&out));
            } else {
                println!("{}", render_text(opts.verb, &out));
            }
            record_timing(&roots.root, cmd, t0, true);
            ExitCode::SUCCESS
        }
        Err(why) => {
            if opts.json() {
                println!("{}", jsjson::stringify_pretty(&json!({"error": why})));
            } else {
                eprintln!("bee {cmd}: {why}");
            }
            crate::errors::note_refusal(&format!("bee {cmd}: {why}"));
            record_timing(&roots.root, cmd, t0, false);
            ExitCode::FAILURE
        }
    }
}
