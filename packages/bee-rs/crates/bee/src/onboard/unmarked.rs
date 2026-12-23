use super::render::{
    render_skill_bytes, runtime_for_target_kind, skill_digest, walk_skill_tree, Walk,
};
use super::skills::{SkillTarget, TargetBlocked};
use super::source::{read_host_version_strict, read_manifest_version_strict, Engine};
use super::templates::{RENDER_SIDECAR, REPO_SKILL_TARGETS, SKILLS_VERSION_STAMP};
use super::util::{lstat_if_exists, read_json_if_exists, read_text_if_exists, sha256_bytes};
use crate::verbs::skillstation_group::carries_alias_marker;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Command, Stdio};

const SKILL_TREES: [&str; 2] = ["skills", "packages/bee/design"];

type TagSkills = HashMap<String, Vec<(String, Vec<u8>)>>;

pub(super) fn protect(engine: &Engine, repo_root: &Path, targets: &mut [SkillTarget]) {
    let host = read_host_version_strict(repo_root).value().map(str::to_string);
    let mut tags: HashMap<String, Option<TagSkills>> = HashMap::new();
    for target in targets.iter_mut() {
        let repo_root_target = REPO_SKILL_TARGETS.iter().any(|(kind, _)| *kind == target.kind);
        if !repo_root_target && target.unmarked.is_none() {
            continue;
        }
        let doubted: Vec<&Value> = target
            .items
            .iter()
            .filter(|item| {
                matches!(item["action"].as_str(), Some("sync_skill" | "remove_skill"))
                    && lstat_if_exists(&target.target_root.join(skill_of(item))).is_some()
            })
            .collect();
        if doubted.is_empty() {
            continue;
        }
        let runtime = runtime_for_target_kind(&target.kind);
        let sidecar = sidecar_digests(&target.target_root, runtime);
        let stamp = target.target_root.join(SKILLS_VERSION_STAMP);
        let marked = lstat_if_exists(&stamp).is_some();
        let version = if marked {
            read_manifest_version_strict(&stamp).value().map(str::to_string)
        } else {
            target
                .versions
                .as_ref()
                .and_then(|v| v["installed_skills"].as_str())
                .map(str::to_string)
                .or_else(|| host.clone())
        };
        let shown = version.as_deref().unwrap_or("unknown");
        if target.unmarked.is_some() && sidecar.is_none()
            && cached_tag(&mut tags, engine, version.as_deref()).is_none() {
            target.items.clear();
            target.blocked = Some(TargetBlocked {
                status: "blocked_downgrade".into(),
                reason: format!(
                    "{} is missing, there is no usable {RENDER_SIDECAR} beside it and the engine has no readable tag v{shown}, so no installed skill can be proven unchanged - refusing (never forceable). FIX: run the upgrade from a bee git checkout that has tag v{shown}.",
                    stamp.display()
                ),
                forceable: false,
            });
            continue;
        }
        let mut kept = Vec::new();
        let mut kept_names: Vec<String> = Vec::new();
        for item in doubted {
            let skill = skill_of(item);
            let dir = target.target_root.join(skill);
            let source = item["source"].as_str().map(|root| Path::new(root).join(skill));
            if proven_without_tag(&dir, skill, sidecar.as_ref())
                || proven_by_tag(
                    &dir,
                    skill,
                    runtime,
                    source.as_deref(),
                    cached_tag(&mut tags, engine, version.as_deref()),
                )
            {
                continue;
            }
            let missing = if marked { "" } else { " while the version marker is missing" };
            kept_names.push(skill.to_string());
            kept.push(json!({
                "skill": skill,
                "target": target.kind,
                "reason": format!(
                    "{} differs from bee {shown}{missing} - it stays untouched; delete the folder and run the upgrade again to take the bee copy",
                    dir.display()
                ),
            }));
        }
        target.items.retain(|item| {
            !matches!(item["action"].as_str(), Some("sync_skill" | "remove_skill"))
                || !kept_names.iter().any(|name| name == skill_of(item))
        });
        target.kept = kept;
    }
}

fn cached_tag<'a>(
    tags: &'a mut HashMap<String, Option<TagSkills>>,
    engine: &Engine,
    version: Option<&str>,
) -> Option<&'a TagSkills> {
    let version = version?;
    tags.entry(version.to_string())
        .or_insert_with(|| read_tag_skills(&engine.plugin_root, version))
        .as_ref()
}

fn skill_of(item: &Value) -> &str {
    item["skill"].as_str().unwrap_or("")
}

fn lf(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    for (i, byte) in bytes.iter().enumerate() {
        if *byte != b'\r' || bytes.get(i + 1) != Some(&b'\n') {
            out.push(*byte);
        }
    }
    out
}

fn proven_without_tag(dir: &Path, skill: &str, sidecar: Option<&HashMap<String, String>>) -> bool {
    if carries_alias_marker(&read_text_if_exists(&dir.join("SKILL.md")), skill) {
        return true;
    }
    let Some(row) = sidecar.and_then(|s| s.get(skill)) else { return false };
    let as_lf = |raw: &[u8]| lf(raw);
    [walk_skill_tree(dir, None), walk_skill_tree(dir, Some(&as_lf))]
        .iter()
        .any(|walk| walk.blocked.is_none() && skill_digest(&walk.files) == *row)
}

