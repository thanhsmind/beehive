use super::plan::{self, digest, HarnessFile, Journey, Locked, Testing};
use super::policy::{self, Refusal, ACCEPTANCE_POLICY};
use super::scratch::{self, remove_any, Meter, Scratch};
use super::{fields as f, store};
use crate::verbs::feedback::has_secret;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::fs::File;
use std::io::{Read as _, Seek as _, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub(crate) const RUN_DIR: &str = "verdict-runs";
const RUN_SCHEMA: &str = "bee-acceptance-run/1";
const EXECUTOR: &str = "runner:bee-acceptance";
const HIDDEN: &str = "[redacted]";
pub(crate) const LOG_TAIL: u64 = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Commit(String);

impl Commit {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn resolve(work: &Path, revision: &str) -> Result<Commit, Refusal> {
        rev_parse(work, &format!("{revision}^{{commit}}"))
            .map(Commit)
            .ok_or_else(|| Refusal::new("unknown_revision", format!("`{revision}` names no commit in this repository")))
    }
}

pub(super) fn rev_parse(work: &Path, name: &str) -> Option<String> {
    let out = Command::new("git").current_dir(work).args(["rev-parse", "--verify", "--quiet", "--end-of-options", name]).stdin(Stdio::null()).output().ok()?;
    let sha = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (out.status.success() && !sha.is_empty()).then_some(sha)
}

pub(super) fn locked_plan(root: &Path, request_id: &str) -> Result<Locked, Refusal> {
    plan::latest(root, request_id)?.ok_or_else(|| Refusal::new("no_plan", format!("no locked plan for request {request_id}; lock one with bee verdict plan lock")))
}

fn candidate(root: &Path, request_id: &str) -> Option<(Commit, u64)> {
    store::events(root, request_id, "submit")
        .iter()
        .filter_map(|r| Some((Commit(r.get(f::REVISION)?.as_str()?.to_string()), r.get(f::SEQ)?.as_u64()?)))
        .max_by_key(|(_, seq)| *seq)
}

pub(super) struct Submitted {
    pub revision: Commit,
    pub seq: u64,
    pub unchanged: bool,
}

pub(super) fn submit(root: &Path, work: &Path, request_id: &str, revision: &str, worker: &str) -> Result<Submitted, Refusal> {
    let _guard = store::lock_store(root).map_err(Refusal::store)?;
    locked_plan(root, request_id)?;
    let revision = Commit::resolve(work, revision)?;
    if let Some((current, seq)) = candidate(root, request_id)
        && current == revision
    {
        return Ok(Submitted { revision, seq, unchanged: true });
    }
    let mut row = json!({(f::REQUEST_ID): request_id, (f::REVISION): revision.as_str(), "worker": worker});
    super::trusted::of(root, revision.as_str()).stamp(&mut row);
    let seq = store::append_event(root, "submit", row).map_err(Refusal::store)?;
    Ok(Submitted { revision, seq, unchanged: false })
}

fn redact_line(line: &str, in_key: &mut bool) -> String {
    let mut words: Vec<(usize, usize)> = Vec::new();
    let mut start = None;
    for (i, c) in line.char_indices().chain([(line.len(), ' ')]) {
        match (c.is_whitespace(), start) {
            (false, None) => start = Some(i),
            (true, Some(from)) => {
                words.push((from, i));
                start = None;
            }
            _ => {}
        }
    }
    if line.contains("PRIVATE KEY-----") && has_secret(line) {
        *in_key = true;
    }
    let mut hide = vec![*in_key; words.len()];
    if *in_key {
        *in_key = !line.contains("-----END ");
    } else {
        for width in 1..=3 {
            for (first, window) in words.windows(width).enumerate() {
                let hidden = hide[first..first + width].iter().any(|h| *h);
                if !hidden && has_secret(&line[window[0].0..window[width - 1].1]) {
                    hide[first + width - 1] = true;
                }
            }
        }
    }
    let mut out = String::with_capacity(line.len());
    let mut done = 0;
    for ((from, to), _) in words.iter().zip(&hide).filter(|(_, h)| **h) {
        out.push_str(&line[done..*from]);
        out.push_str(HIDDEN);
        done = *to;
    }
    out.push_str(&line[done..]);
    out
}

pub(super) fn redact(text: &str) -> String {
    let mut in_key = false;
    text.split_inclusive('\n').map(|line| redact_line(line, &mut in_key)).collect()
}

pub(crate) fn redact_bytes(bytes: Vec<u8>) -> Vec<u8> {
    match String::from_utf8(bytes) {
        Ok(text) => redact(&text).into_bytes(),
        Err(binary) => binary.into_bytes(),
    }
}

fn failed(what: &str, e: std::io::Error) -> Refusal {
    Refusal::store(format!("{what}: {e}"))
}

fn clear_way(tree: &Path, rel: &str) -> std::io::Result<PathBuf> {
    let mut path = tree.to_path_buf();
    let mut parts = rel.split('/').peekable();
    while let Some(part) = parts.next() {
        path.push(part);
        if parts.peek().is_some() {
            if std::fs::symlink_metadata(&path).is_ok_and(|m| !m.is_dir()) {
                std::fs::remove_file(&path)?;
            }
            if !path.is_dir() {
                std::fs::create_dir(&path)?;
            }
        }
    }
    Ok(path)
}

#[cfg(unix)]
fn mark_executable(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
}

#[cfg(not(unix))]
fn mark_executable(_path: &Path) -> std::io::Result<()> {
    Ok(())
}

fn extra_files(tree: &Path, rel: &str, locked: &[HarnessFile], out: &mut Vec<String>) -> std::io::Result<()> {
    let path = tree.join(rel);
    let Ok(meta) = std::fs::symlink_metadata(&path) else { return Ok(()) };
    if meta.is_dir() {
        for entry in std::fs::read_dir(&path)? {
            extra_files(tree, &format!("{rel}/{}", entry?.file_name().to_string_lossy()), locked, out)?;
        }
    } else if !locked.iter().any(|h| h.path == rel) {
        std::fs::remove_file(&path)?;
        out.push(rel.to_string());
    }
    Ok(())
}

fn overlay(root: &Path, tree: &Path, locked: &Locked, replaced: &mut BTreeSet<String>) -> Result<(), Refusal> {
    let Testing::Journeys { harness, .. } = &locked.plan.testing else { return Ok(()) };
    for file in &locked.harness {
        let stored = plan::copy_path(root, locked.plan.request_id.as_str(), locked.revision, &file.path);
        let bytes = std::fs::read(&stored).map_err(|e| failed(&format!("cannot read the locked harness file `{}`", file.path), e))?;
        if digest(&bytes) != file.sha256 {
            return Err(Refusal::new("harness_changed", format!("the stored copy of `{}` is not the locked bytes", file.path)));
        }
        let written = (|| {
            let target = clear_way(tree, &file.path)?;
            let same = std::fs::symlink_metadata(&target).is_ok_and(|m| m.is_file()) && std::fs::read(&target)? == bytes;
            if !same {
                remove_any(&target)?;
                std::fs::write(&target, &bytes)?;
                replaced.insert(file.path.clone());
            }
            if file.executable {
                mark_executable(&target)?;
            }
            Ok(())
        })();
        written.map_err(|e| failed(&format!("cannot write harness file `{}`", file.path), e))?;
    }
    let mut extra = Vec::new();
    for rel in harness.iter() {
        extra_files(tree, rel, &locked.harness, &mut extra).map_err(|e| failed(&format!("cannot clear harness folder `{rel}`"), e))?;
    }
    replaced.extend(extra);
    Ok(())
}

pub(crate) struct Ended {
    pub(crate) exit_code: i32,
    pub(crate) timed_out: bool,
    pub(crate) stopped: bool,
    pub(crate) duration_ms: u64,
}

#[cfg(unix)]
fn own_group(command: &mut Command) {
    use std::os::unix::process::CommandExt;
    command.process_group(0);
}

#[cfg(not(unix))]
fn own_group(_command: &mut Command) {}

pub(crate) fn execute(mut command: Command, limit: Duration, scratch: &mut Scratch, meter: &mut Meter, halt: &mut dyn FnMut(u32) -> bool) -> std::io::Result<Ended> {
    own_group(&mut command);
    let start = Instant::now();
    let mut child = command.spawn()?;
    let recorded = scratch.journey(Some(child.id()));
    let (status, timed_out, stopped) = loop {
        if let Some(status) = child.try_wait()? {
            break (status, false, false);
        }
        let over = meter.sample_when_due(scratch.dir());
        let late = start.elapsed() >= limit;
        let halted = halt(child.id());
        if over || late || halted || recorded.is_err() {
            scratch::kill_group(child.id());
            let _ = child.kill();
            break (child.wait()?, late, over);
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    scratch::kill_group(child.id());
    recorded?;
    scratch.journey(None)?;
    Ok(Ended { exit_code: status.code().unwrap_or(-1), timed_out, stopped, duration_ms: start.elapsed().as_millis() as u64 })
}

pub(crate) fn log_bytes(path: &Path, tail: Option<u64>) -> std::io::Result<Vec<u8>> {
    let mut file = File::open(path)?;
    if let Some(tail) = tail {
        let length = file.metadata()?.len();
        file.seek(SeekFrom::Start(length.saturating_sub(tail)))?;
    }
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok(bytes)
}

pub(crate) fn copy_redacted(from: &Path, to: &Path, max: Option<u64>) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let (source, target) = (entry.path(), to.join(entry.file_name()));
        let kind = entry.file_type()?;
        if kind.is_dir() {
            copy_redacted(&source, &target, max)?;
        } else if kind.is_file() && max.is_none_or(|max| entry.metadata().is_ok_and(|m| m.len() <= max)) {
            std::fs::write(target, redact_bytes(std::fs::read(source)?))?;
        }
    }
    Ok(())
}

fn inside(dir: &Path, name: &str) -> Option<PathBuf> {
    let base = std::fs::canonicalize(dir).ok()?;
    let real = std::fs::canonicalize(base.join(name)).ok()?;
    let rel = crate::path_identity::strip_root_lexical(&real, &base)?;
    real.is_file().then(|| rel.to_path_buf())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reported {
    Pass,
    Fail,
    Skip,
}

impl Reported {
    fn parse(word: &str) -> Option<Reported> {
        match word {
            "pass" => Some(Reported::Pass),
            "fail" => Some(Reported::Fail),
            "skip" => Some(Reported::Skip),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Reported::Pass => "pass",
            Reported::Fail => "fail",
            Reported::Skip => "skip",
        }
    }
}

struct Line {
    journey_id: String,
    outcome: Option<Reported>,
    expected: Value,
    actual: Value,
    reproduce: Value,
    evidence: Vec<Value>,
    read_back: Option<Value>,
    state: Reset,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reset {
    Clean,
    Failed,
}

fn outcome_of(lines: &[Line]) -> &'static str {
    match lines {
        [] => "not_run",
        [one] => one.outcome.map_or("not_run", Reported::as_str),
        _ => "conflict",
    }
}

struct Case {
    case: String,
    criterion_id: String,
    lines: Vec<Line>,
}

#[derive(Default)]
struct Collected {
    cases: Vec<Case>,
    unknown: BTreeSet<String>,
    dropped: Vec<Value>,
}

fn said(row: &Value, key: &str) -> Value {
    row.get(key).and_then(Value::as_str).map_or(Value::Null, |s| Value::String(redact(s)))
}

struct Kept {
    bytes: Vec<u8>,
    entry: Value,
}

fn keep(named: &Value, scratch: &Path, stored: &Path, shown: &str) -> Option<Kept> {
    let rel = inside(scratch, named.as_str()?)?;
    let bytes = std::fs::read(scratch.join(&rel)).ok()?;
    let copy = std::fs::read(stored.join(&rel)).ok()?;
    let entry = json!({"path": format!("{shown}/{}", rel.to_string_lossy()), "sha256": digest(&copy)});
    Some(Kept { bytes, entry })
}

impl Collected {
    fn read(&mut self, journey: &Journey, results: &str, scratch: &Path, stored: &Path, shown: &str) -> Read {
        let mut out = Read { unreadable: 0, reset_failures: Vec::new() };
        let mut state = Reset::Clean;
        for row in result_rows(results) {
            let (name, row) = match row {
                Row::ResetFailed(row) => {
                    state = Reset::Failed;
                    out.reset_failures.push(json!({"after": said(&row, "after"), (f::REASON): said(&row, "reason")}));
                    continue;
                }
                Row::Unreadable => {
                    out.unreadable += 1;
                    continue;
                }
                Row::Case(name, row) => (name, row),
            };
            let Some(case) = self.cases.iter_mut().find(|c| c.case == name) else {
                self.unknown.insert(redact(&name));
                continue;
            };
            if !journey.covers.iter().any(|c| *c == case.criterion_id) {
                continue;
            }
            let held = evidence_of(&row, scratch, stored, shown);
            self.dropped.extend(held.dropped.iter().map(|path| json!({"case": case.case, "path": path})));
            let read_back = row
                .get(f::READ_BACK)
                .and_then(|named| keep(named, scratch, stored, shown))
                .filter(|kept| !kept.bytes.is_empty() && !held.contents.contains(&kept.bytes))
                .map(|kept| kept.entry);
            case.lines.push(Line {
                journey_id: journey.id.as_str().to_string(),
                outcome: outcome_word(&row),
                expected: said(&row, "expected"),
                actual: said(&row, "actual"),
                reproduce: said(&row, "reproduce"),
                evidence: held.entries,
                read_back,
                state,
            });
        }
        out
    }
}

pub(crate) enum Row {
    ResetFailed(Value),
    Unreadable,
    Case(String, Value),
}

pub(crate) fn result_rows(results: &str) -> impl Iterator<Item = Row> + '_ {
    results.lines().filter(|l| !l.trim().is_empty()).map(|line| {
        let row: Value = serde_json::from_str(line).unwrap_or(Value::Null);
        if row.get("case").is_none() && row.get("reset").and_then(Value::as_str) == Some("failed") {
            return Row::ResetFailed(row);
        }
        match row.get("case").and_then(Value::as_str).map(str::to_string) {
            Some(name) => Row::Case(name, row),
            None => Row::Unreadable,
        }
    })
}

pub(crate) fn outcome_word(row: &Value) -> Option<Reported> {
    row.get("outcome").and_then(Value::as_str).and_then(Reported::parse)
}

pub(crate) struct Held {
    pub(crate) entries: Vec<Value>,
    pub(crate) contents: Vec<Vec<u8>>,
    pub(crate) dropped: Vec<String>,
}

pub(crate) fn evidence_of(row: &Value, scratch: &Path, stored: &Path, shown: &str) -> Held {
    let mut held = Held { entries: Vec::new(), contents: Vec::new(), dropped: Vec::new() };
    let named: Vec<&Value> = match row.get("evidence") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(items)) => items.iter().collect(),
        Some(other) => vec![other],
    };
    for item in named {
        match keep(item, scratch, stored, shown) {
            Some(kept) if kept.bytes.is_empty() => {}
            Some(kept) => {
                held.entries.push(kept.entry);
                held.contents.push(kept.bytes);
            }
            None => held.dropped.push(redact(&item.as_str().map_or_else(|| item.to_string(), str::to_string))),
        }
    }
    held
}

