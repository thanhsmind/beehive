use crate::audit;
use crate::jsjson;
use crate::verbs::ci_group::{self, Verdict};
use crate::verbs::deep_verify;
use crate::verbs::fix_at;
use crate::verbs::knowledge::{
    build_knowledge_used, build_knowledge_wrong, check_bundle, g_prelude_at, pre_json_scan, GPre, ORPHAN, SUSPECT,
};
use crate::verbs::reservations::{keys_known, parse_flags, FlagV, Flags};
use crate::verbs::verify::Overview;
use crate::verbs::worktree::run_git;
use chrono::DateTime;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

pub(crate) const SUSPECT_LOAD_MIN: usize = 5;
const PATHS_NAMED: usize = 3;
const SCHEMA: &str = "bee-upkeep-due/v1";
const EXIT_DUE: u8 = 10;
const FIX_AT_RUN: &str = "bee backlog fix-at verify, then bee backlog fix-at promote";
const CI_RUN: &str = "bee ci check --json";
const VERIFY_RUN: &str = "bee verify upkeep";
const REPEAT_FINGERPRINT_MIN: usize = 3;
const FIX_AT_FRESH_SECS: i64 = 7 * 24 * 60 * 60;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Knowledge,
    Verify,
    FixAt,
    Curator,
    Eval,
    Ci,
    Deep,
}

const ALL_KINDS: [Kind; 6] = [Kind::Knowledge, Kind::Verify, Kind::FixAt, Kind::Curator, Kind::Eval, Kind::Ci];

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Knowledge => "knowledge",
            Kind::Verify => "verify",
            Kind::FixAt => "fix-at",
            Kind::Curator => "curator",
            Kind::Eval => "eval",
            Kind::Ci => "ci",
            Kind::Deep => "deep",
        }
    }

    fn skill(self) -> Option<&'static str> {
        match self {
            Kind::Knowledge => Some("bee-knowledge-upkeep"),
            Kind::Verify => Some("bee-verify-upkeep"),
            Kind::FixAt | Kind::Ci => None,
            Kind::Curator => Some("bee-curating"),
            Kind::Eval => Some("bee-eval-upkeep"),
            Kind::Deep => Some("bee-deep-verify"),
        }
    }

    fn invoke(self) -> String {
        if self == Kind::Verify {
            return VERIFY_RUN.to_string();
        }
        match self.skill() {
            Some(skill) => format!("/{skill}"),
            None if self == Kind::Ci => CI_RUN.to_string(),
            None => FIX_AT_RUN.to_string(),
        }
    }

    fn audit_kind(self) -> &'static str {
        match self {
            Kind::Knowledge => "knowledge-upkeep",
            Kind::Verify => "verify-upkeep",
            Kind::FixAt => "fix-at-upkeep",
            Kind::Curator => "curator-run",
            Kind::Eval => "eval-upkeep",
            Kind::Ci => "ci-upkeep",
            Kind::Deep => "deep-verify",
        }
    }
}

struct LastRun {
    at: String,
    outcome: String,
    note: String,
}

impl LastRun {
    fn json(&self) -> Value {
        json!({"at": self.at, "outcome": self.outcome, "note": self.note})
    }
}

