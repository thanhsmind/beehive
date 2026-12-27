use super::config::Stage;
use super::decided::tokens_in;
use super::judge::{self, End, Execution, Line};
use super::map::Start;
use super::plan::{Defer, Evidence, Fault, Gap, GapKind, Gone, Hit, Item, ItemCost, Spec, State, Why};
use super::record::{self, Passed, Past};
use super::snapshot::{self, Snapshotter};
use super::{Conclusion, Refusal, Report, Request, TestState};
use crate::verbs::test_runner::{self, Ran};
use crate::verbs::worktree::drop_repository_vars;
use crate::verbs::verdict::{self, copy_redacted, digest, evidence_of, execute, log_bytes, outcome_word, redact_bytes, result_rows, Meter, Row, Scratch, LOG_TAIL, RUN_DIR};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const DEFAULT_SECS: u64 = 900;
const PROBE_SECS: u64 = 10;
const VIEW_GAP: Duration = Duration::from_millis(30);

pub(super) struct Options {
    pub(super) stage: Stage,
    pub(super) base: Option<String>,
    pub(super) files: Option<Vec<String>>,
    pub(super) forced: Option<(String, String)>,
    pub(super) request_id: Option<String>,
    pub(super) full_tests: Option<String>,
    pub(super) fresh: bool,
    pub(super) claim: Option<Claim>,
}

pub(super) struct Claim {
    pub(super) reason: String,
    pub(super) name: String,
}

static CANCELLED: AtomicBool = AtomicBool::new(false);

fn cancelled() -> bool {
    CANCELLED.load(Ordering::SeqCst)
}

#[cfg(unix)]
extern "C" fn cancel(_signal: libc::c_int) {
    CANCELLED.store(true, Ordering::SeqCst);
}

struct Signals;

impl Signals {
    #[cfg(unix)]
    fn set(handler: libc::sighandler_t) {
        for signal in [libc::SIGINT, libc::SIGTERM] {
            // SAFETY: the handler only stores to an atomic flag, which is safe inside a signal handler.
            unsafe { libc::signal(signal, handler) };
        }
    }

    fn install() -> Signals {
        #[cfg(unix)]
        Signals::set(cancel as extern "C" fn(libc::c_int) as libc::sighandler_t);
        Signals
    }
}

impl Drop for Signals {
    fn drop(&mut self) {
        #[cfg(unix)]
        Signals::set(libc::SIG_DFL);
    }
}

#[cfg(target_os = "linux")]
fn group_processes(group: u32) -> Vec<(u32, Vec<String>)> {
    let Ok(listing) = std::fs::read_dir("/proc") else { return Vec::new() };
    listing
        .flatten()
        .filter_map(|entry| {
            let pid: u32 = entry.file_name().to_str()?.parse().ok()?;
            let stat = std::fs::read_to_string(entry.path().join("stat")).ok()?;
            let own: u32 = stat.get(stat.rfind(')')? + 1..)?.split_whitespace().nth(2)?.parse().ok()?;
            if own != group {
                return None;
            }
            let raw = std::fs::read(entry.path().join("cmdline")).ok()?;
            let argv = raw.split(|b| *b == 0).filter(|a| !a.is_empty()).map(|a| String::from_utf8_lossy(a).into_owned()).collect();
            Some((pid, argv))
        })
        .collect()
}

#[cfg(not(target_os = "linux"))]
fn group_processes(_group: u32) -> Vec<(u32, Vec<String>)> {
    Vec::new()
}

fn beyond(seen: &BTreeSet<Start>, declared: Option<&BTreeSet<Start>>) -> bool {
    seen.iter().any(|start| !declared.is_some_and(|d| d.contains(start)))
}

fn tail(bytes: &[u8]) -> &[u8] {
    &bytes[bytes.len().saturating_sub(LOG_TAIL as usize)..]
}

struct Runner<'a> {
    work: &'a Path,
    store: &'a Path,
    run_id: String,
    commit: String,
    scratch: Scratch,
    meter: Meter,
    evidence_max: Option<u64>,
    count: u32,
    environments: BTreeMap<Start, u64>,
}

