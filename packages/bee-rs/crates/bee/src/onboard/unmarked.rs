use super::render::{
    render_skill_bytes, runtime_for_target_kind, skill_digest, walk_skill_tree, Walk,
};
use super::skills::{
    frontmatter_description, frontmatter_disables_model, managed_kind, SkillTarget, TargetBlocked,
};
use super::source::{read_host_version_strict, read_manifest_version_strict, Engine};
use super::templates::{
    RENDER_SCHEMA, RENDER_SIDECAR, REPO_SKILL_TARGETS, SKILLS_VERSION_STAMP,
};
use super::util::{
    lstat_if_exists, read_json_if_exists, read_text_if_exists, realpath, sha256_bytes,
};
use crate::verbs::skillstation_group::{carries_alias_marker, known_aliases};
use serde_json::{json, Value};
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const SKILL_TREES: [&str; 2] = ["skills", "packages/bee/design"];
const LINK_FILE: &str = "SKILL.md";
const LINK_KIND: &str = "repo-claude";
const LINK_RUNTIME: &str = "claude";
pub(super) const RETIRED_RUNTIME: &str = "opencode";
const RETIRED_SKILLS_ROOT: [&str; 2] = [".opencode", "skills"];

type TagSkills = HashMap<String, Vec<(String, Vec<u8>)>>;

#[derive(Default)]
pub(crate) struct Links {
    engine: Option<Engine>,
    version: Option<String>,
    tag: OnceCell<Option<TagSkills>>,
    rows: HashMap<String, String>,
    recorded_edited: BTreeSet<String>,
    owned: BTreeMap<String, String>,
    edited: BTreeSet<String>,
    kind: String,
}

fn link_root(repo_root: &Path) -> PathBuf {
    repo_root.join(".claude").join("skills")
}

fn link_sidecar(root: &Path) -> Option<Value> {
    read_json_if_exists(&root.join(RENDER_SIDECAR)).filter(|s| s["schema"] == RENDER_SCHEMA)
}

fn sidecar_links(sidecar: &Value) -> (BTreeMap<String, String>, BTreeSet<String>) {
    let list = |key: &str| sidecar[key].as_array().cloned().unwrap_or_default();
    let rows = list("links")
        .iter()
        .filter_map(|r| Some((r["name"].as_str()?.into(), r["sha256"].as_str()?.into())))
        .collect();
    let edited = list("edited_links").iter().filter_map(|n| n.as_str().map(Into::into)).collect();
    (rows, edited)
}

pub(super) fn set_links(
    sidecar: &mut Value,
    owned: &BTreeMap<String, String>,
    edited: &BTreeSet<String>,
) {
    let Some(map) = sidecar.as_object_mut() else { return };
    map.remove("links");
    map.remove("edited_links");
    if !owned.is_empty() {
        let rows: Vec<Value> =
            owned.iter().map(|(name, sha)| json!({"name": name, "sha256": sha})).collect();
        map.insert("links".into(), Value::Array(rows));
    }
    if !edited.is_empty() {
        map.insert("edited_links".into(), json!(edited));
    }
}

fn only_link_file(dir: &Path) -> bool {
    if !lstat_if_exists(dir).is_some_and(|s| s.is_dir && !s.is_symlink) {
        return false;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return false };
    let names: Vec<_> = entries.filter_map(|e| e.ok().map(|e| e.file_name())).collect();
    names.len() == 1
        && names[0] == LINK_FILE
        && lstat_if_exists(&dir.join(LINK_FILE)).is_some_and(|s| !s.is_dir && !s.is_symlink)
}

impl Links {
    pub(super) fn load(engine: Option<&Engine>, repo_root: &Path) -> Self {
        let root = link_root(repo_root);
        let (rows, recorded_edited) =
            link_sidecar(&root).map(|s| sidecar_links(&s)).unwrap_or_default();
        let version = read_manifest_version_strict(&root.join(SKILLS_VERSION_STAMP))
            .value()
            .map(str::to_string)
            .or_else(|| read_host_version_strict(repo_root).value().map(str::to_string));
        let mut links = Links {
            engine: engine.cloned(),
            version,
            rows: rows.into_iter().collect(),
            recorded_edited,
            kind: managed_kind(repo_root, LINK_KIND).to_string(),
            ..Links::default()
        };
        for entry in std::fs::read_dir(&root).into_iter().flatten().flatten() {
            let Ok(name) = entry.file_name().into_string() else { continue };
            let dir = entry.path();
            if !entry.file_type().is_ok_and(|t| t.is_dir())
                || !carries_alias_marker(&read_text_if_exists(&dir.join(LINK_FILE)), &name)
            {
                continue;
            }
            if links.unchanged(&dir, &name, None) {
                links.adopt(&dir, &name);
            } else {
                links.edited.insert(name);
            }
        }
        links
    }

    pub(crate) fn locate(repo_root: &Path) -> Self {
        Self::load(Engine::locate(Some(repo_root)).ok().as_ref(), repo_root)
    }

