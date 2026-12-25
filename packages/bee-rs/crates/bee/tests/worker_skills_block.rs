use serde_json::{json, Value};
use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const CHOSEN: &str = "bee-principle-never-block-on-the-human";
const LISTED: &str = "bee-principle-prove-it-works";
const GHOST: &str = "ghost-skill";

struct Project {
    _tmp: tempfile::TempDir,
    home: PathBuf,
    root: PathBuf,
}

fn path_without_a_hub() -> OsString {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let has_hub = |dir: &Path| {
        ["skillstation", "skillstation.exe", "skillstation.cmd"].iter().any(|name| dir.join(name).exists())
    };
    std::env::join_paths(std::env::split_paths(&path).filter(|dir| !has_hub(dir))).unwrap()
}

impl Project {
    fn new(config: Option<Value>) -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let base = dunce::canonicalize(tmp.path()).unwrap();
        let (home, root) = (base.join("home"), base.join("repo"));
        std::fs::create_dir_all(&home).unwrap();
        std::fs::create_dir_all(root.join(".bee")).unwrap();
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join(".bee/onboarding.json"), r#"{"version":1,"completed":true}"#).unwrap();
        if let Some(config) = config {
            std::fs::write(root.join(".bee/config.json"), config.to_string()).unwrap();
        }
        std::fs::write(
            root.join(".gitignore"),
            ".bee/logs/\n.bee/runtime/\n.bee/cache/\n.bee/locks/\n.bee/cells/\n.bee/state.json\n",
        )
        .unwrap();
        std::fs::write(root.join("src/a.rs"), "a\n").unwrap();
        let project = Project { _tmp: tmp, home, root };
        for args in [
            &["init", "-q", "-b", "main"][..],
            &["config", "user.email", "t@example.com"],
            &["config", "user.name", "t"],
            &["config", "commit.gpgsign", "false"],
            &["add", "-A"],
            &["commit", "-q", "-m", "init"],
        ] {
            let out = Command::new("git").args(args).current_dir(&project.root).output().unwrap();
            assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
        }
        project.bee(&["state", "start-feature", "--feature", "demo", "--mode", "small"]);
        project.bee(&["state", "gate", "--merge", "--approved", "true"]);
        project.bee(&["state", "route", "--set", "--class", "feature", "--lane", "small", "--flags", "", "--files", "1"]);
        project
    }

    fn try_bee(&self, dir: &Path, args: &[&str], stdin: &str) -> (i32, String, String) {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_bee"));
        for (name, _) in std::env::vars_os() {
            let text = name.to_string_lossy();
            if ["BEE", "CLAUDE", "PASEO", "PI_"].iter().any(|prefix| text.starts_with(prefix)) {
                cmd.env_remove(&name);
            }
        }
        let mut child = cmd
            .args(args)
            .current_dir(dir)
            .env("PATH", path_without_a_hub())
            .env("HOME", &self.home)
            .env("BEEHIVE_CONFIG_DIR", &self.home)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(stdin.as_bytes()).unwrap();
        let out = child.wait_with_output().unwrap();
        (
            out.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    }

    fn bee_in(&self, dir: &Path, args: &[&str], stdin: &str) -> String {
        let (code, stdout, stderr) = self.try_bee(dir, args, stdin);
        assert_eq!(code, 0, "bee {args:?}\nstdout: {stdout}\nstderr: {stderr}");
        stdout
    }

    fn bee(&self, args: &[&str]) -> String {
        self.bee_in(&self.root, args, "")
    }

    fn json(&self, args: &[&str]) -> Value {
        let stdout = self.bee(args);
        serde_json::from_str(&stdout).unwrap_or_else(|e| panic!("bee {args:?} printed no JSON ({e}): {stdout}"))
    }

    fn worktree(&self) -> PathBuf {
        self.bee(&["worktree", "new", "--feature", "demo"]);
        let tree = self.root.with_file_name("repo--wt--demo");
        assert!(tree.is_dir());
        tree
    }

    fn add_cell(&self, id: &str, skills: Value) {
        let cell = json!({
            "id": id, "feature": "demo", "title": "t", "lane": "small", "role": "code", "deps": [],
            "files": [format!("src/{id}.rs")], "action": "do it", "verify": "true",
            "affects_skills": [], "affects_specs": [], "behavior_change": false,
            "must_haves": {"truths": ["x"], "why": "w"}, "skills": skills
        });
        self.bee_in(&self.root, &["cells", "add", "--stdin"], &cell.to_string());
    }

    fn prepare(&self, id: &str) -> Dispatch {
        let envelope = self.json(&[
            "dispatch", "prepare", "--runtime", "claude", "--kind", "cell", "--cell", id, "--worker", "w", "--claim", "--json",
        ]);
        let payload = &envelope["payload"];
        let prompt = payload["prompt"].as_str().or_else(|| payload["stdin"].as_str()).unwrap().to_string();
        let record = self
            .log(&self.root)
            .into_iter()
            .rfind(|row| row["source"] == "prepare" && row["cell"] == id)
            .unwrap_or_else(|| panic!("no prepare row for {id}"));
        Dispatch { prompt, record, envelope }
    }

    fn log(&self, checkout: &Path) -> Vec<Value> {
        std::fs::read_to_string(checkout.join(".bee/logs/dispatch.jsonl"))
            .unwrap_or_default()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }
}

struct Dispatch {
    prompt: String,
    record: Value,
    envelope: Value,
}