impl Runner<'_> {
    fn stored(&self, name: &str, bytes: &[u8]) -> std::io::Result<Evidence> {
        std::fs::write(record::run_dir(self.store, &self.run_id).join(name), bytes)?;
        Ok(Evidence { path: format!(".bee/{RUN_DIR}/{}/{name}", self.run_id), sha256: digest(bytes) })
    }

    fn run(&mut self, run: &str, limit: Duration, allowed: Option<Option<&BTreeSet<Start>>>) -> std::io::Result<Execution> {
        self.count += 1;
        let id = format!("c{}", self.count);
        let folder = self.scratch.dir().join(&id);
        let [temp, evidence] = ["tmp", "evidence"].map(|kind| folder.join(kind));
        std::fs::create_dir_all(&temp)?;
        std::fs::create_dir_all(&evidence)?;
        let [out, err, results] = ["stdout", "stderr", "results"].map(|kind| folder.join(kind));
        let mut command = crate::shell::command().unwrap_or_else(|| Command::new("sh"));
        command
            .arg("-c")
            .arg(run)
            .current_dir(self.work)
            .env("TMPDIR", &temp)
            .env("TMP", &temp)
            .env("TEMP", &temp)
            .env("BEE_ACCEPTANCE_RESULTS", &results)
            .env("BEE_ACCEPTANCE_EVIDENCE", &evidence)
            .env("BEE_ACCEPTANCE_REVISION", &self.commit)
            .env("BEE_ACCEPTANCE_RUN_ID", &self.run_id)
            .stdin(Stdio::null())
            .stdout(File::create(&out)?)
            .stderr(File::create(&err)?);
        drop_repository_vars(&mut command);
        let mut pids: BTreeMap<Start, BTreeSet<u32>> = BTreeMap::new();
        let mut exceeded = false;
        let mut next = Instant::now();
        let ended = execute(command, limit, &mut self.scratch, &mut self.meter, &mut |group| {
            if Instant::now() >= next {
                next = Instant::now() + VIEW_GAP;
                for (pid, argv) in group_processes(group) {
                    for start in super::cost::process_starts(&argv) {
                        pids.entry(start).or_default().insert(pid);
                    }
                }
                if let Some(declared) = allowed {
                    exceeded = beyond(&pids.keys().copied().collect(), declared);
                }
            }
            exceeded || cancelled()
        });
        let ms;
        let end = match ended {
            Err(_) => {
                ms = 0;
                End::StartError
            }
            Ok(ended) => {
                ms = ended.duration_ms;
                if cancelled() {
                    End::Cancelled
                } else if exceeded {
                    End::CostExceeded
                } else if ended.timed_out {
                    End::Timeout
                } else if ended.stopped {
                    End::LimitHit
                } else if ended.exit_code < 0 {
                    End::Signal
                } else {
                    End::Exited(i64::from(ended.exit_code))
                }
            }
        };
        let over = self.meter.sample(self.scratch.dir());
        let end = if over && matches!(end, End::Exited(_)) { End::LimitHit } else { end };
        let tail_only = over.then_some(LOG_TAIL);
        let stdout = log_bytes(&out, tail_only)?;
        let stderr = log_bytes(&err, tail_only)?;
        let logs = vec![
            self.stored(&format!("{id}.stdout.log"), tail(&redact_bytes(stdout.clone())))?,
            self.stored(&format!("{id}.stderr.log"), tail(&redact_bytes(stderr.clone())))?,
        ];
        let kept = record::run_dir(self.store, &self.run_id).join("evidence").join(&id);
        if !over && evidence.is_dir() {
            copy_redacted(&evidence, &kept, self.evidence_max)?;
        }
        let shown = format!(".bee/{RUN_DIR}/{}/evidence/{id}", self.run_id);
        let text = String::from_utf8_lossy(&std::fs::read(&results).unwrap_or_default()).into_owned();
        let mut lines = Vec::new();
        let mut reset_failed = false;
        for row in result_rows(&text) {
            match row {
                Row::ResetFailed(_) => reset_failed = true,
                Row::Unreadable => {}
                Row::Case(case, row) => {
                    let held = evidence_of(&row, &evidence, &kept, &shown);
                    let evidence = held.entries.iter().filter_map(|e| Some(Evidence { path: e["path"].as_str()?.to_string(), sha256: e["sha256"].as_str()?.to_string() })).collect();
                    lines.push(Line { case, outcome: outcome_word(&row), evidence });
                }
            }
        }
        self.scratch.discard(&folder);
        for (start, found) in &pids {
            *self.environments.entry(*start).or_default() += found.len() as u64;
        }
        let scanned: BTreeSet<Start> = super::static_starts(self.work, run);
        for start in scanned.iter().filter(|s| !pids.contains_key(*s)) {
            *self.environments.entry(*start).or_default() += 1;
        }
        Ok(Execution { end, stdout, stderr, lines, reset_failed, seen: pids.into_keys().collect(), logs, ms })
    }
}

