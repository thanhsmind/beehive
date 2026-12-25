use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub(crate) const SCHEMA: &str = "bee-score/1";
pub(crate) const INSUFFICIENT: &str = "insufficient_evidence";
pub(crate) const CALIBRATION_LABELED: usize = 20;
pub(crate) const CALIBRATION_AGREE: usize = 16;
pub(crate) const CALIBRATION_FALSE_FAIL: usize = 2;
const RUBRIC_SHA_HEX: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Layer {
    L0,
    L1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Scope {
    Cell,
    Feature,
    Session,
    Job,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct ScoreRow {
    pub schema: String,
    pub ts: String,
    pub layer: Layer,
    pub check: String,
    pub scope: Scope,
    pub subject: String,
    pub feature: Option<String>,
    pub label: String,
    pub score: f64,
    pub passed: bool,
    pub reason: String,
    pub rubric_sha: Option<String>,
    pub model: Option<String>,
    pub run: String,
    pub calibration: bool,
}

pub(crate) fn scores_path(root: &Path) -> PathBuf {
    root.join(".bee").join("scores.jsonl")
}

pub(crate) fn append(root: &Path, row: &ScoreRow) -> Result<(), String> {
    let value = serde_json::to_value(row).map_err(|e| format!("cannot encode the score row: {e}"))?;
    let path = scores_path(root);
    crate::fsutil::append_jsonl(&path, &value).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

pub(crate) fn read_rows(root: &Path) -> Vec<ScoreRow> {
    let text = std::fs::read_to_string(scores_path(root)).unwrap_or_default();
    text.lines().filter_map(|line| serde_json::from_str::<ScoreRow>(line).ok()).collect()
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Label {
    pub value: String,
    pub description: String,
    pub score: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Scorer {
    pub id: String,
    pub scope: Vec<String>,
    pub labels: Vec<Label>,
    pub passing_score: f64,
    pub sampling_rate: f64,
    pub self_improvement: bool,
    pub rubric_sha: String,
}

impl Scorer {
    pub(crate) fn label(&self, value: &str) -> Option<&Label> {
        self.labels.iter().find(|l| l.value == value)
    }

    pub(crate) fn passes(&self, score: f64) -> bool {
        score >= self.passing_score
    }
}

pub(crate) fn rubric_sha(bytes: &[u8]) -> String {
    let mut hex = crate::devtools::sha256_hex(bytes);
    hex.truncate(RUBRIC_SHA_HEX);
    hex
}

pub(crate) fn scorers_dir(root: &Path) -> PathBuf {
    root.join(".bee").join("scorers")
}

fn id_is_safe(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

#[derive(Debug)]
enum Item {
    Scalar(String),
    Map(BTreeMap<String, String>),
}

#[derive(Debug)]
enum Node {
    Scalar(String),
    List(Vec<Item>),
}

fn unquote(text: &str) -> String {
    let t = text.trim();
    for q in ['"', '\''] {
        if t.len() >= 2 && t.starts_with(q) && t.ends_with(q) {
            return t[1..t.len() - 1].to_string();
        }
    }
    t.to_string()
}

fn split_pair(text: &str) -> Option<(String, String)> {
    let (key, rest) = text.split_once(':')?;
    let key = key.trim();
    (!key.is_empty() && !key.contains(char::is_whitespace)).then(|| (key.to_string(), unquote(rest)))
}

fn split_front(text: &str) -> Option<&str> {
    let rest = text.strip_prefix("---\n").or_else(|| text.strip_prefix("---\r\n"))?;
    let mut offset = 0usize;
    for line in rest.split_inclusive('\n') {
        if line.trim_end_matches(['\n', '\r']) == "---" {
            return Some(&rest[..offset]);
        }
        offset += line.len();
    }
    None
}

fn parse_front(front: &str) -> Result<BTreeMap<String, Node>, String> {
    let mut out: BTreeMap<String, Node> = BTreeMap::new();
    let mut open: Option<String> = None;
    for raw in front.lines() {
        let line = raw.trim_end();
        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = line.len() - trimmed.len();
        if indent == 0 {
            let (key, rest) = split_pair(trimmed).ok_or_else(|| format!("cannot read frontmatter line `{trimmed}`"))?;
            if rest.is_empty() {
                out.insert(key.clone(), Node::List(Vec::new()));
                open = Some(key);
            } else if let Some(inner) = rest.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
                let items = inner.split(',').map(unquote).filter(|s| !s.is_empty()).map(Item::Scalar).collect();
                out.insert(key, Node::List(items));
                open = None;
            } else {
                out.insert(key, Node::Scalar(rest));
                open = None;
            }
            continue;
        }
        let Some(Node::List(items)) = open.as_ref().and_then(|k| out.get_mut(k)) else {
            return Err(format!("unexpected indented frontmatter line `{trimmed}`"));
        };
        if let Some(content) = trimmed.strip_prefix("- ") {
            match split_pair(content).filter(|_| !content.starts_with(['"', '\''])) {
                Some((k, v)) => items.push(Item::Map(BTreeMap::from([(k, v)]))),
                None => items.push(Item::Scalar(unquote(content))),
            }
        } else if let (Some(Item::Map(map)), Some((k, v))) = (items.last_mut(), split_pair(trimmed)) {
            map.insert(k, v);
        } else {
            return Err(format!("cannot read frontmatter line `{trimmed}`"));
        }
    }
    Ok(out)
}

fn scalar(map: &BTreeMap<String, Node>, key: &str) -> Result<String, String> {
    match map.get(key) {
        Some(Node::Scalar(s)) => Ok(s.clone()),
        _ => Err(format!("frontmatter has no `{key}`")),
    }
}

fn number(map: &BTreeMap<String, Node>, key: &str) -> Result<f64, String> {
    let n: f64 = scalar(map, key)?.parse().map_err(|_| format!("`{key}` is not a number"))?;
    if (0.0..=1.0).contains(&n) {
        Ok(n)
    } else {
        Err(format!("`{key}` must be between 0 and 1"))
    }
}

impl Scorer {
    pub(crate) fn parse(bytes: &[u8]) -> Result<Scorer, String> {
        let text = std::str::from_utf8(bytes).map_err(|_| "the scorer file is not UTF-8".to_string())?;
        let front = split_front(text).ok_or_else(|| "the scorer file has no frontmatter".to_string())?;
        let map = parse_front(front)?;
        let id = scalar(&map, "id")?;
        let fail = |why: String| format!("scorer {id}: {why}");
        let scope: Vec<String> = match map.get("scope") {
            Some(Node::List(items)) => items
                .iter()
                .filter_map(|i| if let Item::Scalar(s) = i { Some(s.clone()) } else { None })
                .collect(),
            Some(Node::Scalar(s)) => vec![s.clone()],
            None => Vec::new(),
        };
        if scope.is_empty() {
            return Err(fail("`scope` names no role".to_string()));
        }
        let Some(Node::List(items)) = map.get("labels") else {
            return Err(fail("frontmatter has no `labels`".to_string()));
        };
        let mut labels = Vec::new();
        for item in items {
            let Item::Map(m) = item else { return Err(fail("a label is not a mapping".to_string())) };
            let field = |k: &str| m.get(k).cloned().ok_or_else(|| fail(format!("a label has no `{k}`")));
            let score: f64 = field("score")?.parse().map_err(|_| fail("a label score is not a number".to_string()))?;
            if !(0.0..=1.0).contains(&score) {
                return Err(fail("a label score must be between 0 and 1".to_string()));
            }
            let value = field("value")?;
            if labels.iter().any(|l: &Label| l.value == value) {
                return Err(fail(format!("label `{value}` appears twice")));
            }
            labels.push(Label { value, description: field("description")?, score });
        }
        let passing_score = number(&map, "passing_score").map_err(fail)?;
        let sampling_rate = number(&map, "sampling_rate").map_err(fail)?;
        let self_improvement = match map.get("self_improvement") {
            None => false,
            Some(Node::Scalar(s)) if s == "true" || s == "false" => s == "true",
            _ => return Err(fail("`self_improvement` must be true or false".to_string())),
        };
        let scorer = Scorer {
            id: id.clone(),
            scope,
            labels,
            passing_score,
            sampling_rate,
            self_improvement,
            rubric_sha: rubric_sha(bytes),
        };
        let has_gap_label = scorer.label(INSUFFICIENT).is_some_and(|l| l.score == passing_score);
        if !has_gap_label {
            return Err(fail(format!("no {INSUFFICIENT} label at the passing score")));
        }
        Ok(scorer)
    }

    pub(crate) fn load(root: &Path, id: &str) -> Result<Scorer, String> {
        let unknown = || format!("unknown scorer `{id}`: there is no .bee/scorers/{id}.md");
        if !id_is_safe(id) {
            return Err(unknown());
        }
        let bytes = std::fs::read(scorers_dir(root).join(format!("{id}.md"))).map_err(|_| unknown())?;
        let scorer = Scorer::parse(&bytes)?;
        if scorer.id != id {
            return Err(format!("scorer file {id}.md names id `{}`", scorer.id));
        }
        Ok(scorer)
    }
}

pub(crate) struct L1Input<'a> {
    pub subject: &'a str,
    pub label: &'a str,
    pub reason: &'a str,
    pub model: &'a str,
    pub run: &'a str,
    pub calibration: bool,
    pub ts: &'a str,
}

pub(crate) fn l1_row(scorer: &Scorer, input: &L1Input) -> Result<ScoreRow, String> {
    let label = scorer.label(input.label).ok_or_else(|| {
        let known: Vec<&str> = scorer.labels.iter().map(|l| l.value.as_str()).collect();
        format!("scorer {} has no label `{}`; labels: {}", scorer.id, input.label, known.join(", "))
    })?;
    if input.reason.trim().is_empty() {
        return Err("the reason is empty".to_string());
    }
    if input.subject.trim().is_empty() {
        return Err("the subject is empty".to_string());
    }
    if input.model.trim().is_empty() {
        return Err("the model is empty".to_string());
    }
    Ok(ScoreRow {
        schema: SCHEMA.to_string(),
        ts: input.ts.to_string(),
        layer: Layer::L1,
        check: scorer.id.clone(),
        scope: Scope::Cell,
        subject: input.subject.to_string(),
        feature: None,
        label: label.value.clone(),
        score: label.score,
        passed: scorer.passes(label.score),
        reason: input.reason.trim().to_string(),
        rubric_sha: Some(scorer.rubric_sha.clone()),
        model: Some(input.model.to_string()),
        run: input.run.to_string(),
        calibration: input.calibration,
    })
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct CalibrationRow {
    pub cell: String,
    pub label: String,
    pub by: String,
    pub ts: String,
}

pub(crate) fn calibration_path(root: &Path, scorer: &str) -> PathBuf {
    scorers_dir(root).join(scorer).join("calibration.jsonl")
}

pub(crate) fn calibration_row(scorer: &Scorer, cell: &str, label: &str, by: &str, ts: &str) -> Result<CalibrationRow, String> {
    if scorer.label(label).is_none() {
        let known: Vec<&str> = scorer.labels.iter().map(|l| l.value.as_str()).collect();
        return Err(format!("scorer {} has no label `{label}`; labels: {}", scorer.id, known.join(", ")));
    }
    if cell.trim().is_empty() {
        return Err("the cell is empty".to_string());
    }
    if by != "leader" && by != "owner" {
        return Err(format!("--by must be leader or owner, not `{by}`"));
    }
    Ok(CalibrationRow { cell: cell.to_string(), label: label.to_string(), by: by.to_string(), ts: ts.to_string() })
}

pub(crate) fn append_calibration(root: &Path, scorer: &str, row: &CalibrationRow) -> Result<(), String> {
    let value = serde_json::to_value(row).map_err(|e| format!("cannot encode the label: {e}"))?;
    let path = calibration_path(root, scorer);
    crate::fsutil::append_jsonl(&path, &value).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

pub(crate) fn read_calibration(root: &Path, scorer: &str) -> Vec<CalibrationRow> {
    let text = std::fs::read_to_string(calibration_path(root, scorer)).unwrap_or_default();
    text.lines().filter_map(|line| serde_json::from_str::<CalibrationRow>(line).ok()).collect()
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CalibrationStatus {
    pub scorer: String,
    pub rubric_sha: String,
    pub labeled: usize,
    pub scored: usize,
    pub agree: usize,
    pub false_fail: usize,
    pub owner_labels: usize,
    pub calibrated: bool,
}

impl CalibrationStatus {
    pub(crate) fn to_json(&self) -> Value {
        serde_json::json!({
            "scorer": self.scorer,
            "rubric_sha": self.rubric_sha,
            "labeled": self.labeled,
            "scored": self.scored,
            "agree": self.agree,
            "false_fail": self.false_fail,
            "owner_labels": self.owner_labels,
            "calibrated": self.calibrated,
            "status": if self.calibrated { "calibrated" } else { "uncalibrated" },
        })
    }
}

pub(crate) fn calibration_status(scorer: &Scorer, labels: &[CalibrationRow], scores: &[ScoreRow]) -> CalibrationStatus {
    let mut newest: BTreeMap<&str, &CalibrationRow> = BTreeMap::new();
    for row in labels {
        newest.insert(row.cell.as_str(), row);
    }
    let mut scored = 0;
    let mut agree = 0;
    let mut false_fail = 0;
    for (cell, labeled) in &newest {
        let current = scores.iter().rev().find(|s| {
            s.layer == Layer::L1
                && s.calibration
                && s.check == scorer.id
                && s.subject == *cell
                && s.rubric_sha.as_deref() == Some(scorer.rubric_sha.as_str())
        });
        let Some(current) = current else { continue };
        scored += 1;
        if current.label == labeled.label {
            agree += 1;
        }
        let labeled_passing = scorer.label(&labeled.label).is_some_and(|l| scorer.passes(l.score));
        if labeled_passing && !current.passed {
            false_fail += 1;
        }
    }
    CalibrationStatus {
        scorer: scorer.id.clone(),
        rubric_sha: scorer.rubric_sha.clone(),
        labeled: newest.len(),
        scored,
        agree,
        false_fail,
        owner_labels: newest.values().filter(|r| r.by == "owner").count(),
        calibrated: scored >= CALIBRATION_LABELED && agree >= CALIBRATION_AGREE && false_fail <= CALIBRATION_FALSE_FAIL,
    }
}

pub(crate) fn score_blocks(text: &str) -> Result<Vec<String>, String> {
    let mut blocks = Vec::new();
    let mut open: Option<Vec<&str>> = None;
    for line in text.lines() {
        let trimmed = line.trim();
        match open.as_mut() {
            Some(body) if trimmed == "```" => {
                blocks.push(body.join("\n"));
                open = None;
            }
            Some(body) => body.push(line),
            None => {
                let info: Vec<&str> = trimmed.strip_prefix("```").map(|r| r.split_whitespace().collect()).unwrap_or_default();
                if info == ["json", "score"] {
                    open = Some(Vec::new());
                }
            }
        }
    }
    if open.is_some() {
        return Err("a json score block is never closed".to_string());
    }
    Ok(blocks)
}