type Entry = (&'static str, String);

fn entries_json(entries: &[Entry]) -> Value {
    Value::Array(entries.iter().map(|(code, detail)| json!({"code": code, "detail": detail})).collect())
}

fn last_run(root: &Path, kind: Kind) -> Option<LastRun> {
    let row = audit::rows(root, Some(kind.audit_kind()), None).pop()?;
    let note = row.get("note").and_then(Value::as_str).unwrap_or_default().to_string();
    Some(LastRun {
        at: row.get("ts").and_then(Value::as_str).unwrap_or_default().to_string(),
        outcome: note.split_whitespace().next().unwrap_or_default().to_string(),
        note,
    })
}

fn epoch(iso: &str) -> Option<i64> {
    DateTime::parse_from_rfc3339(iso.trim()).ok().map(|d| d.timestamp())
}

fn newest_release_tag(root: &Path) -> Option<(String, String)> {
    let out = run_git(
        root,
        &[
            "for-each-ref",
            "--sort=-creatordate",
            "--count=1",
            "--format=%(refname:short)|%(creatordate:iso-strict)",
            "refs/tags/v*",
        ],
    );
    if out.status != Some(0) {
        return None;
    }
    let line = out.stdout?.trim().to_string();
    let (tag, at) = line.split_once('|')?;
    Some((tag.to_string(), at.to_string()))
}

fn named(paths: &[String]) -> String {
    let head: Vec<&str> = paths.iter().take(PATHS_NAMED).map(String::as_str).collect();
    let more = paths.len().saturating_sub(PATHS_NAMED);
    if more > 0 {
        format!("{} (+{more} more)", head.join(", "))
    } else {
        head.join(", ")
    }
}

fn release_and_never_run(root: &Path, last: &Option<LastRun>, reasons: &mut Vec<Entry>, info: &mut Vec<Entry>) {
    match last {
        None => reasons.push(("never_run", "no audit row of this kind has been logged".to_string())),
        Some(run) => {
            let Some((tag, tag_at)) = newest_release_tag(root) else { return };
            if let (Some(tag_epoch), Some(run_epoch)) = (epoch(&tag_at), epoch(&run.at))
                && tag_epoch > run_epoch {
                    info.push((
                        "release_since_last_run",
                        format!("tag {tag} ({tag_at}) is newer than the last run ({})", run.at),
                    ));
                }
        }
    }
}

struct VerifyState {
    reasons: Vec<Entry>,
    old_pages: Vec<String>,
    open: Vec<(Option<String>, String)>,
    condition: String,
}

fn succeeded(row: &Value) -> bool {
    let outcome = row.get("note").and_then(Value::as_str).unwrap_or_default().split_whitespace().next().unwrap_or_default();
    let scoped = row.get("scope").and_then(Value::as_array).is_some_and(|s| !s.is_empty());
    matches!(outcome, "clean" | "changed") && !scoped
}

fn verify_state(root: &Path) -> VerifyState {
    let facts = Overview::upkeep_facts(root);
    let succeeded = facts.full_passed || audit::rows(root, Some(Kind::Verify.audit_kind()), None).iter().any(succeeded);
    let mut reasons: Vec<Entry> = Vec::new();
    if facts.checked > 0 && !succeeded {
        reasons.push(("never_run", format!("{} behavior(s) have a check and nothing has passed", facts.checked)));
    }
    if !facts.gaps.is_empty() {
        let all: Vec<String> = facts.gaps.iter().map(|(at, detail)| format!("{at}: {detail}")).collect();
        reasons.push(("map_gaps", format!("{} open gap(s): {}", all.len(), named(&all))));
    }
    if !facts.stale.is_empty() {
        reasons.push(("related_change", format!("{} stale behavior(s): {}", facts.stale.len(), named(&facts.stale))));
    }
    if !facts.failed.is_empty() {
        reasons.push(("driver_failed", format!("the newest full record has a failure: {}", named(&facts.failed))));
    }
    let mut hash = Sha256::new();
    let codes: Vec<&str> = reasons.iter().map(|(code, _)| *code).collect();
    hash.update(json!([codes, facts.gaps, facts.stale, facts.failed]).to_string());
    for (path, bytes) in &facts.content {
        hash.update(json!([path, bytes.len()]).to_string());
        hash.update(bytes);
    }
    let condition = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    let open = facts.open_points();
    VerifyState { reasons, old_pages: facts.old_pages, open, condition }
}

fn verify_signals(root: &Path, last: &Option<LastRun>, reasons: &mut Vec<Entry>, info: &mut Vec<Entry>) {
    let mut ignored = Vec::new();
    release_and_never_run(root, last, &mut ignored, info);
    let state = verify_state(root);
    if !state.old_pages.is_empty() {
        info.push(("map_no_data", format!("{} page(s) have no bee-map block: {}", state.old_pages.len(), named(&state.old_pages))));
    }
    let row = audit::rows(root, Some(Kind::Verify.audit_kind()), None).pop();
    let blocked = last.as_ref().is_some_and(|run| run.outcome == "blocked")
        && row.and_then(|r| r.get("condition").and_then(Value::as_str).map(str::to_string)).is_some_and(|was| was == state.condition);
    if blocked {
        info.extend(state.reasons);
        info.push(("blocked_pending", "the last run was blocked and the condition has not changed".to_string()));
    } else {
        reasons.extend(state.reasons);
    }
}

fn knowledge_signals(root: &Path, last: &Option<LastRun>, reasons: &mut Vec<Entry>, info: &mut Vec<Entry>) {
    let since = last.as_ref().map(|r| r.at.as_str());
    let (wrong, _) = build_knowledge_wrong(root);
    let reported: Vec<String> = wrong
        .get("concepts")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|c| match since {
            None => true,
            Some(at) => epoch(at).is_some_and(|cut| {
                c.get("reported_at")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .filter_map(epoch)
                    .any(|t| t > cut)
            }),
        })
        .filter_map(|c| c.get("path").and_then(Value::as_str).map(str::to_string))
        .collect();
    if !reported.is_empty() {
        reasons.push((
            "reported_wrong",
            format!("{} concept(s) reported wrong by a cell capped since the last run: {}", reported.len(), named(&reported)),
        ));
    }

    let dir = root.join("docs").join("knowledge");
    let freshness = check_bundle(&dir, false).map(|r| r.freshness).unwrap_or_default();
    let orphans: Vec<String> = freshness.iter().filter(|(_, g)| g.grade == ORPHAN).map(|(p, _)| p.clone()).collect();
    if !orphans.is_empty() {
        reasons.push(("orphan", format!("{} concept(s) anchor a path that is gone: {}", orphans.len(), named(&orphans))));
    }

    let (used, _) = build_knowledge_used(root);
    let loads_of = |key: &str| -> Vec<(String, usize)> {
        used.get(key)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|e| {
                Some((e.get("path")?.as_str()?.to_string(), e.get("loads")?.as_u64()? as usize))
            })
            .filter(|(_, n)| *n >= SUSPECT_LOAD_MIN)
            .collect()
    };
    let loaded = loads_of("loaded");
    let suspect_loaded: Vec<String> = freshness
        .iter()
        .filter(|(_, g)| g.grade == SUSPECT)
        .map(|(p, _)| format!("docs/knowledge/{p}"))
        .filter(|full| loaded.iter().any(|(path, _)| path == full))
        .collect();
    if !suspect_loaded.is_empty() {
        reasons.push((
            "suspect_loaded",
            format!(
                "{} suspect concept(s) loaded {SUSPECT_LOAD_MIN} or more times: {}",
                suspect_loaded.len(),
                named(&suspect_loaded)
            ),
        ));
    }
    let never_used: Vec<String> = loads_of("never_used").into_iter().map(|(p, _)| p).collect();
    if !never_used.is_empty() {
        info.push((
            "loaded_never_used",
            format!("{} concept(s) loaded {SUSPECT_LOAD_MIN} or more times and never used: {}", never_used.len(), named(&never_used)),
        ));
    }
}