struct Checks<'a, 'r> {
    runner: &'r mut Runner<'a>,
    snapshotter: &'r mut Snapshotter,
    snapshot: String,
    changed: bool,
    done: BTreeMap<String, Rc<Execution>>,
    past: Past,
    proofs: Vec<Passed>,
    spent: Duration,
}

impl Checks<'_, '_> {
    fn unchanged(&mut self) -> bool {
        let same = self.snapshotter.take(self.runner.work).is_ok_and(|now| now == self.snapshot) && head(self.runner.work) == self.runner.commit;
        self.changed |= !same;
        !self.changed
    }

    fn stop(&self) -> Option<Gone> {
        if cancelled() {
            Some(Gone::Cancelled)
        } else if self.changed {
            Some(Gone::CandidateChanged)
        } else if self.runner.meter.hit.is_some() {
            Some(Gone::LimitHit)
        } else {
            None
        }
    }

    fn check(&mut self, item: &mut Item, stage: Stage, budget: &super::config::Budget, exempt: bool) -> std::io::Result<()> {
        if let Some(why) = self.stop() {
            item.state = State::Missing(why);
            return Ok(());
        }
        if item.run.is_empty() {
            item.state = State::Missing(Gone::NoDriver);
            return Ok(());
        }
        let key = record::key(&self.snapshot, budget, &record::identity(item));
        if let Some(passed) = self.past.find(self.runner.store, &key, item, stage) {
            item.state = State::Passed;
            item.evidence = passed.items();
            item.reused_from = Some(passed.run_id.clone());
            return Ok(());
        }
        let bounded = stage == Stage::Quick && !exempt;
        let execution = match self.done.get(&item.run) {
            Some(execution) => execution.clone(),
            None => {
                let own = Duration::from_secs(item.spec.timeout_secs.unwrap_or(DEFAULT_SECS));
                let limit = if bounded { own.min(Duration::from_secs(budget.quick_secs).saturating_sub(self.spent)) } else { own };
                if bounded && limit.is_zero() {
                    item.state = State::Deferred(Defer::OverBudget);
                    return Ok(());
                }
                let allowed = bounded.then_some(item.cost.starts.as_ref());
                if let Some(probe) = item.spec.ready.clone() {
                    let ready = self.runner.run(&probe, limit.min(Duration::from_secs(PROBE_SECS)), allowed)?;
                    self.spent += Duration::from_millis(ready.ms);
                    if !self.unchanged() {
                        item.state = State::Missing(Gone::CandidateChanged);
                        return Ok(());
                    }
                    if ready.end != End::Exited(0) {
                        item.state = if stage == Stage::Quick { State::Deferred(Defer::NotReady) } else { State::Missing(Gone::NotReady) };
                        return Ok(());
                    }
                }
                let execution = Rc::new(self.runner.run(&item.run, limit, allowed)?);
                self.spent += Duration::from_millis(execution.ms);
                self.done.insert(item.run.clone(), execution.clone());
                if !self.unchanged() {
                    item.state = State::Missing(Gone::CandidateChanged);
                    item.evidence = execution.logs.clone();
                    return Ok(());
                }
                execution
            }
        };
        let work = self.runner.work;
        item.state = judge::judge(item, &execution, &|path| std::fs::read(work.join(path)).ok());
        if bounded && beyond(&execution.seen, item.cost.starts.as_ref()) && !matches!(item.state, State::Failed(_)) {
            item.state = State::Missing(Gone::CostExceeded);
        }
        item.actual_ms = Some(execution.ms);
        item.exit = match execution.end {
            End::Exited(code) => Some(code),
            _ => None,
        };
        let said: Vec<Evidence> = judge::lines_of(item, &execution).flat_map(|line| line.evidence.clone()).collect();
        item.evidence = execution.logs.iter().cloned().chain(said).collect();
        if item.state == State::Passed {
            self.proofs.push(Passed::new(key, stage, &self.runner.run_id, &item.evidence));
        }
        Ok(())
    }

