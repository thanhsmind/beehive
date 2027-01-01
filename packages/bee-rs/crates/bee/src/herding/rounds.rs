use std::collections::{HashSet, VecDeque};
use std::path::Path;

use serde_json::{json, Map, Value};

use crate::herding::{mailbox, wave_ledger};

const STOP_WORDS: [&str; 52] = [
    "a", "all", "also", "an", "and", "any", "are", "as", "at", "be", "been", "but", "by", "can", "did", "do", "does",
    "each", "for", "from", "had", "has", "have", "if", "in", "into", "is", "it", "its", "no", "not", "of", "on", "one",
    "only", "or", "over", "s", "so", "t", "than", "that", "the", "then", "this", "to", "was", "were", "which", "will",
    "with", "would",
];

const SHOWN_PHRASES: usize = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RoundStatus {
    Done,
    Blocked,
    Question,
    Hard(String),
    Open,
}

impl RoundStatus {
    fn from_result(status: &str) -> Option<Self> {
        match status {
            "done" => Some(Self::Done),
            "blocked" => Some(Self::Blocked),
            "question" => Some(Self::Question),
            _ => None,
        }
    }

    fn from_ledger(label: Option<&str>) -> Self {
        match label {
            None => Self::Open,
            Some(label) => Self::from_result(label).unwrap_or_else(|| Self::Hard(label.to_string())),
        }
    }

    pub(crate) fn label(&self) -> String {
        match self {
            Self::Done => "done".into(),
            Self::Blocked => "blocked".into(),
            Self::Question => "question".into(),
            Self::Hard(label) => format!("hard:{label}"),
            Self::Open => "open".into(),
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct RoundRow {
    pub(crate) job_id: String,
    pub(crate) round: u32,
    pub(crate) role: Option<String>,
    pub(crate) time: String,
    pub(crate) status: RoundStatus,
    pub(crate) findings: usize,
    pub(crate) phrases: Vec<String>,
    pub(crate) summary: String,
    pub(crate) job_tokens: Option<u64>,
}

#[derive(Debug, Clone)]
pub(crate) struct CellRounds {
    pub(crate) rows: Vec<RoundRow>,
    pub(crate) runs: usize,
    pub(crate) rounds: usize,
    pub(crate) done: usize,
    pub(crate) blocked: usize,
    pub(crate) hard_failures: usize,
    pub(crate) open: usize,
    pub(crate) tokens: Option<u64>,
    pub(crate) token_jobs: usize,
    pub(crate) ledger_attempts: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Signal {
    EnoughEvidence { rounds: Vec<usize> },
    Progress { rounds: Vec<usize> },
    SameCause { rounds: Vec<usize>, phrases: Vec<String> },
    Stalled { rounds: Vec<usize>, phrases: Vec<String>, judge_lane: bool },
    None,
}

impl Signal {
    pub(crate) fn name(&self) -> &'static str {
        match self {
            Self::EnoughEvidence { .. } => "enough_evidence",
            Self::Progress { .. } => "progress",
            Self::SameCause { .. } => "same_cause",
            Self::Stalled { .. } => "stalled",
            Self::None => "none",
        }
    }

    pub(crate) fn rounds(&self) -> &[usize] {
        match self {
            Self::EnoughEvidence { rounds }
            | Self::Progress { rounds }
            | Self::SameCause { rounds, .. }
            | Self::Stalled { rounds, .. } => rounds,
            Self::None => &[],
        }
    }

    pub(crate) fn phrases(&self) -> &[String] {
        match self {
            Self::SameCause { phrases, .. } | Self::Stalled { phrases, .. } => phrases,
            _ => &[],
        }
    }

    pub(crate) fn next_step(&self) -> Option<&'static str> {
        match self {
            Self::EnoughEvidence { .. } => Some("settle by the settle hint; the guard decides"),
            Self::Progress { .. } => Some("earlier findings closed and new ones came; continue"),
            Self::SameCause { .. } => Some(
                "if the phrases name one cause, ask the checker for every place and the search that finds them, and repair them in one cell inside its files",
            ),
            Self::Stalled { judge_lane: false, .. } => {
                Some("change the method, split the cell again or take it to the owner")
            }
            Self::Stalled { judge_lane: true, .. } => Some(
                "change the method, split the cell again or take it to the owner; also judge the lane again upward with bee route --set",
            ),
            Self::None => None,
        }
    }

    pub(crate) fn line(&self) -> Option<String> {
        let next = self.next_step()?;
        let rounds: Vec<String> = self.rounds().iter().map(usize::to_string).collect();
        let mut line = format!("signal: {} — rounds {}", self.name(), rounds.join(", "));
        if !self.phrases().is_empty() {
            let quoted: Vec<String> = self.phrases().iter().map(|p| format!("\"{p}\"")).collect();
            line.push_str(&format!("; shared phrases {}", quoted.join(", ")));
        }
        line.push_str(&format!("; {next}"));
        Some(line)
    }
}

fn content_words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split_whitespace()
        .filter(|token| !token.contains(['/', '\\']))
        .flat_map(|token| token.split(|c: char| !c.is_alphanumeric() && c != '_'))
        .filter(|word| !word.is_empty() && word.chars().all(char::is_alphabetic) && !STOP_WORDS.contains(word))
        .map(str::to_string)
        .collect()
}

fn phrases_of<'a>(texts: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut seen = HashSet::new();
    texts
        .into_iter()
        .flat_map(|text| content_words(text).windows(3).map(|w| w.join(" ")).collect::<Vec<_>>())
        .filter(|phrase| seen.insert(phrase.clone()))
        .collect()
}

