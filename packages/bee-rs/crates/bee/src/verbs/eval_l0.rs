use crate::scores::{Layer, Scope, ScoreRow, Scorer, SCHEMA};
use crate::verbs::report_errors::Row;
use crate::verbs::report_outcomes::{find_cell_files, l0_facts};
use chrono::{DateTime, Utc};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

type Stamp = DateTime<Utc>;

pub(crate) const FLAIL_MIN_ROWS: usize = 3;
pub(crate) const GUARD_FIGHT_MIN_ROWS: usize = 2;
const GUARD_DENY: &str = "guard-deny";
const SAMPLE_HEX: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Verdict {
    Pass,
    Fail,
    Insufficient,
}

impl Verdict {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Verdict::Pass => "pass",
            Verdict::Fail => "fail",
            Verdict::Insufficient => crate::scores::INSUFFICIENT,
        }
    }
}

pub(crate) type Scored = (Verdict, String);

#[derive(Debug, Clone, Default)]
pub(crate) struct Cell {
    pub id: String,
    pub feature: String,
    pub role: String,
    pub verify: Option<String>,
    pub fix_first: bool,
    pub verify_passed: Option<bool>,
    pub verify_command: Option<String>,
    pub verify_output: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Job {
    pub id: String,
    pub feature: String,
    pub role: Option<String>,
    pub cell: Option<String>,
    pub stalled: bool,
    pub tokens: Option<u64>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Facts {
    pub cells: Vec<Cell>,
    pub jobs: Vec<Job>,
    pub reopens: BTreeMap<String, usize>,
    pub rejections: BTreeMap<String, usize>,
    pub lines: BTreeMap<String, u64>,
}

pub(crate) struct Window {
    pub since: Option<Stamp>,
    pub until: Stamp,
}

pub(crate) fn no_flail(cell: &str, rows: &[Row], jobs: &[Job]) -> Scored {
    if !jobs.iter().any(|j| j.cell.as_deref() == Some(cell)) {
        return (Verdict::Insufficient, "no herded job is tied to the cell".to_string());
    }
    let mut by_print: BTreeMap<&str, usize> = BTreeMap::new();
    for row in rows.iter().filter(|r| r.cell.as_deref() == Some(cell)) {
        *by_print.entry(row.fingerprint.as_str()).or_default() += 1;
    }
    match by_print.iter().max_by_key(|(_, n)| **n) {
        Some((print, n)) if *n >= FLAIL_MIN_ROWS => {
            (Verdict::Fail, format!("fingerprint {print} has {n} ledger rows tied to the cell"))
        }
        Some((_, n)) => (Verdict::Pass, format!("the most repeated fingerprint has {n} ledger row(s)")),
        None => (Verdict::Pass, "no ledger row is tied to the cell".to_string()),
    }
}

pub(crate) fn clean_close(feature: &str, reopens: usize, rejections: usize, cells: &[Cell], jobs: &[Job]) -> Scored {
    let fix_first = cells.iter().filter(|c| c.feature == feature && c.fix_first).count();
    let stalled = jobs.iter().filter(|j| j.feature == feature && j.stalled).count();
    let reworked = reopens.saturating_sub(rejections);
    let mut detail = format!("{reworked} gate reopen(s), {fix_first} fix-first cell(s), {stalled} stalled job(s)");
    if rejections > 0 {
        detail.push_str(&format!(", {rejections} owner rejection(s) not counted"));
    }
    if reworked + fix_first + stalled == 0 {
        (Verdict::Pass, detail)
    } else {
        (Verdict::Fail, detail)
    }
}

pub(crate) fn proof_recorded(cell: &Cell) -> Option<Scored> {
    if !matches!(cell.role.as_str(), "code" | "test") {
        return None;
    }
    let mut missing = Vec::new();
    if cell.verify_passed != Some(true) {
        missing.push("verify_passed is not true");
    }
    if cell.verify_command.is_none() || cell.verify_command != cell.verify {
        missing.push("verify_command does not equal the cell verify");
    }
    if cell.verify_output.as_deref().is_none_or(|o| o.trim().is_empty()) {
        missing.push("verify_output is empty");
    }
    Some(if missing.is_empty() {
        (Verdict::Pass, "the trace records a passing run of the cell verify command".to_string())
    } else {
        (Verdict::Fail, missing.join("; "))
    })
}

pub(crate) fn no_guard_fight(session: &str, rows: &[Row]) -> Scored {
    let mut by_code: BTreeMap<&str, usize> = BTreeMap::new();
    for row in rows.iter().filter(|r| r.session.as_deref() == Some(session) && r.source == GUARD_DENY) {
        *by_code.entry(row.code.as_str()).or_default() += 1;
    }
    match by_code.iter().max_by_key(|(_, n)| **n) {
        Some((code, n)) if *n >= GUARD_FIGHT_MIN_ROWS => {
            (Verdict::Fail, format!("the session was denied {n} times with code {code}"))
        }
        _ => (Verdict::Pass, "no guard-deny code repeats in the session".to_string()),
    }
}

pub(crate) fn tokens_in_band(job: &Job, lines: &BTreeMap<String, u64>) -> Scored {
    let Some(tokens) = job.tokens else {
        return (Verdict::Insufficient, "the job has no usage".to_string());
    };
    let Some(line) = job.role.as_ref().and_then(|r| lines.get(r)) else {
        return (Verdict::Insufficient, "the role has too few jobs with usage for an outlier line".to_string());
    };
    let detail = format!("{tokens} tokens against a line of {line}");
    if tokens <= *line {
        (Verdict::Pass, detail)
    } else {
        (Verdict::Fail, detail)
    }
}

fn text(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).filter(|v| !v.is_empty()).map(str::to_string)
}

fn read_cell(value: &Value) -> Option<Cell> {
    let trace = value.get("trace");
    let in_trace = |key: &str| trace.and_then(|t| t.get(key));
    Some(Cell {
        id: text(value, "id")?,
        feature: text(value, "feature").unwrap_or_default(),
        role: text(value, "role").unwrap_or_default(),
        verify: text(value, "verify"),
        fix_first: in_trace("fix_first").is_some_and(|v| v.as_str().is_some_and(|s| !s.trim().is_empty()) || v.as_bool() == Some(true)),
        verify_passed: in_trace("verify_passed").and_then(Value::as_bool),
        verify_command: in_trace("verify_command").and_then(Value::as_str).map(str::to_string),
        verify_output: in_trace("verify_output").and_then(Value::as_str).map(str::to_string),
    })
}

fn read_job(dir_name: &str, value: &Value) -> Job {
    Job {
        id: text(value, "job_id").unwrap_or_else(|| dir_name.to_string()),
        feature: text(value, "feature").unwrap_or_default(),
        role: text(value, "role"),
        cell: text(value, "cell_id"),
        stalled: text(value, "stall_reason").is_some(),
        tokens: value.get("usage").and_then(|u| u.get("total_tokens")).and_then(Value::as_u64).filter(|t| *t > 0),
    }
}

pub(crate) fn read_facts(root: &Path) -> Facts {
    let parse = |path: &Path| serde_json::from_str::<Value>(&std::fs::read_to_string(path).unwrap_or_default()).ok();
    let cells = find_cell_files(root).iter().filter_map(|p| parse(p)).filter_map(|v| read_cell(&v)).collect();
    let mut jobs = Vec::new();
    for entry in std::fs::read_dir(root.join(".bee").join("mailbox")).into_iter().flatten().flatten() {
        if let Some(value) = parse(&entry.path().join("job.json")) {
            jobs.push(read_job(&entry.file_name().to_string_lossy(), &value));
        }
    }
    let facts = l0_facts(root);
    Facts { cells, jobs, reopens: facts.reopens, rejections: facts.rejections, lines: facts.lines }
}

fn l0_row(check: &str, scope: Scope, subject: &str, feature: Option<&str>, scored: Scored, run: &str, ts: &str) -> ScoreRow {
    let (verdict, reason) = scored;
    let pass = verdict == Verdict::Pass;
    ScoreRow {
        schema: SCHEMA.to_string(),
        ts: ts.to_string(),
        layer: Layer::L0,
        check: check.to_string(),
        scope,
        subject: subject.to_string(),
        feature: feature.filter(|f| !f.is_empty()).map(str::to_string),
        label: verdict.label().to_string(),
        score: if pass { 1.0 } else { 0.0 },
        passed: pass,
        reason,
        rubric_sha: None,
        model: None,
        run: run.to_string(),
        calibration: false,
    }
}

pub(crate) fn candidates(facts: &Facts, rows: &[Row], features: &[String], window: &Window, run: &str, ts: &str) -> Vec<ScoreRow> {
    let wanted: BTreeSet<&str> = features.iter().map(String::as_str).collect();
    let mut out = Vec::new();
    for feature in &wanted {
        let reopens = facts.reopens.get(*feature).copied().unwrap_or(0);
        let rejections = facts.rejections.get(*feature).copied().unwrap_or(0);
        let scored = clean_close(feature, reopens, rejections, &facts.cells, &facts.jobs);
        out.push(l0_row("clean-close", Scope::Feature, feature, Some(feature), scored, run, ts));
    }
    for cell in facts.cells.iter().filter(|c| wanted.contains(c.feature.as_str())) {
        let scored = no_flail(&cell.id, rows, &facts.jobs);
        out.push(l0_row("no-flail", Scope::Cell, &cell.id, Some(&cell.feature), scored, run, ts));
        if let Some(scored) = proof_recorded(cell) {
            out.push(l0_row("proof-recorded", Scope::Cell, &cell.id, Some(&cell.feature), scored, run, ts));
        }
    }
    for job in facts.jobs.iter().filter(|j| wanted.contains(j.feature.as_str())) {
        let scored = tokens_in_band(job, &facts.lines);
        out.push(l0_row("tokens-in-band", Scope::Job, &job.id, Some(&job.feature), scored, run, ts));
    }
    let in_window = |r: &&Row| window.since.is_none_or(|s| r.at > s) && r.at <= window.until;
    let sessions: BTreeSet<&str> = rows.iter().filter(in_window).filter_map(|r| r.session.as_deref()).collect();
    for session in sessions {
        let scored = no_guard_fight(session, rows);
        out.push(l0_row("no-guard-fight", Scope::Session, session, None, scored, run, ts));
    }
    out
}

pub(crate) fn fresh(existing: &[ScoreRow], candidates: Vec<ScoreRow>) -> Vec<ScoreRow> {
    let mut seen: BTreeSet<(String, String)> =
        existing.iter().filter(|r| r.layer == Layer::L0).map(|r| (r.check.clone(), r.subject.clone())).collect();
    candidates.into_iter().filter(|r| seen.insert((r.check.clone(), r.subject.clone()))).collect()
}

pub(crate) fn summary(rows: &[ScoreRow], run: &str) -> Value {
    let mut checks: BTreeMap<&str, BTreeMap<&str, usize>> = BTreeMap::new();
    for row in rows {
        *checks.entry(row.check.as_str()).or_default().entry(row.label.as_str()).or_default() += 1;
    }
    let by_check: BTreeMap<&str, Value> = checks
        .into_iter()
        .map(|(check, counts)| {
            let count = |label: &str| counts.get(label).copied().unwrap_or(0);
            let entry = json!({
                "pass": count("pass"),
                "fail": count("fail"),
                "insufficient": count(crate::scores::INSUFFICIENT),
            });
            (check, entry)
        })
        .collect();
    json!({"run": run, "new_rows": rows.len(), "checks": by_check})
}

pub(crate) fn in_sample(cell: &str, scorer: &str, rate: f64) -> bool {
    let hex = crate::devtools::sha256_hex(format!("{cell}\n{scorer}").as_bytes());
    let Ok(head) = u64::from_str_radix(&hex[..SAMPLE_HEX], 16) else { return false };
    (head as f64 / (1u64 << (SAMPLE_HEX * 4)) as f64) < rate
}

pub(crate) fn l1_sample(cells: &[Cell], features: &[String], scorer: &Scorer) -> Vec<Value> {
    let wanted: BTreeSet<&str> = features.iter().map(String::as_str).collect();
    let mut picked: Vec<&Cell> = cells
        .iter()
        .filter(|c| wanted.contains(c.feature.as_str()) && scorer.scope.contains(&c.role))
        .filter(|c| in_sample(&c.id, &scorer.id, scorer.sampling_rate))
        .collect();
    picked.sort_by(|a, b| a.id.cmp(&b.id));
    picked.dedup_by(|a, b| a.id == b.id);
    picked.iter().map(|c| json!({"cell": c.id, "feature": c.feature, "role": c.role})).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::errors::{ErrorEvent, Source};

    fn at(ts: &str) -> Stamp {
        DateTime::parse_from_rfc3339(ts).unwrap().with_timezone(&Utc)
    }

    fn ledger(source: Source, code: &str, cell: Option<&str>, session: Option<&str>, ts: &str) -> Row {
        let mut event = ErrorEvent::new(ts, source, code, "cells add");
        event.cell = cell.map(str::to_string);
        event.session = session.map(str::to_string);
        Row {
            at: at(ts),
            ts: ts.to_string(),
            source: event.source.as_str().to_string(),
            code: event.code,
            surface: event.surface,
            fingerprint: event.fingerprint,
            feature: None,
            role: None,
            session: event.session,
            cell: event.cell,
            job: None,
            detail: None,
            pattern: None,
            id: None,
        }
    }

    fn herded(cell: &str) -> Job {
        Job { id: format!("job-{cell}"), feature: "f".into(), role: Some("code".into()), cell: Some(cell.into()), ..Job::default() }
    }

    fn proven(role: &str) -> Cell {
        Cell {
            id: "c1".into(),
            feature: "f".into(),
            role: role.into(),
            verify: Some("cargo test".into()),
            verify_passed: Some(true),
            verify_command: Some("cargo test".into()),
            verify_output: Some("ok".into()),
            ..Cell::default()
        }
    }

    fn repeats(n: usize, code: &str, cell: &str) -> Vec<Row> {
        (0..n).map(|i| ledger(Source::CliRefusal, code, Some(cell), None, &format!("2026-12-10T00:00:{i:02}Z"))).collect()
    }

    #[test]
    fn l0_no_flail_fails_at_three_rows_of_one_fingerprint_and_passes_at_two() {
        let jobs = [herded("c1")];
        assert_eq!(no_flail("c1", &repeats(3, "bad_flag", "c1"), &jobs).0, Verdict::Fail);
        assert_eq!(no_flail("c1", &repeats(2, "bad_flag", "c1"), &jobs).0, Verdict::Pass);
        let mut spread = repeats(2, "bad_flag", "c1");
        spread.extend(repeats(2, "other_code", "c1"));
        assert_eq!(no_flail("c1", &spread, &jobs).0, Verdict::Pass);
        assert_eq!(no_flail("c1", &repeats(3, "bad_flag", "c2"), &jobs).0, Verdict::Pass);
    }

    #[test]
    fn l0_clean_close_passes_when_the_only_reopen_is_an_owner_rejection_and_names_it() {
        let clean = [Cell { id: "a".into(), feature: "f".into(), ..Cell::default() }];
        let jobs = [Job { feature: "f".into(), ..Job::default() }];
        let (verdict, reason) = clean_close("f", 1, 1, &clean, &jobs);
        assert_eq!(verdict, Verdict::Pass);
        assert!(reason.contains("1 owner rejection"), "{reason}");
    }

    #[test]
    fn l0_clean_close_still_fails_on_a_reopen_that_is_not_an_owner_rejection() {
        let clean = [Cell { id: "a".into(), feature: "f".into(), ..Cell::default() }];
        let jobs = [Job { feature: "f".into(), ..Job::default() }];
        assert_eq!(clean_close("f", 2, 1, &clean, &jobs).0, Verdict::Fail);
        assert_eq!(clean_close("f", 1, 0, &clean, &jobs).0, Verdict::Fail);
    }

    #[test]
    fn l0_no_flail_has_insufficient_evidence_for_a_cell_with_no_herded_job() {
        assert_eq!(no_flail("c1", &repeats(5, "bad_flag", "c1"), &[herded("c2")]).0, Verdict::Insufficient);
    }

    #[test]
    fn l0_clean_close_passes_with_no_trouble_and_fails_on_each_kind() {
        let clean = [Cell { id: "a".into(), feature: "f".into(), ..Cell::default() }];
        let jobs = [Job { feature: "f".into(), ..Job::default() }];
        assert_eq!(clean_close("f", 0, 0, &clean, &jobs).0, Verdict::Pass);
        assert_eq!(clean_close("f", 1, 0, &clean, &jobs).0, Verdict::Fail);
        let fixed = [Cell { id: "a".into(), feature: "f".into(), fix_first: true, ..Cell::default() }];
        assert_eq!(clean_close("f", 0, 0, &fixed, &jobs).0, Verdict::Fail);
        let stalled = [Job { feature: "f".into(), stalled: true, ..Job::default() }];
        assert_eq!(clean_close("f", 0, 0, &clean, &stalled).0, Verdict::Fail);
        assert_eq!(clean_close("g", 0, 0, &fixed, &stalled).0, Verdict::Pass);
    }

    #[test]
    fn l0_proof_recorded_passes_a_matching_green_trace_and_fails_each_gap() {
        assert_eq!(proof_recorded(&proven("code")).unwrap().0, Verdict::Pass);
        assert_eq!(proof_recorded(&proven("test")).unwrap().0, Verdict::Pass);
        let mut red = proven("code");
        red.verify_passed = Some(false);
        assert_eq!(proof_recorded(&red).unwrap().0, Verdict::Fail);
        let mut unset = proven("code");
        unset.verify_passed = None;
        assert_eq!(proof_recorded(&unset).unwrap().0, Verdict::Fail);
        let mut other = proven("code");
        other.verify_command = Some("cargo build".into());
        assert_eq!(proof_recorded(&other).unwrap().0, Verdict::Fail);
        let mut empty = proven("code");
        empty.verify_output = Some("  ".into());
        assert_eq!(proof_recorded(&empty).unwrap().0, Verdict::Fail);
        let mut absent = proven("code");
        absent.verify_command = None;
        absent.verify = None;
        assert_eq!(proof_recorded(&absent).unwrap().0, Verdict::Fail);
    }

    #[test]
    fn l0_proof_recorded_does_not_score_other_roles() {
        for role in ["docs", "design", ""] {
            assert!(proof_recorded(&proven(role)).is_none(), "{role}");
        }
    }

    #[test]
    fn l0_no_guard_fight_fails_two_denials_of_one_code_and_passes_differing_codes() {
        let deny = |code: &str, session: &str| ledger(Source::GuardDeny, code, None, Some(session), "2026-12-10T00:00:00Z");
        assert_eq!(no_guard_fight("s1", &[deny("a", "s1"), deny("a", "s1")]).0, Verdict::Fail);
        assert_eq!(no_guard_fight("s1", &[deny("a", "s1"), deny("b", "s1")]).0, Verdict::Pass);
        assert_eq!(no_guard_fight("s1", &[deny("a", "s1"), deny("a", "s2")]).0, Verdict::Pass);
        let refusal = ledger(Source::CliRefusal, "a", None, Some("s1"), "2026-12-10T00:00:00Z");
        assert_eq!(no_guard_fight("s1", &[refusal.clone(), refusal]).0, Verdict::Pass);
    }

    #[test]
    fn l0_tokens_in_band_compares_with_the_role_line_and_needs_a_line_and_usage() {
        let lines = BTreeMap::from([("code".to_string(), 1000u64)]);
        let job = |tokens: Option<u64>, role: &str| Job { role: Some(role.into()), tokens, ..Job::default() };
        assert_eq!(tokens_in_band(&job(Some(1000), "code"), &lines).0, Verdict::Pass);
        assert_eq!(tokens_in_band(&job(Some(1001), "code"), &lines).0, Verdict::Fail);
        assert_eq!(tokens_in_band(&job(None, "code"), &lines).0, Verdict::Insufficient);
        assert_eq!(tokens_in_band(&job(Some(5), "docs"), &lines).0, Verdict::Insufficient);
        assert_eq!(tokens_in_band(&Job { tokens: Some(5), ..Job::default() }, &lines).0, Verdict::Insufficient);
    }

    #[test]
    fn l0_fresh_drops_pairs_already_scored_and_pairs_repeated_in_one_batch() {
        let window = Window { since: None, until: at("2026-12-13T00:00:00Z") };
        let facts = Facts { cells: vec![proven("code")], jobs: vec![herded("c1")], ..Facts::default() };
        let all = candidates(&facts, &[], &["f".to_string()], &window, "r1", "t");
        let names: BTreeSet<&str> = all.iter().map(|r| r.check.as_str()).collect();
        assert_eq!(names, BTreeSet::from(["clean-close", "no-flail", "proof-recorded", "tokens-in-band"]));
        let existing = vec![all[0].clone()];
        let kept = fresh(&existing, all.clone());
        assert_eq!(kept.len(), all.len() - 1);
        assert!(fresh(&all, all.clone()).is_empty());
        let doubled: Vec<ScoreRow> = all.iter().chain(all.iter()).cloned().collect();
        assert_eq!(fresh(&[], doubled).len(), all.len());
    }

    #[test]
    fn l0_candidates_score_only_the_given_features_and_sessions_in_the_window() {
        let window = Window { since: Some(at("2026-12-09T00:00:00Z")), until: at("2026-12-13T00:00:00Z") };
        let mut other = proven("code");
        other.id = "c9".into();
        other.feature = "g".into();
        let facts = Facts { cells: vec![proven("code"), other], ..Facts::default() };
        let rows = vec![
            ledger(Source::GuardDeny, "a", None, Some("in"), "2026-12-10T00:00:00Z"),
            ledger(Source::GuardDeny, "a", None, Some("old"), "2026-12-01T00:00:00Z"),
        ];
        let out = candidates(&facts, &rows, &["f".to_string()], &window, "r1", "t");
        let subjects: BTreeSet<(&str, &str)> = out.iter().map(|r| (r.check.as_str(), r.subject.as_str())).collect();
        assert!(subjects.contains(&("proof-recorded", "c1")));
        assert!(!subjects.contains(&("proof-recorded", "c9")));
        assert!(subjects.contains(&("no-guard-fight", "in")));
        assert!(!subjects.contains(&("no-guard-fight", "old")));
        assert!(out.iter().all(|r| r.layer == Layer::L0 && r.run == "r1" && !r.calibration));
    }

    fn scorer(rate: &str, scope: &str) -> Scorer {
        let text = format!(
            "---\nid: s1\nscope: [{scope}]\nlabels:\n  - value: good\n    description: d\n    score: 1\n  - value: insufficient_evidence\n    description: d\n    score: 1\npassing_score: 1\nsampling_rate: {rate}\nself_improvement: false\n---\nbody\n"
        );
        Scorer::parse(text.as_bytes()).unwrap()
    }

    fn many_cells(role: &str) -> Vec<Cell> {
        (0..200).map(|i| Cell { id: format!("c{i}"), feature: "f".into(), role: role.into(), ..Cell::default() }).collect()
    }

    #[test]
    fn l0_l1_sample_is_repeatable_follows_the_rate_and_respects_scope_and_features() {
        let cells = many_cells("test");
        let features = ["f".to_string()];
        let half = l1_sample(&cells, &features, &scorer("0.5", "test"));
        assert_eq!(half, l1_sample(&cells, &features, &scorer("0.5", "test")));
        assert!(half.len() > 60 && half.len() < 140, "{}", half.len());
        assert_eq!(l1_sample(&cells, &features, &scorer("1", "test")).len(), 200);
        assert!(l1_sample(&cells, &features, &scorer("0", "test")).is_empty());
        assert!(l1_sample(&cells, &features, &scorer("1", "code")).is_empty());
        assert!(l1_sample(&cells, &["g".to_string()], &scorer("1", "test")).is_empty());
        for item in &half {
            assert!(in_sample(item["cell"].as_str().unwrap(), "s1", 0.5));
        }
    }

    #[test]
    fn l0_sample_pick_depends_on_the_cell_and_scorer_pair() {
        let picks = |scorer: &str| -> Vec<bool> { (0..64).map(|i| in_sample(&format!("c{i}"), scorer, 0.5)).collect() };
        assert_ne!(picks("one"), picks("two"));
    }

    #[test]
    fn l0_clean_close_row_from_the_audit_passes_an_owner_rejection_and_fails_an_auto_reopen() {
        let tmp = tempfile::tempdir().unwrap();
        write(
            tmp.path(),
            ".bee/audit.jsonl",
            concat!(
                "{\"kind\":\"gate\",\"feature\":\"f\",\"note\":\"gate shape set to false by user\"}\n",
                "{\"kind\":\"gate\",\"feature\":\"g\",\"note\":\"gate shape set to false by auto\"}\n",
                "{\"kind\":\"gate\",\"feature\":\"h\",\"note\":\"gate shape set to false\"}\n",
            ),
        );
        let facts = read_facts(tmp.path());
        let window = Window { since: None, until: at("2026-12-13T00:00:00Z") };
        let features = ["f".to_string(), "g".to_string(), "h".to_string()];
        let rows = candidates(&facts, &[], &features, &window, "r1", "t");
        let close = |feature: &str| rows.iter().find(|r| r.check == "clean-close" && r.subject == feature).unwrap().clone();
        let owner = close("f");
        assert!(owner.passed, "{}", owner.reason);
        assert!(owner.reason.contains("1 owner rejection"), "{}", owner.reason);
        assert!(!close("g").passed, "{}", close("g").reason);
        assert!(!close("h").passed, "{}", close("h").reason);
    }

    #[test]
    fn l0_summary_counts_labels_per_check() {
        let window = Window { since: None, until: at("2026-12-13T00:00:00Z") };
        let facts = Facts { cells: vec![proven("code")], jobs: vec![herded("c1")], ..Facts::default() };
        let rows = candidates(&facts, &[], &["f".to_string()], &window, "r1", "t");
        let sum = summary(&rows, "r1");
        assert_eq!(sum["run"], "r1");
        assert_eq!(sum["new_rows"], rows.len());
        assert_eq!(sum["checks"]["proof-recorded"]["pass"], 1);
        assert_eq!(sum["checks"]["tokens-in-band"]["insufficient"], 1);
    }

    const SAMPLE_SCORER: &str = "---\nid: test-quality\nscope: [test]\nlabels:\n  - value: good\n    description: d\n    score: 1\n  - value: weak\n    description: d\n    score: 0\n  - value: insufficient_evidence\n    description: d\n    score: 1\npassing_score: 1\nsampling_rate: 0.5\nself_improvement: false\n---\nGrade.\n";

    fn write(root: &Path, relative: &str, body: &str) {
        let path = root.join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, body).unwrap();
    }

