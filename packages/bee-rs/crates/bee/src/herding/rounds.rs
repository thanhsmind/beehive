use std::collections::HashSet;
use std::path::Path;

use serde_json::Value;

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

fn result_round(file_name: &str) -> Option<u32> {
    file_name.strip_prefix("result-")?.strip_suffix(".json")?.parse().ok()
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
        let row = |round, time, status, findings, phrases| RoundRow {
            job_id: job_id.clone(),
            round,
            role: role.clone(),
            time,
            status,
            findings,
            phrases,
            job_tokens,
        };
        let before = rows.len();
        let files = std::fs::read_dir(mailbox::mailbox_dir(&bee_dir, &job_id)).into_iter().flatten().flatten();
        for file in files {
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
            rows.push(row(round, stamp(written.into()), status, found.len(), phrases));
        }
        if rows.len() == before {
            let label = waves
                .iter()
                .rev()
                .find(|w| w.wave_id == job_id)
                .and_then(|w| w.workers.first())
                .and_then(|w| w.outcome.as_deref());
            let created = job
                .get("created_at")
                .and_then(Value::as_str)
                .and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok())
                .map(|t| stamp(t.into()))
                .unwrap_or_default();
            rows.push(row(1, created, RoundStatus::from_ledger(label), 0, Vec::new()));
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
        tokens: per_job.into_iter().flatten().reduce(|a, b| a + b),
        ledger_attempts,
        rows,
    }
}

