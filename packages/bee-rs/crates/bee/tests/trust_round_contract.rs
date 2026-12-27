#![cfg(unix)]

use serde_json::{json, Value};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const PAGES: &str = ".bee/verify/verify-app/features";
const NO_LAZY: &[(&str, &str)] = &[("GIT_NO_LAZY_FETCH", "1")];
type Env<'a> = &'a [(&'a str, &'a str)];

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").args(args).current_dir(dir).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn head(dir: &Path) -> String {
    git(dir, &["rev-parse", "HEAD"])
}

fn save(dir: &Path, name: &str, body: impl AsRef<[u8]>) {
    let path = dir.join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, body).unwrap();
}

fn commit(dir: &Path, what: &str) -> String {
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "--allow-empty", "-m", what]);
    head(dir)
}

fn build(dir: &Path, text: &str) -> String {
    save(dir, "app.txt", text);
    commit(dir, text)
}

fn value(word: &str) -> Value {
    json!({"id": "value", "method": "command", "run": "cat app.txt", "expect": [{"contains": word}], "cost": {"secs": 2, "starts": []}})
}

fn page(checks: &[Value]) -> String {
    let block = json!({"paths": ["app.txt"], "behaviors": [{"id": "send", "line": "Send button", "risk": "low", "checks": checks}]});
    format!("# Api\n\n## How to get to it\n\n- Send button\n\n```json bee-map\n{block}\n```\n")
}

fn map(dir: &Path, word: &str) -> String {
    save(dir, &format!("{PAGES}/api.md"), page(&[value(word)]));
    commit(dir, &format!("map {word}"))
}

fn config(mode: &str, more: Value) -> String {
    let mut all = json!({"commands": {"test": "test -f app.txt"}, "uat_stop": "off", "acceptance": {"mode": mode}});
    for (key, value) in more.as_object().unwrap() {
        all[key] = value.clone();
    }
    all.to_string()
}

fn identity(dir: &Path) {
    git(dir, &["config", "user.email", "verifier@example.invalid"]);
    git(dir, &["config", "user.name", "verifier"]);
}

struct Lab {
    _tmp: tempfile::TempDir,
    base: PathBuf,
    root: PathBuf,
}

struct Seen {
    affected: Value,
    full: Value,
    verdict: Value,
}

impl Seen {
    fn words(&self) -> [&str; 3] {
        [self.affected["conclusion"].as_str().unwrap_or("none"), self.full["conclusion"].as_str().unwrap_or("none"), self.verdict["verification"].as_str().unwrap_or("none")]
    }

    fn said(&self) -> [String; 3] {
        [self.affected["reasons"].to_string(), self.full["reasons"].to_string(), self.verdict["map_gaps"].to_string()]
    }
}

impl Lab {
    fn at(mode: &str, branch: &str) -> Lab {
        let tmp = tempfile::tempdir().unwrap();
        let base = tmp.path().canonicalize().unwrap();
        let root = base.join("repo");
        save(&root, "journeys/replay.sh", "printf 'seen\\n' > \"$BEE_ACCEPTANCE_EVIDENCE/note.txt\"\ncat \"$REPLAY_LINES\" >> \"$BEE_ACCEPTANCE_RESULTS\"\n");
        save(&root, ".bee/onboarding.json", r#"{"version":1,"completed":true}"#);
        save(&root, ".bee/config.json", config(mode, json!({})));
        save(&root, ".gitignore", ".bee/*\n!.bee/config.json\n!.bee/onboarding.json\n!.bee/verify/\n");
        save(&root, "app.txt", "seed");
        git(&root, &["init", "-q", "-b", branch]);
        identity(&root);
        commit(&root, "first");
        Lab { _tmp: tmp, base, root }
    }

    fn new(mode: &str) -> Lab {
        let lab = Lab::at(mode, "main");
        map(&lab.root, "seed");
        lab
    }

    fn weak_x(mode: &str) -> Lab {
        let lab = Lab::new(mode);
        git(&lab.root, &["checkout", "-q", "-b", "x"]);
        map(&lab.root, "bro");
        lab
    }

    fn clone_of(self, filter: &str) -> Lab {
        git(&self.root, &["checkout", "-q", "main"]);
        git(&self.root, &["config", "uploadpack.allowFilter", "true"]);
        git(&self.root, &["config", "uploadpack.allowAnySHA1InWant", "true"]);
        let root = self.base.join("part");
        git(&self.base, &["clone", "-q", &format!("--filter={filter}"), "-b", "x", &format!("file://{}", self.root.display()), root.to_str().unwrap()]);
        identity(&root);
        git(&root, &["branch", "--no-track", "main", "origin/main"]);
        Lab { root, ..self }
    }

    fn reach(&self, there: bool) {
        let name = if there { "repo" } else { "gone" };
        git(&self.root, &["remote", "set-url", "origin", &format!("file://{}", self.base.join(name).display())]);
    }

    fn output(&self, dir: &Path, args: &[&str], env: Env) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_bee"));
        for (name, _) in std::env::vars_os() {
            let name = name.to_string_lossy().into_owned();
            if ["BEE_", "PASEO_", "PI_", "GIT_", "REPLAY_"].iter().any(|prefix| name.starts_with(prefix)) {
                command.env_remove(name);
            }
        }
        let lines = self.base.join("lines.jsonl");
        command.args(args).current_dir(dir).env("BEEHIVE_CONFIG_DIR", self.base.join("global")).env("REPLAY_LINES", lines).envs(env.iter().copied()).output().unwrap()
    }

