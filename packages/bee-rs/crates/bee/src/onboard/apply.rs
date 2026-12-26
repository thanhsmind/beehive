// onboard::apply — applyPlan (onboard_bee.mjs l. 3535–4018).
//
// Write-gate order is load-bearing and ported verbatim:
//   1. worktree-migration conflicts (msn-18d / advisor F4) — outranks
//      everything, zero mutations,
//   2. the codex-hybrid hook-write preflight (advisor R3, fail-closed),
//   2b. the hooks-merge validity preflight — a settings/hooks file that
//       exists but is malformed (bad JSON, a non-object `hooks` key, a
//       non-array event value) refuses by name, zero mutations, rather than
//       being treated as absent and silently rewritten,
//   3. the D3 blocked-first skill refusal (--force-downgrade overrides only
//      a fully-numeric version refusal).
// Only then does the item loop run, and only after IT does onboarding.json
// get its rewrite.

use super::agents::compute_agents_sync_record;
use super::hooks_wiring as hw;
use super::journal;
use super::merge::{merge_agents_content, merge_gitignore_content};
use super::migration::{apply_worktree_migration, build_migration_conflict_reason, stranded_json};
use super::notices::compose_agents_header;
use super::retired_opencode as retired;
use super::plan::{
    compute_plan, verify_copy_refusal, verify_edit_reason, verify_marker_errors, verify_root_refusal, verify_source_root,
    ComputedPlan, Judged, Options,
};
use super::render::{
    build_render_sidecar, render_skill_bytes, runtime_for_target_kind, source_skill_digest_entries,
    walk_skill_tree, walk_verify_tree, Walk,
};
use super::skills::{
    apply_remove_skill, apply_sync_skill, design_picked, SkillSync, SkillTarget,
};
use super::source::Engine;
use super::templates as T;
use super::util::{
    exists, join_rel, lstat_if_exists, read_json_if_exists, read_text_if_exists, sha256_bytes, write_file_atomic,
};
use crate::jsjson;
use crate::verbs::verify::{complete_writes, swap_present, swap_put, Put, Saved};
use super::unmarked::{kept_link_row, record_link, set_links, sidecar_describes, Links};
use crate::verbs::skillstation_group::{carries_alias_marker, hub_runner, RELATED_SKILLS};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

pub struct ApplyBlocked {
    pub status: String,
    pub reason: String,
    /// Absent for the migration-conflict and hook-collision refusals — Node
    /// leaves `versions`/`skills` `undefined` there and JSON.stringify drops
    /// the keys entirely.
    pub versions: Option<Value>,
    pub skills: Option<Value>,
    pub host_items: Option<Vec<Value>>,
    pub stranded: Option<Value>,
    pub bee_version: Option<String>,
}

struct WriteError {
    action: String,
    skill: Value,
    target: Value,
    path: PathBuf,
    error: String,
}

#[derive(Default)]
pub struct Writes {
    action: String,
    skill: Value,
    target: Value,
    in_home: bool,
    failed: Vec<WriteError>,
    home: Vec<WriteError>,
}

impl Writes {
    fn begin(&mut self, action: &str, skill: &Value, target: &Value) {
        self.in_home = matches!(action, "refresh_legacy_global_skill" | "ensure_codex_statusline")
            || matches!(target.as_str(), Some("global" | "legacy-global"));
        self.action = action.to_string();
        self.skill = skill.clone();
        self.target = target.clone();
    }

    fn count(&self) -> usize {
        self.failed.len() + self.home.len()
    }

    fn failed_under(&self, root: &Path) -> bool {
        self.failed.iter().chain(&self.home).any(|f| f.path.starts_with(root))
    }

    pub(super) fn check<T>(&mut self, path: &Path, result: std::io::Result<T>) -> bool {
        let Err(error) = result else {
            return true;
        };
        let row = WriteError {
            action: self.action.clone(),
            skill: self.skill.clone(),
            target: self.target.clone(),
            path: path.to_path_buf(),
            error: error.to_string(),
        };
        if self.in_home { &mut self.home } else { &mut self.failed }.push(row);
        false
    }

    pub(super) fn write(&mut self, path: &Path, content: &[u8]) -> bool {
        self.check(path, write_file_atomic(path, content))
    }

    pub(super) fn mkdir(&mut self, path: &Path) -> bool {
        self.check(path, std::fs::create_dir_all(path))
    }

    fn copy(&mut self, from: &Path, to: &Path) -> bool {
        self.check(to, std::fs::copy(from, to))
    }

    pub(super) fn remove_file(&mut self, path: &Path) -> bool {
        self.check(path, gone_is_done(std::fs::remove_file(path)))
    }

    pub(super) fn remove_empty_dir(&mut self, path: &Path) -> bool {
        let result = match std::fs::remove_dir(path) {
            Err(e) if e.kind() == std::io::ErrorKind::DirectoryNotEmpty => Ok(()),
            other => gone_is_done(other),
        };
        self.check(path, result)
    }

    pub(super) fn remove_tree(&mut self, path: &Path) -> bool {
        self.check(path, gone_is_done(std::fs::remove_dir_all(path)))
    }

    fn failed_rows(&self, repo_root: &Path) -> Vec<Value> {
        self.failed
            .iter()
            .map(|f| {
                json!({
                    "action": f.action,
                    "path": shown_path(repo_root, &f.path),
                    "error": f.error,
                })
            })
            .collect()
    }

    fn home_skips(&self, repo_root: &Path) -> Vec<Value> {
        self.home
            .iter()
            .map(|f| {
                let target = if f.target.is_null() { json!(f.action) } else { f.target.clone() };
                json!({
                    "skill": f.skill,
                    "target": target,
                    "reason": format!("could not write {} - {}", shown_path(repo_root, &f.path), f.error),
                })
            })
            .collect()
    }
}

