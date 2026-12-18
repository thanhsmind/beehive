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
}

pub const SOURCE_NONE: &str = "none";
pub const SOURCE_TRANSCRIPT: &str = "transcript";
pub const SOURCE_JOB_RECORD: &str = "job-record";
pub const SOURCE_LEGACY: &str = "runs.jsonl";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Measured {
    pub tokens: Tokens,
    pub source: String,
}

fn tokens_json(measured: Option<&Measured>) -> Value {
    match measured {
        Some(m) => json!({"input": m.tokens.input, "output": m.tokens.output, "cache_read": m.tokens.cache_read, "cache_write": m.tokens.cache_write, "source": m.source}),
        None => json!({"input": null, "output": null, "cache_read": null, "cache_write": null, "source": SOURCE_NONE}),
    }
}

pub fn job_id_for(batch: &str, task: &str, variant: Option<&str>, setup: &str, k: u64) -> String {
    format!("bench-{batch}-{task}-{}{setup}-{k}", variant.map(|v| format!("{v}-")).unwrap_or_default())
}

pub fn job_usage(root: &Path, job_id: &str) -> Option<Measured> {
    let record = std::fs::read_to_string(root.join(".bee").join("mailbox").join(job_id).join("job.json")).ok()?;
    let usage = serde_json::from_str::<Value>(&record).ok()?.get("usage")?.clone();
    let n = |key: &str| usage.get(key).and_then(Value::as_u64);
    Some(Measured {
        tokens: Tokens { input: n("input")?, output: n("output")?, cache_read: n("cache_read")?, cache_write: n("cache_write")? },
        source: usage.get("source").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or(SOURCE_JOB_RECORD).to_string(),
    })
}