impl Dispatch {
    fn ids(&self, key: &str) -> Vec<String> {
        self.record[key].as_array().unwrap().iter().map(|id| id.as_str().unwrap().to_string()).collect()
    }

    fn assert_prompt_shows_what_the_record_names(&self) {
        let (full, listed) = (self.ids("skills_full"), self.ids("skills_listed"));
        for id in &full {
            let section = format!("### `{id}` (full text)\n\n{}\n", skill_file_body(id));
            assert!(self.prompt.contains(&section), "{id} is not the text of its SKILL.md:\n{}", self.prompt);
        }
        assert_eq!(self.prompt.matches("(full text)\n").count(), full.len(), "{}", self.prompt);
        for id in &listed {
            assert!(self.prompt.contains(&format!("\n  - `{id}` — Apply ")), "{id} has no line:\n{}", self.prompt);
        }
        assert!(full.iter().all(|id| !listed.contains(id)), "{}", self.record);
    }
}

fn skill_file_body(id: &str) -> String {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../skills").join(id).join("SKILL.md");
    let raw = std::fs::read_to_string(&file).unwrap().replace("\r\n", "\n");
    raw.splitn(3, "---\n").nth(2).unwrap().trim().to_string()
}

fn config(summary_percent: u64) -> Value {
    json!({
        "principles_holdout_percent": summary_percent,
        "commands": {"test": "none"},
        "models": {"claude": {"generation": "sonnet", "code": "sonnet"}}
    })
}

#[test]
fn both_arms_give_the_chosen_principle_in_full_and_go_on_past_an_unreadable_skill() {
    for (percent, arm, full_count) in [(0, "full", 7), (100, "summary", 1)] {
        let project = Project::new(Some(config(percent)));
        project.add_cell("c-1", json!([CHOSEN, GHOST]));
        project.worktree();

        let dispatch = project.prepare("c-1");

        assert_eq!(dispatch.record["principles_arm"], arm);
        let full = dispatch.ids("skills_full");
        assert_eq!((full[0].as_str(), full.len()), (CHOSEN, full_count), "{arm}: {full:?}");
        assert!(dispatch.ids("skills_listed").contains(&LISTED.to_string()), "{arm}: {}", dispatch.record);
        dispatch.assert_prompt_shows_what_the_record_names();
        assert_eq!(dispatch.record["skills_missing"], json!([GHOST]), "{arm}");
        assert!(
            dispatch.prompt.contains(&format!("  - `{GHOST}` — not in this prompt: skillstation is not on PATH")),
            "{arm}: {}",
            dispatch.prompt
        );
        let warning = dispatch.envelope["warnings"][0].as_str().unwrap();
        assert!(warning.contains(GHOST), "{arm}: {warning}");
        let program = project.root.join(".bee").join("bin").join("bee");
        assert!(dispatch.prompt.contains(&*program.to_string_lossy()), "{arm}: {}", dispatch.prompt);
        assert!(dispatch.prompt.contains("principle show <id> --cell c-1`"), "{arm}: {}", dispatch.prompt);
    }
}

#[test]
fn a_load_in_a_linked_worktree_is_one_row_of_the_control_root_that_the_report_counts() {
    let project = Project::new(Some(config(100)));
    project.add_cell("c-1", json!([CHOSEN]));
    let tree = project.worktree();
    project.prepare("c-1");

    let printed = project.bee_in(&tree, &["principle", "show", LISTED, "--cell", "c-1"], "");
    let (code, _, why) = project.try_bee(&tree, &["principle", "show", "bee-principle-prove-it-work"], "");

    assert_eq!(printed.trim(), skill_file_body(LISTED));
    assert_ne!(code, 0);
    assert!(why.contains(LISTED), "{why}");
    let loads: Vec<Value> = project.log(&project.root).into_iter().filter(|row| row["source"] == "load").collect();
    assert_eq!(loads.len(), 1, "{loads:?}");
    assert_eq!(
        (&loads[0]["kind"], &loads[0]["skill"], &loads[0]["cell"]),
        (&json!("principle"), &json!(LISTED), &json!("c-1"))
    );
    assert!(loads[0]["ts"].is_string());
    assert!(project.log(&tree).is_empty());

    let delivery = project.json(&["knowledge", "report", "--json"])["principle_delivery"].clone();
    let row = |id: &str| delivery["ids"].as_array().unwrap().iter().find(|row| row["id"] == id).unwrap().clone();
    assert_eq!(row(CHOSEN), json!({"id": CHOSEN, "given": 1, "listed": 0, "loaded": 0, "loaded_no_cell": 0, "used": 0}));
    assert_eq!(row(LISTED), json!({"id": LISTED, "given": 0, "listed": 1, "loaded": 1, "loaded_no_cell": 0, "used": 0}));
}

#[test]
fn a_project_with_no_index_and_no_config_gets_the_full_texts() {
    let project = Project::new(None);
    assert!(!project.root.join("docs").exists());
    let mut arms = Vec::new();
    for id in ["n-1", "n-4"] {
        project.add_cell(id, json!([]));
        let dispatch = project.prepare(id);
        dispatch.assert_prompt_shows_what_the_record_names();
        let arm = dispatch.record["principles_arm"].as_str().unwrap().to_string();
        arms.push((arm, dispatch.ids("skills_full").len()));
        assert!(!dispatch.ids("skills_listed").is_empty(), "{}", dispatch.record);
    }
    assert!(!project.root.join(".bee/config.json").exists());
    assert_eq!(arms, [("summary".to_string(), 0), ("full".to_string(), 7)]);
}