    fn tests(&mut self, selected: &test_runner::Affected, stage: Stage, budget: &super::config::Budget) -> (TestState, Option<String>) {
        if let Some(why) = self.stop() {
            return (TestState::Missing(why), None);
        }
        let identity = format!("tests\0{:?}", selected.commands());
        let key = record::key(&self.snapshot, budget, &identity);
        let probe = tests_item(selected.commands(), None, State::Planned);
        if let Some(passed) = self.past.find(self.runner.store, &key, &probe, stage) {
            return (TestState::Green, Some(passed.run_id.clone()));
        }
        for command in selected.commands() {
            for start in super::static_starts(self.runner.work, command) {
                *self.runner.environments.entry(start).or_default() += 1;
            }
        }
        let ran = test_runner::run_affected(self.runner.work, selected);
        if !self.unchanged() {
            return (TestState::Missing(Gone::CandidateChanged), None);
        }
        if cancelled() {
            return (TestState::Missing(Gone::Cancelled), None);
        }
        let state = match ran {
            Ok(Ran::Green) => TestState::Green,
            Ok(Ran::Red) => TestState::Red,
            Ok(Ran::Unstarted) | Err(_) => TestState::Missing(Gone::StartError),
        };
        if state == TestState::Green {
            let log = std::fs::read(self.runner.work.join(".bee/logs/test-results.json")).unwrap_or_default();
            if let Ok(evidence) = self.runner.stored("tests.json", &log) {
                self.proofs.push(Passed::new(key, stage, &self.runner.run_id, &[evidence]));
            }
        }
        (state, None)
    }
}

fn tests_item(commands: &[String], cause: Option<String>, state: State) -> Item {
    Item {
        feature: None,
        behavior: "tests".to_string(),
        entry: None,
        criteria: Vec::new(),
        check: "tests".to_string(),
        method: None,
        run: commands.join(" && "),
        observe: cause,
        why: Why { hit: Hit::Required, file: None, packages: Vec::new(), reference: None },
        cost: ItemCost { secs: None, starts: None, basis: "unknown".to_string() },
        state,
        actual_ms: None,
        exit: None,
        evidence: Vec::new(),
        reused_from: None,
        spec: Spec { expect: Vec::new(), timeout_secs: None, ready: None, risk: None },
    }
}

fn head(work: &Path) -> String {
    verdict::git(work, verdict::History::AsShown, &["rev-parse", "HEAD"]).map(|out| String::from_utf8_lossy(&out).trim().to_string()).unwrap_or_default()
}

fn usage(message: impl Into<String>) -> Refusal {
    Refusal::usage(message.into())
}

fn force(report: &mut Report, name: &str, reason: &str) -> Result<BTreeSet<String>, Refusal> {
    let named = |item: &Item| item.name() == name || item.feature.as_ref().is_some_and(|f| format!("{f}/{}", item.check) == name);
    let (mut forced, kept): (Vec<Item>, Vec<Item>) = std::mem::take(&mut report.deferred).into_iter().partition(|item| named(item));
    report.deferred = kept;
    for item in &mut forced {
        item.state = State::Planned;
    }
    report.planned.extend(forced);
    let names: BTreeSet<String> = report.planned.iter().filter(|item| named(item)).map(Item::name).collect();
    if names.is_empty() {
        return Err(usage(format!("--check {name}: the plan of this change has no such check; see bee verify impact")));
    }
    report.reasons.extend(names.iter().map(|n| format!("forced: {n} ({reason})")));
    Ok(names)
}

struct Proven {
    untrusted: Option<String>,
    tests: Option<TestState>,
    reasons: Vec<String>,
    reclaimed: bool,
}