    pub(crate) fn unchanged(&self, dir: &Path, id: &str, wanted: Option<&str>) -> bool {
        if !only_link_file(dir) {
            return false;
        }
        let Ok(bytes) = std::fs::read(dir.join(LINK_FILE)) else { return false };
        let text = lf(&bytes);
        if wanted.is_some_and(|w| w.as_bytes() == text) {
            return true;
        }
        if self.recorded_edited.contains(id) {
            return false;
        }
        match self.rows.get(id) {
            Some(row) => sha256_bytes(&bytes) == *row || sha256_bytes(&text) == *row,
            None => std::str::from_utf8(&text).is_ok_and(|text| self.is_known_alias(text, id)),
        }
    }

    fn is_known_alias(&self, text: &str, id: &str) -> bool {
        let (front, _) = crate::textutil::split_frontmatter(text);
        let Some(description) = front
            .lines()
            .find_map(|line| line.strip_prefix("description: "))
            .and_then(|quoted| serde_json::from_str::<String>(quoted).ok())
        else {
            return false;
        };
        known_aliases(id, &description, frontmatter_disables_model(text)).iter().any(|k| k == text)
            && self
                .released_descriptions(id)
                .is_none_or(|allowed| allowed.contains(&description))
    }

    fn released_descriptions(&self, id: &str) -> Option<Vec<String>> {
        let engine = self.engine.as_ref()?;
        let tag = self
            .tag
            .get_or_init(|| read_tag_skills(&engine.plugin_root, self.version.as_deref()?))
            .as_ref()?;
        let (_, released) = tag.get(id)?.iter().find(|(rel, _)| rel == LINK_FILE)?;
        let present = [&engine.skills_root, &engine.design_root]
            .into_iter()
            .filter_map(|root| std::fs::read(root.join(id).join(LINK_FILE)).ok());
        Some(
            std::iter::once(released.clone())
                .chain(present)
                .map(|raw| {
                    let rendered = render_skill_bytes(&raw, LINK_RUNTIME);
                    frontmatter_description(&String::from_utf8_lossy(&rendered)).unwrap_or_default()
                })
                .collect(),
        )
    }

    pub(super) fn recorded_in(&self, kind: &str) -> bool {
        self.kind == kind
    }

    pub(super) fn adopt(&mut self, dir: &Path, id: &str) {
        let Ok(bytes) = std::fs::read(dir.join(LINK_FILE)) else { return };
        self.edited.remove(id);
        self.owned.insert(id.to_string(), sha256_bytes(&bytes));
    }

    pub(super) fn after(&self, plan: &[Value]) -> (BTreeMap<String, String>, BTreeSet<String>) {
        let mut owned = self.owned.clone();
        for item in plan {
            let target = item["target"].as_str().unwrap_or(LINK_KIND);
            if target != LINK_KIND && target != self.kind {
                continue;
            }
            let name = skill_of(item);
            match item["action"].as_str() {
                Some("sync_skill" | "remove_skill") => {
                    owned.remove(name);
                }
                Some("skillstation_alias") if !self.edited.contains(name) => {
                    let content = item["content"].as_str().unwrap_or("");
                    owned.insert(name.to_string(), sha256_bytes(content.as_bytes()));
                }
                _ => {}
            }
        }
        (owned, self.edited.clone())
    }
}

pub(crate) fn record_link(repo_root: &Path, id: &str, content: &str) -> std::io::Result<()> {
    let root = link_root(repo_root);
    let Some(mut sidecar) = link_sidecar(&root) else { return Ok(()) };
    let (mut owned, mut edited) = sidecar_links(&sidecar);
    owned.insert(id.to_string(), sha256_bytes(content.as_bytes()));
    edited.remove(id);
    set_links(&mut sidecar, &owned, &edited);
    let body = format!("{}\n", crate::jsjson::stringify_pretty(&sidecar));
    std::fs::write(root.join(RENDER_SIDECAR), body)
}

pub(super) fn kept_link_row(dir: &Path, id: &str, target: &str) -> Value {
    json!({
        "skill": id,
        "target": target,
        "reason": format!(
            "{} differs from the bee hub link - it stays untouched; delete the folder and run the upgrade again to take the bee copy",
            dir.display()
        ),
    })
}

