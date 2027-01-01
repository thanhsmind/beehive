use super::*;
use crate::fsutil::{ensure_dir, write_json_atomic};
use crate::verbs::test_inputs::{is_input, recorded, Content};
use crate::verbs::test_impact::input_globs;
use crate::verbs::test_runner::{checkout_head, posix_shell, spawn_command, tests_run};
use crate::verbs::worktree::run_git;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

const ZERO_TESTS_EXCERPT: &str = "bee test: this command ran 0 tests, so it proves nothing — fix the filter in the verify of the cell";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct CellRun {
    pub(crate) cell: String,
    pub(crate) command: String,
    pub(crate) green: bool,
    pub(crate) exit: Option<i64>,
    pub(crate) ran_at: String,
    pub(crate) duration_ms: u64,
    pub(crate) checkout: String,
    pub(crate) head: Option<String>,
    #[serde(flatten, with = "recorded")]
    pub(crate) content: Option<Content>,
    pub(crate) inputs_changed: Vec<String>,
    pub(crate) target_dir: Option<String>,
    pub(crate) tests_run: Option<u64>,
    pub(crate) failure_excerpt: Option<String>,
}

fn run_path(control: &Path, id: &str) -> PathBuf {
    control.join(".bee").join("logs").join("cell-runs").join(format!("{id}.json"))
}

fn read_run(control: &Path, id: &str) -> Option<CellRun> {
    let text = std::fs::read_to_string(run_path(control, id)).ok()?;
    serde_json::from_str::<CellRun>(&text).ok().filter(|run| run.cell == id)
}

fn write_run(control: &Path, run: &CellRun) -> std::io::Result<()> {
    let path = run_path(control, &run.cell);
    if let Some(dir) = path.parent() {
        ensure_dir(dir)?;
    }
    write_json_atomic(&path, &serde_json::to_value(run)?)
}

fn canonical(path: &Path) -> String {
    dunce::canonicalize(path).unwrap_or_else(|_| path.to_path_buf()).to_string_lossy().into_owned()
}

fn cell_files(files: &[Value]) -> Vec<String> {
    files
        .iter()
        .filter_map(Value::as_str)
        .map(normalize_cell_path)
        .filter(|file| !file.is_empty())
        .collect()
}

pub(crate) fn execute(control: &Path, checkout: &Path, id: &str) -> Result<CellRun, String> {
    let cell = read_cell(control, id)
        .map_err(|_| format!("bee test --cell: cell \"{id}\" cannot be read"))?
        .ok_or_else(|| format!("bee test --cell: cell \"{id}\" not found"))?;
    let command = cell.get("verify").and_then(Value::as_str).map(str::trim).unwrap_or("");
    if command.is_empty() {
        return Err(format!("bee test --cell: cell \"{id}\" has no verify command"));
    }
    let files = cell_files(cell.get("files").and_then(Value::as_array).map_or(&[][..], Vec::as_slice));
    let shell = posix_shell().ok_or("bee test --cell: no POSIX sh on this host")?;
    let ran_at = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string();
    let start = Content::of(checkout);
    let spawned = spawn_command(checkout, shell, command, ZERO_TESTS_EXCERPT);
    let content = start.and_then(|start| {
        let globs = input_globs(&crate::state::read_config_raw(checkout));
        let mut changed = start.changed_at_end(checkout, &globs)?;
        changed.retain(|path| files.iter().any(|file| Path::new(path).starts_with(file)));
        Ok((start, changed))
    });
    let (content, inputs_changed) = match content {
        Ok((content, changed)) => (Some(content), changed),
        Err(cause) => {
            eprintln!("content tree: unknown — {cause}; this record backs no cap");
            (None, Vec::new())
        }
    };
    let run = CellRun {
        cell: id.to_string(),
        command: command.to_string(),
        green: spawned.passed && inputs_changed.is_empty(),
        exit: spawned.exit,
        ran_at,
        duration_ms: spawned.duration_ms,
        checkout: canonical(checkout),
        head: checkout_head(checkout),
        content,
        inputs_changed,
        target_dir: std::env::var("CARGO_TARGET_DIR").ok(),
        tests_run: tests_run(&spawned.output),
        failure_excerpt: spawned.failure_excerpt,
    };
    write_run(control, &run).map_err(|e| format!("bee test --cell: the run record cannot be written: {e}"))?;
    Ok(run)
}

