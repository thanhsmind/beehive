use super::*;
use crate::jsjson;
use crate::verbs::reservations as rsv;
use crate::verbs::reservations::{FlagV, Out};
use crate::verbs::worktree::run_git;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

const TRACE_KEY: &str = "acceptance";
const SCHEMA: &str = "acceptance/1";
const ROUND_CAP: u32 = 3;
const VERB: &str = "cells acceptance";

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum State {
    Open,
    Agreed,
    Disputed,
}

impl State {
    fn word(self) -> &'static str {
        match self {
            State::Open => "open",
            State::Agreed => "agreed",
            State::Disputed => "disputed",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub(crate) enum Verdict {
    #[serde(rename = "PASS")]
    Pass,
    #[serde(rename = "NEEDS_REVISION")]
    NeedsRevision,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Ruling {
    Uphold,
    Overrule,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub(crate) struct Evaluation {
    key: String,
    commit: String,
    verdict: Verdict,
    counted: bool,
    new_evidence: Option<String>,
    reply: Option<String>,
    recorded_at: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub(crate) struct Dispute {
    cause: String,
    at: String,
    finding: Vec<Value>,
    answer: String,
    commits: Vec<String>,
    decision_owed: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
struct Ruled {
    ruling: Ruling,
    reason: String,
    at: String,
}

fn count<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u32, D::Error> {
    Ok(f64::deserialize(deserializer)? as u32)
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub(crate) struct Pass {
    #[serde(deserialize_with = "count")]
    pass: u32,
    check_cell: String,
    opened_at: String,
    reason: Option<String>,
    state: State,
    #[serde(deserialize_with = "count")]
    rounds: u32,
    evaluations: Vec<Evaluation>,
    dispute: Option<Dispute>,
    ruling: Option<Ruled>,
}

impl Pass {
    fn new(pass: u32, check_cell: String, reason: Option<String>, at: String) -> Pass {
        Pass {
            pass,
            check_cell,
            opened_at: at,
            reason,
            state: State::Open,
            rounds: 0,
            evaluations: Vec::new(),
            dispute: None,
            ruling: None,
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Record {
    schema: String,
    passes: Vec<Pass>,
}

#[derive(Default, Clone)]
pub(crate) struct Extras {
    pub(crate) commit: Option<String>,
    pub(crate) check_cell: Option<String>,
    pub(crate) new_evidence: Option<String>,
    pub(crate) reply: Option<String>,
}

pub(crate) struct Incoming {
    check_cell: String,
    commit: String,
    verdict: Verdict,
    checks: Value,
    new_evidence: Option<String>,
    reply: Option<String>,
    stored_answer: Option<String>,
    at: String,
    upheld_content: bool,
}

#[derive(Debug)]
pub(crate) enum Outcome {
    Duplicate,
    Refused(String),
    Recorded(Box<Pass>),
}

fn evaluation_key(pass: u32, incoming: &Incoming) -> String {
    let parts = json!([pass, incoming.commit, incoming.verdict, incoming.checks, incoming.new_evidence]);
    Sha256::digest(jsjson::stringify(&parts).as_bytes()).iter().map(|byte| format!("{byte:02x}")).collect()
}

fn failed_checks(checks: &Value) -> Vec<Value> {
    checks
        .as_array()
        .into_iter()
        .flatten()
        .filter(|check| check.get("status").and_then(Value::as_str) == Some("FAIL"))
        .cloned()
        .collect()
}

pub(crate) fn step(pass: &Pass, incoming: &Incoming, same_content: bool) -> Outcome {
    if incoming.check_cell != pass.check_cell {
        return Outcome::Refused(format!(
            "pass {} belongs to check cell {}, not {}",
            pass.pass, pass.check_cell, incoming.check_cell
        ));
    }
    let key = evaluation_key(pass.pass, incoming);
    if pass.evaluations.iter().any(|known| known.key == key) {
        return Outcome::Duplicate;
    }
    if pass.state == State::Disputed {
        return Outcome::Refused(format!("pass {} is disputed and takes no more evaluation", pass.pass));
    }
    if incoming.upheld_content && incoming.verdict == Verdict::Pass {
        return Outcome::Refused("the ruling upheld the finding on this content, so a repair comes first".to_string());
    }
    let repaired = !pass.evaluations.is_empty() && !same_content;
    let counted = repaired && pass.rounds < ROUND_CAP;
    let mut next = pass.clone();
    next.rounds += u32::from(counted);
    let cause = match incoming.verdict {
        Verdict::Pass => None,
        Verdict::NeedsRevision if pass.evaluations.is_empty() => None,
        Verdict::NeedsRevision if !repaired && incoming.new_evidence.is_none() => Some("no new repair or evidence"),
        Verdict::NeedsRevision if repaired && next.rounds >= ROUND_CAP => Some("three rounds"),
        Verdict::NeedsRevision => None,
    };
    next.state = match (incoming.verdict, cause) {
        (Verdict::Pass, _) => State::Agreed,
        (Verdict::NeedsRevision, None) => State::Open,
        (Verdict::NeedsRevision, Some(_)) => State::Disputed,
    };
    next.evaluations.push(Evaluation {
        key,
        commit: incoming.commit.clone(),
        verdict: incoming.verdict,
        counted,
        new_evidence: incoming.new_evidence.clone(),
        reply: incoming.reply.clone(),
        recorded_at: incoming.at.clone(),
    });
    next.dispute = cause.map(|cause| {
        let answer = next.evaluations.iter().rev().find_map(|e| e.reply.clone());
        let commits = next.evaluations.iter().rev().take(2).rev().map(|e| e.commit.clone()).collect();
        Dispute {
            cause: cause.to_string(),
            at: incoming.at.clone(),
            finding: failed_checks(&incoming.checks),
            answer: answer.or_else(|| incoming.stored_answer.clone()).unwrap_or_else(|| "no answer stored".to_string()),
            commits,
            decision_owed: "uphold the finding or overrule it, then open the next pass with --open --ruling <uphold|overrule> --reason <text>".to_string(),
        }
    });
    Outcome::Recorded(Box::new(next))
}

fn read_record(trace: Option<&Value>) -> Result<Record, String> {
    match trace.and_then(|t| t.get(TRACE_KEY)).filter(|v| !v.is_null()) {
        None => Ok(Record { schema: SCHEMA.to_string(), passes: Vec::new() }),
        Some(value) => serde_json::from_value::<Record>(value.clone())
            .ok()
            .filter(|record| record.schema == SCHEMA)
            .ok_or_else(|| "trace.acceptance cannot be read as acceptance/1".to_string()),
    }
}

fn packet_text(id: &str, pass: &Pass) -> String {
    let Some(dispute) = &pass.dispute else { return String::new() };
    let packet = serde_json::to_value(dispute).unwrap_or(Value::Null);
    format!(
        "Disputed pass {} of {id} (check cell {}, {} round(s)) — the Leader decides:\n{}",
        pass.pass,
        pass.check_cell,
        pass.rounds,
        jsjson::stringify_pretty(&packet)
    )
}

fn text_at<'a>(value: &'a Value, path: &[&str]) -> Option<&'a str> {
    path.iter()
        .try_fold(value, |value, key| value.get(key))
        .and_then(Value::as_str)
        .map(js_trim)
        .filter(|s| !s.is_empty())
}

fn stored_answer(cell: &Value) -> Option<String> {
    let dissent = cell
        .get("trace")
        .and_then(|t| t.get("dissent"))
        .and_then(Value::as_array)
        .and_then(|a| a.last())
        .and_then(|d| text_at(d, &["claim"]).map(|claim| match text_at(d, &["alternative"]) {
            Some(alternative) => format!("{claim} — alternative: {alternative}"),
            None => claim.to_string(),
        }));
    dissent.or_else(|| {
        text_at(cell, &["trace", "report", "outcome"]).or_else(|| text_at(cell, &["trace", "outcome"])).map(str::to_string)
    })
}

fn feature_of(cell: &Value) -> &str {
    cell.get("feature").and_then(Value::as_str).unwrap_or("")
}

fn check_cells(root: &Path, cell: &Value) -> MR<Vec<String>> {
    let Some(id) = cell.get("id").and_then(Value::as_str) else { return Ok(Vec::new()) };
    if cell.get(CHECK_RULE_KEY).is_none_or(Value::is_null) {
        return Ok(Vec::new());
    }
    let all = crate::verbs::drivers::list_cells_including_archive(root, feature_of(cell), None).map_err(|_| Fail::Delegate)?;
    Ok(all
        .iter()
        .filter(|c| c.get("status").and_then(Value::as_str) != Some("dropped"))
        .filter(|c| has_dependent_with_role_test(std::slice::from_ref(*c), id, false))
        .filter_map(|c| c.get("id").and_then(Value::as_str).map(str::to_string))
        .collect())
}

fn choose_check_cell(id: &str, dependents: &[String], named: Option<&str>, current: Option<&str>) -> Result<String, String> {
    match (named, current) {
        (Some(named), _) if dependents.iter().any(|d| d == named) => Ok(named.to_string()),
        (Some(named), _) => Err(format!("{named} is no role test cell that depends on {id}")),
        (None, Some(current)) => Ok(current.to_string()),
        (None, None) => match dependents {
            [only] => Ok(only.clone()),
            _ => Err(format!("more than one test cell depends on {id} ({}); name one with --check-cell", dependents.join(", "))),
        },
    }
}

fn matches_cell_file(path: &str, files: &[String]) -> bool {
    let chars: Vec<char> = path.chars().collect();
    files.iter().any(|file| {
        let file = file.trim_end_matches('/');
        path == file
            || path.strip_prefix(file).is_some_and(|rest| rest.starts_with('/'))
            || (file.contains('*')
                && crate::hooks::write_guard::glob_match(&crate::hooks::write_guard::glob_tokens(file), &chars))
    })
}

fn content(checkout: &Path, rev: &str, files: &[String]) -> Result<Vec<String>, String> {
    let out = run_git(checkout, &["ls-tree", "-r", "-z", "--full-tree", rev]);
    if out.status != Some(0) {
        return Err(format!("git cannot read {rev}"));
    }
    Ok(out
        .stdout
        .unwrap_or_default()
        .split('\u{0}')
        .filter(|entry| entry.split_once('\t').is_some_and(|(_, path)| matches_cell_file(path, files)))
        .map(str::to_string)
        .collect())
}

fn resolve_commit(checkout: &Path, name: &str) -> Option<String> {
    let spec = format!("{name}^{{commit}}");
    let out = run_git(checkout, &["rev-parse", "--verify", "--quiet", "--end-of-options", &spec]);
    out.stdout.filter(|_| out.status == Some(0)).map(|sha| sha.trim().to_string())
}

fn granted_worktree(root: &Path, feature: &str) -> Option<PathBuf> {
    crate::verbs::status_full::find_granted_worktree_for_feature(root, feature).map(|(_, path)| PathBuf::from(path))
}

pub(crate) fn checkout_head(root: &Path, feature: &str) -> Option<String> {
    let worktree = granted_worktree(root, feature);
    resolve_commit(worktree.as_deref().unwrap_or(root), "HEAD")
}

pub(crate) struct Naming {
    pub(crate) cell: String,
    pub(crate) capped: bool,
    pub(crate) files: Vec<String>,
}

fn unnamed_changes(
    checkout: &Path,
    agreed: &str,
    namings: impl FnOnce() -> Vec<Naming>,
) -> Result<Vec<(String, Option<String>)>, String> {
    let out = run_git(checkout, &["diff", "--name-only", "--no-renames", "-z", agreed, "HEAD", "--"]);
    if out.status != Some(0) {
        return Err(format!("git cannot compare {agreed} with HEAD"));
    }
    let changed: Vec<String> =
        out.stdout.unwrap_or_default().split('\u{0}').filter(|path| counted_path(path)).map(str::to_string).collect();
    if changed.is_empty() {
        return Ok(Vec::new());
    }
    let namings = namings();
    Ok(changed
        .into_iter()
        .filter_map(|path| {
            let mut holders = namings.iter().filter(|naming| matches_cell_file(&path, &naming.files)).peekable();
            let uncapped = holders.peek().map(|naming| naming.cell.clone());
            (!holders.any(|naming| naming.capped)).then_some((path, uncapped))
        })
        .collect())
}

pub(crate) enum Judged {
    Untracked,
    Duplicate(String),
    Recorded { record: Value, note: String },
}

fn refusal(id: &str, why: String) -> Fail {
    Fail::Thrown(format!("recordJudgeVerdict: cell \"{id}\" — {why}. Nothing was written."))
}

pub(crate) fn judge(root: &Path, cell: &Value, verdict_map: &Map<String, Value>, extras: &Extras) -> MR<Judged> {
    let dependents = check_cells(root, cell)?;
    if dependents.is_empty() {
        return Ok(Judged::Untracked);
    }
    let id = cell.get("id").and_then(Value::as_str).unwrap_or("");
    let mut record = read_record(cell.get("trace")).map_err(|why| refusal(id, why))?;
    let current = record.passes.last();
    let check_cell = choose_check_cell(id, &dependents, extras.check_cell.as_deref(), None)
        .map_err(|why| refusal(id, why))?;
    let pass = current
        .cloned()
        .unwrap_or_else(|| Pass::new(1, check_cell.clone(), None, utc_now()));
    let Some(named) = extras.commit.as_deref() else {
        return Err(refusal(id, "--commit <sha> of the checked commit is required".to_string()));
    };
    let feature = feature_of(cell);
    let worktree = granted_worktree(root, feature);
    let checkout = worktree.as_deref().unwrap_or(root);
    let Some(commit) = resolve_commit(checkout, named) else {
        return Err(refusal(id, format!("stale evaluation: git cannot read commit {named}")));
    };
    let evidence = collect_evidence(root, feature, worktree.as_deref());
    let files = evidence.cell_files(cell).map_err(|why| refusal(id, format!("stale evaluation: {why}")))?;
    let audited = content(checkout, &commit, &files).map_err(|why| refusal(id, format!("stale evaluation: {why}")))?;
    let upheld = record
        .passes
        .split_last()
        .and_then(|(_, earlier)| earlier.iter().rev().find_map(|p| p.ruling.as_ref().map(|ruled| (ruled.ruling, p))))
        .filter(|(ruling, _)| *ruling == Ruling::Uphold)
        .and_then(|(_, p)| p.evaluations.last());
    let audited_as = |last: &Evaluation| content(checkout, &last.commit, &files).is_ok_and(|previous| previous == audited);
    let same_content = pass.evaluations.last().is_some_and(audited_as);
    let upheld_content = upheld.is_some_and(audited_as);
    let trimmed = |value: &Option<String>| value.as_deref().map(js_trim).filter(|s| !s.is_empty()).map(str::to_string);
    let incoming = Incoming {
        check_cell,
        commit: commit.clone(),
        verdict: match verdict_map.get("verdict").and_then(Value::as_str) {
            Some("PASS") => Verdict::Pass,
            _ => Verdict::NeedsRevision,
        },
        checks: verdict_map.get("checks").cloned().unwrap_or(Value::Null),
        new_evidence: trimmed(&extras.new_evidence),
        reply: trimmed(&extras.reply),
        stored_answer: stored_answer(cell),
        at: utc_now(),
        upheld_content,
    };
    match step(&pass, &incoming, same_content) {
        Outcome::Duplicate => {
            let mut text = format!("duplicate: pass {} of {id} already holds this evaluation; nothing was written.", pass.pass);
            if pass.state == State::Disputed {
                text = format!("{text}\n{}", packet_text(id, &pass));
            }
            Ok(Judged::Duplicate(text))
        }
        Outcome::Refused(why) if pass.state == State::Disputed => {
            Err(refusal(id, format!("{why}\n{}\n", packet_text(id, &pass))))
        }
        Outcome::Refused(why) => Err(refusal(id, why)),
        Outcome::Recorded(next) => {
            let next = *next;
            if content(checkout, "HEAD", &files).ok().as_ref() != Some(&audited) {
                return Err(refusal(id, format!(
                    "stale evaluation: the files of the cell at {commit} differ from the HEAD of the feature checkout"
                )));
            }
            let mut note = format!("Acceptance pass {}: {}, {} round(s).", next.pass, next.state.word(), next.rounds);
            if next.state == State::Disputed {
                note = format!("{note}\n{}", packet_text(id, &next));
            }
            match record.passes.last_mut() {
                Some(last) => *last = next,
                None => record.passes.push(next),
            }
            let record = serde_json::to_value(record).map_err(|_| Fail::Delegate)?;
            Ok(Judged::Recorded { record, note })
        }
    }
}

pub(crate) fn preflight(root: &Path, id: &str, verdict_map: &Map<String, Value>, extras: &Extras) -> Option<String> {
    let Ok(Some(cell)) = read_cell_norm(root, id) else { return None };
    match judge(root, &cell, verdict_map, extras) {
        Err(Fail::Thrown(why)) => Some(why),
        _ => None,
    }
}

fn newest_feature_commit(root: &Path, files: &[String], feature_ids: &[&str]) -> Option<String> {
    let out = run_git(root, &["log", "--topo-order", "--grep=^cell: ", "--name-only", "--format=%x00%H%x01%B%x01"]);
    if out.status != Some(0) {
        return None;
    }
    out.stdout.unwrap_or_default().split('\u{0}').find_map(|record| {
        let mut parts = record.split('\u{1}');
        let (sha, body, names) = (parts.next()?, parts.next()?, parts.next()?);
        let ours = body
            .lines()
            .filter_map(|line| line.trim().strip_prefix("cell: "))
            .any(|id| feature_ids.contains(&id));
        (ours && names.lines().any(|path| matches_cell_file(path, files))).then(|| sha.to_string())
    })
}

pub(crate) fn unsettled_pass(cell: &Value) -> Option<String> {
    let record = match read_record(cell.get("trace")) {
        Ok(record) => record,
        Err(why) => return Some(why),
    };
    let pass = record.passes.last().filter(|pass| pass.state != State::Agreed)?;
    Some(format!("pass {} is {}", pass.pass, pass.state.word()))
}

pub(crate) fn acceptance_gap(
    root: &Path,
    cell: &Value,
    worktree: Option<&Path>,
    files: Result<Vec<String>, String>,
    feature_ids: &[&str],
    namings: impl FnOnce() -> Vec<Naming>,
) -> Option<String> {
    let record = match read_record(cell.get("trace")) {
        Ok(record) => record,
        Err(why) => return Some(why),
    };
    let Some(pass) = record.passes.last() else { return Some("it has no acceptance pass".to_string()) };
    let agreed = pass.evaluations.last().filter(|_| pass.state == State::Agreed);
    let Some(agreed) = agreed else { return unsettled_pass(cell) };
    let files = match files {
        Ok(files) => files,
        Err(why) => return Some(why),
    };
    let checkout = worktree.unwrap_or(root);
    let head = match worktree {
        Some(_) => Some("HEAD".to_string()),
        None => newest_feature_commit(root, &files, feature_ids),
    };
    let same = head.is_some_and(|head| {
        matches!(
            (content(checkout, &head, &files), content(checkout, &agreed.commit, &files)),
            (Ok(now), Ok(then)) if now == then
        )
    });
    let other = format!("pass {} was agreed on other content than the feature holds now", pass.pass);
    if !same {
        return Some(other);
    }
    worktree?;
    match unnamed_changes(checkout, &agreed.commit, namings) {
        Err(why) => Some(why),
        Ok(changed) => {
            let ((first, holder), rest) = changed.split_first()?;
            let more = if rest.is_empty() { String::new() } else { format!(" and {} more path(s)", rest.len()) };
            let naming = match holder {
                Some(cell) => format!("only cell {cell} names it, which is not capped"),
                None => "no cell of the feature names it".to_string(),
            };
            Some(format!("{other}: {first}{more} changed and {naming}"))
        }
    }
}

pub(crate) fn run_acceptance(rest: &[OsString], t0: Instant) -> Option<ExitCode> {
    let rest: Vec<&str> = rest.iter().map(|a| a.to_str()).collect::<Option<Vec<_>>>()?;
    if rest.contains(&"--help") {
        return None;
    }
    let open = rest.contains(&"--open");
    let tokens: Vec<&str> = rest.iter().copied().filter(|token| *token != "--open").collect();
    let (flags, use_json) = rsv::parse_flags(&tokens)?;
    if !rsv::keys_known(&flags, &["id", "reason", "check-cell", "ruling"]) {
        return None;
    }
    let id = flags.req_str("id")?.to_string();
    let value = |name: &str| match flags.get(name) {
        Some(FlagV::S(s)) => Some(s.clone()),
        _ => None,
    };
    let (reason, check_cell, ruling) = (value("reason"), value("check-cell"), value("ruling"));
    dispatch_serving_granted(VERB, use_json, t0, move |ctx| {
        if open {
            return open_pass(&ctx.root, &id, reason.as_deref(), check_cell.as_deref(), ruling.as_deref());
        }
        if reason.is_some() || check_cell.is_some() || ruling.is_some() {
            return Err(Fail::Thrown(format!("{VERB}: --reason, --check-cell and --ruling need --open.")));
        }
        show(&ctx.root, &id)
    })
}

fn summary(id: &str, record: &Record) -> MR<Out> {
    let Some(pass) = record.passes.last() else {
        let result = json!({"id": id, "pass": null, "state": "none", "rounds": 0, "evaluations": 0, "packet": null});
        return Ok(Out::Emit(result, format!("{id} has no acceptance pass."), 0));
    };
    let result = json!({
        "id": id,
        "pass": pass.pass,
        "check_cell": pass.check_cell,
        "state": pass.state,
        "rounds": pass.rounds,
        "evaluations": pass.evaluations.len(),
        "packet": pass.dispute,
    });
    let mut text = format!(
        "{id}: pass {} with {} is {}, {} round(s), {} evaluation(s).",
        pass.pass,
        pass.check_cell,
        pass.state.word(),
        pass.rounds,
        pass.evaluations.len()
    );
    if pass.state == State::Disputed {
        text = format!("{text}\n{}", packet_text(id, pass));
    }
    Ok(Out::Emit(result, text, 0))
}

fn show(root: &Path, id: &str) -> MR<Out> {
    let Some(cell) = read_cell_norm(root, id)? else {
        return Err(Fail::Thrown(format!("{VERB}: cell \"{id}\" not found.")));
    };
    let record = read_record(cell.get("trace")).map_err(|why| Fail::Thrown(format!("{VERB}: {why}.")))?;
    summary(id, &record)
}

fn open_pass(root: &Path, id: &str, reason: Option<&str>, check_cell: Option<&str>, ruling: Option<&str>) -> MR<Out> {
    let refuse = |why: &str| Fail::Thrown(format!("{VERB}: cell \"{id}\" — {why}. Nothing was written."));
    if crate::hooks::herding_worker_marker_set() {
        return Err(refuse("only the Leader opens a pass, and this is a herding worker"));
    }
    let Some(reason) = reason.map(js_trim).filter(|s| !s.is_empty()) else {
        return Err(refuse("--open needs --reason <text>"));
    };
    let ruling = match ruling {
        None => None,
        Some("uphold") => Some(Ruling::Uphold),
        Some("overrule") => Some(Ruling::Overrule),
        Some(_) => return Err(refuse("--ruling is uphold or overrule")),
    };
    prescan_claim(root, id)?;
    delegate_only(load_taxonomy(root))?;
    let mut guard = acquire_named_lock(root, &format!("cells:{id}"))?;
    let saved = (|| -> MR<Record> {
        assert_not_archived(root, VERB, id)?;
        let Some(cell) = read_cell_norm(root, id)? else { return Err(refuse("the cell is not found")) };
        let dependents = check_cells(root, &cell)?;
        if dependents.is_empty() {
            return Err(refuse("it has no check_rule stamp or no role test cell that depends on it"));
        }
        let mut record = read_record(cell.get("trace")).map_err(|why| refuse(&why))?;
        let disputed = record.passes.last().is_some_and(|p| p.state == State::Disputed);
        if disputed && ruling.is_none() {
            return Err(refuse("the pass is disputed, so --ruling <uphold|overrule> is required"));
        }
        if !disputed && ruling.is_some() {
            return Err(refuse("--ruling answers a disputed pass only"));
        }
        let current = record.passes.last().map(|p| p.check_cell.clone());
        let check_cell = choose_check_cell(id, &dependents, check_cell, current.as_deref()).map_err(|why| refuse(&why))?;
        let number = record.passes.last().map_or(1, |p| p.pass + 1);
        let at = utc_now();
        if let (Some(ruling), Some(last)) = (ruling, record.passes.last_mut()) {
            let word = if ruling == Ruling::Uphold { "uphold" } else { "overrule" };
            log_decision(
                root,
                &format!("«cells acceptance: the Leader ruled {word} on disputed pass {} of cell \"{id}\" — {reason}»", last.pass),
                "A ruling closes a dispute and opens the next pass; it does not accept the cell, which still needs a PASS.",
                &["cells", "acceptance"],
            )?;
            last.ruling = Some(Ruled { ruling, reason: reason.to_string(), at: at.clone() });
        }
        record.passes.push(Pass::new(number, check_cell, Some(reason.to_string()), at));
        let mut trace = merge_trace(cell.get("trace"))?;
        trace.insert(TRACE_KEY.into(), serde_json::to_value(&record).map_err(|_| Fail::Delegate)?);
        let Value::Object(mut cell_map) = cell else { return Err(Fail::Delegate) };
        cell_map.insert("trace".into(), Value::Object(trace));
        write_cell(root, &Value::Object(cell_map))?;
        Ok(record)
    })();
    guard.release();
    summary(id, &saved?)
}

pub(crate) fn extras_from(flags: &rsv::Flags) -> Option<Extras> {
    Some(Extras {
        commit: opt_string_flag(flags, "commit")?,
        check_cell: opt_string_flag(flags, "check-cell")?,
        new_evidence: opt_string_flag(flags, "new-evidence")?,
        reply: opt_string_flag(flags, "reply")?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn incoming(verdict: Verdict, commit: &str) -> Incoming {
        Incoming {
            check_cell: "t".into(),
            commit: commit.into(),
            verdict,
            checks: json!([{"id": "c", "status": "FAIL", "evidence": "e"}]),
            new_evidence: None,
            reply: None,
            stored_answer: None,
            at: "now".into(),
            upheld_content: false,
        }
    }

    fn recorded(pass: &Pass, incoming: &Incoming, same_content: bool) -> Pass {
        match step(pass, incoming, same_content) {
            Outcome::Recorded(next) => *next,
            other => panic!("{other:?}"),
        }
    }

    fn open() -> Pass {
        Pass::new(1, "t".into(), None, "now".into())
    }

    #[test]
    fn acceptance_agrees_at_once_with_zero_rounds() {
        let pass = recorded(&open(), &incoming(Verdict::Pass, "a"), false);
        assert_eq!((pass.state, pass.rounds), (State::Agreed, 0));
    }

    #[test]
    fn acceptance_drops_a_repeat_and_refuses_another_check_cell() {
        let mut first = incoming(Verdict::NeedsRevision, "a");
        let pass = recorded(&open(), &first, false);
        first.reply = Some("an answer alone is not new".into());
        assert!(matches!(step(&pass, &first, true), Outcome::Duplicate));
        first.check_cell = "other".into();
        assert!(matches!(step(&pass, &first, true), Outcome::Refused(_)));
    }

    #[test]
    fn acceptance_disputes_at_the_third_round_and_takes_no_fourth() {
        let mut pass = recorded(&open(), &incoming(Verdict::NeedsRevision, "a"), false);
        for commit in ["b", "c"] {
            pass = recorded(&pass, &incoming(Verdict::NeedsRevision, commit), false);
            assert_eq!(pass.state, State::Open);
        }
        pass = recorded(&pass, &incoming(Verdict::NeedsRevision, "d"), false);
        assert_eq!((pass.state, pass.rounds), (State::Disputed, 3));
        assert_eq!(pass.dispute.as_ref().map(|d| (d.cause.as_str(), d.commits.clone())), Some(("three rounds", vec!["c".into(), "d".into()])));
        assert!(matches!(step(&pass, &incoming(Verdict::Pass, "e"), false), Outcome::Refused(_)));
    }

    #[test]
    fn acceptance_disputes_an_objection_with_nothing_new() {
        let pass = recorded(&open(), &incoming(Verdict::NeedsRevision, "a"), false);
        let mut again = incoming(Verdict::NeedsRevision, "a2");
        again.stored_answer = Some("the report".into());
        let disputed = recorded(&pass, &again, true);
        assert_eq!((disputed.state, disputed.rounds), (State::Disputed, 0));
        assert_eq!(disputed.dispute.map(|d| d.answer), Some("the report".into()));
        again.new_evidence = Some("a failing run".into());
        assert_eq!(recorded(&pass, &again, true).state, State::Open);
    }

    #[test]
    fn acceptance_keeps_the_count_after_an_agreement_and_never_passes_the_cap() {
        let mut pass = recorded(&open(), &incoming(Verdict::Pass, "a"), false);
        for commit in ["b", "c", "d"] {
            pass = recorded(&pass, &incoming(Verdict::Pass, commit), false);
        }
        assert_eq!((pass.state, pass.rounds), (State::Agreed, 3));
        pass = recorded(&pass, &incoming(Verdict::NeedsRevision, "e"), false);
        assert_eq!((pass.state, pass.rounds), (State::Disputed, 3));
    }

    #[test]
    fn acceptance_door_compares_the_content_of_the_cell_files() {
        use crate::verbs::test_inputs::tests::{git, repo, write};
        let dir = repo(&[("src/a.rs", "one"), (".gitignore", ".bee/\n")]);
        let root = dir.path();
        let commit = |at: &Path, path: &str, text: &str, cell: &str| {
            write(at, path, text);
            git(at, &["add", "-A"]);
            git(at, &["commit", "-qm", &format!("{text}\n\ncell: {cell}")]);
            resolve_commit(at, "HEAD").unwrap()
        };
        let agreed = commit(root, "src/a.rs", "two", "p");
        let pass = recorded(&open(), &incoming(Verdict::Pass, &agreed), false);
        let cell = json!({"id": "p", "trace": {"acceptance": {"schema": SCHEMA, "passes": [pass]}}});
        let gap = |worktree: Option<&Path>| {
            acceptance_gap(root, &cell, worktree, Ok(vec!["src/a.rs".into()]), &["p", "fix"], || vec![Naming { cell: "p".into(), capped: true, files: vec!["src/a.rs".into()] }])
        };
        assert_eq!(gap(None), None);
        commit(root, "src/other.rs", "unrelated", "p");
        commit(root, "src/a.rs", "another feature", "x");
        assert_eq!(gap(None), None);
        let outside = tempfile::tempdir().unwrap();
        let tree = outside.path().join("wt");
        git(root, &["worktree", "add", "-q", "-b", "wt", tree.to_str().unwrap(), &agreed]);
        assert_eq!(gap(Some(&tree)), None);
        commit(&tree, "src/a.rs", "repair", "fix");
        assert!(gap(Some(&tree)).is_some_and(|why| why.contains("other content")));
        commit(root, "src/a.rs", "repair in main", "fix");
        assert!(gap(None).is_some_and(|why| why.contains("other content")));
        git(&tree, &["reset", "-q", "--hard", &agreed]);
        commit(&tree, "docs/history/f/note.md", "bookkeeping", "x");
        assert_eq!(gap(Some(&tree)), None);
        commit(&tree, "src/unnamed.rs", "nobody names this", "x");
        assert!(gap(Some(&tree)).is_some_and(|why| why.contains("src/unnamed.rs")));
    }

    #[test]
    fn acceptance_refuses_a_pass_on_the_content_an_upheld_finding_was_made_on() {
        use crate::verbs::test_inputs::tests::{git, repo, write};
        let dir = repo(&[("src/a.rs", "one"), (".gitignore", ".bee/\n")]);
        let root = dir.path();
        write(root, ".bee/cells/t.json", &json!({"id": "t", "feature": "f", "role": "test", "status": "open", "deps": ["p"]}).to_string());
        let found_on = resolve_commit(root, "HEAD").unwrap();
        let first = recorded(&open(), &incoming(Verdict::NeedsRevision, &found_on), false);
        let mut again = incoming(Verdict::NeedsRevision, &found_on);
        again.checks = json!([]);
        let disputed = recorded(&first, &again, true);
        assert_eq!(disputed.state, State::Disputed);
        let fresh = || Pass::new(2, "t".into(), Some("r".into()), "now".into());
        let reviewed = || recorded(&fresh(), &incoming(Verdict::NeedsRevision, &found_on), false);
        let judged = |next: Pass, ruling: Ruling, verdict: &str, commit: &str| {
            let mut ruled = disputed.clone();
            ruled.ruling = Some(Ruled { ruling, reason: "r".into(), at: "now".into() });
            let cell = json!({"id": "p", "feature": "f", "check_rule": 1, "files": ["src/a.rs"],
                "trace": {"acceptance": {"schema": SCHEMA, "passes": [ruled, next]}}});
            let map = json!({"verdict": verdict, "checks": []});
            let extras = Extras { commit: Some(commit.into()), ..Extras::default() };
            judge(root, &cell, map.as_object().unwrap(), &extras)
        };
        assert!(matches!(judged(fresh(), Ruling::Uphold, "PASS", &found_on), Err(Fail::Thrown(why)) if why.contains("upheld")));
        assert!(matches!(judged(fresh(), Ruling::Uphold, "NEEDS_REVISION", &found_on), Ok(Judged::Recorded { .. })));
        assert!(matches!(judged(fresh(), Ruling::Overrule, "PASS", &found_on), Ok(Judged::Recorded { .. })));
        assert!(matches!(judged(reviewed(), Ruling::Uphold, "PASS", &found_on), Err(Fail::Thrown(why)) if why.contains("upheld")));
        write(root, ".bee/cells/u.json", &json!({"id": "u", "feature": "f", "role": "test", "status": "open", "deps": ["p"]}).to_string());
        let third = |check: &str, middle: Option<Ruling>| {
            let mut ruled = disputed.clone();
            ruled.ruling = Some(Ruled { ruling: Ruling::Uphold, reason: "r".into(), at: "now".into() });
            let mut between = fresh();
            between.ruling = middle.map(|ruling| Ruled { ruling, reason: "r".into(), at: "now".into() });
            let last = Pass::new(3, check.into(), Some("r".into()), "now".into());
            let cell = json!({"id": "p", "feature": "f", "check_rule": 1, "files": ["src/a.rs"],
                "trace": {"acceptance": {"schema": SCHEMA, "passes": [ruled, between, last]}}});
            let map = json!({"verdict": "PASS", "checks": []});
            let extras = Extras { commit: Some(found_on.clone()), check_cell: Some(check.into()), ..Extras::default() };
            judge(root, &cell, map.as_object().unwrap(), &extras)
        };
        for check in ["t", "u"] {
            assert!(matches!(third(check, None), Err(Fail::Thrown(why)) if why.contains("upheld")), "{check}");
            assert!(matches!(third(check, Some(Ruling::Overrule)), Ok(Judged::Recorded { .. })), "{check}");
        }
        std::fs::remove_file(root.join(".bee/cells/u.json")).unwrap();
        write(root, "src/a.rs", "repair");
        git(root, &["commit", "-qam", "repair"]);
        let repaired = resolve_commit(root, "HEAD").unwrap();
        assert!(matches!(judged(fresh(), Ruling::Uphold, "PASS", &repaired), Ok(Judged::Recorded { .. })));
    }
}