pub(super) fn protect(engine: &Engine, repo_root: &Path, targets: &mut [SkillTarget]) {
    let host = read_host_version_strict(repo_root).value().map(str::to_string);
    let mut tags: HashMap<String, Option<TagSkills>> = HashMap::new();
    let links = Links::load(Some(engine), repo_root);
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
        let sidecar = sidecar_digests(repo_root, &target.target_root, runtime);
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
            if carries_alias_marker(&read_text_if_exists(&dir.join(LINK_FILE)), skill) {
                if links.unchanged(&dir, skill, None) {
                    continue;
                }
            } else if proven_by_sidecar(&dir, skill, sidecar.as_ref())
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

pub(super) fn lf(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    for (i, byte) in bytes.iter().enumerate() {
        if *byte != b'\r' || bytes.get(i + 1) != Some(&b'\n') {
            out.push(*byte);
        }
    }
    out
}

fn proven_by_sidecar(dir: &Path, skill: &str, sidecar: Option<&HashMap<String, String>>) -> bool {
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

fn shares_retired_root(repo_root: &Path, target_root: &Path) -> bool {
    let (Some(rel), Some(real)) =
        (crate::path_identity::strip_root_lexical(target_root, repo_root), realpath(target_root))
    else {
        return false;
    };
    let retired = RETIRED_SKILLS_ROOT.iter().fold(repo_root.to_path_buf(), |dir, part| dir.join(part));
    realpath(repo_root).is_some_and(|repo| repo.join(rel) != real)
        || realpath(&retired).is_some_and(|folder| folder == real)
}

pub(super) fn sidecar_describes(
    repo_root: &Path,
    target_root: &Path,
    sidecar: &Value,
    runtime: &str,
) -> bool {
    sidecar["target_runtime"] == runtime
        || sidecar["target_runtime"] == RETIRED_RUNTIME
            && shares_retired_root(repo_root, target_root)
}

fn sidecar_digests(
    repo_root: &Path,
    target_root: &Path,
    runtime: &str,
) -> Option<HashMap<String, String>> {
    let sidecar = read_json_if_exists(&target_root.join(RENDER_SIDECAR))?;
    if sidecar["schema"] != "bee-render/2"
        || !sidecar_describes(repo_root, target_root, &sidecar, runtime)
    {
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
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .stderr(Stdio::null());
    command
}

pub(super) type HeadFiles = BTreeMap<String, Option<Vec<u8>>>;

pub(super) fn read_head(repo_root: &Path, paths: &[&str]) -> Option<HeadFiles> {
    let listing = git(repo_root)
        .args(["ls-tree", "-r", "-z", "HEAD", "--"])
        .args(paths)
        .stdin(Stdio::null())
        .output()
        .ok()
        .filter(|out| out.status.success())?;
    let mut files = HeadFiles::new();
    let mut wanted: Vec<(String, String)> = Vec::new();
    for row in String::from_utf8_lossy(&listing.stdout).split('\0') {
        let Some((meta, path)) = row.split_once('\t') else { continue };
        let mut fields = meta.split_whitespace();
        let (Some(mode), Some(_), Some(oid)) = (fields.next(), fields.next(), fields.next()) else {
            continue;
        };
        if mode.starts_with("100") {
            wanted.push((path.to_string(), oid.to_string()));
        } else {
            files.insert(path.to_string(), None);
        }
    }
    if !wanted.is_empty() {
        let oids: String = wanted.iter().map(|(_, oid)| format!("{oid}\n")).collect();
        let blobs = read_blobs(repo_root, oids, wanted.len())?;
        files.extend(wanted.into_iter().zip(blobs).map(|((path, _), blob)| (path, Some(blob))));
    }
    Some(files)
}

pub(super) struct RetiredSkills<'a> {
    engine: &'a Engine,
    tags: HashMap<String, Option<TagSkills>>,
}

impl<'a> RetiredSkills<'a> {
    pub(super) fn new(engine: &'a Engine) -> Self {
        RetiredSkills { engine, tags: HashMap::new() }
    }

    pub(super) fn proven(
        &mut self,
        skill: &str,
        files: &[(String, Vec<u8>)],
        sidecar: Option<&[u8]>,
        stamp: Option<&[u8]>,
    ) -> bool {
        let digest = |transform: &dyn Fn(&[u8]) -> Vec<u8>| {
            let hashed: Vec<(String, String)> = files
                .iter()
                .map(|(rel, raw)| (rel.clone(), sha256_bytes(&transform(raw))))
                .collect();
            skill_digest(&hashed)
        };
        let as_lf = digest(&lf);
        let parse = |bytes: Option<&[u8]>| serde_json::from_slice::<Value>(bytes?).ok();
        let row = parse(sidecar)
            .filter(|s| s["schema"] == RENDER_SCHEMA && s["target_runtime"] == RETIRED_RUNTIME)
            .and_then(|s| {
                let rows = s["skills"].as_array()?;
                rows.iter().find(|r| r["name"] == skill)?["sha256"].as_str().map(str::to_string)
            });
        if row.is_some_and(|row| row == digest(&|raw| raw.to_vec()) || row == as_lf) {
            return true;
        }
        let Some(version) = parse(stamp).and_then(|s| s["version"].as_str().map(str::to_string))
        else {
            return false;
        };
        let Some(released) =
            cached_tag(&mut self.tags, self.engine, Some(&version)).and_then(|t| t.get(skill))
        else {
            return false;
        };
        let rendered: Vec<(String, String)> = released
            .iter()
            .map(|(rel, raw)| {
                (rel.clone(), sha256_bytes(&lf(&render_skill_bytes(raw, RETIRED_RUNTIME))))
            })
            .collect();
        skill_digest(&rendered) == as_lf
    }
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