fn gone_is_done(result: std::io::Result<()>) -> std::io::Result<()> {
    match result {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

fn shown_path(repo_root: &Path, path: &Path) -> String {
    match crate::path_identity::strip_root_lexical(path, repo_root) {
        Some(rel) => rel.to_string_lossy().replace('\\', "/"),
        None => path.to_string_lossy().into_owned(),
    }
}

struct SkillStamp {
    kind: String,
    root: PathBuf,
    path: PathBuf,
    content: String,
}

impl SkillStamp {
    fn is_current(&self) -> bool {
        read_text_if_exists(&self.path) == self.content
    }

    fn item(&self, repo_root: &Path) -> Value {
        json!({"action": "write_skill_stamp", "path": shown_path(repo_root, &self.path)})
    }
}

fn wanted_skill_stamps(
    repo_root: &Path,
    skill_sync: &SkillSync,
    bee_version: &Option<String>,
    plan: &[Value],
    links: &Links,
    design_only: bool,
) -> Vec<SkillStamp> {
    let version = json!({
        "version": bee_version.as_ref().map(|v| json!(v)).unwrap_or(Value::Null)
    });
    let mut stamps = Vec::new();
    for t in &skill_sync.targets {
        let is_repo_root = T::REPO_SKILL_TARGETS.iter().any(|(kind, _)| *kind == t.kind);
        if !is_repo_root || !matches!(t.mode, Some("sync") | Some("fresh")) {
            continue;
        }
        let runtime = runtime_for_target_kind(&t.kind);
        let mut bodies = Vec::new();
        let (owned_links, edited_links) = links.after(plan);
        if !design_only {
            let mut body =
                build_render_sidecar(runtime, &owned_skill_entries(skill_sync, t, plan));
            if links.recorded_in(&t.kind) {
                set_links(&mut body, &owned_links, &edited_links);
            }
            bodies.push((T::RENDER_SIDECAR, body));
            bodies.push((T::SKILLS_VERSION_STAMP, version.clone()));
        } else if t.blocked.is_none()
            && let Some(mut body) = refreshed_design_rows(repo_root, skill_sync, t, plan, runtime)
        {
            if links.recorded_in(&t.kind) {
                set_links(&mut body, &owned_links, &edited_links);
            }
            bodies.push((T::RENDER_SIDECAR, body));
        }
        for (name, body) in bodies {
            stamps.push(SkillStamp {
                kind: t.kind.clone(),
                root: t.target_root.clone(),
                path: t.target_root.join(name),
                content: format!("{}\n", jsjson::stringify_pretty(&body)),
            });
        }
    }
    stamps
}

type SkillEntry = (String, Vec<(String, String)>);

fn owned_skill_entries(skill_sync: &SkillSync, t: &SkillTarget, plan: &[Value]) -> Vec<SkillEntry> {
    let runtime = runtime_for_target_kind(&t.kind);
    let sources = &skill_sync.sources;
    let mut incoming = source_skill_digest_entries(&sources.skills_root, runtime);
    incoming.extend(
        source_skill_digest_entries(&sources.design_root, runtime)
            .into_iter()
            .filter(|(name, _)| design_picked(&sources.design_packs, name)),
    );
    let mut names: Vec<&str> = incoming.iter().map(|(name, _)| name.as_str()).collect();
    for name in &t.withheld {
        if !names.contains(&name.as_str()) {
            names.push(name);
        }
    }
    let item_for = |i: &Value, name: &str, actions: &[&str]| {
        i["skill"] == name && i["action"].as_str().is_some_and(|a| actions.contains(&a))
    };
    let mut owned = Vec::new();
    for name in names {
        let blocked = t.items.iter().any(|i| {
            i["skill"] == name && i["action"].as_str().is_some_and(|a| a.starts_with("blocked_"))
        });
        let leaving = plan.iter().any(|i| {
            item_for(i, name, &["remove_skill", "skillstation_alias"])
                && i["target"].as_str().unwrap_or("repo-claude") == t.kind
        });
        if blocked || leaving || t.kept.iter().any(|k| k["skill"] == name) {
            continue;
        }
        if t.items.iter().any(|i| item_for(i, name, &["sync_skill"])) {
            owned.extend(incoming.iter().find(|(n, _)| n == name).cloned());
            continue;
        }
        let dir = t.target_root.join(name);
        if !lstat_if_exists(&dir).is_some_and(|s| s.is_dir && !s.is_symlink)
            || carries_alias_marker(&read_text_if_exists(&dir.join("SKILL.md")), name)
        {
            continue;
        }
        let installed = walk_skill_tree(&dir, None);
        if installed.blocked.is_none() {
            owned.push((name.to_string(), installed.files));
        }
    }
    owned
}

fn refreshed_design_rows(
    repo_root: &Path,
    skill_sync: &SkillSync,
    t: &SkillTarget,
    plan: &[Value],
    runtime: &str,
) -> Option<Value> {
    let mut sidecar = read_json_if_exists(&t.target_root.join(T::RENDER_SIDECAR))?;
    if sidecar["schema"] != T::RENDER_SCHEMA
        || !sidecar_describes(repo_root, &t.target_root, &sidecar, runtime)
    {
        return None;
    }
    sidecar["target_runtime"] = json!(runtime);
    let design = |row: &Value| {
        row["name"].as_str().is_some_and(|n| n == "bee-design" || n.starts_with("bee-design-"))
    };
    let mut rows = sidecar.get("skills").and_then(Value::as_array)?.clone();
    rows.retain(|row| !design(row));
    let fresh = build_render_sidecar(runtime, &owned_skill_entries(skill_sync, t, plan));
    rows.extend(fresh["skills"].as_array()?.iter().filter(|row| design(row)).cloned());
    rows.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
    sidecar["skills"] = Value::Array(rows);
    Some(sidecar)
}

pub(super) fn skill_stamp_items(
    repo_root: &Path,
    skill_sync: &SkillSync,
    bee_version: &Option<String>,
    plan: &[Value],
    links: &Links,
    design_only: bool,
) -> Vec<Value> {
    let hive_blocked = |kind: &str| {
        skill_sync.targets.iter().filter(|t| t.kind == kind).any(|t| {
            t.blocked.is_some()
                || t.items.iter().any(|i| {
                    i["skill"] == "bee-hive"
                        && i["action"].as_str().is_some_and(|a| a.starts_with("blocked_"))
                })
        })
    };
    wanted_skill_stamps(repo_root, skill_sync, bee_version, plan, links, design_only)
        .iter()
        .filter(|s| !hive_blocked(&s.kind) && !s.is_current())
        .map(|s| s.item(repo_root))
        .collect()
}

pub struct ApplyOk {
    pub applied: Vec<Value>,
    pub failed: Vec<Value>,
    pub onboarding: Value,
    pub bee_version: Option<String>,
    pub forced_downgrade: bool,
    pub forced_versions: Option<Value>,
    pub skills: Value,
    pub retired_notice: Option<String>,
}

pub enum ApplyOutcome {
    Blocked(Box<ApplyBlocked>),
    Ok(Box<ApplyOk>),
}

/// Whether a `remove_helper` plan item may unlink its target. Two admissible
/// sources (see plan.rs 3a/3b): a NAMED retired shim, or a helper the ledger
/// records that the source no longer ships. Both are flat `.mjs` files
/// directly under `.bee/bin/`.
///
/// The `.mjs` suffix is load-bearing, not decoration: `.bee/bin/` also holds
/// `bee.exe`/`bee`, the actual binary this process is running from. A plan item
/// that somehow named it must NEVER reach `remove_file` — bee would delete
/// itself, on every host, during a routine onboard.
fn remove_helper_admissible(rel: &str) -> bool {
    let name = posix_basename(rel);
    (T::RETIRED_HELPERS.contains(&name) || name.ends_with(".mjs"))
        && posix_dirname(rel) == ".bee/bin"
}

pub(crate) fn remove_pi_extension_admissible(rel: &str) -> bool {
    if rel.contains("..") {
        return false;
    }
    if rel == ".pi/extensions/bee-guard.ts" {
        return true;
    }
    if let Some(rest) = rel.strip_prefix(".pi/extensions/bee-guard/") {
        return !rest.is_empty() && rest.ends_with(".ts") && !rest.contains('/') && rest != ".ts";
    }
    false
}

/// JS `path.dirname` on the POSIX-shaped `item.path` strings this script
/// constructs itself.
fn posix_dirname(p: &str) -> &str {
    match p.rfind('/') {
        Some(0) => &p[..1],
        Some(i) => &p[..i],
        None => ".",
    }
}

fn posix_basename(p: &str) -> &str {
    match p.rfind('/') {
        Some(i) => &p[i + 1..],
        None => p,
    }
}

#[derive(Default)]
struct Copied {
    hashes: Map<String, Value>,
    edited: Option<String>,
}

#[derive(Default)]
pub(super) struct CopyWrites {
    pub(super) wrote: Vec<(Saved, Vec<u8>)>,
    pub(super) limits: Vec<String>,
}

fn recorded_hash(repo_root: &Path, copy: &str, file: &str) -> Option<String> {
    let onboarding = read_json_if_exists(&repo_root.join(".bee").join("onboarding.json"))?;
    onboarding["managed"]["verify_skills"][copy][file].as_str().map(str::to_string)
}

struct Due<'a> {
    rel: &'a str,
    bytes: Vec<u8>,
    hash: String,
    before: Option<Vec<u8>>,
}

/// The write half of plan.rs section 8 (verification-ships-to-hosts D3):
/// render ONE host-generated `.bee/verify/<name>/` into ONE runtime skill
/// home. `Some(reason)` is a loud per-skill skip, exactly as `apply_sync_skill`
/// reports one.
///
/// It is modelled on the `copy_expertise` arm above, NOT on `apply_sync_skill`:
/// it creates directories and writes rendered bytes, and it has no cleanup
/// phase at all. `apply_remove_skill`, `remove_dir_all`, `remove_dir` and
/// `remove_file` are unreachable from here by construction — a `verify-*`
/// directory in a runtime home that bee never generated is data this code
/// cannot delete, and neither is an extra file a host dropped INSIDE a
/// rendered one. Staleness belongs to `bee-verify-upkeep`, in a git working
/// tree, where a deletion is reviewable.
///
/// Every plan-time check is re-run here so a plan-to-apply race fails closed
/// rather than writing through a link that appeared in between.
fn apply_copy_verify_skill(
    repo_root: &Path,
    name: &str,
    copy: &str,
    runtime: &str,
    judged: Option<&Walk>,
    may_write: &dyn Fn(&str, &[u8]) -> bool,
    writes: &mut Writes,
    copies: &mut CopyWrites,
) -> Result<Copied, String> {
    if let Some(reason) = verify_root_refusal(repo_root) {
        return Err(format!("{reason} - {name} skipped"));
    }
    let source_dir = verify_source_root(repo_root).join(name);
    if !lstat_if_exists(&source_dir).is_some_and(|s| !s.is_symlink && s.is_dir) {
        return Err(format!("source .bee/verify/{name} is not a plain directory - skipped"));
    }
    let render = |buf: &[u8]| render_skill_bytes(buf, runtime);
    let source_walk = walk_verify_tree(&source_dir, Some(&render));
    if let Some(b) = &source_walk.blocked {
        return Err(format!(
            "source .bee/verify/{name} contains a {} at {} - skipped",
            b.reason, b.path
        ));
    }
    let marker_errors = verify_marker_errors(&source_dir);
    if !marker_errors.is_empty() {
        return Err(format!(
            "source .bee/verify/{name} has malformed bee:only markers - skipped, nothing rendered: {}",
            marker_errors.join("; ")
        ));
    }
    if let Some(reason) = verify_copy_refusal(repo_root, copy) {
        return Err(reason);
    }
    let target_dir = &join_rel(repo_root, copy);
    match lstat_if_exists(target_dir) {
        Some(st) if st.is_symlink => {
            return Err(format!(
                "installed {name} is a symlink (plausibly a live checkout) - skipped, never written through"
            ));
        }
        Some(st) if !st.is_dir => {
            return Err(format!("installed {name} is not a directory - skipped, never removed"));
        }
        Some(_) => {
            if let Some(b) = &walk_verify_tree(target_dir, None).blocked {
                return Err(format!(
                    "installed {name} contains a {} at {} - skipped, nothing inside it written",
                    b.reason, b.path
                ));
            }
        }
        None => {}
    }
    let mut out = Copied::default();
    let mut due: Vec<Due<'_>> = Vec::new();
    for (rel, _) in &source_walk.files {
        let source = join_rel(&source_dir, rel);
        let bytes = match swap_present(&source) {
            Ok(Some(raw)) => render(&raw),
            Ok(None) => continue,
            Err(e) => {
                writes.check::<()>(&source, Err(e));
                continue;
            }
        };
        let hash = sha256_bytes(&bytes);
        let target = join_rel(target_dir, rel);
        let now = match swap_present(&target) {
            Ok(now) => now,
            Err(e) => {
                writes.check::<()>(&target, Err(e));
                continue;
            }
        };
        let found = now.as_deref().map(sha256_bytes);
        out.hashes.insert(rel.clone(), json!(hash));
        if found.as_ref() == Some(&hash) {
            continue;
        }
        if found.as_deref() != judged.and_then(|walk| walk.file_hash(rel)) {
            keep_edit(repo_root, copy, rel, &mut out);
            continue;
        }
        if now.as_deref().is_some_and(|now| recorded_hash(repo_root, copy, rel) != found && !may_write(&format!("{copy}/{rel}"), now)) {
            keep_edit(repo_root, copy, rel, &mut out);
            continue;
        }
        due.push(Due { rel, bytes, hash, before: now });
    }
    let about_to_write: Vec<(&str, &str)> = due.iter().map(|d| (d.rel, d.hash.as_str())).collect();
    if let Err(e) = journal::announce(repo_root, copy, &about_to_write) {
        writes.check::<()>(&join_rel(repo_root, journal::PATH), Err(e));
        return Ok(out);
    }
    if !writes.mkdir(target_dir) {
        return Ok(out);
    }
    for rel in &source_walk.dirs {
        writes.mkdir(&join_rel(target_dir, rel));
    }
    for Due { rel, bytes, before, .. } in due {
        let path = format!("{copy}/{rel}");
        match swap_put(repo_root, &path, &bytes, before.as_deref(), &mut copies.limits) {
            Put::Written => copies.wrote.push((Saved { path, before }, bytes)),
            Put::Moved => keep_edit(repo_root, copy, rel, &mut out),
            Put::Failed(why) => {
                writes.check::<()>(&join_rel(repo_root, &path), Err(std::io::Error::other(why)));
            }
        }
    }
    Ok(out)
}

fn keep_edit(repo_root: &Path, copy: &str, file: &str, out: &mut Copied) {
    if let Some(written) = recorded_hash(repo_root, copy, file) {
        out.hashes.insert(file.to_string(), json!(written));
    }
    out.edited.get_or_insert_with(|| file.to_string());
}

fn edit_row(copy: &str, name: &str, target: &str, file: &str) -> Value {
    json!({"skill": name, "target": target, "reason": verify_edit_reason(copy, file, name)})
}

fn limit_rows(limits: &[String]) -> impl Iterator<Item = Value> + '_ {
    limits.iter().map(|limit| json!({"skill": "verify", "target": "repo-claude", "reason": limit}))
}

