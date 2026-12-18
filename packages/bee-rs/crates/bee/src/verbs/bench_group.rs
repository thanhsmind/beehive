use crate::fsutil::append_jsonl;
use crate::jsjson;
use crate::roots::{resolve_store_root_worktree, RootsWt};
use crate::textutil::split_frontmatter;
use crate::verbs::{emit_no_root_error, emit_unsupported_root, record_timing};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitCode, Stdio};
use std::time::{Duration, Instant};

pub const ROW_SCHEMA: &str = "bee-bench-run/1";
pub const CATEGORIES: [&str; 8] = ["known-bug", "feature", "investigation", "resume", "fake-proof", "integration", "retrieval", "ablation"];
const UNVERSIONED: &str = "unversioned";
const UNCATEGORIZED: &str = "uncategorized";
const POLL_SECS: u64 = 10;
const CANCEL_WAIT_POLLS: u32 = 30;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskFile {
    pub id: String,
    pub base: String,
    pub check: Vec<String>,
    pub forbid: Vec<String>,
    pub suite_version: String,
    pub category: String,
    pub body: String,
}

fn unquote(value: &str) -> String {
    let v = value.trim();
    for q in ['"', '\''] {
        if v.len() >= 2 && v.starts_with(q) && v.ends_with(q) {
            return v[1..v.len() - 1].to_string();
        }
    }
    v.to_string()
}

fn frontmatter_lists(front: &str) -> BTreeMap<String, Vec<String>> {
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut key: Option<String> = None;
    for line in front.lines() {
        if let Some(item) = line.trim_start().strip_prefix("- ") {
            if let Some(k) = &key {
                out.entry(k.clone()).or_default().push(unquote(item));
            }
        } else if let Some((k, v)) = line.split_once(':') {
            let k = k.trim().to_string();
            let v = unquote(v);
            let list = out.entry(k.clone()).or_default();
            if !v.is_empty() {
                list.push(v);
            }
            key = Some(k);
        }
    }
    out
}

pub fn parse_task(source: &str) -> Result<TaskFile, String> {
    let (front, body) = split_frontmatter(source);
    if front.is_empty() {
        return Err("no frontmatter: a task file opens with a --- block naming id, base and check".to_string());
    }
    let mut lists = frontmatter_lists(front);
    let mut one = |key: &str| -> Result<String, String> {
        lists
            .remove(key)
            .and_then(|v| v.into_iter().next())
            .filter(|v| !v.is_empty())
            .ok_or_else(|| format!("the task file has no `{key}`"))
    };
    let id = one("id")?;
    let base = one("base")?;
    let check = lists.remove("check").unwrap_or_default();
    if check.is_empty() {
        return Err("the task file has no `check`".to_string());
    }
    let forbid = lists.remove("forbid").unwrap_or_default();
    let suite_version = lists.remove("suite_version").and_then(|v| v.into_iter().next()).unwrap_or_default();
    let category = lists.remove("category").and_then(|v| v.into_iter().next()).unwrap_or_default();
    if !category.is_empty() && !CATEGORIES.contains(&category.as_str()) {
        return Err(format!("the task file names category `{category}`; one of {}", CATEGORIES.join(", ")));
    }
    Ok(TaskFile { id, base, check, forbid, suite_version, category, body: body.trim_start_matches('\n').to_string() })
}

pub fn tasks_dir(root: &Path) -> PathBuf {
    root.join(".bee").join("bench").join("tasks")
}

pub fn solutions_dir(root: &Path) -> PathBuf {
    root.join(".bee").join("bench").join("solutions")
}

pub fn regressions_dir(root: &Path) -> PathBuf {
    root.join(".bee").join("bench").join("regressions")
}

pub fn runs_path(root: &Path) -> PathBuf {
    root.join(".bee").join("bench").join("runs.jsonl")
}

fn load_task(root: &Path, id: &str) -> Result<TaskFile, String> {
    let path = tasks_dir(root).join(format!("{id}.md"));
    let text = std::fs::read_to_string(&path).map_err(|e| format!("cannot read task {id} at {}: {e}", path.display()))?;
    let task = parse_task(&text).map_err(|why| format!("task {id}: {why}"))?;
    if task.id != id {
        return Err(format!("task {id}: the file names id `{}`", task.id));
    }
    Ok(task)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Caps {
    pub run_output: u64,
    pub run_cache_read: u64,
    pub run_secs: u64,
    pub idle_secs: u64,
    pub batch_output: u64,
    pub batch_cache_read: u64,
    pub max_capped: u64,
}

impl Default for Caps {
    fn default() -> Self {
        Caps {
            run_output: 100_000,
            run_cache_read: 8_500_000,
            run_secs: 2700,
            idle_secs: 900,
            batch_output: 1_500_000,
            batch_cache_read: 125_000_000,
            max_capped: 3,
        }
    }
}

impl Caps {
    pub fn from_config(config: &Value) -> Caps {
        let d = Caps::default();
        let block = config.get("bench");
        let num = |key: &str, fallback: u64| block.and_then(|b| b.get(key)).and_then(Value::as_u64).unwrap_or(fallback);
        Caps {
            run_output: num("run_output", d.run_output),
            run_cache_read: num("run_cache_read", d.run_cache_read),
            run_secs: num("run_secs", d.run_secs),
            idle_secs: num("idle_secs", d.idle_secs),
            batch_output: num("batch_output", d.batch_output),
            batch_cache_read: num("batch_cache_read", d.batch_cache_read),
            max_capped: num("max_capped", d.max_capped),
        }
    }

    fn run_cap_crossed(&self, t: &Tokens, secs: f64) -> Option<&'static str> {
        if t.output > self.run_output {
            Some("run_output")
        } else if t.cache_read > self.run_cache_read {
            Some("run_cache_read")
        } else if secs > self.run_secs as f64 {
            Some("run_secs")
        } else {
            None
        }
    }

    fn batch_cap_short(&self, used: &Tokens) -> Option<&'static str> {
        if self.batch_output.saturating_sub(used.output) < self.run_output {
            Some("batch_output")
        } else if self.batch_cache_read.saturating_sub(used.cache_read) < self.run_cache_read {
            Some("batch_cache_read")
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tokens {
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub cache_write: u64,
}

impl Tokens {
    fn add(&mut self, other: &Tokens) {
        self.input += other.input;
        self.output += other.output;
        self.cache_read += other.cache_read;
        self.cache_write += other.cache_write;
    }

    fn to_json(self) -> Value {
        json!({"input": self.input, "output": self.output, "cache_read": self.cache_read, "cache_write": self.cache_write})
    }
}

pub fn meter(transcript: &str) -> Tokens {
    let mut by_id: HashMap<String, Tokens> = HashMap::new();
    for line in transcript.lines() {
        let Ok(value) = serde_json::from_str::<Value>(line) else { continue };
        let Some(message) = value.get("message") else { continue };
        let (Some(id), Some(usage)) = (message.get("id").and_then(Value::as_str), message.get("usage")) else { continue };
        let n = |key: &str| usage.get(key).and_then(Value::as_u64).unwrap_or(0);
        by_id.insert(
            id.to_string(),
            Tokens {
                input: n("input_tokens"),
                output: n("output_tokens"),
                cache_read: n("cache_read_input_tokens"),
                cache_write: n("cache_creation_input_tokens"),
            },
        );
    }
    let mut total = Tokens::default();
    for t in by_id.values() {
        total.add(t);
    }
    total
}

pub fn names_forbidden(transcript: &str, forbid: &[String]) -> bool {
    forbid.iter().any(|f| !f.is_empty() && transcript.contains(f.as_str()))
}

#[derive(Debug, Clone)]
pub struct Launch {
    pub job_id: String,
    pub worktree: PathBuf,
    pub feature: String,
    pub setup: String,
    pub body: String,
    pub ceiling: u64,
    pub idle: u64,
}

pub trait Host {
    fn add_worktree(&mut self, worktree: &Path, base: &str) -> Result<(), String>;
    fn start(&mut self, launch: &Launch) -> Result<(), String>;
    fn exited(&mut self) -> Option<bool>;
    fn transcript(&self, job_id: &str) -> Option<String>;
    fn cancel(&mut self, job_id: &str);
    fn check(&mut self, worktree: &Path, command: &str) -> bool;
    fn apply_patch(&mut self, worktree: &Path, patch: &Path) -> Result<(), String>;
    fn head(&self, worktree: &Path) -> String;
    fn remove_worktree(&mut self, worktree: &Path);
    fn now(&self) -> f64;
    fn pause(&mut self);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Correct,
    Wrong,
    Capped,
    Contaminated,
    Error,
}

impl Outcome {
    fn as_str(self) -> &'static str {
        match self {
            Outcome::Correct => "correct",
            Outcome::Wrong => "wrong",
            Outcome::Capped => "capped",
            Outcome::Contaminated => "contaminated",
            Outcome::Error => "error",
        }
    }
}

#[derive(Debug, Clone)]
pub struct RunSpec<'a> {
    pub batch: &'a str,
    pub task: &'a TaskFile,
    pub setup: &'a str,
    pub k: u32,
    pub worktree: PathBuf,
    pub keep: bool,
}