fn fix_at_signals(ledger: Option<&fix_at::Ledger>, last: &Option<LastRun>, reasons: &mut Vec<Entry>) {
    let closed = ledger.map_or(0, |l| l.groups.iter().filter(|g| g.state == fix_at::GroupState::Closed).count());
    if closed == 0 {
        return;
    }
    let fresh = last
        .as_ref()
        .and_then(|run| epoch(&run.at))
        .is_some_and(|at| chrono::Utc::now().timestamp() - at < FIX_AT_FRESH_SECS);
    if !fresh {
        reasons.push(("guards_unverified", format!("{closed} closed guard(s) not re-run in the last 7 days")));
    }
}

fn ci_present(root: &Path) -> bool {
    root.join(".github").join("workflows").is_dir() || std::env::var_os(ci_group::RUNS_FILE_ENV).is_some_and(|p| !p.is_empty())
}

fn main_head(root: &Path) -> Option<String> {
    ["main", "HEAD"].iter().find_map(|rev| {
        let out = run_git(root, &["rev-parse", "--verify", rev]);
        (out.status == Some(0)).then(|| out.stdout.map(|s| s.trim().to_string())).flatten().filter(|s| !s.is_empty())
    })
}

fn red_on_main(root: &Path) -> Option<(String, Vec<String>)> {
    let sha = main_head(root)?;
    let required = ci_group::required_from_config(&crate::state::read_config_value(root)).ok()?;
    let report = ci_group::check_sha(root, &sha, &required).ok()?;
    let red: Vec<String> = report
        .rows
        .iter()
        .filter(|r| matches!(r.verdict, Verdict::Red | Verdict::Cancelled))
        .map(|r| r.name.clone())
        .collect();
    (!red.is_empty()).then_some((sha, red))
}

fn version_parts(v: &str) -> Vec<u64> {
    v.trim().split('.').map(|p| p.parse().unwrap_or(0)).collect()
}

fn binary_older_than_source(root: &Path) -> Option<(String, String)> {
    if !root.join("packages").join("bee-rs").join("Cargo.toml").is_file() {
        return None;
    }
    let manifest: Value = serde_json::from_str(&std::fs::read_to_string(root.join(".claude-plugin").join("plugin.json")).ok()?).ok()?;
    let source = manifest.get("version")?.as_str()?.to_string();
    let bin = root.join(".bee").join("bin").join("bee");
    let out = std::process::Command::new(&bin).arg("rs-info").output().ok()?;
    let info: Value = serde_json::from_slice(&out.stdout).ok()?;
    let installed = info.get("bee_version")?.as_str()?.to_string();
    (version_parts(&installed) < version_parts(&source)).then_some((installed, source))
}

