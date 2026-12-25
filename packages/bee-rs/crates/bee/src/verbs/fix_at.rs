use super::backlog::{self, is_finding_row};
use super::feedback::{normalize_title, read_jsonl, resolve_in_scope, Scope};
use super::mailbox::{self, Entry};
use super::mailbox_digest::{normalize_shape, MIN_SHAPE_WORDS};
use crate::fsutil::append_jsonl;
use crate::textutil::truncate_chars_head;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(crate) const LAYERS: [&str; 3] = ["fix-at:check", "fix-at:architecture", "fix-at:rejudge"];

const SRC_BACKLOG: &str = ".bee/backlog.jsonl";

pub(crate) const UNATTRIBUTED: &str = "unattributed";
pub(crate) const REJUDGE: &str = "fix-at:rejudge";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GroupState {
    Open,
    Closed,
    Recurred,
}

impl GroupState {
    pub(crate) fn name(self) -> &'static str {
        match self {
            GroupState::Open => "open",
            GroupState::Closed => "closed",
            GroupState::Recurred => "recurred",
        }
    }
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub(crate) struct Group {
    pub layer: String,
    pub title: String,
    pub key: String,
    pub state: GroupState,
    pub findings: usize,
    pub oldest_open_ts: Option<String>,
    pub open_row_ts: Vec<String>,
    pub newest_finding_ts: String,
    pub latest_close: Option<Value>,
    pub features: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Ledger {
    pub groups: Vec<Group>,
}

fn field<'a>(row: &'a Value, name: &str) -> &'a str {
    row.get(name).and_then(Value::as_str).unwrap_or("")
}

fn is_close(row: &Value) -> bool {
    field(row, "type") == "backlog-closed" || field(row, "kind") == "backlog-closed"
}

fn title_key(row: &Value) -> String {
    normalize_title(row.get("title").unwrap_or(&Value::Null))
}

fn close_matches(close: &Value, layer: &str, key: &str) -> bool {
    let close_layer = field(close, "layer");
    (!LAYERS.contains(&close_layer) || close_layer == layer) && title_key(close) == key
}

struct Pending<'a> {
    title: &'a str,
    findings: Vec<&'a Value>,
}

impl Ledger {
    pub(crate) fn from_rows(rows: &[Value]) -> Ledger {
        let closes: Vec<&Value> = rows.iter().filter(|r| is_close(r)).collect();
        let mut pending: BTreeMap<(&str, String), Pending> = BTreeMap::new();
        for row in rows.iter().filter(|r| is_finding_row(r)) {
            let Some(layer) = LAYERS.iter().copied().find(|l| *l == field(row, "layer")) else {
                continue;
            };
            let slot = pending
                .entry((layer, title_key(row)))
                .or_insert_with(|| Pending { title: "", findings: Vec::new() });
            slot.findings.push(row);
        }
        let groups = pending
            .into_iter()
            .map(|((layer, key), mut slot)| {
                let newest_finding_ts = slot.findings.iter().map(|r| field(r, "ts")).max().unwrap_or("").to_string();
                slot.title = slot
                    .findings
                    .iter()
                    .rev()
                    .find(|r| field(r, "ts") == newest_finding_ts)
                    .map(|r| field(r, "title"))
                    .unwrap_or("");
                let latest_close = closes
                    .iter()
                    .filter(|c| close_matches(c, layer, &key))
                    .max_by(|a, b| field(a, "ts").cmp(field(b, "ts")))
                    .map(|c| (*c).clone());
                let close_ts = latest_close.as_ref().map(|c| field(c, "ts").to_string());
                let state = match &close_ts {
                    None => GroupState::Open,
                    Some(c) if c.as_str() > newest_finding_ts.as_str() => GroupState::Closed,
                    Some(_) => GroupState::Recurred,
                };
                let epoch: Vec<&&Value> = slot
                    .findings
                    .iter()
                    .filter(|r| close_ts.as_deref().is_none_or(|c| field(r, "ts") > c))
                    .collect();
                let mut features: Vec<String> = Vec::new();
                for r in &epoch {
                    let feature = field(r, "feature").to_string();
                    if !features.contains(&feature) {
                        features.push(feature);
                    }
                }
                Group {
                    layer: layer.to_string(),
                    title: slot.title.to_string(),
                    key,
                    state,
                    findings: slot.findings.len(),
                    oldest_open_ts: epoch.iter().map(|r| field(r, "ts")).min().map(str::to_string),
                    open_row_ts: epoch.iter().map(|r| field(r, "ts").to_string()).collect(),
                    newest_finding_ts,
                    latest_close,
                    features,
                }
            })
            .collect();
        Ledger { groups }
    }

    pub(crate) fn load(root: &Path) -> Option<Ledger> {
        let real_root = dunce::canonicalize(root).ok()?;
        let Scope::Ok(path) = resolve_in_scope(&real_root, SRC_BACKLOG) else {
            return None;
        };
        Some(Ledger::from_rows(&read_jsonl(&path).rows))
    }

