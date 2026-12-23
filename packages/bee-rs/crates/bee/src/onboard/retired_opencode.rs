use super::apply::Writes;
use super::source::Engine;
use super::templates::{RENDER_SIDECAR, REPO_SKILL_TARGETS, SKILLS_VERSION_STAMP};
use super::unmarked::{lf, read_head, HeadFiles, RetiredSkills};
use super::util::{read_json_if_exists, sha256_bytes};
use serde_json::{json, Map, Value};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

pub(super) const ACTION: &str = "remove_retired_opencode";
pub(super) const TARGET: &str = "retired-opencode";

const ROOT: &str = ".opencode";
const SKILLS: &str = ".opencode/skills";
const AGENTS: &str = ".opencode/agent";
const PLUGINS: &str = ".opencode/plugins";
const PLUGIN: &str = ".opencode/plugins/bee-guard.ts";
const FOLDERS: [&str; 4] = [ROOT, SKILLS, AGENTS, PLUGINS];

const PLUGIN_RELEASES: &[&str] = &[
    "1a31f5e97618aa52c21b4773839d370172b17c08d41eb63d60740f4d636a9060",
    "3b4dd463fc66f46d749585c2852ca7a4c2cb2019c6d16cba0c4730fc352e77dc",
    "4dc537fb90ade83a5762c8c3d70c3b1bcc01ed4d9f74d178c0a8eacb25163be8",
    "1b8d6191c4d644cd69fe99d8f5001e51d37cd14c33febf4e48fff1e2926890aa",
    "a66a3cfe466d6f7287be5e89c68c76599fe521fa7e5bf4889a11f99a8d8bf543",
];

const AGENT_RELEASES: &[(&str, &[&str])] = &[
    (
        "bee-build",
        &[
            "4430ce098271d29b9e0946420da35618bd06a4e82372c477cfcb7ca1dc756fdb",
            "f9848fdb2fd5f23bb76c5ef9d8f38df208b4a6ff6c4ded70c4583398764adb25",
            "9fd73af03db18fa039edcaa7c7544b803af5f152a633b76f628bb3f0ce1ae824",
            "69f7886662071e80a05f76d9ff5eb269fb8aa5d9b7583e130fa68f8b49de1087",
        ],
    ),
    (
        "bee-comb",
        &[
            "7fc5ab60af984347a1be83caf885fb180bdde7141fd2eed24460617a70240532",
            "5411c5e1893d7cc177575593c3b33c75c3e243b7867993cd6e07169c58f465a4",
            "375a3cd738537391be50bc9631f26c3dd4831dbcdced0b80da368e07ac285eae",
            "77e23862e565c30fc81c0c4043208fe40b6e7d7d49868bfd7b50581bc1ec1479",
        ],
    ),
    (
        "bee-design",
        &[
            "fda35114fe4cba8b1729626f663bb05f4e79556621eee4749ce2bff42ebc71f2",
        ],
    ),
    (
        "bee-elder",
        &[
            "998a3d7f88f3cf18c51d43ce7694e3a1ec465464274df20e941632f8f6e22887",
            "91f6885968bd8ff5e66e30ff80e6d8802d7372c1022e4144ea5224920d8eddd9",
            "52e5d788b9df3ef81af01aedb3d9c71d0e76688689a63b8a2d900bbce5008432",
        ],
    ),
    (
        "bee-extract",
        &[
            "3ce5333edc3e5ad8d265a397b8349a04424e3da49321ff27ccfaf1c4628ce1aa",
            "dc58b89adea9b09dae6d95d8139344629ed5d5c0103a0717f090deafd3834500",
        ],
    ),
    (
        "bee-forager",
        &[
            "c2509112bee1cdf1f4c62731ef0219d4e3526ef084b030eae1e92d94b52ab4c9",
            "2f549e87b02f56f9e823e633fc77d16859f16f1a7704b308bed8556eb83ad6a2",
            "afc6789477b682f7885780d9885438cb0656d6f47d92601d7e760de9f7e46638",
        ],
    ),
    (
        "bee-gather",
        &[
            "ae978292363c11fc717e3dae555803213729c1dec95b1fc7f4a6f4a6623a2217",
            "4e955e3df0afe6bc7d233575e7ccfc057fda59cd779e5f1346b57accda98ed5e",
        ],
    ),
    (
        "bee-guard",
        &[
            "a0f1aa17563a946e80e5933e473bb0eeebee9026e2a4329b99681f931a48f6b7",
            "be7a005ea7247e2164f1593ca183ee8e3028f397888865de11c9418a7a6f6721",
            "769e9ddede166ef9edc7f20cbc28289554158a3550303a8a4c629c4306b44df8",
        ],
    ),
    (
        "bee-review",
        &[
            "1126a1f3bbe4fa637db86a13a199456fab271afd58b55850412e1e360bab7ec6",
            "52451358f2a49185c1a14c35c5a6b28f1ef2fc5888c4cade0577137dcef08e4d",
        ],
    ),
    (
        "bee-scout",
        &[
            "64c49978a01055571f25becc6f34eb9455bf4f3e5e6cbfdb005b8765c10a8ba9",
            "63df3b80a55dd7608b0eca7d72106b6893c8ca831c9e682400025fbac1c5fd21",
            "c10da2ac0358dd7671ff55f00cfcc6b9d9d35e8ed618f69fb3b3ec70b4665414",
        ],
    ),
    (
        "bee-worker",
        &[
            "52597866aaffba30e41079afa8a43d5103a5708983f3bd7574e9166d9d00f481",
            "95e6556446421791a98779cb3a49d059918177dead215fa3947f96c8182c41a5",
            "d2affe7b3c5b511985c36d069211f39cd20b2f8846f4e45a91b24aef2e182855",
            "890a150336ac7ebc02a9a504b7a027b7e0eb13d05b51aacff3c570a2e03b5f9d",
        ],
    ),
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Keep {
    Uncommitted,
    Edited,
    Linked,
    NoGit,
}

impl Keep {
    const ALL: [Keep; 4] = [Keep::Uncommitted, Keep::Edited, Keep::Linked, Keep::NoGit];

    fn slug(self) -> &'static str {
        match self {
            Keep::Uncommitted => "not-committed",
            Keep::Edited => "edited",
            Keep::Linked => "linked",
            Keep::NoGit => "no-git",
        }
    }

    fn reason(self, names: &str) -> String {
        let (why, remedy) = match self {
            Keep::Uncommitted => {
                ("not in the last commit", "commit it and upgrade again, or delete it")
            }
            Keep::Edited => (
                "edited, or bee cannot prove that it is unchanged",
                "keep it as your own file, or delete it",
            ),
            Keep::Linked => ("behind a link", "remove the link yourself"),
            Keep::NoGit => ("no git commit to restore it from", "delete it by hand"),
        };
        format!("{names}: {why} - it stays untouched; {remedy}")
    }
}