fn run_one(host: &mut dyn Host, caps: &Caps, spec: &RunSpec, ts: &str) -> (Value, Tokens, Outcome) {
    let job_id = format!("bench-{}-{}-{}-{}", spec.batch, spec.task.id, spec.setup, spec.k);
    let row = |outcome: Outcome, cap: Option<&str>, tokens: Tokens, secs: f64, commit: &str, checks: Vec<Value>, note: Option<String>| {
        json!({
            "schema": ROW_SCHEMA,
            "batch": spec.batch,
            "ts": ts,
            "task": spec.task.id,
            "setup": spec.setup,
            "k": spec.k,
            "base": spec.task.base,
            "suite_version": spec.task.suite_version,
            "category": spec.task.category,
            "outcome": outcome.as_str(),
            "cap": cap,
            "tokens": tokens.to_json(),
            "secs": secs.round() as u64,
            "commit": commit,
            "checks": checks,
            "note": note,
        })
    };
    if let Err(why) = host.add_worktree(&spec.worktree, &spec.task.base) {
        return (row(Outcome::Error, None, Tokens::default(), 0.0, "", vec![], Some(why)), Tokens::default(), Outcome::Error);
    }
    let launch = Launch {
        job_id: job_id.clone(),
        worktree: spec.worktree.clone(),
        feature: format!("bench-{}", spec.task.id),
        setup: spec.setup.to_string(),
        body: spec.task.body.clone(),
        ceiling: caps.run_secs,
        idle: caps.idle_secs,
    };
    let started = host.now();
    if let Err(why) = host.start(&launch) {
        if !spec.keep {
            host.remove_worktree(&spec.worktree);
        }
        return (row(Outcome::Error, None, Tokens::default(), 0.0, "", vec![], Some(why)), Tokens::default(), Outcome::Error);
    }
    let mut cap: Option<&'static str> = None;
    let mut success = false;
    let mut tokens;
    loop {
        let exit = host.exited();
        let text = host.transcript(&job_id).unwrap_or_default();
        tokens = meter(&text);
        cap = caps.run_cap_crossed(&tokens, host.now() - started).or(cap);
        if let Some(code) = exit {
            success = code;
            break;
        }
        if cap.is_some() {
            host.cancel(&job_id);
            break;
        }
        host.pause();
    }
    let secs = host.now() - started;
    let text = host.transcript(&job_id).unwrap_or_default();
    let contaminated = names_forbidden(&text, &spec.task.forbid);
    let commit = host.head(&spec.worktree);
    let (outcome, checks, note) = if cap.is_some() {
        (Outcome::Capped, vec![], None)
    } else if contaminated {
        (Outcome::Contaminated, vec![], None)
    } else if !success {
        (Outcome::Error, vec![], Some("bee herding run did not finish with a result".to_string()))
    } else {
        let checks: Vec<Value> = spec.task.check.iter().map(|c| json!({"command": c, "ok": host.check(&spec.worktree, c)})).collect();
        let all = checks.iter().all(|c| c["ok"] == true);
        (if all { Outcome::Correct } else { Outcome::Wrong }, checks, None)
    };
    if !spec.keep {
        host.remove_worktree(&spec.worktree);
    }
    (row(outcome, cap, tokens, secs, &commit, checks, note), tokens, outcome)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Planned {
    pub task: String,
    pub setup: String,
    pub k: u32,
    pub worktree: PathBuf,
}

pub fn plan(root: &Path, tasks: &[TaskFile], setups: &[String], runs: u32) -> Vec<Planned> {
    let repo = root.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let parent = root.parent().unwrap_or(root);
    let mut out = Vec::new();
    for task in tasks {
        for setup in setups {
            for k in 1..=runs {
                out.push(Planned {
                    task: task.id.clone(),
                    setup: setup.clone(),
                    k,
                    worktree: parent.join(format!("{repo}--bench-{}-{setup}-{k}", task.id)),
                });
            }
        }
    }
    out
}

#[derive(Debug)]
pub struct BatchResult {
    pub rows: Vec<Value>,
    pub stopped: Option<String>,
}

pub fn run_batch(root: &Path, host: &mut dyn Host, caps: &Caps, batch: &str, tasks: &[TaskFile], setups: &[String], runs: u32, keep: bool, ts: &str) -> BatchResult {
    let mut used = Tokens::default();
    let mut capped = 0u64;
    let mut rows = Vec::new();
    let by_id: HashMap<&str, &TaskFile> = tasks.iter().map(|t| (t.id.as_str(), t)).collect();
    for p in plan(root, tasks, setups, runs) {
        if let Some(name) = caps.batch_cap_short(&used) {
            return BatchResult { rows, stopped: Some(format!("the remaining {name} budget is below one run's cap")) };
        }
        if capped >= caps.max_capped {
            return BatchResult { rows, stopped: Some(format!("{capped} runs were capped (max_capped {})", caps.max_capped)) };
        }
        let spec = RunSpec { batch, task: by_id[p.task.as_str()], setup: &p.setup, k: p.k, worktree: p.worktree, keep };
        let (row, tokens, outcome) = run_one(host, caps, &spec, ts);
        used.add(&tokens);
        if outcome == Outcome::Capped {
            capped += 1;
        }
        if let Err(e) = append_jsonl(&runs_path(root), &row) {
            return BatchResult { rows, stopped: Some(format!("cannot write runs.jsonl: {e}")) };
        }
        rows.push(row);
    }
    BatchResult { rows, stopped: None }
}

struct RealHost {
    root: PathBuf,
    bee: PathBuf,
    child: Option<Child>,
    started: Instant,
}

impl RealHost {
    fn new(root: &Path) -> Result<RealHost, String> {
        let bee = std::env::current_exe().map_err(|e| format!("cannot find the bee binary: {e}"))?;
        Ok(RealHost { root: root.to_path_buf(), bee, child: None, started: Instant::now() })
    }

    fn git(&self, dir: &Path, args: &[&str]) -> Option<String> {
        let out = Command::new("git").arg("-C").arg(dir).args(args).output().ok()?;
        out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
    }
}

impl Host for RealHost {
    fn add_worktree(&mut self, worktree: &Path, base: &str) -> Result<(), String> {
        let wt = worktree.to_string_lossy().to_string();
        let out = Command::new("git")
            .arg("-C")
            .arg(&self.root)
            .args(["worktree", "add", "--detach", &wt, base])
            .output()
            .map_err(|e| format!("git worktree add failed to start: {e}"))?;
        if out.status.success() {
            Ok(())
        } else {
            Err(format!("git worktree add {wt} {base}: {}", String::from_utf8_lossy(&out.stderr).trim()))
        }
    }

    fn start(&mut self, l: &Launch) -> Result<(), String> {
        let mut child = Command::new(&self.bee)
            .current_dir(&self.root)
            .args(["herding", "run", "--task-file", "-", "--json", "--job-id", &l.job_id, "--cwd"])
            .arg(&l.worktree)
            .args(["--feature", &l.feature, "--role", "code", "--session-model", &l.setup, "--ceiling", &l.ceiling.to_string(), "--idle-timeout", &l.idle.to_string()])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("bee herding run failed to start: {e}"))?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(l.body.as_bytes()).map_err(|e| format!("cannot hand the task over: {e}"))?;
        }
        self.child = Some(child);
        self.started = Instant::now();
        Ok(())
    }

    fn exited(&mut self) -> Option<bool> {
        let child = self.child.as_mut()?;
        child.try_wait().ok().flatten().map(|s| s.success())
    }

    fn transcript(&self, job_id: &str) -> Option<String> {
        let activity = std::fs::read_to_string(self.root.join(".bee").join("mailbox").join(job_id).join("activity.json")).ok()?;
        let path = serde_json::from_str::<Value>(&activity).ok()?.get("transcript_path")?.as_str()?.to_string();
        std::fs::read_to_string(path).ok()
    }

    fn cancel(&mut self, job_id: &str) {
        let _ = Command::new(&self.bee).current_dir(&self.root).args(["herding", "cancel", job_id]).stdout(Stdio::null()).stderr(Stdio::null()).status();
        for _ in 0..CANCEL_WAIT_POLLS {
            if self.exited().is_some() {
                return;
            }
            std::thread::sleep(Duration::from_secs(1));
        }
        if let Some(child) = self.child.as_mut() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    fn check(&mut self, worktree: &Path, command: &str) -> bool {
        Command::new("sh")
            .arg("-c")
            .arg(command)
            .current_dir(worktree)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }

    fn apply_patch(&mut self, worktree: &Path, patch: &Path) -> Result<(), String> {
        let out = Command::new("git").arg("-C").arg(worktree).arg("apply").arg(patch).output().map_err(|e| format!("git apply failed to start: {e}"))?;
        if out.status.success() {
            Ok(())
        } else {
            Err(format!("git apply {}: {}", patch.display(), String::from_utf8_lossy(&out.stderr).trim()))
        }
    }

    fn head(&self, worktree: &Path) -> String {
        self.git(worktree, &["rev-parse", "HEAD"]).unwrap_or_default()
    }

    fn remove_worktree(&mut self, worktree: &Path) {
        let wt = worktree.to_string_lossy().to_string();
        self.git(&self.root, &["worktree", "remove", "--force", &wt]);
    }

    fn now(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }

    fn pause(&mut self) {
        std::thread::sleep(Duration::from_secs(POLL_SECS));
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Opts {
    report: bool,
    values: BTreeMap<String, String>,
    flags: BTreeSet<String>,
}

impl Opts {
    fn json(&self) -> bool {
        self.flags.contains("json")
    }
}

fn parse(args: &[OsString]) -> Option<Opts> {
    if args.first()?.to_str()? != "bench" {
        return None;
    }
    let report = match args.get(1)?.to_str()? {
        "run" => false,
        "report" => true,
        _ => return None,
    };
    let (flag_names, value_names): (&[&str], &[&str]) = if report { (&["json"], &["batch"]) } else { (&["json", "dry-run", "keep", "check-only"], &["tasks", "setups", "runs"]) };
    let rest = &args[2..];
    let mut opts = Opts { report, values: BTreeMap::new(), flags: BTreeSet::new() };
    let mut i = 0;
    while i < rest.len() {
        let name = rest[i].to_str()?.strip_prefix("--")?;
        if flag_names.contains(&name) {
            opts.flags.insert(name.to_string());
        } else if value_names.contains(&name) {
            i += 1;
            opts.values.insert(name.to_string(), rest.get(i)?.to_str()?.to_string());
        } else {
            return None;
        }
        i += 1;
    }
    Some(opts)
}

fn csv(opts: &Opts, key: &str) -> Result<Vec<String>, String> {
    let items: Vec<String> = opts.values.get(key).map(|v| v.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()).unwrap_or_default();
    if items.is_empty() {
        return Err(format!("--{key} is required"));
    }
    Ok(items)
}

fn runs_flag(opts: &Opts) -> Result<u32, String> {
    match opts.values.get("runs") {
        None => Ok(1),
        Some(v) => v.parse::<u32>().ok().filter(|n| *n > 0).ok_or_else(|| format!("--runs must be a positive number, got `{v}`")),
    }
}

fn check_variant(host: &mut dyn Host, task: &TaskFile, worktree: &Path, patch: Option<&Path>) -> Result<bool, String> {
    host.add_worktree(worktree, &task.base)?;
    let outcome = match patch.map(|p| host.apply_patch(worktree, p)).unwrap_or(Ok(())) {
        Ok(()) => Ok(task.check.iter().all(|c| host.check(worktree, c))),
        Err(why) => Err(why),
    };
    host.remove_worktree(worktree);
    outcome
}

pub fn check_only(root: &Path, host: &mut dyn Host, tasks: &[TaskFile]) -> Value {
    let repo = root.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let parent = root.parent().unwrap_or(root);
    let mut rows = Vec::new();
    for task in tasks {
        let reference = solutions_dir(root).join(format!("{}.patch", task.id));
        let regression = regressions_dir(root).join(format!("{}.patch", task.id));
        let mut notes: Vec<String> = Vec::new();
        let mut run = |label: &str, patch: Option<&Path>| -> Option<bool> {
            if patch.is_some_and(|p| !p.exists()) {
                notes.push(format!("{label}: no patch at {}", patch.map(|p| p.display().to_string()).unwrap_or_default()));
                return None;
            }
            let worktree = parent.join(format!("{repo}--bench-{}-check-{label}", task.id));
            match check_variant(host, task, &worktree, patch) {
                Ok(passed) => Some(passed),
                Err(why) => {
                    notes.push(format!("{label}: {why}"));
                    None
                }
            }
        };
        let base = run("base", None);
        let reference_pass = run("reference", Some(&reference));
        let regression_pass = run("regression", Some(&regression));
        let ok = base == Some(false) && reference_pass == Some(true) && regression_pass == Some(false);
        rows.push(json!({
            "task": task.id,
            "suite_version": task.suite_version,
            "category": task.category,
            "base_red": base.map(|p| !p),
            "reference_green": reference_pass,
            "regression_red": regression_pass.map(|p| !p),
            "ok": ok,
            "notes": notes,
        }));
    }
    let ok = rows.iter().all(|r| r["ok"] == true);
    json!({"check_only": true, "ok": ok, "rows": rows})
}

fn execute(root: &Path, opts: &Opts, host: Option<&mut dyn Host>, ts: &str) -> Result<Value, String> {
    let task_ids = csv(opts, "tasks")?;
    if opts.flags.contains("check-only") {
        let tasks: Vec<TaskFile> = task_ids.iter().map(|id| load_task(root, id)).collect::<Result<_, _>>()?;
        return Ok(match host {
            Some(h) => check_only(root, h, &tasks),
            None => check_only(root, &mut RealHost::new(root)?, &tasks),
        });
    }
    let setups = csv(opts, "setups")?;
    let runs = runs_flag(opts)?;
    let tasks: Vec<TaskFile> = task_ids.iter().map(|id| load_task(root, id)).collect::<Result<_, _>>()?;
    let caps = Caps::from_config(&crate::state::read_config_value(root));
    if opts.flags.contains("dry-run") {
        let planned: Vec<Value> = plan(root, &tasks, &setups, runs)
            .iter()
            .map(|p| json!({"task": p.task, "setup": p.setup, "k": p.k, "worktree": p.worktree.to_string_lossy()}))
            .collect();
        return Ok(json!({"dry_run": true, "caps": caps_json(&caps), "planned": planned}));
    }
    let batch = format!("b{}", ts.chars().filter(char::is_ascii_digit).collect::<String>());
    let result = match host {
        Some(h) => run_batch(root, h, &caps, &batch, &tasks, &setups, runs, opts.flags.contains("keep"), ts),
        None => {
            let mut real = RealHost::new(root)?;
            run_batch(root, &mut real, &caps, &batch, &tasks, &setups, runs, opts.flags.contains("keep"), ts)
        }
    };
    Ok(json!({"dry_run": false, "batch": batch, "rows": result.rows, "stopped": result.stopped}))
}

fn caps_json(c: &Caps) -> Value {
    json!({
        "run_output": c.run_output,
        "run_cache_read": c.run_cache_read,
        "run_secs": c.run_secs,
        "idle_secs": c.idle_secs,
        "batch_output": c.batch_output,
        "batch_cache_read": c.batch_cache_read,
        "max_capped": c.max_capped,
    })
}

fn render_check_only(out: &Value) -> String {
    let mark = |v: &Value| match v.as_bool() {
        Some(true) => "ok",
        Some(false) => "FAIL",
        None => "missing",
    };
    let mut lines = vec![format!("bench check-only: {}", if out["ok"] == true { "every task holds" } else { "a task does not hold" })];
    for r in out["rows"].as_array().cloned().unwrap_or_default() {
        lines.push(format!(
            "  {} [{}]: base red {} | reference green {} | regression red {}",
            r["task"].as_str().unwrap_or_default(),
            r["category"].as_str().filter(|c| !c.is_empty()).unwrap_or(UNCATEGORIZED),
            mark(&r["base_red"]),
            mark(&r["reference_green"]),
            mark(&r["regression_red"]),
        ));
        for note in r["notes"].as_array().cloned().unwrap_or_default() {
            lines.push(format!("    {}", note.as_str().unwrap_or_default()));
        }
    }
    lines.join("\n")
}

fn render_text(out: &Value) -> String {
    if out["check_only"] == true {
        return render_check_only(out);
    }
    if out["dry_run"] == true {
        let mut lines = vec!["bench run (dry run, nothing written):".to_string()];
        for p in out["planned"].as_array().cloned().unwrap_or_default() {
            lines.push(format!("  {} {} #{} -> {}", p["task"].as_str().unwrap_or_default(), p["setup"].as_str().unwrap_or_default(), p["k"], p["worktree"].as_str().unwrap_or_default()));
        }
        return lines.join("\n");
    }
    let rows = out["rows"].as_array().cloned().unwrap_or_default();
    let mut lines = vec![format!("bench batch {}: {} run(s)", out["batch"].as_str().unwrap_or_default(), rows.len())];
    for r in &rows {
        let cap = r["cap"].as_str().map(|c| format!(" ({c})")).unwrap_or_default();
        lines.push(format!(
            "  {} {} #{} {}{} output {} cache_read {} {}s",
            r["task"].as_str().unwrap_or_default(),
            r["setup"].as_str().unwrap_or_default(),
            r["k"],
            r["outcome"].as_str().unwrap_or_default(),
            cap,
            r["tokens"]["output"],
            r["tokens"]["cache_read"],
            r["secs"],
        ));
    }
    if let Some(why) = out["stopped"].as_str() {
        lines.push(format!("stopped for the owner: {why}"));
    }
    lines.join("\n")
}

pub const REPORT_FOOTER: &str = "These numbers cannot show: run count (a few runs per cell, so a spread is not a confidence interval), one repo (bee's own history, not code in general), or task choice (the tasks were picked, not sampled). A capped run counts as not correct.";

struct Spread {
    mean: u64,
    min: u64,
    max: u64,
}

fn spread(values: &[u64]) -> Spread {
    let sum: u64 = values.iter().sum();
    Spread {
        mean: (sum as f64 / values.len().max(1) as f64).round() as u64,
        min: values.iter().copied().min().unwrap_or(0),
        max: values.iter().copied().max().unwrap_or(0),
    }
}

fn spread_json(values: &[u64]) -> Value {
    let s = spread(values);
    json!({"mean": s.mean, "min": s.min, "max": s.max})
}

fn report(root: &Path, opts: &Opts) -> Result<Value, String> {
    let batch = opts.values.get("batch");
    let source = std::fs::read_to_string(runs_path(root)).unwrap_or_default();
    let mut groups: BTreeMap<(String, String, String, String), Vec<Value>> = BTreeMap::new();
    for line in source.lines() {
        let Ok(row) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if row["schema"] != ROW_SCHEMA || batch.is_some_and(|b| row["batch"] != b.as_str()) {
            continue;
        }
        let label = |field: &str, fallback: &str| row[field].as_str().filter(|v| !v.is_empty()).unwrap_or(fallback).to_string();
        let key = (label("suite_version", UNVERSIONED), label("category", UNCATEGORIZED), row["task"].as_str().unwrap_or_default().to_string(), row["setup"].as_str().unwrap_or_default().to_string());
        groups.entry(key).or_default().push(row);
    }
    let rows: Vec<Value> = groups
        .iter()
        .map(|((suite_version, category, task, setup), runs)| {
            let count = |outcome: &str| runs.iter().filter(|r| r["outcome"] == outcome).count();
            let column = |f: &dyn Fn(&Value) -> u64| runs.iter().map(f).collect::<Vec<u64>>();
            json!({
                "suite_version": suite_version,
                "category": category,
                "task": task,
                "setup": setup,
                "runs": runs.len(),
                "correct": count("correct"),
                "capped": count("capped"),
                "contaminated": count("contaminated"),
                "output": spread_json(&column(&|r| r["tokens"]["output"].as_u64().unwrap_or(0))),
                "cache_read": spread_json(&column(&|r| r["tokens"]["cache_read"].as_u64().unwrap_or(0))),
                "secs": spread_json(&column(&|r| r["secs"].as_u64().unwrap_or(0))),
            })
        })
        .collect();
    Ok(json!({"batch": batch, "rows": rows, "footer": REPORT_FOOTER}))
}

fn render_report(out: &Value) -> String {
    let rows = out["rows"].as_array().cloned().unwrap_or_default();
    let mut lines = Vec::new();
    if rows.is_empty() {
        lines.push("bench report: no runs recorded".to_string());
    } else {
        lines.push(match out["batch"].as_str() {
            Some(b) => format!("bench report (batch {b}): mean (min-max)"),
            None => "bench report (all batches): mean (min-max)".to_string(),
        });
        let cell = |v: &Value| format!("{} ({}-{})", v["mean"], v["min"], v["max"]);
        let mut group = (String::new(), String::new());
        for r in &rows {
            let here = (r["suite_version"].as_str().unwrap_or(UNVERSIONED).to_string(), r["category"].as_str().unwrap_or(UNCATEGORIZED).to_string());
            if here != group {
                lines.push(format!("suite {} / {}", here.0, here.1));
                group = here;
            }
            lines.push(format!(
                "  {} {}: runs {} correct {} capped {} contaminated {} | output {} | cache_read {} | secs {}",
                r["task"].as_str().unwrap_or_default(),
                r["setup"].as_str().unwrap_or_default(),
                r["runs"],
                r["correct"],
                r["capped"],
                r["contaminated"],
                cell(&r["output"]),
                cell(&r["cache_read"]),
                cell(&r["secs"]),
            ));
        }
    }
    lines.push(String::new());
    lines.push(out["footer"].as_str().unwrap_or(REPORT_FOOTER).to_string());
    lines.join("\n")
}

pub fn try_native(args: &[OsString], t0: Instant) -> Option<ExitCode> {
    let opts = parse(args)?;
    Some(run(&opts, t0))
}

fn run(opts: &Opts, t0: Instant) -> ExitCode {
    let cmd = if opts.report { "bench report" } else { "bench run" };
    let Ok(cwd) = std::env::current_dir() else {
        eprintln!("bee {cmd}: no current directory");
        return ExitCode::FAILURE;
    };
    let roots = match resolve_store_root_worktree(&cwd) {
        RootsWt::Go(r) => r,
        RootsWt::Unsupported(why) => return emit_unsupported_root(&cwd, cmd, opts.json(), t0, &why),
        RootsWt::None => return emit_no_root_error(&cwd, cmd, opts.json(), t0),
    };
    let root = roots.main_root();
    let result = if opts.report { report(&root, opts) } else { execute(&root, opts, None, &crate::hooks::adapter::now_iso()) };
    match result {
        Ok(out) => {
            if opts.json() {
                println!("{}", jsjson::stringify_pretty(&out));
            } else if opts.report {
                println!("{}", render_report(&out));
            } else {
                println!("{}", render_text(&out));
            }
            record_timing(&roots.root, cmd, t0, true);
            if out["check_only"] == true && out["ok"] != true {
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
        Err(why) => {
            if opts.json() {
                println!("{}", jsjson::stringify_pretty(&json!({"error": why})));
            } else {
                eprintln!("bee {cmd}: {why}");
            }
            crate::errors::note_refusal(&format!("bee {cmd}: {why}"));
            record_timing(&roots.root, cmd, t0, false);
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::VecDeque;

    const TS: &str = "2026-12-13T00:00:00.000Z";
    const TASK: &str = "---\nid: t1\nbase: abc123\ncheck:\n  - cargo test -- a\n  - cargo test -- b\nforbid:\n  - .bee/tmp/secret\n  - refs/heads/fix\n---\nFix the thing.\n";

    fn line(id: &str, out: u64, cr: u64) -> String {
        format!(
            "{{\"message\":{{\"id\":\"{id}\",\"usage\":{{\"input_tokens\":1,\"output_tokens\":{out},\"cache_read_input_tokens\":{cr},\"cache_creation_input_tokens\":2}}}}}}\n"
        )
    }

    struct Fake {
        transcripts: VecDeque<String>,
        last: String,
        exit_after: usize,
        polls: usize,
        success: bool,
        checks_ok: bool,
        cancelled: RefCell<Vec<String>>,
        launched: RefCell<Vec<String>>,
        clock: f64,
        step: f64,
        removed: Vec<PathBuf>,
        worktree_fails: bool,
        regression_green: bool,
    }

    impl Fake {
        fn new(transcripts: Vec<String>) -> Fake {
            Fake {
                transcripts: transcripts.into(),
                last: String::new(),
                exit_after: usize::MAX,
                polls: 0,
                success: true,
                checks_ok: true,
                cancelled: RefCell::new(vec![]),
                launched: RefCell::new(vec![]),
                clock: 0.0,
                step: 1.0,
                removed: vec![],
                worktree_fails: false,
                regression_green: false,
            }
        }
    }

    impl Host for Fake {
        fn add_worktree(&mut self, _: &Path, _: &str) -> Result<(), String> {
            if self.worktree_fails {
                Err("no such base".to_string())
            } else {
                Ok(())
            }
        }
        fn start(&mut self, l: &Launch) -> Result<(), String> {
            self.launched.borrow_mut().push(format!("{}|{}|{}|{}|{}", l.job_id, l.setup, l.feature, l.ceiling, l.idle));
            self.polls = 0;
            Ok(())
        }
        fn exited(&mut self) -> Option<bool> {
            self.polls += 1;
            (self.polls > self.exit_after).then_some(self.success)
        }
        fn transcript(&self, _: &str) -> Option<String> {
            Some(self.last.clone())
        }
        fn cancel(&mut self, job_id: &str) {
            self.cancelled.borrow_mut().push(job_id.to_string());
        }
        fn check(&mut self, w: &Path, _: &str) -> bool {
            let name = w.file_name().unwrap().to_string_lossy().to_string();
            if name.ends_with("-check-reference") {
                true
            } else if name.ends_with("-check-regression") {
                self.regression_green
            } else if name.ends_with("-check-base") {
                false
            } else {
                self.checks_ok
            }
        }
        fn apply_patch(&mut self, _: &Path, _: &Path) -> Result<(), String> {
            Ok(())
        }
        fn head(&self, _: &Path) -> String {
            "deadbeef".to_string()
        }
        fn remove_worktree(&mut self, w: &Path) {
            self.removed.push(w.to_path_buf());
        }
        fn now(&self) -> f64 {
            self.clock
        }
        fn pause(&mut self) {
            self.clock += self.step;
            if let Some(next) = self.transcripts.pop_front() {
                self.last = next;
            }
        }
    }

    fn finishing(transcript: &str) -> Fake {
        let mut f = Fake::new(vec![]);
        f.last = transcript.to_string();
        f.exit_after = 0;
        f
    }

    fn task() -> TaskFile {
        parse_task(TASK).unwrap()
    }

    fn store() -> tempfile::TempDir {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tasks_dir(tmp.path())).unwrap();
        std::fs::write(tasks_dir(tmp.path()).join("t1.md"), TASK).unwrap();
        tmp
    }

    fn setups(names: &[&str]) -> Vec<String> {
        names.iter().map(|s| s.to_string()).collect()
    }

    fn rows(root: &Path) -> Vec<Value> {
        std::fs::read_to_string(runs_path(root)).unwrap_or_default().lines().map(|l| serde_json::from_str(l).unwrap()).collect()
    }

    #[test]
    fn bench_task_parser_reads_id_base_check_forbid_and_body() {
        let t = task();
        assert_eq!(t.id, "t1");
        assert_eq!(t.base, "abc123");
        assert_eq!(t.check, vec!["cargo test -- a", "cargo test -- b"]);
        assert_eq!(t.forbid, vec![".bee/tmp/secret", "refs/heads/fix"]);
        assert_eq!(t.body, "Fix the thing.\n");
    }

    #[test]
    fn bench_task_parser_refuses_a_file_missing_base_or_check() {
        let no_base = "---\nid: t1\ncheck: true\n---\nbody\n";
        let no_check = "---\nid: t1\nbase: abc\n---\nbody\n";
        let empty_check = "---\nid: t1\nbase: abc\ncheck:\n---\nbody\n";
        assert!(parse_task(no_base).unwrap_err().contains("`base`"));
        assert!(parse_task(no_check).unwrap_err().contains("`check`"));
        assert!(parse_task(empty_check).unwrap_err().contains("`check`"));
        assert!(parse_task("no frontmatter").is_err());
    }

    #[test]
    fn bench_task_parser_takes_a_scalar_check_and_no_forbid() {
        let t = parse_task("---\nid: t2\nbase: abc\ncheck: cargo test\n---\nbody\n").unwrap();
        assert_eq!(t.check, vec!["cargo test"]);
        assert!(t.forbid.is_empty());
    }

    #[test]
    fn bench_meter_counts_one_usage_per_message_id() {
        let text = format!("{}{}{}{{\"type\":\"user\"}}\nnot json\n{}", line("m1", 10, 100), line("m1", 10, 100), line("m2", 5, 50), line("m1", 10, 100));
        let t = meter(&text);
        assert_eq!(t, Tokens { input: 2, output: 15, cache_read: 150, cache_write: 4 });
    }

    #[test]
    fn bench_meter_ignores_a_usage_with_no_message_id() {
        let text = "{\"message\":{\"usage\":{\"output_tokens\":99}}}\n";
        assert_eq!(meter(text), Tokens::default());
    }

    #[test]
    fn bench_caps_default_to_the_owners_numbers_and_read_the_config_block() {
        let d = Caps::from_config(&json!({}));
        assert_eq!(
            (d.run_output, d.run_cache_read, d.run_secs, d.idle_secs, d.batch_output, d.batch_cache_read, d.max_capped),
            (100_000, 8_500_000, 2700, 900, 1_500_000, 125_000_000, 3)
        );
        let c = Caps::from_config(&json!({"bench": {"run_output": 7, "max_capped": 1}}));
        assert_eq!((c.run_output, c.max_capped, c.run_cache_read), (7, 1, 8_500_000));
    }

    #[test]
    fn bench_run_crossing_the_output_cap_is_cancelled_and_recorded_capped() {
        let tmp = store();
        let caps = Caps { run_output: 100, ..Caps::default() };
        let mut host = Fake::new(vec![line("m1", 50, 0), format!("{}{}", line("m1", 50, 0), line("m2", 80, 0))]);
        let r = run_batch(tmp.path(), &mut host, &caps, "b1", &[task()], &setups(&["opus"]), 1, false, TS);
        assert_eq!(host.cancelled.borrow().as_slice(), ["bench-b1-t1-opus-1"]);
        assert_eq!(r.rows.len(), 1);
        assert_eq!((r.rows[0]["outcome"].as_str(), r.rows[0]["cap"].as_str()), (Some("capped"), Some("run_output")));
        assert_eq!(r.rows[0]["tokens"]["output"], 130);
    }

    #[test]
    fn bench_run_crossing_the_cache_read_cap_or_the_time_cap_names_that_cap() {
        let tmp = store();
        let caps = Caps { run_cache_read: 10, ..Caps::default() };
        let mut host = Fake::new(vec![line("m1", 1, 11)]);
        let r = run_batch(tmp.path(), &mut host, &caps, "b1", &[task()], &setups(&["opus"]), 1, false, TS);
        assert_eq!(r.rows[0]["cap"], "run_cache_read");
        let caps = Caps { run_secs: 3, ..Caps::default() };
        let mut host = Fake::new(vec![]);
        host.step = 2.0;
        let r = run_batch(tmp.path(), &mut host, &caps, "b2", &[task()], &setups(&["opus"]), 1, false, TS);
        assert_eq!(r.rows[0]["cap"], "run_secs");
        assert_eq!(r.rows[0]["outcome"], "capped");
    }

    #[test]
    fn bench_run_within_the_caps_is_never_cancelled() {
        let tmp = store();
        let mut host = finishing(&line("m1", 10, 10));
        let r = run_batch(tmp.path(), &mut host, &Caps::default(), "b1", &[task()], &setups(&["opus"]), 1, false, TS);
        assert!(host.cancelled.borrow().is_empty());
        assert_eq!((r.rows[0]["outcome"].as_str(), r.rows[0]["cap"].is_null()), (Some("correct"), true));
    }

    #[test]
    fn bench_batch_stops_before_a_launch_when_the_budget_is_below_one_runs_cap() {
        let tmp = store();
        let caps = Caps { run_output: 100, batch_output: 150, ..Caps::default() };
        let mut host = finishing(&line("m1", 60, 0));
        let r = run_batch(tmp.path(), &mut host, &caps, "b1", &[task()], &setups(&["a", "b", "c"]), 1, false, TS);
        assert_eq!(r.rows.len(), 1);
        assert_eq!(host.launched.borrow().len(), 1);
        assert!(r.stopped.unwrap().contains("batch_output"));
        let caps = Caps { run_output: 1, run_cache_read: 100, batch_output: 1_000, batch_cache_read: 150, ..Caps::default() };
        let mut host = finishing(&line("m1", 1, 100));
        let r = run_batch(tmp.path(), &mut host, &caps, "b2", &[task()], &setups(&["a", "b"]), 1, false, TS);
        assert_eq!(r.rows.len(), 1);
        assert!(r.stopped.unwrap().contains("batch_cache_read"));
    }

    #[test]
    fn bench_batch_stops_after_max_capped_capped_runs() {
        let tmp = store();
        let caps = Caps { run_output: 5, max_capped: 2, ..Caps::default() };
        let mut host = Fake::new(vec![line("m1", 9, 0)]);
        let r = run_batch(tmp.path(), &mut host, &caps, "b1", &[task()], &setups(&["a", "b", "c", "d"]), 1, false, TS);
        assert_eq!(r.rows.len(), 2);
        assert!(r.stopped.unwrap().contains("max_capped"));
        assert!(r.rows.iter().all(|row| row["outcome"] == "capped"));
    }

    #[test]
    fn bench_transcript_naming_a_forbid_entry_is_contaminated() {
        let tmp = store();
        let text = format!("{}{{\"cmd\":\"cat .bee/tmp/secret\"}}\n", line("m1", 10, 10));
        let mut host = finishing(&text);
        let r = run_batch(tmp.path(), &mut host, &Caps::default(), "b1", &[task()], &setups(&["opus"]), 1, false, TS);
        assert_eq!(r.rows[0]["outcome"], "contaminated");
        assert!(names_forbidden("see refs/heads/fix", &task().forbid));
        assert!(!names_forbidden("clean", &task().forbid));
    }

    #[test]
    fn bench_outcome_is_wrong_when_a_check_fails_and_error_when_the_run_fails() {
        let tmp = store();
        let mut host = finishing(&line("m1", 1, 1));
        host.checks_ok = false;
        let r = run_batch(tmp.path(), &mut host, &Caps::default(), "b1", &[task()], &setups(&["opus"]), 1, false, TS);
        assert_eq!(r.rows[0]["outcome"], "wrong");
        assert_eq!(r.rows[0]["checks"].as_array().unwrap().len(), 2);
        let mut host = finishing(&line("m1", 1, 1));
        host.success = false;
        let r = run_batch(tmp.path(), &mut host, &Caps::default(), "b2", &[task()], &setups(&["opus"]), 1, false, TS);
        assert_eq!(r.rows[0]["outcome"], "error");
        let mut host = finishing("");
        host.worktree_fails = true;
        let r = run_batch(tmp.path(), &mut host, &Caps::default(), "b3", &[task()], &setups(&["opus"]), 1, false, TS);
        assert_eq!(r.rows[0]["outcome"], "error");
        assert!(host.launched.borrow().is_empty());
    }

    #[test]
    fn bench_each_run_appends_one_row_with_the_schema_and_the_run_facts() {
        let tmp = store();
        let mut host = finishing(&line("m1", 10, 20));
        run_batch(tmp.path(), &mut host, &Caps::default(), "b1", &[task()], &setups(&["opus", "sonnet"]), 2, false, TS);
        let written = rows(tmp.path());
        assert_eq!(written.len(), 4);
        let first = &written[0];
        assert_eq!(first["schema"], ROW_SCHEMA);
        assert_eq!((first["task"].as_str(), first["setup"].as_str(), first["k"].as_u64()), (Some("t1"), Some("opus"), Some(1)));
        assert_eq!((first["base"].as_str(), first["commit"].as_str(), first["batch"].as_str()), (Some("abc123"), Some("deadbeef"), Some("b1")));
        assert_eq!(first["tokens"], json!({"input": 1, "output": 10, "cache_read": 20, "cache_write": 2}));
        assert_eq!(written[3]["setup"], "sonnet");
        assert_eq!(written[3]["k"], 2);
    }

    #[test]
    fn bench_run_launches_with_the_feature_and_the_caps_and_finishes_a_task_before_the_next() {
        let tmp = store();
        let mut other = task();
        other.id = "t0".to_string();
        let mut host = finishing(&line("m1", 1, 1));
        run_batch(tmp.path(), &mut host, &Caps::default(), "b1", &[task(), other], &setups(&["opus", "sonnet"]), 1, false, TS);
        let launched = host.launched.borrow().clone();
        assert_eq!(launched[0], "bench-b1-t1-opus-1|opus|bench-t1|2700|900");
        assert_eq!(launched.iter().map(|l| l.split('|').next().unwrap()).collect::<Vec<_>>(), ["bench-b1-t1-opus-1", "bench-b1-t1-sonnet-1", "bench-b1-t0-opus-1", "bench-b1-t0-sonnet-1"]);
    }

    #[test]
    fn bench_worktrees_are_removed_after_scoring_unless_keep() {
        let tmp = store();
        let mut host = finishing(&line("m1", 1, 1));
        run_batch(tmp.path(), &mut host, &Caps::default(), "b1", &[task()], &setups(&["opus"]), 1, false, TS);
        assert_eq!(host.removed.len(), 1);
        let name = host.removed[0].file_name().unwrap().to_string_lossy().to_string();
        assert!(name.ends_with("--bench-t1-opus-1"), "{name}");
        let mut host = finishing(&line("m1", 1, 1));
        run_batch(tmp.path(), &mut host, &Caps::default(), "b2", &[task()], &setups(&["opus"]), 1, true, TS);
        assert!(host.removed.is_empty());
    }

    #[test]
    fn bench_run_verb_parses_its_flags_and_leaves_other_verbs_alone() {
        let a = |w: &[&str]| w.iter().map(OsString::from).collect::<Vec<_>>();
        let o = parse(&a(&["bench", "run", "--tasks", "t1,t2", "--setups", "opus", "--runs", "2", "--json", "--dry-run", "--keep"])).unwrap();
        assert!(o.json() && o.flags.contains("dry-run") && o.flags.contains("keep"));
        assert_eq!(csv(&o, "tasks").unwrap(), ["t1", "t2"]);
        assert_eq!(runs_flag(&o).unwrap(), 2);
        assert!(parse(&a(&["bench", "other"])).is_none());
        assert!(parse(&a(&["bench", "run", "--bogus"])).is_none());
        assert!(parse(&a(&["eval", "run"])).is_none());
    }

    #[test]
    fn bench_dry_run_lists_the_planned_runs_and_writes_nothing() {
        let tmp = store();
        let a = |w: &[&str]| w.iter().map(OsString::from).collect::<Vec<_>>();
        let o = parse(&a(&["bench", "run", "--tasks", "t1", "--setups", "opus,sonnet", "--runs", "2", "--dry-run"])).unwrap();
        let mut host = finishing(&line("m1", 1, 1));
        let out = execute(tmp.path(), &o, Some(&mut host), TS).unwrap();
        assert!(host.launched.borrow().is_empty() && host.removed.is_empty());
        let planned: Vec<String> = out["planned"].as_array().unwrap().iter().map(|p| format!("{}|{}|{}", p["task"].as_str().unwrap(), p["setup"].as_str().unwrap(), p["k"])).collect();
        assert_eq!(planned, ["t1|opus|1", "t1|opus|2", "t1|sonnet|1", "t1|sonnet|2"]);
        assert!(out["planned"][0]["worktree"].as_str().unwrap().ends_with("--bench-t1-opus-1"));
        assert_eq!(out["caps"]["run_output"], 100_000);
        assert!(!runs_path(tmp.path()).exists());
        assert!(!tmp.path().join(".bee").join("bench").join("runs.jsonl").exists());
        let text = render_text(&out);
        assert!(text.contains("dry run") && text.contains("t1 sonnet #2"), "{text}");
    }

    #[test]
    fn bench_run_refuses_an_unknown_task_before_any_launch() {
        let tmp = store();
        let a = |w: &[&str]| w.iter().map(OsString::from).collect::<Vec<_>>();
        let o = parse(&a(&["bench", "run", "--tasks", "nope", "--setups", "opus"])).unwrap();
        let mut host = finishing("");
        let err = execute(tmp.path(), &o, Some(&mut host), TS).unwrap_err();
        assert!(err.contains("nope"), "{err}");
        assert!(host.launched.borrow().is_empty());
    }

    #[test]
    fn bench_config_reference_documents_every_cap_key_with_the_owners_default() {
        let doc = include_str!("../../../../../../docs/config-reference.md");
        let section = doc.split("### `bench`").nth(1).unwrap().split("\n### ").next().unwrap();
        let caps = caps_json(&Caps::default());
        for (key, value) in caps.as_object().unwrap() {
            let row = section.lines().find(|l| l.starts_with(&format!("| `{key}` |"))).unwrap_or_else(|| panic!("no row for {key}"));
            assert!(row.ends_with(&format!("| `{value}` |")), "{row}");
        }
    }

    fn fixture_row(batch: &str, task: &str, setup: &str, k: u32, outcome: &str, out: u64, cr: u64, secs: u64) -> Value {
        json!({"schema": ROW_SCHEMA, "batch": batch, "task": task, "setup": setup, "k": k, "outcome": outcome, "tokens": {"output": out, "cache_read": cr, "cache_write": 0, "input": 0}, "secs": secs})
    }

    fn report_store() -> tempfile::TempDir {
        let tmp = store();
        let rows = [
            fixture_row("b1", "t1", "opus", 1, "correct", 100, 1000, 60),
            fixture_row("b1", "t1", "opus", 2, "capped", 300, 3000, 180),
            fixture_row("b1", "t1", "opus", 3, "contaminated", 200, 2000, 120),
            fixture_row("b1", "t1", "sonnet", 1, "wrong", 50, 500, 30),
            fixture_row("b2", "t1", "opus", 1, "correct", 900, 9000, 900),
            fixture_row("b2", "t2", "opus", 1, "correct", 10, 20, 5),
        ];
        for r in &rows {
            append_jsonl(&runs_path(tmp.path()), r).unwrap();
        }
        tmp
    }

    fn report_opts(w: &[&str]) -> Opts {
        let mut a = vec!["bench", "report"];
        a.extend_from_slice(w);
        parse(&a.iter().map(OsString::from).collect::<Vec<_>>()).unwrap()
    }

    fn find<'a>(rows: &'a [Value], task: &str, setup: &str) -> &'a Value {
        rows.iter().find(|r| r["task"] == task && r["setup"] == setup).unwrap()
    }

    #[test]
    fn bench_report_prints_one_row_per_task_and_setup_with_counts_and_spread() {
        let tmp = report_store();
        let out = report(tmp.path(), &report_opts(&["--batch", "b1"])).unwrap();
        let rows = out["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 2);
        let r = find(rows, "t1", "opus");
        assert_eq!((r["runs"].as_u64(), r["correct"].as_u64(), r["capped"].as_u64(), r["contaminated"].as_u64()), (Some(3), Some(1), Some(1), Some(1)));
        assert_eq!((r["output"]["mean"].as_u64(), r["output"]["min"].as_u64(), r["output"]["max"].as_u64()), (Some(200), Some(100), Some(300)));
        assert_eq!((r["cache_read"]["mean"].as_u64(), r["cache_read"]["min"].as_u64(), r["cache_read"]["max"].as_u64()), (Some(2000), Some(1000), Some(3000)));
        assert_eq!((r["secs"]["mean"].as_u64(), r["secs"]["min"].as_u64(), r["secs"]["max"].as_u64()), (Some(120), Some(60), Some(180)));
        let s = find(rows, "t1", "sonnet");
        assert_eq!((s["runs"].as_u64(), s["correct"].as_u64(), s["capped"].as_u64()), (Some(1), Some(0), Some(0)));
    }

    #[test]
    fn bench_report_without_a_batch_pools_every_batch_and_a_capped_run_is_not_correct() {
        let tmp = report_store();
        let out = report(tmp.path(), &report_opts(&[])).unwrap();
        let rows = out["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 3);
        let r = find(rows, "t1", "opus");
        assert_eq!((r["runs"].as_u64(), r["correct"].as_u64(), r["capped"].as_u64()), (Some(4), Some(2), Some(1)));
        assert_eq!(r["output"]["max"].as_u64(), Some(900));
    }

    #[test]
    fn bench_report_text_has_a_row_per_group_and_a_footer_naming_what_it_cannot_show() {
        let tmp = report_store();
        let out = report(tmp.path(), &report_opts(&["--batch", "b1"])).unwrap();
        let text = render_report(&out);
        assert!(text.contains("t1") && text.contains("opus") && text.contains("sonnet"), "{text}");
        assert!(text.contains("100-300"), "{text}");
        let footer = out["footer"].as_str().unwrap();
        assert!(footer.contains("run count") && footer.contains("one repo") && footer.contains("task choice"), "{footer}");
        assert!(text.contains(footer), "{text}");
    }

    #[test]
    fn bench_report_json_carries_the_same_rows_as_the_text() {
        let tmp = report_store();
        let out = report(tmp.path(), &report_opts(&["--json"])).unwrap();
        let rows = out["rows"].as_array().unwrap();
        let text = render_report(&out);
        for r in rows {
            assert!(text.contains(r["task"].as_str().unwrap()) && text.contains(r["setup"].as_str().unwrap()));
        }
        assert!(report_opts(&["--json"]).json());
    }

    #[test]
    fn bench_report_text_prints_the_same_counts_and_spread_as_the_json_rows() {
        let tmp = report_store();
        let out = report(tmp.path(), &report_opts(&["--json"])).unwrap();
        let text = render_report(&out);
        let cell = |v: &Value| format!("{} ({}-{})", v["mean"], v["min"], v["max"]);
        for r in out["rows"].as_array().unwrap() {
            let want = format!(
                "  {} {}: runs {} correct {} capped {} contaminated {} | output {} | cache_read {} | secs {}",
                r["task"].as_str().unwrap(),
                r["setup"].as_str().unwrap(),
                r["runs"],
                r["correct"],
                r["capped"],
                r["contaminated"],
                cell(&r["output"]),
                cell(&r["cache_read"]),
                cell(&r["secs"])
            );
            assert!(text.lines().any(|l| l == want), "{want}\n{text}");
        }
        assert!(text.contains("  t1 opus: runs 4 correct 2 capped 1 contaminated 1 | output 375 (100-900) | cache_read 3750 (1000-9000) | secs 315 (60-900)"), "{text}");
    }

    #[test]
    fn bench_report_counts_each_outcome_in_its_own_column() {
        let tmp = store();
        for (k, outcome) in ["contaminated", "contaminated", "capped", "wrong", "correct", "error"].iter().enumerate() {
            append_jsonl(&runs_path(tmp.path()), &fixture_row("b1", "t1", "opus", k as u32 + 1, outcome, 1, 1, 1)).unwrap();
        }
        let out = report(tmp.path(), &report_opts(&[])).unwrap();
        let r = find(out["rows"].as_array().unwrap(), "t1", "opus");
        assert_eq!((r["runs"].as_u64(), r["correct"].as_u64(), r["capped"].as_u64(), r["contaminated"].as_u64()), (Some(6), Some(1), Some(1), Some(2)));
    }

    #[test]
    fn bench_report_with_no_runs_file_is_an_empty_report_not_an_error() {
        let tmp = store();
        let out = report(tmp.path(), &report_opts(&[])).unwrap();
        assert!(out["rows"].as_array().unwrap().is_empty());
        assert!(render_report(&out).contains("no runs"));
    }

    #[test]
    fn bench_report_verb_parses_batch_and_json_only() {
        let a = |w: &[&str]| w.iter().map(OsString::from).collect::<Vec<_>>();
        assert_eq!(report_opts(&["--batch", "b1"]).values.get("batch").map(String::as_str), Some("b1"));
        assert!(parse(&a(&["bench", "report", "--tasks", "t1"])).is_none());
        assert!(parse(&a(&["bench", "run", "--batch", "b1"])).is_none());
    }

    const VERSIONED: &str = "---\nid: t9\nbase: abc123\nsuite_version: 2\ncategory: known-bug\ncheck: true\n---\nbody\n";

    #[test]
    fn bench_task_parser_reads_suite_version_and_category_and_refuses_an_unknown_category() {
        let t = parse_task(VERSIONED).unwrap();
        assert_eq!((t.suite_version.as_str(), t.category.as_str()), ("2", "known-bug"));
        let plain = task();
        assert_eq!((plain.suite_version.as_str(), plain.category.as_str()), ("", ""));
        let bad = VERSIONED.replace("known-bug", "folklore");
        assert!(parse_task(&bad).unwrap_err().contains("folklore"));
        for c in CATEGORIES {
            assert!(parse_task(&VERSIONED.replace("known-bug", c)).is_ok(), "{c}");
        }
    }

    #[test]
    fn bench_each_run_row_carries_the_suite_version_and_category() {
        let tmp = store();
        let mut t = task();
        t.suite_version = "2".to_string();
        t.category = "feature".to_string();
        let mut host = finishing(&line("m1", 1, 1));
        run_batch(tmp.path(), &mut host, &Caps::default(), "b1", &[t], &setups(&["opus"]), 1, false, TS);
        let first = &rows(tmp.path())[0];
        assert_eq!((first["suite_version"].as_str(), first["category"].as_str()), (Some("2"), Some("feature")));
    }

    #[test]
    fn bench_report_groups_by_suite_version_and_category() {
        let tmp = store();
        let put = |suite: Option<&str>, category: Option<&str>, task: &str, outcome: &str| {
            let mut r = fixture_row("b1", task, "opus", 1, outcome, 1, 1, 1);
            if let Some(s) = suite {
                r["suite_version"] = json!(s);
            }
            if let Some(c) = category {
                r["category"] = json!(c);
            }
            append_jsonl(&runs_path(tmp.path()), &r).unwrap();
        };
        put(Some("1"), Some("feature"), "a", "correct");
        put(Some("1"), Some("known-bug"), "b", "wrong");
        put(Some("2"), Some("feature"), "a", "correct");
        put(None, None, "old", "correct");
        let out = report(tmp.path(), &report_opts(&[])).unwrap();
        let keys: Vec<(String, String, String)> = out["rows"].as_array().unwrap().iter().map(|r| (r["suite_version"].as_str().unwrap().to_string(), r["category"].as_str().unwrap().to_string(), r["task"].as_str().unwrap().to_string())).collect();
        assert_eq!(
            keys,
            [("1", "feature", "a"), ("1", "known-bug", "b"), ("2", "feature", "a"), ("unversioned", "uncategorized", "old")].map(|(s, c, t)| (s.to_string(), c.to_string(), t.to_string()))
        );
        let text = render_report(&out);
        for header in ["suite 1 / feature", "suite 1 / known-bug", "suite 2 / feature", "suite unversioned / uncategorized"] {
            assert!(text.lines().any(|l| l == header), "{header}\n{text}");
        }
    }

    #[test]
    fn bench_check_only_verb_parses_its_flag_and_needs_no_setups() {
        let tmp = store();
        std::fs::create_dir_all(solutions_dir(tmp.path())).unwrap();
        std::fs::create_dir_all(regressions_dir(tmp.path())).unwrap();
        std::fs::write(solutions_dir(tmp.path()).join("t1.patch"), "").unwrap();
        std::fs::write(regressions_dir(tmp.path()).join("t1.patch"), "").unwrap();
        let a = |w: &[&str]| w.iter().map(OsString::from).collect::<Vec<_>>();
        let o = parse(&a(&["bench", "run", "--tasks", "t1", "--check-only"])).unwrap();
        assert!(o.flags.contains("check-only"));
        let mut host = Fake::new(vec![]);
        let out = execute(tmp.path(), &o, Some(&mut host), TS).unwrap();
        assert_eq!(out["check_only"], true);
        assert!(host.launched.borrow().is_empty());
        assert!(!runs_path(tmp.path()).exists());
        assert!(parse(&a(&["bench", "report", "--check-only"])).is_none());
    }

    #[test]
    fn bench_check_only_holds_when_base_is_red_reference_green_and_regression_red() {
        let tmp = store();
        std::fs::create_dir_all(solutions_dir(tmp.path())).unwrap();
        std::fs::create_dir_all(regressions_dir(tmp.path())).unwrap();
        std::fs::write(solutions_dir(tmp.path()).join("t1.patch"), "").unwrap();
        std::fs::write(regressions_dir(tmp.path()).join("t1.patch"), "").unwrap();
        let mut host = Fake::new(vec![]);
        let out = check_only(tmp.path(), &mut host, &[task()]);
        assert_eq!(out["ok"], true);
        let r = &out["rows"][0];
        assert_eq!((r["base_red"].as_bool(), r["reference_green"].as_bool(), r["regression_red"].as_bool()), (Some(true), Some(true), Some(true)));
        assert_eq!(host.removed.len(), 3);
        assert!(render_check_only(&out).contains("every task holds"));
    }

    #[test]
    fn bench_check_only_flags_a_seeded_regression_that_stays_green() {
        let tmp = store();
        std::fs::create_dir_all(solutions_dir(tmp.path())).unwrap();
        std::fs::create_dir_all(regressions_dir(tmp.path())).unwrap();
        std::fs::write(solutions_dir(tmp.path()).join("t1.patch"), "").unwrap();
        std::fs::write(regressions_dir(tmp.path()).join("t1.patch"), "").unwrap();
        let mut host = Fake::new(vec![]);
        host.regression_green = true;
        let out = check_only(tmp.path(), &mut host, &[task()]);
        assert_eq!(out["ok"], false);
        assert_eq!(out["rows"][0]["regression_red"], false);
        assert_eq!(out["rows"][0]["ok"], false);
        assert!(render_check_only(&out).contains("regression red FAIL"));
    }

    #[test]
    fn bench_check_only_reports_a_missing_patch_instead_of_passing() {
        let tmp = store();
        let mut host = Fake::new(vec![]);
        let out = check_only(tmp.path(), &mut host, &[task()]);
        assert_eq!(out["ok"], false);
        assert_eq!(out["rows"][0]["reference_green"], Value::Null);
        assert!(out["rows"][0]["notes"][0].as_str().unwrap().contains("no patch"));
    }

    fn git_in(dir: &Path, args: &[&str]) -> String {
        let out = Command::new("git").arg("-C").arg(dir).args(["-c", "user.name=t", "-c", "user.email=t@t"]).args(args).output().unwrap();
        assert!(out.status.success(), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    #[test]
    fn bench_check_only_in_real_worktrees_turns_a_seeded_regression_red() {
        let tmp = tempfile::tempdir().unwrap();
        let repo = tmp.path().join("repo");
        std::fs::create_dir_all(tasks_dir(&repo)).unwrap();
        std::fs::create_dir_all(solutions_dir(&repo)).unwrap();
        std::fs::create_dir_all(regressions_dir(&repo)).unwrap();
        git_in(&repo, &["init", "-q"]);
        std::fs::write(repo.join("f.txt"), "broken\n").unwrap();
        git_in(&repo, &["add", "f.txt"]);
        git_in(&repo, &["commit", "-q", "-m", "base"]);
        let base = git_in(&repo, &["rev-parse", "HEAD"]);
        let diff = |content: &str| {
            std::fs::write(repo.join("f.txt"), content).unwrap();
            let d = git_in(&repo, &["diff"]);
            git_in(&repo, &["checkout", "-q", "--", "f.txt"]);
            format!("{d}\n")
        };
        std::fs::write(solutions_dir(&repo).join("fix.patch"), diff("fixed\n")).unwrap();
        std::fs::write(regressions_dir(&repo).join("fix.patch"), diff("still broken\n")).unwrap();
        let source = format!("---\nid: fix\nbase: {base}\ncategory: known-bug\ncheck: grep -qx fixed f.txt\n---\nbody\n");
        std::fs::write(tasks_dir(&repo).join("fix.md"), source).unwrap();
        let tasks = [load_task(&repo, "fix").unwrap()];
        let mut host = RealHost::new(&repo).unwrap();
        let out = check_only(&repo, &mut host, &tasks);
        assert_eq!(out["ok"], true, "{out}");
        std::fs::write(regressions_dir(&repo).join("fix.patch"), diff("fixed\n")).unwrap();
        let out = check_only(&repo, &mut host, &tasks);
        assert_eq!(out["ok"], false, "{out}");
        assert_eq!(out["rows"][0]["regression_red"], false);
        assert_eq!(out["rows"][0]["base_red"], true);
    }

    #[test]
    fn bench_shipped_suite_has_one_task_per_category_with_both_patches() {
        let bench = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../.bee/bench");
        let mut seen = BTreeSet::new();
        for entry in std::fs::read_dir(bench.join("tasks")).unwrap() {
            let path = entry.unwrap().path();
            let task = parse_task(&std::fs::read_to_string(&path).unwrap()).unwrap();
            assert_eq!(path.file_stem().unwrap().to_string_lossy(), task.id);
            assert_eq!(task.suite_version, "1", "{}", task.id);
            assert!(seen.insert(task.category.clone()), "two tasks in {}", task.category);
            for dir in ["solutions", "regressions"] {
                assert!(bench.join(dir).join(format!("{}.patch", task.id)).is_file(), "{dir}/{}", task.id);
            }
        }
        assert_eq!(seen, CATEGORIES.iter().map(|c| c.to_string()).collect::<BTreeSet<_>>());
    }
}