pub(super) fn apply_verify_only(
    repo_root: &Path,
    items: &[Value],
    judged: &Judged,
    may_write: &dyn Fn(&str, &[u8]) -> bool,
) -> (Vec<Value>, Vec<Value>, Vec<Value>, CopyWrites) {
    let mut writes = Writes::default();
    let mut copies = CopyWrites::default();
    let mut applied: Vec<Value> = Vec::new();
    let mut skipped: Vec<Value> = Vec::new();
    let mut recorded: Map<String, Value> = Map::new();
    let mut settled: Vec<String> = Vec::new();
    for item in items {
        let rel = item["path"].as_str().unwrap_or("");
        let kind = item["target"].as_str().unwrap_or("");
        let skill = item["skill"].as_str().unwrap_or("");
        match item["action"].as_str().unwrap_or("") {
            "copy_verify_skill" | "record_verify_skill" => {
                writes.begin("copy_verify_skill", &item["skill"], &item["target"]);
                let mark = writes.count();
                match apply_copy_verify_skill(
                    repo_root,
                    skill,
                    rel,
                    runtime_for_target_kind(kind),
                    judged.get(rel),
                    may_write,
                    &mut writes,
                    &mut copies,
                ) {
                    Err(reason) => {
                        skipped.push(json!({"skill": skill, "target": kind, "reason": reason}));
                    }
                    Ok(_) if writes.count() > mark => {}
                    Ok(copied) => {
                        recorded.insert(rel.to_string(), Value::Object(copied.hashes));
                        match copied.edited {
                            Some(file) => skipped.push(edit_row(rel, skill, kind, &file)),
                            None => {
                                settled.push(rel.to_string());
                                applied.push(item.clone());
                            }
                        }
                    }
                }
            }
            "blocked_verify_skill" => {
                skipped.push(json!({"skill": skill, "target": kind, "reason": item["reason"]}));
            }
            _ => {}
        }
    }
    if !recorded.is_empty() {
        let onboarding_path = repo_root.join(".bee").join("onboarding.json");
        if let Some(mut onboarding) = read_json_if_exists(&onboarding_path) {
            if let Some(root) = onboarding.as_object_mut() {
                let managed = root.entry("managed").or_insert_with(|| json!({}));
                if let Some(managed) = managed.as_object_mut() {
                    let ledger = managed.entry("verify_skills").or_insert_with(|| json!({}));
                    if let Some(ledger) = ledger.as_object_mut() {
                        for (rel, hashes) in recorded {
                            ledger.insert(rel, hashes);
                        }
                    }
                }
            }
            writes.begin("write_onboarding", &Value::Null, &Value::Null);
            if writes.write(
                &onboarding_path,
                format!("{}\n", jsjson::stringify_pretty(&onboarding)).as_bytes(),
            ) {
                writes.check(&onboarding_path, journal::settle(repo_root, &settled));
            }
        }
    }
    (applied, skipped, writes.failed_rows(repo_root), copies)
}

/// utcNow(): `new Date().toISOString()`.
fn utc_now() -> String {
    chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string()
}

const SKILLSTATION_PUBLISH_STAGE: &str = ".bee/tmp/skillstation-publish";
const SKILLSTATION_REASON_LIMIT: usize = 200;

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in super::util::read_dir_sorted(from) {
        let source = from.join(&entry.name);
        let target = to.join(&entry.name);
        if entry.is_dir {
            copy_tree(&source, &target)?;
        } else if entry.is_file {
            std::fs::copy(&source, &target)?;
        }
    }
    Ok(())
}

fn skillstation_reason(text: &str) -> String {
    let joined = text
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if joined.chars().count() <= SKILLSTATION_REASON_LIMIT {
        return joined;
    }
    let cut: String = joined.chars().take(SKILLSTATION_REASON_LIMIT).collect();
    format!("{cut}...")
}

