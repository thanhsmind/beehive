use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const ME: &str = "session-new";
const STORED: &str = "owner decides merge of alpha";
const HANDED: &str = "resume the alpha slice";
const QUESTION: &str = "keep the old address";
const OTHER_NEXT: &str = "write the beta importer";
const HOST_ENV: [&str; 4] = ["BEE_", "PASEO_", "CLAUDE_", "WAGGLEDANCE_"];

struct Project {
    _tmp: tempfile::TempDir,
    root: PathBuf,
}

fn clean(program: &str, dir: &Path) -> Command {
    let mut command = Command::new(program);
    command.current_dir(dir).stdin(Stdio::null());
    for (name, _) in std::env::vars_os() {
        if name.to_str().is_some_and(|n| HOST_ENV.iter().any(|prefix| n.starts_with(prefix))) {
            command.env_remove(name);
        }
    }
    command
}

fn text(out: &Output) -> String {
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout.clone()).unwrap()
}

fn lane(feature: &str, next: &str, more: Value) -> Value {
    let mut record = json!({
        "schema_version": "1.0", "feature": feature, "mode": "standard", "phase": "swarming",
        "approved_gates": {"context": true, "shape": true, "execution": true, "review": false},
        "next_action": next,
    });
    record.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    record
}

impl Project {
    fn new(alpha: Value) -> Project {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap().join("repo");
        let project = Project { _tmp: tmp, root };
        project.put("onboarding.json", json!({"version": 1, "completed": true}));
        project.put("config.json", json!({"commands": {"test": "make test"}}));
        project.git(&["init", "-q", "-b", "main"]);
        project.git(&["commit", "-q", "--allow-empty", "-m", "start"]);
        project.git(&["tag", "v1.0.0"]);
        project.put("state.json", lane("alpha", STORED, alpha.clone()));
        project.put("lanes/alpha.json", lane("alpha", STORED, alpha));
        project.put("lanes/beta.json", lane("beta", OTHER_NEXT, json!({})));
        project.session("session-live", Some("beta"));
        project
    }

    fn put(&self, rel: &str, value: Value) {
        let path = self.root.join(".bee").join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, value.to_string()).unwrap();
    }

    fn git(&self, args: &[&str]) -> String {
        let set = ["user.name=t", "user.email=t@example.com", "commit.gpgsign=false", "tag.gpgsign=false"];
        let out = clean("git", &self.root).args(set.iter().flat_map(|s| ["-c", s])).args(args).output().unwrap();
        text(&out).trim().to_string()
    }

    fn session(&self, id: &str, bound: Option<&str>) {
        let now = chrono::Utc::now().to_rfc3339();
        self.put(&format!("sessions/{id}.json"), json!({"id": id, "lane": bound, "started_at": now, "last_heartbeat": now}));
    }

    fn cell(&self, id: &str, feature: &str, status: &str, commit: Option<&str>) {
        self.put(&format!("cells/{id}.json"), json!({
            "id": id, "feature": feature, "title": id, "lane": "standard", "status": status, "deps": [], "files": [],
            "trace": {"behavior_change": true, "capped_at": "2026-12-30T10:00:00.000Z", "report": {"commit": commit}},
        }));
    }

    fn released(more: Value) -> Project {
        let mut alpha = json!({"merge_ready": {"since": "2026-12-30T10:00:00.000Z", "branch": "wt/alpha"}});
        alpha.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        let project = Project::new(alpha);
        project.session(ME, Some("alpha"));
        let head = project.git(&["rev-parse", "HEAD"]);
        project.cell("alpha-1", "alpha", "capped", Some(&head));
        project
    }

    fn handoff(&self) {
        self.put("HANDOFF.json", json!({
            "kind": "pause", "feature": "alpha", "phase": "swarming", "mode": "standard",
            "next_action": HANDED, "written_at": "2026-12-31T10:00:00.000Z",
        }));
    }

    fn hook(&self, name: &str, source: &str, worker: bool) -> String {
        let payload = json!({"session_id": ME, "cwd": self.root, "source": source, "prompt": "which SHA is released?"});
        let mut command = clean(env!("CARGO_BIN_EXE_bee"), &self.root);
        command.args(["hook", name]).env("WAGGLEDANCE_ROLE", "leader");
        if worker {
            command.env("BEE_HERDING_WORKER", "1");
        }
        let mut child =
            command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        child.stdin.take().unwrap().write_all(payload.to_string().as_bytes()).unwrap();
        text(&child.wait_with_output().unwrap())
    }

    fn orient(&self) -> Value {
        let mut command = clean(env!("CARGO_BIN_EXE_bee"), &self.root);
        let out = command.args(["orient", "--json"]).env("BEE_SESSION_ID", ME).output().unwrap();
        serde_json::from_str(&text(&out)).unwrap()
    }
}

fn holds(out: &str, wanted: &[&str], unwanted: &[&str]) {
    for w in wanted {
        assert!(out.contains(w), "{w:?} is missing in:\n{out}");
    }
    for u in unwanted {
        assert!(!out.contains(u), "{u:?} must not be in:\n{out}");
    }
}