fn row_tokens(root: &Path, row: &Value) -> Option<Measured> {
    let t = &row["tokens"];
    let n = |key: &str| t.get(key).and_then(Value::as_u64).unwrap_or(0);
    let source = t.get("source").and_then(Value::as_str);
    let recorded = Tokens { input: n("input"), output: n("output"), cache_read: n("cache_read"), cache_write: n("cache_write") };
    match source {
        _ if recorded != Tokens::default() => Some(Measured { tokens: recorded, source: source.unwrap_or(SOURCE_LEGACY).to_string() }),
        Some(s) if s != SOURCE_NONE => Some(Measured { tokens: recorded, source: s.to_string() }),
        _ => {
            let job_id = job_id_for(row["batch"].as_str()?, row["task"].as_str()?, row["variant"].as_str().filter(|v| !v.is_empty()), row["setup"].as_str()?, row["k"].as_u64()?);
            job_usage(root, &job_id).map(|m| Measured { tokens: m.tokens, source: SOURCE_JOB_RECORD.to_string() })
        }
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

pub fn run_parent() -> PathBuf {
    std::env::temp_dir().join("bee-bench-runs")
}

fn require_bench_worktree(root: &Path, worktree: &Path) -> Result<(), String> {
    let inside = worktree != root && !worktree.starts_with(root) && worktree.file_name().is_some_and(|n| n.to_string_lossy().contains("--bench-"));
    if inside {
        Ok(())
    } else {
        Err(format!("{} is not a bench run worktree; a variant never touches the store checkout", worktree.display()))
    }
}

pub fn scrub_forbidden(root: &Path, worktree: &Path, forbid: &[String]) -> Result<(), String> {
    require_bench_worktree(root, worktree)?;
    let runs = Path::new(".bee/bench/runs.jsonl");
    let relative = |p: &Path| p.components().all(|c| matches!(c, std::path::Component::Normal(_) | std::path::Component::CurDir));
    for rel in forbid.iter().map(|f| Path::new(f.as_str())).chain(std::iter::once(runs)) {
        if rel.as_os_str().is_empty() || !relative(rel) {
            continue;
        }
        let path = worktree.join(rel);
        let removed = match std::fs::symlink_metadata(&path) {
            Ok(meta) if meta.is_dir() => std::fs::remove_dir_all(&path),
            Ok(_) => std::fs::remove_file(&path),
            Err(_) => continue,
        };
        removed.map_err(|e| format!("cannot remove {} from the run worktree: {e}", path.display()))?;
    }
    Ok(())
}

pub fn apply_drops(root: &Path, worktree: &Path, drops: &[Drop]) -> Result<(), String> {
    require_bench_worktree(root, worktree)?;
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
    fn scrub(&mut self, worktree: &Path, forbid: &[String]) -> Result<(), String>;
    fn head(&self, worktree: &Path) -> String;
    fn remove_worktree(&mut self, worktree: &Path);
    fn now(&self) -> f64;
    fn pause(&mut self);
    fn usage(&self, job_id: &str) -> Option<Measured>;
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
    let job_id = job_id_for(spec.batch, &spec.task.id, spec.variant.map(|v| v.name.as_str()), spec.setup, spec.k as u64);
    let row = |outcome: Outcome, cap: Option<&str>, tokens: Option<&Measured>, secs: f64, commit: &str, checks: Vec<Value>, note: Option<String>, denies: u64| {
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
            "tokens": tokens_json(tokens),
            "secs": secs.round() as u64,
            "commit": commit,
            "checks": checks,
            "guard_denies": denies,
            "note": note,
        })
    };
    if let Err(why) = host.add_worktree(&spec.worktree, &spec.task.base) {
        return (row(Outcome::Error, None, None, 0.0, "", vec![], Some(why), 0), Tokens::default(), Outcome::Error);
    }
    if let Some(variant) = spec.variant
        && let Err(why) = host.apply_variant(&spec.worktree, &variant.drops)
    {
        if !spec.keep {
            host.remove_worktree(&spec.worktree);
        }
        return (row(Outcome::Error, None, None, 0.0, "", vec![], Some(why), 0), Tokens::default(), Outcome::Error);
    }
    if let Err(why) = host.scrub(&spec.worktree, &spec.task.forbid) {
        if !spec.keep {
            host.remove_worktree(&spec.worktree);
        }
        return (row(Outcome::Error, None, None, 0.0, "", vec![], Some(why), 0), Tokens::default(), Outcome::Error);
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
    if let Err(why) = host.start(&launch) {
        if !spec.keep {
            host.remove_worktree(&spec.worktree);
        }
        return (row(Outcome::Error, None, None, 0.0, "", vec![], Some(why), 0), Tokens::default(), Outcome::Error);
    }
    let started = host.now();
    let elapsed = |host: &dyn Host| (host.now() - started).max(0.0);
    let mut cap: Option<&'static str> = None;
    let mut success = false;
    let mut tokens;
    loop {
        let exit = host.exited();
        let text = host.transcript(&job_id).unwrap_or_default();
        tokens = meter(&text);
        cap = caps.run_cap_crossed(&tokens, elapsed(host)).or(cap);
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
    let secs = elapsed(host);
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
    let recorded = host.usage(&job_id).or_else(|| (tokens != Tokens::default()).then(|| Measured { tokens, source: SOURCE_TRANSCRIPT.to_string() }));
    let spent = recorded.as_ref().map_or(tokens, |m| m.tokens);
    (row(outcome, cap, recorded.as_ref(), secs, &commit, checks, note, guard_denies(&text)), spent, outcome)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Planned {
    pub task: String,
    pub setup: String,
    pub variant: Option<String>,
    pub k: u32,
    pub worktree: PathBuf,
}

#[cfg(test)]
pub fn plan(root: &Path, tasks: &[TaskFile], setups: &[String], runs: u32) -> Vec<Planned> {
    plan_variants(root, tasks, setups, &[], runs)
}

pub fn plan_variants(root: &Path, tasks: &[TaskFile], setups: &[String], variants: &[Variant], runs: u32) -> Vec<Planned> {
    let repo = root.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let parent = run_parent();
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

#[cfg(test)]
pub fn run_batch(root: &Path, host: &mut dyn Host, caps: &Caps, batch: &str, tasks: &[TaskFile], setups: &[String], runs: u32, keep: bool, ts: &str) -> BatchResult {
    run_batch_variants(root, host, caps, batch, tasks, setups, &[], runs, keep, ts)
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
        require_bench_worktree(&self.root, worktree)?;
        let wt = worktree.to_string_lossy().to_string();
        let root = self.root.to_string_lossy().to_string();
        let steps: [(&Path, Vec<&str>); 3] = [
            (self.root.as_path(), vec!["clone", "--quiet", "--no-local", "--no-checkout", &root, &wt]),
            (worktree, vec!["remote", "remove", "origin"]),
            (worktree, vec!["checkout", "--quiet", "--detach", base]),
        ];
        for (dir, args) in steps {
            let out = Command::new("git")
                .arg("-C")
                .arg(dir)
                .args(&args)
                .output()
                .map_err(|e| format!("git {} failed to start: {e}", args[0]))?;
            if !out.status.success() {
                let _ = std::fs::remove_dir_all(worktree);
                return Err(format!("git {} for {wt} at {base}: {}", args[0], String::from_utf8_lossy(&out.stderr).trim()));
            }
        }
        Ok(())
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

    fn scrub(&mut self, worktree: &Path, forbid: &[String]) -> Result<(), String> {
        scrub_forbidden(&self.root, worktree, forbid)
    }

    fn head(&self, worktree: &Path) -> String {
        self.git(worktree, &["rev-parse", "HEAD"]).unwrap_or_default()
    }

    fn remove_worktree(&mut self, worktree: &Path) {
        if require_bench_worktree(&self.root, worktree).is_ok() {
            let _ = std::fs::remove_dir_all(worktree);
        }
    }

    fn now(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }

    fn usage(&self, job_id: &str) -> Option<Measured> {
        job_usage(&self.root, job_id)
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
    let parent = run_parent();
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

const SECS_SOURCE_ROW: &str = "runs.jsonl";

fn job_dir_secs(root: &Path, row: &Value) -> Option<u64> {
    let job_id = job_id_for(row["batch"].as_str()?, row["task"].as_str()?, row["variant"].as_str().filter(|v| !v.is_empty()), row["setup"].as_str()?, row["k"].as_u64()?);
    let dir = root.join(".bee").join("mailbox").join(job_id);
    let read = |name: &str| serde_json::from_str::<Value>(&std::fs::read_to_string(dir.join(name)).ok()?).ok();
    let stamp = |v: &Value, key: &str| chrono::DateTime::parse_from_rfc3339(v.get(key)?.as_str()?).ok();
    let start = stamp(&read("job.json")?, "created_at")?;
    let activity = read("activity.json")?;
    if activity.get("event").and_then(Value::as_str) != Some("SessionEnd") {
        return None;
    }
    let ms = (stamp(&activity, "at")? - start).num_milliseconds();
    (ms >= 0).then(|| (ms as f64 / 1000.0).round() as u64)
}

fn row_secs(root: &Path, row: &Value) -> Option<(u64, &'static str)> {
    match row["secs"].as_u64().filter(|s| *s > 0) {
        Some(secs) => Some((secs, SECS_SOURCE_ROW)),
        None => job_dir_secs(root, row).map(|secs| (secs, SOURCE_JOB_RECORD)),
    }
}

fn secs_json(root: &Path, runs: &[Value]) -> (Value, Value) {
    let measured: Vec<(u64, &str)> = runs.iter().filter_map(|r| row_secs(root, r)).collect();
    let from = |source: &str| measured.iter().filter(|(_, s)| *s == source).count();
    let sources = json!({SECS_SOURCE_ROW: from(SECS_SOURCE_ROW), SOURCE_JOB_RECORD: from(SOURCE_JOB_RECORD)});
    let spread = spread_json(&measured.iter().map(|(s, _)| *s).collect::<Vec<u64>>());
    (spread, json!({"measured": measured.len(), "sources": sources}))
}

fn secs_note(v: &Value) -> String {
    format!(
        "{}/{}: {} {}, {} {}",
        v["secs_count"]["measured"], v["runs"], SECS_SOURCE_ROW, v["secs_count"]["sources"][SECS_SOURCE_ROW], SOURCE_JOB_RECORD, v["secs_count"]["sources"][SOURCE_JOB_RECORD]
    )
}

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
    if values.is_empty() {
        return Value::Null;
    }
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
    let measured_of = |runs: &[Value]| runs.iter().filter_map(|r| row_tokens(root, r)).map(|m| m.tokens).collect::<Vec<Tokens>>();
    let all_rows: Vec<Value> = groups.values().flatten().cloned().collect();
    let measured_rows = measured_of(&all_rows).len();
    let rows: Vec<Value> = groups
        .iter()
        .map(|((suite_version, category, task, setup), runs)| {
            let count = |outcome: &str| runs.iter().filter(|r| r["outcome"] == outcome).count();
            let measured = measured_of(runs);
            let (secs, secs_count) = secs_json(root, runs);
            json!({
                "suite_version": suite_version,
                "category": category,
                "task": task,
                "setup": setup,
                "runs": runs.len(),
                "measured": measured.len(),
                "correct": count("correct"),
                "capped": count("capped"),
                "contaminated": count("contaminated"),
                "output": spread_json(&measured.iter().map(|t| t.output).collect::<Vec<u64>>()),
                "cache_read": spread_json(&measured.iter().map(|t| t.cache_read).collect::<Vec<u64>>()),
                "secs": secs,
                "secs_count": secs_count,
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
                let guard_denies: u64 = runs.iter().map(|r| r["guard_denies"].as_u64().unwrap_or(0)).sum();
                let measured = measured_of(runs);
                let (secs, secs_count) = secs_json(root, runs);
                json!({
                    "variant": name,
                    "runs": runs.len(),
                    "measured": measured.len(),
                    "correct": correct,
                    "pass_rate": (correct as f64 / runs.len().max(1) as f64 * 100.0).round() as u64,
                    "output": spread_json(&measured.iter().map(|t| t.output).collect::<Vec<u64>>()),
                    "cache_read": spread_json(&measured.iter().map(|t| t.cache_read).collect::<Vec<u64>>()),
                    "secs": secs,
                    "secs_count": secs_count,
                    "guard_denies": guard_denies,
                })
            })
            .collect()
    };
    Ok(json!({"batch": batch, "rows": rows, "variants": variants, "tokens_measured": {"measured": measured_rows, "rows": all_rows.len()}, "footer": REPORT_FOOTER}))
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
        let cell = |v: &Value| if v.is_null() { "not measured".to_string() } else { format!("{} ({}-{})", v["mean"], v["min"], v["max"]) };
        let mut group = (String::new(), String::new());
        for r in &rows {
            let here = (r["suite_version"].as_str().unwrap_or(UNVERSIONED).to_string(), r["category"].as_str().unwrap_or(UNCATEGORIZED).to_string());
            if here != group {
                lines.push(format!("suite {} / {}", here.0, here.1));
                group = here;
            }
            lines.push(format!(
                "  {} {}: runs {} correct {} capped {} contaminated {} | output {} | cache_read {} | secs {} | tokens measured {}/{} | secs measured {}",
                r["task"].as_str().unwrap_or_default(),
                r["setup"].as_str().unwrap_or_default(),
                r["runs"],
                r["correct"],
                r["capped"],
                r["contaminated"],
                cell(&r["output"]),
                cell(&r["cache_read"]),
                cell(&r["secs"]),
                r["measured"],
                r["runs"],
                secs_note(r),
            ));
        }
    }
    let variants = out["variants"].as_array().cloned().unwrap_or_default();
    if !variants.is_empty() {
        lines.push("per variant: pass rate | output | cache_read | secs | guard denies".to_string());
        let cell = |v: &Value| if v.is_null() { "not measured".to_string() } else { format!("{} ({}-{})", v["mean"], v["min"], v["max"]) };
        for v in &variants {
            lines.push(format!(
                "  {}: pass {}% ({}/{}) | output {} | cache_read {} | secs {} | guard denies {} | tokens measured {}/{} | secs measured {}",
                v["variant"].as_str().unwrap_or_default(),
                v["pass_rate"],
                v["correct"],
                v["runs"],
                cell(&v["output"]),
                cell(&v["cache_read"]),
                cell(&v["secs"]),
                v["guard_denies"],
                v["measured"],
                v["runs"],
                secs_note(v),
            ));
        }
    }
    lines.push(String::new());
    lines.push(format!(
        "tokens measured in {} of {} rows; the others are not measured and are left out of token means. A row with secs 0 or none takes its time from the job directory (job-record) when it holds a start and a SessionEnd, else it is not measured and is left out of the secs mean.",
        out["tokens_measured"]["measured"], out["tokens_measured"]["rows"]
    ));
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
        variants_applied: RefCell<Vec<String>>,
        clock: f64,
        step: f64,
        removed: Vec<PathBuf>,
        worktree_fails: bool,
        variant_fails: bool,
        regression_green: bool,
        seed: Vec<String>,
        at_launch: RefCell<Vec<bool>>,
        start_resets_clock: bool,
        scrubbed: RefCell<Vec<String>>,
        usage: Option<Measured>,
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
                variants_applied: RefCell::new(vec![]),
                clock: 0.0,
                step: 1.0,
                removed: vec![],
                worktree_fails: false,
                variant_fails: false,
                regression_green: false,
                seed: vec![],
                at_launch: RefCell::new(vec![]),
                start_resets_clock: false,
                scrubbed: RefCell::new(vec![]),
                usage: None,
            }
        }
    }

    impl Host for Fake {
        fn add_worktree(&mut self, w: &Path, _: &str) -> Result<(), String> {
            if self.worktree_fails {
                return Err("no such base".to_string());
            }
            for rel in &self.seed {
                let path = w.join(rel);
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(&path, "reference").unwrap();
            }
            Ok(())
        }
        fn scrub(&mut self, w: &Path, forbid: &[String]) -> Result<(), String> {
            self.scrubbed.borrow_mut().push(forbid.join(","));
            scrub_forbidden(&PathBuf::from("/nonexistent-store"), w, forbid)
        }
        fn start(&mut self, l: &Launch) -> Result<(), String> {
            let seen = self.seed.iter().map(|rel| l.worktree.join(rel).exists()).collect::<Vec<_>>();
            self.at_launch.borrow_mut().extend(seen);
            if self.start_resets_clock {
                self.clock = 0.0;
            }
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
        fn apply_variant(&mut self, w: &Path, drops: &[Drop]) -> Result<(), String> {
            self.variants_applied.borrow_mut().push(format!("{}|{}", w.display(), drops.len()));
            if self.variant_fails { Err("the critical digest matched nothing".to_string()) } else { Ok(()) }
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
        fn usage(&self, _: &str) -> Option<Measured> {
        self.usage.clone()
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
    fn bench_row_secs_is_the_real_elapsed_time_from_the_run_start() {
        let tmp = store();
        let mut host = Fake::new(vec![]);
        host.exit_after = 3;
        host.step = 5.0;
        host.clock = 100.0;
        let r = run_batch(tmp.path(), &mut host, &Caps::default(), "b1", &[task()], &setups(&["opus"]), 1, false, TS);
        assert_eq!(r.rows[0]["secs"], 15);
    }

    #[test]
    fn bench_row_secs_is_positive_and_never_negative_when_start_resets_the_clock() {
        let tmp = store();
        let mut host = Fake::new(vec![]);
        host.exit_after = 2;
        host.step = 4.0;
        host.clock = 500.0;
        host.start_resets_clock = true;
        let r = run_batch(tmp.path(), &mut host, &Caps::default(), "b1", &[task()], &setups(&["opus"]), 1, false, TS);
        assert_eq!(r.rows[0]["secs"], 8);
    }

    #[test]
    fn bench_run_secs_cap_fires_on_the_run_clock_not_the_host_clock() {
        let tmp = store();
        let caps = Caps { run_secs: 10, ..Caps::default() };
        let mut host = Fake::new(vec![]);
        host.clock = 1_000.0;
        host.step = 4.0;
        host.start_resets_clock = true;
        let r = run_batch(tmp.path(), &mut host, &caps, "b1", &[task()], &setups(&["opus"]), 1, false, TS);
        assert_eq!((r.rows[0]["cap"].as_str(), r.rows[0]["secs"].as_u64()), (Some("run_secs"), Some(12)));
        let mut host = finishing("");
        host.clock = 1_000.0;
        host.start_resets_clock = true;
        let r = run_batch(tmp.path(), &mut host, &caps, "b2", &[task()], &setups(&["opus"]), 1, false, TS);
        assert!(r.rows[0]["cap"].is_null());
    }

    #[test]
    fn bench_run_worktree_holds_no_forbidden_path_or_run_store_when_the_agent_starts() {
        let tmp = store();
        let mut forbidding = task();
        forbidding.forbid = vec![".bee/bench/solutions".to_string(), ".bee/bench/regressions".to_string(), "refs/heads/fix".to_string()];
        let mut host = finishing("");
        host.seed = vec![".bee/bench/solutions/t1.patch".into(), ".bee/bench/regressions/t1.patch".into(), ".bee/bench/runs.jsonl".into(), "keep/me.txt".into()];
        let _ = run_batch(tmp.path(), &mut host, &Caps::default(), "b1", &[forbidding], &setups(&["opus"]), 1, false, TS);
        assert_eq!(*host.at_launch.borrow(), vec![false, false, false, true]);
        assert_eq!(host.scrubbed.borrow().len(), 1);
        let wt = run_parent().join(format!("{}--bench-t1-opus-1", tmp.path().file_name().unwrap().to_string_lossy()));
        let _ = std::fs::remove_dir_all(wt);
    }

    fn git_store() -> (tempfile::TempDir, String) {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("store");
        std::fs::create_dir_all(root.join("src")).unwrap();
        git_in(&root, &["init", "--quiet"]);
        std::fs::write(root.join("src/a.txt"), "base").unwrap();
        git_in(&root, &["add", "-A"]);
        git_in(&root, &["commit", "--quiet", "-m", "base"]);
        let base = git_in(&root, &["rev-parse", "HEAD"]);
        std::fs::create_dir_all(root.join(".bee/bench/solutions")).unwrap();
        std::fs::write(root.join(".bee/bench/solutions/t1.patch"), "answer").unwrap();
        git_in(&root, &["add", "-A"]);
        git_in(&root, &["commit", "--quiet", "-m", "solutions"]);
        (tmp, base)
    }

    #[test]
    fn bench_run_directory_is_a_standalone_clone_with_its_own_git_common_dir() {
        let (tmp, base) = git_store();
        let root = tmp.path().join("store");
        let plan = plan(&root, &[task()], &setups(&["opus"]), 1);
        let wt = plan[0].worktree.clone();
        assert!(!wt.starts_with(tmp.path()));
        assert!(wt.starts_with(std::env::temp_dir()));
        let mut host = RealHost::new(&root).unwrap();
        host.add_worktree(&wt, &base).unwrap();
        let common = git_in(&wt, &["rev-parse", "--path-format=absolute", "--git-common-dir"]);
        assert_eq!(std::fs::canonicalize(&common).unwrap(), std::fs::canonicalize(wt.join(".git")).unwrap());
        assert_ne!(std::fs::canonicalize(&common).unwrap(), std::fs::canonicalize(root.join(".git")).unwrap());
        assert!(wt.join(".git").is_dir());
        assert_eq!(git_in(&wt, &["rev-parse", "HEAD"]), base);
        assert_eq!(git_in(&wt, &["worktree", "list", "--porcelain"]).matches("worktree ").count(), 1);
        assert!(git_in(&wt, &["remote"]).is_empty());
        assert!(!git_in(&root, &["worktree", "list", "--porcelain"]).contains("--bench-"));
        assert!(wt.join("src/a.txt").exists());
        assert!(!wt.join(".bee/bench").exists());
        host.remove_worktree(&wt);
        assert!(!wt.exists());
    }

    #[test]
    fn bench_run_clone_refuses_a_path_inside_the_store_and_an_unknown_base() {
        let (tmp, base) = git_store();
        let root = tmp.path().join("store");
        let mut host = RealHost::new(&root).unwrap();
        assert!(host.add_worktree(&root.join("x--bench-t1-opus-1"), &base).is_err());
        let wt = run_parent().join(format!("{}--bench-t1-badbase", tmp.path().file_name().unwrap().to_string_lossy()));
        assert!(host.add_worktree(&wt, "0000000000000000000000000000000000000000").is_err());
        assert!(!wt.exists());
        host.remove_worktree(&root);
        assert!(root.join("src/a.txt").exists());
    }

    #[test]
    fn bench_scrub_refuses_the_store_checkout_and_paths_that_climb_out() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("store");
        let wt = tmp.path().join("store--bench-t1-opus-1");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::create_dir_all(&wt).unwrap();
        std::fs::write(tmp.path().join("outside.txt"), "x").unwrap();
        assert!(scrub_forbidden(&root, &root, &[]).is_err());
        scrub_forbidden(&root, &wt, &["../outside.txt".to_string(), "/etc/hostname".to_string(), String::new()]).unwrap();
        assert!(tmp.path().join("outside.txt").exists());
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
        assert_eq!(first["tokens"], json!({"input": 1, "output": 10, "cache_read": 20, "cache_write": 2, "source": "transcript"}));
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

    fn write_job_record(root: &Path, job_id: &str, usage: Value) {
        let dir = root.join(".bee").join("mailbox").join(job_id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("job.json"), json!({"job_id": job_id, "usage": usage}).to_string()).unwrap();
    }

    fn full_usage(output: u64) -> Value {
        json!({"input": 3, "output": output, "cache_read": 40, "cache_write": 5, "total_tokens": 48 + output, "source": "claude-transcript"})
    }

    #[test]
    fn bench_job_usage_reads_the_four_counts_and_the_source_from_the_job_record() {
        let tmp = store();
        write_job_record(tmp.path(), "bench-b1-t1-opus-1", full_usage(7));
        let m = job_usage(tmp.path(), "bench-b1-t1-opus-1").unwrap();
        assert_eq!(m.tokens, Tokens { input: 3, output: 7, cache_read: 40, cache_write: 5 });
        assert_eq!(m.source, "claude-transcript");
    }

    #[test]
    fn bench_job_usage_is_none_for_an_absent_record_and_for_a_partial_usage() {
        let tmp = store();
        assert_eq!(job_usage(tmp.path(), "bench-b1-t1-opus-1"), None);
        write_job_record(tmp.path(), "bench-b1-t1-opus-2", json!({"output": 7, "source": "claude-transcript"}));
        assert_eq!(job_usage(tmp.path(), "bench-b1-t1-opus-2"), None);
        let dir = tmp.path().join(".bee").join("mailbox").join("bench-b1-t1-opus-3");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("job.json"), "{\"job_id\": \"x\"}").unwrap();
        assert_eq!(job_usage(tmp.path(), "bench-b1-t1-opus-3"), None);
    }

    #[test]
    fn bench_run_takes_tokens_from_the_job_record_and_records_its_source() {
        let tmp = store();
        let mut host = finishing(&line("m1", 10, 20));
        host.usage = Some(Measured { tokens: Tokens { input: 3, output: 7, cache_read: 40, cache_write: 5 }, source: "claude-transcript".to_string() });
        let r = run_batch(tmp.path(), &mut host, &Caps::default(), "b1", &[task()], &setups(&["opus"]), 1, false, TS);
        assert_eq!(r.rows[0]["tokens"], json!({"input": 3, "output": 7, "cache_read": 40, "cache_write": 5, "source": "claude-transcript"}));
    }

    #[test]
    fn bench_run_with_no_job_record_and_no_transcript_usage_writes_null_tokens_with_source_none() {
        let tmp = store();
        let mut host = finishing("");
        let r = run_batch(tmp.path(), &mut host, &Caps::default(), "b1", &[task()], &setups(&["opus"]), 1, false, TS);
        assert_eq!(r.rows[0]["tokens"], json!({"input": null, "output": null, "cache_read": null, "cache_write": null, "source": "none"}));
        assert_eq!(rows(tmp.path())[0]["tokens"]["source"], "none");
    }

    #[test]
    fn bench_error_row_before_the_launch_has_null_tokens_not_zero() {
        let tmp = store();
        let mut host = Fake::new(vec![]);
        host.worktree_fails = true;
        let r = run_batch(tmp.path(), &mut host, &Caps::default(), "b1", &[task()], &setups(&["opus"]), 1, false, TS);
        assert!(r.rows[0]["tokens"]["output"].is_null());
        assert_eq!(r.rows[0]["tokens"]["source"], "none");
    }

    fn zero_row(batch: &str, task: &str, setup: &str, k: u32, outcome: &str) -> Value {
        json!({"schema": ROW_SCHEMA, "batch": batch, "task": task, "setup": setup, "variant": null, "k": k, "outcome": outcome, "tokens": {"input": 0, "output": 0, "cache_read": 0, "cache_write": 0}, "secs": 10})
    }

    #[test]
    fn bench_report_reads_a_zero_row_from_the_job_record_and_names_it_measured() {
        let tmp = store();
        append_jsonl(&runs_path(tmp.path()), &zero_row("b9", "t1", "opus", 1, "correct")).unwrap();
        write_job_record(tmp.path(), "bench-b9-t1-opus-1", full_usage(70));
        let out = report(tmp.path(), &report_opts(&[])).unwrap();
        let r = find(out["rows"].as_array().unwrap(), "t1", "opus");
        assert_eq!((r["measured"].as_u64(), r["output"]["mean"].as_u64(), r["cache_read"]["mean"].as_u64()), (Some(1), Some(70), Some(40)));
        assert_eq!((out["tokens_measured"]["measured"].as_u64(), out["tokens_measured"]["rows"].as_u64()), (Some(1), Some(1)));
    }

    #[test]
    fn bench_report_means_leave_out_rows_without_a_record_and_a_group_with_none_is_not_measured() {
        let tmp = store();
        for (k, outcome) in [(1, "correct"), (2, "wrong"), (3, "correct")] {
            append_jsonl(&runs_path(tmp.path()), &zero_row("b9", "t1", "opus", k, outcome)).unwrap();
        }
        append_jsonl(&runs_path(tmp.path()), &zero_row("b9", "t2", "opus", 1, "correct")).unwrap();
        write_job_record(tmp.path(), "bench-b9-t1-opus-1", full_usage(100));
        write_job_record(tmp.path(), "bench-b9-t1-opus-3", full_usage(300));
        write_job_record(tmp.path(), "bench-b9-t1-opus-2", json!({"output": 9999}));
        let out = report(tmp.path(), &report_opts(&[])).unwrap();
        let rows = out["rows"].as_array().unwrap();
        let r = find(rows, "t1", "opus");
        assert_eq!((r["runs"].as_u64(), r["measured"].as_u64(), r["output"]["mean"].as_u64()), (Some(3), Some(2), Some(200)));
        let u = find(rows, "t2", "opus");
        assert_eq!(u["measured"].as_u64(), Some(0));
        assert!(u["output"].is_null());
        assert_eq!((out["tokens_measured"]["measured"].as_u64(), out["tokens_measured"]["rows"].as_u64()), (Some(2), Some(4)));
        let text = render_report(&out);
        assert!(text.contains("output not measured"), "{text}");
        assert!(text.contains("tokens measured in 2 of 4 rows"), "{text}");
        assert!(!text.contains("output 0 (0-0)"), "{text}");
    }

    #[test]
    fn bench_report_keeps_a_row_that_already_holds_nonzero_tokens_without_a_lookup() {
        let tmp = store();
        append_jsonl(&runs_path(tmp.path()), &fixture_row("b9", "t1", "opus", 1, "correct", 55, 66, 5)).unwrap();
        write_job_record(tmp.path(), "bench-b9-t1-opus-1", full_usage(999));
        let out = report(tmp.path(), &report_opts(&[])).unwrap();
        assert_eq!(find(out["rows"].as_array().unwrap(), "t1", "opus")["output"]["mean"].as_u64(), Some(55));
    }

    fn write_job_times(root: &Path, job_id: &str, created_at: &str, last: Option<(&str, &str)>) {
        let dir = root.join(".bee").join("mailbox").join(job_id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("job.json"), json!({"job_id": job_id, "created_at": created_at}).to_string()).unwrap();
        if let Some((event, at)) = last {
            std::fs::write(dir.join("activity.json"), json!({"event": event, "at": at}).to_string()).unwrap();
        }
    }

    fn zero_secs_row(task: &str, k: u32, secs: Option<u64>) -> Value {
        let mut row = zero_row("b9", task, "opus", k, "correct");
        match secs {
            Some(s) => row["secs"] = json!(s),
            None => {
                row.as_object_mut().unwrap().remove("secs");
            }
        }
        row
    }

    #[test]
    fn bench_report_takes_a_zero_secs_row_time_from_the_job_directory_and_names_the_source() {
        let tmp = store();
        append_jsonl(&runs_path(tmp.path()), &zero_secs_row("t1", 1, Some(0))).unwrap();
        append_jsonl(&runs_path(tmp.path()), &zero_secs_row("t1", 2, None)).unwrap();
        append_jsonl(&runs_path(tmp.path()), &zero_secs_row("t1", 3, Some(30))).unwrap();
        write_job_times(tmp.path(), "bench-b9-t1-opus-1", "2026-12-18T08:00:00.000000000+00:00", Some(("SessionEnd", "2026-12-18T08:01:00.400Z")));
        write_job_times(tmp.path(), "bench-b9-t1-opus-2", "2026-12-18T08:00:00+00:00", Some(("SessionEnd", "2026-12-18T08:02:00Z")));
        let out = report(tmp.path(), &report_opts(&[])).unwrap();
        let r = find(out["rows"].as_array().unwrap(), "t1", "opus");
        assert_eq!((r["secs"]["mean"].as_u64(), r["secs"]["min"].as_u64(), r["secs"]["max"].as_u64()), (Some(70), Some(30), Some(120)));
        assert_eq!(r["secs_count"], json!({"measured": 3, "sources": {"runs.jsonl": 1, "job-record": 2}}));
        let text = render_report(&out);
        assert!(text.contains("secs 70 (30-120)") && text.contains("secs measured 3/3: runs.jsonl 1, job-record 2"), "{text}");
    }

    #[test]
    fn bench_report_leaves_a_row_with_no_recorded_time_out_of_the_secs_mean_and_never_counts_it_as_0() {
        let tmp = store();
        append_jsonl(&runs_path(tmp.path()), &zero_secs_row("t1", 1, Some(0))).unwrap();
        append_jsonl(&runs_path(tmp.path()), &zero_secs_row("t1", 2, Some(0))).unwrap();
        append_jsonl(&runs_path(tmp.path()), &zero_secs_row("t1", 3, Some(0))).unwrap();
        append_jsonl(&runs_path(tmp.path()), &zero_secs_row("t1", 4, Some(50))).unwrap();
        append_jsonl(&runs_path(tmp.path()), &zero_secs_row("t2", 1, Some(0))).unwrap();
        write_job_times(tmp.path(), "bench-b9-t1-opus-1", "2026-12-18T08:00:00+00:00", Some(("Stop", "2026-12-18T08:05:00Z")));
        write_job_times(tmp.path(), "bench-b9-t1-opus-2", "2026-12-18T08:00:00+00:00", None);
        let out = report(tmp.path(), &report_opts(&[])).unwrap();
        let rows = out["rows"].as_array().unwrap();
        let r = find(rows, "t1", "opus");
        assert_eq!((r["runs"].as_u64(), r["secs"]["mean"].as_u64(), r["secs"]["min"].as_u64()), (Some(4), Some(50), Some(50)));
        assert_eq!(r["secs_count"], json!({"measured": 1, "sources": {"runs.jsonl": 1, "job-record": 0}}));
        let u = find(rows, "t2", "opus");
        assert!(u["secs"].is_null());
        assert_eq!(u["secs_count"]["measured"].as_u64(), Some(0));
        let text = render_report(&out);
        assert!(text.contains("secs not measured | tokens measured"), "{text}");
        assert!(text.contains("secs measured 1/4: runs.jsonl 1, job-record 0") && text.contains("secs measured 0/1"), "{text}");
        assert!(!text.contains("secs 0 (0-0)"), "{text}");
    }

    #[test]
    fn bench_report_ignores_a_job_directory_whose_end_is_before_its_start() {
        let tmp = store();
        append_jsonl(&runs_path(tmp.path()), &zero_secs_row("t1", 1, Some(0))).unwrap();
        write_job_times(tmp.path(), "bench-b9-t1-opus-1", "2026-12-18T08:10:00+00:00", Some(("SessionEnd", "2026-12-18T08:00:00Z")));
        let out = report(tmp.path(), &report_opts(&[])).unwrap();
        assert!(find(out["rows"].as_array().unwrap(), "t1", "opus")["secs"].is_null());
    }

    #[test]
    fn bench_report_variant_rows_carry_the_secs_count_and_source() {
        let tmp = store();
        let mut row = zero_secs_row("t1", 1, Some(0));
        row["variant"] = json!("v1");
        append_jsonl(&runs_path(tmp.path()), &row).unwrap();
        write_job_times(tmp.path(), "bench-b9-t1-v1-opus-1", "2026-12-18T08:00:00+00:00", Some(("SessionEnd", "2026-12-18T08:00:20Z")));
        let out = report(tmp.path(), &report_opts(&[])).unwrap();
        let v = &out["variants"].as_array().unwrap()[0];
        assert_eq!((v["secs"]["mean"].as_u64(), v["secs_count"]["sources"]["job-record"].as_u64()), (Some(20), Some(1)));
        assert!(render_report(&out).contains("secs measured 1/1: runs.jsonl 0, job-record 1"));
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
                "  {} {}: runs {} correct {} capped {} contaminated {} | output {} | cache_read {} | secs {} | tokens measured {}/{} | secs measured {}/{}: runs.jsonl {}, job-record {}",
                r["task"].as_str().unwrap(),
                r["setup"].as_str().unwrap(),
                r["runs"],
                r["correct"],
                r["capped"],
                r["contaminated"],
                cell(&r["output"]),
                cell(&r["cache_read"]),
                cell(&r["secs"]),
                r["measured"],
                r["runs"],
                r["secs_count"]["measured"],
                r["runs"],
                r["secs_count"]["sources"]["runs.jsonl"],
                r["secs_count"]["sources"]["job-record"]
            );
            assert!(text.lines().any(|l| l == want), "{want}\n{text}");
        }
        assert!(text.contains("  t1 opus: runs 4 correct 2 capped 1 contaminated 1 | output 375 (100-900) | cache_read 3750 (1000-9000) | secs 315 (60-900) | tokens measured 4/4 | secs measured 4/4: runs.jsonl 4, job-record 0"), "{text}");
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

    fn shipped(name: &str) -> String {
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../.bee/bench/variants").join(name)).unwrap()
    }

    fn simple_task() -> TaskFile {
        parse_task(&TASK.replace("id: t1\n", "id: t1\ncomplexity: simple\n")).unwrap()
    }

    fn bench_tree() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("repo");
        let wt = tmp.path().join("repo--bench-t1-ablate-opus-1");
        for dir in [&root, &wt] {
            std::fs::create_dir_all(dir.join(".bee")).unwrap();
            std::fs::create_dir_all(dir.join("docs/knowledge")).unwrap();
            std::fs::write(dir.join("AGENTS.md"), "# a\n- keep this rule\n- Write no code comments.\n  Three exceptions.\n- search with rg\n").unwrap();
            std::fs::write(dir.join(".bee/LEADER.md"), "## One\nkeep\n## Care for the session\ndrop me\n## Three\nkeep too\n").unwrap();
            std::fs::write(dir.join("docs/knowledge/index.md"), "## Areas\n- a\n## Critical patterns\n- c1\n- c2\n## Other\n- o\n").unwrap();
        }
        (tmp, root, wt)
    }

    #[test]
    fn bench_variants_shipped_files_parse_with_a_baseline_and_three_drop_groups() {
        let ablation = parse_variants(&shipped("ablation.json")).unwrap();
        assert_eq!(ablation.len(), 4);
        assert_eq!(ablation[0].name, "baseline");
        assert!(ablation[0].drops.is_empty());
        assert!(ablation[1..].iter().all(|v| !v.drops.is_empty()));
        let routing = parse_variants(&shipped("routing.json")).unwrap();
        assert_eq!(routing.iter().map(|v| v.name.as_str()).collect::<Vec<_>>(), ["baseline", "complexity-routed"]);
        assert_eq!(routing[0].routing, Routing::Single);
        assert_eq!(routing[1].routing, Routing::Complexity { small_model: "sonnet".to_string() });
    }

    #[test]
    fn bench_variants_parser_refuses_unknown_drops_duplicates_and_a_routing_without_a_small_model() {
        assert!(parse_variants(r#"{"variants":[{"name":"a","drop":["nope"]}]}"#).unwrap_err().contains("unknown drop group"));
        assert!(parse_variants(r#"{"variants":[{"name":"a"},{"name":"a"}]}"#).unwrap_err().contains("twice"));
        assert!(parse_variants(r#"{"variants":[{"name":"a","routing":"complexity"}]}"#).unwrap_err().contains("small_model"));
        assert!(parse_variants(r#"{"variants":[{"name":"a","routing":"sideways"}]}"#).unwrap_err().contains("routing"));
        assert!(parse_variants(r#"{"variants":[]}"#).is_err());
        assert!(parse_variants("not json").is_err());
    }

    #[test]
    fn bench_task_parser_reads_complexity_and_refuses_an_unknown_one() {
        assert_eq!(simple_task().complexity, "simple");
        assert_eq!(task().complexity, "");
        assert!(parse_task(&TASK.replace("id: t1\n", "id: t1\ncomplexity: epic\n")).unwrap_err().contains("complexity"));
    }

    #[test]
    fn bench_variant_drops_apply_only_inside_a_bench_run_worktree() {
        let (_tmp, root, wt) = bench_tree();
        let before = std::fs::read_to_string(root.join("AGENTS.md")).unwrap();
        assert!(apply_drops(&root, &root, &[Drop::AgentsBullets("rg".to_string())]).unwrap_err().contains("not a bench run worktree"));
        assert!(apply_drops(&root, &root.join("nested"), &[Drop::CriticalDigest]).unwrap_err().contains("not a bench run worktree"));
        let plain = root.parent().unwrap().join("repo--other");
        assert!(apply_drops(&root, &plain, &[Drop::CriticalDigest]).is_err());
        apply_drops(&root, &wt, &[Drop::AgentsBullets("Write no code comments".to_string()), Drop::CriticalDigest, Drop::LeaderSection("Care for the session".to_string()), Drop::PreambleReference]).unwrap();
        assert_eq!(std::fs::read_to_string(root.join("AGENTS.md")).unwrap(), before);
        assert!(!root.join(".bee/config.json").exists());
        let agents = std::fs::read_to_string(wt.join("AGENTS.md")).unwrap();
        assert!(agents.contains("- keep this rule") && agents.contains("- search with rg"));
        assert!(!agents.contains("code comments") && !agents.contains("Three exceptions"));
        let index = std::fs::read_to_string(wt.join("docs/knowledge/index.md")).unwrap();
        assert!(index.contains("## Areas") && index.contains("## Other") && !index.contains("c1"));
        let leader = std::fs::read_to_string(wt.join(".bee/LEADER.md")).unwrap();
        assert!(leader.contains("keep too") && !leader.contains("drop me"));
        let config: Value = serde_json::from_str(&std::fs::read_to_string(wt.join(".bee/config.json")).unwrap()).unwrap();
        assert_eq!(config["preamble"]["layers"], json!(["core", "project", "task"]));
    }

    #[test]
    fn bench_variant_drop_that_matches_nothing_is_an_error_not_a_silent_baseline() {
        let (_tmp, root, wt) = bench_tree();
        let err = apply_drops(&root, &wt, &[Drop::AgentsBullets("no such bullet".to_string())]).unwrap_err();
        assert!(err.contains("matched nothing"), "{err}");
    }

    #[test]
    fn bench_variant_routing_sends_a_simple_task_to_the_small_model_and_dedupes() {
        let tmp = store();
        let variants = parse_variants(&shipped("routing.json")).unwrap();
        let standard = task();
        let mut simple = simple_task();
        simple.id = "t2".to_string();
        let planned = plan_variants(tmp.path(), &[standard, simple], &setups(&["opus", "sonnet"]), &variants, 1);
        let row = |t: &str, v: &str| planned.iter().filter(|p| p.task == t && p.variant.as_deref() == Some(v)).map(|p| p.setup.as_str()).collect::<Vec<_>>();
        assert_eq!(row("t1", "baseline"), ["opus", "sonnet"]);
        assert_eq!(row("t1", "complexity-routed"), ["opus", "sonnet"]);
        assert_eq!(row("t2", "baseline"), ["opus", "sonnet"]);
        assert_eq!(row("t2", "complexity-routed"), ["sonnet"]);
        let names: BTreeSet<_> = planned.iter().map(|p| p.worktree.clone()).collect();
        assert_eq!(names.len(), planned.len());
    }

    #[test]
    fn bench_variant_run_applies_the_drops_records_the_variant_and_counts_guard_denies() {
        let tmp = store();
        let variants = parse_variants(&shipped("ablation.json")).unwrap();
        let denied = "{\"message\":{\"content\":[{\"type\":\"tool_result\",\"is_error\":true,\"content\":\"write guard refused this edit\"},{\"type\":\"tool_result\",\"is_error\":true,\"content\":[{\"text\":\"Guard: blocked\"}]},{\"type\":\"tool_result\",\"is_error\":true,\"content\":\"file not found\"},{\"type\":\"tool_result\",\"content\":\"guard ok\"}]}}\n";
        let mut host = finishing(&format!("{denied}{}", line("m1", 10, 20)));
        let r = run_batch_variants(tmp.path(), &mut host, &Caps::default(), "b1", &[task()], &setups(&["opus"]), &variants, 1, false, TS);
        assert_eq!(r.rows.len(), 4);
        assert_eq!(host.variants_applied.borrow().len(), 4);
        assert!(host.variants_applied.borrow()[1].ends_with("|1"));
        assert_eq!(r.rows.iter().map(|x| x["variant"].as_str().unwrap().to_string()).collect::<Vec<_>>(), ["baseline", "no-preamble-reference", "no-critical-digest", "no-agents-bullets-and-leader-notes"]);
        assert!(r.rows.iter().all(|x| x["guard_denies"] == 2));
        assert!(host.launched.borrow()[1].contains("bench-b1-t1-no-preamble-reference-opus-1"));
    }

    #[test]
    fn bench_variant_run_without_a_variants_file_applies_nothing() {
        let tmp = store();
        let mut host = finishing(&line("m1", 1, 1));
        let r = run_batch(tmp.path(), &mut host, &Caps::default(), "b1", &[task()], &setups(&["opus"]), 1, false, TS);
        assert!(host.variants_applied.borrow().is_empty());
        assert_eq!(r.rows[0]["variant"], Value::Null);
    }

    #[test]
    fn bench_variant_stop_after_max_capped_still_holds_across_variants() {
        let tmp = store();
        let variants = parse_variants(&shipped("ablation.json")).unwrap();
        let caps = Caps { run_output: 5, max_capped: 2, ..Caps::default() };
        let mut host = Fake::new(vec![line("m1", 50, 0)]);
        let r = run_batch_variants(tmp.path(), &mut host, &caps, "b1", &[task()], &setups(&["opus"]), &variants, 1, false, TS);
        assert_eq!(r.rows.len(), 2);
        assert!(r.stopped.unwrap().contains("max_capped"));
    }

    #[test]
    fn bench_variant_report_shows_pass_tokens_wall_time_and_guard_denies_per_variant() {
        let tmp = store();
        let mk = |variant: Option<&str>, outcome: &str, out: u64, secs: u64, denies: u64| {
            json!({"schema": ROW_SCHEMA, "batch": "b1", "task": "t1", "setup": "opus", "variant": variant, "outcome": outcome, "tokens": {"output": out, "cache_read": out * 10}, "secs": secs, "guard_denies": denies})
        };
        for row in [mk(Some("baseline"), "correct", 100, 60, 0), mk(Some("baseline"), "wrong", 300, 80, 1), mk(Some("lean"), "correct", 50, 30, 4)] {
            append_jsonl(&runs_path(tmp.path()), &row).unwrap();
        }
        let a = |w: &[&str]| w.iter().map(OsString::from).collect::<Vec<_>>();
        let out = report(tmp.path(), &parse(&a(&["bench", "report"])).unwrap()).unwrap();
        let variants = out["variants"].as_array().unwrap();
        assert_eq!(variants.len(), 2);
        let base = &variants[0];
        assert_eq!((base["variant"].as_str().unwrap(), base["runs"].as_u64().unwrap(), base["pass_rate"].as_u64().unwrap(), base["guard_denies"].as_u64().unwrap()), ("baseline", 2, 50, 1));
        assert_eq!(base["output"]["mean"], 200);
        assert_eq!(base["cache_read"]["mean"], 2000);
        assert_eq!(base["secs"]["mean"], 70);
        let lean = &variants[1];
        assert_eq!((lean["pass_rate"].as_u64().unwrap(), lean["guard_denies"].as_u64().unwrap()), (100, 4));
        let text = render_report(&out);
        assert!(text.contains("per variant: pass rate | output | cache_read | secs | guard denies"), "{text}");
        assert!(text.contains("baseline: pass 50% (1/2) | output 200 (100-300) | cache_read 2000 (1000-3000) | secs 70 (60-80) | guard denies 1"), "{text}");
    }

    #[test]
    fn bench_variant_report_has_no_variant_block_when_no_run_carries_one() {
        let tmp = store();
        append_jsonl(&runs_path(tmp.path()), &json!({"schema": ROW_SCHEMA, "batch": "b1", "task": "t1", "setup": "opus", "outcome": "correct", "tokens": {}, "secs": 1})).unwrap();
        let a = |w: &[&str]| w.iter().map(OsString::from).collect::<Vec<_>>();
        let out = report(tmp.path(), &parse(&a(&["bench", "report"])).unwrap()).unwrap();
        assert!(out["variants"].as_array().unwrap().is_empty());
        assert!(!render_report(&out).contains("per variant"));
    }

    #[test]
    fn bench_variants_flag_dry_run_plans_every_variant_and_launches_nothing() {
        let tmp = store();
        std::fs::create_dir_all(tmp.path().join(".bee/bench/variants")).unwrap();
        std::fs::write(tmp.path().join(".bee/bench/variants/routing.json"), shipped("routing.json")).unwrap();
        let a = |w: &[&str]| w.iter().map(OsString::from).collect::<Vec<_>>();
        let o = parse(&a(&["bench", "run", "--tasks", "t1", "--setups", "opus", "--dry-run", "--variants", ".bee/bench/variants/routing.json"])).unwrap();
        let mut host = Fake::new(vec![]);
        let out = execute(tmp.path(), &o, Some(&mut host), TS).unwrap();
        let planned = out["planned"].as_array().unwrap();
        assert_eq!(planned.iter().map(|p| p["variant"].as_str().unwrap()).collect::<Vec<_>>(), ["baseline", "complexity-routed"]);
        assert!(host.launched.borrow().is_empty());
        assert!(host.variants_applied.borrow().is_empty());
        assert!(!runs_path(tmp.path()).exists());
        assert!(render_text(&out).contains("t1 [complexity-routed] opus #1"));
        let missing = parse(&a(&["bench", "run", "--tasks", "t1", "--setups", "opus", "--dry-run", "--variants", "nope.json"])).unwrap();
        assert!(execute(tmp.path(), &missing, Some(&mut host), TS).unwrap_err().contains("cannot read the variants file"));
        assert!(parse(&a(&["bench", "report", "--variants", "x"])).is_none());
    }

    #[test]
    fn bench_variant_drops_refuse_a_bench_named_worktree_nested_inside_the_store() {
        let (_tmp, root, _wt) = bench_tree();
        let nested = root.join("repo--bench-t1-ablate-opus-1");
        std::fs::create_dir_all(nested.join("docs/knowledge")).unwrap();
        std::fs::copy(root.join("docs/knowledge/index.md"), nested.join("docs/knowledge/index.md")).unwrap();
        let err = apply_drops(&root, &nested, &[Drop::CriticalDigest]).unwrap_err();
        assert!(err.contains("not a bench run worktree"), "{err}");
        assert!(std::fs::read_to_string(nested.join("docs/knowledge/index.md")).unwrap().contains("c1"));
    }

    #[test]
    fn bench_variant_that_fails_to_apply_records_an_error_row_removes_the_worktree_and_launches_nothing() {
        let tmp = store();
        let variants = parse_variants(&shipped("ablation.json")).unwrap();
        let mut host = finishing(&line("m1", 10, 20));
        host.variant_fails = true;
        let r = run_batch_variants(tmp.path(), &mut host, &Caps::default(), "b1", &[task()], &setups(&["opus"]), &variants[2..3], 1, false, TS);
        assert_eq!(r.rows.len(), 1);
        assert_eq!(r.rows[0]["outcome"], "error");
        assert_eq!(r.rows[0]["variant"], "no-critical-digest");
        assert!(r.rows[0]["note"].as_str().unwrap().contains("matched nothing"));
        assert_eq!(r.rows[0]["guard_denies"], 0);
        assert!(host.launched.borrow().is_empty());
        assert_eq!(host.removed.len(), 1);
        assert!(host.removed[0].to_string_lossy().contains("--bench-t1-no-critical-digest-opus-1"));
    }
}
