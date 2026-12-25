use crate::verbs::drivers::{ctx_serving_granted, declared_test_commands};
use crate::verbs::reservations::{finish, keys_known, sha256_hex, FlagV, Flags, Out};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

pub(crate) const PROTOCOL_FILE: &str = "WORKSPACE_PROTOCOL.md";

const BOUNDARIES_KEY: &str = "HUMAN_DECISION_BOUNDARIES";

const VENDORED_TREES: [&str; 5] = [
    ".claude/skills",
    ".agents/skills",
    ".codex/skills",
    ".claude-plugin/skills",
    ".codex-plugin/skills",
];

const REVIEW_FILES: [&str; 5] = ["LEADER.md", "AGENTS.md", "CLAUDE.md", "CONTRIBUTING.md", "docs/DEPLOY.md"];

const RELEASE_ENTRIES: [&str; 3] = ["scripts/release.sh", "scripts/deploy.sh", "docs/DEPLOY.md"];

const BASE_BOUNDARIES: [&str; 6] = [
    "a release, deploy, tag or push to a shared remote",
    "the uat acceptance of a standard or high-risk feature",
    "a change to gate_bypass or another gate rule",
    "reading or printing a secret-shaped file",
    "a P1 review finding",
    "a change that removes or weakens a guard or a pinned test",
];

const MERGE_AFTER_UAT: &str = "human approves uat, then the agent runs bee worktree merge";

const MERGE_BY_AGENT: &str = "agent, through bee worktree merge after a green bee test; the owner accepts at the uat door";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ProtocolValue {
    Scalar(String),
    List(Vec<String>),
}

impl ProtocolValue {
    fn is_filled(&self) -> bool {
        match self {
            ProtocolValue::Scalar(s) => !s.is_empty(),
            ProtocolValue::List(items) => !items.is_empty(),
        }
    }

    fn joined(&self) -> String {
        match self {
            ProtocolValue::Scalar(s) => s.clone(),
            ProtocolValue::List(items) => items.join(" && "),
        }
    }

    fn holds_placeholder(&self) -> bool {
        let one = |s: &String| (s.contains('<') && s.contains('>')) || s.contains(" | ");
        match self {
            ProtocolValue::Scalar(s) => one(s),
            ProtocolValue::List(items) => items.iter().any(one),
        }
    }