fn skillstation_failure_text(out: &std::process::Output) -> String {
    let stderr = String::from_utf8_lossy(&out.stderr);
    if !stderr.trim().is_empty() {
        return skillstation_reason(&stderr);
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    if let Ok(v) = serde_json::from_str::<Value>(&stdout) {
        if let Some(why) = v
            .get("error")
            .and_then(|e| e.get("render"))
            .and_then(|r| r.get("WHY"))
            .and_then(Value::as_str)
        {
            return skillstation_reason(why);
        }
        if let Some(summary) = v.get("summary").and_then(Value::as_str) {
            return skillstation_reason(summary);
        }
    }
    skillstation_reason(&stdout)
}

fn skillstation_program() -> std::ffi::OsString {
    "skillstation".into()
}

pub(crate) fn run_skillstation(cwd: &Path, args: &[&str]) -> Result<Value, String> {
    let out = std::process::Command::new(skillstation_program())
        .args(args)
        .current_dir(cwd)
        .output()
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                "skillstation is not on PATH".to_string()
            } else {
                format!("skillstation could not be started - {e}")
            }
        })?;
    if !out.status.success() {
        let said = skillstation_failure_text(&out);
        let said = if said.is_empty() {
            format!("skillstation exited {}", out.status)
        } else {
            said
        };
        return Err(said);
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    serde_json::from_str::<Value>(&stdout)
        .map_err(|_| format!("skillstation printed no JSON - {}", skillstation_reason(&stdout)))
}

fn skillstation_commit_hash(v: &Value) -> Option<String> {
    v.get("commit")
        .and_then(|c| c.get("hash"))
        .and_then(Value::as_str)
        .or_else(|| v.get("hub_commit").and_then(Value::as_str))
        .map(str::to_string)
}

fn principle_routing_flags(staged: &Path) -> Vec<String> {
    let trigger = super::skills::frontmatter_description(&read_text_if_exists(&staged.join("SKILL.md")));
    let mut flags = Vec::new();
    if let Some(trigger) = trigger {
        flags.extend(["--trigger".to_string(), trigger]);
    }
    flags.extend(
        ["--not-for", "a task bee orient did not route to this principle", "--min-scope", "multi_step"]
            .map(String::from),
    );
    flags
}

fn apply_publish_skillstation(
    repo_root: &Path,
    skill: &str,
    item_path: &str,
    engine_source: Option<&Path>,
    writes: &mut Writes,
) -> Result<Option<String>, String> {
    let stage = repo_root.join(SKILLSTATION_PUBLISH_STAGE);
    let staged = stage.join(skill);
    let mark = writes.count();
    writes.remove_tree(&staged);
    match engine_source {
        Some(source_root) => {
            if let Some(reason) = apply_sync_skill(source_root, &stage, skill, "claude", writes) {
                return Err(format!("could not stage the engine skill for the hub - {reason}"));
            }
        }
        None => {
            let source_dir = join_rel(repo_root, item_path);
            if !lstat_if_exists(&source_dir).is_some_and(|s| !s.is_symlink && s.is_dir) {
                return Err("rendered skill folder is absent - run the skill sync first".to_string());
            }
            writes.check(&staged, copy_tree(&source_dir, &staged));
        }
    }
    if writes.count() > mark {
        return Err("could not stage the skill for the hub - a staging write failed".to_string());
    }
    let run = hub_runner(&stage);

    let staged_text = staged.to_string_lossy().to_string();
    let mut commit_argv: Vec<String> =
        ["skill", "commit", staged_text.as_str(), "--yes", "--json"].map(String::from).to_vec();
    if super::skills::is_hub_served(skill) || engine_source.is_some() {
        commit_argv.extend(principle_routing_flags(&staged));
    }
    let commit_refs: Vec<&str> = commit_argv.iter().map(String::as_str).collect();
    let committed = run(&commit_refs).map_err(|reason| format!("skill commit - {reason}"))?;
    let hub_commit = skillstation_commit_hash(&committed);
    let activated = committed.get("activated").and_then(Value::as_bool) == Some(true);

    if !activated {
        let activate = run(&["skill", "activate", skill, "--json"])
            .map_err(|reason| format!("skill activate - {reason}"))?;
        if activate.get("activated").and_then(Value::as_bool) != Some(true) {
            let bind = activate
                .get("cli")
                .and_then(Value::as_str)
                .map(str::to_string)
                .ok_or_else(|| "skill activate - the CLI returned no confirm command".to_string())?;
            let argv: Vec<&str> = bind.split_whitespace().collect();
            let (program, rest) = argv
                .split_first()
                .ok_or_else(|| "skill activate - the confirm command was empty".to_string())?;
            if *program != "skillstation" {
                return Err(format!("skill activate - the confirm command runs {program}"));
            }
            let confirmed = run(rest).map_err(|reason| format!("skill confirm - {reason}"))?;
            if confirmed.get("activated").and_then(Value::as_bool) == Some(false) {
                return Err("skill confirm - the hub did not report the skill active".to_string());
            }
        }
    }
    writes.remove_tree(&staged);
    Ok(hub_commit)
}

pub fn apply_plan(engine: &Engine, repo_root: &Path, opts: &Options) -> ApplyOutcome {
    let completed = complete_writes(repo_root);
    let computed = compute_plan(engine, repo_root, opts);
    let mut outcome = apply_computed_plan(engine, repo_root, opts, computed);
    if let (ApplyOutcome::Ok(done), Err(why)) = (&mut outcome, completed) {
        done.failed.push(json!({"action": "copy_verify_skill", "path": ".bee/tmp", "error": why}));
    }
    outcome
}