enum Unit<'a> {
    Skill(&'a str),
    Plugin,
    Agent(&'static [&'static str]),
    Mark,
}

fn unit_of(rel: &str) -> Option<Unit<'_>> {
    if rel == PLUGIN {
        return Some(Unit::Plugin);
    }
    if let Some(name) = rel.strip_prefix(AGENTS).and_then(|r| r.strip_prefix('/')) {
        let stem = name.strip_suffix(".md")?;
        return AGENT_RELEASES.iter().find(|(n, _)| *n == stem).map(|(_, h)| Unit::Agent(h));
    }
    let name = rel.strip_prefix(SKILLS)?.strip_prefix('/')?;
    if name == RENDER_SIDECAR || name == SKILLS_VERSION_STAMP {
        return Some(Unit::Mark);
    }
    Some(Unit::Skill(name))
}

struct Found {
    files: Vec<String>,
    dirs: Vec<String>,
}

enum Check {
    Gone,
    Keep(Keep),
    Remove(Found),
}

pub(super) enum Removal {
    Done(usize),
    Kept(Keep),
    Nothing,
}

#[derive(Default)]
pub(crate) struct Scan {
    pub(super) items: Vec<Value>,
    pub(super) kept: Vec<(Keep, String)>,
    others: Vec<String>,
}

impl Scan {
    pub(super) fn files(&self) -> usize {
        self.items.iter().filter_map(|i| i["files"].as_u64()).sum::<u64>() as usize
    }

    pub(super) fn notice(&self, repo_root: &Path, files: usize, done: bool) -> Option<String> {
        if self.items.is_empty() && self.kept.is_empty() {
            return None;
        }
        let removal = if done { "This upgrade removed" } else { "This upgrade will remove" };
        let mut text = format!(
            "bee no longer supports OpenCode. {removal} {files} file(s) from {ROOT}/. OpenCode sessions in this project run without bee guards. Commit the removal: until then, a file that you restore from git goes again on the next upgrade."
        );
        if has_team_key(repo_root) {
            text.push_str(" bee does not read the team.opencode key in the config.");
        }
        if !self.others.is_empty() {
            text.push_str(&format!(
                " These stay in {ROOT}/ because they are not from bee: {}.",
                self.others.join(", ")
            ));
        }
        Some(text)
    }
}