    fn to_json(&self) -> Value {
        match self {
            ProtocolValue::Scalar(s) => Value::String(s.clone()),
            ProtocolValue::List(items) => json!(items),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ProtocolState {
    Missing,
    Unreadable,
    Invalid,
    Valid,
}

impl ProtocolState {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            ProtocolState::Missing => "missing",
            ProtocolState::Unreadable => "unreadable",
            ProtocolState::Invalid => "invalid",
            ProtocolState::Valid => "valid",
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct ProtocolReport {
    pub state: ProtocolState,
    pub issues: Vec<String>,
    pub keys: BTreeMap<String, ProtocolValue>,
    pub sha256: Option<String>,
}

struct Scan {
    keys: BTreeMap<String, ProtocolValue>,
    duplicates: Vec<String>,
}

fn key_line(line: &str) -> Option<(&str, &str)> {
    let colon = line.find(':')?;
    let key = &line[..colon];
    let mut chars = key.chars();
    if !chars.next()?.is_ascii_uppercase() {
        return None;
    }
    if !chars.all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_') {
        return None;
    }
    Some((key, line[colon + 1..].trim()))
}

fn list_item(line: &str) -> Option<&str> {
    let rest = line.trim_start().strip_prefix('-')?;
    if rest.is_empty() || rest.starts_with(char::is_whitespace) {
        Some(rest.trim())
    } else {
        None
    }
}

fn scan(text: &str) -> Scan {
    let mut entries: Vec<(String, ProtocolValue)> = Vec::new();
    let mut collecting = false;
    for line in text.lines() {
        if let Some((key, value)) = key_line(line) {
            collecting = value.is_empty();
            entries.push((key.to_string(), ProtocolValue::Scalar(value.to_string())));
        } else if collecting {
            match list_item(line) {
                Some("") => {}
                Some(item) => {
                    if let Some((_, value)) = entries.last_mut() {
                        match value {
                            ProtocolValue::List(items) => items.push(item.to_string()),
                            ProtocolValue::Scalar(_) => {
                                *value = ProtocolValue::List(vec![item.to_string()])
                            }
                        }
                    }
                }
                None => collecting = false,
            }
        }
    }
    let mut keys = BTreeMap::new();
    let mut duplicates = Vec::new();
    for (key, value) in entries {
        if keys.insert(key.clone(), value).is_some() && !duplicates.contains(&key) {
            duplicates.push(key);
        }
    }
    Scan { keys, duplicates }
}

fn issues_for(root: &Path, scan: &Scan) -> Vec<String> {
    let keys = &scan.keys;
    let mut issues: Vec<String> =
        scan.duplicates.iter().map(|k| format!("duplicate key {k}")).collect();
    for owner in ["MERGE_OWNER", "DEPLOY_OWNER"] {
        if !keys.get(owner).is_some_and(ProtocolValue::is_filled) {
            issues.push(format!("{owner} is missing or empty — name the owner, for example `{owner}: human`"));
        }
    }
    match keys.get(BOUNDARIES_KEY) {
        None => issues.push(format!("{BOUNDARIES_KEY} is missing — add the key with at least one `- item` line")),
        Some(ProtocolValue::Scalar(s)) if s.is_empty() => {
            issues.push(format!("{BOUNDARIES_KEY} has no items — add at least one `- item` line under it"))
        }
        Some(ProtocolValue::Scalar(_)) => issues.push(format!(
            "{BOUNDARIES_KEY} is a single value — use the `- item` list form, one boundary per line"
        )),
        Some(ProtocolValue::List(_)) => {}
    }
    for (key, value) in keys {
        if value.holds_placeholder() {
            issues.push(format!("{key} still holds a template placeholder"));
        }
    }
    let full_test = keys.get("FULL_TEST").map(ProtocolValue::joined).filter(|v| !v.is_empty());
    if let (Some(full_test), Ok(declared)) = (full_test, declared_test_commands(root)) {
        let configured = declared.map(|commands| commands.join(" && ")).unwrap_or_default();
        if full_test != configured {
            issues.push(
                "FULL_TEST drifts from .bee/config.json commands.test — delete FULL_TEST or make it equal"
                    .to_string(),
            );
        }
    }
    issues
}

pub(crate) fn protocol_state(root: &Path) -> ProtocolReport {
    let report = |state, issues, keys, sha256| ProtocolReport { state, issues, keys, sha256 };
    let unreadable = |why: String| {
        report(ProtocolState::Unreadable, vec![why], BTreeMap::new(), None)
    };
    let bytes = match std::fs::read(root.join(PROTOCOL_FILE)) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return report(ProtocolState::Missing, Vec::new(), BTreeMap::new(), None)
        }
        Err(e) => return unreadable(format!("{PROTOCOL_FILE} cannot be read: {e}")),
    };
    let Ok(text) = String::from_utf8(bytes) else {
        return unreadable(format!("{PROTOCOL_FILE} is not valid UTF-8"));
    };
    let scanned = scan(&text);
    let issues = issues_for(root, &scanned);
    let state = if issues.is_empty() { ProtocolState::Valid } else { ProtocolState::Invalid };
    report(state, issues, scanned.keys, Some(sha256_hex(&text)))
}

pub(crate) fn protocol_sha256(control_root: &Path) -> Option<String> {
    std::fs::read_to_string(control_root.join(PROTOCOL_FILE)).ok().map(|text| sha256_hex(&text))
}

pub(crate) struct Facts {
    pub project_id: Option<String>,
    pub branch: Option<String>,
    pub branch_from_origin: bool,
    pub remote: Option<String>,
    pub merge_after_uat: bool,
    pub release_entry: Option<String>,
    pub vendored: Vec<String>,
}

struct Fact {
    key: &'static str,
    value: ProtocolValue,
    source: String,
}

fn git_lines(root: &Path, args: &[&str]) -> Vec<String> {
    std::process::Command::new("git")
        .args(args)
        .current_dir(root)
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| {
            String::from_utf8_lossy(&out.stdout)
                .lines()
                .map(|l| l.trim().to_string())
                .filter(|l| !l.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

fn git_first(root: &Path, args: &[&str]) -> Option<String> {
    git_lines(root, args).into_iter().next()
}

fn strip_credentials(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else {
        return url.to_string();
    };
    let (authority, tail) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    let host = authority.rsplit_once('@').map_or(authority, |(_, host)| host);
    format!("{scheme}://{host}{tail}")
}

fn release_entry(root: &Path) -> Option<String> {
    if let Some(found) = RELEASE_ENTRIES.iter().find(|rel| root.join(rel).is_file()) {
        return Some((*found).to_string());
    }
    workflow_files(root).into_iter().find(|rel| {
        let name = rel.rsplit('/').next().unwrap_or_default().to_lowercase();
        name.contains("release") || name.contains("deploy")
    })
}

fn workflow_files(root: &Path) -> Vec<String> {
    let mut files: Vec<String> = std::fs::read_dir(root.join(".github/workflows"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().is_file())
        .filter_map(|entry| entry.file_name().to_str().map(|name| format!(".github/workflows/{name}")))
        .collect();
    files.sort();
    files
}

fn review_files(root: &Path) -> Vec<String> {
    let mut files: Vec<String> =
        REVIEW_FILES.iter().filter(|rel| root.join(rel).is_file()).map(|rel| (*rel).to_string()).collect();
    files.extend(workflow_files(root));
    files
}

pub(crate) fn gather_facts(root: &Path) -> Facts {
    let origin_head = git_first(root, &["symbolic-ref", "--short", "refs/remotes/origin/HEAD"])
        .and_then(|name| name.strip_prefix("origin/").map(str::to_string));
    let branch_from_origin = origin_head.is_some();
    let branch = origin_head.or_else(|| git_first(root, &["branch", "--show-current"]));
    let merge_after_uat = crate::state::read_config_raw(root).get("uat_stop").and_then(Value::as_str) == Some("merge");
    Facts {
        project_id: root.file_name().and_then(|n| n.to_str()).map(str::to_string),
        branch,
        branch_from_origin,
        remote: git_first(root, &["remote", "get-url", "origin"]).map(|url| strip_credentials(&url)),
        merge_after_uat,
        release_entry: release_entry(root),
        vendored: VENDORED_TREES.iter().filter(|dir| root.join(dir).is_dir()).map(|dir| (*dir).to_string()).collect(),
    }
}

fn fact_rows(facts: &Facts) -> Vec<Fact> {
    let scalar = |key, value: &str, source: &str| Fact {
        key,
        value: ProtocolValue::Scalar(value.to_string()),
        source: source.to_string(),
    };
    let mut rows = Vec::new();
    if let Some(id) = &facts.project_id {
        rows.push(scalar("PROJECT_ID", id, "the control root directory name"));
    }
    if let Some(branch) = &facts.branch {
        let source =
            if facts.branch_from_origin { "git refs/remotes/origin/HEAD" } else { "git current branch" };
        rows.push(scalar("DEFAULT_BRANCH", branch, source));
    }
    if let Some(remote) = &facts.remote {
        rows.push(scalar("REPOSITORY_REMOTE", remote, "git origin fetch URL, credentials removed"));
    }
    let (merge_owner, merge_source) = if facts.merge_after_uat {
        (MERGE_AFTER_UAT, ".bee/config.json uat_stop is merge")
    } else {
        (MERGE_BY_AGENT, ".bee/config.json uat_stop is not merge")
    };
    rows.push(scalar("MERGE_OWNER", merge_owner, merge_source));
    rows.push(match &facts.release_entry {
        Some(entry) => scalar(
            "DEPLOY_OWNER",
            &format!("human; the agent runs {entry} only when the owner asks"),
            &format!("the release entry {entry}"),
        ),
        None => scalar("DEPLOY_OWNER", "human", "no release entry found"),
    });
    rows.push(Fact {
        key: BOUNDARIES_KEY,
        value: ProtocolValue::List(BASE_BOUNDARIES.iter().map(|b| (*b).to_string()).collect()),
        source: "bee's base set".to_string(),
    });
    let mut areas = vec![".bee/*.json and .bee/*.jsonl change only through the bee CLI".to_string()];
    areas.extend(facts.vendored.iter().map(|dir| format!("{dir} is vendored by bee; never hand-edit it")));
    let source = if facts.vendored.is_empty() {
        "bee's base set".to_string()
    } else {
        format!("bee's base set; the vendored trees {}", facts.vendored.join(", "))
    };
    rows.push(Fact { key: "PROTECTED_AREAS", value: ProtocolValue::List(areas), source });
    rows
}

pub(crate) fn render_protocol(facts: &Facts) -> String {
    let rows = fact_rows(facts);
    let title = facts.project_id.as_deref().map_or(String::new(), |id| format!(" — {id}"));
    let mut out = format!(
        "# Workspace protocol{title}\n\nThe project owner owns this file. The leader reads it in full before it\nroutes work. `bee protocol check` reports its state.\n\nTest commands are not here. They live in `.bee/config.json` `commands.test`,\nand `bee test` runs them.\n\n## Sources\n\n"
    );
    for row in &rows {
        out.push_str(&format!("- {}: {}\n", row.key, row.source));
    }
    out.push_str("\n```text\nWORKSPACE_PROTOCOL_VERSION: 1\nPROJECT_CRITICALITY: medium\n");
    for row in &rows {
        if matches!(row.key, "MERGE_OWNER" | BOUNDARIES_KEY | "PROTECTED_AREAS") {
            out.push('\n');
        }
        match &row.value {
            ProtocolValue::Scalar(value) => out.push_str(&format!("{}: {value}\n", row.key)),
            ProtocolValue::List(items) => {
                out.push_str(&format!("{}:\n", row.key));
                for item in items {
                    out.push_str(&format!("- {item}\n"));
                }
            }
        }
    }
    out.push_str("```\n");
    out
}

fn facts_json(facts: &Facts) -> Value {
    let rows: Vec<Value> = fact_rows(facts)
        .into_iter()
        .map(|row| {
            let value = match row.value {
                ProtocolValue::Scalar(s) => s,
                ProtocolValue::List(items) => items.join("; "),
            };
            json!({"key": row.key, "value": value, "source": row.source})
        })
        .collect();
    json!(rows)
}

fn next_step(review: &[String]) -> String {
    let read = if review.is_empty() {
        String::new()
    } else {
        format!("read {}, then ", review.join(", "))
    };
    format!(
        "next: {read}add the project's own boundaries, protected areas and anti-patterns, set PROJECT_CRITICALITY, never add a test command, then run `bee protocol check`."
    )
}

fn failure(kind: &str, reason: &str, path: &Path, fix: String) -> Value {
    json!({
        "ok": false,
        "type": kind,
        "reason": reason,
        "path": path.display().to_string(),
        "fix": fix,
    })
}

pub(crate) fn init_protocol(root: &Path) -> Result<Value, Value> {
    let path = root.join(PROTOCOL_FILE);
    let facts = gather_facts(root);
    let created = std::fs::OpenOptions::new().write(true).create_new(true).open(&path);
    let mut file = match created {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            return Err(failure(
                "refused",
                "protocol_exists",
                &path,
                format!("{PROTOCOL_FILE} already exists and was left untouched — edit it by hand and run `bee protocol check` to read its state"),
            ))
        }
        Err(e) => {
            return Err(failure("failed", "write_failed", &path, format!("could not create {PROTOCOL_FILE}: {e}")))
        }
    };
    if let Err(e) = file.write_all(render_protocol(&facts).as_bytes()) {
        return Err(failure("failed", "write_failed", &path, format!("could not write {PROTOCOL_FILE}: {e}")));
    }
    let review = review_files(root);
    Ok(json!({
        "ok": true,
        "path": path.display().to_string(),
        "state": protocol_state(root).state.as_str(),
        "facts": facts_json(&facts),
        "review": review,
        "next": next_step(&review),
    }))
}

pub(crate) fn print_protocol(root: &Path) -> Value {
    let facts = gather_facts(root);
    json!({
        "ok": true,
        "path": root.join(PROTOCOL_FILE).display().to_string(),
        "rendered": render_protocol(&facts),
        "facts": facts_json(&facts),
        "review": review_files(root),
    })
}

fn check_value(root: &Path) -> (Value, String) {
    let report = protocol_state(root);
    let path = root.join(PROTOCOL_FILE);
    let keys: Map<String, Value> =
        report.keys.iter().map(|(k, v)| (k.clone(), v.to_json())).collect();
    let state = report.state.as_str();
    let mut lines = vec![format!("workspace protocol: {state} ({})", path.display())];
    match report.state {
        ProtocolState::Missing => {
            lines.push("optional — `bee protocol init` writes a starter file".to_string())
        }
        _ => {
            for issue in &report.issues {
                lines.push(format!("issue: {issue}"));
            }
            if !report.keys.is_empty() {
                lines.push(format!("keys: {}", report.keys.keys().cloned().collect::<Vec<_>>().join(", ")));
            }
            if let Some(sha) = &report.sha256 {
                lines.push(format!("sha256: {sha}"));
            }
        }
    }
    let value = json!({
        "ok": true,
        "path": path.display().to_string(),
        "state": state,
        "issues": report.issues,
        "keys": keys,
        "sha256": report.sha256,
    });
    (value, lines.join("\n"))
}

fn init_value(root: &Path) -> (Value, String, u8) {
    match init_protocol(root) {
        Ok(value) => {
            let text = format!(
                "wrote {}\n{}",
                value["path"].as_str().unwrap_or(PROTOCOL_FILE),
                value["next"].as_str().unwrap_or_default()
            );
            (value, text, 0)
        }
        Err(value) => {
            let text = format!(
                "protocol init {}: {} — {}",
                value["type"].as_str().unwrap_or("refused"),
                value["path"].as_str().unwrap_or(PROTOCOL_FILE),
                value["fix"].as_str().unwrap_or_default()
            );
            (value, text, 1)
        }
    }
}

fn print_value(root: &Path) -> (Value, String, u8) {
    let value = print_protocol(root);
    let text = value["rendered"].as_str().unwrap_or_default().to_string();
    (value, text, 0)
}

pub(crate) fn run(sub: &str, flags: Flags, use_json: bool, t0: Instant) -> Option<ExitCode> {
    let (cmd, init): (&'static str, bool) = match sub {
        "check" => ("protocol check", false),
        "init" => ("protocol init", true),
        _ => return None,
    };
    if !keys_known(&flags, if init { &["print"] } else { &[] }) {
        return None;
    }
    let print = match flags.get("print") {
        None => false,
        Some(FlagV::Present) => true,
        Some(FlagV::S(s)) if s == "true" => true,
        Some(FlagV::S(s)) if s == "false" => false,
        Some(FlagV::S(_)) => return None,
    };
    let ctx = match ctx_serving_granted(cmd, use_json, t0)? {
        Ok(ctx) => ctx,
        Err(code) => return Some(code),
    };
    let (value, text, code) = if init && print {
        print_value(&ctx.root)
    } else if init {
        init_value(&ctx.root)
    } else {
        let (value, text) = check_value(&ctx.root);
        (value, text, 0)
    };
    finish(&ctx, Ok(Out::Emit(value, text, code)))
}