fn read_value(path: &Path) -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

fn stamp(time: chrono::DateTime<chrono::Utc>) -> String {
    time.to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

fn parse_stamp(text: &str) -> String {
    chrono::DateTime::parse_from_rfc3339(text).map(|t| stamp(t.into())).unwrap_or_default()
}

fn result_round(file_name: &str) -> Option<u32> {
    file_name.strip_prefix("result-")?.strip_suffix(".json")?.parse().ok()
}

struct LedgerRound {
    started: String,
    label: Option<String>,
}

fn ledger_rounds(waves: &[wave_ledger::WaveRow], job_id: &str) -> Vec<LedgerRound> {
    let mut rounds: Vec<LedgerRound> = Vec::new();
    for wave in waves.iter().filter(|w| w.wave_id == job_id) {
        let label = wave.workers.first().and_then(|w| w.outcome.clone());
        let started = parse_stamp(&wave.started_at);
        match rounds.last_mut() {
            Some(open) if label.is_some() && open.label.is_none() => open.label = label,
            _ => rounds.push(LedgerRound { started, label }),
        }
    }
    rounds
}

struct ResultFile {
    round: u32,
    time: String,
    status: RoundStatus,
    findings: usize,
    phrases: Vec<String>,
    summary: String,
}

fn result_files(dir: &Path) -> VecDeque<ResultFile> {
    let mut results = Vec::new();
    for file in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let Some(round) = file.file_name().to_str().and_then(result_round) else {
            continue;
        };
        let Some(result) = read_value(&file.path()) else {
            continue;
        };
        let Some(status) = result.get("status").and_then(Value::as_str).and_then(RoundStatus::from_result) else {
            continue;
        };
        let Ok(written) = file.metadata().and_then(|m| m.modified()) else {
            continue;
        };
        let found: Vec<&str> = result
            .get("found")
            .and_then(Value::as_array)
            .map(|f| f.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        let summary = result.get("summary").and_then(Value::as_str).unwrap_or("");
        let phrases = phrases_of(std::iter::once(summary).chain(found.iter().copied()));
        results.push(ResultFile { round, time: stamp(written.into()), status, findings: found.len(), phrases, summary: summary.to_string() });
    }
    results.sort_by_key(|r| r.round);
    results.into()
}

pub(crate) fn read_rows(root: &Path, cell_id: &str) -> Vec<RoundRow> {
    let bee_dir = root.join(".bee");
    let Ok(jobs) = std::fs::read_dir(bee_dir.join("mailbox")) else {
        return Vec::new();
    };
    let waves = wave_ledger::read_waves(root);
    let mut rows = Vec::new();
    for job_id in jobs.flatten().filter_map(|e| e.file_name().into_string().ok()) {
        let Some(job) = read_value(&mailbox::job_path(&bee_dir, &job_id)) else {
            continue;
        };
        if job.get("cell_id").and_then(Value::as_str) != Some(cell_id) {
            continue;
        }
        let role = job.get("role").and_then(Value::as_str).map(str::to_string);
        let job_tokens = job.pointer("/usage/total_tokens").and_then(Value::as_u64);
        let row = |round, time, status, findings, phrases, summary| RoundRow {
            job_id: job_id.clone(),
            round,
            role: role.clone(),
            time,
            status,
            findings,
            phrases,
            summary,
            job_tokens,
        };
        let before = rows.len();
        let mut results = result_files(&mailbox::mailbox_dir(&bee_dir, &job_id));
        let mut round = 0;
        let mut dispatched = ledger_rounds(&waves, &job_id).into_iter().peekable();
        while let Some(ledger) = dispatched.next() {
            let next_start = dispatched.peek().map(|next| next.started.clone());
            let result = results.pop_front_if(|r| next_start.is_none_or(|next| r.time < next));
            round = result.as_ref().map_or(round + 1, |r| r.round);
            let recorded = RoundStatus::from_ledger(ledger.label.as_deref());
            rows.push(match result {
                Some(r) if !matches!(recorded, RoundStatus::Hard(_)) => {
                    row(round, r.time, r.status, r.findings, r.phrases, r.summary)
                }
                _ => row(round, ledger.started, recorded, 0, Vec::new(), String::new()),
            });
        }
        rows.extend(results.into_iter().map(|r| row(r.round, r.time, r.status, r.findings, r.phrases, r.summary)));
        if rows.len() == before {
            let created = job.get("created_at").and_then(Value::as_str).map(parse_stamp).unwrap_or_default();
            rows.push(row(1, created, RoundStatus::Open, 0, Vec::new(), String::new()));
        }
    }
    rows.sort_by(|a, b| (&a.time, &a.job_id, a.round).cmp(&(&b.time, &b.job_id, b.round)));
    rows
}

pub(crate) fn fold(rows: Vec<RoundRow>, ledger_attempts: usize) -> CellRounds {
    let count = |wanted: fn(&RoundStatus) -> bool| rows.iter().filter(|r| wanted(&r.status)).count();
    let mut seen = HashSet::new();
    let per_job: Vec<Option<u64>> =
        rows.iter().filter(|r| seen.insert(r.job_id.as_str())).map(|r| r.job_tokens).collect();
    CellRounds {
        runs: per_job.len(),
        rounds: rows.len(),
        done: count(|s| *s == RoundStatus::Done),
        blocked: count(|s| *s == RoundStatus::Blocked),
        hard_failures: count(|s| matches!(s, RoundStatus::Hard(_))),
        open: count(|s| *s == RoundStatus::Open),
        token_jobs: per_job.iter().flatten().count(),
        tokens: per_job.into_iter().flatten().reduce(|a, b| a + b),
        ledger_attempts,
        rows,
    }
}

pub(crate) fn signal(rows: &[RoundRow], lane: Option<&str>) -> Signal {
    let mut finished = rows.iter().enumerate().rev().filter(|(_, r)| r.status != RoundStatus::Open).peekable();
    match finished.peek() {
        Some((i, last)) if last.status == RoundStatus::Done && last.role.as_deref() == Some("test") => {
            return Signal::EnoughEvidence { rounds: vec![i + 1] }
        }
        Some((_, last)) if last.status == RoundStatus::Blocked => {}
        _ => return Signal::None,
    }
    let mut streak: Vec<(usize, &RoundRow)> = finished
        .filter(|(_, r)| !matches!(r.status, RoundStatus::Hard(_)))
        .take_while(|(_, r)| r.status == RoundStatus::Blocked)
        .collect();
    streak.reverse();
    let Some(((_, last), earlier)) = streak.split_last() else {
        return Signal::None;
    };
    if earlier.is_empty() {
        return Signal::None;
    }
    let rounds: Vec<usize> = streak.iter().map(|(i, _)| i + 1).collect();
    let earlier: Vec<HashSet<&String>> = earlier.iter().map(|(_, r)| r.phrases.iter().collect()).collect();
    let repeats = earlier.iter().filter(|seen| last.phrases.iter().any(|p| seen.contains(p))).count();
    if repeats == 0 {
        return Signal::Progress { rounds };
    }
    let mut shared: Vec<(usize, &String)> = last
        .phrases
        .iter()
        .map(|p| (earlier.iter().filter(|seen| seen.contains(p)).count(), p))
        .filter(|(n, _)| *n > 0)
        .collect();
    shared.sort_by_key(|(n, _)| std::cmp::Reverse(*n));
    let phrases = shared.into_iter().take(SHOWN_PHRASES).map(|(_, p)| p.clone()).collect();
    if streak.len() >= 4 && repeats >= 2 {
        Signal::Stalled { rounds, phrases, judge_lane: matches!(lane, Some("tiny" | "small")) }
    } else {
        Signal::SameCause { rounds, phrases }
    }
}

fn adaptive<'a>(config: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    config.get("adaptive")?.get(key)?.as_str()
}