fn settle(report: &mut Report, proven: &Proven) {
    let judged = judge::conclude(judge::Proof { stage: report.kind, planned: &mut report.planned, tests: proven.tests.as_ref(), gaps: &report.map.gaps, reclaimed: proven.reclaimed });
    report.conclusion = Some(judged.conclusion);
    report.missing = judged.missing;
    if let (Some(TestState::Missing(why)), Some(tests)) = (&proven.tests, &report.tests) {
        report.missing.push(tests_item(&tests.commands, tests.reason.clone(), State::Missing(*why)));
    }
    report.reasons = proven.reasons.iter().cloned().chain(judged.reasons).collect();
    if !report.unread.is_empty() {
        report.conclusion = report.conclusion.map(|ours| ours.lower("unverified"));
        let bases: Vec<String> = report.base.iter().chain(&report.trusted_base).cloned().collect();
        report.reasons.extend(report.unread.iter().map(|why| format!("commit_unreadable: {}", super::way_out(why, &report.default_bases, &bases))));
    }
    if let Some(why) = &proven.untrusted {
        report.conclusion = report.conclusion.map(|ours| ours.lower("unverified"));
        report.reasons.push(format!("target_unreadable: {why}"));
    }
}

fn next(report: &Report) -> Vec<String> {
    let base = report.base.as_deref().map_or("main", |b| b.get(..12).unwrap_or(b));
    let mut out = Vec::new();
    let has = |word: &str| report.missing.iter().any(|i| i.state.words().1 == Some(word));
    if matches!(report.conclusion, Some(Conclusion::LocalFail | Conclusion::Rejected)) {
        out.push(format!("fix each failed item, then run bee verify {} again", report.stage));
    }
    if has("full_suite_not_requested") {
        out.push(format!("bee verify affected --base {base} --with-full-tests \"<reason>\""));
    }
    if has("dirty_candidate") {
        out.push("commit the change, then run bee verify affected again".to_string());
    }
    if report.map.gaps.iter().any(|g| g.open) {
        out.push("the map has open gaps; bee verify upkeep lists them".to_string());
    }
    let open = || report.map.gaps.iter().filter(|g| g.open);
    let repair = |g: &&Gap| (g.kind == GapKind::RequestMissing).then(|| g.detail.split('`').nth(1).map(str::to_string)).flatten();
    let repairs: BTreeSet<String> = open().filter_map(|g| repair(&g)).collect();
    out.extend(repairs);
    if open().any(|g| g.kind != GapKind::MapWeakened && repair(&g).is_none()) {
        out.push("bee verify map --apply".to_string());
    }
    let no_check = open().filter(|g| g.kind == GapKind::NoCheck).filter_map(|g| Some(format!("{}/{}", g.feature.as_deref()?, g.behavior.as_deref()?)));
    let unjudged = report.missing.iter().filter(|i| matches!(i.state, State::Unjudged(_))).filter_map(|i| Some(format!("{}/{}", i.feature.as_deref()?, i.behavior)));
    let unproven: BTreeSet<String> = no_check.chain(unjudged).collect();
    out.extend(unproven.iter().map(|at| format!("bee verify map --proposal <file> --apply — give {at} a check with an expect that shows the value: `contains`, `json` with `equals`, or `same_as`")));
    out.extend(report.few_checks.iter().map(|what| format!("bee verify map --proposal <file> --apply — {what}; {}", super::PROVE_EACH)));
    let different: BTreeSet<String> = open()
        .filter(|g| matches!(g.kind, GapKind::MapWeakened | GapKind::RequestMissing) && !tokens_in(&g.detail).is_empty())
        .map(|g| format!("different: {}/{}: {}", g.feature.as_deref().unwrap_or_default(), g.behavior.as_deref().unwrap_or_default(), g.detail))
        .collect();
    let owned = !different.is_empty();
    if owned {
        out.extend(different);
        out.push(super::OWNER_ANSWER.to_string());
    }
    if report.kind == Stage::Quick && !matches!(report.conclusion, Some(Conclusion::LocalFail)) {
        out.push(format!("commit, then bee verify affected --base {base} proves the deferred duties"));
    }
    if owned || matches!(report.conclusion, Some(Conclusion::Unverified)) {
        out.push(super::OPEN_END.to_string());
    }
    out
}