pub(super) fn rows(kept: &[(Keep, String)]) -> Vec<Value> {
    Keep::ALL
        .iter()
        .filter_map(|keep| {
            let names: Vec<&str> =
                kept.iter().filter(|(k, _)| k == keep).map(|(_, n)| n.as_str()).collect();
            (!names.is_empty()).then(|| {
                json!({
                    "skill": keep.slug(),
                    "target": TARGET,
                    "reason": keep.reason(&names.join(", ")),
                })
            })
        })
        .collect()
}

fn has_team_key(repo_root: &Path) -> bool {
    ["config.json", "team.json", "config.local.json"].iter().any(|name| {
        read_json_if_exists(&repo_root.join(".bee").join(name)).is_some_and(|config| {
            ["team", "models"].iter().any(|table| !config[*table]["opencode"].is_null())
        })
    })
}

fn at(repo_root: &Path, rel: &str) -> PathBuf {
    super::util::join_rel(repo_root, rel)
}

fn is_gone(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_err_and(|e| e.kind() == ErrorKind::NotFound)
}

fn verify_row(repo_root: &Path, rel: &str) -> Option<Map<String, Value>> {
    let ledger = read_json_if_exists(&repo_root.join(".bee").join("onboarding.json"))?;
    ledger["managed"]["verify_skills"][rel].as_object().cloned()
}

pub(super) fn drop_gone_rows(repo_root: &Path, ledger: &mut Map<String, Value>) {
    ledger.retain(|rel, _| {
        !rel.strip_prefix(ROOT).is_some_and(|r| r.starts_with('/')) || !is_gone(&at(repo_root, rel))
    });
}

fn entries(dir: &Path) -> std::io::Result<Vec<(String, std::fs::FileType)>> {
    let listing = match std::fs::read_dir(dir) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        other => other?,
    };
    let mut out = Vec::new();
    for entry in listing {
        let entry = entry?;
        out.push((entry.file_name().to_string_lossy().into_owned(), entry.file_type()?));
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out)
}

fn is_bee_skill(repo_root: &Path, name: &str) -> bool {
    name.starts_with("bee-") || verify_row(repo_root, &format!("{SKILLS}/{name}")).is_some()
}

fn skill_units(repo_root: &Path) -> std::io::Result<Vec<String>> {
    Ok(entries(&at(repo_root, SKILLS))?
        .into_iter()
        .filter(|(name, _)| is_bee_skill(repo_root, name))
        .map(|(name, _)| format!("{SKILLS}/{name}"))
        .collect())
}

fn blocked_folder(repo_root: &Path, rel: &str) -> Option<Keep> {
    let path = at(repo_root, rel);
    if is_gone(&path) {
        return None;
    }
    match std::fs::read_dir(&path).and_then(|_| std::fs::symlink_metadata(path.join("."))) {
        Ok(_) => None,
        Err(e) if e.kind() == ErrorKind::NotFound => None,
        Err(_) if through_link(repo_root, rel) => Some(Keep::Linked),
        Err(_) => Some(Keep::Edited),
    }
}

fn blocked_above(repo_root: &Path, rel: &str) -> Option<(Keep, &'static str)> {
    FOLDERS
        .into_iter()
        .filter(|folder| Path::new(rel).starts_with(folder))
        .find_map(|folder| blocked_folder(repo_root, folder).map(|keep| (keep, folder)))
}

fn foreign(repo_root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    for (name, kind) in entries(&at(repo_root, ROOT)).unwrap_or_default() {
        let dir = format!("{ROOT}/{name}");
        let bee_folder = FOLDERS.contains(&dir.as_str());
        if bee_folder && blocked_above(repo_root, &dir).is_some() {
            continue;
        }
        if !bee_folder || !kind.is_dir() {
            out.push(name);
            continue;
        }
        for (child, _) in entries(&at(repo_root, &dir)).unwrap_or_default() {
            let rel = format!("{dir}/{child}");
            let from_bee = match unit_of(&rel) {
                Some(Unit::Skill(skill)) => is_bee_skill(repo_root, skill),
                Some(_) => true,
                None => false,
            };
            if !from_bee {
                out.push(format!("{name}/{child}"));
            }
        }
    }
    out
}

