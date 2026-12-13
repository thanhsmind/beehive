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

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = "---\nid: test-quality\nscope: [test]\nlabels:\n  - value: good\n    description: every new test catches a regression\n    score: 1\n  - value: weak\n    description: some tests catch nothing\n    score: 0\n  - value: insufficient_evidence\n    description: the evidence is too thin\n    score: 1\npassing_score: 1\nsampling_rate: 0.5\nself_improvement: false\n---\nGrade the cell.\n";
    const TS: &str = "2026-12-13T00:00:00.000Z";

    fn args(words: &[&str]) -> Vec<OsString> {
        words.iter().map(OsString::from).collect()
    }

    fn store() -> tempfile::TempDir {
        let tmp = tempfile::tempdir().unwrap();
        let dir = scores::scorers_dir(tmp.path());
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("test-quality.md"), FIXTURE).unwrap();
        tmp
    }

    fn opts(words: &[&str]) -> Opts {
        parse(&args(words)).expect("parses")
    }

    fn scores_text(root: &Path) -> String {
        std::fs::read_to_string(scores::scores_path(root)).unwrap_or_default()
    }

    fn record_args<'a>(extra: &[&'a str]) -> Vec<&'a str> {
        let mut v = vec!["scores", "record", "--scorer", "test-quality", "--subject", "c-1", "--label", "good", "--reason", "fine", "--model", "m1"];
        v.extend_from_slice(extra);
        v
    }

    #[test]
    fn scores_verbs_parse_their_flags_and_leave_other_verbs_alone() {
        let o = opts(&record_args(&["--run", "r1", "--calibration", "--json"]));
        assert_eq!(o.verb, Verb::Record);
        assert_eq!(o.value("run"), Some("r1"));
        assert!(o.json() && o.flags.contains("calibration"));
        assert_eq!(opts(&["scores", "calibration", "add", "--scorer", "s", "--cell", "c", "--label", "l", "--by", "owner"]).verb, Verb::CalibrationAdd);
        assert_eq!(opts(&["scores", "calibration", "status", "--scorer", "s", "--json"]).verb, Verb::CalibrationStatus);
        assert!(try_native(&args(&["eval", "run"]), Instant::now()).is_none());
        assert!(try_native(&args(&["scores", "record", "--bogus"]), Instant::now()).is_none());
        assert!(try_native(&args(&["scores", "calibration"]), Instant::now()).is_none());
        assert!(try_native(&args(&["scores", "calibration", "status", "--scorer"]), Instant::now()).is_none());
    }

    #[test]
    fn scores_record_appends_one_l1_row_with_the_label_score_and_the_current_rubric_sha() {
        let tmp = store();
        let out = execute_record(tmp.path(), &opts(&record_args(&["--run", "r1"])), TS).unwrap();
        assert_eq!(out["recorded"].as_array().unwrap().len(), 1);
        let rows = scores::read_rows(tmp.path());
        assert_eq!(rows.len(), 1);
        let scorer = Scorer::load(tmp.path(), "test-quality").unwrap();
        assert_eq!((rows[0].layer, rows[0].score, rows[0].passed), (scores::Layer::L1, 1.0, true));
        assert_eq!(rows[0].rubric_sha.as_deref(), Some(scorer.rubric_sha.as_str()));
        assert_eq!((rows[0].check.as_str(), rows[0].subject.as_str(), rows[0].run.as_str()), ("test-quality", "c-1", "r1"));
        assert_eq!(rows[0].model.as_deref(), Some("m1"));
        assert!(!rows[0].calibration);
    }

    #[test]
    fn scores_record_marks_a_failing_label_and_the_calibration_flag() {
        let tmp = store();
        let words = ["scores", "record", "--scorer", "test-quality", "--subject", "c-2", "--label", "weak", "--reason", "restates code", "--model", "m", "--calibration"];
        execute_record(tmp.path(), &opts(&words), TS).unwrap();
        let rows = scores::read_rows(tmp.path());
        assert_eq!((rows[0].score, rows[0].passed, rows[0].calibration), (0.0, false, true));
    }

    #[test]
    fn scores_record_refuses_an_unknown_scorer_an_unknown_label_and_an_empty_reason_and_writes_nothing() {
        let tmp = store();
        let cases: [(&[&str], &str); 4] = [
            (&["scores", "record", "--scorer", "nope", "--subject", "c", "--label", "good", "--reason", "r", "--model", "m"], "unknown scorer"),
            (&["scores", "record", "--scorer", "test-quality", "--subject", "c", "--label", "great", "--reason", "r", "--model", "m"], "no label"),
            (&["scores", "record", "--scorer", "test-quality", "--subject", "c", "--label", "good", "--reason", "  ", "--model", "m"], "reason"),
            (&["scores", "record", "--scorer", "test-quality", "--subject", "c", "--label", "good", "--reason", "r"], "--model"),
        ];
        for (words, needle) in cases {
            let err = execute_record(tmp.path(), &opts(words), TS).unwrap_err();
            assert!(err.contains(needle), "{err}");
        }
        assert_eq!(scores_text(tmp.path()), "");
    }

    fn reply(blocks: &[&str]) -> String {
        let mut text = String::from("Review done.\n");
        for b in blocks {
            text.push_str(&format!("```json score\n{b}\n```\nnotes\n"));
        }
        text
    }

    const OK_A: &str = r#"{"scorer":"test-quality","subject":"c-1","label":"good","reason":"fine"}"#;
    const OK_B: &str = r#"{"scorer":"test-quality","subject":"c-2","label":"weak","reason":"thin","model":"own"}"#;

    #[test]
    fn scores_record_from_text_records_every_block_in_one_call() {
        let tmp = store();
        let file = tmp.path().join("reply.md");
        std::fs::write(&file, reply(&[OK_A, OK_B])).unwrap();
        let words = ["scores", "record", "--from-text", file.to_str().unwrap(), "--model", "m1", "--run", "r9"];
        let out = execute_record(tmp.path(), &opts(&words), TS).unwrap();
        assert_eq!(out["recorded"].as_array().unwrap().len(), 2);
        let rows = scores::read_rows(tmp.path());
        assert_eq!(rows.iter().map(|r| r.subject.as_str()).collect::<Vec<_>>(), ["c-1", "c-2"]);
        assert_eq!(rows[0].model.as_deref(), Some("m1"));
        assert_eq!(rows[1].model.as_deref(), Some("own"));
        assert!(rows.iter().all(|r| r.run == "r9"));
    }

    #[test]
    fn scores_record_from_text_refuses_the_whole_call_when_one_block_is_invalid() {
        let tmp = store();
        let bad = [
            r#"{"scorer":"test-quality","subject":"c-3","label":"great","reason":"x"}"#,
            r#"{"scorer":"test-quality","subject":"c-3","label":"good","reason":""}"#,
            r#"{"scorer":"nope","subject":"c-3","label":"good","reason":"x"}"#,
            r#"{"scorer":"test-quality","label":"good","reason":"x"}"#,
            "{not json",
        ];
        for block in bad {
            let reply_text = reply(&[OK_A, block]);
            let err = record_from_text(tmp.path(), &opts(&["scores", "record", "--model", "m"]), &reply_text, TS).unwrap_err();
            assert!(err.contains("score block 2") && err.contains("nothing was written"), "{err}");
        }
        let file = tmp.path().join("reply.md");
        std::fs::write(&file, reply(&[OK_A, bad[0]])).unwrap();
        let words = ["scores", "record", "--from-text", file.to_str().unwrap(), "--model", "m"];
        assert!(execute_record(tmp.path(), &opts(&words), TS).is_err());
        assert_eq!(scores_text(tmp.path()), "");
    }

    #[test]
    fn scores_record_from_text_refuses_a_reply_with_no_block_and_a_missing_file() {
        let tmp = store();
        let err = record_from_text(tmp.path(), &opts(&["scores", "record", "--model", "m"]), "prose only", TS).unwrap_err();
        assert!(err.contains("no ```json score block"), "{err}");
        let words = ["scores", "record", "--from-text", "/nonexistent/reply.md", "--model", "m"];
        assert!(execute_record(tmp.path(), &opts(&words), TS).unwrap_err().contains("cannot read"));
    }

    #[test]
    fn scores_calibration_add_writes_the_label_row_and_refuses_bad_input() {
        let tmp = store();
        let ok = ["scores", "calibration", "add", "--scorer", "test-quality", "--cell", "c-1", "--label", "good", "--by", "owner"];
        execute_add(tmp.path(), &opts(&ok), TS).unwrap();
        let rows = scores::read_calibration(tmp.path(), "test-quality");
        assert_eq!((rows[0].cell.as_str(), rows[0].label.as_str(), rows[0].by.as_str(), rows[0].ts.as_str()), ("c-1", "good", "owner", TS));
        let default_by = ["scores", "calibration", "add", "--scorer", "test-quality", "--cell", "c-2", "--label", "weak"];
        execute_add(tmp.path(), &opts(&default_by), TS).unwrap();
        assert_eq!(scores::read_calibration(tmp.path(), "test-quality")[1].by, "leader");
        for words in [
            ["scores", "calibration", "add", "--scorer", "test-quality", "--cell", "c-3", "--label", "great"],
            ["scores", "calibration", "add", "--scorer", "nope", "--cell", "c-3", "--label", "good"],
            ["scores", "calibration", "add", "--scorer", "test-quality", "--cell", "", "--label", "good"],
        ] {
            assert!(execute_add(tmp.path(), &opts(&words), TS).is_err(), "{words:?}");
        }
        assert_eq!(scores::read_calibration(tmp.path(), "test-quality").len(), 2);
    }

    fn label_and_score(root: &Path, cell: &str, label: &str, scored: &str) {
        let add = ["scores", "calibration", "add", "--scorer", "test-quality", "--cell", cell, "--label", label];
        execute_add(root, &opts(&add), TS).unwrap();
        let rec = ["scores", "record", "--scorer", "test-quality", "--subject", cell, "--label", scored, "--reason", "r", "--model", "m", "--calibration"];
        execute_record(root, &opts(&rec), TS).unwrap();
    }

    fn calibrated(root: &Path) -> (Value, bool) {
        let out = execute_status(root, &opts(&["scores", "calibration", "status", "--scorer", "test-quality"])).unwrap();
        let flag = out["calibrated"].as_bool().unwrap();
        (out, flag)
    }

    #[test]
    fn scores_calibration_status_reports_the_counts_and_turns_calibrated_at_the_bar() {
        let tmp = store();
        for i in 0..15 {
            label_and_score(tmp.path(), &format!("c-{i}"), "good", "good");
        }
        let (out, flag) = calibrated(tmp.path());
        assert!(!flag);
        for key in ["labeled", "scored", "agree", "false_fail", "owner_labels"] {
            assert!(out.get(key).is_some(), "{key}");
        }
        assert_eq!((out["labeled"].as_u64(), out["agree"].as_u64()), (Some(15), Some(15)));
        for i in 15..18 {
            label_and_score(tmp.path(), &format!("c-{i}"), "good", "good");
        }
        label_and_score(tmp.path(), "c-18", "good", "weak");
        label_and_score(tmp.path(), "c-19", "weak", "weak");
        let (out, flag) = calibrated(tmp.path());
        assert!(flag, "{out}");
        assert_eq!((out["scored"].as_u64(), out["agree"].as_u64(), out["false_fail"].as_u64()), (Some(20), Some(19), Some(1)));
        assert_eq!(out["status"], "calibrated");
    }

    #[test]
    fn scores_calibration_status_stops_counting_rows_after_a_rubric_edit() {
        let tmp = store();
        for i in 0..20 {
            label_and_score(tmp.path(), &format!("c-{i}"), "good", "good");
        }
        assert!(calibrated(tmp.path()).1);
        let path = scores::scorers_dir(tmp.path()).join("test-quality.md");
        std::fs::write(&path, FIXTURE.replace("Grade the cell.", "Grade the cell with care.")).unwrap();
        let (out, flag) = calibrated(tmp.path());
        assert!(!flag);
        assert_eq!((out["labeled"].as_u64(), out["scored"].as_u64()), (Some(20), Some(0)));
        assert_eq!(out["status"], "uncalibrated");
    }

    #[test]
    fn scores_calibration_status_counts_owner_labels_and_refuses_an_unknown_scorer() {
        let tmp = store();
        let owner = ["scores", "calibration", "add", "--scorer", "test-quality", "--cell", "c-1", "--label", "good", "--by", "owner"];
        execute_add(tmp.path(), &opts(&owner), TS).unwrap();
        assert_eq!(calibrated(tmp.path()).0["owner_labels"], 1);
        assert!(execute_status(tmp.path(), &opts(&["scores", "calibration", "status", "--scorer", "nope"])).is_err());
    }

    #[test]
    fn scores_calibration_status_text_names_the_numbers() {
        let tmp = store();
        let text = render_text(Verb::CalibrationStatus, &calibrated(tmp.path()).0);
        assert!(text.contains("uncalibrated") && text.contains("labeled 0") && text.contains("owner_labels 0"), "{text}");
    }

    #[test]
    fn scores_verbs_are_in_the_registry_and_their_help_lists_their_flags() {
        let find = |name: &str| crate::catalog::entries().iter().find(|e| e.name == name).unwrap_or_else(|| panic!("{name}"));
        let record = find("scores.record");
        assert_eq!(record.invoke, "bee scores record");
        for flag in ["scorer", "subject", "label", "reason", "model", "run", "from-text", "calibration", "json"] {
            assert!(record.properties.contains_key(flag), "{flag}");
        }
        let add = find("scores.calibration.add");
        assert_eq!(add.invoke, "bee scores calibration add");
        for flag in ["scorer", "cell", "label", "by", "json"] {
            assert!(add.properties.contains_key(flag), "{flag}");
        }
        let status = find("scores.calibration.status");
        assert_eq!(status.invoke, "bee scores calibration status");
        for flag in ["scorer", "json"] {
            assert!(status.properties.contains_key(flag), "{flag}");
        }
        assert_eq!(status.required, vec!["scorer".to_string()]);
    }
}