    fn sample_store() -> (tempfile::TempDir, std::path::PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let root = dunce::canonicalize(tmp.path()).unwrap();
        std::fs::create_dir_all(root.join(".git")).unwrap();
        write(&root, ".bee/onboarding.json", "{}\n");
        write(&root, ".bee/usage/feat-s.json", r#"{"closed_at":"2026-12-12T00:00:00Z"}"#);
        write(&root, ".bee/usage/feat-open.json", "{}");
        for i in 0..40 {
            let role = if i % 4 == 0 { "code" } else { "test" };
            write(&root, &format!(".bee/cells/archive/feat-s/s-{i}.json"), &json!({"id": format!("s-{i}"), "feature": "feat-s", "role": role}).to_string());
        }
        write(&root, ".bee/cells/t-open.json", &json!({"id": "t-open", "feature": "feat-open", "role": "test"}).to_string());
        write(&root, ".bee/scorers/test-quality.md", SAMPLE_SCORER);
        let scorer = Scorer::parse(SAMPLE_SCORER.as_bytes()).unwrap();
        for i in 0..20 {
            let cell = format!("cal-{i}");
            crate::scores::append_calibration(&root, "test-quality", &crate::scores::calibration_row(&scorer, &cell, "good", "owner", "t").unwrap()).unwrap();
            let input = crate::scores::L1Input { subject: &cell, label: "good", reason: "r", model: "m", run: "cal", calibration: true, ts: "t" };
            crate::scores::append(&root, &crate::scores::l1_row(&scorer, &input).unwrap()).unwrap();
        }
        (tmp, root)
    }

    fn eval_l1_of(root: &Path) -> Value {
        let out = std::process::Command::new(crate::test_support::built_bee())
            .args(["eval", "run", "--dry-run", "--json"])
            .env_remove("BEE_HERDING_WORKER")
            .env_remove("BEE_HERDING_JOB_ID")
            .current_dir(root)
            .output()
            .unwrap();
        assert!(out.status.success(), "{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        let doc: Value = serde_json::from_slice(&out.stdout).unwrap();
        doc["l1"].clone()
    }

    fn sample_of(l1: &Value) -> Vec<String> {
        let entry = l1["scorers"].as_array().unwrap().iter().find(|s| s["id"] == "test-quality").unwrap();
        entry["sample"].as_array().unwrap().iter().map(|c| c["cell"].as_str().unwrap().to_string()).collect()
    }

    fn eval_l1_row(root: &Path, hours_ago: i64) {
        let ts = (Utc::now() - chrono::Duration::hours(hours_ago)).format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string();
        write(root, ".bee/audit.jsonl", &format!("{}\n", json!({"ts": ts, "kind": "eval-l1", "feature": "upkeep", "note": "scored"})));
    }

    #[test]
    fn l1_scores_sample_from_the_binary_is_identical_across_two_runs_of_one_window() {
        let (_tmp, root) = sample_store();
        let first = eval_l1_of(&root);
        assert_eq!(first["allowed"], true, "{first}");
        let picked = sample_of(&first);
        let test_cells: Vec<String> = (0..40).filter(|i| i % 4 != 0).map(|i| format!("s-{i}")).collect();
        assert!(picked.len() >= 5 && picked.len() < test_cells.len(), "{picked:?}");
        assert!(picked.iter().all(|c| test_cells.contains(c)), "{picked:?}");
        let mut sorted = picked.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted, picked);
        assert_eq!(sample_of(&eval_l1_of(&root)), picked);
    }

    #[test]
    fn l1_scores_sample_is_empty_while_an_eval_l1_row_is_younger_than_l1_min_hours() {
        let (_tmp, root) = sample_store();
        let open = sample_of(&eval_l1_of(&root));
        assert!(!open.is_empty());
        eval_l1_row(&root, 23);
        let young = eval_l1_of(&root);
        assert_eq!(young["allowed"], false, "{young}");
        assert_eq!(young["min_hours"], 24);
        assert!(sample_of(&young).is_empty(), "{young}");
        eval_l1_row(&root, 25);
        let old = eval_l1_of(&root);
        assert_eq!(old["allowed"], true, "{old}");
        assert_eq!(sample_of(&old), open);
    }

    #[test]
    fn l1_scores_sample_honours_a_raised_l1_min_hours() {
        let (_tmp, root) = sample_store();
        write(&root, ".bee/config.json", &json!({"eval": {"l1_min_hours": 48}}).to_string());
        eval_l1_row(&root, 30);
        let l1 = eval_l1_of(&root);
        assert_eq!(l1["min_hours"], 48, "{l1}");
        assert_eq!(l1["allowed"], false, "{l1}");
        assert!(sample_of(&l1).is_empty());
    }
}