fn ci_signals(root: &Path, last: &Option<LastRun>, reasons: &mut Vec<Entry>) -> Option<Value> {
    let cut = last.as_ref().and_then(|run| epoch(&run.at));
    let rows: Vec<_> = crate::verbs::report_errors::error_rows(root)
        .into_iter()
        .filter(|r| cut.is_none_or(|c| r.at.timestamp() > c))
        .collect();
    let mut request = None;
    if let Some((sha, red)) = red_on_main(root) {
        reasons.push(("ci_red", format!("required CI is red or cancelled on {sha}: {}", red.join(", "))));
        request = Some(json!({"sha": sha, "red_workflows": red}));
    }
    let crashes = rows.iter().filter(|r| r.source == "hook-crash").count();
    if crashes > 0 {
        reasons.push(("hook_crash", format!("{crashes} hook crash row(s) since the last run")));
    }
    if let Some((installed, source)) = binary_older_than_source(root) {
        reasons.push(("binary_older_than_source", format!("installed binary {installed} is older than source {source}")));
    }
    let mut counts: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
    for row in &rows {
        *counts.entry(row.fingerprint.as_str()).or_default() += 1;
    }
    let repeated: Vec<String> = counts
        .iter()
        .filter(|(_, n)| **n >= REPEAT_FINGERPRINT_MIN)
        .map(|(fp, n)| format!("{fp} x{n}"))
        .collect();
    if !repeated.is_empty() {
        reasons.push(("repeated_fingerprint", format!("fingerprint seen {REPEAT_FINGERPRINT_MIN}+ times since the last run: {}", named(&repeated))));
    }
    request
}

#[derive(Clone, Copy, PartialEq)]
enum DebtKind {
    Capture,
    Promote,
    Scribing,
}

impl DebtKind {
    const ALL: [DebtKind; 3] = [DebtKind::Capture, DebtKind::Promote, DebtKind::Scribing];

    fn key(self) -> &'static str {
        match self {
            DebtKind::Capture => "capture",
            DebtKind::Promote => "promote",
            DebtKind::Scribing => "scribing",
        }
    }
}

struct CuratorConfig {
    enabled: bool,
    cadence_hours: u64,
    kinds: Vec<DebtKind>,
    thresholds: [usize; 3],
}

impl CuratorConfig {
    fn read(root: &Path) -> Self {
        Self::from_value(&crate::state::read_config_value(root))
    }

    fn from_value(cfg: &Value) -> Self {
        let block = cfg.get("curator");
        let field = |name: &str| block.and_then(|b| b.get(name));
        let kinds = match field("kinds").and_then(Value::as_array) {
            Some(list) if list.iter().all(|k| k.as_str().is_some_and(|k| DebtKind::ALL.iter().any(|d| d.key() == k))) => {
                DebtKind::ALL.into_iter().filter(|d| list.iter().any(|k| k.as_str() == Some(d.key()))).collect()
            }
            _ => DebtKind::ALL.to_vec(),
        };
        let threshold = |d: DebtKind| {
            field("thresholds")
                .and_then(|t| t.get(d.key()))
                .and_then(Value::as_u64)
                .filter(|n| *n >= 1)
                .map_or(1, |n| n as usize)
        };
        CuratorConfig {
            enabled: field("enabled").and_then(Value::as_bool).unwrap_or(false),
            cadence_hours: field("cadence_hours")
                .and_then(Value::as_u64)
                .filter(|n| (1..=720).contains(n))
                .unwrap_or(24),
            kinds,
            thresholds: DebtKind::ALL.map(threshold),
        }
    }

    fn threshold(&self, kind: DebtKind) -> usize {
        self.thresholds[DebtKind::ALL.iter().position(|d| *d == kind).unwrap_or(0)]
    }
}

fn curator_debt(root: &Path, cfg: &CuratorConfig) -> Vec<Entry> {
    let mut debt = Vec::new();
    for kind in DebtKind::ALL.into_iter().filter(|k| cfg.kinds.contains(k)) {
        let need = cfg.threshold(kind);
        match kind {
            DebtKind::Capture => {
                let n = crate::hooks::session_preamble::capture_queue_count(root);
                if n >= need {
                    debt.push(("capture_queue", format!("{n} capture stub(s) wait in the queue (threshold {need})")));
                }
            }
            DebtKind::Promote => {
                let n = crate::verbs::status_full::unapplied_promote_proposals(root).len();
                if n >= need {
                    debt.push(("promote_unsettled", format!("{n} unapplied promote proposal(s) (threshold {need})")));
                }
            }
            DebtKind::Scribing => {
                let (n, features) = crate::hooks::session_preamble::global_scribing_debt(root);
                if n >= need {
                    let heaviest = features
                        .iter()
                        .max_by_key(|(_, ids)| ids.len())
                        .map(|(f, ids)| format!("{f} ({} cell(s))", ids.len()))
                        .unwrap_or_default();
                    debt.push((
                        "scribing_orphaned",
                        format!(
                            "{n} capped cell(s) across {} feature(s) have no scribing run; heaviest: {heaviest} (threshold {need})",
                            features.len()
                        ),
                    ));
                }
            }
        }
    }
    debt
}