struct Read {
    unreadable: usize,
    reset_failures: Vec<Value>,
}

fn now() -> String {
    chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

pub(super) fn run(root: &Path, work: &Path, request_id: &str, revision: Option<&str>) -> Result<Value, Refusal> {
    scratch::reclaim(root, None)?;
    let config = crate::state::read_config_value(root);
    let limits = policy::limits_from_config(&config).map_err(|why| Refusal::new("invalid_config", why))?;
    let locked = locked_plan(root, request_id)?;
    let revision = match revision {
        Some(named) => Commit::resolve(work, named)?,
        None => candidate(root, request_id)
            .ok_or_else(|| Refusal::new("no_candidate", format!("no build was submitted for request {request_id}; run bee verdict submit or name --revision")))?
            .0,
    };
    let tree_hash = rev_parse(work, &format!("{}^{{tree}}", revision.as_str())).ok_or_else(|| Refusal::store(format!("no git tree for {}", revision.as_str())))?;
    let run_id = format!("run-{}-{}", chrono::Utc::now().format("%Y%m%dT%H%M%S%6fZ"), std::process::id());
    let mut scratch = Scratch::create(root, work, &run_id, limits.max_runs)?;
    let run_dir = root.join(".bee").join(RUN_DIR).join(&run_id);
    std::fs::create_dir(run_dir.join("evidence")).map_err(|e| failed("cannot make the evidence folder", e))?;
    let mut meter = Meter::new(limits.max_entries, limits.max_bytes);
    let (mut prepare_ms, mut run_ms) = (0, 0);

    let mut collected = Collected::default();
    for criterion in locked.plan.criteria.iter() {
        for case in criterion.proof.cases() {
            collected.cases.push(Case { case: case.to_string(), criterion_id: criterion.id.clone(), lines: Vec::new() });
        }
    }
    let journeys: Vec<&Journey> = match &locked.plan.testing {
        Testing::Journeys { journeys, .. } => journeys.iter().collect(),
        Testing::NotApplicable => Vec::new(),
    };
    let started_at = now();
    let mut replaced = BTreeSet::new();
    let mut ran = Vec::new();
    for journey in &journeys {
        if meter.hit.is_some() {
            break;
        }
        let id = journey.id.as_str();
        let preparing = Instant::now();
        let folder = scratch.dir().join(format!("j-{id}"));
        let [tree, temp, evidence] = ["tree", "tmp", "evidence"].map(|kind| folder.join(kind));
        for made in [&temp, &evidence] {
            std::fs::create_dir_all(made).map_err(|e| failed("cannot make a journey folder", e))?;
        }
        if !super::evidence::checkout(work, &tree, revision.as_str()) {
            return Err(Refusal::store(format!("cannot check out {} in a temporary worktree", revision.as_str())));
        }
        overlay(root, &tree, &locked, &mut replaced)?;
        prepare_ms += preparing.elapsed().as_millis() as u64;
        if meter.sample(scratch.dir()) {
            break;
        }
        let [out, err, results] = ["stdout", "stderr", "results"].map(|kind| folder.join(kind));
        let mut command = crate::shell::command().ok_or_else(|| Refusal::new("no_shell", "no shell to run a journey with"))?;
        command
            .arg("-c")
            .arg(&journey.command)
            .current_dir(&tree)
            .env("TMPDIR", &temp)
            .env("TMP", &temp)
            .env("TEMP", &temp)
            .env("BEE_ACCEPTANCE_RESULTS", &results)
            .env("BEE_ACCEPTANCE_EVIDENCE", &evidence)
            .env("BEE_ACCEPTANCE_REVISION", revision.as_str())
            .env("BEE_ACCEPTANCE_RUN_ID", &run_id)
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .env_remove("GIT_COMMON_DIR")
            .stdin(Stdio::null())
            .stdout(File::create(&out).map_err(|e| failed("cannot make the stdout log", e))?)
            .stderr(File::create(&err).map_err(|e| failed("cannot make the stderr log", e))?);
        let ended = execute(command, Duration::from_secs(journey.timeout_secs.get()), &mut scratch, &mut meter, &mut |_| false).map_err(|e| failed(&format!("cannot run journey {id}"), e))?;
        run_ms += ended.duration_ms;
        let over = meter.sample(scratch.dir());

        for (source, kind) in [(&out, "stdout"), (&err, "stderr")] {
            let bytes = log_bytes(source, over.then_some(LOG_TAIL)).map_err(|e| failed("cannot read a journey log", e))?;
            std::fs::write(run_dir.join(format!("{id}.{kind}.log")), redact_bytes(bytes)).map_err(|e| failed("cannot store a journey log", e))?;
        }
        let stored = run_dir.join("evidence").join(id);
        if !over && evidence.is_dir() {
            copy_redacted(&evidence, &stored, limits.evidence_max_bytes).map_err(|e| failed("cannot store the evidence", e))?;
        }
        let shown = format!(".bee/{RUN_DIR}/{run_id}/evidence/{id}");
        let results = String::from_utf8_lossy(&std::fs::read(&results).unwrap_or_default()).into_owned();
        let read = collected.read(journey, &results, &evidence, &stored, &shown);
        scratch.discard(&folder);
        ran.push(json!({
            "id": id,
            (f::EXIT_CODE): ended.exit_code,
            "timed_out": ended.timed_out,
            (f::LIMIT_STOPPED): ended.stopped,
            "duration_ms": ended.duration_ms,
            "stdout": format!(".bee/{RUN_DIR}/{run_id}/{id}.stdout.log"),
            "stderr": format!(".bee/{RUN_DIR}/{run_id}/{id}.stderr.log"),
            "unreadable_lines": read.unreadable,
            (f::RESET_FAILURES): read.reset_failures,
        }));
    }

    let cases: Vec<Value> = collected
        .cases
        .iter()
        .map(|c| {
            let first = c.lines.first();
            let covering = || journeys.iter().find(|j| j.covers.iter().any(|id| *id == c.criterion_id)).map(|j| j.id.as_str().to_string());
            json!({
                "case": c.case,
                (f::CRITERION_ID): c.criterion_id,
                "journey_id": first.map(|l| l.journey_id.clone()).or_else(covering),
                (f::OUTCOME): outcome_of(&c.lines),
                "reported": c.lines.iter().filter(|l| l.state == Reset::Clean).filter_map(|l| l.outcome.map(Reported::as_str)).collect::<Vec<_>>(),
                (f::UNRESET): c.lines.iter().any(|l| l.state == Reset::Failed),
                (f::READ_BACK): first.and_then(|l| l.read_back.clone()),
                "expected": first.map(|l| l.expected.clone()),
                "actual": first.map(|l| l.actual.clone()),
                "reproduce": first.map(|l| l.reproduce.clone()),
                (f::EVIDENCE): c.lines.iter().flat_map(|l| l.evidence.clone()).collect::<Vec<_>>(),
            })
        })
        .collect();
    let reclaiming = Instant::now();
    let folder = scratch.dir().to_path_buf();
    let reclaimed = scratch.release();
    let reclaim_ms = reclaiming.elapsed().as_millis() as u64;
    let (entries_left, bytes_left) = scratch::measure(&folder);
    let record = json!({
        (f::SCHEMA): RUN_SCHEMA,
        "run_id": run_id,
        (f::REQUEST_ID): request_id,
        (f::PROJECT): locked.plan.project,
        (f::TASK_ID): locked.plan.task_id,
        (f::REVISION): revision.as_str(),
        "tree": tree_hash,
        "criteria_revision": locked.revision,
        "plan_sha256": locked.plan_sha256,
        (f::POLICY): ACCEPTANCE_POLICY,
        (f::EXECUTOR): EXECUTOR,
        "environment": {"os": std::env::consts::OS, "arch": std::env::consts::ARCH, (f::BEE_VERSION): crate::version::BEE_VERSION},
        "started_at": started_at,
        "finished_at": now(),
        "journeys": ran,
        "cases": cases,
        (f::HARNESS_REPLACED): replaced,
        "unknown_cases": collected.unknown,
        "dropped_evidence": collected.dropped,
        "resources": {
            "entries_peak": meter.entries_peak,
            "bytes_peak": meter.bytes_peak,
            "entries_left": entries_left,
            "bytes_left": bytes_left,
            "prepare_ms": prepare_ms,
            "run_ms": run_ms,
            "reclaim_ms": reclaim_ms,
        },
        "limits": config.pointer("/acceptance/limits").cloned().unwrap_or(Value::Null),
        (f::LIMIT_HIT): meter.hit,
        (f::NOT_RECLAIMED): !reclaimed,
    });
    let content = format!("{}\n", crate::jsjson::stringify_pretty(&record));
    crate::fsutil::write_text_atomic(&run_dir.join("run.json"), &content).map_err(|e| failed("cannot write run.json", e))?;
    let _guard = store::lock_store(root).map_err(Refusal::store)?;
    let row = json!({
        (f::REQUEST_ID): request_id,
        "run_id": run_id,
        (f::REVISION): revision.as_str(),
        "tree": tree_hash,
        "criteria_revision": locked.revision,
        "run_sha256": digest(content.as_bytes()),
        (f::POLICY): ACCEPTANCE_POLICY,
    });
    store::append_event(root, "run", row).map_err(Refusal::store)?;
    Ok(record)
}