pub fn apply_computed_plan(
    engine: &Engine,
    repo_root: &Path,
    opts: &Options,
    computed: ComputedPlan,
) -> ApplyOutcome {
    let ComputedPlan {
        mut plan,
        bee_version,
        rendered_block,
        rendered_gitignore_block,
        rendered_gitattributes_block,
        desired_managed,
        skill_sync,
        alias_skips,
        links,
        codex_hybrid,
        worktree_migration,
        retired: retired_scan,
        judged,
    } = computed;

    // 1. worktree-migration preflight — ALL-OR-NOTHING.
    if !worktree_migration.conflicts.is_empty() {
        return ApplyOutcome::Blocked(Box::new(ApplyBlocked {
            status: "blocked_worktree_migration_conflict".into(),
            reason: build_migration_conflict_reason(&worktree_migration.conflicts),
            versions: None,
            skills: None,
            host_items: None,
            stranded: Some(stranded_json(&worktree_migration.conflicts)),
            bee_version,
        }));
    }

    // 2. codex-hybrid write preflight (fail-closed).
    if codex_hybrid && !hw::repo_owns_hook_catalog(repo_root)
        && let Some((status, reason)) = hw::codex_hook_write_blocker(repo_root) {
            return ApplyOutcome::Blocked(Box::new(ApplyBlocked {
                status,
                reason,
                versions: None,
                skills: None,
                host_items: None,
                stranded: None,
                bee_version,
            }));
        }

    // 2b. hooks-merge validity preflight: a settings/hooks file that exists
    // but fails the merge shape check (malformed JSON, a non-object "hooks"
    // key, a non-array event value) refuses BEFORE any item touches disk —
    // never silently treated as absent and clobbered with a bare
    // {"hooks": …}. Checked for whichever of the two merge items compute_plan
    // actually queued.
    for item in &plan {
        let action = item["action"].as_str().unwrap_or("");
        let rel = item["path"].as_str().unwrap_or("");
        let result = match action {
            "merge_repo_hook_settings" => Some(hw::merge_repo_settings(&join_rel(repo_root, rel))),
            "merge_codex_hooks" => Some(hw::merge_codex_hooks(&join_rel(repo_root, rel))),
            "agy_belt" => Some(
                super::agy_belt::merge_file(&join_rel(repo_root, rel))
                    .map(|_| hw::Merged { text: String::new(), changed: true })
                    .map_err(|e| e.to_string()),
            ),
            _ => None,
        };
        if let Some(Err(reason)) = result {
            return ApplyOutcome::Blocked(Box::new(ApplyBlocked {
                status: "blocked_hooks_merge".into(),
                reason,
                versions: None,
                skills: None,
                host_items: None,
                stranded: None,
                bee_version,
            }));
        }
    }

    // 3. D3 preflight: blocked-first across targets.
    let mut forced_downgrade = false;
    if let Some(blocked) = skill_sync.blocked.clone() {
        if opts.force_downgrade && blocked.forceable {
            forced_downgrade = true;
            // computePlan withholds ALL targets' items while the stage is
            // blocked — restore every target's computed items for the force.
            for target in &skill_sync.targets {
                plan.extend(target.items.iter().cloned());
            }
            if let Some(lr) = &skill_sync.legacy_refresh {
                plan.extend(lr.items.iter().cloned());
            }
        } else {
            // Review P1-6 / D2: the refused response carries every target's
            // computed items so a human sees the blast radius BEFORE forcing.
            let host_items = if blocked.forceable {
                Some(
                    plan.iter()
                        .filter(|i| {
                            matches!(
                                i["action"].as_str(),
                                Some("copy_lib")
                                    | Some("copy_helper")
                                    | Some("copy_expertise")
                                    | Some("copy_prompt")
                                    | Some("copy_leader")
                                    | Some("copy_playbook")
                                    | Some("copy_binary")
                            )
                        })
                        .cloned()
                        .collect(),
                )
            } else {
                None
            };
            return ApplyOutcome::Blocked(Box::new(ApplyBlocked {
                status: blocked.status.clone(),
                reason: blocked.reason.clone(),
                versions: Some(blocked.versions.clone()),
                skills: Some(json!({
                    "source_root": skill_sync.source_root.to_string_lossy(),
                    "targets": skill_sync.targets.iter().map(|t| t.to_json()).collect::<Vec<_>>(),
                })),
                host_items,
                stranded: None,
                bee_version,
            }));
        }
    }

    let mut target_root_by_kind: Vec<(String, PathBuf)> =
        skill_sync.targets.iter().map(|t| (t.kind.clone(), t.target_root.clone())).collect();
    if let Some(lr) = &skill_sync.legacy_refresh {
        target_root_by_kind.push(("legacy-global".into(), lr.target_root.clone()));
    }
    let root_for = |kind: &str| -> Option<PathBuf> {
        target_root_by_kind.iter().find(|(k, _)| k == kind).map(|(_, p)| p.clone())
    };

    let mut applied: Vec<Value> = Vec::new();
    let mut skipped_skills: Vec<Value> = alias_skips;
    let mut failed_principle: Option<String> = None;
    let mut switch_skip_reported = false;
    let mut copy_writes = CopyWrites::default();
    let mut edited_copies: Vec<String> = Vec::new();
    let mut recorded_verify: Map<String, Value> = Map::new();
    let mut cleanup = retired::Cleanup::new(engine, repo_root);
    let mut retired_kept = retired_scan.kept.clone();
    let mut retired_files = 0;

    // BACKUP ONCE PER FILE PER RUN (4cac0774).
    //
    // `.claude/settings.json` now has two writers — the hooks merge and the
    // statusline entry — and each takes a `<file>.bak` before writing. A second
    // backup would copy the ALREADY-MODIFIED file over the pristine one, in
    // either order, and `scripts/install.sh` promises that `.bak` restores the
    // pre-bee state. Whichever writer reaches a file first takes its backup;
    // the rest find it taken.
    let mut backed_up: std::collections::HashSet<PathBuf> = plan
        .iter()
        .map(|item| join_rel(repo_root, item["path"].as_str().unwrap_or("")))
        .filter(|path| !exists(path))
        .collect();
    let backup_once = |path: &Path,
                       taken: &mut std::collections::HashSet<PathBuf>,
                       writes: &mut Writes| {
        if !exists(path) || taken.contains(path) {
            return true;
        }
        let mut bak = path.to_path_buf().into_os_string();
        bak.push(".bak");
        let copied = writes.copy(path, &PathBuf::from(bak));
        if copied {
            taken.insert(path.to_path_buf());
        }
        copied
    };
    let mut writes = Writes::default();

    // Compose the header BEFORE any mergeAgentsContent call (decision D4).
    let propose_header = plan.iter().any(|i| i["action"] == "propose_agents_header");
    let header_text = if propose_header { compose_agents_header(repo_root) } else { String::new() };
    let mut header_applied = false;

    for item in &plan {
        let action = item["action"].as_str().unwrap_or("");
        let rel = item["path"].as_str().unwrap_or("");
        let target = join_rel(repo_root, rel);
        if item["after_publish"] == true
            && let Some(id) = &failed_principle {
                if !switch_skip_reported {
                    switch_skip_reported = true;
                    skipped_skills.push(json!({
                        "target": "skillstation-principles",
                        "reason": format!("{id} did not publish - local principles and config kept")
                    }));
                }
                continue;
            }
        writes.begin(action, &item["skill"], &item["target"]);
        let mark = writes.count();
        match action {
            "create_agents_block" | "append_agents_block" | "update_agents_block" => {
                let merged = merge_agents_content(
                    &format!("{header_text}{}", read_text_if_exists(&target)),
                    &rendered_block,
                );
                header_applied = writes.write(&target, merged.text.as_bytes()) && propose_header;
            }
            "propose_agents_header" => {
                if header_applied {
                    applied.push(item.clone());
                    continue;
                }
                let merged = merge_agents_content(
                    &format!("{header_text}{}", read_text_if_exists(&target)),
                    &rendered_block,
                );
                header_applied = writes.write(&target, merged.text.as_bytes());
            }
            "create_gitignore_block" | "append_gitignore_block" | "update_gitignore_block" => {
                let merged =
                    merge_gitignore_content(&read_text_if_exists(&target), &rendered_gitignore_block);
                writes.write(&target, merged.text.as_bytes());
            }
            "create_gitattributes_block"
            | "append_gitattributes_block"
            | "update_gitattributes_block" => {
                let merged = merge_gitignore_content(
                    &read_text_if_exists(&target),
                    &rendered_gitattributes_block,
                );
                writes.write(&target, merged.text.as_bytes());
            }
            "create_runtime_file" => {
                if !exists(&target) {
                    let content = if rel.ends_with("team.json") {
                        T::seed_files(repo_root)
                            .1
                            .map(|team| format!("{}\n", jsjson::stringify_pretty(&team)))
                            .unwrap_or_default()
                    } else if rel.ends_with("state.json") {
                        format!("{}\n", jsjson::stringify_pretty(&T::default_state()))
                    } else if rel.ends_with("config.json") {
                        format!("{}\n", jsjson::stringify_pretty(&T::seed_files(repo_root).0))
                    } else if rel.ends_with("reservations.json") {
                        format!("{}\n", jsjson::stringify_pretty(&T::default_reservations()))
                    } else if rel.ends_with("config-sample.json") {
                        T::CONFIG_SAMPLE_JSON.to_string()
                    } else {
                        String::new()
                    };
                    if !content.is_empty() || !rel.ends_with("team.json") {
                        writes.write(&target, content.as_bytes());
                    }
                }
            }
            "add_pi_team" => {
                add_pi_team(&target, item["table"].as_str().unwrap_or("team"), &mut writes);
            }
            "add_design_role" => {
                add_design_role(
                    &target,
                    item["table"].as_str().unwrap_or("team"),
                    item["runtimes"].as_array().map(Vec::as_slice).unwrap_or_default(),
                    &mut writes,
                );
            }
            "renew_role_descriptions" => {
                let table = item["table"].as_str().unwrap_or("team");
                edit_config(&target, &mut writes, |config| {
                    if let Some(roster) = config.get_mut(table).and_then(Value::as_object_mut) {
                        T::renew_role_descriptions(roster);
                    }
                });
            }
            "set_principles_hub" => {
                set_principles_hub(&target, &mut writes);
            }
            "set_design_packs" => {
                set_design_packs(&target, &item["packs"], &mut writes);
            }
            "create_dir" => {
                writes.mkdir(&target);
            }
            "copy_helper" => {
                let name = posix_basename(rel);
                writes.write(
                    &target,
                    read_text_if_exists(&engine.templates_dir.join(name)).as_bytes(),
                );
            }
            "remove_helper" => {
                // Never a generic rm. Two admissible sources now (see plan.rs
                // 3a/3b): a NAMED retired shim, or a helper the ledger records
                // that the source no longer ships. Both are flat `.mjs` files
                // directly under `.bee/bin/`.
                //
                // The `.mjs` suffix is load-bearing, not decoration:
                // `.bee/bin/` also holds `bee.exe`/`bee`, the actual binary
                // this process is running from. A ledger key that somehow named
                // it must NEVER reach `remove_file` — bee would delete itself,
                // on every host, during a routine onboard.
                if remove_helper_admissible(rel) {
                    writes.remove_file(&target);
                }
            }
            "copy_lib" => {
                let name = posix_basename(rel);
                writes.write(
                    &target,
                    read_text_if_exists(&engine.templates_lib_dir.join(name)).as_bytes(),
                );
            }
            "remove_lib" => {
                if posix_dirname(rel) == ".bee/bin/lib" {
                    writes.remove_file(&target);
                }
            }
            "copy_expertise" => {
                // The name is the path RELATIVE to .bee/expertise — not the
                // basename: a pattern file is vendored as
                // "tests/patterns/<file>.md", and a basename would both read
                // the wrong source and flatten the tree.
                let name = rel.strip_prefix(".bee/expertise/").unwrap_or(rel);
                writes.write(
                    &target,
                    read_text_if_exists(&join_rel(&engine.expertise_dir, name)).as_bytes(),
                );
            }
            "remove_expertise" => {
                // Prefix-based containment: a vendored guide may sit in a
                // `<topic>/patterns/` subdirectory, and an exact-dirname
                // check would silently decline to clean those.
                if format!("{rel}/").starts_with(".bee/expertise/") && !rel.contains("..") {
                    writes.remove_file(&target);
                }
            }
            "copy_prompt" => {
                let name = posix_basename(rel);
                writes.write(
                    &target,
                    read_text_if_exists(&engine.templates_prompts_dir.join(name)).as_bytes(),
                );
            }
            "copy_binary" => {
                let current_exe = opts.current_exe.clone().or_else(|| std::env::current_exe().ok());
                if let Some(src) = current_exe {
                    let canon_src = src.canonicalize().ok();
                    let canon_tgt = target.canonicalize().ok();
                    let same_file = canon_src.is_some() && canon_src == canon_tgt;
                    let is_symlink = target
                        .symlink_metadata()
                        .map(|m| m.file_type().is_symlink())
                        .unwrap_or(false);
                    let symlink_to_other_checkout = is_symlink
                        && (canon_tgt.as_ref().map(|c| !c.starts_with(repo_root)).unwrap_or(false)
                            || target.read_link().map(|d| d.is_absolute() && !d.starts_with(repo_root)).unwrap_or(false));
                    if !same_file && !symlink_to_other_checkout && src.is_file() {
                        writes.check(&target, copy_binary_atomic(&src, &target));
                    }
                }
            }
            "copy_leader" => {
                writes.write(
                    &target,
                    read_text_if_exists(&engine.leader_template).as_bytes(),
                );
            }
            "copy_playbook" => {
                let name = posix_basename(rel);
                writes.write(
                    &target,
                    read_text_if_exists(&engine.playbooks_dir.join(name)).as_bytes(),
                );
            }
            "remove_playbook" => {
                if posix_dirname(rel) == ".bee/playbooks" {
                    writes.remove_file(&target);
                }
            }
            "remove_prompt" => {
                if posix_dirname(rel) == ".bee/bin/prompts" {
                    writes.remove_file(&target);
                }
            }
            // R6 cutover: the mirror of copy_repo_hook. Containment is the
            // same shape remove_lib uses — an exact dirname match, so a
            // crafted `path` can never reach outside the vendored hook dir.
            "remove_repo_hook" => {
                if posix_dirname(rel) == ".bee/bin/hooks" {
                    writes.remove_file(&target);
                }
            }
            "copy_repo_hook" => {
                let name = posix_basename(rel);
                writes.write(
                    &target,
                    read_text_if_exists(&engine.plugin_hooks_dir.join(name)).as_bytes(),
                );
            }
            "copy_pi_extension" => {
                let rel_path = rel.strip_prefix(".pi/extensions/").unwrap_or(rel);
                writes.write(
                    &target,
                    read_text_if_exists(&join_rel(&engine.pi_extension_dir, rel_path)).as_bytes(),
                );
            }
            "remove_pi_extension" => {
                if !remove_pi_extension_admissible(rel) {
                    eprintln!("refusing to remove {rel}: outside Pi extension scope");
                    continue;
                }
                writes.remove_file(&target);
            }
            "agy_belt" => {
                if let Ok(Some(next)) = super::agy_belt::merge_file(&target) {
                    let backup = target.with_file_name("hooks.json.bee-backup");
                    if !exists(&target) || exists(&backup) || writes.copy(&target, &backup) {
                        writes.write(&target, next.as_bytes());
                    }
                }
            }
            "copy_statusline" => {
                let name = posix_basename(rel);
                writes.write(
                    &target,
                    read_text_if_exists(&engine.templates_statusline_dir.join(name)).as_bytes(),
                );
            }
            "create_stub" => {
                writes.write(&target, T::CRITICAL_PATTERNS_STUB.as_bytes());
            }
            "create_specs_stub" => {
                // create-only: scribing owns these files.
                if !exists(&target) {
                    let body = if rel.ends_with("reading-map.md") {
                        T::READING_MAP_STUB
                    } else {
                        T::SYSTEM_OVERVIEW_STUB
                    };
                    writes.write(&target, body.as_bytes());
                }
            }
            "create_claude_md" => {
                writes.write(&target, T::claude_md_template().as_bytes());
            }
            "append_claude_md_import" => {
                let existing = read_text_if_exists(&target);
                let separator = if existing.ends_with('\n') { "\n" } else { "\n\n" };
                let mut next = format!("{existing}{separator}{}", T::CLAUDE_MD_IMPORT_SECTION);
                if !super::merge::claude_md_has_dispatch_section(&existing) {
                    next.push('\n');
                    next.push_str(T::CLAUDE_MD_DISPATCH_SECTION);
                }
                writes.write(&target, next.as_bytes());
            }
            "append_claude_md_dispatch" => {
                let existing = read_text_if_exists(&target);
                let separator = if existing.ends_with('\n') { "\n" } else { "\n\n" };
                writes.write(
                    &target,
                    format!("{existing}{separator}{}", T::CLAUDE_MD_DISPATCH_SECTION).as_bytes(),
                );
            }
            "merge_repo_hook_settings" => {
                // The 2b preflight already refused on an Err before the loop
                // started; this Ok-only branch is a defensive fallback for a
                // plan-to-apply race, not the primary refusal path.
                if let Ok(merged) = hw::merge_repo_settings(&target)
                    && backup_once(&target, &mut backed_up, &mut writes)
                {
                    writes.write(&target, merged.text.as_bytes());
                }
            }
            "merge_statusline_settings" => {
                // Add-only, and no Err path by design: a settings file that does
                // not parse is left alone rather than refused, so a broken host
                // file never turns a default into a blocked install. Re-check
                // the condition here for the plan-to-apply race, the same way
                // `ensure_codex_statusline` below does.
                if hw::statusline_settings_absent(repo_root) {
                    let merged = hw::merge_statusline_settings(&target);
                    if merged.changed && backup_once(&target, &mut backed_up, &mut writes) {
                        writes.write(&target, merged.text.as_bytes());
                    }
                }
            }
            "merge_claude_settings" => {
                if hw::claude_settings_missing(repo_root, opts.claude_settings) {
                    let merged = hw::merge_claude_settings(&target, opts.claude_settings);
                    if merged.changed && backup_once(&target, &mut backed_up, &mut writes) {
                        writes.write(&target, merged.text.as_bytes());
                    }
                }
            }
            "merge_codex_hooks" => {
                if let Ok(merged) = hw::merge_codex_hooks(&target)
                    && backup_once(&target, &mut backed_up, &mut writes)
                {
                    writes.write(&target, merged.text.as_bytes());
                }
            }
            "ensure_codex_statusline" => {
                // Machine-level target: NEVER the repoRoot-joined path above.
                let config_path = hw::codex_user_config_path();
                if !hw::codex_statusline_missing() {
                    applied.push(item.clone());
                    continue; // plan-to-apply race: someone added it meanwhile
                }
                let text = read_text_if_exists(&config_path);
                let mut bak = config_path.clone().into_os_string();
                bak.push(".bak");
                if !exists(&config_path) || writes.copy(&config_path, &PathBuf::from(bak)) {
                    writes.write(&config_path, hw::codex_statusline_next_text(&text).as_bytes());
                }
            }
            "sync_agent_file" => {
                let agent = item["agent"].as_str().unwrap_or("");
                // agent-model-unpin D1: no model resolve — the file carries
                // no pin; the dispatch payload's model param is the authority.
                if let Some(rendered) = super::agents::render_claude_agent_file(
                    engine,
                    agent,
                    crate::verbs::skillstation_group::principles_on_hub(repo_root),
                ) {
                    writes.write(&target, rendered.as_bytes());
                }
            }
            "remove_agent_file" => {
                writes.remove_file(&target);
            }
            "write_onboarding" => {
                // handled after the loop so managed versions reflect the
                // final state
            }
            "write_skill_stamp" => continue,
            "migrate_worktree_records" => {
                apply_worktree_migration(&worktree_migration, &mut writes);
            }
            "sync_skill" => {
                let kind = item["target"].as_str().unwrap_or("");
                let skill = item["skill"].as_str().unwrap_or("");
                let Some(root) = root_for(kind) else {
                    applied.push(item.clone());
                    continue;
                };
                let source = Path::new(item["source"].as_str().unwrap_or(""));
                if let Some(reason) = apply_sync_skill(source, &root, skill, runtime_for_target_kind(kind), &mut writes) {
                    skipped_skills.push(json!({"skill": skill, "target": kind, "reason": reason}));
                    continue; // skipped loudly, not applied
                }
            }
            "refresh_legacy_global_skill" => {
                let kind = item["target"].as_str().unwrap_or("");
                let skill = item["skill"].as_str().unwrap_or("");
                let Some(root) = root_for(kind) else {
                    applied.push(item.clone());
                    continue;
                };
                // Honor "already exists" at apply time too (plan-to-apply
                // race): never create a copy that vanished.
                let st = super::util::lstat_if_exists(&root.join(skill));
                if !st.is_some_and(|s| !s.is_symlink && s.is_dir) {
                    skipped_skills.push(json!({
                        "skill": skill, "target": kind,
                        "reason": "legacy global skill is absent or not a plain directory - skipped, never created"
                    }));
                    continue;
                }
                let source = Path::new(item["source"].as_str().unwrap_or(""));
                if let Some(reason) = apply_sync_skill(source, &root, skill, runtime_for_target_kind(kind), &mut writes) {
                    skipped_skills.push(json!({"skill": skill, "target": kind, "reason": reason}));
                    continue;
                }
            }
            "publish_skillstation" => {
                let skill = item["skill"].as_str().unwrap_or("");
                let engine_source = item["source"].as_str().map(Path::new);
                match apply_publish_skillstation(repo_root, skill, rel, engine_source, &mut writes) {
                    Err(reason) => {
                        if (super::skills::is_hub_served(skill) || engine_source.is_some())
                            && failed_principle.is_none()
                        {
                            failed_principle = Some(skill.to_string());
                        }
                        skipped_skills.push(json!({
                            "skill": skill, "target": "skillstation", "reason": reason
                        }));
                        continue;
                    }
                    Ok(hub_commit) => {
                        let mut landed = item.clone();
                        if let (Some(hash), Some(obj)) =
                            (hub_commit, landed.as_object_mut())
                        {
                            obj.insert("hub_commit".into(), json!(hash));
                        }
                        if writes.count() == mark {
                            applied.push(landed);
                        }
                        continue;
                    }
                }
            }
            "remove_skill" => {
                let kind = item["target"].as_str().unwrap_or("");
                let skill = item["skill"].as_str().unwrap_or("");
                let Some(root) = root_for(kind) else {
                    applied.push(item.clone());
                    continue;
                };
                if let Some(reason) = apply_remove_skill(&root, skill, &mut writes) {
                    skipped_skills.push(json!({"skill": skill, "target": kind, "reason": reason}));
                    continue;
                }
            }
            // verification-ships-to-hosts D3. Deliberately NOT part of the
            // three arms above: it shares no writer, no source root and no
            // deletion domain with them. `item.path` is already the target
            // skill directory, repo-relative, so `target` is the directory to
            // render into.
            "copy_verify_skill" | "record_verify_skill" => {
                let kind = item["target"].as_str().unwrap_or("");
                let skill = item["skill"].as_str().unwrap_or("");
                match apply_copy_verify_skill(
                    repo_root,
                    skill,
                    rel,
                    runtime_for_target_kind(kind),
                    judged.get(rel),
                    &|_, _| true,
                    &mut writes,
                    &mut copy_writes,
                ) {
                    Err(reason) => {
                        skipped_skills.push(json!({"skill": skill, "target": kind, "reason": reason}));
                        continue;
                    }
                    Ok(_) if writes.count() > mark => {}
                    Ok(copied) => {
                        recorded_verify.insert(rel.to_string(), Value::Object(copied.hashes));
                        if let Some(file) = copied.edited {
                            edited_copies.push(rel.to_string());
                            skipped_skills.push(edit_row(rel, skill, kind, &file));
                            continue;
                        }
                    }
                }
            }
            "skillstation_alias" => {
                let skill = item["skill"].as_str().unwrap_or("");
                let current = read_text_if_exists(&target);
                let foreign = lstat_if_exists(&target).is_some()
                    && !carries_alias_marker(&current, skill);
                if foreign {
                    skipped_skills.push(json!({
                        "skill": skill, "target": "skillstation-alias",
                        "reason": format!("{rel} is not a skillstation alias - left unchanged")
                    }));
                    continue;
                }
                let content = item["content"].as_str().unwrap_or("");
                if let Some(dir) = target.parent()
                    && lstat_if_exists(&target).is_some()
                    && !links.unchanged(dir, skill, Some(content))
                {
                    let kind = if RELATED_SKILLS.iter().any(|r| r.id == skill) {
                        "skillstation-alias"
                    } else {
                        "repo-claude"
                    };
                    skipped_skills.push(kept_link_row(dir, skill, kind));
                    continue;
                }
                if writes.write(&target, content.as_bytes())
                    && skill_sync.targets.is_empty()
                    && let Err(e) = record_link(repo_root, skill, content)
                {
                    skipped_skills.push(json!({
                        "skill": skill, "target": "skillstation-alias",
                        "reason": format!("{rel} was written but its sidecar row was not - {e}")
                    }));
                }
            }
            "skillstation_add" => {
                let skill = item["skill"].as_str().unwrap_or("");
                let repo = item["repo"].as_str().unwrap_or("");
                let source_path = item["source_path"].as_str().unwrap_or("");
                let run = hub_runner(repo_root);
                let added = run(&[
                    "skill", "add", repo, "--path", source_path, "--id", skill, "--yes", "--json",
                ]);
                if let Err(reason) = added {
                    skipped_skills.push(json!({
                        "skill": skill, "target": "skillstation",
                        "reason": format!("skill add - {reason}")
                    }));
                    continue;
                }
            }
            retired::ACTION => match cleanup.remove(rel, &mut writes) {
                retired::Removal::Done(files) => retired_files += files,
                retired::Removal::Kept(keep) => {
                    retired_kept.push((keep, rel.to_string()));
                    continue;
                }
                retired::Removal::Nothing => continue,
            },
            "seed_feature_map" => continue,
            "blocked_symlink" | "blocked_alias" | "blocked_verify_skill" => {
                skipped_skills.push(json!({
                    "skill": item["skill"], "target": item["target"], "reason": item["reason"]
                }));
                continue;
            }
            _ => {}
        }
        if writes.count() == mark {
            applied.push(item.clone());
        }
    }

    // D9/D7 provenance stamps.
    let effective: Vec<Value> = plan
        .iter()
        .filter(|i| failed_principle.is_none() || i["after_publish"] != true)
        .cloned()
        .collect();
    for stamp in
        wanted_skill_stamps(repo_root, &skill_sync, &bee_version, &effective, &links, !opts.sync_skills)
    {
        let hive_skipped = skipped_skills.iter().any(|s| {
            s["target"].as_str() == Some(stamp.kind.as_str()) && s["skill"].as_str() == Some("bee-hive")
        });
        let hive_kept = skill_sync
            .targets
            .iter()
            .any(|t| t.kind == stamp.kind && t.kept.iter().any(|k| k["skill"] == "bee-hive"));
        if (hive_skipped && !hive_kept) || writes.failed_under(&stamp.root) || stamp.is_current() {
            continue;
        }
        writes.begin("write_skill_stamp", &Value::Null, &json!(stamp.kind));
        if writes.write(&stamp.path, stamp.content.as_bytes()) {
            applied.push(stamp.item(repo_root));
        }
    }

    let onboarding_path = repo_root.join(".bee").join("onboarding.json");
    let previous = read_json_if_exists(&onboarding_path).unwrap_or(json!({}));
    let mut managed = desired_managed.as_object().cloned().unwrap_or_default();
    let prior_verify = previous
        .get("managed")
        .and_then(|m| m.get("verify_skills"))
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let mut verify_skills = prior_verify;
    let copies: Vec<String> = recorded_verify.keys().filter(|rel| !edited_copies.contains(rel)).cloned().collect();
    for (rel, hashes) in recorded_verify {
        verify_skills.insert(rel, hashes);
    }
    retired::drop_gone_rows(repo_root, &mut verify_skills);
    if !verify_skills.is_empty() {
        managed.insert("verify_skills".into(), Value::Object(verify_skills));
    }
    // Advisor R6 / point 6: a --plugin-source apply lets a prior
    // --repo-hooks record LAPSE rather than silently carrying it forward.
    if !opts.repo_hooks && !opts.plugin_source
        && let Some(prev) = previous.get("managed").and_then(|m| m.get("repo_hooks"))
            && is_truthy(prev) {
                managed.insert("repo_hooks".into(), prev.clone());
            }
    let mut payload = Map::new();
    payload.insert("schema_version".into(), json!(T::ONBOARDING_SCHEMA_VERSION));
    payload.insert(
        "bee_version".into(),
        bee_version.as_ref().map(|v| json!(v)).unwrap_or(Value::Null),
    );
    payload.insert("managed".into(), Value::Object(managed));
    payload.insert(
        "agents_sync".into(),
        compute_agents_sync_record(
            engine,
            repo_root,
            &bee_version.as_ref().map(|v| json!(v)).unwrap_or(Value::Null),
        ),
    );
    // host-packaging-gaps D2: once offered — added to an existing config, or
    // written into a fresh one — the Pi table is never offered again.
    for (key, action) in [
        (T::PI_TEAM_OFFERED_KEY, "add_pi_team"),
        (T::DESIGN_ROLE_OFFERED_KEY, "add_design_role"),
    ] {
        let offered = previous.get(key) == Some(&Value::Bool(true))
            || applied.iter().any(|i| {
                i["action"] == action
                    || (i["action"] == "create_runtime_file" && i["path"] == ".bee/config.json")
            });
        if offered {
            payload.insert(key.into(), json!(true));
        }
    }
    let created_at = match previous.get("created_at") {
        Some(v) if is_truthy(v) => v.clone(),
        _ => json!(utc_now()),
    };
    payload.insert("created_at".into(), created_at);
    payload.insert("updated_at".into(), previous.get("updated_at").cloned().unwrap_or(Value::Null));
    let mut onboarding_payload = Value::Object(payload);
    let settled = onboarding_payload == previous;
    if !settled {
        onboarding_payload["updated_at"] = json!(utc_now());
    }
    if !settled && writes.failed.is_empty() {
        writes.begin("write_onboarding", &Value::Null, &Value::Null);
        let written = writes.write(
            &onboarding_path,
            format!("{}\n", jsjson::stringify_pretty(&onboarding_payload)).as_bytes(),
        );
        if written && !applied.iter().any(|i| i["action"] == "write_onboarding") {
            applied.push(json!({"action": "write_onboarding", "path": ".bee/onboarding.json"}));
        }
    }
    if writes.failed.is_empty() {
        writes.check(&onboarding_path, journal::settle(repo_root, &copies));
    } else {
        applied.retain(|i| i["action"] != "write_onboarding");
    }
    let mut render_failed = Vec::new();
    if writes.failed.is_empty()
        && let Some(item) = plan.iter().find(|i| i["action"] == "seed_feature_map")
    {
        writes.begin("seed_feature_map", &Value::Null, &Value::Null);
        match crate::verbs::verify::seed_for(repo_root, true) {
            Err(why) => {
                let at = join_rel(repo_root, item["path"].as_str().unwrap_or(""));
                writes.check::<()>(&at, Err(std::io::Error::other(why)));
            }
            Ok(_) => {
                let rendered = super::render_verify(repo_root, None, &|_, _| true);
                for row in rendered.skipped {
                    if !skipped_skills.contains(&row) {
                        skipped_skills.push(row);
                    }
                }
                render_failed = rendered.failed;
                onboarding_payload = read_json_if_exists(&onboarding_path).unwrap_or(onboarding_payload);
                applied.push(item.clone());
            }
        }
    }
    skipped_skills.extend(limit_rows(&copy_writes.limits));
    skipped_skills.extend(writes.home_skips(repo_root));
    skipped_skills.retain(|row| row["target"] != retired::TARGET);
    skipped_skills.extend(retired::rows(&retired_kept));
    let retired_notice = retired_scan.notice(repo_root, retired_files, true);

    ApplyOutcome::Ok(Box::new(ApplyOk {
        applied,
        failed: writes.failed_rows(repo_root).into_iter().chain(render_failed).collect(),
        onboarding: onboarding_payload,
        bee_version,
        forced_downgrade,
        forced_versions: skill_sync.blocked.as_ref().map(|b| b.versions.clone()),
        skills: json!({
            "source_root": skill_sync.source_root.to_string_lossy(),
            "targets": skill_sync.targets.iter().map(|t| t.to_json()).collect::<Vec<_>>(),
            "skipped": skipped_skills,
        }),
        retired_notice,
    }))
}