fn proven_by_tag(
    dir: &Path,
    skill: &str,
    runtime: &str,
    source: Option<&Path>,
    tag: Option<&TagSkills>,
) -> bool {
    let Some(tag) = tag else { return false };
    let as_lf = |raw: &[u8]| lf(raw);
    let installed = walk_skill_tree(dir, Some(&as_lf));
    if installed.blocked.is_some() {
        return false;
    }
    let released = tag.get(skill).map(|files| Walk {
        files: files
            .iter()
            .map(|(rel, raw)| (rel.clone(), sha256_bytes(&lf(&render_skill_bytes(raw, runtime)))))
            .collect(),
        ..Walk::default()
    });
    if released.as_ref().is_some_and(|r| skill_digest(&r.files) == skill_digest(&installed.files)) {
        return true;
    }
    let Some(source) = source else { return false };
    let rendered = |raw: &[u8]| lf(&render_skill_bytes(raw, runtime));
    let incoming = walk_skill_tree(source, Some(&rendered));
    let released = released.unwrap_or_default();
    incoming.blocked.is_none()
        && installed.files.iter().all(|(rel, hash)| {
            [&released, &incoming].iter().any(|side| side.file_hash(rel) == Some(hash.as_str()))
        })
        && released.files.iter().all(|(rel, _)| !incoming.has_file(rel) || installed.has_file(rel))
}

fn sidecar_digests(target_root: &Path, runtime: &str) -> Option<HashMap<String, String>> {
    let sidecar = read_json_if_exists(&target_root.join(RENDER_SIDECAR))?;
    if sidecar["schema"] != "bee-render/2" || sidecar["target_runtime"] != runtime {
        return None;
    }
    let rows = sidecar.get("skills").and_then(Value::as_array)?;
    Some(
        rows.iter()
            .filter_map(|r| Some((r["name"].as_str()?.into(), r["sha256"].as_str()?.into())))
            .collect(),
    )
}

fn git(root: &Path) -> Command {
    let mut command = Command::new("git");
    command
        .current_dir(root)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env("GIT_NO_LAZY_FETCH", "1")
        .stderr(Stdio::null());
    command
}

fn read_tag_skills(plugin_root: &Path, version: &str) -> Option<TagSkills> {
    let listing = git(plugin_root)
        .args(["ls-tree", "-r", "-z", &format!("refs/tags/v{version}"), "--"])
        .args(SKILL_TREES)
        .stdin(Stdio::null())
        .output()
        .ok()
        .filter(|out| out.status.success())?;
    let mut entries: Vec<(String, String, String)> = Vec::new();
    for row in String::from_utf8_lossy(&listing.stdout).split('\0') {
        let Some((meta, path)) = row.split_once('\t') else { continue };
        let Some(inside) = SKILL_TREES.iter().find_map(|tree| {
            path.strip_prefix(tree).and_then(|rest| rest.strip_prefix('/'))
        }) else {
            continue;
        };
        let Some((skill, rel)) = inside.split_once('/') else { continue };
        let mut fields = meta.split_whitespace();
        let (Some(mode), Some(_), Some(oid)) = (fields.next(), fields.next(), fields.next()) else {
            continue;
        };
        if mode.starts_with("100") {
            entries.push((skill.to_string(), rel.to_string(), oid.to_string()));
        }
    }
    if entries.is_empty() {
        return None;
    }
    let oids: String = entries.iter().map(|(_, _, oid)| format!("{oid}\n")).collect();
    let blobs = read_blobs(plugin_root, oids, entries.len())?;
    let mut skills = TagSkills::new();
    for ((skill, rel, _), blob) in entries.into_iter().zip(blobs) {
        skills.entry(skill).or_default().push((rel, blob));
    }
    Some(skills)
}

fn read_blobs(plugin_root: &Path, oids: String, count: usize) -> Option<Vec<Vec<u8>>> {
    let mut child = git(plugin_root)
        .args(["cat-file", "--batch"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .ok()?;
    let mut input = child.stdin.take()?;
    let writer = std::thread::spawn(move || input.write_all(oids.as_bytes()));
    let mut output = BufReader::new(child.stdout.take()?);
    let blobs: Option<Vec<Vec<u8>>> = (0..count).map(|_| read_blob(&mut output)).collect();
    drop(output);
    let written = writer.join().ok()?.is_ok();
    let finished = child.wait().ok()?.success();
    blobs.filter(|_| written && finished)
}

fn read_blob(output: &mut impl BufRead) -> Option<Vec<u8>> {
    let mut header = String::new();
    output.read_line(&mut header).ok()?;
    let mut fields = header.split_whitespace();
    let (_, "blob", size) = (fields.next()?, fields.next()?, fields.next()?) else { return None };
    let mut body = vec![0; size.parse::<usize>().ok()? + 1];
    output.read_exact(&mut body).ok()?;
    body.pop();
    Some(body)
}