fn apply_cadence(
    label: &str,
    cadence_hours: u64,
    last: &Option<LastRun>,
    debt: Vec<Entry>,
    reasons: &mut Vec<Entry>,
    info: &mut Vec<Entry>,
) {
    if debt.is_empty() {
        return;
    }
    let cadence_secs = cadence_hours as i64 * 3600;
    let next = last.as_ref().and_then(|run| epoch(&run.at)).map(|at| at + cadence_secs);
    match next {
        Some(at) if at > chrono::Utc::now().timestamp() => {
            let when = DateTime::from_timestamp(at, 0).map(|d| d.to_rfc3339()).unwrap_or_default();
            info.extend(debt);
            info.push((
                "cadence_not_elapsed",
                format!("last {label} run is inside the {cadence_hours}h cadence; next eligible at {when}"),
            ));
        }
        _ => reasons.extend(debt),
    }
}

fn curator_signals(root: &Path, cfg: &CuratorConfig, last: &Option<LastRun>, reasons: &mut Vec<Entry>, info: &mut Vec<Entry>) {
    apply_cadence("curator", cfg.cadence_hours, last, curator_debt(root, cfg), reasons, info);
}

pub(crate) struct EvalConfig {
    pub(crate) enabled: bool,
    pub(crate) cadence_hours: u64,
    pub(crate) l1_min_hours: u64,
    pub(crate) new_errors: usize,
    pub(crate) unscored_closed_features: usize,
    pub(crate) candidate_min_count: usize,
    pub(crate) after_merge_min_runs: usize,
    pub(crate) min_scored_after_merge: usize,
    pub(crate) moved_ratio: f64,
    pub(crate) clusters_at_threshold: usize,
    pub(crate) after_merge_checks_due: usize,
}

impl EvalConfig {
    pub(crate) fn read(root: &Path) -> Self {
        Self::from_value(&crate::state::read_config_value(root))
    }

    pub(crate) fn from_value(cfg: &Value) -> Self {
        let block = cfg.get("eval");
        let field = |name: &str| block.and_then(|b| b.get(name));
        let count = |value: Option<&Value>, default: usize| {
            value.and_then(Value::as_u64).filter(|n| *n >= 1).map_or(default, |n| n as usize)
        };
        let threshold = |name: &str, default: usize| count(field("thresholds").and_then(|t| t.get(name)), default);
        EvalConfig {
            enabled: field("enabled").and_then(Value::as_bool).unwrap_or(false),
            cadence_hours: field("cadence_hours")
                .and_then(Value::as_u64)
                .filter(|n| (1..=720).contains(n))
                .unwrap_or(24),
            l1_min_hours: field("l1_min_hours").and_then(Value::as_u64).map_or(EVAL_L1_FLOOR, |n| n.max(EVAL_L1_FLOOR)),
            new_errors: threshold("new_errors", 25),
            unscored_closed_features: threshold("unscored_closed_features", 3),
            candidate_min_count: count(field("candidate_min_count"), 10),
            after_merge_min_runs: count(field("after_merge_min_runs"), 500),
            min_scored_after_merge: threshold("min_scored_after_merge", 20),
            moved_ratio: field("moved_ratio").and_then(Value::as_f64).filter(|r| *r > 0.0 && *r <= 1.0).unwrap_or(0.5),
            clusters_at_threshold: threshold("clusters_at_threshold", 1),
            after_merge_checks_due: threshold("after_merge_checks_due", 1),
        }
    }
}

const EVAL_L1_FLOOR: u64 = 24;

