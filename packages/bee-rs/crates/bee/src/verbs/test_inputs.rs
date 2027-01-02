use crate::hooks::write_guard::{glob_match, glob_tokens};
use crate::verbs::worktree::{git_in, run_git, GitOut};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{SystemTime, UNIX_EPOCH};

const CONFIG_PATH: &str = ".bee/config.json";

pub(crate) fn is_input(path: &str, impact: &[String]) -> bool {
    if path == CONFIG_PATH || path.starts_with(".bee/verify/") {
        return true;
    }
    let knowledge = path.starts_with("docs/knowledge/");
    if path.starts_with(".bee/") || (path.starts_with("docs/") && !knowledge) {
        return false;
    }
    if !knowledge && !path.ends_with(".md") {
        return true;
    }
    let chars: Vec<char> = path.chars().collect();
    impact.iter().any(|glob| glob_match(&glob_tokens(glob), &chars))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Content {
    tree: String,
    ignored_config: Option<String>,
}

impl Content {
    pub(crate) fn of(root: &Path) -> Result<Self, String> {
        Ok(Self { tree: content_tree(root)?, ignored_config: ignored_config(root)? })
    }

    pub(crate) fn tree(&self) -> &str {
        &self.tree
    }

    pub(crate) fn changed_at_end(&self, root: &Path, impact: &[String]) -> Result<Vec<String>, String> {
        let end = Self::of(root)?;
        let mut paths = changed_inputs(root, &self.tree, &end.tree, impact)?;
        if self.ignored_config.is_some() && self.ignored_config != end.ignored_config {
            paths.push(CONFIG_PATH.to_string());
        }
        Ok(paths)
    }

    pub(crate) fn differs_from_commit(&self, root: &Path, commit: &str, impact: &[String]) -> Result<Vec<String>, String> {
        let mut paths = changed_inputs(root, &self.tree, commit, impact)?;
        paths.extend(changed_inputs(root, commit, &self.tree, impact)?);
        paths.extend(self.moved_ignored_config(root)?);
        Ok(paths)
    }

    pub(crate) fn differs_in_paths(&self, root: &Path, commit: &str, paths: &[String]) -> Result<Vec<String>, String> {
        let mut differ: Vec<String> = Vec::new();
        if !paths.is_empty() {
            let specs: Vec<String> = paths.iter().map(|path| format!(":(literal){path}")).collect();
            let mut args = vec!["diff", "--no-renames", "--no-relative", "--name-only", "-z", self.tree.as_str(), commit, "--"];
            args.extend(specs.iter().map(String::as_str));
            let listing = stdout_of(run_git(root, &args), "diff")?;
            differ.extend(listing.split('\0').filter(|p| !p.is_empty()).map(str::to_string));
        }
        differ.extend(self.moved_ignored_config(root)?);
        Ok(differ)
    }

    fn moved_ignored_config(&self, root: &Path) -> Result<Option<String>, String> {
        Ok((ignored_config(root)? != self.ignored_config).then(|| CONFIG_PATH.to_string()))
    }

    pub(crate) fn fields(content: Option<&Self>) -> Map<String, Value> {
        let mut fields = Map::new();
        fields.insert("inputs_tree".into(), content.map(|c| c.tree.clone()).into());
        fields.insert("ignored_config".into(), content.and_then(|c| c.ignored_config.clone()).into());
        fields
    }

    pub(crate) fn from_fields(record: &Value) -> Option<Self> {
        let field = |name: &str| record.get(name).and_then(Value::as_str).filter(|v| !v.is_empty()).map(str::to_string);
        Some(Self { tree: field("inputs_tree")?, ignored_config: field("ignored_config") })
    }
}

pub(crate) mod recorded {
    use super::*;

    pub(crate) fn serialize<S: Serializer>(content: &Option<Content>, serializer: S) -> Result<S::Ok, S::Error> {
        Content::fields(content.as_ref()).serialize(serializer)
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Content>, D::Error> {
        Ok(Content::from_fields(&Value::deserialize(deserializer)?))
    }
}

fn ignored_config(root: &Path) -> Result<Option<String>, String> {
    let listing = stdout_of(
        run_git(root, &["ls-files", "--others", "--ignored", "--exclude-standard", "-z", "--", CONFIG_PATH]),
        "ls-files",
    )?;
    if listing.is_empty() {
        return Ok(None);
    }
    let hash = stdout_of(run_git(root, &["hash-object", "--", CONFIG_PATH]), "hash-object")?;
    Ok(Some(hash.trim().to_string()))
}

fn content_tree(root: &Path) -> Result<String, String> {
    let git_dir = stdout_of(run_git(root, &["rev-parse", "--absolute-git-dir"]), "rev-parse")?;
    let index = stdout_of(run_git(root, &["rev-parse", "--git-path", "index"]), "rev-parse")?;
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let copy = TempIndex(Path::new(git_dir.trim_end_matches('\n')).join(format!("bee-test-index-{}-{nanos}", std::process::id())));
    copy_keeping_mtime(&root.join(index.trim_end_matches('\n')), &copy.0)
        .map_err(|e| format!("the index cannot be copied: {e}"))?;
    on_index(root, &copy.0, &["add", "-A"])?;
    Ok(on_index(root, &copy.0, &["write-tree"])?.trim().to_string())
}

fn changed_inputs(root: &Path, tree_a: &str, tree_b: &str, impact: &[String]) -> Result<Vec<String>, String> {
    let args = ["diff", "--no-renames", "--no-relative", "--name-only", "--diff-filter=a", "-z", tree_a, tree_b, "--"];
    let listing = stdout_of(run_git(root, &args), "diff")?;
    Ok(listing.split('\0').filter(|p| !p.is_empty() && is_input(p, impact)).map(str::to_string).collect())
}

struct TempIndex(PathBuf);

impl Drop for TempIndex {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn copy_keeping_mtime(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut source = match File::open(from) {
        Ok(source) => source,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    let modified = source.metadata()?.modified()?;
    let mut copy = File::create(to)?;
    std::io::copy(&mut source, &mut copy)?;
    copy.set_modified(modified)
}

fn on_index(root: &Path, index: &Path, args: &[&str]) -> Result<String, String> {
    let out = git_in(root)
        .env("GIT_INDEX_FILE", index)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("git {} failed: {e}", args[0]))?;
    if !out.status.success() {
        return Err(format!("git {} failed: {}", args[0], String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn stdout_of(out: GitOut, verb: &str) -> Result<String, String> {
    if out.status != Some(0) {
        return Err(format!("git {verb} failed: {}", out.fail_text()));
    }
    Ok(out.stdout.unwrap_or_default())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn git(root: &Path, args: &[&str]) -> String {
        let identity = ["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"];
        let out = run_git(root, &[&identity[..], args].concat());
        stdout_of(out, args[0]).unwrap().trim().to_string()
    }

    pub(crate) fn repo(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        git(dir.path(), &["init", "-q"]);
        for (path, text) in files {
            write(dir.path(), path, text);
        }
        git(dir.path(), &["add", "-A"]);
        git(dir.path(), &["commit", "-qm", "one"]);
        dir
    }

    pub(crate) fn write(root: &Path, path: &str, text: &str) {
        let full = root.join(path);
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(full, text).unwrap();
    }

    #[test]
    fn test_inputs_a_compiled_prompt_and_a_mapped_knowledge_page_count() {
        let impact = vec!["packages/bee/**".to_string(), "docs/**".to_string()];
        for path in ["packages/bee/prompts/worker-cell.md", "src/a.rs", ".bee/config.json", ".bee/verify/x/plan.md", "docs/knowledge/a.md"] {
            assert!(is_input(path, &impact), "{path}");
        }
        for path in ["docs/history/a.md", "docs/decisions/a.md", "docs/a.json", "README.md", ".bee/cells/a.json"] {
            assert!(!is_input(path, &impact), "{path}");
        }
        assert!(!is_input("docs/knowledge/a.md", &impact[..1]));
    }

    #[test]
    fn test_inputs_the_tree_names_the_content_and_not_the_commit() {
        let dir = repo(&[("a.rs", "one"), ("b.rs", "one")]);
        let root = dir.path();
        let changed = |a: &str, b: &str| changed_inputs(root, a, b, &[]).unwrap();

        write(root, "a.rs", "two");
        write(root, "new.rs", "new");
        let staged_before = git(root, &["diff", "--cached", "--name-only"]);
        let tested = content_tree(root).unwrap();
        assert_eq!(git(root, &["diff", "--cached", "--name-only"]), staged_before);

        write(root, "a.rs", "six");
        let other = content_tree(root).unwrap();
        assert_eq!(changed(&tested, &other), ["a.rs"]);

        write(root, "a.rs", "two");
        git(root, &["add", "-A"]);
        git(root, &["commit", "-qm", "two"]);
        assert!(changed(&tested, "HEAD").is_empty() && changed("HEAD", &tested).is_empty());

        std::fs::remove_file(root.join("b.rs")).unwrap();
        write(root, "later.rs", "later");
        assert_eq!(changed(&tested, &content_tree(root).unwrap()), ["b.rs"]);
    }

    #[test]
    fn test_inputs_ignored_config_is_held_by_its_hash_and_scratch_is_no_input() {
        let dir = repo(&[("a.rs", "one"), (".gitignore", ".bee/config.json\n.bee/verify/\n")]);
        let root = dir.path();
        write(root, ".bee/config.json", "{}");
        write(root, ".bee/verify/x/scratch.txt", "one");
        let tested = Content::of(root).unwrap();
        assert!(git(root, &["ls-tree", "-r", "--name-only", tested.tree()]).lines().all(|p| !p.starts_with(".bee/")));

        write(root, ".bee/verify/x/scratch.txt", "two");
        assert!(tested.changed_at_end(root, &[]).unwrap().is_empty());
        assert!(tested.differs_from_commit(root, "HEAD", &[]).unwrap().is_empty());

        write(root, ".bee/config.json", "{\"a\":1}");
        assert_eq!(tested.changed_at_end(root, &[]).unwrap(), [".bee/config.json"]);
        assert_eq!(tested.differs_from_commit(root, "HEAD", &[]).unwrap(), [".bee/config.json"]);
        assert_eq!(tested.differs_in_paths(root, "HEAD", &[]).unwrap(), [".bee/config.json"]);
    }
}