pub(crate) fn report(run: &CellRun) -> (Map<String, Value>, String) {
    let Ok(Value::Object(result)) = serde_json::to_value(run) else { return Default::default() };
    let mark = if run.green { "✓" } else { "✗" };
    let mut lines = vec![format!("{mark} {} ({} ms)", run.command, run.duration_ms)];
    lines.extend(run.failure_excerpt.clone());
    if !run.inputs_changed.is_empty() {
        lines.push(format!("✗ cell files changed during the run: {}", run.inputs_changed.join(", ")));
    }
    lines.push(if run.green {
        format!("next: green — cap cell {} with this verify as the proof command", run.cell)
    } else {
        format!("next: fix the red, then bee test --cell {}", run.cell)
    });
    (result, lines.join("\n"))
}

pub(crate) fn judge(
    run: Option<&CellRun>,
    verify: &str,
    checkout: &str,
    committed_files_equal: Result<(), String>,
) -> Result<(), String> {
    let Some(run) = run else { return Err("no run record backs this pass".to_string()) };
    if run.command.trim() != verify.trim() {
        return Err(format!("the run record is of another command, \"{}\"", run.command));
    }
    if run.checkout != checkout {
        return Err(format!("the run record is of another checkout, {} and not {checkout}", run.checkout));
    }
    if run.tests_run == Some(0) {
        return Err("the recorded run ran zero tests".to_string());
    }
    if !run.inputs_changed.is_empty() {
        return Err(format!("cell files changed during the recorded run: {}", run.inputs_changed.join(", ")));
    }
    if !run.green {
        return Err("the recorded run is red".to_string());
    }
    if run.content.is_none() {
        return Err("the recorded run cannot name the content that ran".to_string());
    }
    committed_files_equal
}

fn trailer_inputs(checkout: &Path, commit: &str, impact: &[String]) -> Result<Vec<String>, String> {
    let out = run_git(checkout, &["diff-tree", "-r", "--root", "--no-commit-id", "--no-renames", "--name-only", "-z", commit]);
    if out.status != Some(0) {
        return Err(format!("the files of the trailer commit cannot be read: {}", out.fail_text()));
    }
    let listing = out.stdout.unwrap_or_default();
    Ok(listing.split('\0').filter(|path| !path.is_empty() && is_input(path, impact)).map(str::to_string).collect())
}

fn committed_files_equal(
    checkout: &Path,
    content: &Content,
    id: &str,
    files: &[String],
    impact: &[String],
) -> Result<(), String> {
    let commits = cell_commits(checkout, id).unwrap_or_default();
    if commits.is_empty() && files.is_empty() {
        return Err("there is no listed file and no commit with the cell trailer to compare with the recorded run".to_string());
    }
    let mut paths = files.to_vec();
    for commit in &commits {
        paths.extend(trailer_inputs(checkout, commit, impact)?);
    }
    let differ = content
        .differs_in_paths(checkout, commits.first().map_or("HEAD", String::as_str), &paths)
        .map_err(|cause| format!("the cell files cannot be compared with the recorded run: {cause}"))?;
    if differ.is_empty() {
        return Ok(());
    }
    Err(format!("cell files changed since the recorded run or are not committed: {}", differ.join(", ")))
}

pub(crate) fn cap_run_proof(
    control: &Path,
    feature: Option<&str>,
    id: &str,
    verify: &str,
    files: &[Value],
) -> Result<Value, String> {
    let checkout = commit_trailer_history_root(control, feature);
    let run = read_run(control, id);
    let equal = match run.as_ref().and_then(|r| r.content.as_ref()) {
        Some(content) => {
            let mut impact = input_globs(&crate::state::read_config_raw(control));
            impact.extend(input_globs(&crate::state::read_config_raw(&checkout)));
            committed_files_equal(&checkout, content, id, &cell_files(files), &impact)
        }
        None => Ok(()),
    };
    judge(run.as_ref(), verify, &canonical(&checkout), equal)?;
    Ok(run.map_or(Value::Null, |r| {
        let tree = r.content.as_ref().map(Content::tree);
        json!({"ran_at": r.ran_at, "checkout": r.checkout, "inputs_tree": tree, "tests_run": r.tests_run})
    }))
}