fn closed_feature_epochs(root: &Path) -> Vec<i64> {
    std::fs::read_dir(root.join(".bee").join("usage"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .filter_map(|p| serde_json::from_str::<Value>(&std::fs::read_to_string(p).ok()?).ok())
        .filter_map(|v| epoch(v.get("closed_at")?.as_str()?))
        .collect()
}

fn eval_debt(root: &Path, cfg: &EvalConfig, last: &Option<LastRun>) -> Vec<Entry> {
    let cut = last.as_ref().and_then(|run| epoch(&run.at));
    let after = |t: i64| cut.is_none_or(|c| t > c);
    let mut debt = Vec::new();
    let errors = crate::verbs::report_errors::error_event_times(root).into_iter().filter(|t| after(t.timestamp())).count();
    if errors >= cfg.new_errors {
        debt.push(("new_errors", format!("{errors} error event(s) since the last eval run (threshold {})", cfg.new_errors)));
    }
    let closed = closed_feature_epochs(root).into_iter().filter(|t| after(*t)).count();
    if closed >= cfg.unscored_closed_features {
        debt.push((
            "unscored_closed_features",
            format!("{closed} feature(s) closed since the last eval run (threshold {})", cfg.unscored_closed_features),
        ));
    }
    proposal_debt(root, cfg, cut, &mut debt);
    debt
}

fn proposal_debt(root: &Path, cfg: &EvalConfig, cut: Option<i64>, debt: &mut Vec<Entry>) {
    use crate::verbs::eval_proposals as proposals;
    let now = chrono::Utc::now();
    let events = proposals::read_events(root);
    let since = cut.and_then(|c| DateTime::from_timestamp(c, 0));
    let windowed = proposals::window_events(&crate::verbs::report_errors::error_rows(root), &crate::scores::read_rows(root), since);
    let due = proposals::due_keys(&events, &windowed, cfg.candidate_min_count).len();
    if due >= cfg.clusters_at_threshold {
        debt.push((
            "clusters_at_threshold",
            format!("{due} key(s) need a proposal (threshold {})", cfg.clusters_at_threshold),
        ));
    }
    let ready = proposals::merged_checks(root, &events, cfg.after_merge_min_runs, cfg.min_scored_after_merge, cfg.moved_ratio, now).iter().filter(|c| c.verdict.is_some()).count();
    if ready >= cfg.after_merge_checks_due {
        debt.push((
            "after_merge_checks_due",
            format!("{ready} merged key(s) have the runs for a verdict (threshold {})", cfg.after_merge_checks_due),
        ));
    }
}

fn eval_signals(root: &Path, cfg: &EvalConfig, last: &Option<LastRun>, reasons: &mut Vec<Entry>, info: &mut Vec<Entry>) {
    apply_cadence("eval", cfg.cadence_hours, last, eval_debt(root, cfg, last), reasons, info);
}

pub(crate) fn eval_l1(root: &Path, cfg: &EvalConfig) -> Value {
    let last_at = audit::rows(root, Some("eval-l1"), None)
        .pop()
        .and_then(|row| row.get("ts").and_then(Value::as_str).map(str::to_string));
    let next = last_at.as_deref().and_then(epoch).map(|at| at + cfg.l1_min_hours as i64 * 3600);
    let allowed = next.is_none_or(|at| at <= chrono::Utc::now().timestamp());
    let next_at = next.and_then(|at| DateTime::from_timestamp(at, 0)).map(|d| d.to_rfc3339());
    json!({"min_hours": cfg.l1_min_hours, "last_at": last_at, "allowed": allowed, "next_at": next_at})
}

struct Item {
    kind: Kind,
    cadence_hours: Option<u64>,
    present: bool,
    reasons: Vec<Entry>,
    info: Vec<Entry>,
    last: Option<LastRun>,
    l1: Option<Value>,
    verify_request: Option<Value>,
}

impl Item {
    fn due(&self) -> bool {
        self.present && !self.reasons.is_empty()
    }

    fn json(&self) -> Value {
        let mut item = json!({
            "kind": self.kind.name(),
            "skill": self.kind.skill(),
            "invoke": self.kind.invoke(),
            "present": self.present,
            "due": self.due(),
            "reasons": entries_json(&self.reasons),
            "info": entries_json(&self.info),
            "cadence_hours": self.cadence_hours,
            "last_run": self.last.as_ref().map(LastRun::json),
            "last_ran": self.last.as_ref().map(|r| r.at.clone()),
        });
        if let (Some(request), Some(map)) = (&self.verify_request, item.as_object_mut()) {
            map.insert("verify_request".to_string(), request.clone());
        }
        if let (Some(l1), Some(map)) = (&self.l1, item.as_object_mut()) {
            map.insert("l1".to_string(), l1.clone());
        }
        item
    }

    fn lines(&self) -> Vec<String> {
        if !self.present {
            return vec![format!("{}: not present", self.kind.name())];
        }
        if !self.due() {
            return match self.cadence_hours {
                Some(hours) => vec![format!("{}: not due (cadence {hours}h)", self.kind.name())],
                None => vec![format!("{}: not due", self.kind.name())],
            };
        }
        let codes: Vec<&str> = self.reasons.iter().map(|(c, _)| *c).collect();
        let mut lines = vec![
            format!("{}: due — {}", self.kind.name(), codes.join(", ")),
            format!("  run: {}", self.kind.invoke()),
        ];
        if let (Kind::Verify, Some(skill)) = (self.kind, self.kind.skill()) {
            lines.push(format!("  deep audit, typed by the owner: /{skill}"));
        }
        if let Some(hours) = self.cadence_hours {
            lines.push(format!("  cadence: every {hours}h"));
        }
        lines
    }
}

fn assess(root: &Path, kind: Kind) -> Item {
    let deep = (kind == Kind::Deep).then(|| deep_verify::upkeep(root));
    let last = match &deep {
        Some(deep) => deep.last.as_ref().map(|run| LastRun {
            at: run.at.clone(),
            outcome: run.outcome.to_string(),
            note: run.note.clone(),
        }),
        None => last_run(root, kind),
    };
    let ledger = (kind == Kind::FixAt).then(|| fix_at::Ledger::load(root)).flatten();
    let curator = (kind == Kind::Curator).then(|| CuratorConfig::read(root));
    let eval = (kind == Kind::Eval).then(|| EvalConfig::read(root));
    let present = match kind {
        Kind::Eval => eval.as_ref().is_some_and(|c| c.enabled),
        Kind::Curator => curator.as_ref().is_some_and(|c| c.enabled),
        Kind::Knowledge => root.join("docs").join("knowledge").join("index.md").is_file(),
        Kind::Verify => root.join(".bee").join("verify").join("verify-app").join("SKILL.md").is_file(),
        Kind::FixAt => ledger.as_ref().is_some_and(|l| !l.groups.is_empty()),
        Kind::Ci => ci_present(root),
        Kind::Deep => deep.as_ref().is_some_and(|d| d.enabled),
    };
    let mut reasons = Vec::new();
    let mut info = Vec::new();
    let mut verify_request = None;
    if let (true, Some(deep)) = (present, deep.as_ref()) {
        apply_cadence("deep", deep.cadence_hours, &last, deep.debt.clone(), &mut reasons, &mut info);
    } else if present && kind == Kind::Ci {
        verify_request = ci_signals(root, &last, &mut reasons);
    } else if let (true, Some(cfg)) = (present, curator.as_ref()) {
        curator_signals(root, cfg, &last, &mut reasons, &mut info);
    } else if let (true, Some(cfg)) = (present, eval.as_ref()) {
        eval_signals(root, cfg, &last, &mut reasons, &mut info);
    } else if present && kind == Kind::FixAt {
        fix_at_signals(ledger.as_ref(), &last, &mut reasons);
    } else if present && kind == Kind::Verify {
        verify_signals(root, &last, &mut reasons, &mut info);
    } else if present {
        release_and_never_run(root, &last, &mut reasons, &mut info);
        if kind == Kind::Knowledge {
            knowledge_signals(root, &last, &mut reasons, &mut info);
        }
    }
    let l1 = eval.as_ref().filter(|_| present).map(|cfg| eval_l1(root, cfg));
    let cadence_hours = curator
        .map(|c| c.cadence_hours)
        .or(eval.map(|c| c.cadence_hours))
        .or(deep.map(|d| d.cadence_hours));
    Item { kind, cadence_hours, present, reasons, info, last, l1, verify_request }
}

pub(crate) fn knowledge_due_codes(root: &Path) -> Option<Vec<&'static str>> {
    let item = assess(root, Kind::Knowledge);
    item.due().then(|| item.reasons.iter().map(|(code, _)| *code).collect())
}

pub(crate) fn verify_due_codes(root: &Path) -> Vec<&'static str> {
    let item = assess(root, Kind::Verify);
    if item.due() {
        item.reasons.iter().map(|(code, _)| *code).collect()
    } else {
        Vec::new()
    }
}

