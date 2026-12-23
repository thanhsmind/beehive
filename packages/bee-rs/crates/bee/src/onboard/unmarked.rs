use super::render::{render_skill_bytes, runtime_for_target_kind, skill_digest, walk_skill_tree};
use super::skills::{SkillTarget, TargetBlocked};
use super::source::Engine;
use super::templates::{RENDER_SIDECAR, SKILLS_VERSION_STAMP};
use super::util::{lstat_if_exists, read_json_if_exists, read_text_if_exists, sha256_bytes};
use crate::verbs::skillstation_group::carries_alias_marker;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Command, Stdio};

const SKILL_TREES: [&str; 2] = ["skills", "packages/bee/design"];

type TagSkills = HashMap<String, Vec<(String, Vec<u8>)>>;

pub(super) fn protect(engine: &Engine, targets: &mut [SkillTarget]) {
    let Some(version) = targets.iter().find_map(|t| t.unmarked.clone()) else { return };
    let tag = read_tag_skills(&engine.plugin_root, &version);
    for target in targets.iter_mut().filter(|t| t.unmarked.is_some()) {
        let runtime = runtime_for_target_kind(&target.kind);
        let sidecar = sidecar_digests(&target.target_root, runtime);
        if sidecar.is_none() && tag.is_none() {
            target.items.clear();
            target.blocked = Some(TargetBlocked {
                status: "blocked_downgrade".into(),
                reason: format!(
                    "{} is missing, there is no usable {RENDER_SIDECAR} beside it and the engine has no readable tag v{version}, so no installed skill can be proven unchanged - refusing (never forceable). FIX: run the upgrade from a bee git checkout that has tag v{version}.",
                    target.target_root.join(SKILLS_VERSION_STAMP).display()
                ),
                forceable: false,
            });
            continue;
        }
        let mut kept = Vec::new();
        target.items.retain(|item| {
            if !matches!(item["action"].as_str(), Some("sync_skill" | "remove_skill")) {
                return true;
            }
            let skill = item["skill"].as_str().unwrap_or("");
            let dir = target.target_root.join(skill);
            if lstat_if_exists(&dir).is_none()
                || proven(&dir, skill, runtime, sidecar.as_ref(), tag.as_ref())
            {
                return true;
            }
            kept.push(json!({
                "skill": skill,
                "target": target.kind,
                "reason": format!(
                    "{} differs from bee {version} while the version marker is missing - it stays untouched; delete the folder and run the upgrade again to take the bee copy",
                    dir.display()
                ),
            }));
            false
        });
        target.kept = kept;
    }
}

fn proven(
    dir: &Path,
    skill: &str,
    runtime: &str,
    sidecar: Option<&HashMap<String, String>>,
    tag: Option<&TagSkills>,
) -> bool {
    if carries_alias_marker(&read_text_if_exists(&dir.join("SKILL.md")), skill) {
        return true;
    }
    let walk = walk_skill_tree(dir, None);
    if walk.blocked.is_some() {
        return false;
    }
    let digest = skill_digest(&walk.files);
    if sidecar.and_then(|s| s.get(skill)) == Some(&digest) {
        return true;
    }
    tag.and_then(|t| t.get(skill)).is_some_and(|files| {
        let rendered: Vec<(String, String)> = files
            .iter()
            .map(|(rel, raw)| (rel.clone(), sha256_bytes(&render_skill_bytes(raw, runtime))))
            .collect();
        skill_digest(&rendered) == digest
    })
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
