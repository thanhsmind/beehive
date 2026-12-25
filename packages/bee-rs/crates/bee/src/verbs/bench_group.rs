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
pub const COMPLEXITIES: [&str; 2] = ["simple", "standard"];
const NO_VARIANT: &str = "none";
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
    pub complexity: String,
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
    let complexity = lists.remove("complexity").and_then(|v| v.into_iter().next()).unwrap_or_default();
    if !complexity.is_empty() && !COMPLEXITIES.contains(&complexity.as_str()) {
        return Err(format!("the task file names complexity `{complexity}`; one of {}", COMPLEXITIES.join(", ")));
    }
    Ok(TaskFile { id, base, check, forbid, suite_version, category, complexity, body: body.trim_start_matches('\n').to_string() })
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Drop {
    PreambleReference,
    CriticalDigest,
    AgentsBullets(String),
    LeaderSection(String),
}

impl Drop {
    fn parse(raw: &str) -> Result<Drop, String> {
        let (kind, arg) = match raw.split_once(':') {
            Some((k, a)) => (k, a.trim()),
            None => (raw, ""),
        };
        match (kind, arg.is_empty()) {
            ("preamble-reference", true) => Ok(Drop::PreambleReference),
            ("critical-digest", true) => Ok(Drop::CriticalDigest),
            ("agents-bullets", false) => Ok(Drop::AgentsBullets(arg.to_string())),
            ("leader-section", false) => Ok(Drop::LeaderSection(arg.to_string())),
            _ => Err(format!("unknown drop group `{raw}`; one of preamble-reference, critical-digest, agents-bullets:<text>, leader-section:<heading>")),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Routing {
    Single,
    Complexity { small_model: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Variant {
    pub name: String,
    pub drops: Vec<Drop>,
    pub routing: Routing,
}

impl Variant {
    pub fn model_for(&self, task: &TaskFile, setup: &str) -> String {
        match &self.routing {
            Routing::Complexity { small_model } if task.complexity == "simple" => small_model.clone(),
            _ => setup.to_string(),
        }
    }
}

pub fn parse_variants(source: &str) -> Result<Vec<Variant>, String> {
    let value: Value = serde_json::from_str(source).map_err(|e| format!("the variants file is not JSON: {e}"))?;
    let items = value["variants"].as_array().filter(|a| !a.is_empty()).ok_or("the variants file has no `variants` list")?;
    let mut out: Vec<Variant> = Vec::new();
    for item in items {
        let name = item["name"].as_str().filter(|n| !n.is_empty() && *n != NO_VARIANT).ok_or("a variant has no usable `name`")?.to_string();
        if out.iter().any(|v| v.name == name) {
            return Err(format!("the variants file names `{name}` twice"));
        }
        let drops = item["drop"]
            .as_array()
            .map(|a| a.iter().map(|d| d.as_str().ok_or_else(|| format!("variant `{name}` has a drop that is not text")).and_then(Drop::parse)).collect::<Result<Vec<_>, _>>())
            .transpose()?
            .unwrap_or_default();
        let routing = match item["routing"].as_str().unwrap_or("single") {
            "single" => Routing::Single,
            "complexity" => Routing::Complexity {
                small_model: item["small_model"].as_str().filter(|m| !m.is_empty()).ok_or_else(|| format!("variant `{name}` routes by complexity and needs `small_model`"))?.to_string(),
            },
            other => return Err(format!("variant `{name}` names routing `{other}`; one of single, complexity")),
        };
        out.push(Variant { name, drops, routing });
    }
    Ok(out)
}

fn drop_blocks(text: &str, is_start: &dyn Fn(&str) -> bool, is_end: &dyn Fn(&str) -> bool) -> Option<String> {
    let mut kept: Vec<&str> = Vec::new();
    let mut skipping = false;
    let mut hit = false;
    for line in text.split('\n') {
        if skipping && is_end(line) {
            skipping = false;
        }
        if !skipping && is_start(line) {
            skipping = true;
            hit = true;
        }
        if !skipping {
            kept.push(line);
        }
    }
    hit.then(|| kept.join("\n"))
}

fn rewrite(path: &Path, f: &dyn Fn(&str) -> Option<String>, what: &str) -> Result<(), String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let next = f(&text).ok_or_else(|| format!("{what} matched nothing in {}", path.display()))?;
    std::fs::write(path, next).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

pub fn apply_drops(root: &Path, worktree: &Path, drops: &[Drop]) -> Result<(), String> {
    let inside = worktree != root && !worktree.starts_with(root) && worktree.file_name().is_some_and(|n| n.to_string_lossy().contains("--bench-"));
    if !inside {
        return Err(format!("{} is not a bench run worktree; a variant never touches the store checkout", worktree.display()));
    }
    for drop in drops {
        match drop {
            Drop::PreambleReference => {
                let path = worktree.join(".bee/config.json");
                let mut config: Value = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(|| json!({}));
                config["preamble"]["layers"] = json!(["core", "project", "task"]);
                std::fs::write(&path, serde_json::to_string_pretty(&config).unwrap_or_default()).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
            }
            Drop::CriticalDigest => rewrite(
                &worktree.join("docs/knowledge/index.md"),
                &|t| drop_blocks(t, &|l| l.trim() == "## Critical patterns", &|l| l.starts_with("## ") && l.trim() != "## Critical patterns"),
                "the critical digest",
            )?,
            Drop::AgentsBullets(text) => rewrite(
                &worktree.join("AGENTS.md"),
                &|t| drop_blocks(t, &|l| l.starts_with("- ") && l.contains(text.as_str()), &|l| !l.starts_with(' ') && !l.is_empty()),
                &format!("the AGENTS.md bullet group `{text}`"),
            )?,
            Drop::LeaderSection(heading) => rewrite(
                &worktree.join(".bee/LEADER.md"),
                &|t| drop_blocks(t, &|l| l.starts_with("## ") && l[3..].trim() == heading, &|l| l.starts_with("## ")),
                &format!("the LEADER.md section `{heading}`"),
            )?,
        }
    }
    Ok(())
}

pub fn guard_denies(transcript: &str) -> u64 {
    let mut count = 0;
    for line in transcript.lines() {
        let Ok(value) = serde_json::from_str::<Value>(line) else { continue };
        let Some(items) = value["message"]["content"].as_array() else { continue };
        for item in items {
            if item["type"] != "tool_result" || item["is_error"] != true {
                continue;
            }
            let text = match &item["content"] {
                Value::String(s) => s.clone(),
                Value::Array(parts) => parts.iter().filter_map(|p| p["text"].as_str()).collect::<Vec<_>>().join(" "),
                _ => String::new(),
            }
            .to_lowercase();
            if text.contains("guard") || text.contains("refus") {
                count += 1;
            }
        }
    }
    count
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
    fn apply_variant(&mut self, worktree: &Path, drops: &[Drop]) -> Result<(), String>;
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
    pub variant: Option<&'a Variant>,
    pub k: u32,
    pub worktree: PathBuf,
    pub keep: bool,
}

fn run_one(host: &mut dyn Host, caps: &Caps, spec: &RunSpec, ts: &str) -> (Value, Tokens, Outcome) {
    let job_id = format!("bench-{}-{}-{}{}-{}", spec.batch, spec.task.id, spec.variant.map(|v| format!("{}-", v.name)).unwrap_or_default(), spec.setup, spec.k);
    let row = |outcome: Outcome, cap: Option<&str>, tokens: Tokens, secs: f64, commit: &str, checks: Vec<Value>, note: Option<String>, denies: u64| {
        json!({
            "schema": ROW_SCHEMA,
            "batch": spec.batch,
            "ts": ts,
            "task": spec.task.id,
            "setup": spec.setup,
            "variant": spec.variant.map(|v| v.name.as_str()),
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
            "guard_denies": denies,
            "note": note,
        })
    };
    if let Err(why) = host.add_worktree(&spec.worktree, &spec.task.base) {
        return (row(Outcome::Error, None, Tokens::default(), 0.0, "", vec![], Some(why), 0), Tokens::default(), Outcome::Error);
    }
    if let Some(variant) = spec.variant
        && let Err(why) = host.apply_variant(&spec.worktree, &variant.drops)
    {
        if !spec.keep {
            host.remove_worktree(&spec.worktree);
        }
        return (row(Outcome::Error, None, Tokens::default(), 0.0, "", vec![], Some(why), 0), Tokens::default(), Outcome::Error);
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
        return (row(Outcome::Error, None, Tokens::default(), 0.0, "", vec![], Some(why), 0), Tokens::default(), Outcome::Error);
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
    (row(outcome, cap, tokens, secs, &commit, checks, note, guard_denies(&text)), tokens, outcome)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Planned {
    pub task: String,
    pub setup: String,
    pub variant: Option<String>,
    pub k: u32,
    pub worktree: PathBuf,
}

pub fn plan_variants(root: &Path, tasks: &[TaskFile], setups: &[String], variants: &[Variant], runs: u32) -> Vec<Planned> {
    let repo = root.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let parent = root.parent().unwrap_or(root);
    let mut out: Vec<Planned> = Vec::new();
    let named: Vec<Option<&Variant>> = if variants.is_empty() { vec![None] } else { variants.iter().map(Some).collect() };
    for task in tasks {
        for variant in &named {
            for setup in setups {
                let model = variant.map_or_else(|| setup.clone(), |v| v.model_for(task, setup));
                for k in 1..=runs {
                    let label = variant.map(|v| v.name.clone());
                    if out.iter().any(|p| p.task == task.id && p.variant == label && p.setup == model && p.k == k) {
                        continue;
                    }
                    let tag = label.as_ref().map(|n| format!("{n}-")).unwrap_or_default();
                    out.push(Planned { task: task.id.clone(), setup: model.clone(), variant: label, k, worktree: parent.join(format!("{repo}--bench-{}-{tag}{model}-{k}", task.id)) });
                }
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

pub fn run_batch_variants(root: &Path, host: &mut dyn Host, caps: &Caps, batch: &str, tasks: &[TaskFile], setups: &[String], variants: &[Variant], runs: u32, keep: bool, ts: &str) -> BatchResult {
    let mut used = Tokens::default();
    let mut capped = 0u64;
    let mut rows = Vec::new();
    let by_id: HashMap<&str, &TaskFile> = tasks.iter().map(|t| (t.id.as_str(), t)).collect();
    for p in plan_variants(root, tasks, setups, variants, runs) {
        if let Some(name) = caps.batch_cap_short(&used) {
            return BatchResult { rows, stopped: Some(format!("the remaining {name} budget is below one run's cap")) };
        }
        if capped >= caps.max_capped {
            return BatchResult { rows, stopped: Some(format!("{capped} runs were capped (max_capped {})", caps.max_capped)) };
        }
        let variant = p.variant.as_ref().and_then(|n| variants.iter().find(|v| &v.name == n));
        let spec = RunSpec { batch, task: by_id[p.task.as_str()], setup: &p.setup, variant, k: p.k, worktree: p.worktree, keep };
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

    fn apply_variant(&mut self, worktree: &Path, drops: &[Drop]) -> Result<(), String> {
        apply_drops(&self.root, worktree, drops)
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
    let (flag_names, value_names): (&[&str], &[&str]) = if report { (&["json"], &["batch"]) } else { (&["json", "dry-run", "keep", "check-only"], &["tasks", "setups", "runs", "variants"]) };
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
    let variants = match opts.values.get("variants") {
        None => Vec::new(),
        Some(file) => {
            let path = root.join(file);
            parse_variants(&std::fs::read_to_string(&path).map_err(|e| format!("cannot read the variants file {}: {e}", path.display()))?)?
        }
    };
    let caps = Caps::from_config(&crate::state::read_config_value(root));
    if opts.flags.contains("dry-run") {
        let planned: Vec<Value> = plan_variants(root, &tasks, &setups, &variants, runs)
            .iter()
            .map(|p| json!({"task": p.task, "setup": p.setup, "variant": p.variant, "k": p.k, "worktree": p.worktree.to_string_lossy()}))
            .collect();
        return Ok(json!({"dry_run": true, "caps": caps_json(&caps), "planned": planned}));
    }
    let batch = format!("b{}", ts.chars().filter(char::is_ascii_digit).collect::<String>());
    let result = match host {
        Some(h) => run_batch_variants(root, h, &caps, &batch, &tasks, &setups, &variants, runs, opts.flags.contains("keep"), ts),
        None => {
            let mut real = RealHost::new(root)?;
            run_batch_variants(root, &mut real, &caps, &batch, &tasks, &setups, &variants, runs, opts.flags.contains("keep"), ts)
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
            lines.push(format!(
                "  {} {}{} #{} -> {}",
                p["task"].as_str().unwrap_or_default(),
                p["variant"].as_str().map(|v| format!("[{v}] ")).unwrap_or_default(),
                p["setup"].as_str().unwrap_or_default(),
                p["k"],
                p["worktree"].as_str().unwrap_or_default()
            ));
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
    let mut by_variant: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for runs in groups.values().flatten() {
        by_variant.entry(runs["variant"].as_str().filter(|v| !v.is_empty()).unwrap_or(NO_VARIANT).to_string()).or_default().push(runs.clone());
    }
    let variants: Vec<Value> = if by_variant.keys().all(|k| k == NO_VARIANT) {
        Vec::new()
    } else {
        by_variant
            .iter()
            .map(|(name, runs)| {
                let correct = runs.iter().filter(|r| r["outcome"] == "correct").count();
                let column = |f: &dyn Fn(&Value) -> u64| runs.iter().map(f).collect::<Vec<u64>>();
                json!({
                    "variant": name,
                    "runs": runs.len(),
                    "correct": correct,
                    "pass_rate": (correct as f64 / runs.len().max(1) as f64 * 100.0).round() as u64,
                    "output": spread_json(&column(&|r| r["tokens"]["output"].as_u64().unwrap_or(0))),
                    "cache_read": spread_json(&column(&|r| r["tokens"]["cache_read"].as_u64().unwrap_or(0))),
                    "secs": spread_json(&column(&|r| r["secs"].as_u64().unwrap_or(0))),
                    "guard_denies": column(&|r| r["guard_denies"].as_u64().unwrap_or(0)).iter().sum::<u64>(),
                })
            })
            .collect()
    };
    Ok(json!({"batch": batch, "rows": rows, "variants": variants, "footer": REPORT_FOOTER}))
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
    let variants = out["variants"].as_array().cloned().unwrap_or_default();
    if !variants.is_empty() {
        lines.push("per variant: pass rate | output | cache_read | secs | guard denies".to_string());
        let cell = |v: &Value| format!("{} ({}-{})", v["mean"], v["min"], v["max"]);
        for v in &variants {
            lines.push(format!(
                "  {}: pass {}% ({}/{}) | output {} | cache_read {} | secs {} | guard denies {}",
                v["variant"].as_str().unwrap_or_default(),
                v["pass_rate"],
                v["correct"],
                v["runs"],
                cell(&v["output"]),
                cell(&v["cache_read"]),
                cell(&v["secs"]),
                v["guard_denies"],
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
