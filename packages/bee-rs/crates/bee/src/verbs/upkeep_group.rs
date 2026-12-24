use crate::audit;
use crate::jsjson;
use crate::verbs::ci_group::{self, Verdict};
use crate::verbs::deep_verify;
use crate::verbs::fix_at;
use crate::verbs::knowledge::{
    build_knowledge_used, build_knowledge_wrong, check_bundle, g_prelude_at, pre_json_scan, GPre, ORPHAN, SUSPECT,
};
use crate::verbs::reservations::{keys_known, parse_flags, FlagV};
use crate::verbs::worktree::run_git;
use chrono::DateTime;
use serde_json::{json, Value};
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

fn refuse(json: bool, message: &str) -> ExitCode {
    if json {
        println!("{}", jsjson::stringify(&json!({ "error": message })));
    } else {
        eprintln!("{message}");
    }
    ExitCode::FAILURE
}

pub fn try_native(args: &[OsString], t0: Instant) -> Option<ExitCode> {
    if args.first()?.to_str()? != "upkeep" {
        return None;
    }
    if args.get(1)?.to_str()? != "due" {
        return None;
    }
    let toks: Vec<&str> = args[2..].iter().map(|a| a.to_str()).collect::<Option<Vec<_>>>()?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use assert_cmd::Command;

    fn store() -> tempfile::TempDir {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join(".bee")).unwrap();
        std::fs::write(tmp.path().join(".bee/onboarding.json"), r#"{"schema_version":"1.0","bee_version":"0.1.0"}"#).unwrap();
        tmp
    }

    fn add_bundle(root: &Path) {
        let dir = root.join("docs/knowledge");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("index.md"), "# Index\n").unwrap();
    }

    fn add_verify_skill(root: &Path) {
        let dir = root.join(".bee/verify/verify-app");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("SKILL.md"), "---\nname: verify-app\n---\n").unwrap();
    }

    fn log_row(root: &Path, kind: &str, ts: &str, note: &str) {
        let row = json!({"id": "x", "ts": ts, "kind": kind, "feature": "upkeep", "note": note, "source": "test"});
        let path = root.join(".bee/audit.jsonl");
        let mut text = std::fs::read_to_string(&path).unwrap_or_default();
        text.push_str(&format!("{row}\n"));
        std::fs::write(path, text).unwrap();
    }

    fn due(root: &Path, args: &[&str]) -> (Option<i32>, Value, String) {
        let mut full = vec!["upkeep", "due"];
        full.extend_from_slice(args);
        let out = Command::new(crate::test_support::built_bee()).args(&full).env_remove("BEE_HERDING_WORKER").current_dir(root).output().unwrap();
        let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
        let parsed = serde_json::from_str(stdout.trim()).unwrap_or(Value::Null);
        (out.status.code(), parsed, stdout + &String::from_utf8_lossy(&out.stderr))
    }

    fn item<'a>(v: &'a Value, kind: &str) -> &'a Value {
        v["items"].as_array().unwrap().iter().find(|i| i["kind"] == kind).unwrap()
    }

    fn snapshot(root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        fn walk(dir: &Path, out: &mut Vec<(PathBuf, Vec<u8>)>) {
            let mut entries: Vec<_> = std::fs::read_dir(dir).unwrap().flatten().collect();
            entries.sort_by_key(|e| e.path());
            for e in entries {
                let p = e.path();
                if p.is_dir() {
                    walk(&p, out);
                } else {
                    out.push((p.clone(), std::fs::read(&p).unwrap()));
                }
            }
        }
        let mut out = Vec::new();
        walk(root, &mut out);
        out
    }

    #[test]
    fn no_bundle_and_no_verify_skill_is_not_due_and_not_present() {
        let tmp = store();
        let (code, v, text) = due(tmp.path(), &["--json"]);
        assert_eq!(code, Some(0), "{text}");
        assert_eq!(v["schema"], "bee-upkeep-due/v1");
        assert_eq!(v["any_due"], false);
        for kind in ["knowledge", "verify"] {
            let i = item(&v, kind);
            assert_eq!(i["present"], false);
            assert_eq!(i["due"], false);
            assert_eq!(i["reasons"].as_array().unwrap().len(), 0);
            assert!(i["last_run"].is_null());
        }
        assert_eq!(item(&v, "knowledge")["invoke"], "/bee-knowledge-upkeep");
        assert_eq!(item(&v, "verify")["skill"], "bee-verify-upkeep");
    }

    #[test]
    fn a_bundle_with_no_audit_row_is_due_never_run() {
        let tmp = store();
        add_bundle(tmp.path());
        let (code, v, text) = due(tmp.path(), &["--json"]);
        assert_eq!(code, Some(10), "{text}");
        assert_eq!(v["any_due"], true);
        let k = item(&v, "knowledge");
        assert_eq!(k["due"], true);
        assert_eq!(k["reasons"][0]["code"], "never_run");
        assert_eq!(item(&v, "verify")["due"], false);
    }

    #[test]
    fn a_verify_skill_with_no_audit_row_is_due_never_run() {
        let tmp = store();
        add_verify_skill(tmp.path());
        let (code, v, text) = due(tmp.path(), &["--kind", "verify", "--json"]);
        assert_eq!(code, Some(10), "{text}");
        assert_eq!(v["items"].as_array().unwrap().len(), 1);
        assert_eq!(item(&v, "verify")["reasons"][0]["code"], "never_run");
    }

    #[test]
    fn an_upkeep_row_clears_never_run_and_reports_the_last_run() {
        let tmp = store();
        add_bundle(tmp.path());
        log_row(tmp.path(), "knowledge-upkeep", "2026-11-14T01:00:00.000Z", "clean — nothing to change");
        let (code, v, text) = due(tmp.path(), &["--json"]);
        assert_eq!(code, Some(0), "{text}");
        let k = item(&v, "knowledge");
        assert_eq!(k["due"], false);
        assert_eq!(k["last_run"]["outcome"], "clean");
        assert_eq!(k["last_run"]["at"], "2026-11-14T01:00:00.000Z");
    }

    fn tag_repo(root: &Path) {
        let git = |args: &[&str]| {
            let out = std::process::Command::new("git").args(args).current_dir(root).output().unwrap();
            assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        };
        git(&["init", "-q"]);
        git(&["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "--allow-empty", "-m", "c"]);
        git(&["-c", "user.name=t", "-c", "user.email=t@t", "tag", "-a", "v1.0.0", "-m", "v1"]);
    }

    #[test]
    fn a_tag_newer_than_the_last_run_is_reported_under_info_and_the_item_is_not_due() {
        let tmp = store();
        add_bundle(tmp.path());
        tag_repo(tmp.path());
        log_row(tmp.path(), "knowledge-upkeep", "2020-01-01T00:00:00.000Z", "clean — old");
        let (code, v, text) = due(tmp.path(), &["--kind", "knowledge", "--json"]);
        assert_eq!(code, Some(0), "{text}");
        let k = item(&v, "knowledge");
        assert_eq!(k["due"], false);
        assert_eq!(k["reasons"].as_array().unwrap().len(), 0);
        assert!(reason_codes(k, "info").contains(&"release_since_last_run".to_string()), "{k}");
        log_row(tmp.path(), "knowledge-upkeep", "2999-01-01T00:00:00.000Z", "clean — fresh");
        let (code, v, text) = due(tmp.path(), &["--kind", "knowledge", "--json"]);
        assert_eq!(code, Some(0), "{text}");
        assert_eq!(item(&v, "knowledge")["info"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn a_tag_newer_than_the_last_verify_run_is_reported_under_info_and_verify_is_not_due() {
        let tmp = store();
        add_verify_skill(tmp.path());
        tag_repo(tmp.path());
        log_row(tmp.path(), "verify-upkeep", "2020-01-01T00:00:00.000Z", "clean — old");
        let (code, v, text) = due(tmp.path(), &["--kind", "verify", "--json"]);
        assert_eq!(code, Some(0), "{text}");
        let i = item(&v, "verify");
        assert_eq!(i["due"], false);
        assert!(reason_codes(i, "info").contains(&"release_since_last_run".to_string()), "{i}");
    }

    #[test]
    fn a_cell_reporting_a_concept_wrong_after_the_last_run_makes_it_due() {
        let tmp = store();
        add_bundle(tmp.path());
        log_row(tmp.path(), "knowledge-upkeep", "2026-11-14T01:00:00.000Z", "clean — ok");
        std::fs::create_dir_all(tmp.path().join(".bee/cells")).unwrap();
        let cell = |id: &str, at: &str| {
            json!({"id": id, "feature": "f", "status": "capped", "trace": {"capped_at": at, "knowledge_wrong": [{"path": format!("docs/knowledge/patterns/{id}.md"), "wrong": "stale"}]}})
        };
        std::fs::write(tmp.path().join(".bee/cells/old.json"), cell("old", "2026-11-13T00:00:00.000Z").to_string()).unwrap();
        let (code, _, text) = due(tmp.path(), &["--json"]);
        assert_eq!(code, Some(0), "{text}");
        std::fs::write(tmp.path().join(".bee/cells/new.json"), cell("new", "2026-11-14T02:00:00.000Z").to_string()).unwrap();
        let (code, v, text) = due(tmp.path(), &["--json"]);
        assert_eq!(code, Some(10), "{text}");
        let reason = &item(&v, "knowledge")["reasons"][0];
        assert_eq!(reason["code"], "reported_wrong");
        let detail = reason["detail"].as_str().unwrap();
        assert!(detail.contains("new.md") && !detail.contains("old.md"), "{detail}");
    }

    #[test]
    fn a_reported_wrong_concept_keeps_knowledge_due_under_a_newer_tag() {
        let tmp = store();
        add_bundle(tmp.path());
        tag_repo(tmp.path());
        log_row(tmp.path(), "knowledge-upkeep", "2020-01-01T00:00:00.000Z", "clean — old");
        std::fs::create_dir_all(tmp.path().join(".bee/cells")).unwrap();
        let cell = json!({"id": "c", "feature": "f", "status": "capped", "trace": {"capped_at": "2020-06-01T00:00:00.000Z", "knowledge_wrong": [{"path": "docs/knowledge/patterns/c.md", "wrong": "stale"}]}});
        std::fs::write(tmp.path().join(".bee/cells/c.json"), cell.to_string()).unwrap();
        let (code, v, text) = due(tmp.path(), &["--kind", "knowledge", "--json"]);
        assert_eq!(code, Some(10), "{text}");
        let k = item(&v, "knowledge");
        assert_eq!(k["due"], true);
        assert_eq!(reason_codes(k, "reasons"), vec!["reported_wrong".to_string()], "{k}");
        assert!(reason_codes(k, "info").contains(&"release_since_last_run".to_string()), "{k}");
    }

    #[test]
    fn a_verify_skill_with_no_audit_row_is_due_never_run_under_a_tag() {
        let tmp = store();
        add_verify_skill(tmp.path());
        tag_repo(tmp.path());
        let (code, v, text) = due(tmp.path(), &["--kind", "verify", "--json"]);
        assert_eq!(code, Some(10), "{text}");
        let i = item(&v, "verify");
        assert_eq!(i["due"], true);
        assert_eq!(reason_codes(i, "reasons"), vec!["never_run".to_string()], "{i}");
    }

    #[test]
    fn text_output_names_the_invoke_command_for_a_due_item() {
        let tmp = store();
        add_bundle(tmp.path());
        let (code, _, text) = due(tmp.path(), &[]);
        assert_eq!(code, Some(10), "{text}");
        assert!(text.contains("knowledge: due — never_run"), "{text}");
        assert!(text.contains("/bee-knowledge-upkeep"), "{text}");
        assert!(text.contains("verify: not present"), "{text}");
    }

    #[test]
    fn root_reads_another_store_and_nothing_is_written() {
        let target = store();
        add_bundle(target.path());
        add_verify_skill(target.path());
        let elsewhere = store();
        let before_target = snapshot(target.path());
        let before_elsewhere = snapshot(elsewhere.path());
        let (code, v, text) = due(elsewhere.path(), &["--root", target.path().to_str().unwrap(), "--json"]);
        assert_eq!(code, Some(10), "{text}");
        assert_eq!(item(&v, "knowledge")["present"], true);
        assert_eq!(item(&v, "verify")["present"], true);
        assert!(snapshot(target.path()) == before_target, "the target store changed");
        assert!(snapshot(elsewhere.path()) == before_elsewhere, "the cwd store changed");
    }

    fn write_ledger(root: &Path, closed: bool) {
        let finding = r#"{"ts":"2026-01-01T00:00:00.000Z","type":"finding","title":"t","layer":"fix-at:check","feature":"f"}"#;
        let close = r#"{"ts":"2026-01-02T00:00:00.000Z","type":"backlog-closed","title":"t","layer":"fix-at:check","guard_cmd":"true"}"#;
        let text = if closed { format!("{finding}\n{close}\n") } else { format!("{finding}\n") };
        std::fs::write(root.join(".bee/backlog.jsonl"), text).unwrap();
    }

    #[test]
    fn upkeep_fix_at_is_absent_without_a_ledger_and_present_but_not_due_without_a_closed_group() {
        let tmp = store();
        let (code, v, text) = due(tmp.path(), &["--kind", "fix-at", "--json"]);
        assert_eq!(code, Some(0), "{text}");
        assert_eq!(item(&v, "fix-at")["present"], false);
        write_ledger(tmp.path(), false);
        let (code, v, text) = due(tmp.path(), &["--kind", "fix-at", "--json"]);
        assert_eq!(code, Some(0), "{text}");
        assert_eq!(item(&v, "fix-at")["present"], true);
        assert_eq!(item(&v, "fix-at")["due"], false);
    }

    #[test]
    fn upkeep_fix_at_is_due_for_a_closed_group_until_a_fresh_audit_row_exists() {
        let tmp = store();
        write_ledger(tmp.path(), true);
        let (code, v, text) = due(tmp.path(), &["--json"]);
        assert_eq!(code, Some(10), "{text}");
        let i = item(&v, "fix-at");
        assert_eq!(i["due"], true);
        assert!(i["skill"].is_null());
        assert_eq!(i["invoke"], FIX_AT_RUN);
        let (_, _, plain) = due(tmp.path(), &[]);
        assert!(plain.contains(&format!("run: {FIX_AT_RUN}")), "{plain}");
        let stale = (chrono::Utc::now() - chrono::Duration::days(8)).to_rfc3339();
        log_row(tmp.path(), "fix-at-upkeep", &stale, "clean — old");
        assert_eq!(due(tmp.path(), &["--kind", "fix-at", "--json"]).0, Some(10));
        let fresh = (chrono::Utc::now() - chrono::Duration::days(1)).to_rfc3339();
        log_row(tmp.path(), "fix-at-upkeep", &fresh, "clean — fresh");
        let (code, v, text) = due(tmp.path(), &["--kind", "fix-at", "--json"]);
        assert_eq!(code, Some(0), "{text}");
        assert_eq!(item(&v, "fix-at")["last_run"]["outcome"], "clean");
    }

    fn enable_curator(root: &Path, block: Value) {
        std::fs::write(root.join(".bee/config.json"), json!({"curator": block}).to_string()).unwrap();
    }

    fn add_stub(root: &Path, id: &str) {
        let path = root.join(".bee/capture-queue.jsonl");
        let mut text = std::fs::read_to_string(&path).unwrap_or_default();
        text.push_str(&format!("{}\n", json!({"kind": "stub", "id": id})));
        std::fs::write(path, text).unwrap();
    }

    fn reason_codes(i: &Value, key: &str) -> Vec<String> {
        i[key].as_array().unwrap().iter().map(|e| e["code"].as_str().unwrap().to_string()).collect()
    }

    #[test]
    fn curator_without_a_block_or_disabled_is_not_present_and_not_due() {
        let tmp = store();
        add_stub(tmp.path(), "a");
        let (code, v, text) = due(tmp.path(), &["--kind", "curator", "--json"]);
        assert_eq!(code, Some(0), "{text}");
        let i = item(&v, "curator");
        assert_eq!(i["present"], false);
        assert_eq!(i["due"], false);
        assert_eq!(i["skill"], "bee-curating");
        assert_eq!(i["invoke"], "/bee-curating");
        enable_curator(tmp.path(), json!({"enabled": false}));
        let (code, v, text) = due(tmp.path(), &["--kind", "curator", "--json"]);
        assert_eq!(code, Some(0), "{text}");
        assert_eq!(item(&v, "curator")["present"], false);
    }

    #[test]
    fn curator_with_a_capture_stub_and_no_run_row_is_due_and_writes_nothing() {
        let tmp = store();
        add_stub(tmp.path(), "a");
        enable_curator(tmp.path(), json!({"enabled": true}));
        let before = snapshot(tmp.path());
        let (code, v, text) = due(tmp.path(), &["--kind", "curator", "--json"]);
        assert_eq!(code, Some(10), "{text}");
        let i = item(&v, "curator");
        assert_eq!(i["present"], true);
        assert_eq!(i["due"], true);
        assert_eq!(reason_codes(i, "reasons"), vec!["capture_queue"]);
        assert_eq!(i["cadence_hours"], 24);
        assert!(snapshot(tmp.path()) == before, "bee upkeep due wrote a file");
        let (_, _, plain) = due(tmp.path(), &["--kind", "curator"]);
        assert!(plain.contains("curator: due — capture_queue") && plain.contains("/bee-curating") && plain.contains("24h"), "{plain}");
    }

    #[test]
    fn a_fresh_curator_run_row_moves_the_debt_to_info_and_an_old_row_makes_it_due_again() {
        let tmp = store();
        add_stub(tmp.path(), "a");
        enable_curator(tmp.path(), json!({"enabled": true, "cadence_hours": 6}));
        let fresh = (chrono::Utc::now() - chrono::Duration::hours(1)).to_rfc3339();
        log_row(tmp.path(), "curator-run", &fresh, "clean — drained");
        let (code, v, text) = due(tmp.path(), &["--kind", "curator", "--json"]);
        assert_eq!(code, Some(0), "{text}");
        let i = item(&v, "curator");
        assert_eq!(i["due"], false);
        assert_eq!(i["reasons"].as_array().unwrap().len(), 0);
        let info = reason_codes(i, "info");
        assert!(info.contains(&"capture_queue".to_string()) && info.contains(&"cadence_not_elapsed".to_string()), "{info:?}");
        assert_eq!(i["last_run"]["outcome"], "clean");
        let old = (chrono::Utc::now() - chrono::Duration::hours(7)).to_rfc3339();
        std::fs::remove_file(tmp.path().join(".bee/audit.jsonl")).unwrap();
        log_row(tmp.path(), "curator-run", &old, "clean — drained");
        let (code, v, text) = due(tmp.path(), &["--kind", "curator", "--json"]);
        assert_eq!(code, Some(10), "{text}");
        assert_eq!(reason_codes(item(&v, "curator"), "reasons"), vec!["capture_queue"]);
    }

    #[test]
    fn curator_kinds_and_thresholds_narrow_the_debt_reasons() {
        let tmp = store();
        add_stub(tmp.path(), "a");
        enable_curator(tmp.path(), json!({"enabled": true, "kinds": ["promote"]}));
        let (code, v, text) = due(tmp.path(), &["--kind", "curator", "--json"]);
        assert_eq!(code, Some(0), "{text}");
        assert_eq!(item(&v, "curator")["due"], false);
        assert!(reason_codes(item(&v, "curator"), "reasons").is_empty());
        enable_curator(tmp.path(), json!({"enabled": true, "thresholds": {"capture": 5}}));
        let (code, v, text) = due(tmp.path(), &["--kind", "curator", "--json"]);
        assert_eq!(code, Some(0), "{text}");
        assert!(reason_codes(item(&v, "curator"), "reasons").is_empty());
        add_stub(tmp.path(), "b");
        add_stub(tmp.path(), "c");
        add_stub(tmp.path(), "d");
        add_stub(tmp.path(), "e");
        let (code, v, text) = due(tmp.path(), &["--kind", "curator", "--json"]);
        assert_eq!(code, Some(10), "{text}");
        assert_eq!(reason_codes(item(&v, "curator"), "reasons"), vec!["capture_queue"]);
    }

    #[test]
    fn an_unapplied_promote_proposal_is_curator_debt_and_a_kinds_filter_hides_it() {
        let tmp = store();
        let dir = tmp.path().join("docs/history/demo");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("promote-proposals.md"), "# Promote proposals — demo — 1 capped cell(s): c1\n").unwrap();
        enable_curator(tmp.path(), json!({"enabled": true}));
        let (code, v, text) = due(tmp.path(), &["--kind", "curator", "--json"]);
        assert_eq!(code, Some(10), "{text}");
        assert_eq!(reason_codes(item(&v, "curator"), "reasons"), vec!["promote_unsettled"]);
        enable_curator(tmp.path(), json!({"enabled": true, "kinds": ["capture"]}));
        let (code, v, text) = due(tmp.path(), &["--kind", "curator", "--json"]);
        assert_eq!(code, Some(0), "{text}");
        assert!(reason_codes(item(&v, "curator"), "reasons").is_empty());
    }

    #[test]
    fn a_bad_curator_block_falls_back_to_defaults() {
        let cfg = CuratorConfig::from_value(&json!({"curator": {"enabled": "yes", "cadence_hours": 0, "kinds": ["nope"], "thresholds": {"capture": 0, "promote": "x"}}}));
        assert!(!cfg.enabled);
        assert_eq!(cfg.cadence_hours, 24);
        assert_eq!(cfg.kinds.len(), 3);
        assert_eq!(cfg.thresholds, [1, 1, 1]);
        assert_eq!(CuratorConfig::from_value(&json!({"curator": {"cadence_hours": 721}})).cadence_hours, 24);
        assert_eq!(CuratorConfig::from_value(&json!({"curator": {"cadence_hours": 720}})).cadence_hours, 720);
    }

    #[test]
    fn every_item_carries_cadence_hours_and_only_the_curator_has_a_number() {
        let tmp = store();
        let (_, v, text) = due(tmp.path(), &["--json"]);
        let items = v["items"].as_array().unwrap();
        assert_eq!(items.len(), 6, "{text}");
        for i in items {
            assert!(i.get("cadence_hours").is_some(), "{i}");
        }
        assert!(item(&v, "knowledge")["cadence_hours"].is_null());
        assert!(item(&v, "curator")["cadence_hours"].is_number());
    }

    #[test]
    fn audit_log_accepts_curator_run() {
        let tmp = store();
        let out = Command::new(crate::test_support::built_bee())
            .args(["audit", "log", "--kind", "curator-run", "--feature", "curator", "--note", "clean — nothing"])
            .env_remove("BEE_HERDING_WORKER")
            .current_dir(tmp.path())
            .output()
            .unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        assert_eq!(audit::rows(tmp.path(), Some("curator-run"), None).len(), 1);
    }

    fn enable_eval(root: &Path, block: Value) {
        std::fs::write(root.join(".bee/config.json"), json!({"eval": block}).to_string()).unwrap();
    }

    fn add_errors(root: &Path, n: usize, ts: &str) {
        let path = root.join(".bee/logs/errors.jsonl");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut text = std::fs::read_to_string(&path).unwrap_or_default();
        for i in 0..n {
            let row = json!({"schema": "bee-error/1", "ts": ts, "source": "cli-refusal", "code": "unclassified", "surface": format!("verb {i}"), "fingerprint": format!("fp{i}")});
            text.push_str(&format!("{row}\n"));
        }
        std::fs::write(path, text).unwrap();
    }

    fn add_closed(root: &Path, n: usize, closed_at: &str) {
        let dir = root.join(".bee/usage");
        std::fs::create_dir_all(&dir).unwrap();
        for i in 0..n {
            std::fs::write(dir.join(format!("f{i}.json")), json!({"feature": format!("f{i}"), "closed_at": closed_at}).to_string()).unwrap();
        }
    }

    #[test]
    fn eval_is_absent_unless_enabled_and_names_its_skill() {
        let tmp = store();
        add_errors(tmp.path(), 30, "2026-12-01T00:00:00.000Z");
        let (code, v, text) = due(tmp.path(), &["--kind", "eval", "--json"]);
        assert_eq!(code, Some(0), "{text}");
        let i = item(&v, "eval");
        assert_eq!(i["present"], false);
        assert_eq!(i["due"], false);
        assert_eq!(i["skill"], "bee-eval-upkeep");
        assert_eq!(i["invoke"], "/bee-eval-upkeep");
        assert!(i.get("l1").is_none());
        enable_eval(tmp.path(), json!({"enabled": false}));
        let (_, v, _) = due(tmp.path(), &["--kind", "eval", "--json"]);
        assert_eq!(item(&v, "eval")["present"], false);
    }

    #[test]
    fn eval_config_defaults_and_fallbacks() {
        let cfg = EvalConfig::from_value(&json!({}));
        assert!(!cfg.enabled);
        assert_eq!((cfg.cadence_hours, cfg.l1_min_hours, cfg.new_errors, cfg.unscored_closed_features, cfg.candidate_min_count), (24, 24, 25, 3, 10));
        let bad = EvalConfig::from_value(&json!({"eval": {"enabled": true, "cadence_hours": 721, "l1_min_hours": 12, "thresholds": {"new_errors": 0, "unscored_closed_features": 1.5}, "candidate_min_count": 0}}));
        assert!(bad.enabled);
        assert_eq!((bad.cadence_hours, bad.l1_min_hours, bad.new_errors, bad.unscored_closed_features, bad.candidate_min_count), (24, 24, 25, 3, 10));
        let ok = EvalConfig::from_value(&json!({"eval": {"cadence_hours": 720, "l1_min_hours": 48, "thresholds": {"new_errors": 5}}}));
        assert_eq!((ok.cadence_hours, ok.l1_min_hours, ok.new_errors), (720, 48, 5));
        assert_eq!(EvalConfig::from_value(&json!({"eval": {"cadence_hours": 0}})).cadence_hours, 24);
    }

    #[test]
    fn eval_proposal_config_defaults_and_falls_back_on_bad_values() {
        let cfg = EvalConfig::from_value(&json!({}));
        assert_eq!((cfg.after_merge_min_runs, cfg.moved_ratio, cfg.clusters_at_threshold, cfg.after_merge_checks_due), (500, 0.5, 1, 1));
        assert_eq!(cfg.min_scored_after_merge, 20);
        let bad = EvalConfig::from_value(&json!({"eval": {"after_merge_min_runs": 0, "moved_ratio": 2.0, "thresholds": {"clusters_at_threshold": 0, "after_merge_checks_due": "x"}}}));
        assert_eq!((bad.after_merge_min_runs, bad.moved_ratio, bad.clusters_at_threshold, bad.after_merge_checks_due), (500, 0.5, 1, 1));
        assert_eq!(EvalConfig::from_value(&json!({"eval": {"moved_ratio": 0.0}})).moved_ratio, 0.5);
        let ok = EvalConfig::from_value(&json!({"eval": {"after_merge_min_runs": 20, "moved_ratio": 0.25, "thresholds": {"clusters_at_threshold": 3, "after_merge_checks_due": 2}}}));
        assert_eq!((ok.after_merge_min_runs, ok.moved_ratio, ok.clusters_at_threshold, ok.after_merge_checks_due), (20, 0.25, 3, 2));
        assert_eq!(bad.min_scored_after_merge, 20);
        let tuned = EvalConfig::from_value(&json!({"eval": {"thresholds": {"min_scored_after_merge": 7}}}));
        assert_eq!(tuned.min_scored_after_merge, 7);
    }

    fn same_fingerprint_errors(root: &Path, n: usize, ts: &str) {
        let path = root.join(".bee/logs/errors.jsonl");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let row = json!({"schema": "bee-error/1", "ts": ts, "source": "cli-refusal", "code": "unclassified", "surface": "verb", "fingerprint": "same"});
        std::fs::write(path, format!("{row}\n").repeat(n)).unwrap();
    }

    fn put_proposal(root: &Path, key: &str, ts: &str, body: Value) {
        let path = root.join(".bee/eval/proposals.jsonl");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut row = json!({"schema": "bee-proposal/1", "ts": ts, "key": key});
        row.as_object_mut().unwrap().extend(body.as_object().unwrap().clone());
        let mut text = std::fs::read_to_string(&path).unwrap_or_default();
        text.push_str(&format!("{row}\n"));
        std::fs::write(path, text).unwrap();
    }

    #[test]
    fn eval_is_due_clusters_at_threshold_when_proposals_due_reaches_the_threshold() {
        let tmp = store();
        enable_eval(tmp.path(), json!({"enabled": true}));
        same_fingerprint_errors(tmp.path(), 9, "2026-12-01T00:00:00.000Z");
        let (_, v, _) = due(tmp.path(), &["--kind", "eval", "--json"]);
        assert!(reason_codes(item(&v, "eval"), "reasons").is_empty());
        same_fingerprint_errors(tmp.path(), 10, "2026-12-01T00:00:00.000Z");
        let before = snapshot(tmp.path());
        let (code, v, text) = due(tmp.path(), &["--kind", "eval", "--json"]);
        assert_eq!(code, Some(10), "{text}");
        assert_eq!(reason_codes(item(&v, "eval"), "reasons"), vec!["clusters_at_threshold"]);
        assert_eq!(snapshot(tmp.path()), before);
        put_proposal(tmp.path(), "same", "2026-12-02T00:00:00Z", json!({"kind": "draft", "reason": "r"}));
        let (code, _, text) = due(tmp.path(), &["--kind", "eval", "--json"]);
        assert_eq!(code, Some(0), "{text}");
        enable_eval(tmp.path(), json!({"enabled": true, "thresholds": {"clusters_at_threshold": 2}}));
        put_proposal(tmp.path(), "other", "2026-12-02T00:00:00Z", json!({"kind": "draft", "reason": "r"}));
        let (code, _, _) = due(tmp.path(), &["--kind", "eval", "--json"]);
        assert_eq!(code, Some(0));
    }

    #[test]
    fn eval_is_due_after_merge_checks_due_when_a_merged_key_has_the_runs_for_a_verdict() {
        let tmp = store();
        enable_eval(tmp.path(), json!({"enabled": true, "after_merge_min_runs": 3}));
        put_proposal(tmp.path(), "k", "2026-12-01T00:00:00Z", json!({"kind": "draft", "reason": "r"}));
        put_proposal(tmp.path(), "k", "2026-12-02T00:00:00Z", json!({"kind": "merged", "commit": "abc", "baseline": 4.0}));
        let timings = |n: usize| {
            let rows: String = (0..n).map(|i| format!("{{\"ts\":\"2026-12-03T00:00:0{i}Z\",\"cmd\":\"status\",\"ms\":1,\"ok\":true}}\n")).collect();
            std::fs::create_dir_all(tmp.path().join(".bee/logs")).unwrap();
            std::fs::write(tmp.path().join(".bee/logs/timings.jsonl"), rows).unwrap();
        };
        timings(2);
        let (code, _, text) = due(tmp.path(), &["--kind", "eval", "--json"]);
        assert_eq!(code, Some(0), "{text}");
        timings(3);
        let before = snapshot(tmp.path());
        let (code, v, text) = due(tmp.path(), &["--kind", "eval", "--json"]);
        assert_eq!(code, Some(10), "{text}");
        assert_eq!(reason_codes(item(&v, "eval"), "reasons"), vec!["after_merge_checks_due"]);
        assert_eq!(snapshot(tmp.path()), before);
    }

    #[test]
    fn eval_with_enough_errors_and_no_row_is_due_new_errors_and_writes_nothing() {
        let tmp = store();
        enable_eval(tmp.path(), json!({"enabled": true}));
        add_errors(tmp.path(), 24, "2026-12-01T00:00:00.000Z");
        let (code, v, text) = due(tmp.path(), &["--kind", "eval", "--json"]);
        assert_eq!(code, Some(0), "{text}");
        assert!(reason_codes(item(&v, "eval"), "reasons").is_empty());
        add_errors(tmp.path(), 1, "2026-12-01T00:00:00.000Z");
        let before = snapshot(tmp.path());
        let (code, v, text) = due(tmp.path(), &["--kind", "eval", "--json"]);
        assert_eq!(code, Some(10), "{text}");
        assert_eq!(reason_codes(item(&v, "eval"), "reasons"), vec!["new_errors"]);
        assert_eq!(snapshot(tmp.path()), before);
    }

    #[test]
    fn eval_with_three_closed_features_is_due_unscored_closed_features() {
        let tmp = store();
        enable_eval(tmp.path(), json!({"enabled": true}));
        add_closed(tmp.path(), 2, "2026-12-01T00:00:00Z");
        let (_, v, _) = due(tmp.path(), &["--kind", "eval", "--json"]);
        assert!(reason_codes(item(&v, "eval"), "reasons").is_empty());
        add_closed(tmp.path(), 3, "2026-12-01T00:00:00Z");
        let (code, v, text) = due(tmp.path(), &["--kind", "eval", "--json"]);
        assert_eq!(code, Some(10), "{text}");
        assert_eq!(reason_codes(item(&v, "eval"), "reasons"), vec!["unscored_closed_features"]);
    }

    #[test]
    fn eval_row_inside_cadence_moves_reasons_to_info() {
        let tmp = store();
        enable_eval(tmp.path(), json!({"enabled": true, "cadence_hours": 6}));
        let now = chrono::Utc::now().to_rfc3339();
        add_errors(tmp.path(), 30, &chrono::Utc::now().to_rfc3339());
        let earlier = (chrono::Utc::now() - chrono::Duration::hours(1)).to_rfc3339();
        log_row(tmp.path(), "eval-upkeep", &earlier, "clean — 0 candidates");
        let (code, v, text) = due(tmp.path(), &["--kind", "eval", "--json"]);
        assert_eq!(code, Some(0), "{text} {now}");
        let i = item(&v, "eval");
        assert!(reason_codes(i, "reasons").is_empty());
        assert_eq!(reason_codes(i, "info"), vec!["new_errors", "cadence_not_elapsed"]);
        assert_eq!(i["cadence_hours"], 6);
    }

    #[test]
    fn eval_older_row_is_due_again_and_counts_only_what_came_after() {
        let tmp = store();
        enable_eval(tmp.path(), json!({"enabled": true}));
        add_errors(tmp.path(), 30, "2026-12-01T00:00:00.000Z");
        add_closed(tmp.path(), 3, "2026-12-01T00:00:00Z");
        log_row(tmp.path(), "eval-upkeep", "2026-12-02T00:00:00.000Z", "clean — 0 candidates");
        let (code, v, text) = due(tmp.path(), &["--kind", "eval", "--json"]);
        assert_eq!(code, Some(0), "{text}");
        assert!(reason_codes(item(&v, "eval"), "reasons").is_empty());
        add_errors(tmp.path(), 25, "2026-12-03T00:00:00.000Z");
        add_closed(tmp.path(), 3, "2026-12-04T00:00:00Z");
        let (code, v, text) = due(tmp.path(), &["--kind", "eval", "--json"]);
        assert_eq!(code, Some(10), "{text}");
        assert_eq!(reason_codes(item(&v, "eval"), "reasons"), vec!["new_errors", "unscored_closed_features"]);
        assert_eq!(item(&v, "eval")["last_run"]["at"], "2026-12-02T00:00:00.000Z");
    }

    #[test]
    fn eval_l1_is_allowed_without_a_row_and_blocked_while_the_newest_row_is_young() {
        let tmp = store();
        enable_eval(tmp.path(), json!({"enabled": true}));
        let (_, v, _) = due(tmp.path(), &["--kind", "eval", "--json"]);
        let l1 = &item(&v, "eval")["l1"];
        assert_eq!(l1["min_hours"], 24);
        assert_eq!(l1["allowed"], true);
        assert!(l1["last_at"].is_null());
        assert!(l1["next_at"].is_null());
        let young = (chrono::Utc::now() - chrono::Duration::hours(2)).to_rfc3339();
        log_row(tmp.path(), "eval-l1", "2020-01-01T00:00:00.000Z", "scored");
        log_row(tmp.path(), "eval-l1", &young, "scored");
        let (_, v, _) = due(tmp.path(), &["--kind", "eval", "--json"]);
        let l1 = &item(&v, "eval")["l1"];
        assert_eq!(l1["allowed"], false);
        assert_eq!(l1["last_at"], young);
        assert!(l1["next_at"].is_string());
    }

    #[test]
    fn eval_l1_opens_when_the_newest_row_is_older_than_min_hours() {
        let tmp = store();
        enable_eval(tmp.path(), json!({"enabled": true, "l1_min_hours": 48}));
        let old = (chrono::Utc::now() - chrono::Duration::hours(50)).to_rfc3339();
        log_row(tmp.path(), "eval-l1", &old, "scored");
        let (_, v, _) = due(tmp.path(), &["--kind", "eval", "--json"]);
        let l1 = &item(&v, "eval")["l1"];
        assert_eq!(l1["min_hours"], 48);
        assert_eq!(l1["allowed"], true);
    }

    #[test]
    fn a_bad_kind_refusal_names_all_five_kinds() {
        let tmp = store();
        let (code, _, text) = due(tmp.path(), &["--kind", "nope"]);
        assert_eq!(code, Some(1), "{text}");
        assert!(text.contains("knowledge") && text.contains("verify") && text.contains("fix-at") && text.contains("curator") && text.contains("eval") && text.contains("nope"), "{text}");
    }

    #[test]
    fn audit_log_accepts_the_eval_kinds() {
        let tmp = store();
        for kind in ["eval-upkeep", "eval-l1"] {
            let out = Command::new(crate::test_support::built_bee())
                .args(["audit", "log", "--kind", kind, "--feature", "eval", "--note", "clean — nothing"])
                .env_remove("BEE_HERDING_WORKER")
                .current_dir(tmp.path())
                .output()
                .unwrap();
            assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
            assert_eq!(audit::rows(tmp.path(), Some(kind), None).len(), 1);
        }
    }

    fn l1_with_row_hours_old(hours: i64) -> (Value, chrono::DateTime<chrono::Utc>) {
        let tmp = store();
        enable_eval(tmp.path(), json!({"enabled": true}));
        let row_at = chrono::Utc::now() - chrono::Duration::hours(hours);
        log_row(tmp.path(), "eval-l1", &row_at.to_rfc3339(), "scored");
        let (code, v, text) = due(tmp.path(), &["--kind", "eval", "--json"]);
        assert_eq!(code.map(|c| c == 0 || c == 10), Some(true), "{text}");
        (item(&v, "eval")["l1"].clone(), row_at)
    }

    #[test]
    fn eval_l1_row_23_hours_old_is_blocked_until_one_hour_ahead_and_25_hours_old_is_allowed() {
        let (young, row_at) = l1_with_row_hours_old(23);
        assert_eq!(young["min_hours"], 24, "{young}");
        assert_eq!(young["allowed"], false, "{young}");
        let next_at = chrono::DateTime::parse_from_rfc3339(young["next_at"].as_str().unwrap()).unwrap();
        let expected = row_at + chrono::Duration::hours(24);
        assert!((next_at.timestamp() - expected.timestamp()).abs() <= 1, "{young}");
        let ahead = next_at.timestamp() - chrono::Utc::now().timestamp();
        assert!((3540..=3600).contains(&ahead), "next_at is {ahead}s ahead: {young}");
        let (old, _) = l1_with_row_hours_old(25);
        assert_eq!(old["allowed"], true, "{old}");
    }

    #[test]
    fn eval_l1_min_hours_1_in_the_config_file_reads_as_24() {
        let tmp = store();
        enable_eval(tmp.path(), json!({"enabled": true, "l1_min_hours": 1}));
        let (_, v, text) = due(tmp.path(), &["--kind", "eval", "--json"]);
        assert_eq!(item(&v, "eval")["l1"]["min_hours"], 24, "{text}");
        assert_eq!(EvalConfig::read(tmp.path()).l1_min_hours, 24);
        let two = (chrono::Utc::now() - chrono::Duration::hours(2)).to_rfc3339();
        log_row(tmp.path(), "eval-l1", &two, "scored");
        let (_, v, text) = due(tmp.path(), &["--kind", "eval", "--json"]);
        assert_eq!(item(&v, "eval")["l1"]["allowed"], false, "{text}");
    }

    #[test]
    fn eval_built_binary_is_due_then_eval_run_writes_report_and_row_then_cadence_not_elapsed() {
        let tmp = store();
        let root = tmp.path();
        enable_eval(root, json!({"enabled": true}));
        add_errors(root, 25, &(chrono::Utc::now() - chrono::Duration::hours(1)).to_rfc3339());
        let (code, v, text) = due(root, &["--kind", "eval", "--json"]);
        assert_eq!(code, Some(10), "{text}");
        assert_eq!(item(&v, "eval")["due"], true, "{text}");
        assert_eq!(reason_codes(item(&v, "eval"), "reasons"), vec!["new_errors"]);
        let out = Command::new(crate::test_support::built_bee())
            .args(["eval", "run", "--json"])
            .env_remove("BEE_HERDING_WORKER")
            .current_dir(root)
            .output()
            .unwrap();
        assert!(out.status.success(), "{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        let report: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(report["schema"], "bee-eval-report/1");
        assert_eq!(report["events"], 25);
        let files: Vec<String> = std::fs::read_dir(root.join(".bee/eval")).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        assert_eq!(files.len(), 1, "{files:?}");
        let rows = audit::rows(root, Some("eval-upkeep"), None);
        assert_eq!(rows.len(), 1);
        let note = rows[0]["note"].as_str().unwrap();
        assert!(note.contains(&format!(".bee/eval/{}", files[0])), "{note}");
        let (code, v, text) = due(root, &["--kind", "eval", "--json"]);
        assert_eq!(code, Some(0), "{text}");
        let i = item(&v, "eval");
        assert_eq!(i["due"], false, "{text}");
        assert!(reason_codes(i, "reasons").is_empty(), "{text}");
        assert!(reason_codes(i, "info").is_empty(), "{text}");
        add_errors(root, 25, &(chrono::Utc::now() + chrono::Duration::seconds(2)).to_rfc3339());
        let (code, v, text) = due(root, &["--kind", "eval", "--json"]);
        assert_eq!(code, Some(0), "{text}");
        let i = item(&v, "eval");
        assert_eq!(i["due"], false, "{text}");
        assert!(reason_codes(i, "reasons").is_empty(), "{text}");
        assert_eq!(reason_codes(i, "info"), vec!["new_errors", "cadence_not_elapsed"], "{text}");
    }

    fn commit_sha(root: &Path) -> String {
        let git = |args: &[&str]| {
            let out = std::process::Command::new("git").args(args).current_dir(root).output().unwrap();
            assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        };
        git(&["init", "-q"]);
        git(&["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "--allow-empty", "-m", "c"]);
        git(&["rev-parse", "HEAD"])
    }

    fn runs_file(root: &Path, sha: &str, ci: &str, windows: &str) -> PathBuf {
        let runs = json!([
            {"name": "CI", "headSha": sha, "status": "completed", "conclusion": ci, "databaseId": 1, "event": "push"},
            {"name": "Windows", "headSha": sha, "status": "completed", "conclusion": windows, "databaseId": 2, "event": "push"},
        ]);
        let path = root.join("runs.json");
        std::fs::write(&path, runs.to_string()).unwrap();
        path
    }

    fn ci_due(root: &Path, runs: &Path) -> (Option<i32>, Value, String) {
        let out = Command::new(crate::test_support::built_bee())
            .args(["upkeep", "due", "--kind", "ci", "--json"])
            .env_remove("BEE_HERDING_WORKER")
            .env(ci_group::RUNS_FILE_ENV, runs)
            .current_dir(root)
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
        (out.status.code(), serde_json::from_str(stdout.trim()).unwrap_or(Value::Null), stdout + &String::from_utf8_lossy(&out.stderr))
    }

    fn error_row(root: &Path, source: &str, fingerprint: &str, ts: &str) {
        let path = root.join(".bee/logs/errors.jsonl");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let row = json!({"schema": "bee-error/1", "ts": ts, "source": source, "code": "c", "surface": "s", "fingerprint": fingerprint});
        let mut text = std::fs::read_to_string(&path).unwrap_or_default();
        text.push_str(&format!("{row}\n"));
        std::fs::write(path, text).unwrap();
    }

    #[test]
    fn red_ci_with_a_fresh_last_run_is_still_due_and_names_the_sha_and_the_red_workflows() {
        let tmp = store();
        let sha = commit_sha(tmp.path());
        log_row(tmp.path(), "ci-upkeep", &chrono::Utc::now().to_rfc3339(), "clean — nothing");
        let runs = runs_file(tmp.path(), &sha, "failure", "success");
        let (code, v, text) = ci_due(tmp.path(), &runs);
        assert_eq!(code, Some(10), "{text}");
        let i = item(&v, "ci");
        assert_eq!(i["present"], true);
        assert_eq!(i["due"], true);
        assert_eq!(reason_codes(i, "reasons"), vec!["ci_red"]);
        assert_eq!(i["verify_request"]["sha"], sha.as_str());
        assert_eq!(i["verify_request"]["red_workflows"], json!(["CI"]));
    }

    #[test]
    fn a_cancelled_required_run_is_red() {
        let tmp = store();
        let sha = commit_sha(tmp.path());
        let runs = runs_file(tmp.path(), &sha, "success", "cancelled");
        let (_, v, text) = ci_due(tmp.path(), &runs);
        let i = item(&v, "ci");
        assert_eq!(i["due"], true, "{text}");
        assert_eq!(i["verify_request"]["red_workflows"], json!(["Windows"]));
    }

    #[test]
    fn green_ci_is_not_due_and_carries_no_verify_request() {
        let tmp = store();
        let sha = commit_sha(tmp.path());
        let runs = runs_file(tmp.path(), &sha, "success", "success");
        let (code, v, text) = ci_due(tmp.path(), &runs);
        assert_eq!(code, Some(0), "{text}");
        let i = item(&v, "ci");
        assert_eq!(i["present"], true);
        assert_eq!(i["due"], false);
        assert!(i.get("verify_request").is_none());
    }

    #[test]
    fn due_and_last_ran_are_reported_apart() {
        let tmp = store();
        let sha = commit_sha(tmp.path());
        let runs = runs_file(tmp.path(), &sha, "success", "success");
        let (_, v, _) = ci_due(tmp.path(), &runs);
        let i = item(&v, "ci");
        assert!(i.get("due").is_some() && i.get("last_ran").is_some());
        assert_eq!(i["last_ran"], Value::Null);
        log_row(tmp.path(), "ci-upkeep", "2026-12-01T00:00:00.000Z", "clean — nothing");
        let (_, v, _) = ci_due(tmp.path(), &runs);
        let i = item(&v, "ci");
        assert_eq!(i["due"], false);
        assert_eq!(i["last_ran"], "2026-12-01T00:00:00.000Z");
    }

    #[test]
    fn a_hook_crash_row_after_the_last_run_makes_ci_due() {
        let tmp = store();
        let sha = commit_sha(tmp.path());
        let runs = runs_file(tmp.path(), &sha, "success", "success");
        log_row(tmp.path(), "ci-upkeep", "2026-12-01T00:00:00.000Z", "clean — nothing");
        error_row(tmp.path(), "hook-crash", "a", "2026-11-30T00:00:00.000Z");
        let (_, v, _) = ci_due(tmp.path(), &runs);
        assert_eq!(item(&v, "ci")["due"], false);
        error_row(tmp.path(), "hook-crash", "a", "2026-12-02T00:00:00.000Z");
        let (_, v, text) = ci_due(tmp.path(), &runs);
        let i = item(&v, "ci");
        assert_eq!(i["due"], true, "{text}");
        assert_eq!(reason_codes(i, "reasons"), vec!["hook_crash"]);
    }

    #[test]
    fn a_fingerprint_repeated_three_times_since_the_last_run_makes_ci_due() {
        let tmp = store();
        let sha = commit_sha(tmp.path());
        let runs = runs_file(tmp.path(), &sha, "success", "success");
        for _ in 0..2 {
            error_row(tmp.path(), "cli-refusal", "same", "2026-12-02T00:00:00.000Z");
        }
        let (_, v, _) = ci_due(tmp.path(), &runs);
        assert_eq!(item(&v, "ci")["due"], false);
        error_row(tmp.path(), "cli-refusal", "same", "2026-12-02T00:00:00.000Z");
        let (_, v, text) = ci_due(tmp.path(), &runs);
        let i = item(&v, "ci");
        assert_eq!(i["due"], true, "{text}");
        assert_eq!(reason_codes(i, "reasons"), vec!["repeated_fingerprint"]);
    }

    #[test]
    fn version_parts_compare_numerically_not_as_text() {
        let old = version_parts("2.134.0");
        assert!(old < version_parts("2.135.0"));
        assert!(version_parts("2.9.0") < version_parts("2.10.0"));
        assert!(version_parts("2.135.0") >= version_parts("2.135.0"));
    }

    #[cfg(unix)]
    #[test]
    fn an_installed_binary_reporting_an_older_version_is_read_from_rs_info() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = store();
        let root = tmp.path();
        std::fs::create_dir_all(root.join("packages/bee-rs")).unwrap();
        std::fs::write(root.join("packages/bee-rs/Cargo.toml"), "[workspace]\n").unwrap();
        std::fs::create_dir_all(root.join(".claude-plugin")).unwrap();
        std::fs::write(root.join(".claude-plugin/plugin.json"), r#"{"version":"2.135.0"}"#).unwrap();
        std::fs::create_dir_all(root.join(".bee/bin")).unwrap();
        let bin = root.join(".bee/bin/bee");
        let staged = root.join("bee.staged");
        let install = |version: &str| {
            let script = format!("#!/bin/sh\necho \"{version} $1\" >> \"$0.calls\"\necho '{{\"bee_version\":\"{version}\"}}'\n");
            std::fs::write(&staged, script).unwrap();
            std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(0o755)).unwrap();
            assert!(std::process::Command::new("/bin/cp").arg(&staged).arg(&bin).status().unwrap().success());
        };
        let calls = || std::fs::read_to_string(root.join(".bee/bin/bee.calls")).unwrap_or_default();
        install("2.134.0");
        assert_eq!(binary_older_than_source(root), Some(("2.134.0".to_string(), "2.135.0".to_string())));
        assert_eq!(calls(), "2.134.0 rs-info\n");
        install("2.135.0");
        assert_eq!(binary_older_than_source(root), None);
        assert_eq!(calls(), "2.134.0 rs-info\n2.135.0 rs-info\n");
    }

    #[test]
    fn upkeep_group_deep_kind_is_outside_the_default_list() {
        let tmp = store();
        std::fs::write(tmp.path().join(".bee/config.json"), r#"{"deep_verify":{"enabled":true}}"#).unwrap();
        assert!(ALL_KINDS.iter().all(|k| *k != Kind::Deep));
        let item = assess(tmp.path(), Kind::Deep);
        assert!(item.due());
        assert_eq!(item.reasons[0].0, "never_started");
        assert_eq!(item.json()["invoke"], "/bee-deep-verify");
        assert_eq!(item.json()["cadence_hours"], 24);
        let off = store();
        assert!(!assess(off.path(), Kind::Deep).present);
    }

    #[test]
    fn upkeep_group_deep_kind_is_never_due_when_it_is_off_or_not_a_boolean() {
        for config in [
            r#"{"deep_verify":{"enabled":false,"risk_paths":["risk/**"]}}"#,
            r#"{"deep_verify":{"enabled":"true"}}"#,
            "{}",
        ] {
            let tmp = store();
            std::fs::write(tmp.path().join(".bee/config.json"), config).unwrap();
            let (code, report, _) = due(tmp.path(), &["--kind", "deep", "--json"]);
            assert_eq!(code, Some(0), "{config}");
            let item = &report["items"][0];
            assert_eq!((&item["present"], &item["due"]), (&json!(false), &json!(false)), "{config}");
            assert_eq!((&item["reasons"], &item["info"]), (&json!([]), &json!([])), "{config}");
        }
    }
}
