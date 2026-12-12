pub mod osv;
pub mod parse;
mod persist;

use crate::fsutil::{read_json, write_json_atomic, ReadJson};
use crate::hooks::adapter::{bee_installed, read_hook_context};
use crate::hooks::Outcome;
use crate::state::read_config_raw;
use osv::{CurlClient, OsvClient, Query};
use parse::{parse_command, InstallSpec, SpecKind};
use serde_json::{json, Map, Value};
use std::path::Path;
use std::process::ExitCode;

const HOOK_NAME: &str = "supply-chain";
const VERDICT_TTL_SECS: u64 = 24 * 60 * 60;
const SKIPPED_TTL_SECS: u64 = 10 * 60;
const SKIPPED_WARNING: &str =
    "bee supply-chain: verification skipped, OSV was not reachable; this install was not checked for known malware.";

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Output {
    pub code: u8,
    pub stdout: String,
    pub stderr: String,
}

pub fn run(_argv: &[String], stdin: &str) -> Outcome {
    let out = evaluate(stdin, &CurlClient, now_secs());
    use std::io::Write;
    if !out.stdout.is_empty() {
        let _ = std::io::stdout().write_all(out.stdout.as_bytes());
    }
    if !out.stderr.is_empty() {
        let _ = std::io::stderr().write_all(out.stderr.as_bytes());
    }
    Outcome::Done(ExitCode::from(out.code))
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn evaluate(stdin: &str, client: &dyn OsvClient, now: u64) -> Output {
    let ctx = read_hook_context(HOOK_NAME, &[], stdin);
    if ctx.event != "PreToolUse" && ctx.event != "PostToolUse" {
        return Output::default();
    }
    let Some(root) = ctx.root.clone() else {
        return Output::default();
    };
    if !bee_installed(&root) {
        return Output::default();
    }
    let tool = ctx.payload.get("tool_name").and_then(Value::as_str).unwrap_or("");
    let command = ctx
        .payload
        .get("tool_input")
        .and_then(|input| input.get("command"))
        .and_then(Value::as_str)
        .unwrap_or("");
    if tool != "Bash" || command.is_empty() {
        return Output::default();
    }
    let config = read_config_raw(&root);
    let guards = config.get("guards").and_then(Value::as_object);
    if guards.and_then(|g| g.get("supply_chain")).and_then(Value::as_str) == Some("off") {
        return Output::default();
    }
    let allow: Vec<&str> = guards
        .and_then(|g| g.get("supply_chain_allow"))
        .and_then(Value::as_array)
        .map(|list| list.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let store = ctx.store_root.clone().unwrap_or_else(|| root.clone());
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
    let tool_use_id = ctx.payload.get("tool_use_id").and_then(Value::as_str).unwrap_or("");
    if ctx.event == "PostToolUse" {
        if !parse_command(command).package_manager {
            return Output::default();
        }
        return match persist::report(&root, &store, home.as_deref(), tool_use_id) {
            Some(text) => context_output("PostToolUse", &text),
            None => Output::default(),
        };
    }
    let cache_path = store.join(".bee").join("cache").join("supply-chain-osv.json");
    let decision = decide(command, &allow, &cache_path, client, now);
    if !matches!(decision, Decision::Deny(_)) && parse_command(command).package_manager {
        persist::snapshot(&root, &store, home.as_deref(), tool_use_id);
    }
    match decision {
        Decision::None => Output::default(),
        Decision::Deny(reason) => {
            let session = ctx.payload.get("session_id").and_then(Value::as_str);
            crate::errors::record_guard_deny(&store, HOOK_NAME, Some("malware_advisory"), &reason, session);
            Output { code: 2, stdout: String::new(), stderr: reason }
        }
        Decision::Allow(notes) => context_output("PreToolUse", &notes.join("\n")),
    }
}

fn context_output(event: &str, text: &str) -> Output {
    let body = json!({
        "hookSpecificOutput": {
            "hookEventName": event,
            "additionalContext": text,
        }
    });
    Output { code: 0, stdout: body.to_string(), stderr: String::new() }
}

#[derive(Debug, PartialEq, Eq)]
enum Decision {
    None,
    Deny(String),
    Allow(Vec<String>),
}

fn decide(command: &str, allow: &[&str], cache_path: &Path, client: &dyn OsvClient, now: u64) -> Decision {
    let parsed = parse_command(command);
    if !parsed.package_manager {
        return Decision::None;
    }
    if parsed.private_index {
        return Decision::Allow(vec![
            "bee supply-chain: private registry, not checked against OSV.".to_string(),
        ]);
    }
    let mut notes: Vec<String> = Vec::new();
    let mut checked: Vec<&InstallSpec> = Vec::new();
    for spec in &parsed.specs {
        if spec.kind != SpecKind::Registry {
            notes.push(format!(
                "bee supply-chain: `{}` is a git, URL or path spec and cannot be checked against OSV.",
                spec.raw
            ));
        } else if !is_allowed(allow, spec) && !checked.iter().any(|s| key_of(s) == key_of(spec)) {
            checked.push(spec);
        }
    }
    if checked.is_empty() {
        return if notes.is_empty() { Decision::None } else { Decision::Allow(notes) };
    }

    let mut cache = load_cache(cache_path);
    prune_cache(&mut cache, now);
    let mut ids_by_key: Vec<(String, Option<Vec<String>>)> = Vec::new();
    let mut missing: Vec<&InstallSpec> = Vec::new();
    for spec in &checked {
        match cache_lookup(&cache, &key_of(spec), now) {
            Some(entry) => ids_by_key.push((key_of(spec), entry)),
            None => missing.push(spec),
        }
    }
    if !missing.is_empty() {
        let queries: Vec<Query> = missing
            .iter()
            .map(|s| Query {
                ecosystem: s.ecosystem.osv_name(),
                name: s.name.clone(),
                version: s.version.clone(),
            })
            .collect();
        let answer = client.query_batch(&queries);
        for (i, spec) in missing.iter().enumerate() {
            let ids = answer.as_ref().and_then(|a| a.get(i)).cloned();
            cache_store(&mut cache, &key_of(spec), ids.as_deref(), now);
            ids_by_key.push((key_of(spec), ids));
        }
        save_cache(cache_path, &cache);
    }

    let mut skipped = false;
    for (key, ids) in &ids_by_key {
        let Some(ids) = ids else {
            skipped = true;
            continue;
        };
        if ids.is_empty() {
            continue;
        }
        let Some(spec) = checked.iter().find(|s| &key_of(s) == key) else {
            continue;
        };
        let malware: Vec<&String> = ids.iter().filter(|id| id.starts_with("MAL-")).collect();
        if !malware.is_empty() && spec.version.is_some() {
            return Decision::Deny(deny_reason(spec, &malware));
        }
        if !malware.is_empty() {
            notes.push(format!(
                "bee supply-chain: {} has malware advisories ({}) on some version; this install names no exact version, so it is allowed. Pin a version and read the ids on osv.dev.",
                label(spec),
                join_ids(&malware)
            ));
        } else {
            let all: Vec<&String> = ids.iter().collect();
            notes.push(format!(
                "bee supply-chain: OSV lists advisories for {}: {}.",
                label(spec),
                join_ids(&all)
            ));
        }
    }
    if skipped {
        notes.push(SKIPPED_WARNING.to_string());
    }
    if notes.is_empty() { Decision::None } else { Decision::Allow(notes) }
}

fn join_ids(ids: &[&String]) -> String {
    ids.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")
}

fn label(spec: &InstallSpec) -> String {
    match &spec.version {
        Some(v) => format!("{}@{} ({})", spec.name, v, spec.ecosystem.osv_name()),
        None => format!("{} ({})", spec.name, spec.ecosystem.osv_name()),
    }
}

fn deny_reason(spec: &InstallSpec, malware: &[&String]) -> String {
    format!(
        "bee supply-chain: blocked. {} is listed as malware in OSV: {}. Remedy: pin a version that the advisory does not affect, read the id on osv.dev (https://osv.dev/{}), or add `{}:{}` to guards.supply_chain_allow in .bee/config.json.",
        label(spec),
        join_ids(malware),
        malware[0],
        spec.ecosystem.osv_name(),
        spec.name
    )
}

fn is_allowed(allow: &[&str], spec: &InstallSpec) -> bool {
    let entry = format!("{}:{}", spec.ecosystem.osv_name(), spec.name);
    allow.iter().any(|a| a.trim().eq_ignore_ascii_case(&entry))
}

fn key_of(spec: &InstallSpec) -> String {
    format!(
        "{}:{}@{}",
        spec.ecosystem.osv_name(),
        spec.name,
        spec.version.as_deref().unwrap_or("latest")
    )
}

fn load_cache(path: &Path) -> Map<String, Value> {
    match read_json(path) {
        ReadJson::Parsed(Value::Object(map)) => map,
        _ => Map::new(),
    }
}

fn cache_lookup(cache: &Map<String, Value>, key: &str, now: u64) -> Option<Option<Vec<String>>> {
    let entry = cache.get(key)?.as_object()?;
    let at = entry.get("at")?.as_u64()?;
    let skipped = entry.get("skipped").and_then(Value::as_bool).unwrap_or(false);
    let ttl = if skipped { SKIPPED_TTL_SECS } else { VERDICT_TTL_SECS };
    if now.saturating_sub(at) >= ttl {
        return None;
    }
    if skipped {
        return Some(None);
    }
    let ids = entry
        .get("ids")?
        .as_array()?
        .iter()
        .filter_map(|v| v.as_str().map(str::to_string))
        .collect();
    Some(Some(ids))
}

fn prune_cache(cache: &mut Map<String, Value>, now: u64) {
    let stale: Vec<String> = cache
        .keys()
        .filter(|key| cache_lookup(cache, key, now).is_none())
        .cloned()
        .collect();
    for key in stale {
        cache.remove(&key);
    }
}

fn cache_store(cache: &mut Map<String, Value>, key: &str, ids: Option<&[String]>, now: u64) {
    let entry = match ids {
        Some(ids) => json!({"at": now, "ids": ids}),
        None => json!({"at": now, "skipped": true}),
    };
    cache.insert(key.to_string(), entry);
}

fn save_cache(path: &Path, cache: &Map<String, Value>) {
    let _ = write_json_atomic(path, &Value::Object(cache.clone()));
}

#[cfg(test)]
mod tests;