pub(crate) fn signal(rows: &[RoundRow], lane: Option<&str>) -> Signal {
    let mut finished = rows.iter().enumerate().rev().filter(|(_, r)| r.status != RoundStatus::Open).peekable();
    match finished.peek() {
        Some((i, last)) if last.status == RoundStatus::Done => return Signal::EnoughEvidence { rounds: vec![i + 1] },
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const CAUSE: &str = "the guard refuses writes";

    fn put(root: &Path, relative: &str, value: Value) {
        let path = root.join(".bee").join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, value.to_string()).unwrap();
    }

    fn job(root: &Path, id: &str, cell: &str, tokens: Option<u64>) {
        let mut record = json!({"job_id": id, "cell_id": cell, "role": "code", "created_at": "2027-01-01T00:00:00Z"});
        if let Some(t) = tokens {
            record["usage"] = json!({"total_tokens": t});
        }
        put(root, &format!("mailbox/{id}/job.json"), record);
    }

    fn result(root: &Path, id: &str, round: u32, status: &str) {
        put(root, &format!("mailbox/{id}/result-{round}.json"), json!({"status": status, "summary": CAUSE}));
    }

    fn row(status: RoundStatus, text: &str) -> RoundRow {
        RoundRow {
            job_id: "j".into(),
            round: 1,
            role: None,
            time: String::new(),
            status,
            findings: 0,
            phrases: phrases_of([text]),
            job_tokens: None,
        }
    }

    fn blocked(text: &str) -> RoundRow {
        row(RoundStatus::Blocked, text)
    }

    fn cell(root: &Path, id: &str) -> CellRounds {
        fold(read_rows(root, id), 0)
    }

    #[test]
    fn cell_rounds_a_continue_round_is_not_a_second_run() {
        let dir = tempfile::tempdir().unwrap();
        job(dir.path(), "job-a", "c-1", Some(10));
        result(dir.path(), "job-a", 1, "blocked");
        result(dir.path(), "job-a", 2, "done");
        job(dir.path(), "job-other", "c-2", Some(99));

        let fold = cell(dir.path(), "c-1");

        assert_eq!((fold.runs, fold.rounds, fold.blocked, fold.done), (1, 2, 1, 1));
        assert_eq!(fold.tokens, Some(10));
    }

    #[test]
    fn cell_rounds_tokens_are_summed_once_per_job_or_absent() {
        let dir = tempfile::tempdir().unwrap();
        for (id, tokens) in [("job-a", Some(10)), ("job-b", Some(5)), ("job-c", None)] {
            job(dir.path(), id, "c-1", tokens);
            result(dir.path(), id, 1, "blocked");
        }
        result(dir.path(), "job-a", 2, "blocked");
        job(dir.path(), "job-d", "c-2", None);

        assert_eq!(cell(dir.path(), "c-1").tokens, Some(15));
        assert_eq!(cell(dir.path(), "c-2").tokens, None);
    }

    #[test]
    fn cell_rounds_a_timed_out_run_is_a_hard_failure_and_not_blocked() {
        let dir = tempfile::tempdir().unwrap();
        job(dir.path(), "job-a", "c-1", None);
        job(dir.path(), "job-b", "c-1", None);
        for (id, outcome) in [("job-a", None), ("job-a", Some("timed_out_idle")), ("job-b", None)] {
            let worker = wave_ledger::WorkerRow {
                name: id.into(),
                pane_id: "p".into(),
                worktree: "w".into(),
                task: "t".into(),
                outcome: outcome.map(str::to_string),
                evidence: None,
                retryable: None,
            };
            wave_ledger::append_wave(
                dir.path(),
                &wave_ledger::WaveRow {
                    wave_id: id.into(),
                    started_at: "2027-01-01T00:00:00Z".into(),
                    workers: vec![worker],
                },
            )
            .unwrap();
        }

        let fold = cell(dir.path(), "c-1");

        assert_eq!((fold.runs, fold.hard_failures, fold.open, fold.blocked), (2, 1, 1, 0));
        assert_eq!(fold.rows[0].status, RoundStatus::Hard("timed_out_idle".into()));
    }

    #[test]
    fn cell_rounds_signal_enough_evidence_when_the_last_round_is_done() {
        let rows = [blocked(CAUSE), row(RoundStatus::Done, CAUSE)];

        assert_eq!(signal(&rows, None), Signal::EnoughEvidence { rounds: vec![2] });
    }

    #[test]
    fn cell_rounds_signal_progress_when_the_last_round_repeats_nothing() {
        let rows = [blocked(CAUSE), blocked("missing catalog row entry")];

        assert_eq!(signal(&rows, None), Signal::Progress { rounds: vec![1, 2] });
    }

    #[test]
    fn cell_rounds_signal_same_cause_counts_past_a_hard_failure() {
        let rows = [
            blocked("Guard refuses writes at packages/a/b.rs in 1a2b3c4d"),
            row(RoundStatus::Hard("died".into()), ""),
            blocked("the guard refuses 12 writes"),
        ];

        let found = signal(&rows, Some("small"));

        assert_eq!(
            found,
            Signal::SameCause { rounds: vec![1, 3], phrases: vec!["guard refuses writes".into()] }
        );
        assert!(found.line().unwrap().starts_with("signal: same_cause — rounds 1, 3; "));
    }

    #[test]
    fn cell_rounds_signal_stalled_asks_for_the_lane_only_on_a_low_lane() {
        let rows = [blocked(CAUSE), blocked("other text entirely"), blocked(CAUSE), blocked(CAUSE)];
        let stalled = |judge_lane| Signal::Stalled {
            rounds: vec![1, 2, 3, 4],
            phrases: vec!["guard refuses writes".into()],
            judge_lane,
        };

        assert_eq!(signal(&rows, Some("tiny")), stalled(true));
        assert_eq!(signal(&rows, Some("standard")), stalled(false));
    }

    #[test]
    fn cell_rounds_signal_none_for_a_first_block_a_hard_failure_or_a_question() {
        let first = [blocked(CAUSE)];
        let hard = [blocked(CAUSE), blocked(CAUSE), row(RoundStatus::Hard("died".into()), "")];
        let question = [blocked(CAUSE), row(RoundStatus::Question, CAUSE)];

        for rows in [&first[..], &hard[..], &question[..]] {
            assert_eq!(signal(rows, None), Signal::None);
        }
    }
}
