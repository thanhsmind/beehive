use crate::jsjson;
use crate::roots::{resolve_store_root_worktree, RootsWt};
use crate::verbs::record_timing;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::Path;
use std::process::{Command, ExitCode};
use std::time::Instant;

pub const SCHEMA: &str = "bee-ci-check/1";
pub const DEFAULT_REQUIRED: [&str; 2] = ["CI", "Windows"];
pub const RUNS_FILE_ENV: &str = "BEE_CI_RUNS_FILE";
pub const SOURCE_FIXTURE: &str = "fixture";
pub const SOURCE_GITHUB: &str = "github";
pub const EXIT_FAIL: u8 = 1;
pub const EXIT_USAGE: u8 = 2;
pub const EXIT_PENDING: u8 = 3;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    pub name: String,
    #[serde(default)]
    pub head_sha: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub conclusion: String,
    #[serde(default)]
    pub database_id: u64,
    #[serde(default)]
    pub event: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Green,
    Red,
    Cancelled,
    Pending,
    Missing,
    WrongSha,
}

impl Verdict {
    pub fn as_str(self) -> &'static str {
        match self {
            Verdict::Green => "green",
            Verdict::Red => "red",
            Verdict::Cancelled => "cancelled",
            Verdict::Pending => "pending",
            Verdict::Missing => "missing",
            Verdict::WrongSha => "wrong_sha",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Overall {
    Pass,
    Fail,
    Pending,
}

impl Overall {
    pub fn as_str(self) -> &'static str {
        match self {
            Overall::Pass => "pass",
            Overall::Fail => "fail",
            Overall::Pending => "pending",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub name: String,
    pub run_id: Option<u64>,
    pub head_sha: Option<String>,
    pub conclusion: Option<String>,
    pub verdict: Verdict,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub sha: String,
    pub required: Vec<String>,
    pub rows: Vec<Row>,
    pub overall: Overall,
    pub fixture: bool,
}

impl Report {
    pub fn to_json(&self) -> Value {
        let rows: Vec<Value> = self
            .rows
            .iter()
            .map(|r| {
                json!({
                    "name": r.name,
                    "run_id": r.run_id,
                    "head_sha": r.head_sha,
                    "conclusion": r.conclusion,
                    "verdict": r.verdict.as_str(),
                })
            })
            .collect();
        json!({
            "schema": SCHEMA,
            "sha": self.sha,
            "required": self.required,
            "workflows": rows,
            "verdict": self.overall.as_str(),
            "source": self.source(),
        })
    }

    pub fn source(&self) -> &'static str {
        if self.fixture { SOURCE_FIXTURE } else { SOURCE_GITHUB }
    }

    pub fn exit_code(&self) -> u8 {
        match self.overall {
            Overall::Pass => 0,
            Overall::Fail => EXIT_FAIL,
            Overall::Pending => EXIT_PENDING,
        }
    }

    pub fn failing(&self) -> Vec<String> {
        self.rows
            .iter()
            .filter(|r| r.verdict != Verdict::Green)
            .map(|r| format!("{} {}", r.name, r.verdict.as_str()))
            .collect()
    }
}

fn same_sha(a: &str, b: &str) -> bool {
    let (a, b) = (a.trim().to_ascii_lowercase(), b.trim().to_ascii_lowercase());
    !a.is_empty() && a == b
}

fn verdict_of(run: &Run) -> Verdict {
    if run.status != "completed" {
        return Verdict::Pending;
    }
    match run.conclusion.as_str() {
        "success" => Verdict::Green,
        "cancelled" => Verdict::Cancelled,
        _ => Verdict::Red,
    }
}

fn row_of(name: &str, sha: &str, runs: &[Run]) -> Row {
    let named: Vec<&Run> = runs.iter().filter(|r| r.name == name).collect();
    if named.is_empty() {
        return Row { name: name.to_string(), run_id: None, head_sha: None, conclusion: None, verdict: Verdict::Missing };
    }
    let newest_on_sha = named.iter().filter(|r| same_sha(&r.head_sha, sha)).max_by_key(|r| r.database_id);
    match newest_on_sha {
        Some(run) => Row {
            name: name.to_string(),
            run_id: Some(run.database_id),
            head_sha: Some(run.head_sha.clone()),
            conclusion: Some(run.conclusion.clone()).filter(|c| !c.is_empty()),
            verdict: verdict_of(run),
        },
        None => {
            let newest = named.iter().max_by_key(|r| r.database_id).expect("named is not empty");
            Row {
                name: name.to_string(),
                run_id: Some(newest.database_id),
                head_sha: Some(newest.head_sha.clone()),
                conclusion: Some(newest.conclusion.clone()).filter(|c| !c.is_empty()),
                verdict: Verdict::WrongSha,
            }
        }
    }
}

pub fn evaluate(sha: &str, required: &[String], runs: &[Run]) -> Report {
    let rows: Vec<Row> = required.iter().map(|name| row_of(name, sha, runs)).collect();
    let blocked = rows.iter().any(|r| matches!(r.verdict, Verdict::Red | Verdict::Cancelled | Verdict::Missing | Verdict::WrongSha));
    let pending = rows.iter().any(|r| r.verdict == Verdict::Pending);
    let overall = if required.is_empty() || blocked {
        Overall::Fail
    } else if pending {
        Overall::Pending
    } else {
        Overall::Pass
    };
    Report { sha: sha.to_string(), required: required.to_vec(), rows, overall, fixture: false }
}

pub fn parse_runs(raw: &str) -> Result<Vec<Run>, String> {
    serde_json::from_str::<Vec<Run>>(raw).map_err(|e| format!("the run list is not the `gh run list --json name,headSha,status,conclusion,databaseId,event` shape: {e}"))
}

pub fn required_from_config(config: &Value) -> Result<Vec<String>, String> {
    match config.get("ci").and_then(|c| c.get("required_workflows")) {
        None | Some(Value::Null) => Ok(DEFAULT_REQUIRED.iter().map(|s| s.to_string()).collect()),
        Some(Value::Array(items)) => {
            let names: Option<Vec<String>> = items.iter().map(|v| v.as_str().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())).collect();
            names.filter(|n| !n.is_empty()).ok_or_else(|| "config ci.required_workflows must be a non-empty list of workflow names".to_string())
        }
        Some(_) => Err("config ci.required_workflows must be a non-empty list of workflow names".to_string()),
    }
}

pub fn env_runs_file() -> Option<std::ffi::OsString> {
    std::env::var_os(RUNS_FILE_ENV).filter(|p| !p.is_empty())
}

pub fn fetch_runs(cwd: &Path, sha: &str) -> Result<Vec<Run>, String> {
    if let Some(path) = env_runs_file() {
        let raw = std::fs::read_to_string(&path).map_err(|e| format!("cannot read {}: {e}", Path::new(&path).display()))?;
        return parse_runs(&raw);
    }
    fetch_gh_runs(cwd, sha)
}

pub fn fetch_gh_runs(cwd: &Path, sha: &str) -> Result<Vec<Run>, String> {
    let out = Command::new("gh")
        .current_dir(cwd)
        .args(["run", "list", "--commit", sha, "--limit", "100", "--json", "name,headSha,status,conclusion,databaseId,event"])
        .output()
        .map_err(|e| format!("cannot run `gh run list`: {e} — install gh and run `gh auth login`"))?;
    if !out.status.success() {
        return Err(format!("`gh run list --commit {sha}` failed: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    parse_runs(&String::from_utf8_lossy(&out.stdout))
}

pub fn check_sha(cwd: &Path, sha: &str, required: &[String]) -> Result<Report, String> {
    let runs = fetch_runs(cwd, sha)?;
    let mut report = evaluate(sha, required, &runs);
    report.fixture = env_runs_file().is_some();
    Ok(report)
}

pub fn merge_mode_from_config(config: &Value) -> Result<MergeMode, String> {
    match config.get("ci").and_then(|c| c.get("merge_mode")) {
        None | Some(Value::Null) => Ok(MergeMode::Off),
        Some(Value::String(s)) => match s.as_str() {
            "off" => Ok(MergeMode::Off),
            "observe" => Ok(MergeMode::Observe),
            "enforce" => Ok(MergeMode::Enforce),
            other => Err(format!("config ci.merge_mode is \"{other}\" — it must be off, observe or enforce")),
        },
        Some(_) => Err("config ci.merge_mode must be off, observe or enforce".to_string()),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeMode {
    Off,
    Observe,
    Enforce,
}

#[derive(Debug, PartialEq, Eq)]
struct Opts {
    values: BTreeMap<String, String>,
    json: bool,
}

fn parse(args: &[OsString]) -> Option<Opts> {
    if args.first()?.to_str()? != "ci" || args.get(1)?.to_str()? != "check" {
        return None;
    }
    let rest = &args[2..];
    let mut opts = Opts { values: BTreeMap::new(), json: false };
    let mut i = 0;
    while i < rest.len() {
        let name = rest[i].to_str()?.strip_prefix("--")?;
        match name {
            "json" => opts.json = true,
            "sha" | "required" | "runs-file" => {
                i += 1;
                opts.values.insert(name.to_string(), rest.get(i)?.to_str()?.to_string());
            }
            _ => return None,
        }
        i += 1;
    }
    Some(opts)
}

fn required_list(opts: &Opts, config: &Value) -> Result<Vec<String>, String> {
    match opts.values.get("required") {
        Some(v) => {
            let names: Vec<String> = v.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
            if names.is_empty() {
                return Err("--required needs at least one workflow name".to_string());
            }
            Ok(names)
        }
        None => required_from_config(config),
    }
}

fn execute(cwd: &Path, config: &Value, opts: &Opts) -> Result<Report, String> {
    let sha = opts.values.get("sha").map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).ok_or_else(|| "--sha <commit sha> is required".to_string())?;
    let required = required_list(opts, config)?;
    let (runs, fixture) = match opts.values.get("runs-file") {
        Some(path) => {
            let raw = std::fs::read_to_string(path).map_err(|e| format!("cannot read --runs-file {path}: {e}"))?;
            (parse_runs(&raw)?, true)
        }
        None => (fetch_runs(cwd, &sha)?, env_runs_file().is_some()),
    };
    let mut report = evaluate(&sha, &required, &runs);
    report.fixture = fixture;
    Ok(report)
}

fn render_text(report: &Report) -> String {
    let mut lines = vec![format!("ci check {}: {} (source {})", report.sha, report.overall.as_str(), report.source())];
    for r in &report.rows {
        let run = r.run_id.map(|id| format!(" run {id}")).unwrap_or_default();
        lines.push(format!("  {} {}{}", r.name, r.verdict.as_str(), run));
    }
    lines.join("\n")
}

pub fn try_native(args: &[OsString], t0: Instant) -> Option<ExitCode> {
    let opts = parse(args)?;
    Some(run(&opts, t0))
}

fn run(opts: &Opts, t0: Instant) -> ExitCode {
    let Ok(cwd) = std::env::current_dir() else {
        eprintln!("bee ci check: no current directory");
        return ExitCode::from(EXIT_USAGE);
    };
    let (root, store) = match resolve_store_root_worktree(&cwd) {
        RootsWt::Go(r) => (r.main_root(), Some(r.root.clone())),
        _ => (cwd.clone(), None),
    };
    let config = if store.is_some() { crate::state::read_config_value(&root) } else { Value::Null };
    let result = execute(&cwd, &config, opts);
    let ok = result.is_ok();
    let code = match result {
        Ok(report) => {
            if opts.json {
                println!("{}", jsjson::stringify_pretty(&report.to_json()));
            } else {
                println!("{}", render_text(&report));
            }
            ExitCode::from(report.exit_code())
        }
        Err(why) => {
            if opts.json {
                println!("{}", jsjson::stringify_pretty(&json!({"schema": SCHEMA, "error": why})));
            } else {
                eprintln!("bee ci check: {why}");
            }
            ExitCode::from(EXIT_USAGE)
        }
    };
    if let Some(store_root) = store {
        record_timing(&store_root, "ci check", t0, ok);
    }
    code
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHA: &str = "0af4ed9fe335f0000000000000000000000000aa";
    const OTHER: &str = "973ac3eff000000000000000000000000000bbbb";

    fn run(name: &str, sha: &str, status: &str, conclusion: &str, id: u64) -> Run {
        Run { name: name.into(), head_sha: sha.into(), status: status.into(), conclusion: conclusion.into(), database_id: id, event: "push".into() }
    }

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    fn default_required() -> Vec<String> {
        names(&DEFAULT_REQUIRED)
    }

    fn verdicts(report: &Report) -> Vec<&'static str> {
        report.rows.iter().map(|r| r.verdict.as_str()).collect()
    }

    #[test]
    fn ci_check_green_when_every_required_workflow_succeeded_on_the_sha() {
        let runs = vec![run("CI", SHA, "completed", "success", 2), run("Windows", SHA, "completed", "success", 3)];
        let report = evaluate(SHA, &default_required(), &runs);
        assert_eq!(report.overall, Overall::Pass);
        assert_eq!(report.exit_code(), 0);
        assert_eq!(verdicts(&report), ["green", "green"]);
    }

    #[test]
    fn ci_check_red_refuses_for_every_failing_conclusion() {
        for conclusion in ["failure", "timed_out", "action_required", "startup_failure"] {
            let runs = vec![run("CI", SHA, "completed", conclusion, 2), run("Windows", SHA, "completed", "success", 3)];
            let report = evaluate(SHA, &default_required(), &runs);
            assert_eq!(report.overall, Overall::Fail, "{conclusion}");
            assert_eq!(report.exit_code(), EXIT_FAIL);
            assert_eq!(verdicts(&report), ["red", "green"], "{conclusion}");
        }
    }

    #[test]
    fn ci_check_cancelled_refuses() {
        let runs = vec![run("CI", SHA, "completed", "success", 2), run("Windows", SHA, "completed", "cancelled", 3)];
        let report = evaluate(SHA, &default_required(), &runs);
        assert_eq!(report.overall, Overall::Fail);
        assert_eq!(verdicts(&report), ["green", "cancelled"]);
    }

    #[test]
    fn ci_check_missing_workflow_refuses() {
        let runs = vec![run("CI", SHA, "completed", "success", 2)];
        let report = evaluate(SHA, &default_required(), &runs);
        assert_eq!(report.overall, Overall::Fail);
        assert_eq!(verdicts(&report), ["green", "missing"]);
        assert_eq!(report.rows[1].run_id, None);
    }

    #[test]
    fn ci_check_no_runs_at_all_is_a_fail_never_a_pass() {
        let report = evaluate(SHA, &default_required(), &[]);
        assert_eq!(report.overall, Overall::Fail);
        assert_eq!(verdicts(&report), ["missing", "missing"]);
    }

    #[test]
    fn ci_check_wrong_sha_refuses_even_when_that_run_is_green() {
        let runs = vec![run("CI", OTHER, "completed", "success", 9), run("Windows", SHA, "completed", "success", 3)];
        let report = evaluate(SHA, &default_required(), &runs);
        assert_eq!(report.overall, Overall::Fail);
        assert_eq!(verdicts(&report), ["wrong_sha", "green"]);
        assert_eq!(report.rows[0].head_sha.as_deref(), Some(OTHER));
    }

    #[test]
    fn ci_check_pending_is_not_a_pass_and_exits_apart_from_fail() {
        for status in ["queued", "in_progress", "waiting", "requested", "pending"] {
            let runs = vec![run("CI", SHA, "completed", "success", 2), run("Windows", SHA, status, "", 3)];
            let report = evaluate(SHA, &default_required(), &runs);
            assert_eq!(report.overall, Overall::Pending, "{status}");
            assert_eq!(report.exit_code(), EXIT_PENDING);
            assert_eq!(verdicts(&report), ["green", "pending"], "{status}");
        }
    }

    #[test]
    fn ci_check_a_failure_outranks_a_pending_sibling() {
        let runs = vec![run("CI", SHA, "completed", "failure", 2), run("Windows", SHA, "in_progress", "", 3)];
        assert_eq!(evaluate(SHA, &default_required(), &runs).overall, Overall::Fail);
    }

    #[test]
    fn ci_check_duplicate_runs_the_newest_per_workflow_wins() {
        let rerun_green = vec![
            run("CI", SHA, "completed", "failure", 10),
            run("CI", SHA, "completed", "success", 11),
            run("Windows", SHA, "completed", "success", 3),
        ];
        assert_eq!(evaluate(SHA, &default_required(), &rerun_green).overall, Overall::Pass);
        let regressed = vec![
            run("CI", SHA, "completed", "success", 10),
            run("CI", SHA, "completed", "failure", 11),
            run("Windows", SHA, "completed", "success", 3),
        ];
        let report = evaluate(SHA, &default_required(), &regressed);
        assert_eq!(report.overall, Overall::Fail);
        assert_eq!(report.rows[0].run_id, Some(11));
    }

    #[test]
    fn ci_check_an_older_green_on_another_sha_never_rescues_the_newest_run_on_this_sha() {
        let runs = vec![
            run("CI", OTHER, "completed", "success", 99),
            run("CI", SHA, "completed", "failure", 10),
            run("Windows", SHA, "completed", "success", 3),
        ];
        let report = evaluate(SHA, &default_required(), &runs);
        assert_eq!(report.overall, Overall::Fail);
        assert_eq!(report.rows[0].verdict, Verdict::Red);
        assert_eq!(report.rows[0].run_id, Some(10));
    }

    #[test]
    fn ci_check_required_override_replaces_the_default_list() {
        let runs = vec![run("CI", SHA, "completed", "success", 2), run("Lint", SHA, "completed", "success", 4)];
        let report = evaluate(SHA, &names(&["Lint"]), &runs);
        assert_eq!(report.overall, Overall::Pass);
        assert_eq!(report.required, ["Lint"]);
        assert_eq!(report.rows.len(), 1);
        assert_eq!(evaluate(SHA, &default_required(), &runs).overall, Overall::Fail);
    }

    #[test]
    fn ci_check_an_empty_required_list_never_passes() {
        assert_eq!(evaluate(SHA, &[], &[run("CI", SHA, "completed", "success", 2)]).overall, Overall::Fail);
    }

    #[test]
    fn ci_check_sha_compare_ignores_case_and_surrounding_space() {
        let runs = vec![run("CI", &SHA.to_uppercase(), "completed", "success", 2)];
        assert_eq!(evaluate(SHA, &names(&["CI"]), &runs).overall, Overall::Pass);
    }

    #[test]
    fn ci_check_json_carries_the_schema_and_the_row_fields() {
        let runs = vec![run("CI", SHA, "completed", "success", 2), run("Windows", SHA, "completed", "failure", 3)];
        let out = evaluate(SHA, &default_required(), &runs).to_json();
        assert_eq!(out["schema"], "bee-ci-check/1");
        assert_eq!(out["sha"], SHA);
        assert_eq!(out["required"], json!(["CI", "Windows"]));
        assert_eq!(out["verdict"], "fail");
        let row = &out["workflows"][1];
        assert_eq!(row["name"], "Windows");
        assert_eq!(row["run_id"], 3);
        assert_eq!(row["head_sha"], SHA);
        assert_eq!(row["conclusion"], "failure");
        assert_eq!(row["verdict"], "red");
    }

    #[test]
    fn ci_check_parses_the_gh_run_list_shape() {
        let raw = r#"[{"name":"CI","headSha":"abc","status":"completed","conclusion":"success","databaseId":5,"event":"push"}]"#;
        let runs = parse_runs(raw).unwrap();
        assert_eq!(runs, vec![run("CI", "abc", "completed", "success", 5)]);
        assert!(parse_runs("{}").is_err());
    }

    #[test]
    fn ci_check_config_defaults_and_overrides() {
        assert_eq!(required_from_config(&Value::Null).unwrap(), ["CI", "Windows"]);
        assert_eq!(required_from_config(&json!({"ci": {"required_workflows": ["Lint", "CI"]}})).unwrap(), ["Lint", "CI"]);
        assert!(required_from_config(&json!({"ci": {"required_workflows": []}})).is_err());
        assert!(required_from_config(&json!({"ci": {"required_workflows": "CI"}})).is_err());
        assert_eq!(merge_mode_from_config(&Value::Null).unwrap(), MergeMode::Off);
        assert_eq!(merge_mode_from_config(&json!({"ci": {"merge_mode": "observe"}})).unwrap(), MergeMode::Observe);
        assert_eq!(merge_mode_from_config(&json!({"ci": {"merge_mode": "enforce"}})).unwrap(), MergeMode::Enforce);
        assert!(merge_mode_from_config(&json!({"ci": {"merge_mode": "strict"}})).is_err());
    }

    fn os(parts: &[&str]) -> Vec<OsString> {
        parts.iter().map(OsString::from).collect()
    }

    #[test]
    fn ci_check_parse_accepts_its_flags_and_declines_other_verbs() {
        let opts = parse(&os(&["ci", "check", "--sha", "abc", "--required", "CI,Windows", "--json"])).unwrap();
        assert!(opts.json);
        assert_eq!(opts.values.get("sha").map(String::as_str), Some("abc"));
        assert!(parse(&os(&["ci", "check", "--bogus"])).is_none());
        assert!(parse(&os(&["ci", "other"])).is_none());
        assert!(parse(&os(&["bench", "run"])).is_none());
        assert!(parse(&os(&["ci", "check", "--sha"])).is_none());
    }

    #[test]
    fn ci_check_runs_file_replaces_the_gh_read() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("runs.json");
        std::fs::write(
            &file,
            r#"[{"name":"CI","headSha":"abc","status":"completed","conclusion":"success","databaseId":1,"event":"push"},{"name":"Windows","headSha":"abc","status":"completed","conclusion":"failure","databaseId":2,"event":"push"}]"#,
        )
        .unwrap();
        let opts = parse(&os(&["ci", "check", "--sha", "abc", "--runs-file", file.to_str().unwrap()])).unwrap();
        let report = execute(dir.path(), &Value::Null, &opts).unwrap();
        assert_eq!(report.overall, Overall::Fail);
        assert_eq!(verdicts(&report), ["green", "red"]);
        let no_sha = parse(&os(&["ci", "check", "--runs-file", file.to_str().unwrap()])).unwrap();
        assert!(execute(dir.path(), &Value::Null, &no_sha).is_err());
    }

    const RELEASE_SH: &str = include_str!("../../../../../../scripts/release.sh");

    fn command_lines(needle: &str) -> Vec<usize> {
        let mut offset = 0;
        let mut hits = Vec::new();
        for line in RELEASE_SH.split_inclusive('\n') {
            if line.trim_start().starts_with(needle) {
                hits.push(offset);
            }
            offset += line.len();
        }
        hits
    }

    #[test]
    fn ci_check_release_sh_checks_ci_before_it_tags_and_pushes_the_tag() {
        let push_main = command_lines("git push origin main");
        let check = command_lines("CI_OUT=\"$(\"$BEE_BIN\" ci check --sha");
        let tag = command_lines("git tag ");
        let push_tag = command_lines("git push origin \"$TAG\"");
        assert_eq!((push_main.len(), check.len(), tag.len(), push_tag.len()), (1, 1, 1, 1));
        assert!(push_main[0] < check[0], "main must be pushed before CI is read");
        assert!(check[0] < tag[0], "ci check must run before git tag");
        assert!(tag[0] < push_tag[0], "the tag is pushed only after it is made");
    }

    #[test]
    fn ci_check_release_sh_refuses_to_tag_on_a_red_or_unfinished_wait() {
        let loop_start = RELEASE_SH.find("CI_WAIT_SECS=").expect("the wait loop");
        let tag_at = RELEASE_SH.find("git tag \"$TAG\"").expect("the tag command");
        let wait = &RELEASE_SH[loop_start..tag_at];
        assert!(wait.contains("cancelled|wrong_sha"), "red, cancelled and wrong_sha must stop the release");
        assert!(wait.matches("fail \"").count() >= 2, "a red verdict and a timeout must both fail");
        assert!(wait.contains("BEE_RELEASE_CI_WAIT_SECS:-2700"), "the wait is bounded at 45 minutes by default");
        assert!(wait.contains("break"), "only a pass leaves the loop");
    }
}