/// host-packaging-gaps D2: add the default Pi table (derived from
/// `default_config()`) under `table`, and `herding.agents.pi`, each only when
/// absent — no existing key is changed, reordered or removed. The file keeps
/// its indent unit and line ending. Unparseable or non-object: left alone.
fn add_pi_team(target: &Path, table: &str, writes: &mut Writes) {
    edit_config(target, writes, |config| {
        let defaults = T::default_config();
        let Some(roster) = config.get_mut(table).and_then(Value::as_object_mut) else {
            return;
        };
        roster.entry("pi").or_insert_with(|| defaults["team"]["pi"].clone());
        if let Some(herding) = config.entry("herding").or_insert_with(|| json!({})).as_object_mut()
            && let Some(agents) = herding.entry("agents").or_insert_with(|| json!({})).as_object_mut() {
                agents.entry("pi").or_insert_with(|| defaults["herding"]["agents"]["pi"].clone());
            }
    });
}

fn add_design_role(target: &Path, table: &str, runtimes: &[Value], writes: &mut Writes) {
    edit_config(target, writes, |config| {
        let defaults = T::default_config();
        let Some(roster) = config.get_mut(table).and_then(Value::as_object_mut) else {
            return;
        };
        for runtime in runtimes.iter().filter_map(Value::as_str) {
            if let Some(roles) = roster.get_mut(runtime).and_then(Value::as_object_mut) {
                roles.entry("design").or_insert_with(|| defaults["team"][runtime]["design"].clone());
            }
        }
    });
}

