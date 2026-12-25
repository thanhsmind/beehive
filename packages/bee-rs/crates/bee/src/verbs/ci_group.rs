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
        })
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
    Report { sha: sha.to_string(), required: required.to_vec(), rows, overall }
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

pub fn fetch_runs(cwd: &Path, sha: &str) -> Result<Vec<Run>, String> {
    if let Some(path) = std::env::var_os(RUNS_FILE_ENV).filter(|p| !p.is_empty()) {
        let raw = std::fs::read_to_string(&path).map_err(|e| format!("cannot read {}: {e}", Path::new(&path).display()))?;
        return parse_runs(&raw);
    }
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
    Ok(evaluate(sha, required, &runs))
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
    let runs = match opts.values.get("runs-file") {
        Some(path) => {
            let raw = std::fs::read_to_string(path).map_err(|e| format!("cannot read --runs-file {path}: {e}"))?;
            parse_runs(&raw)?
        }
        None => fetch_runs(cwd, &sha)?,
    };
    Ok(evaluate(&sha, &required, &runs))
}

fn render_text(report: &Report) -> String {
    let mut lines = vec![format!("ci check {}: {}", report.sha, report.overall.as_str())];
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