fn refuse(json: bool, message: &str) -> ExitCode {
    if json {
        println!("{}", jsjson::stringify(&json!({ "error": message })));
    } else {
        eprintln!("{message}");
    }
    ExitCode::FAILURE
}

#[derive(Clone, Copy, PartialEq)]
enum Ran {
    Clean,
    Changed,
    Blocked,
}

impl Ran {
    fn parse(word: &str) -> Option<Self> {
        match word {
            "clean" => Some(Ran::Clean),
            "changed" => Some(Ran::Changed),
            "blocked" => Some(Ran::Blocked),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Ran::Clean => "clean",
            Ran::Changed => "changed",
            Ran::Blocked => "blocked",
        }
    }
}

struct Record {
    outcome: Ran,
    scope: Vec<String>,
    note: String,
}

fn parse_record(flags: &Flags) -> Result<Record, String> {
    let text = |key: &str| match flags.get(key) {
        None => Ok(None),
        Some(FlagV::S(s)) if !s.trim().is_empty() => Ok(Some(s.trim().to_string())),
        Some(_) => Err(format!("upkeep record: --{key} needs a value.")),
    };
    if text("kind")?.as_deref() != Some("verify") {
        return Err("upkeep record: --kind must be verify.".to_string());
    }
    let outcome = text("outcome")?.as_deref().and_then(Ran::parse).ok_or("upkeep record: --outcome must be clean, changed or blocked.")?;
    let scope = text("scope")?.map_or_else(Vec::new, |s| s.split(',').map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect());
    Ok(Record { outcome, scope, note: text("note")?.unwrap_or_default() })
}