pub(crate) fn trial_arm(
    config: &Map<String, Value>,
    cell: Option<&Value>,
    cell_id: &str,
    found: &Signal,
) -> Option<&'static str> {
    let on = adaptive(config, "signal") != Some("off") && adaptive(config, "model_trial") == Some("on");
    let code_cell = cell.and_then(|c| c.get("role")).and_then(Value::as_str) == Some("code");
    if !on || !code_cell || !matches!(found, Signal::Stalled { .. }) {
        return None;
    }
    let sum: u64 = cell_id.bytes().map(u64::from).sum();
    Some(if sum.is_multiple_of(2) { "trial" } else { "control" })
}

pub(crate) fn arm_line(arm: &str) -> String {
    let step = if arm == "trial" { "send the next round one tier up" } else { "keep the model of the next round" };
    format!("model trial: arm {arm}; {step}")
}

fn record_trial(root: &Path, cell_id: &str, arm: &str, streak: &str, rounds: usize) {
    let log = root.join(".bee").join("logs").join("dispatch.jsonl");
    let recorded = std::fs::read_to_string(&log)
        .unwrap_or_default()
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .any(|row| row["source"] == "adaptive-trial" && row["cell"] == cell_id && row["streak"] == streak);
    if recorded {
        return;
    }
    let row = json!({
        "ts": stamp(chrono::Utc::now()),
        "source": "adaptive-trial",
        "cell": cell_id,
        "arm": arm,
        "rounds": rounds,
        "streak": streak,
    });
    if let Err(e) = crate::fsutil::append_jsonl(&log, &row) {
        eprintln!("bee herding run: could not append the trial row: {e}");
    }
}

pub(crate) fn run_lines(root: &Path, cell_id: &str) -> Vec<String> {
    let config = crate::state::read_config_raw(root);
    if adaptive(&config, "signal") == Some("off") {
        return Vec::new();
    }
    let cell = crate::verbs::cells::read_cell(root, cell_id).ok().flatten();
    let rows = read_rows(root, cell_id);
    let found = signal(&rows, cell.as_ref().and_then(|c| c.get("lane")).and_then(Value::as_str));
    let mut lines: Vec<String> = found.line().into_iter().collect();
    if let Some(arm) = trial_arm(&config, cell.as_ref(), cell_id, &found) {
        if let Some(first) = found.rounds().first().and_then(|n| rows.get(n - 1)) {
            record_trial(root, cell_id, arm, &format!("{}#{}", first.job_id, first.round), found.rounds().len());
        }
        lines.push(arm_line(arm));
    }
    lines
}