    pub(crate) fn current_epoch_feature(&self, layer: &str, title: &str) -> Option<String> {
        let key = normalize_title(&Value::String(title.to_string()));
        self.groups
            .iter()
            .find(|g| g.layer == layer && g.key == key)
            .and_then(|g| g.features.first().cloned())
    }

    pub(crate) fn find(&self, layer: &str, title: &str) -> Option<&Group> {
        let key = normalize_title(&Value::String(title.to_string()));
        self.groups.iter().find(|g| g.layer == layer && g.key == key)
    }

    pub(crate) fn top(&self) -> Option<&Group> {
        self.groups.iter().filter(|g| g.state != GroupState::Closed).min_by_key(|g| {
            (
                g.state != GroupState::Recurred,
                std::cmp::Reverse(g.findings),
                g.oldest_open_ts.clone().unwrap_or_default(),
            )
        })
    }
}

impl Group {
    pub(crate) fn owner(&self) -> String {
        let feature = self.latest_close.as_ref().map(|c| field(c, "feature")).unwrap_or("");
        if feature.is_empty() { UNATTRIBUTED.to_string() } else { feature.to_string() }
    }

    pub(crate) fn guard_cmd(&self) -> Option<&str> {
        let cmd = self.latest_close.as_ref().map(|c| field(c, "guard_cmd").trim())?;
        (!cmd.is_empty()).then_some(cmd)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Debt {
    pub check_open: usize,
    pub architecture_open: usize,
    pub rejudge_open: usize,
    pub recurred: usize,
    pub oldest_open_days: Option<u64>,
    pub stale_open_rows: usize,
}

const STALE_OPEN_DAYS: i64 = 30;

impl Debt {
    pub(crate) fn open(&self) -> usize {
        self.check_open + self.architecture_open + self.rejudge_open
    }

    pub(crate) fn describe(&self) -> String {
        let oldest = self.oldest_open_days.map(|d| format!(", oldest {d} days")).unwrap_or_default();
        format!(
            "{} open (check {}, architecture {}, rejudge {}; {} recurred){oldest}",
            self.open(),
            self.check_open,
            self.architecture_open,
            self.rejudge_open,
            self.recurred
        )
    }

    pub(crate) fn json(&self) -> Value {
        serde_json::json!({
            "check_open": self.check_open,
            "architecture_open": self.architecture_open,
            "rejudge_open": self.rejudge_open,
            "recurred": self.recurred,
            "oldest_open_days": self.oldest_open_days,
            "stale_open_rows": self.stale_open_rows,
        })
    }
}

fn parse_ts(ts: &str) -> Option<chrono::DateTime<chrono::Utc>> {
    chrono::DateTime::parse_from_rfc3339(ts).ok().map(|t| t.with_timezone(&chrono::Utc))
}

impl Ledger {
    pub(crate) fn debt(&self, now: chrono::DateTime<chrono::Utc>) -> Debt {
        let mut debt = Debt::default();
        let mut oldest: Option<chrono::DateTime<chrono::Utc>> = None;
        let cutoff = now - chrono::Duration::days(STALE_OPEN_DAYS);
        for g in self.groups.iter().filter(|g| g.state != GroupState::Closed) {
            match g.layer.as_str() {
                "fix-at:check" => debt.check_open += 1,
                "fix-at:architecture" => debt.architecture_open += 1,
                _ => debt.rejudge_open += 1,
            }
            if g.state == GroupState::Recurred {
                debt.recurred += 1;
            }
            let group_oldest = g.oldest_open_ts.as_deref().and_then(parse_ts);
            oldest = match (oldest, group_oldest) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (a, b) => a.or(b),
            };
            debt.stale_open_rows += g.open_row_ts.iter().filter_map(|t| parse_ts(t)).filter(|t| *t < cutoff).count();
        }
        debt.oldest_open_days = oldest.map(|t| (now - t).num_days().max(0) as u64);
        debt
    }
}

pub(crate) fn debt(root: &Path, now: chrono::DateTime<chrono::Utc>) -> Option<Debt> {
    let control = crate::hooks::session_init::control_root_for(root);
    Ledger::load(&control).map(|ledger| ledger.debt(now))
}

pub(crate) fn shape_key(text: &str) -> Option<String> {
    let normalized = normalize_shape(text);
    let head: Vec<&str> = normalized.split_whitespace().take(MIN_SHAPE_WORDS).collect();
    (head.len() == MIN_SHAPE_WORDS).then(|| head.join(" "))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Filing {
    New,
    Skip,
    UnderClosed(String),
}

fn close_ts(group: &Group) -> Option<&str> {
    group.latest_close.as_ref().map(|c| field(c, "ts"))
}

fn matching_group<'a>(ledger: &'a Ledger, layer: &str, title: &str) -> Option<&'a Group> {
    let exact = normalize_title(&Value::String(title.to_string()));
    let shape = shape_key(title);
    let hits = ledger
        .groups
        .iter()
        .filter(|g| g.layer == layer && (g.key == exact || (shape.is_some() && shape_key(&g.title) == shape)));
    hits.clone()
        .find(|g| g.state != GroupState::Closed)
        .or_else(|| hits.max_by(|a, b| close_ts(a).cmp(&close_ts(b))))
}