fn walk(repo_root: &Path, rel: &str, found: &mut Found) -> Result<(), Keep> {
    let path = at(repo_root, rel);
    let meta = std::fs::symlink_metadata(&path).map_err(|_| Keep::Edited)?;
    if meta.file_type().is_symlink() {
        return Err(Keep::Linked);
    }
    if meta.is_file() {
        found.files.push(rel.to_string());
    } else if meta.is_dir() {
        found.dirs.push(rel.to_string());
        for (name, _) in entries(&path).map_err(|_| Keep::Edited)? {
            walk(repo_root, &format!("{rel}/{name}"), found)?;
        }
    } else {
        return Err(Keep::Uncommitted);
    }
    Ok(())
}

fn through_link(repo_root: &Path, rel: &str) -> bool {
    let mut path = repo_root.to_path_buf();
    rel.split('/').any(|part| {
        path.push(part);
        std::fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_symlink())
    })
}

fn overlap(a: &Path, b: &Path) -> bool {
    a.starts_with(b) || b.starts_with(a)
}

fn target_of(path: &Path) -> std::io::Result<Option<PathBuf>> {
    match dunce::canonicalize(path) {
        Ok(real) => Ok(Some(real)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

fn live_root_reaches(repo_root: &Path, rel: &str) -> std::io::Result<bool> {
    let retired = dunce::canonicalize(at(repo_root, ROOT))?;
    let unit = dunce::canonicalize(at(repo_root, rel))?;
    for (_, segments) in REPO_SKILL_TARGETS {
        let root = segments.iter().fold(repo_root.to_path_buf(), |dir, part| dir.join(part));
        let Some(real) = target_of(&root)? else { continue };
        if overlap(&real, &retired) {
            return Ok(true);
        }
        if !real.is_dir() {
            continue;
        }
        for (name, kind) in entries(&real)? {
            if kind.is_symlink()
                && target_of(&real.join(name))?.is_some_and(|target| overlap(&target, &unit))
            {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

fn released(releases: &[&str], bytes: &[u8]) -> bool {
    releases.contains(&sha256_bytes(bytes).as_str())
}

fn without_model(bytes: &[u8]) -> Vec<u8> {
    let mut lines: Vec<&[u8]> = bytes.split(|b| *b == b'\n').collect();
    if lines.first() == Some(&&b"---"[..]) {
        let model = lines
            .iter()
            .enumerate()
            .skip(1)
            .take_while(|(_, line)| **line != b"---")
            .find(|(_, line)| line.starts_with(b"model:"))
            .map(|(i, _)| i);
        if let Some(i) = model {
            lines.remove(i);
        }
    }
    lines.join(&b'\n')
}

fn matches_row(row: &Map<String, Value>, files: &[(String, Vec<u8>)]) -> bool {
    row.len() == files.len()
        && files.iter().all(|(rel, bytes)| {
            row.get(rel).and_then(Value::as_str).is_some_and(|sha| {
                sha == sha256_bytes(bytes) || sha == sha256_bytes(&lf(bytes))
            })
        })
}

pub(super) struct Cleanup<'a> {
    repo_root: &'a Path,
    skills: RetiredSkills<'a>,
}

impl<'a> Cleanup<'a> {
    pub(super) fn new(engine: &'a Engine, repo_root: &'a Path) -> Self {
        Cleanup { repo_root, skills: RetiredSkills::new(engine) }
    }

    pub(super) fn scan(mut self) -> Scan {
        let mut scan = Scan::default();
        let repo_root = self.repo_root;
        for folder in FOLDERS {
            if let Some((keep, above)) = blocked_above(repo_root, folder)
                && above == folder
            {
                scan.kept.push((keep, folder.to_string()));
            }
        }
        let open = |rel: &str| blocked_above(repo_root, rel).is_none();
        let (skills, mut skill_stays) = match skill_units(repo_root) {
            Ok(units) if open(SKILLS) => (units, false),
            _ => (Vec::new(), true),
        };
        for rel in skills {
            skill_stays |= self.plan_unit(&mut scan, rel);
        }
        let agents = AGENT_RELEASES.iter().map(|(name, _)| format!("{AGENTS}/{name}.md"));
        for rel in std::iter::once(PLUGIN.to_string()).chain(agents).filter(|rel| open(rel)) {
            self.plan_unit(&mut scan, rel);
        }
        if open(SKILLS) {
            for name in [RENDER_SIDECAR, SKILLS_VERSION_STAMP] {
                let rel = format!("{SKILLS}/{name}");
                let wrong_type = std::fs::symlink_metadata(at(repo_root, &rel))
                    .is_ok_and(|m| !m.is_file());
                if !skill_stays || wrong_type {
                    self.plan_unit(&mut scan, rel);
                }
            }
        }
        if !scan.items.is_empty() || !scan.kept.is_empty() {
            scan.others = foreign(self.repo_root);
        }
        scan
    }

    fn plan_unit(&mut self, scan: &mut Scan, rel: String) -> bool {
        match self.check(&rel) {
            Check::Gone => false,
            Check::Keep(keep) => {
                scan.kept.push((keep, rel));
                true
            }
            Check::Remove(found) => {
                scan.items.push(json!({"action": ACTION, "path": rel, "files": found.files.len()}));
                false
            }
        }
    }

    pub(super) fn remove(&mut self, rel: &str, writes: &mut Writes) -> Removal {
        if matches!(unit_of(rel), Some(Unit::Mark)) && self.bee_skill_left() {
            return Removal::Nothing;
        }
        let found = match self.check(rel) {
            Check::Gone => return Removal::Nothing,
            Check::Keep(keep) => return Removal::Kept(keep),
            Check::Remove(found) => found,
        };
        let gone = found
            .files
            .iter()
            .filter(|file| writes.remove_file(&at(self.repo_root, file)))
            .count();
        for dir in found.dirs.iter().rev() {
            writes.remove_empty_dir(&at(self.repo_root, dir));
        }
        let mut parent = rel;
        while let Some((above, _)) = parent.rsplit_once('/') {
            writes.remove_empty_dir(&at(self.repo_root, above));
            parent = above;
        }
        Removal::Done(gone)
    }

    fn bee_skill_left(&self) -> bool {
        let Ok(units) = skill_units(self.repo_root) else { return true };
        units.iter().any(|rel| {
            let mut found = Found { files: Vec::new(), dirs: Vec::new() };
            walk(self.repo_root, rel, &mut found).is_err() || !found.files.is_empty()
        })
    }

    fn check(&mut self, rel: &str) -> Check {
        let Some(unit) = unit_of(rel) else { return Check::Gone };
        if let Some((keep, _)) = blocked_above(self.repo_root, rel) {
            return Check::Keep(keep);
        }
        if is_gone(&at(self.repo_root, rel)) {
            return Check::Gone;
        }
        if through_link(self.repo_root, rel) {
            return Check::Keep(Keep::Linked);
        }
        let mut found = Found { files: Vec::new(), dirs: Vec::new() };
        if let Err(keep) = walk(self.repo_root, rel, &mut found) {
            return Check::Keep(keep);
        }
        let folder = matches!(unit, Unit::Skill(_));
        if folder == found.dirs.is_empty() {
            return Check::Keep(Keep::Edited);
        }
        match live_root_reaches(self.repo_root, rel) {
            Ok(false) => {}
            _ => return Check::Keep(Keep::Linked),
        }
        let sidecar = format!("{SKILLS}/{RENDER_SIDECAR}");
        let stamp = format!("{SKILLS}/{SKILLS_VERSION_STAMP}");
        let wanted: Vec<&str> =
            if folder { vec![rel, &sidecar, &stamp] } else { vec![rel] };
        let Some(head) = read_head(self.repo_root, &wanted) else {
            return Check::Keep(Keep::NoGit);
        };
        for file in &found.files {
            let Ok(disk) = std::fs::read(at(self.repo_root, file)) else {
                return Check::Keep(Keep::Edited);
            };
            if head.get(file).and_then(Option::as_ref) != Some(&disk) {
                return Check::Keep(Keep::Uncommitted);
            }
        }
        let blob = |name: &str| head.get(name).and_then(Option::as_deref);
        let proven = match unit {
            Unit::Mark => true,
            Unit::Plugin => blob(rel).is_some_and(|b| {
                released(PLUGIN_RELEASES, b) || released(PLUGIN_RELEASES, &lf(b))
            }),
            Unit::Agent(releases) => {
                blob(rel).is_some_and(|b| released(releases, &without_model(&lf(b))))
            }
            Unit::Skill(name) => {
                let Some(files) = skill_files(&head, rel) else {
                    return Check::Keep(Keep::Edited);
                };
                if files.is_empty() && found.files.is_empty() {
                    return Check::Gone;
                }
                verify_row(self.repo_root, rel).is_some_and(|row| matches_row(&row, &files))
                    || name.starts_with("bee-")
                        && self.skills.proven(name, &files, blob(&sidecar), blob(&stamp))
            }
        };
        if proven { Check::Remove(found) } else { Check::Keep(Keep::Edited) }
    }
}

fn skill_files(head: &HeadFiles, unit: &str) -> Option<Vec<(String, Vec<u8>)>> {
    head.iter()
        .filter_map(|(path, blob)| {
            let inside = path.strip_prefix(unit)?.strip_prefix('/')?;
            Some(blob.as_ref().map(|b| (inside.to_string(), b.clone())))
        })
        .collect()
}
