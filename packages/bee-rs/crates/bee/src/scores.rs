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
        let passing_score = number(&map, "passing_score").map_err(&fail)?;
        let sampling_rate = number(&map, "sampling_rate").map_err(&fail)?;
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

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = "---\nid: test-quality\nscope: [test]\nlabels:\n  - value: good\n    description: every new test catches a regression\n    score: 1\n  - value: weak\n    description: \"some tests catch nothing: they only restate the code\"\n    score: 0\n  - value: insufficient_evidence\n    description: the evidence does not show enough to grade\n    score: 1\npassing_score: 1\nsampling_rate: 0.5\nself_improvement: false\n---\nGrade the cell. Give a 1-3 sentence reason.\n";

    fn fixture(passing_label_score: &str) -> String {
        FIXTURE.replace("description: the evidence does not show enough to grade\n    score: 1", &format!("description: the evidence does not show enough to grade\n    score: {passing_label_score}"))
    }

    fn scorer() -> Scorer {
        Scorer::parse(FIXTURE.as_bytes()).unwrap()
    }

    fn l1(subject: &str, label: &str, scorer: &Scorer, calibration: bool) -> ScoreRow {
        l1_row(
            scorer,
            &L1Input { subject, label, reason: "r", model: "m", run: "cal", calibration, ts: "2026-12-13T00:00:00.000Z" },
        )
        .unwrap()
    }

    fn label_row(cell: &str, label: &str, by: &str) -> CalibrationRow {
        CalibrationRow { cell: cell.to_string(), label: label.to_string(), by: by.to_string(), ts: "t".to_string() }
    }

    #[test]
    fn scores_scorer_file_parses_into_its_fields_and_the_rubric_sha_is_twelve_hex_of_the_bytes() {
        let s = scorer();
        assert_eq!(s.id, "test-quality");
        assert_eq!(s.scope, vec!["test"]);
        assert_eq!(s.labels.len(), 3);
        assert_eq!(s.label("weak").unwrap().score, 0.0);
        assert_eq!(s.label("weak").unwrap().description, "some tests catch nothing: they only restate the code");
        assert_eq!(s.passing_score, 1.0);
        assert_eq!(s.sampling_rate, 0.5);
        assert!(!s.self_improvement);
        let mut full = crate::devtools::sha256_hex(FIXTURE.as_bytes());
        full.truncate(12);
        assert_eq!(s.rubric_sha, full);
        assert_eq!(s.rubric_sha.len(), 12);
    }

    #[test]
    fn scores_scorer_file_takes_a_block_scope_list() {
        let text = FIXTURE.replace("scope: [test]", "scope:\n  - code\n  - test");
        assert_eq!(Scorer::parse(text.as_bytes()).unwrap().scope, vec!["code", "test"]);
    }

    #[test]
    fn scores_scorer_file_without_the_gap_label_at_the_passing_score_is_refused_by_name() {
        let wrong_score = fixture("0");
        let err = Scorer::parse(wrong_score.as_bytes()).unwrap_err();
        assert!(err.contains("test-quality") && err.contains("insufficient_evidence"), "{err}");
        let missing = FIXTURE.replace("insufficient_evidence", "unsure");
        let err = Scorer::parse(missing.as_bytes()).unwrap_err();
        assert!(err.contains("test-quality") && err.contains("insufficient_evidence"), "{err}");
    }

    #[test]
    fn scores_scorer_file_refuses_a_bad_shape() {
        for text in [
            "no frontmatter".to_string(),
            FIXTURE.replace("passing_score: 1", "passing_score: high"),
            FIXTURE.replace("sampling_rate: 0.5", "sampling_rate: 1.5"),
            FIXTURE.replace("scope: [test]", "scope: []"),
            FIXTURE.replace("self_improvement: false", "self_improvement: maybe"),
            FIXTURE.replace("value: weak", "value: good"),
        ] {
            assert!(Scorer::parse(text.as_bytes()).is_err(), "{text}");
        }
    }

    #[test]
    fn scores_rubric_edit_changes_the_rubric_sha() {
        let edited = FIXTURE.replace("1-3 sentence", "2-4 sentence");
        assert_ne!(Scorer::parse(edited.as_bytes()).unwrap().rubric_sha, scorer().rubric_sha);
    }

    #[test]
    fn scores_load_reads_the_scorer_file_and_refuses_unknown_and_unsafe_ids() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(scorers_dir(tmp.path())).unwrap();
        std::fs::write(scorers_dir(tmp.path()).join("test-quality.md"), FIXTURE).unwrap();
        assert_eq!(Scorer::load(tmp.path(), "test-quality").unwrap().id, "test-quality");
        for id in ["nope", "../scorers/test-quality", ""] {
            let err = Scorer::load(tmp.path(), id).unwrap_err();
            assert!(err.contains("unknown scorer"), "{err}");
        }
    }

    #[test]
    fn scores_row_serializes_with_typed_layer_and_scope_and_appends_one_line() {
        let tmp = tempfile::tempdir().unwrap();
        let row = l1("c-1", "good", &scorer(), false);
        append(tmp.path(), &row).unwrap();
        let text = std::fs::read_to_string(scores_path(tmp.path())).unwrap();
        assert_eq!(text.lines().count(), 1);
        let v: Value = serde_json::from_str(text.lines().next().unwrap()).unwrap();
        assert_eq!(v["schema"], "bee-score/1");
        assert_eq!(v["layer"], "L1");
        assert_eq!(v["scope"], "cell");
        assert_eq!(v["check"], "test-quality");
        assert_eq!(v["calibration"], false);
        assert_eq!(read_rows(tmp.path()), vec![row]);
    }

    #[test]
    fn scores_l1_row_takes_the_score_from_the_label_and_passed_from_the_passing_score() {
        let s = scorer();
        let good = l1("c-1", "good", &s, false);
        assert_eq!((good.score, good.passed), (1.0, true));
        let weak = l1("c-1", "weak", &s, false);
        assert_eq!((weak.score, weak.passed), (0.0, false));
        assert_eq!(weak.rubric_sha.as_deref(), Some(s.rubric_sha.as_str()));
        let gap = l1("c-1", "insufficient_evidence", &s, false);
        assert!(gap.passed);
    }

    #[test]
    fn scores_l1_row_refuses_an_unknown_label_and_an_empty_reason() {
        let s = scorer();
        let base = L1Input { subject: "c", label: "good", reason: "r", model: "m", run: "x", calibration: false, ts: "t" };
        assert!(l1_row(&s, &L1Input { label: "great", ..base }).unwrap_err().contains("no label `great`"));
        assert!(l1_row(&s, &L1Input { reason: "  ", ..base }).unwrap_err().contains("reason"));
    }

    #[test]
    fn scores_calibration_row_refuses_an_unknown_label_and_a_bad_by() {
        let s = scorer();
        assert!(calibration_row(&s, "c-1", "great", "leader", "t").is_err());
        assert!(calibration_row(&s, "c-1", "good", "robot", "t").is_err());
        assert!(calibration_row(&s, "", "good", "leader", "t").is_err());
        assert_eq!(calibration_row(&s, "c-1", "good", "owner", "t").unwrap().by, "owner");
    }

    fn cells(n: usize) -> Vec<String> {
        (0..n).map(|i| format!("c-{i}")).collect()
    }

    fn status_for(agree: usize, false_fail: usize, total: usize) -> CalibrationStatus {
        let s = scorer();
        let mut labels = Vec::new();
        let mut scores = Vec::new();
        for (i, cell) in cells(total).iter().enumerate() {
            labels.push(label_row(cell, "good", if i == 0 { "owner" } else { "leader" }));
            let given = if i < agree {
                "good"
            } else if i < agree + false_fail {
                "weak"
            } else {
                "insufficient_evidence"
            };
            scores.push(l1(cell, given, &s, true));
        }
        calibration_status(&s, &labels, &scores)
    }

    #[test]
    fn scores_calibration_is_true_only_with_twenty_current_rows_sixteen_agreeing_and_at_most_two_false_fails() {
        let ok = status_for(16, 2, 20);
        assert_eq!((ok.labeled, ok.scored, ok.agree, ok.false_fail, ok.owner_labels), (20, 20, 16, 2, 1));
        assert!(ok.calibrated);
        assert!(!status_for(15, 2, 20).calibrated);
        assert!(!status_for(16, 3, 20).calibrated);
        assert!(!status_for(16, 2, 19).calibrated);
        assert!(status_for(20, 0, 20).calibrated);
    }

    #[test]
    fn scores_calibration_counts_a_label_without_a_row_as_labeled_not_scored() {
        let s = scorer();
        let labels: Vec<CalibrationRow> = cells(5).iter().map(|c| label_row(c, "good", "leader")).collect();
        let scores = vec![l1("c-0", "good", &s, true)];
        let st = calibration_status(&s, &labels, &scores);
        assert_eq!((st.labeled, st.scored, st.agree), (5, 1, 1));
        assert!(!st.calibrated);
    }

    #[test]
    fn scores_calibration_ignores_non_calibration_rows_other_scorers_and_old_rubrics() {
        let s = scorer();
        let labels = vec![label_row("c-0", "good", "leader")];
        let plain = l1("c-0", "good", &s, false);
        let mut other = l1("c-0", "good", &s, true);
        other.check = "efficiency".to_string();
        let mut old = l1("c-0", "good", &s, true);
        old.rubric_sha = Some("000000000000".to_string());
        let st = calibration_status(&s, &labels, &[plain, other, old]);
        assert_eq!((st.labeled, st.scored), (1, 0));
    }

    #[test]
    fn scores_rubric_edit_stops_the_calibration_status_counting_old_rows() {
        let s = scorer();
        let labels: Vec<CalibrationRow> = cells(20).iter().map(|c| label_row(c, "good", "leader")).collect();
        let scores: Vec<ScoreRow> = cells(20).iter().map(|c| l1(c, "good", &s, true)).collect();
        assert!(calibration_status(&s, &labels, &scores).calibrated);
        let edited = Scorer::parse(FIXTURE.replace("1-3 sentence", "2-4 sentence").as_bytes()).unwrap();
        let st = calibration_status(&edited, &labels, &scores);
        assert_eq!((st.labeled, st.scored), (20, 0));
        assert!(!st.calibrated);
    }

    #[test]
    fn scores_calibration_uses_the_newest_label_and_the_newest_row_per_cell() {
        let s = scorer();
        let labels = vec![label_row("c-0", "weak", "leader"), label_row("c-0", "good", "owner")];
        let scores = vec![l1("c-0", "weak", &s, true), l1("c-0", "good", &s, true)];
        let st = calibration_status(&s, &labels, &scores);
        assert_eq!((st.labeled, st.scored, st.agree, st.owner_labels), (1, 1, 1, 1));
    }

    #[test]
    fn scores_calibration_rows_round_trip_through_the_file() {
        let tmp = tempfile::tempdir().unwrap();
        let row = label_row("c-1", "good", "owner");
        append_calibration(tmp.path(), "test-quality", &row).unwrap();
        assert_eq!(read_calibration(tmp.path(), "test-quality"), vec![row]);
        assert!(calibration_path(tmp.path(), "test-quality").ends_with(".bee/scorers/test-quality/calibration.jsonl"));
    }

    #[test]
    fn scores_blocks_finds_every_json_score_fence_and_skips_other_fences() {
        let text = "intro\n```json score\n{\"a\":1}\n```\nmid\n```json\n{\"skip\":1}\n```\n```json score\n{\"b\":2}\n```\n";
        assert_eq!(score_blocks(text).unwrap(), vec!["{\"a\":1}".to_string(), "{\"b\":2}".to_string()]);
        assert!(score_blocks("```json score\n{}\n").is_err());
        assert!(score_blocks("nothing here").unwrap().is_empty());
    }

    fn onboarded() -> (tempfile::TempDir, PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let root = dunce::canonicalize(tmp.path()).unwrap();
        std::fs::create_dir_all(root.join(".git")).unwrap();
        std::fs::create_dir_all(root.join(".bee").join("logs")).unwrap();
        std::fs::write(root.join(".bee").join("onboarding.json"), "{}\n").unwrap();
        (tmp, root)
    }

    fn bee(root: &Path, words: &[&str]) -> std::process::Output {
        std::process::Command::new(crate::test_support::built_bee())
            .args(words)
            .env_remove("BEE_HERDING_WORKER")
            .env_remove("BEE_HERDING_JOB_ID")
            .current_dir(root)
            .output()
            .unwrap()
    }

    fn bee_json(root: &Path, words: &[&str]) -> (bool, Value) {
        let out = bee(root, words);
        let doc = serde_json::from_slice(&out.stdout).unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&out.stdout)));
        (out.status.success(), doc)
    }

    fn put_scorer(root: &Path, id: &str, text: &str) {
        std::fs::create_dir_all(scorers_dir(root)).unwrap();
        std::fs::write(scorers_dir(root).join(format!("{id}.md")), text).unwrap();
    }

    fn calibration_set(root: &Path, good_agree: usize, false_fail: usize, weak_agree: usize) {
        let s = Scorer::load(root, "test-quality").unwrap();
        for i in 0..10 {
            let cell = format!("g-{i}");
            append_calibration(root, "test-quality", &calibration_row(&s, &cell, "good", "leader", "t").unwrap()).unwrap();
            let given = if i < good_agree {
                "good"
            } else if i < good_agree + false_fail {
                "weak"
            } else {
                INSUFFICIENT
            };
            append(root, &l1(&cell, given, &s, true)).unwrap();
        }
        for i in 0..10 {
            let cell = format!("w-{i}");
            let by = if i == 0 { "owner" } else { "leader" };
            append_calibration(root, "test-quality", &calibration_row(&s, &cell, "weak", by, "t").unwrap()).unwrap();
            append(root, &l1(&cell, if i < weak_agree { "weak" } else { "good" }, &s, true)).unwrap();
        }
    }

    fn status_doc(root: &Path) -> Value {
        let (ok, doc) = bee_json(root, &["scores", "calibration", "status", "--scorer", "test-quality", "--json"]);
        assert!(ok, "{doc}");
        doc
    }

    #[test]
    fn scores_binary_calibration_status_holds_at_sixteen_agreeing_and_two_false_fails() {
        let (_tmp, root) = onboarded();
        put_scorer(&root, "test-quality", FIXTURE);
        calibration_set(&root, 8, 2, 8);
        let doc = status_doc(&root);
        assert_eq!(
            (&doc["labeled"], &doc["scored"], &doc["agree"], &doc["false_fail"], &doc["owner_labels"]),
            (&serde_json::json!(20), &serde_json::json!(20), &serde_json::json!(16), &serde_json::json!(2), &serde_json::json!(1)),
            "{doc}"
        );
        assert_eq!(doc["calibrated"], true, "{doc}");
        assert_eq!(doc["status"], "calibrated");
    }

    #[test]
    fn scores_binary_calibration_status_fails_at_fifteen_agreeing() {
        let (_tmp, root) = onboarded();
        put_scorer(&root, "test-quality", FIXTURE);
        calibration_set(&root, 8, 2, 7);
        let doc = status_doc(&root);
        assert_eq!((doc["agree"].as_u64(), doc["false_fail"].as_u64()), (Some(15), Some(2)), "{doc}");
        assert_eq!(doc["calibrated"], false, "{doc}");
        assert_eq!(doc["status"], "uncalibrated");
    }

    #[test]
    fn scores_binary_calibration_status_fails_at_three_false_fails_with_sixteen_agreeing() {
        let (_tmp, root) = onboarded();
        put_scorer(&root, "test-quality", FIXTURE);
        calibration_set(&root, 7, 3, 9);
        let doc = status_doc(&root);
        assert_eq!((doc["agree"].as_u64(), doc["false_fail"].as_u64()), (Some(16), Some(3)), "{doc}");
        assert_eq!(doc["calibrated"], false, "{doc}");
    }

    #[test]
    fn scores_binary_calibration_status_drops_to_uncalibrated_after_the_scorer_file_is_edited() {
        let (_tmp, root) = onboarded();
        put_scorer(&root, "test-quality", FIXTURE);
        calibration_set(&root, 8, 2, 8);
        let before = status_doc(&root);
        assert_eq!(before["calibrated"], true, "{before}");
        put_scorer(&root, "test-quality", &format!("{FIXTURE}Name the waste.\n"));
        let after = status_doc(&root);
        assert_ne!(after["rubric_sha"], before["rubric_sha"]);
        assert_eq!((after["labeled"].as_u64(), after["scored"].as_u64()), (Some(20), Some(0)), "{after}");
        assert_eq!(after["calibrated"], false, "{after}");
        assert_eq!(after["status"], "uncalibrated");
    }

    #[test]
    fn scores_binary_record_from_text_with_one_invalid_block_writes_no_row() {
        let (_tmp, root) = onboarded();
        put_scorer(&root, "test-quality", FIXTURE);
        let good = r#"{"scorer":"test-quality","subject":"c-1","label":"good","reason":"every test names its change"}"#;
        for bad in [
            r#"{"scorer":"test-quality","subject":"c-2","label":"great","reason":"x"}"#,
            r#"{"scorer":"test-quality","subject":"c-2","label":"good","reason":"   "}"#,
            r#"{"scorer":"test-quality","subject":"c-2","label":"good"}"#,
            "{\"scorer\": ",
        ] {
            for order in [[good, bad], [bad, good]] {
                let reply: String = order.iter().map(|b| format!("Verdict:\n```json score\n{b}\n```\n")).collect();
                let file = root.join("reply.md");
                std::fs::write(&file, reply).unwrap();
                let (ok, doc) =
                    bee_json(&root, &["scores", "record", "--from-text", file.to_str().unwrap(), "--model", "m", "--json"]);
                assert!(!ok, "{doc}");
                assert!(doc["error"].as_str().unwrap().contains("nothing was written"), "{doc}");
                assert!(!scores_path(&root).exists(), "a row was written for {bad}");
            }
        }
        std::fs::write(root.join("reply.md"), format!("```json score\n{good}\n```\n")).unwrap();
        let (ok, doc) = bee_json(&root, &["scores", "record", "--from-text", root.join("reply.md").to_str().unwrap(), "--model", "m", "--json"]);
        assert!(ok, "{doc}");
        assert_eq!(read_rows(&root).len(), 1);
    }

    fn shipped_scorers() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../../.bee/scorers")
    }

    #[test]
    fn scores_shipped_scorer_files_parse_with_their_scope_and_sampling_rate() {
        for (id, scope, rate) in [("test-quality", vec!["test"], 0.5), ("efficiency", vec!["code", "test", "docs"], 0.2)] {
            let bytes = std::fs::read(shipped_scorers().join(format!("{id}.md"))).unwrap();
            let s = Scorer::parse(&bytes).unwrap_or_else(|e| panic!("{id}: {e}"));
            assert_eq!(s.id, id);
            assert_eq!(s.scope, scope);
            assert_eq!(s.sampling_rate, rate);
            assert!(!s.self_improvement);
            assert_eq!(s.label(INSUFFICIENT).unwrap().score, s.passing_score);
            assert_eq!(s.rubric_sha, rubric_sha(&bytes));
        }
    }

    #[test]
    fn scores_binary_reports_both_shipped_scorers_uncalibrated_before_any_label() {
        let (_tmp, root) = onboarded();
        for id in ["test-quality", "efficiency"] {
            let text = std::fs::read_to_string(shipped_scorers().join(format!("{id}.md"))).unwrap();
            put_scorer(&root, id, &text);
            let (ok, doc) = bee_json(&root, &["scores", "calibration", "status", "--scorer", id, "--json"]);
            assert!(ok, "{doc}");
            assert_eq!(doc["scorer"], id);
            assert_eq!(doc["status"], "uncalibrated", "{doc}");
            assert_eq!(doc["calibrated"], false);
            assert_eq!((doc["labeled"].as_u64(), doc["scored"].as_u64()), (Some(0), Some(0)), "{doc}");
            assert_eq!(doc["rubric_sha"], rubric_sha(text.as_bytes()));
        }
        assert!(!calibration_path(&root, "test-quality").exists());
        assert!(!scores_path(&root).exists());
    }
}