pub(crate) fn alias_title(ledger: &Ledger, layer: &str, title: &str) -> Filing {
    match matching_group(ledger, layer, title) {
        None => Filing::New,
        Some(g) if g.state == GroupState::Closed => Filing::UnderClosed(g.title.clone()),
        Some(_) => Filing::Skip,
    }
}

pub(crate) fn filing_detail(better: &str, source: &str, wrong: &str, filing: &Filing) -> String {
    match filing {
        Filing::UnderClosed(_) => format!("{better} (from {source}; reworded from: {wrong})"),
        _ => format!("{better} (from {source})"),
    }
}

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct SweepReport {
    pub filed: usize,
    pub rejudged: usize,
}

fn file_row(control: &Path, ledger: &mut Ledger, layer: &str, title: &str, detail: &str) -> bool {
    let row = backlog::backlog_finding_row("finding", title, detail, "P3", layer, UNATTRIBUTED);
    if append_jsonl(&backlog::backlog_jsonl_path(control), &Value::Object(row)).is_err() {
        return false;
    }
    if let Some(fresh) = Ledger::load(control) {
        *ledger = fresh;
    }
    true
}

fn layer_of(entry: &Entry) -> &str {
    match entry.fix_at.as_deref().map(str::trim) {
        Some("") | None => "none",
        Some(layer) => layer,
    }
}

pub(crate) fn sweep_unfiled(root: &Path) -> SweepReport {
    let control = crate::hooks::session_init::control_root_for(root);
    let mut ledger = Ledger::load(&control).unwrap_or_default();
    let runs: Vec<(String, Vec<Entry>)> = mailbox::runs_with_entries(&control)
        .into_iter()
        .map(|run| {
            let entries = mailbox::read_entries(&control, &run).into_iter().filter(Entry::is_reflection).collect();
            (run, entries)
        })
        .collect();
    let mut report = SweepReport::default();
    for (run, entries) in &runs {
        for entry in entries {
            let layer = match layer_of(entry) {
                "check" => "fix-at:check",
                "architecture" => "fix-at:architecture",
                _ => continue,
            };
            let wrong = truncate_chars_head(&entry.what, backlog::BACKLOG_MAX_TITLE);
            if wrong.trim().is_empty() {
                continue;
            }
            let filing = alias_title(&ledger, layer, &wrong);
            let title = match &filing {
                Filing::Skip => continue,
                Filing::New => wrong.clone(),
                Filing::UnderClosed(closed) => {
                    let newer = matching_group(&ledger, layer, &wrong)
                        .and_then(close_ts)
                        .is_none_or(|c| entry.at.as_str() > c);
                    if !newer {
                        continue;
                    }
                    closed.clone()
                }
            };
            let better = entry.better.as_deref().unwrap_or_default();
            let detail = filing_detail(better, &format!("run {run}"), &entry.what, &filing);
            if file_row(&control, &mut ledger, layer, &title, &detail) {
                report.filed += 1;
            }
        }
    }
    let mut by_key: BTreeMap<String, Vec<(&str, &Entry)>> = BTreeMap::new();
    for (run, entries) in &runs {
        for entry in entries.iter().filter(|e| matches!(layer_of(e), "doctrine" | "none")) {
            if let Some(key) = shape_key(&entry.what) {
                by_key.entry(key).or_default().push((run, entry));
            }
        }
    }
    for (key, hits) in by_key {
        let groups: Vec<&Group> =
            ledger.groups.iter().filter(|g| shape_key(&g.title).as_deref() == Some(key.as_str())).collect();
        if groups.iter().any(|g| g.state != GroupState::Closed) {
            continue;
        }
        let latest_close = groups.iter().filter_map(|g| close_ts(g)).max();
        let counted: Vec<&(&str, &Entry)> =
            hits.iter().filter(|(_, e)| latest_close.is_none_or(|c| e.at.as_str() > c)).collect();
        let distinct: BTreeSet<&str> = counted.iter().map(|(run, _)| *run).collect();
        let Some((_, earliest)) = counted.iter().min_by(|a, b| a.1.at.cmp(&b.1.at)).map(|h| **h) else {
            continue;
        };
        if distinct.len() < 2 {
            continue;
        }
        let title = truncate_chars_head(&earliest.what, backlog::BACKLOG_MAX_TITLE);
        let detail = format!(
            "Labelled doctrine or none in {} runs ({}): decide again whether a check or a code change stops it.",
            distinct.len(),
            distinct.iter().copied().collect::<Vec<_>>().join(", ")
        );
        if file_row(&control, &mut ledger, REJUDGE, &title, &detail) {
            report.rejudged += 1;
        }
    }
    report
}