fn set_principles_hub(target: &Path, writes: &mut Writes) {
    edit_config(target, writes, |config| {
        if let Some(hub) = config.entry("skillstation").or_insert_with(|| json!({})).as_object_mut() {
            hub.insert("principles".into(), json!("hub"));
        }
    });
}

fn set_design_packs(target: &Path, packs: &Value, writes: &mut Writes) {
    edit_config(target, writes, |config| {
        if let Some(design) = config.entry("design").or_insert_with(|| json!({})).as_object_mut() {
            design.insert("packs".into(), packs.clone());
        }
    });
}

fn edit_config(
    target: &Path,
    writes: &mut Writes,
    edit: impl FnOnce(&mut Map<String, Value>),
) {
    let text = read_text_if_exists(target);
    let Ok(Value::Object(mut config)) = serde_json::from_str::<Value>(&text) else {
        return;
    };
    let before = config.clone();
    edit(&mut config);
    if config == before {
        return;
    }
    let mut out = jsjson::stringify_pretty(&Value::Object(config));
    // JSON strings hold no raw newline, so re-indenting line by line is safe.
    let indent = text
        .lines()
        .map(|l| &l[..l.len() - l.trim_start().len()])
        .find(|ws| !ws.is_empty())
        .unwrap_or("  ");
    if indent != "  " {
        out = out
            .lines()
            .map(|l| {
                let body = l.trim_start_matches(' ');
                format!("{}{body}", indent.repeat((l.len() - body.len()) / 2))
            })
            .collect::<Vec<_>>()
            .join("\n");
    }
    out.push('\n');
    if text.contains("\r\n") {
        out = out.replace('\n', "\r\n");
    }
    writes.write(target, out.as_bytes());
}

fn copy_binary_atomic(src: &Path, target: &Path) -> std::io::Result<()> {
    if let Some(dir) = target.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut tmp = target.as_os_str().to_os_string();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    std::fs::copy(src, &tmp)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(src).map_or(0o755, |meta| meta.permissions().mode() | 0o111);
        if let Err(error) = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(mode)) {
            let _ = std::fs::remove_file(&tmp);
            return Err(error);
        }
    }
    let res = std::fs::rename(&tmp, target);
    if res.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    res
}

fn is_truthy(v: &Value) -> bool {
    match v {
        Value::Null | Value::Bool(false) => false,
        Value::String(s) => !s.is_empty(),
        Value::Number(n) => n.as_f64() != Some(0.0),
        _ => true,
    }
}