fn refused_run(item: &Item) -> bool {
    item.state == State::Missing(Gone::RunRefused)
}

fn move_deferred(report: &mut Report) {
    let (deferred, planned): (Vec<Item>, Vec<Item>) = std::mem::take(&mut report.planned).into_iter().partition(|item| matches!(item.state, State::Deferred(_)));
    report.planned = planned;
    report.deferred.extend(deferred);
}

pub(super) fn run(work: &Path, store: &Path, options: Options) -> Result<Report, Refusal> {
    let began = Instant::now();
    let stage = options.stage;
    let covered = match &options.request_id {
        Some(id) => verdict::planned_entries(store, id).map_err(usage)?,
        None => BTreeSet::new(),
    };
    let request = Request { stage, base: options.base.clone(), files: options.files.clone() };
    let mut report = super::plan_in(work, &request, None)?;
    let untrusted = match stage {
        Stage::Affected | Stage::Full => super::trust::add(work, store, &mut report).map_err(usage)?,
        Stage::Quick => None,
    };
    if let Some(Claim { reason, name }) = &options.claim {
        report.reasons.push(format!("map_change_claim: {reason} (claimed by {name}); the claim is recorded and is no approval"));
    }
    if stage == Stage::Affected {
        super::reference::add(work, &mut report);
    }
    let forced = match &options.forced {
        Some((name, reason)) => force(&mut report, name, reason)?,
        None => BTreeSet::new(),
    };
    let config = super::config_of(work)?;
    let exempt: BTreeSet<String> = config.required.iter().filter(|r| r.stage == Stage::Quick).map(|r| format!("required/{}", r.id)).chain(forced).collect();
    let selected = match (stage, &report.base) {
        (Stage::Affected, Some(base)) => test_runner::affected(work, base),
        _ => None,
    };
    let reasons = report.reasons.clone();
    if stage == Stage::Affected {
        let dirty = snapshot::dirty(work).map_err(usage)?;
        if !dirty.is_empty() {
            for item in report.planned.iter_mut().filter(|item| !refused_run(item)) {
                item.state = State::Missing(Gone::DirtyCandidate);
            }
            let tests = report.tests.as_ref().map(|_| TestState::Missing(Gone::DirtyCandidate));
            let mut reasons = reasons;
            reasons.push(format!("dirty_candidate: {}", dirty.join(", ")));
            if let Some(report_tests) = &mut report.tests {
                report_tests.state = tests.clone();
            }
            settle(&mut report, &Proven { untrusted, tests, reasons, reclaimed: true });
            report.next = next(&report);
            return Ok(report);
        }
    }

    let refused = |refusal: verdict::policy::Refusal| Refusal { kind: refusal.kind, message: refusal.message };
    verdict::reclaim(store, None).map_err(refused)?;
    let limits = verdict::policy::limits_from_config(&crate::state::read_config_value(store)).map_err(|message| Refusal { kind: "invalid_config", message })?;
    let run_id = format!("run-{}-{}", chrono::Utc::now().format("%Y%m%dT%H%M%S%6fZ"), std::process::id());
    let _signals = Signals::install();
    let scratch = Scratch::create(store, work, &run_id, limits.max_runs).map_err(refused)?;
    let mut snapshotter = Snapshotter::default();
    let snapshot = snapshotter.take(work).map_err(usage)?;
    report.run_id = Some(run_id.clone());
    report.snapshot = Some(snapshot.clone());
    let mut runner = Runner {
        work,
        store,
        run_id: run_id.clone(),
        commit: head(work),
        scratch,
        meter: Meter::new(limits.max_entries, limits.max_bytes),
        evidence_max: limits.evidence_max_bytes,
        count: 0,
        environments: BTreeMap::new(),
    };
    let budget = report.policy.clone();
    let mut checks = Checks {
        runner: &mut runner,
        snapshotter: &mut snapshotter,
        snapshot,
        changed: false,
        done: BTreeMap::new(),
        past: if options.fresh { Past::none() } else { Past::read(store) },
        proofs: Vec::new(),
        spent: Duration::ZERO,
    };
    let by_case = |item: &Item| item.feature.as_ref().is_some_and(|f| covered.contains(&(f.clone(), item.behavior.clone())));
    for item in report.planned.iter_mut().filter(|item| !refused_run(item)) {
        if by_case(item) {
            item.state = State::Missing(Gone::CaseNotPassed);
            continue;
        }
        let exempt = exempt.contains(&item.name());
        checks.check(item, stage, &budget, exempt).map_err(|e| usage(format!("cannot run {}: {e}", item.name())))?;
    }
    move_deferred(&mut report);

    let mut tests_state = None;
    if stage == Stage::Affected {
        let declared = report.tests.as_ref().is_some_and(|t| t.selection != "nothing");
        let state = match &selected {
            Some(selected) if declared => {
                if selected.full_reason.is_some() && !selected.requested && options.full_tests.is_none() {
                    TestState::Missing(Gone::FullSuiteNotRequested)
                } else {
                    let (state, reused) = checks.tests(selected, stage, &budget);
                    if let Some(tests) = &mut report.tests {
                        tests.reused_from = reused;
                    }
                    state
                }
            }
            _ => TestState::NotNeeded,
        };
        if let Some(tests) = &mut report.tests {
            tests.state = Some(state.clone());
        }
        tests_state = Some(state);
    }
    let changed = checks.changed;
    let proofs = std::mem::take(&mut checks.proofs);
    let mut reasons = reasons;
    if let Some(reason) = &options.full_tests {
        reasons.push(format!("full tests asked: {reason}"));
    }
    if changed {
        reasons.push("candidate_changed: a check changed the checkout".to_string());
    }
    if cancelled() {
        reasons.push("cancelled".to_string());
    }

    let folder: PathBuf = runner.scratch.dir().to_path_buf();
    let Runner { scratch, meter, environments, .. } = runner;
    let reclaimed = scratch.release();
    let (entries_left, bytes_left) = verdict::measure(&folder);
    report.resources = Some(json!({
        "entries_peak": meter.entries_peak,
        "bytes_peak": meter.bytes_peak,
        "entries_left": entries_left,
        "bytes_left": bytes_left,
        "limit_hit": meter.hit,
        "not_reclaimed": !reclaimed,
    }));
    report.cost.environments = environments;
    report.cost.actual_ms = Some(began.elapsed().as_millis() as u64);
    let mut proven = Proven { untrusted, tests: tests_state, reasons, reclaimed };
    let proofs = if reclaimed { proofs } else { Vec::new() };
    settle(&mut report, &proven);
    report.next = next(&report);
    record::write(store, &run_id, &report, &proofs).map_err(usage)?;

    if let Some(id) = &options.request_id
        && !changed
        && !cancelled()
    {
        let own = report.conclusion;
        let commit = report.commit.clone().ok_or_else(|| usage("the checkout has no commit"))?;
        match verdict::run_and_decide(store, work, id, &commit) {
            Ok(decision) => {
                for item in report.planned.iter_mut().filter(|item| by_case(item) && !refused_run(item)) {
                    let row = decision.verdict["entry_points"].as_array().into_iter().flatten().find(|row| {
                        row["feature"].as_str() == item.feature.as_deref() && row["entry_point"].as_str() == Some(item.behavior.as_str())
                    });
                    item.state = match row.and_then(|row| row["state"].as_str()) {
                        Some("passed") => State::Passed,
                        Some("failed") => State::Failed(Fault::CaseFailed),
                        _ => State::Missing(Gone::CaseNotPassed),
                    };
                    item.reused_from = Some(decision.run_id.clone());
                }
                let verification = decision.verdict["verification"].as_str().unwrap_or("unverified").to_string();
                proven.reasons.push(format!("verdict {id}: {verification} {}", reason_words(&decision.verdict["reasons"])));
                settle(&mut report, &proven);
                report.conclusion = report.conclusion.map(|ours| ours.lower(&verification));
            }
            Err(why) => {
                report.reasons.push(format!("verdict {id} failed: {why}"));
                report.conclusion = own.map(|ours| ours.lower("unverified"));
            }
        }
        report.next = next(&report);
        record::write(store, &run_id, &report, &proofs).map_err(usage)?;
    }
    Ok(report)
}

fn reason_words(reasons: &Value) -> String {
    reasons.as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>().join(", ")
}