fn record(root: &Path, wanted: &Record) -> Result<Value, String> {
    let state = verify_state(root);
    let inside = |at: &str| wanted.scope.is_empty() || wanted.scope.iter().any(|s| at == s || at.strip_prefix(s.as_str()).is_some_and(|rest| rest.starts_with('/')));
    let open: Vec<String> = state.open.into_iter().filter(|(at, _)| at.as_deref().is_none_or(inside)).map(|(_, what)| what).collect();
    if wanted.outcome == Ran::Clean && !open.is_empty() {
        return Err(format!("upkeep record: clean is refused while {} point(s) are open in the scope: {}. FIX: close them, or record changed or blocked.", open.len(), named(&open)));
    }
    let commit = run_git(root, &["rev-parse", "--verify", "-q", "HEAD"]).stdout.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let note = [wanted.outcome.name(), wanted.note.as_str()].join(" ").trim().to_string();
    let row = json!({
        "id": crate::verbs::reservations::pseudo_uuid_v4(),
        "ts": crate::verbs::reservations::now_iso(),
        "kind": Kind::Verify.audit_kind(),
        "feature": "upkeep",
        "note": note,
        "source": "bee upkeep record",
        "commit": commit,
        "scope": wanted.scope,
        "condition": state.condition,
    });
    crate::fsutil::append_jsonl(&audit::audit_path(root), &row).map_err(|e| format!("upkeep record: could not write the audit row: {e}"))?;
    Ok(row)
}

fn try_record(toks: &[&str], t0: Instant) -> Option<ExitCode> {
    if toks.contains(&"--help") {
        return None;
    }
    let pre_json = pre_json_scan(toks);
    let (flags, json) = parse_flags(toks)?;
    if !keys_known(&flags, &["kind", "outcome", "scope", "note"]) {
        return None;
    }
    let ctx = match g_prelude_at("upkeep record", json, pre_json, t0, Some(Path::new(".")))? {
        GPre::Go(c) => c,
        GPre::Emitted(code) => return Some(code),
    };
    Some(match parse_record(&flags).and_then(|wanted| record(&ctx.root, &wanted)) {
        Ok(row) => {
            if json {
                println!("{}", jsjson::stringify_pretty(&row));
            } else {
                println!("recorded verify upkeep: {}", row["note"].as_str().unwrap_or(""));
            }
            ExitCode::SUCCESS
        }
        Err(message) => refuse(json, &message),
    })
}

pub fn try_native(args: &[OsString], t0: Instant) -> Option<ExitCode> {
    if args.first()?.to_str()? != "upkeep" {
        return None;
    }
    let verb = args.get(1)?.to_str()?;
    let toks: Vec<&str> = args[2..].iter().map(|a| a.to_str()).collect::<Option<Vec<_>>>()?;
    match verb {
        "record" => return try_record(&toks, t0),
        "due" => {}
        _ => return None,
    }
    if toks.contains(&"--help") {
        return None;
    }
    let pre_json = pre_json_scan(&toks);
    let (flags, json) = parse_flags(&toks)?;
    if !keys_known(&flags, &["kind", "root"]) {
        return None;
    }
    let target = match flags.get("root") {
        None => PathBuf::from("."),
        Some(FlagV::S(s)) if !s.is_empty() => PathBuf::from(s),
        Some(_) => return None,
    };
    let kind_flag = match flags.get("kind") {
        None => None,
        Some(FlagV::S(s)) => Some(s.clone()),
        Some(_) => return None,
    };
    let ctx = match g_prelude_at("upkeep due", json, pre_json, t0, Some(&target))? {
        GPre::Go(c) => c,
        GPre::Emitted(code) => return Some(code),
    };
    let kinds: Vec<Kind> = match kind_flag.as_deref() {
        None => ALL_KINDS.to_vec(),
        Some("knowledge") => vec![Kind::Knowledge],
        Some("verify") => vec![Kind::Verify],
        Some("fix-at") => vec![Kind::FixAt],
        Some("curator") => vec![Kind::Curator],
        Some("eval") => vec![Kind::Eval],
        Some("ci") => vec![Kind::Ci],
        Some("deep") => vec![Kind::Deep],
        Some(other) => {
            return Some(refuse(
                json,
                &format!("upkeep due: unknown --kind \"{other}\" — must be knowledge, verify, fix-at, curator, eval, ci or deep."),
            ));
        }
    };

    let items: Vec<Item> = kinds.into_iter().map(|k| assess(&ctx.root, k)).collect();
    let any_due = items.iter().any(Item::due);
    if json {
        let result = json!({
            "schema": SCHEMA,
            "any_due": any_due,
            "items": items.iter().map(Item::json).collect::<Vec<_>>(),
        });
        println!("{}", jsjson::stringify_pretty(&result));
    } else {
        let lines: Vec<String> = items.iter().flat_map(Item::lines).collect();
        println!("{}", lines.join("\n"));
    }
    Some(ExitCode::from(if any_due { EXIT_DUE } else { 0 }))
}