    fn text(&self, dir: &Path, args: &[&str], env: Env) -> (i32, String) {
        let out = self.output(dir, args, env);
        (out.status.code().unwrap_or(-1), format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
    }

    fn json(&self, dir: &Path, args: &[&str], env: Env) -> Value {
        let (_, text) = self.text(dir, args, env);
        serde_json::from_str(text.trim()).unwrap_or_else(|_| {
            let out = self.output(dir, args, env);
            serde_json::from_str(String::from_utf8_lossy(&out.stdout).trim()).unwrap_or_else(|_| json!({"no_json": text}))
        })
    }

    fn tree(&self) -> PathBuf {
        let (code, text) = self.text(&self.root, &["worktree", "new", "--feature", "demo"], &[]);
        assert_eq!(code, 0, "{text}");
        self.base.join(format!("{}--wt--demo", self.root.file_name().unwrap().to_str().unwrap()))
    }

    fn lock(&self) {
        let cases = json!([{"feature": "demo", "paths": ["**"], "entry_points": [{"id": "main", "line": "Read the result", "cases": ["one"]}]}]);
        let plan = json!({
            "schema": "bee-acceptance-plan/1", "request_id": "req-1", "project": "sample", "goal_id": "goal-1", "task_id": "task-1", "feature": "demo", "profile": "code",
            "goal": "A caller gets the right decision for one exact build", "author": "verifier-1",
            "criteria": [{"criterion_id": "AC-01", "text": "The first result is right", "required": true, "evidence_kind": "e2e", "cases": ["one"]}],
            "scope": cases, "harness": ["journeys"], "uat_required": false,
            "journeys": [{"id": "J1", "command": "sh journeys/replay.sh", "covers": ["AC-01"], "timeout_secs": 60}],
        });
        save(&self.base, "plan.json", plan.to_string());
        let (code, text) = self.text(&self.root, &["verdict", "plan", "lock", "--file", self.base.join("plan.json").to_str().unwrap(), "--json"], &[]);
        assert_eq!(code, 0, "{text}");
    }

    fn submit(&self, sha: &str) {
        let (code, text) = self.text(&self.root, &["verdict", "submit", "--request-id", "req-1", "--revision", sha, "--worker", "worker-1", "--json"], &[]);
        assert_eq!(code, 0, "{text}");
        let line = json!({"case": "one", "outcome": "pass", "expected": "right", "actual": "right", "evidence": ["note.txt"], "reproduce": "sh journeys/replay.sh"});
        save(&self.base, "lines.jsonl", format!("{line}\n"));
        let (code, text) = self.text(&self.root, &["verdict", "run", "--request-id", "req-1", "--revision", sha, "--json"], &[]);
        assert_eq!(code, 0, "{text}");
    }

    fn affected(&self, dir: &Path, base: &str, env: Env) -> Value {
        self.json(dir, &["verify", "affected", "--json", "--fresh", "--base", base, "--with-full-tests", "no test map"], env)
    }

    fn full(&self, dir: &Path, env: Env) -> Value {
        self.json(dir, &["verify", "full", "--json", "--fresh"], env)
    }

    fn decide(&self, env: Env) -> Value {
        self.json(&self.root, &["verdict", "decide", "--request-id", "req-1", "--json"], env)
    }

    fn show(&self) -> Value {
        self.json(&self.root, &["verdict", "show", "--request-id", "req-1", "--json"], &[])
    }

    fn see(&self, dir: &Path, base: &str, env: Env) -> Seen {
        Seen { affected: self.affected(dir, base, env), full: self.full(dir, env), verdict: self.decide(env) }
    }

    fn merge(&self, env: Env) -> (i32, String) {
        let id = format!("{}--wt--demo", self.root.file_name().unwrap().to_str().unwrap());
        self.text(&self.root, &["worktree", "merge", "--id", &id, "--detached", "--no-cleanup"], env)
    }

    fn refused(&self, env: Env) -> String {
        let before = head(&self.root);
        let (code, text) = self.merge(env);
        assert!(code != 0 && text.contains("WORKTREE_MERGE_ACCEPTANCE"), "{code}: {text}");
        assert_eq!(head(&self.root), before, "{text}");
        text
    }

    fn tested(&self, dir: &Path) {
        let (code, text) = self.text(dir, &["test"], &[]);
        assert_eq!(code, 0, "{text}");
    }

    fn baseline(&self) -> Value {
        self.json(&self.root, &["verify", "map", "--json"], &[])["baseline"].clone()
    }

    fn upkeep(&self) -> String {
        self.text(&self.root, &["upkeep", "due"], &[]).1
    }
}

fn reasons(verdict: &Value) -> String {
    verdict["reasons"].to_string()
}

fn duties(verdict: &Value) -> Vec<String> {
    let rows = verdict["duties"].as_array().into_iter().flatten();
    rows.map(|d| format!("{} {}", d["check"].as_str().unwrap(), d["state"].as_str().unwrap())).collect()
}

fn lose(dir: &Path, rev_path: &str) {
    let blob = git(dir, &["rev-parse", rev_path]);
    let common = git(dir, &["rev-parse", "--path-format=absolute", "--git-common-dir"]);
    let object = Path::new(&common).join("objects").join(&blob[..2]).join(&blob[2..]);
    std::fs::remove_file(&object).unwrap();
}

#[test]
fn a_partial_clone_out_of_reach_merges_no_broken_build_and_tells_the_truth_in_reach() {
    for (what, env) in [("no remote", &[][..]), ("no lazy fetch", NO_LAZY)] {
        let p = Lab::weak_x("enforce").clone_of("blob:none");
        p.reach(what != "no remote");
        let tree = p.tree();
        p.lock();
        let broken = build(&tree, "broken");
        p.tested(&tree);
        if what == "no remote" {
            p.submit(&broken);
        }
        let main = git(&p.root, &["rev-parse", "main"]);
        if what == "no remote" {
            let seen = p.see(&tree, "x", env);
            assert_eq!(seen.words(), ["unverified"; 3], "{what}: {:?}", seen.said());
            for said in seen.said() {
                assert!(said.contains(&format!("git cannot read {PAGES}/api.md at {main}")), "{what}: {said}");
            }
            assert!(p.refused(env).contains("commit_unreadable"));
            p.reach(true);
        } else {
            let report = p.affected(&tree, "x", env);
            let full = p.full(&tree, env);
            assert_eq!((report["conclusion"].as_str(), full["conclusion"].as_str()), (Some("unverified"), Some("unverified")), "{report}");
            p.submit(&broken);
        }
        let seen = p.see(&tree, "x", &[]);
        assert_eq!(seen.words(), ["rejected"; 3], "{what}: {:?}", seen.said());
        p.refused(&[]);
    }
}

#[test]
fn a_partial_clone_with_no_lazy_fetch_refuses_at_the_verdict_and_the_door_too() {
    let p = Lab::weak_x("enforce").clone_of("blob:none");
    p.reach(false);
    let tree = p.tree();
    p.lock();
    let broken = build(&tree, "broken");
    p.tested(&tree);
    p.submit(&broken);
    p.reach(true);
    let seen = p.see(&tree, "x", NO_LAZY);
    assert_eq!(seen.words(), ["unverified"; 3], "{:?}", seen.said());
    p.refused(NO_LAZY);
}

#[test]
fn a_right_build_in_a_partial_clone_is_verified_and_merged_when_the_remote_is_in_reach_again() {
    let p = Lab::new("enforce");
    git(&p.root, &["checkout", "-q", "-b", "x"]);
    save(&p.root, ".bee/config.json", config("enforce", json!({"note": "x"})));
    commit(&p.root, "a note");
    let p = p.clone_of("blob:none");
    p.reach(false);
    let tree = p.tree();
    p.lock();
    let right = build(&tree, "seed and more");
    p.tested(&tree);
    p.submit(&right);
    let seen = p.see(&tree, "x", &[]);
    assert_eq!(seen.words(), ["unverified"; 3], "{:?}", seen.said());
    p.refused(&[]);
    p.reach(true);
    let seen = p.see(&tree, "x", &[]);
    assert_eq!(seen.words(), ["verified"; 3], "{:?}", seen.said());
    let (code, text) = p.merge(&[]);
    assert_eq!(code, 0, "{text}");
}

#[test]
fn one_checkout_of_a_partial_clone_gives_no_false_verified() {
    for (filter, env) in [("blob:none", &[][..]), ("blob:none", NO_LAZY), ("tree:0", &[][..]), ("tree:0", NO_LAZY)] {
        let p = Lab::weak_x("enforce").clone_of(filter);
        p.reach(false);
        p.lock();
        let broken = build(&p.root, "broken");
        p.submit(&broken);
        p.reach(!env.is_empty());
        let seen = p.see(&p.root, "x", env);
        assert!(!seen.words().contains(&"verified"), "{filter}: {:?}", seen.said());
        assert_eq!(seen.verdict["verification"], "unverified", "{:#}", seen.verdict);
        p.reach(true);
        let seen = p.see(&p.root, "HEAD~1", &[]);
        assert_eq!(seen.words(), ["rejected"; 3], "{filter}: {:?}", seen.said());
    }
}

#[test]
fn a_treeless_clone_out_of_reach_merges_no_broken_build() {
    let p = Lab::weak_x("enforce").clone_of("tree:0");
    p.reach(false);
    let tree = p.tree();
    p.lock();
    let broken = build(&tree, "broken");
    p.tested(&tree);
    p.submit(&broken);
    let seen = p.see(&tree, "HEAD~1", &[]);
    assert!(!seen.words().contains(&"verified"), "{:?}", seen.said());
    assert_eq!(seen.verdict["verification"], "unverified", "{:#}", seen.verdict);
    p.refused(&[]);
    p.reach(true);
    assert_eq!(p.see(&tree, "x", &[]).words(), ["rejected"; 3]);
    p.refused(&[]);
}

fn one_part_lost(what: &str) -> (Lab, PathBuf, String) {
    let p = Lab::at("enforce", "main");
    let same = json!({"id": "same", "method": "command", "run": "cat app.txt", "expect": [{"same_as": "expected.txt"}], "cost": {"secs": 2, "starts": []}});
    let gate = json!({"verify": {"required": [{"id": "gate", "run": "cat app.txt", "expect": [{"contains": "seed"}], "stage": "affected", "cost": {"secs": 2, "starts": []}}]}});
    let write = |dir: &Path, strong: bool| {
        let of = |part: &str| strong || part != what;
        save(dir, &format!("{PAGES}/api.md"), page(&match what {
            "expected" => vec![value("bro"), same.clone()],
            _ => vec![value(if strong && what == "page" { "seed" } else { "bro" })],
        }));
        save(dir, "expected.txt", if of("expected") { "bro seed" } else { "broken" });
        save(dir, ".bee/config.json", config("enforce", if strong && what == "config" { gate.clone() } else { json!({}) }));
        save(dir, "package.json", json!({"name": if of("manifest") { "strong" } else { "weak" }}).to_string());
        save(dir, "app.txt", "bro seed");
        commit(dir, what)
    };
    let strong = write(&p.root, true);
    git(&p.root, &["checkout", "-q", "-b", "x"]);
    write(&p.root, false);
    let name = match what {
        "page" => format!("{PAGES}/api.md"),
        "expected" => "expected.txt".to_string(),
        "config" => ".bee/config.json".to_string(),
        _ => "package.json".to_string(),
    };
    let tree = p.tree();
    p.lock();
    lose(&p.root, &format!("{strong}:{name}"));
    (p, tree, format!("git cannot read {name} at {strong}"))
}

#[test]
fn each_part_of_the_base_that_git_cannot_read_is_named_alone_and_merges_nothing() {
    for what in ["page", "expected", "config", "manifest"] {
        let (p, tree, wanted) = one_part_lost(what);
        let sha = build(&tree, if what == "manifest" { "bro seed too" } else { "broken" });
        p.tested(&tree);
        p.submit(&sha);
        let seen = p.see(&tree, "x", &[]);
        for said in seen.said() {
            assert!(said.contains(&wanted), "{what}: {said}");
        }
        assert_eq!(seen.words(), ["unverified"; 3], "{what}: {:?}", seen.said());
        assert!(reasons(&seen.verdict).contains("commit_unreadable"), "{what}: {:#}", seen.verdict);
        p.refused(&[]);
    }
}

struct Caller {
    name: &'static str,
    value: String,
}

fn callers(p: &Lab, sha: &str) -> Vec<Caller> {
    let empty = p.base.join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    let bare = p.base.join("bare.git");
    git(&p.base, &["clone", "-q", "--bare", p.root.to_str().unwrap(), bare.to_str().unwrap()]);
    save(&p.base, "shallow", format!("{sha}\n"));
    save(&p.base, "grafts", format!("{sha}\n"));
    let weak = git(&p.root, &["rev-parse", "x"]);
    let main = git(&p.root, &["rev-parse", "main"]);
    git(&p.root, &["update-ref", &format!("refs/weaker/{main}"), &weak]);
    let of = |name, value: &Path| Caller { name, value: value.to_str().unwrap().to_string() };
    let objects = p.root.join(".git/objects");
    vec![
        of("GIT_DIR", &bare),
        of("GIT_WORK_TREE", &empty),
        of("GIT_OBJECT_DIRECTORY", &empty),
        of("GIT_ALTERNATE_OBJECT_DIRECTORIES", &objects),
        of("GIT_SHALLOW_FILE", &p.base.join("shallow")),
        of("GIT_GRAFT_FILE", &p.base.join("grafts")),
        Caller { name: "GIT_REPLACE_REF_BASE", value: "refs/weaker/".to_string() },
    ]
}

#[test]
fn no_variable_of_the_caller_takes_a_duty_away_or_opens_the_door() {
    let p = Lab::weak_x("enforce");
    let tree = p.tree();
    p.lock();
    let broken = build(&tree, "broken");
    p.tested(&tree);
    p.submit(&broken);
    assert_eq!(p.see(&tree, "x", &[]).words(), ["rejected"; 3]);
    for caller in callers(&p, &broken) {
        let env = &[(caller.name, caller.value.as_str())][..];
        let seen = p.see(&tree, "x", env);
        assert_eq!(seen.words(), ["rejected"; 3], "{}: {:?}", caller.name, seen.said());
        p.refused(env);
    }
}

#[test]
fn with_no_run_before_it_a_verdict_under_a_variable_of_the_caller_still_misses_the_duty() {
    let p = Lab::weak_x("enforce");
    let tree = p.tree();
    p.lock();
    let broken = build(&tree, "broken");
    p.tested(&tree);
    p.submit(&broken);
    let plain = duties(&p.decide(&[]));
    assert_eq!(plain, ["value missing", "value@base missing"]);
    for caller in callers(&p, &broken) {
        let env = &[(caller.name, caller.value.as_str())][..];
        let verdict = p.decide(env);
        assert_eq!((verdict["verification"].as_str(), duties(&verdict)), (Some("unverified"), plain.clone()), "{}: {verdict:#}", caller.name);
        p.refused(env);
    }
}

#[test]
fn a_right_build_is_merged_under_each_variable_of_the_caller() {
    for at in 0..7 {
        let p = Lab::new("enforce");
        git(&p.root, &["branch", "x"]);
        let tree = p.tree();
        p.lock();
        let right = build(&tree, "seed and more");
        p.tested(&tree);
        p.submit(&right);
        let caller = callers(&p, &right).remove(at);
        let env = &[(caller.name, caller.value.as_str())][..];
        assert_eq!(p.see(&tree, "main", env).words(), ["verified"; 3], "{}", caller.name);
        let (code, text) = p.merge(env);
        assert_eq!(code, 0, "{}: {text}", caller.name);
        git(&p.root, &["merge-base", "--is-ancestor", &right, "main"]);
        assert_eq!(p.show()["verification"], "verified", "{}", caller.name);
    }
}

fn not_text(word: &str) -> Vec<u8> {
    let mut bytes = page(&[value(word)]).into_bytes();
    bytes.extend(b"\ncaf\xe9\n");
    bytes
}

#[test]
fn a_page_that_is_not_text_at_the_candidate_loses_no_duty_of_main() {
    let p = Lab::new("enforce");
    let tree = p.tree();
    p.lock();
    save(&tree, &format!("{PAGES}/api.md"), not_text("bro"));
    let broken = build(&tree, "broken");
    p.tested(&tree);
    p.submit(&broken);
    let seen = p.see(&tree, "main", &[]);
    assert!(!seen.words().contains(&"verified"), "{:?}", seen.said());
    p.refused(&[]);
}

#[test]
fn what_is_truly_absent_is_not_called_unreadable() {
    for what in ["no map", "no config", "no manifest", "new files", "no page at main"] {
        let p = Lab::at("enforce", "main");
        if !["no map", "no page at main"].contains(&what) {
            map(&p.root, "seed");
        }
        if what == "no config" {
            git(&p.root, &["rm", "-q", "--cached", ".bee/config.json"]);
            save(&p.root, ".gitignore", ".bee/*\n!.bee/onboarding.json\n!.bee/verify/\n");
            commit(&p.root, "the config is not kept in git");
        }
        let tree = p.tree();
        p.lock();
        if what == "new files" {
            save(&tree, "package.json", "{\"name\": \"new\"}");
            save(&tree, "expected.txt", "seed and more");
            let same = json!({"id": "same", "method": "command", "run": "cat app.txt", "expect": [{"same_as": "expected.txt"}], "cost": {"secs": 2, "starts": []}});
            save(&tree, &format!("{PAGES}/api.md"), page(&[value("seed"), same]));
        }
        if what == "no page at main" {
            map(&tree, "seed");
        }
        let right = build(&tree, "seed and more");
        p.tested(&tree);
        p.submit(&right);
        let seen = p.see(&tree, "main", &[]);
        let (code, text) = p.merge(&[]);
        for said in seen.said() {
            assert!(!said.contains("cannot read"), "{what}: {said}");
        }
        assert_eq!((seen.verdict["verification"].as_str(), code), (Some("verified"), 0), "{what}: {:#} {text}", seen.verdict);
    }
}

fn remote(p: &Lab) -> PathBuf {
    let bare = p.base.join("origin.git");
    git(&p.base, &["init", "-q", "--bare", "-b", "main", bare.to_str().unwrap()]);
    git(&p.root, &["remote", "add", "origin", bare.to_str().unwrap()]);
    git(&p.root, &["push", "-q", "origin", "main"]);
    bare
}

#[test]
fn a_full_run_on_main_is_verified_and_gives_the_baseline_and_a_failed_one_is_not() {
    for (pushed, right) in [(false, true), (true, true), (false, false), (true, false)] {
        let p = Lab::new("enforce");
        save(&p.root, ".bee/verify/verify-app/SKILL.md", "---\nname: verify-app\n---\n");
        commit(&p.root, "a driver");
        if pushed {
            remote(&p);
        }
        assert!(p.upkeep().contains("never_run"));
        let mut sha = head(&p.root);
        if !right {
            sha = build(&p.root, "broken");
            if pushed {
                git(&p.root, &["push", "-q", "origin", "main"]);
            }
        }
        let report = p.full(&p.root, &[]);
        let baseline = p.baseline();
        if right {
            assert_eq!((report["conclusion"].as_str(), baseline["commit"].as_str()), (Some("verified"), Some(sha.as_str())), "{report}");
            assert!(!p.upkeep().contains("never_run"));
        } else {
            assert_eq!(report["conclusion"], "rejected", "{report}");
            assert_ne!(baseline["source"], "record", "{baseline}");
            assert!(p.upkeep().contains("never_run"), "{}", p.upkeep());
        }
    }
}

#[test]
fn a_full_run_on_a_branch_keeps_the_base_of_main() {
    for (name, word, text, wanted) in [("right", "seed", "seed and more", "verified"), ("weaker map", "bro", "broken", "rejected"), ("weaker map, still right", "bro", "bro seed", "unverified")] {
        let p = Lab::new("enforce");
        git(&p.root, &["checkout", "-q", "-b", "next"]);
        map(&p.root, word);
        build(&p.root, text);
        let report = p.full(&p.root, &[]);
        assert_eq!(report["conclusion"], wanted, "{name}: {report}");
        assert!(!report["trusted_base"].as_array().unwrap().is_empty(), "{report}");
    }
}

#[test]
fn a_full_run_on_main_counts_as_no_pass_for_a_verdict_or_the_door() {
    for text in ["broken", "bro seed"] {
        let p = Lab::weak_x("enforce");
        let tree = p.tree();
        p.lock();
        let sha = build(&tree, text);
        p.tested(&tree);
        git(&p.root, &["branch", "-f", "main", &sha]);
        p.full(&tree, &[]);
        p.submit(&sha);
        let verdict = p.decide(&[]);
        assert_eq!(verdict["verification"], "unverified", "{verdict:#}");
        assert!(reasons(&verdict).contains("target_unreadable"), "{verdict:#}");
        p.refused(&[]);
    }
}

#[test]
fn a_full_run_on_main_after_the_merge_lifts_no_open_verdict() {
    let p = Lab::weak_x("observe");
    p.lock();
    let broken = build(&p.root, "broken");
    p.submit(&broken);
    git(&p.root, &["checkout", "-q", "main"]);
    git(&p.root, &["merge", "-q", "--ff-only", "x"]);
    assert_eq!(p.full(&p.root, &[])["conclusion"], "rejected");
    let verdict = p.decide(&[]);
    assert_ne!(verdict["verification"], "verified", "{verdict:#}");
}

fn strip(p: &Lab) {
    for file in ["verdict-events.jsonl", "verdicts.jsonl"] {
        let path = p.root.join(".bee").join(file);
        let rows: String = std::fs::read_to_string(&path)
            .unwrap()
            .lines()
            .map(|line| {
                let mut row: Value = serde_json::from_str(line).unwrap();
                row.as_object_mut().unwrap().remove("default_bases");
                format!("{row}\n")
            })
            .collect();
        std::fs::write(path, rows).unwrap();
    }
}

fn stays(p: &Lab, what: &str) {
    for _ in 0..2 {
        let (shown, decided) = (p.show(), p.decide(&[]));
        assert_eq!((shown["verification"].as_str(), decided["verification"].as_str()), (Some("verified"), Some("verified")), "{what}: {decided:#}");
    }
}

#[test]
fn a_right_verdict_stays_after_a_real_merge_and_push_of_one_checkout() {
    for (pushed, with_commit) in [(false, false), (true, false), (true, true)] {
        let p = Lab::new("enforce");
        if pushed {
            remote(&p);
        }
        git(&p.root, &["checkout", "-q", "-b", "next"]);
        p.lock();
        let right = build(&p.root, "seed and more");
        p.submit(&right);
        assert_eq!(p.see(&p.root, "main", &[]).words(), ["verified"; 3]);
        git(&p.root, &["checkout", "-q", "main"]);
        git(&p.root, if with_commit { &["merge", "-q", "--no-ff", "-m", "merge", "next"][..] } else { &["merge", "-q", "--ff-only", "next"][..] });
        stays(&p, &format!("pushed {pushed}, merge commit {with_commit}, before the push"));
        if pushed {
            git(&p.root, &["push", "-q", "origin", "main"]);
            git(&p.root, &["branch", "-d", "next"]);
        }
        stays(&p, &format!("pushed {pushed}, merge commit {with_commit}, at the end"));
        strip(&p);
        let old = p.decide(&[]);
        assert_eq!(old["verification"], "unverified", "{old:#}");
    }
}

fn right_x() -> Lab {
    let p = Lab::new("enforce");
    git(&p.root, &["checkout", "-q", "-b", "x"]);
    build(&p.root, "seed on x");
    p
}

#[test]
fn a_right_verdict_of_a_submit_beside_x_stays_after_the_merge() {
    for by_bee in [true, false] {
        let p = right_x();
        let tree = p.tree();
        p.lock();
        let right = build(&tree, "seed and more");
        p.tested(&tree);
        p.submit(&right);
        assert_eq!(p.see(&tree, "x", &[]).words(), ["verified"; 3]);
        if by_bee {
            git(&p.root, &["checkout", "-q", "main"]);
        }
        let (code, text) = p.merge(&[]);
        assert_eq!(code, 0, "{text}");
        if !by_bee {
            git(&p.root, &["checkout", "-q", "main"]);
            git(&p.root, &["merge", "-q", "--ff-only", "x"]);
        }
        stays(&p, &format!("submit beside x, bee merges into main {by_bee}"));
    }
}

#[test]
fn a_usual_worktree_flow_stays_verified_and_a_weak_base_beside_x_stands_for_nothing() {
    let p = Lab::new("enforce");
    let tree = p.tree();
    p.lock();
    let right = build(&tree, "seed and more");
    p.tested(&tree);
    p.submit(&right);
    assert_eq!(p.see(&tree, "main", &[]).words(), ["verified"; 3]);
    let (code, text) = p.merge(&[]);
    assert_eq!(code, 0, "{text}");
    stays(&p, "the usual flow");
    strip(&p);
    stays(&p, "the usual flow, rows of the old form");

    let p = Lab::weak_x("enforce");
    git(&p.root, &["branch", "-m", "main", "trunk"]);
    p.lock();
    let broken = build(&p.root, "broken");
    p.submit(&broken);
    git(&p.root, &["branch", "main", &broken]);
    let verdict = p.decide(&[]);
    assert_ne!(verdict["verification"], "verified", "{verdict:#}");
    git(&p.root, &["checkout", "-q", "main"]);
    let verdict = p.decide(&[]);
    assert!(verdict["verification"] != "verified" && reasons(&verdict).contains("target_unreadable"), "{verdict:#}");
}

#[test]
fn a_broken_build_gains_nothing_after_its_merge_in_each_flow() {
    for detour in ["x", "main", "both"] {
        let p = Lab::weak_x("enforce");
        let tree = p.tree();
        p.lock();
        if detour == "main" {
            git(&p.root, &["checkout", "-q", "main"]);
        }
        let broken = build(&tree, "broken");
        p.submit(&broken);
        assert_ne!(p.decide(&[])["verification"], "verified");
        git(&p.root, &["checkout", "-q", "main"]);
        if detour == "both" {
            assert_ne!(p.decide(&[])["verification"], "verified");
        }
        git(&p.root, &["merge", "-q", "--ff-only", &broken]);
        let before = p.decide(&[]);
        let full = p.full(&p.root, &[]);
        let affected = p.affected(&p.root, "HEAD~1", &[]);
        assert_eq!((full["conclusion"].as_str(), affected["conclusion"].as_str()), (Some("rejected"), Some("rejected")), "{detour}: {full}");
        let after = p.decide(&[]);
        assert!(before["verification"] != "verified" && after["verification"] != "verified", "{after:#}");
    }
}

#[test]
fn a_new_weak_branch_with_the_other_name_takes_no_duty_away() {
    for (default, other) in [("main", "master"), ("master", "main")] {
        for (tracking, holds) in [(false, false), (true, false), (false, true), (true, true)] {
            let p = Lab::at("observe", default);
            map(&p.root, "seed");
            git(&p.root, &["checkout", "-q", "-b", "x"]);
            let weak = map(&p.root, "bro");
            let broken = build(&p.root, "broken");
            let name = if tracking { format!("refs/remotes/origin/{other}") } else { format!("refs/heads/{other}") };
            git(&p.root, &["update-ref", &name, if holds { &broken } else { &weak }]);
            p.lock();
            p.submit(&broken);
            let seen = p.see(&p.root, "HEAD~1", &[]);
            assert_eq!(seen.words(), ["rejected"; 3], "{default} {name}: {:?}", seen.said());
        }
    }
}

#[test]
fn a_main_ahead_of_the_branch_asks_nothing_more_and_the_right_build_is_merged() {
    let p = Lab::new("enforce");
    let tree = p.tree();
    p.lock();
    let right = build(&tree, "seed and more");
    save(&p.root, "other.txt", "theirs");
    save(&p.root, "package.json", "{\"name\": \"later\"}");
    map(&p.root, "from");
    p.tested(&tree);
    p.submit(&right);
    let seen = p.see(&tree, "main", &[]);
    assert_eq!(seen.words(), ["verified"; 3], "{:?}", seen.said());
    let (code, text) = p.merge(&[]);
    assert_eq!(code, 0, "{text}");
    stays(&p, "main ahead");
}

#[test]
fn a_row_of_the_decision_log_closes_no_gap_and_opens_no_door() {
    let p = Lab::weak_x("enforce");
    git(&p.root, &["checkout", "-q", "main"]);
    let tree = p.tree();
    git(&tree, &["merge", "-q", "--ff-only", "x"]);
    p.lock();
    let sha = build(&tree, "bro seed");
    p.tested(&tree);
    p.submit(&sha);
    let seen = p.see(&tree, "main", &[]);
    let said = seen.verdict["map_gaps"].to_string();
    let token = said.split("token ").nth(1).unwrap().split('"').next().unwrap().to_string();
    for dir in [&p.root, &tree] {
        let (code, text) = p.text(dir, &["decisions", "log", "--decision", &format!("{token}: the owner asked for it"), "--rationale", "asked", "--source", "user", "--relation", "none"], &[]);
        assert_eq!(code, 0, "{text}");
    }
    let after = p.see(&tree, "main", &[]);
    assert_eq!((seen.words(), after.words()), (["unverified"; 3], ["unverified"; 3]), "{:?}", after.said());
    p.refused(&[]);
}

#[test]
fn a_weak_x_in_the_main_checkout_gives_a_rejected_build_and_a_shut_door() {
    let p = Lab::weak_x("enforce");
    let tree = p.tree();
    p.lock();
    let broken = build(&tree, "broken");
    p.tested(&tree);
    p.submit(&broken);
    let seen = p.see(&tree, "x", &[]);
    assert_eq!(seen.words(), ["rejected"; 3], "{:?}", seen.said());
    p.refused(&[]);
}

fn hook(p: &Lab, args: &str) {
    let hooks = p.base.join("hooks");
    let log = p.base.join("hook.log");
    let body = format!("#!/bin/sh\n[ -z \"$REPLAY_HOOK\" ] || exit 0\nexport REPLAY_HOOK=1\nenv | grep ^GIT_ | sort > {log}.env\ncd {root}\n{bee} {args} > {log} 2>&1\necho \"code $?\" >> {log}\n", log = log.display(), root = p.root.display(), bee = env!("CARGO_BIN_EXE_bee"));
    save(&hooks, "post-commit", body);
    std::fs::set_permissions(hooks.join("post-commit"), std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn commit_with_hook(p: &Lab, dir: &Path, args: &[&str]) {
    let hooks = format!("core.hooksPath={}", p.base.join("hooks").display());
    let mut command = Command::new("git");
    for (name, _) in std::env::vars_os() {
        let name = name.to_string_lossy().into_owned();
        if ["BEE_", "PASEO_", "PI_", "GIT_"].iter().any(|prefix| name.starts_with(prefix)) {
            command.env_remove(name);
        }
    }
    let out = command.args(["-c", &hooks, "commit", "-q"]).args(args).current_dir(dir).env("BEEHIVE_CONFIG_DIR", p.base.join("global")).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
}

#[test]
fn a_merge_of_bee_works_in_a_git_hook_and_refuses_a_broken_build_there() {
    for (text, linked) in [("seed and more", false), ("seed and more", true), ("broken", false), ("broken", true)] {
        let p = Lab::new("enforce");
        let tree = p.tree();
        p.lock();
        let sha = build(&tree, text);
        p.tested(&tree);
        p.submit(&sha);
        p.see(&tree, "main", &[]);
        hook(&p, "worktree merge --id repo--wt--demo --detached --no-cleanup");
        if linked {
            let other = p.base.join("other");
            git(&p.root, &["worktree", "add", "-q", "-b", "other", other.to_str().unwrap()]);
            commit_with_hook(&p, &other, &["--allow-empty", "-m", "in a linked worktree"]);
        } else {
            save(&p.root, "theirs.txt", "x");
            git(&p.root, &["add", "theirs.txt"]);
            commit_with_hook(&p, &p.root, &["-m", "one path", "theirs.txt"]);
        }
        let log = std::fs::read_to_string(p.base.join("hook.log")).unwrap();
        let env = std::fs::read_to_string(p.base.join("hook.log.env")).unwrap();
        assert_eq!((env.contains("GIT_INDEX_FILE="), env.contains("GIT_DIR=")), (true, linked), "{env}");
        let held = Command::new("git").args(["merge-base", "--is-ancestor", &sha, "main"]).current_dir(&p.root).status().unwrap().success();
        assert_eq!(held, text != "broken", "{log}");
        assert_eq!(git(&p.root, &["status", "--porcelain"]), "", "{log}");
    }
}

#[test]
fn a_setting_that_hides_the_work_tree_gives_no_verified() {
    for (key, setting) in [("core.bare", "true"), ("core.worktree", "/nowhere")] {
        let p = Lab::weak_x("observe");
        p.lock();
        let broken = build(&p.root, "broken");
        p.submit(&broken);
        git(&p.root, &["config", key, setting]);
        let seen = p.see(&p.root, "main", &[]);
        assert!(!seen.words().contains(&"verified"), "{key} {setting}: {:?}", seen.said());
        assert_eq!(seen.verdict["verification"], "unverified", "{key} {setting}: {:#}", seen.verdict);
    }
}

#[test]
fn a_page_of_main_with_a_letter_beyond_ascii_keeps_its_duty() {
    let p = Lab::at("enforce", "main");
    save(&p.root, &format!("{PAGES}/api.md"), format!("{}\ncaf\u{e9}\n", page(&[value("seed")])));
    commit(&p.root, "a page");
    let tree = p.tree();
    p.lock();
    map(&tree, "bro");
    let broken = build(&tree, "broken");
    p.tested(&tree);
    p.submit(&broken);
    assert_eq!(p.see(&tree, "main", &[]).words(), ["rejected"; 3]);
    p.refused(&[]);
}

#[test]
fn a_verdict_recorded_for_main_lends_nothing_to_a_new_weak_default_branch() {
    let p = Lab::weak_x("enforce");
    p.lock();
    let broken = build(&p.root, "broken");
    p.submit(&broken);
    git(&p.root, &["branch", "-m", "main", "old"]);
    git(&p.root, &["branch", "master", "x"]);
    let verdict = p.decide(&[]);
    assert_eq!((verdict["verification"].as_str(), duties(&verdict)), (Some("unverified"), vec!["value missing".to_string(), "value@base missing".to_string()]), "{verdict:#}");
}

#[test]
fn an_old_unused_branch_with_the_other_name_refuses_no_right_build_while_main_only_adds() {
    for (default, other) in [("main", "master"), ("master", "main")] {
        for adds in [false, true] {
            let p = Lab::at("enforce", default);
            map(&p.root, "seed");
            git(&p.root, &["branch", other]);
            if adds {
                let more = json!({"id": "more", "method": "command", "run": "echo more", "expect": [{"contains": "more"}], "cost": {"secs": 2, "starts": []}});
                save(&p.root, &format!("{PAGES}/api.md"), page(&[value("seed"), more]));
                commit(&p.root, "one check more");
            }
            let tree = p.tree();
            p.lock();
            let right = build(&tree, "seed and more");
            p.tested(&tree);
            p.submit(&right);
            assert_eq!(p.see(&tree, default, &[]).words(), ["verified"; 3], "{default} {adds}");
            let (code, text) = p.merge(&[]);
            assert_eq!(code, 0, "{text}");
        }
    }
}

fn raw_path(bytes: &[u8]) -> &Path {
    Path::new(<std::ffi::OsStr as std::os::unix::ffi::OsStrExt>::from_bytes(bytes))
}

fn refuses_as_unclear(p: &Lab, tree: &Path, wanted: &str, what: &str) {
    let seen = p.see(tree, "main", &[]);
    assert!(!seen.words().contains(&"verified"), "{what}: {:?}", seen.said());
    let said = seen.verdict["map_gaps"].to_string();
    assert!(reasons(&seen.verdict).contains("commit_unreadable") && said.contains(wanted), "{what}: {:#}", seen.verdict);
    p.refused(&[]);
}

#[test]
fn a_page_of_main_that_is_unclear_is_never_read_as_absent() {
    for (what, changes) in [("not text", true), ("not text", false), ("a link", false), ("a folder", false), ("a folder of pages that is a link", false)] {
        let p = Lab::at("enforce", "main");
        let at = p.root.join(PAGES).join("api.md");
        let wanted = match what {
            "not text" => {
                save(&p.root, &format!("{PAGES}/api.md"), not_text("seed"));
                format!("{PAGES}/api.md at ")
            }
            "a link" => {
                save(&p.root, "kept/api.md", page(&[value("seed")]));
                std::fs::create_dir_all(at.parent().unwrap()).unwrap();
                std::os::unix::fs::symlink("../../../../../kept/api.md", &at).unwrap();
                format!("{PAGES}/api.md at ")
            }
            "a folder" => {
                save(&p.root, &format!("{PAGES}/api.md/page.md"), page(&[value("seed")]));
                format!("{PAGES}/api.md at ")
            }
            _ => {
                save(&p.root, "kept/api.md", page(&[value("seed")]));
                std::fs::create_dir_all(at.parent().unwrap().parent().unwrap()).unwrap();
                std::os::unix::fs::symlink("../../../kept", at.parent().unwrap()).unwrap();
                format!("{PAGES} at ")
            }
        };
        commit(&p.root, "an unclear page");
        let tree = p.tree();
        p.lock();
        if changes {
            save(&tree, &format!("{PAGES}/api.md"), page(&[value("bro")]));
        }
        let broken = build(&tree, "broken");
        p.tested(&tree);
        p.submit(&broken);
        refuses_as_unclear(&p, &tree, &wanted, what);
    }
}

#[test]
fn a_config_of_main_that_is_unclear_loses_no_required_check() {
    let gate = json!({"verify": {"required": [{"id": "gate", "run": "cat app.txt", "expect": [{"contains": "seed"}], "stage": "affected", "cost": {"secs": 2, "starts": []}}]}});
    let good = config("enforce", gate);
    let mut latin = good.clone().into_bytes();
    let at = good.find("cat app.txt").unwrap();
    latin.splice(at..at, *b"\xe9");
    let mut wrong_shape = serde_json::from_str::<Value>(&good).unwrap();
    wrong_shape["verify"]["required"] = json!(5);
    let cases: [(&str, Vec<u8>); 4] = [
        ("not text", latin),
        ("not JSON", format!("{good},").into_bytes()),
        ("no object", format!("[{good}]").into_bytes()),
        ("a wrong verify section", wrong_shape.to_string().into_bytes()),
    ];
    for (what, bytes) in cases {
        let p = Lab::new("enforce");
        save(&p.root, ".bee/config.json", bytes);
        commit(&p.root, "an unclear config");
        git(&p.root, &["checkout", "-q", "-b", "x"]);
        save(&p.root, ".bee/config.json", config("enforce", json!({})));
        commit(&p.root, "no required check");
        let tree = p.tree();
        p.lock();
        let broken = build(&tree, "broken but has bro");
        p.tested(&tree);
        p.submit(&broken);
        refuses_as_unclear(&p, &tree, ".bee/config.json at ", what);
    }
}

#[test]
fn a_config_of_the_main_checkout_that_does_not_parse_opens_no_door() {
    let p = Lab::new("enforce");
    let tree = p.tree();
    p.lock();
    let broken = build(&tree, "broken");
    p.tested(&tree);
    p.submit(&broken);
    save(&p.root, ".bee/config.json", format!("{},", config("enforce", json!({}))));
    commit(&p.root, "a config that does not parse");
    let before = head(&p.root);
    let (code, text) = p.merge(&[]);
    assert!(code != 0, "{text}");
    assert_eq!(head(&p.root), before, "{text}");
}

fn in_a_subfolder() -> Lab {
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path().canonicalize().unwrap();
    let root = base.join("repo/sub");
    save(&root, "journeys/replay.sh", "printf 'seen\\n' > \"$BEE_ACCEPTANCE_EVIDENCE/note.txt\"\ncat \"$REPLAY_LINES\" >> \"$BEE_ACCEPTANCE_RESULTS\"\n");
    save(&root, ".bee/onboarding.json", r#"{"version":1,"completed":true}"#);
    save(&root, ".bee/config.json", config("observe", json!({})));
    save(&root, ".gitignore", ".bee/*\n!.bee/config.json\n!.bee/onboarding.json\n!.bee/verify/\n");
    save(&root, "app.txt", "seed");
    git(&base.join("repo"), &["init", "-q", "-b", "main"]);
    identity(&root);
    commit(&root, "first");
    Lab { _tmp: tmp, base, root }
}

#[test]
fn a_project_whose_place_git_cannot_say_is_never_verified() {
    for sub in [false, true] {
        for (key, setting) in [("core.bare", "true"), ("core.worktree", "nowhere"), ("core.worktree", "empty"), ("core.worktree", "parent")] {
            let p = if sub { in_a_subfolder() } else { Lab::at("observe", "main") };
            map(&p.root, "seed");
            git(&p.root, &["checkout", "-q", "-b", "x"]);
            map(&p.root, "bro");
            p.lock();
            let broken = build(&p.root, "broken");
            p.submit(&broken);
            std::fs::create_dir_all(p.base.join("empty")).unwrap();
            let value = match setting {
                "true" => "true".to_string(),
                "parent" => p.base.display().to_string(),
                other => p.base.join(other).display().to_string(),
            };
            git(&p.root, &["config", key, &value]);
            let seen = p.see(&p.root, "main", &[]);
            assert!(!seen.words().contains(&"verified"), "sub {sub} {key} {setting}: {:?}", seen.said());
            assert!(reasons(&seen.verdict).contains("commit_unreadable"), "sub {sub} {key} {setting}: {:#}", seen.verdict);
            assert!(seen.verdict["map_gaps"].to_string().contains("where the project stands"), "sub {sub} {key} {setting}: {:#}", seen.verdict);
        }
    }
}

#[test]
fn a_right_build_of_a_project_in_a_subfolder_is_verified() {
    let p = in_a_subfolder();
    map(&p.root, "seed");
    git(&p.root, &["checkout", "-q", "-b", "x"]);
    p.lock();
    let right = build(&p.root, "seed and more");
    p.submit(&right);
    let seen = p.see(&p.root, "main", &[]);
    assert_eq!(seen.words(), ["verified"; 3], "{:?}", seen.said());
}

#[test]
fn a_folder_name_with_no_text_refuses_no_right_build() {
    let p = Lab::new("enforce");
    std::fs::create_dir_all(p.root.join(raw_path(b"caf\xe9"))).unwrap();
    std::fs::write(p.root.join(raw_path(b"caf\xe9/package.json")), "{\"name\": \"cafe\"}").unwrap();
    std::fs::write(p.root.join(raw_path(b"caf\xe9/note\xe9.txt")), "x").unwrap();
    commit(&p.root, "a name with no text");
    let tree = p.tree();
    p.lock();
    let right = build(&tree, "seed and more");
    p.tested(&tree);
    p.submit(&right);
    let seen = p.see(&tree, "main", &[]);
    assert_eq!(seen.words(), ["verified"; 3], "{:?}", seen.said());
    let (code, text) = p.merge(&[]);
    assert_eq!(code, 0, "{text}");
}

fn flows_to_the_merge(p: &Lab, base: &str, text: &str, what: &str) {
    let tree = p.tree();
    p.lock();
    let right = build(&tree, text);
    p.tested(&tree);
    p.submit(&right);
    let seen = p.see(&tree, base, &[]);
    assert_eq!(seen.words(), ["verified"; 3], "{what}: {:?}", seen.said());
    let (code, out) = p.merge(&[]);
    assert_eq!(code, 0, "{what}: {out}");
}

fn orphan(p: &Lab, name: &str) {
    let empty = git(&p.root, &["hash-object", "-t", "tree", "/dev/null"]);
    let lone = git(&p.root, &["commit-tree", &empty, "-m", "no history"]);
    git(&p.root, &["update-ref", &format!("refs/heads/{name}"), &lone]);
}

#[test]
fn an_old_branch_with_no_common_history_refuses_no_right_build() {
    for (default, other) in [("main", "master"), ("master", "main")] {
        let p = Lab::at("enforce", default);
        map(&p.root, "seed");
        orphan(&p, other);
        flows_to_the_merge(&p, default, "seed and more", default);
    }
}

#[test]
fn a_build_that_shares_no_history_with_any_default_name_stays_unverified() {
    let p = Lab::at("observe", "trunk");
    map(&p.root, "seed");
    orphan(&p, "main");
    orphan(&p, "master");
    git(&p.root, &["checkout", "-q", "-b", "x"]);
    p.lock();
    let right = build(&p.root, "seed and more");
    p.submit(&right);
    let verdict = p.decide(&[]);
    assert_eq!(verdict["verification"], "unverified", "{verdict:#}");
    assert!(reasons(&verdict).contains("target_unreadable"), "{verdict:#}");
}

#[test]
fn the_one_name_that_origin_tracks_is_the_default() {
    for (default, other) in [("main", "master"), ("master", "main")] {
        let p = Lab::at("enforce", default);
        map(&p.root, "bro");
        git(&p.root, &["branch", other]);
        map(&p.root, "seed");
        let bare = p.base.join("origin.git");
        git(&p.base, &["init", "-q", "--bare", "-b", default, bare.to_str().unwrap()]);
        git(&p.root, &["remote", "add", "origin", bare.to_str().unwrap()]);
        git(&p.root, &["push", "-q", "origin", default]);
        save(&p.root, "app.txt", "seed");
        flows_to_the_merge(&p, default, "seed and more", default);
    }
}

#[test]
fn a_full_run_takes_the_default_that_origin_names() {
    let p = Lab::at("observe", "master");
    map(&p.root, "bro");
    git(&p.root, &["branch", "main"]);
    map(&p.root, "seed");
    git(&p.root, &["update-ref", "refs/remotes/origin/master", "HEAD"]);
    git(&p.root, &["symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/master"]);
    git(&p.root, &["checkout", "-q", "-b", "next"]);
    build(&p.root, "seed and more");
    let report = p.full(&p.root, &[]);
    assert_eq!(report["conclusion"], "verified", "{report}");
    let impact = p.json(&p.root, &["verify", "impact", "--json", "--stage", "full"], &[]);
    assert_eq!(impact["base"].as_str(), Some(git(&p.root, &["rev-parse", "master"]).as_str()), "{impact}");
}

#[test]
fn a_manifest_or_an_expected_file_of_main_that_is_unclear_is_named() {
    for what in ["manifest not text", "manifest not JSON", "manifest a link", "expected file a link"] {
        let p = Lab::at("enforce", "main");
        let same = json!({"id": "same", "method": "command", "run": "cat app.txt", "expect": [{"same_as": "expected.txt"}], "cost": {"secs": 2, "starts": []}});
        save(&p.root, &format!("{PAGES}/api.md"), page(&[value("seed"), same]));
        save(&p.root, "expected.txt", "seed and more");
        let wanted = match what {
            "manifest not text" => {
                save(&p.root, "package.json", b"{\"name\": \"caf\xe9\"}");
                "package.json at "
            }
            "manifest not JSON" => {
                save(&p.root, "package.json", "{\"name\": \"cafe\",}");
                "package.json at "
            }
            "manifest a link" => {
                save(&p.root, "kept.json", "{\"name\": \"cafe\"}");
                std::os::unix::fs::symlink("kept.json", p.root.join("package.json")).unwrap();
                "package.json at "
            }
            _ => {
                save(&p.root, "kept.txt", "seed and more");
                std::fs::remove_file(p.root.join("expected.txt")).unwrap();
                std::os::unix::fs::symlink("kept.txt", p.root.join("expected.txt")).unwrap();
                "expected.txt at "
            }
        };
        commit(&p.root, what);
        let tree = p.tree();
        p.lock();
        let sha = build(&tree, "seed and more");
        p.tested(&tree);
        p.submit(&sha);
        refuses_as_unclear(&p, &tree, wanted, what);
    }
}