fn evidence_paths(reason: &str) -> Vec<&str> {
    let named = match live_proof_path(reason) {
        Some(path) => vec![path],
        None => reason
            .split_whitespace()
            .map(|token| token.trim_matches([',', ';', ':', '(', ')', '"', '\'', '`']).trim_end_matches('.'))
            .filter(|token| token.contains("evidence/"))
            .collect(),
    };
    named.into_iter().filter(|path| !proof_path_is_url(path)).collect()
}

pub(crate) fn missing_evidence<'a>(bases: &[PathBuf], reason: &'a str) -> Option<&'a str> {
    evidence_paths(reason).into_iter().find(|path| {
        !bases
            .iter()
            .any(|base| std::fs::metadata(base.join(path)).is_ok_and(|meta| meta.is_file() && meta.len() > 0))
    })
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use crate::verbs::test_inputs::tests::{git, repo, write};
    use serde_json::json;

    fn flags(id: &str, verify: &str) -> CapFlags {
        let report = json!({"outcome": "done", "tests": format!("{verify} — green:unit — touched a.rs"), "deviations": []});
        CapFlags {
            id: id.to_string(),
            outcome: Some("done".to_string()),
            friction: None,
            files_changed: vec![json!("a.rs")],
            deviations: Vec::new(),
            deviation: None,
            override_reason: String::new(),
            session_flag: None,
            force_ownership: false,
            commit_pending: None,
            inline_reason: None,
            mistake: None,
            fix_at: None,
            no_mistakes: true,
            knowledge_used: None,
            no_knowledge_used: true,
            principle_used: None,
            no_principle_used: true,
            knowledge_wrong: None,
            report: Some(report.to_string()),
            sync_ack: Some("fixture".to_string()),
            from_job: None,
            proof_result: None,
            proof_reason: None,
        }
    }

    #[test]
    fn cell_run_is_needed_for_a_unit_cap() {
        let dir = repo(&[("a.rs", "one"), (".gitignore", ".bee/\n")]);
        let root = dir.path();
        let cell = json!({"id": "c-1", "feature": "f", "title": "t", "lane": "tiny", "status": "claimed", "verify": "echo ok", "files": ["a.rs"], "trace": {}});
        write(root, ".bee/cells/c-1.json", &cell.to_string());
        let refused = cap_cell_from_flags(root, &flags("c-1", "echo ok"), false);
        let text = match refused {
            Err(Fail::Thrown(text)) => text,
            Ok(cell) => panic!("capped without a run record: {}", cell["status"]),
            Err(_) => panic!("delegated"),
        };
        assert!(text.contains("bee test --cell c-1"), "{text}");
    }

    fn run() -> super::CellRun {
        super::CellRun {
            cell: "c-1".into(),
            command: "echo ok".into(),
            green: true,
            exit: Some(0),
            ran_at: "t".into(),
            duration_ms: 1,
            checkout: "/w".into(),
            head: None,
            content: super::Content::from_fields(&json!({"inputs_tree": "abc"})),
            inputs_changed: Vec::new(),
            target_dir: None,
            tests_run: Some(2),
            failure_excerpt: None,
        }
    }

    #[test]
    fn cell_run_judge_names_the_reason_of_each_refusal() {
        let why = |edit: fn(&mut super::CellRun), equal: Result<(), String>| {
            let mut record = run();
            edit(&mut record);
            super::judge(Some(&record), "echo ok", "/w", equal).err().unwrap_or_default()
        };
        assert_eq!(why(|_| {}, Ok(())), "");
        assert!(why(|r| r.command = "true".into(), Ok(())).contains("another command"));
        assert!(why(|r| r.checkout = "/other".into(), Ok(())).contains("another checkout"));
        assert!(why(|r| r.green = false, Ok(())).contains("is red"));
        assert!(why(|r| { r.green = false; r.tests_run = Some(0) }, Ok(())).contains("zero tests"));
        assert!(why(|r| r.inputs_changed = vec!["a.rs".into()], Ok(())).contains("a.rs"));
        assert!(why(|r| r.content = None, Ok(())).contains("content"));
        assert!(why(|_| {}, Err("differs".into())).contains("differs"));
        assert!(super::judge(None, "echo ok", "/w", Ok(())).is_err());
    }

    #[test]
    fn cell_run_true_record_caps_and_only_a_cell_file_voids_it() {
        let dir = repo(&[("a.rs", "one"), ("other.rs", "one"), (".gitignore", ".bee/\n")]);
        let root = dir.path();
        let verify = "echo other >> other.rs && echo ok";
        let cell = json!({"id": "c-1", "feature": "f", "title": "t", "lane": "tiny", "status": "claimed", "verify": verify, "files": ["a.rs"], "trace": {}});
        write(root, ".bee/cells/c-1.json", &cell.to_string());

        let record = super::execute(root, root, "c-1").unwrap();
        assert!(record.green && record.inputs_changed.is_empty(), "{record:?}");

        write(root, "a.rs", "two");
        git(root, &["commit", "-qm", "two", "a.rs"]);
        let text = match cap_cell_from_flags(root, &flags("c-1", verify), false) {
            Err(Fail::Thrown(text)) => text,
            _ => panic!("a changed cell file kept its record"),
        };
        assert!(text.contains("a.rs") && text.contains("bee test --cell c-1"), "{text}");

        write(root, "a.rs", "one");
        git(root, &["commit", "-qm", "back", "a.rs"]);
        let Ok(capped) = cap_cell_from_flags(root, &flags("c-1", verify), false) else { panic!("refused") };
        assert_eq!(capped["status"], "capped");
        assert_eq!(capped["trace"]["proof_run"]["inputs_tree"], json!(record.content.as_ref().map(super::Content::tree)));
    }

    #[test]
    fn cell_run_ignored_config_cap_compares_the_trailer_commit_for_a_short_list() {
        let dir = repo(&[("a.rs", "one"), ("b.rs", "one"), (".gitignore", ".bee/\n")]);
        let root = dir.path();
        let cell = json!({"id": "c-1", "verify": "echo ok", "files": []});
        write(root, ".bee/cells/c-1.json", &cell.to_string());
        super::execute(root, root, "c-1").unwrap();
        let cap = |files: &[serde_json::Value]| super::cap_run_proof(root, None, "c-1", "echo ok", files);

        assert!(cap(&[]).unwrap_err().contains("no listed file"));

        write(root, "a.rs", "two");
        git(root, &["commit", "-qm", "two\n\ncell: c-1", "a.rs"]);
        for files in [&[][..], &[json!("b.rs")][..]] {
            assert!(cap(files).unwrap_err().contains("a.rs"), "{files:?}");
        }
    }

    #[test]
    fn cell_run_cap_compares_the_files_of_every_commit_of_the_cell() {
        let dir = repo(&[("f.rs", "one"), ("g.rs", "one"), (".gitignore", ".bee/\n")]);
        let root = dir.path();
        let cell = json!({"id": "c-1", "verify": "echo ok", "files": []});
        write(root, ".bee/cells/c-1.json", &cell.to_string());
        let cap = || super::cap_run_proof(root, None, "c-1", "echo ok", &[json!("g.rs")]);
        let commit = |file: &str| git(root, &["commit", "-qm", "round\n\ncell: c-1", file]);

        write(root, "f.rs", "two");
        write(root, "g.rs", "two");
        super::execute(root, root, "c-1").unwrap();
        commit("f.rs");
        commit("g.rs");
        assert!(cap().is_ok(), "{:?}", cap());

        write(root, "g.rs", "three");
        super::execute(root, root, "c-1").unwrap();
        write(root, "f.rs", "untested");
        commit("f.rs");
        commit("g.rs");
        let refused = cap().expect_err("an untested file of an older commit hid behind a short list");
        assert!(refused.contains("f.rs"), "{refused}");
    }

    #[test]
    fn cell_run_live_evidence_must_exist_and_hold_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let bases = [dir.path().to_path_buf()];
        write(dir.path(), "docs/history/f/evidence/empty.txt", "");
        write(dir.path(), "out/full.txt", "x");
        let missing = |reason: &str| super::missing_evidence(&bases, reason).is_some();
        assert!(missing("f@cli — out/none.txt"));
        assert!(missing("f@cli — docs/history/f/evidence/empty.txt"));
        assert!(missing("saved in docs/history/f/evidence/none.txt."));
        assert!(!missing("f@cli — out/full.txt"));
        assert!(!missing("f@cli — https://example.test/run"));
    }
}