#[test]
fn a_released_merge_wait_is_settled_on_each_surface() {
    let project = Project::released(json!({}));
    let orient = project.orient();
    assert_eq!(orient["next"]["standing"], "settled");
    assert_eq!(orient["next"]["stored"], STORED);
    holds(orient["next"]["action"].as_str().unwrap(), &["alpha", "v1.0.0"], &[STORED]);
    holds(&project.hook("session-init", "startup", false), &["merge wait is over", "v1.0.0"], &[STORED]);
    holds(&project.hook("prompt-context", "", false), &["merge wait is over", "v1.0.0"], &[STORED]);
}

#[test]
fn a_cell_with_no_commit_needs_a_check_and_is_never_settled() {
    let project = Project::released(json!({}));
    project.cell("alpha-2", "alpha", "capped", None);
    assert_eq!(project.orient()["next"]["standing"], "unverified");
    for (name, source) in [("session-init", "startup"), ("prompt-context", "")] {
        holds(&project.hook(name, source, false), &["needs a check", "alpha-2", STORED], &["merge wait is over"]);
    }
}

#[test]
fn a_settled_wait_hides_no_question_handoff_debt_or_gate() {
    let project = Project::released(json!({
        "waiting_on": {"kind": "question", "subject": QUESTION, "asked_at": "2027-01-01T10:00:00.000Z", "session": "s"},
        "approved_gates": {"context": true, "shape": false, "execution": true, "review": false},
    }));
    project.handoff();
    let orient = project.orient();
    assert_eq!(orient["next"]["standing"], "settled");
    holds(&orient["work"]["blockers"].to_string(), &["pending handoff", QUESTION, "scribing debt: 1"], &[]);
    let block = project.hook("session-init", "startup", false);
    holds(&block, &["merge wait is over", QUESTION, HANDED, "alpha-1"], &[]);
    let prompt = project.hook("prompt-context", "", false);
    holds(&prompt, &["merge wait is over", "present it and WAIT", "gate pending: shape"], &[]);
}

#[test]
fn a_session_with_no_task_gets_the_text_of_no_other_session() {
    let project = Project::new(json!({}));
    project.handoff();
    project.cell("beta-1", "beta", "capped", None);
    let block = project.hook("session-init", "startup", false);
    holds(&block, &["no task is bound", "state handoff show", "upkeep due"], &[STORED, HANDED, OTHER_NEXT, "beta"]);
    let prompt = project.hook("prompt-context", "", false);
    holds(&prompt, &["no task is bound"], &[STORED, HANDED, OTHER_NEXT, "beta"]);
    assert_eq!(prompt.trim().lines().count(), 1, "{prompt}");
    let capsule = project.hook("session-init", "compact", false);
    holds(&capsule, &["this record is somebody else's"], &[STORED, OTHER_NEXT, "Gate pending"]);
}

#[test]
fn a_session_with_a_task_gets_the_handoff_and_debt_of_that_feature_only() {
    let project = Project::new(json!({}));
    project.session(ME, Some("alpha"));
    project.handoff();
    project.cell("alpha-1", "alpha", "capped", None);
    project.cell("beta-1", "beta", "capped", None);
    let block = project.hook("session-init", "startup", false);
    holds(&block, &["Feature: alpha", HANDED, "alpha-1"], &["beta-1", OTHER_NEXT]);
}

#[test]
fn a_compacted_session_gets_the_request_of_its_own_lane() {
    let project = Project::new(json!({}));
    project.session(ME, Some("beta"));
    project.put("intent/alpha.json", json!({"request": "build the alpha feed", "acceptance": "done"}));
    project.put("intent/beta.json", json!({"request": "build the beta importer", "acceptance": "done"}));
    let capsule = project.hook("session-init", "compact", false);
    holds(&capsule, &["build the beta importer"], &["build the alpha feed"]);
}

#[test]
fn the_prompt_asks_for_a_request_only_when_the_own_lane_has_none() {
    let project = Project::new(json!({}));
    project.session(ME, Some("beta"));
    project.put("intent/alpha.json", json!({"request": "build the alpha feed", "acceptance": "done"}));
    holds(&project.hook("prompt-context", "", false), &["NO INTENT ANCHOR", "feature=beta"], &[]);
    project.put("intent/beta.json", json!({"request": "build the beta importer", "acceptance": "done"}));
    holds(&project.hook("prompt-context", "", false), &[], &["NO INTENT ANCHOR"]);
}

#[test]
fn a_question_ends_with_a_prompt_of_its_own_task_and_stays_for_any_other() {
    let question = json!({"kind": "question", "subject": QUESTION, "asked_at": chrono::Utc::now().to_rfc3339(), "session": "session-live"});
    for (bound, stays) in [(None, true), (Some("beta"), true), (Some("alpha"), false)] {
        let project = Project::new(json!({"waiting_on": question.clone()}));
        project.session(ME, bound);
        project.hook("prompt-context", "", false);
        let state = std::fs::read_to_string(project.root.join(".bee/state.json")).unwrap();
        assert_eq!(state.contains(QUESTION), stays, "{bound:?}: {state}");
    }
}

#[test]
fn a_worker_boots_with_the_peer_text_and_nothing_else() {
    let project = Project::new(json!({}));
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(3).unwrap().join("bee/prompts/peer-boot.md");
    assert_eq!(project.hook("session-init", "startup", true), std::fs::read_to_string(source).unwrap());
}
