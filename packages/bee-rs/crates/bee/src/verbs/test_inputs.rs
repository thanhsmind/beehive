use crate::hooks::write_guard::{glob_match, glob_tokens};
use crate::verbs::worktree::{git_in, run_git, GitOut};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{SystemTime, UNIX_EPOCH};

const NAMED_PATHS: [&str; 2] = [".bee/config.json", ".bee/verify"];

pub(crate) fn is_input(path: &str, impact: &[String]) -> bool {
    if path == NAMED_PATHS[0] || path.starts_with(".bee/verify/") {
        return true;
    }
    if path.starts_with(".bee/") || path.starts_with("docs/") {
        return false;
    }
    if !path.ends_with(".md") {
        return true;
    }
    let chars: Vec<char> = path.chars().collect();
    impact.iter().any(|glob| glob_match(&glob_tokens(glob), &chars))
}

pub(crate) fn content_tree(root: &Path) -> Result<String, String> {
    let ignored = stdout_of(
        run_git(root, &[&["ls-files", "--others", "--ignored", "--exclude-standard", "-z", "--"][..], &NAMED_PATHS].concat()),
        "ls-files",
    )?;
    if let Some(path) = ignored.split('\0').find(|p| !p.is_empty()) {
        return Err(format!("git ignores the test input {path}"));
    }
    let git_dir = stdout_of(run_git(root, &["rev-parse", "--absolute-git-dir"]), "rev-parse")?;
    let index = stdout_of(run_git(root, &["rev-parse", "--git-path", "index"]), "rev-parse")?;
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let copy = TempIndex(Path::new(git_dir.trim_end_matches('\n')).join(format!("bee-test-index-{}-{nanos}", std::process::id())));
    copy_keeping_mtime(&root.join(index.trim_end_matches('\n')), &copy.0)
        .map_err(|e| format!("the index cannot be copied: {e}"))?;
    on_index(root, &copy.0, &["add", "-A"])?;
    Ok(on_index(root, &copy.0, &["write-tree"])?.trim().to_string())
}

pub(crate) fn changed_inputs(root: &Path, tree_a: &str, tree_b: &str, impact: &[String]) -> Result<Vec<String>, String> {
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
    fn test_inputs_a_compiled_prompt_counts_and_a_docs_page_does_not() {
        let impact = vec!["packages/bee/**".to_string(), "docs/**".to_string()];
        for path in ["packages/bee/prompts/worker-cell.md", "src/a.rs", ".bee/config.json", ".bee/verify/x/plan.md"] {
            assert!(is_input(path, &impact), "{path}");
        }
        for path in ["docs/knowledge/a.md", "docs/a.json", "README.md", ".bee/cells/a.json"] {
            assert!(!is_input(path, &impact), "{path}");
        }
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
    fn test_inputs_an_ignored_named_input_is_unknown() {
        let dir = repo(&[(".gitignore", ".bee/config.json\n")]);
        write(dir.path(), ".bee/config.json", "{}");
        assert!(content_tree(dir.path()).unwrap_err().contains(".bee/config.json"));
    }
}
