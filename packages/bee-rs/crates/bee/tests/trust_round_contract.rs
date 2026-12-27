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
fn an_old_branch_with_no_common_history_leaves_the_build_unverified_until_a_person_removes_it() {
    for (default, other) in [("main", "master"), ("master", "main")] {
        let p = Lab::at("enforce", default);
        map(&p.root, "seed");
        orphan(&p, other);
        let tree = p.tree();
        p.lock();
        let right = build(&tree, "seed and more");
        p.tested(&tree);
        p.submit(&right);
        let seen = p.see(&tree, default, &[]);
        assert_eq!(seen.words(), ["unverified"; 3], "{default}: {:?}", seen.said());
        assert!(reasons(&seen.verdict).contains("target_unreadable"), "{:#}", seen.verdict);
        for way_out in ["git remote set-head origin --auto", "remove or rename the branch that is not used", "a rename needs the remote-tracking name gone too"] {
            assert!(seen.said()[0].contains(way_out), "{default}: {}", seen.said()[0]);
        }
        p.refused(&[]);
        git(&p.root, &["branch", "-q", "-D", other]);
        assert_eq!(p.see(&tree, default, &[]).words(), ["verified"; 3], "{default}");
        let (code, text) = p.merge(&[]);
        assert_eq!(code, 0, "{default}: {text}");
    }
}

#[test]
fn a_main_started_anew_keeps_its_duty_while_the_main_checkout_stands_on_the_old_history() {
    for pushed in [false, true] {
        let p = Lab::at("enforce", "master");
        map(&p.root, "bro");
        git(&p.root, &["checkout", "-q", "--orphan", "main"]);
        map(&p.root, "seed");
        if pushed {
            let bare = p.base.join("origin.git");
            git(&p.base, &["init", "-q", "--bare", bare.to_str().unwrap()]);
            git(&p.root, &["remote", "add", "origin", bare.to_str().unwrap()]);
            git(&p.root, &["push", "-q", "origin", "main", "master"]);
        }
        git(&p.root, &["checkout", "-q", "-b", "x", "master"]);
        p.lock();
        let broken = build(&p.root, "broken");
        p.submit(&broken);
        let verdict = p.decide(&[]);
        assert_eq!(verdict["verification"], "unverified", "{pushed}: {verdict:#}");
        assert_eq!(verdict["release"]["state"], "blocked", "{pushed}: {verdict:#}");
        assert!(reasons(&verdict).contains("target_unreadable"), "{pushed}: {verdict:#}");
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

fn side_by_side<T: Sync>(cases: &[T], run: impl Fn(&T) + Sync) {
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| {
                while let Some(case) = cases.get(next.fetch_add(1, std::sync::atomic::Ordering::SeqCst)) {
                    run(case);
                }
            });
        }
    });
}

fn page_of(paths: &[&str], checks: &[Value]) -> String {
    let block = json!({"paths": paths, "behaviors": [{"id": "send", "line": "Send button", "risk": "low", "checks": checks}]});
    format!("# Api\n\n## How to get to it\n\n- Send button\n\n```json bee-map\n{block}\n```\n")
}

fn runs(id: &str, run: &str, word: &str) -> Value {
    json!({"id": id, "method": "command", "run": run, "expect": [{"contains": word}], "cost": {"secs": 2, "starts": []}})
}

fn same_as(id: &str, file: &str) -> Value {
    json!({"id": id, "method": "command", "run": "cat app.txt", "expect": [{"same_as": file}], "cost": {"secs": 2, "starts": []}})
}

fn spoil(dir: &Path, path: &str, good: &str, how: &str) {
    let at = dir.join(path);
    if at.is_file() {
        std::fs::remove_file(&at).unwrap();
    }
    match how {
        "not text" => save(dir, path, [good.as_bytes(), b"\n# caf\xe9\n"].concat()),
        "not JSON" => save(dir, path, format!("{good},")),
        "a link" => {
            save(dir, &format!("kept/{path}"), good);
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            std::os::unix::fs::symlink(format!("{}kept/{path}", "../".repeat(path.matches('/').count())), &at).unwrap();
        }
        "a folder" => save(dir, &format!("{path}/inner.txt"), good),
        "a submodule" => {
            std::fs::create_dir_all(&at).unwrap();
            git(&at, &["init", "-q", "-b", "main"]);
            identity(&at);
            save(&at, "inner.txt", good);
            commit(&at, "inner");
        }
        _ => save(dir, path, good),
    }
}

fn part(what: &str) -> (String, String) {
    let gate = json!({"verify": {"required": [{"id": "gate", "run": "cat app.txt", "expect": [{"contains": "seed"}], "stage": "affected", "cost": {"secs": 2, "starts": []}}]}});
    match what {
        "page" => (format!("{PAGES}/api.md"), page(&[value("seed")])),
        "config" => (".bee/config.json".to_string(), config("enforce", gate)),
        "package.json" => ("b/package.json".to_string(), json!({"name": "b", "dependencies": {"a": "1"}}).to_string()),
        "Cargo.toml" => ("b/Cargo.toml".to_string(), "[package]\nname = \"b\"\n\n[dependencies]\na = { path = \"../a\" }\n".to_string()),
        "expected" => ("expected.txt".to_string(), "bro seed".to_string()),
        _ => ("tool.sh".to_string(), "cat app.txt\n".to_string()),
    }
}

fn unclear_part(at_main: bool, what: &str, how: &str) {
    let p = Lab::at("enforce", "main");
    let (path, strong) = part(what);
    save(&p.root, "app.txt", "bro seed");
    let checks = match what {
        "expected" => vec![value("bro"), same_as("same", "expected.txt")],
        "script" => vec![value("bro"), runs("tool", "sh tool.sh", "seed")],
        _ => vec![value("bro")],
    };
    save(&p.root, &format!("{PAGES}/api.md"), page(&checks));
    save(&p.root, "a/package.json", "{\"name\": \"a\"}");
    save(&p.root, "a/Cargo.toml", "[package]\nname = \"a\"\n");
    save(&p.root, "a/app.txt", "seed");
    if ["package.json", "Cargo.toml"].contains(&what) {
        save(&p.root, &format!("{PAGES}/b.md"), page_of(&["b/**"], &[runs("inner", "cat a/app.txt", "seed")]));
        save(&p.root, &format!("{PAGES}/a.md"), page_of(&["a/**"], &[runs("outer", "echo outer", "outer")]));
    }
    spoil(&p.root, &path, &strong, if at_main { how } else { "good" });
    let mut held = commit(&p.root, "main");
    if at_main && what == "config" {
        git(&p.root, &["checkout", "-q", "-b", "x"]);
        git(&p.root, &["rm", "-r", "-q", "--cached", &path]);
        std::fs::rename(p.root.join(&path), p.base.join("unclear")).unwrap();
        save(&p.root, &path, config("enforce", json!({})));
        commit(&p.root, "a clear config with no required check");
    }
    let tree = p.tree();
    p.lock();
    if !at_main {
        spoil(&tree, &path, &strong, how);
    }
    save(&tree, "a/app.txt", "broken");
    let sha = build(&tree, "broken");
    p.tested(&tree);
    p.submit(&sha);
    if how == "lost" {
        held = if at_main { held } else { sha };
        lose(&p.root, &format!("{held}:{path}"));
    }
    let name = format!("at main {at_main}: {what} is {how}");
    let seen = narrow(&p, &tree);
    assert!(!seen.words().contains(&"verified"), "{name}: {:?} {:#}", seen.said(), seen.verdict);
    for said in [&seen.said()[0], &seen.said()[2]] {
        assert!(said.contains(&format!("{path} at ")), "{name}: {said}");
    }
    assert!(reasons(&seen.verdict).contains("commit_unreadable"), "{name}: {:#}", seen.verdict);
    let before = head(&p.root);
    let (code, text) = p.merge(&[]);
    assert!(code != 0 && head(&p.root) == before, "{name}: {text}");
}

fn narrow(p: &Lab, dir: &Path) -> Seen {
    Seen { affected: p.affected(dir, "main", &[]), full: Value::Null, verdict: p.decide(&[]) }
}

#[test]
fn each_unclear_part_of_main_or_of_the_candidate_is_named_and_merges_nothing() {
    let mut cases = Vec::new();
    for how in ["a submodule", "a link", "a folder", "lost"] {
        cases.extend(["page", "config", "expected"].map(|what| (true, what, how)));
        cases.extend(["page", "config", "expected"].map(|what| (false, what, how)));
    }
    for how in ["a submodule", "a link", "not text", "lost"] {
        cases.extend(["package.json", "Cargo.toml"].map(|what| (true, what, how)));
        cases.extend(["package.json", "Cargo.toml"].map(|what| (false, what, how)));
    }
    cases.extend(["page", "config"].map(|what| (true, what, "not text")));
    cases.extend(["page", "config"].map(|what| (false, what, "not text")));
    cases.extend(["config", "package.json"].map(|what| (true, what, "not JSON")));
    cases.extend(["config", "package.json"].map(|what| (false, what, "not JSON")));
    cases.push((false, "script", "lost"));
    side_by_side(&cases, |(at_main, what, how)| unclear_part(*at_main, what, how));
}

fn odd_project(what: &str) -> Lab {
    let p = Lab::at("enforce", "main");
    let mut api = page(&[value("seed")]);
    match what {
        "a page with a byte order mark" => api = format!("\u{feff}{api}"),
        "a page with CRLF" => api = api.replace('\n', "\r\n"),
        "a config with a byte order mark" => save(&p.root, ".bee/config.json", format!("\u{feff}{}", part("config").1)),
        "large files" => {
            save(&p.root, "package.json", json!({"name": "one", "note": "w".repeat(1_300_000)}).to_string());
            save(&p.root, "expected.txt", format!("seed and more\n{}", "w".repeat(1_300_000)));
            api = format!("{}\n{}\n", page(&[value("seed"), runs("large", "cat expected.txt", "seed")]), "word ".repeat(300_000));
        }
        "page names" => {
            for odd in ["my page", "a \"quoted\" page", "one\nline", "\u{441}\u{442}\u{440}", "\u{9875}", "caf\u{e9}"] {
                save(&p.root, &format!("{PAGES}/{odd}.md"), page(&[value("seed")]));
            }
        }
        "expected names" => {
            let long = format!("{}/x.txt", ["d".repeat(200), "e".repeat(200), "f".repeat(200)].join("/"));
            let names = ["a b.txt", "a\"b'.txt", "one\nline.txt", "\u{441}\u{442}\u{440}.txt", &long];
            names.iter().for_each(|file| save(&p.root, file, "seed and more"));
            let checks: Vec<Value> = names.iter().enumerate().map(|(n, file)| same_as(&format!("same{n}"), file)).chain([value("seed")]).collect();
            api = page(&checks);
        }
        _ => {
            save(&p.root, &format!("{PAGES}/Api.md"), page(&[value("s")]));
            save(&p.root, "A/package.json", "{\"name\": \"up\"}");
            save(&p.root, "a/package.json", "{\"name\": \"low\"}");
            save(&p.root, "docs/config.json", "{,");
        }
    }
    save(&p.root, &format!("{PAGES}/api.md"), api);
    commit(&p.root, what);
    p
}

#[test]
fn an_odd_and_clear_project_keeps_its_right_verdict_and_its_duties() {
    let whats = ["a page with a byte order mark", "a page with CRLF", "a config with a byte order mark", "large files", "page names", "expected names", "case variants"];
    let cases: Vec<(&str, bool)> = whats.iter().flat_map(|what| [(*what, true), (*what, false)]).collect();
    side_by_side(&cases, |(what, right)| {
        let p = odd_project(what);
        let tree = p.tree();
        p.lock();
        let sha = build(&tree, if *right { "seed and more" } else { "broken" });
        p.tested(&tree);
        p.submit(&sha);
        let seen = p.see(&tree, "main", &[]);
        if *right {
            assert_eq!(seen.words(), ["verified"; 3], "{what}: {:?}", seen.said());
            let (code, text) = p.merge(&[]);
            assert_eq!(code, 0, "{what}: {text}");
        } else {
            assert_eq!(seen.words(), ["rejected"; 3], "{what}: {:?}", seen.said());
            p.refused(&[]);
        }
    });
}

fn standing_at(inner: &str) -> Lab {
    let p = Lab::at("observe", "main");
    let (outer, root) = (p.base.join("outer"), p.base.join("outer").join(inner));
    if inner == "." {
        return p;
    }
    std::fs::create_dir_all(root.parent().unwrap()).unwrap();
    std::fs::remove_dir_all(p.root.join(".git")).unwrap();
    std::fs::rename(&p.root, &root).unwrap();
    git(&outer, &["init", "-q", "-b", "main"]);
    identity(&outer);
    commit(&outer, "first");
    Lab { root, ..p }
}

#[test]
fn a_project_is_judged_the_same_wherever_it_stands_in_its_repository() {
    let inners = [".", "my sub", "a \"b\" 'c'", "one\nline", "\u{441}\u{442}\u{440}/\u{9875}", "Sub/sub"];
    let mut cases: Vec<(&str, &str)> = inners.iter().map(|inner| (*inner, "")).collect();
    cases.extend([(".", "by a link"), ("sub", "by a link"), (".", "core.worktree on itself"), (".", "inside another repository")]);
    side_by_side(&cases, |(inner, how)| {
        for (text, wanted) in [("seed and more", "verified"), ("broken", "rejected")] {
            let mut p = standing_at(inner);
            map(&p.root, "seed");
            match *how {
                "by a link" => {
                    std::os::unix::fs::symlink(&p.root, p.base.join("way")).unwrap();
                    p.root = p.base.join("way");
                }
                "core.worktree on itself" => {
                    git(&p.root, &["config", "core.worktree", p.root.to_str().unwrap()]);
                }
                "inside another repository" => {
                    git(&p.base, &["init", "-q", "-b", "main"]);
                    identity(&p.base);
                    map(&p.base, "nothing of this");
                }
                _ => {}
            }
            git(&p.root, &["checkout", "-q", "-b", "x"]);
            p.lock();
            let sha = build(&p.root, text);
            p.submit(&sha);
            let seen = p.see(&p.root, "main", &[]);
            assert_eq!(seen.words(), [wanted; 3], "{inner:?} {how}: {:?}", seen.said());
        }
    });
}

#[test]
fn a_work_tree_set_on_another_project_gives_no_verified() {
    let p = Lab::weak_x("observe");
    p.lock();
    let broken = build(&p.root, "broken");
    p.submit(&broken);
    let other = p.base.join("other");
    save(&other, "app.txt", "bro seed");
    save(&other, ".bee/onboarding.json", r#"{"version":1,"completed":true}"#);
    git(&p.root, &["config", "core.worktree", other.to_str().unwrap()]);
    let seen = p.see(&p.root, "main", &[]);
    assert!(!seen.words().contains(&"verified"), "{:?}", seen.said());
    assert!(seen.verdict["map_gaps"].to_string().contains("where the project stands"), "{:#}", seen.verdict);
}

#[test]
fn a_lost_folder_of_main_gives_no_verified_and_an_open_reason() {
    for folder in [PAGES, "other"] {
        let p = Lab::at("enforce", "main");
        save(&p.root, "other/file.txt", "x");
        map(&p.root, "seed");
        let strong = head(&p.root);
        let tree = p.tree();
        p.lock();
        save(&tree, "other/file.txt", "y");
        map(&tree, "bro");
        let broken = build(&tree, "broken");
        p.tested(&tree);
        p.submit(&broken);
        lose(&p.root, &format!("{strong}:{folder}"));
        let seen = p.see(&tree, "main", &[]);
        assert!(!seen.words().contains(&"verified"), "{folder}: {:?}", seen.said());
        assert!(reasons(&seen.verdict).contains("commit_unreadable"), "{folder}: {:#}", seen.verdict);
        p.refused(&[]);
    }
}

#[test]
fn a_clone_with_the_names_main_and_master_keeps_the_duties_and_the_right_build() {
    let cases = ["origin alone", "both tracked", "one commit deep"];
    side_by_side(&cases, |how| {
        for (text, wanted) in [("seed and more", "verified"), ("broken", "rejected")] {
            let mut p = Lab::new("observe");
            if *how == "both tracked" {
                git(&p.root, &["branch", "master"]);
            }
            let part = p.base.join("part");
            let depth: &[&str] = if *how == "one commit deep" { &["--depth", "1"] } else { &[] };
            git(&p.base, &[&["clone", "-q"], depth, &[&format!("file://{}", p.root.display()), part.to_str().unwrap()]].concat());
            p.root = part;
            identity(&p.root);
            git(&p.root, &["remote", "set-head", "origin", "-d"]);
            git(&p.root, &["checkout", "-q", "-b", "x"]);
            if *how != "one commit deep" {
                git(&p.root, &["branch", "-q", "-D", "main"]);
            }
            p.lock();
            let sha = build(&p.root, text);
            p.submit(&sha);
            let seen = p.see(&p.root, "origin/main", &[]);
            assert_eq!(seen.words(), [wanted; 3], "{how}: {:?}", seen.said());
        }
    });
}

#[test]
fn a_shallow_clone_with_no_common_commit_is_never_verified() {
    for lone in [false, true] {
        let mut p = Lab::weak_x("observe");
        if lone {
            orphan(&p, "master");
        }
        let part = p.base.join("part");
        git(&p.base, &["clone", "-q", "--depth", "1", "--no-single-branch", "-b", "x", &format!("file://{}", p.root.display()), part.to_str().unwrap()]);
        p.root = part;
        identity(&p.root);
        git(&p.root, &["remote", "set-head", "origin", "-d"]);
        p.lock();
        let broken = build(&p.root, "broken");
        p.submit(&broken);
        let seen = p.see(&p.root, "HEAD~1", &[]);
        assert!(!seen.words().contains(&"verified"), "{lone}: {:?}", seen.said());
        assert!(reasons(&seen.verdict).contains("target_unreadable"), "{lone}: {:#}", seen.verdict);
    }
}

#[test]
fn the_door_knows_a_clear_config_of_the_main_checkout_in_each_mode_and_refuses_an_unclear_one() {
    let clear = ["good", "a byte order mark", "absent"];
    let unclear = ["comments", "a byte that is no text", "a folder"];
    let cases: Vec<(&str, &str)> = clear.iter().chain(&unclear).flat_map(|what| ["enforce", "observe", "off"].map(|mode| (*what, mode))).collect();
    side_by_side(&cases, |(what, mode)| {
        let p = Lab::new("enforce");
        let tree = p.tree();
        p.lock();
        let broken = build(&tree, "broken");
        p.tested(&tree);
        p.submit(&broken);
        let good = config(mode, json!({}));
        let at = p.root.join(".bee/config.json");
        std::fs::remove_file(&at).unwrap();
        match *what {
            "good" => save(&p.root, ".bee/config.json", good),
            "a byte order mark" => save(&p.root, ".bee/config.json", format!("\u{feff}{good}")),
            "comments" => save(&p.root, ".bee/config.json", good.replacen('{', "{\n// a note\n", 1)),
            "a byte that is no text" => save(&p.root, ".bee/config.json", [b"{\"note\": \"caf\xe9\",".as_slice(), &good.as_bytes()[1..]].concat()),
            "a folder" => save(&p.root, ".bee/config.json/inner.txt", "x"),
            _ => {}
        }
        commit(&p.root, "the config");
        let before = head(&p.root);
        let (code, text) = p.merge(&[]);
        let merges = clear.contains(what) && (*mode != "enforce" || *what == "absent");
        assert_eq!((code == 0, head(&p.root) != before), (merges, merges), "{what} {mode}: {text}");
        assert_eq!(text.contains("does not know the acceptance mode"), unclear.contains(what), "{what} {mode}: {text}");
    });
}

#[test]
fn a_page_of_a_person_that_bee_cannot_read_is_never_written_over() {
    for how in ["not text", "a link", "half a block"] {
        let p = Lab::at("enforce", "main");
        save(&p.root, ".bee/verify/verify-app/SKILL.md", "---\nname: verify-app\n---\n");
        let good = page(&[value("seed")]).replace("# Api\n", "# Demo\n\nWords of a person.\n");
        let path = format!("{PAGES}/demo.md");
        spoil(&p.root, &path, &if how == "half a block" { good.replace("\"behaviors\"", "\"behav") } else { good }, how);
        commit(&p.root, "a page of a person");
        let cell = json!({"id": "one", "feature": "demo", "title": "Send one", "role": "code", "status": "capped", "lane": "tiny", "files": ["app.txt"], "must_haves": {"truths": ["a mail leaves"]}, "deps": [], "trace": {"map": {"actions": []}}});
        save(&p.root, ".bee/cells/one.json", cell.to_string());
        save(&p.root, "app.txt", "seed and more");
        let before = std::fs::read(p.root.join(&path)).unwrap();
        let (code, text) = p.text(&p.root, &["verify", "map", "--cell", "one", "--apply", "--json"], &[]);
        assert!(code == 3 && text.contains("the page cannot be read, so it is not touched"), "{how}: {code} {text}");
        p.text(&p.root, &["verify", "map", "--apply", "--json"], &[]);
        assert_eq!(std::fs::read(p.root.join(&path)).unwrap(), before, "{how}");
    }
}

#[test]
fn a_row_of_the_verdict_store_that_does_not_parse_shuts_the_door() {
    for how in ["half a row", "not text"] {
        let p = Lab::new("enforce");
        let tree = p.tree();
        p.lock();
        let right = build(&tree, "seed and more");
        p.tested(&tree);
        p.submit(&right);
        assert_eq!(p.see(&tree, "main", &[]).words(), ["verified"; 3]);
        let (code, text) = p.text(&p.root, &["verdict", "revoke", "--request-id", "req-1", "--revision", &right, "--reason", "wrong", "--by", "owner", "--json"], &[]);
        assert_eq!(code, 0, "{text}");
        let store = p.root.join(".bee/verdict-events.jsonl");
        let rows = std::fs::read(&store).unwrap();
        let changed = if how == "half a row" { rows[..rows.len() - 20].to_vec() } else { [rows.as_slice(), b"{\"x\": \"\xe9\"}\n"].concat() };
        std::fs::write(&store, changed).unwrap();
        assert!(p.refused(&[]).contains("verdict-events.jsonl"), "{how}");
    }
}

#[test]
fn a_main_that_was_started_anew_takes_no_build_of_the_old_history() {
    let p = Lab::at("enforce", "master");
    map(&p.root, "bro");
    git(&p.root, &["checkout", "-q", "--orphan", "main"]);
    map(&p.root, "seed");
    let tree = p.tree();
    p.lock();
    git(&tree, &["reset", "-q", "--hard", "master"]);
    let broken = build(&tree, "broken");
    p.tested(&tree);
    p.submit(&broken);
    let seen = p.see(&tree, "master", &[]);
    assert!(!seen.words().contains(&"verified"), "{:?}", seen.said());
    assert!(reasons(&seen.verdict).contains("target_unreadable"), "{:#}", seen.verdict);
    p.refused(&[]);
}

#[test]
fn two_page_names_that_are_no_text_never_become_one_page() {
    for at_main in [true, false] {
        let p = Lab::at("enforce", "main");
        save(&p.root, &format!("{PAGES}/api.md"), page(&[value("seed")]));
        commit(&p.root, "a page");
        let odd = |dir: &Path, byte: u8, word: &str| {
            let name = [format!("{PAGES}/caf").as_bytes(), &[byte], b".md"].concat();
            std::fs::write(dir.join(raw_path(&name)), page(&[value(word)])).unwrap();
        };
        if at_main {
            odd(&p.root, 0xe8, "seed");
            odd(&p.root, 0xe9, "bro");
            commit(&p.root, "two odd pages");
        }
        let tree = p.tree();
        p.lock();
        if !at_main {
            odd(&tree, 0xe8, "bro");
        }
        let sha = build(&tree, "seed and more");
        p.tested(&tree);
        p.submit(&sha);
        let seen = narrow(&p, &tree);
        assert!(!seen.words().contains(&"verified"), "at main {at_main}: {:?}", seen.said());
        assert!(reasons(&seen.verdict).contains("commit_unreadable"), "at main {at_main}: {:#}", seen.verdict);
        assert!(seen.said()[0].contains("has a file name that is no text"), "at main {at_main}: {}", seen.said()[0]);
        if at_main {
            assert!(seen.said()[0].contains("a person repairs it on the default branch itself"), "{}", seen.said()[0]);
        }
        p.refused(&[]);
    }
}

fn closed(path: &Path, shut: bool) {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(if shut { 0o000 } else { 0o644 })).unwrap();
}

fn record_of(p: &Lab, stage: &str, sha: &str) -> String {
    let runs = std::fs::read_dir(p.root.join(".bee/verdict-runs")).unwrap().flatten();
    let found = runs.map(|run| run.path().join("record.json")).find(|path| {
        let record: Value = std::fs::read(path).ok().and_then(|raw| serde_json::from_slice(&raw).ok()).unwrap_or_default();
        record["stage"] == stage && record["commit"] == sha
    });
    let run = found.unwrap().parent().unwrap().file_name().unwrap().to_str().unwrap().to_string();
    format!(".bee/verdict-runs/{run}/record.json")
}

#[test]
fn a_store_file_that_is_there_and_unclear_gives_no_verified_and_opens_no_door() {
    let p = Lab::new("enforce");
    let tree = p.tree();
    p.lock();
    let right = build(&tree, "seed and more");
    p.tested(&tree);
    p.submit(&right);
    assert_eq!(p.see(&tree, "main", &[]).words(), ["verified"; 3]);
    let record = record_of(&p, "affected", &right);
    let elsewhere = json!({"schema": "bee-verify/1", "commit": "0".repeat(40)}).to_string();
    let unclear: [(&str, &str); 9] = [
        (".bee/cells/one.json", "{\"id\": \"one\", \"feature\": \"demo\","),
        (".bee/cells/foreign-1.json", "[]"),
        (".bee/state.json", "{\"feature\":"),
        (".bee/runtime/workflows/other/state.json", "{\"feature\":"),
        (&record, "{\"schema\": \"bee-verify/1\","),
        (".bee/verdict-runs/zz/record.json", "[]"),
        (".bee/reviews/one.json", "{\"id\":"),
        (".bee/verdict-events.jsonl", "{\"kind\": \"revoke\","),
        (".bee/verdicts.jsonl", "{\"request_id\":"),
    ];
    let door_says = |file: &str, shut: bool| {
        let verdict = p.decide(&[]);
        assert_eq!(verdict["verification"], "unverified", "{file} {shut}: {verdict:#}");
        assert!(reasons(&verdict).contains("store_unreadable"), "{file} {shut}: {verdict:#}");
        assert!(verdict["map_gaps"].to_string().contains(file), "{file} {shut}: {verdict:#}");
        let text = p.refused(&[]);
        assert!(text.contains(file), "{file} {shut}: {text}");
    };
    for (file, bytes) in unclear {
        let at = p.root.join(file);
        let was = std::fs::read(&at).ok();
        let spoiled = if file.ends_with(".jsonl") { [was.clone().unwrap_or_default(), format!("{bytes}\n").into_bytes()].concat() } else { bytes.as_bytes().to_vec() };
        save(&p.root, file, spoiled);
        door_says(file, false);
        match was {
            Some(was) => std::fs::write(&at, was).unwrap(),
            None => std::fs::remove_file(&at).unwrap(),
        }
    }
    closed(&p.root.join(&record), true);
    door_says(&record, true);
    closed(&p.root.join(&record), false);
    let events = ".bee/verdict-events.jsonl";
    closed(&p.root.join(events), true);
    let (code, text) = p.text(&p.root, &["verdict", "decide", "--request-id", "req-1", "--json"], &[]);
    assert!(code != 0 && text.contains(events) && !text.contains("no_plan"), "{code}: {text}");
    assert!(p.refused(&[]).contains(events));
    closed(&p.root.join(events), false);

    save(&p.root, ".bee/verdict-runs/zz/record.json", &elsewhere);
    save(&p.root, ".bee/verdict-runs/unfinished/check.log", "half");
    save(&p.root, ".bee/cells/other-2.json", r#"{"id": "other-2", "feature": "other", "status": "capped"}"#);
    save(&p.root, ".bee/runtime/workflows/other/state.json", r#"{"id": "other", "feature": "other", "status": "closed"}"#);
    let verdict = p.decide(&[]);
    assert_eq!(verdict["verification"], "verified", "{verdict:#}");
    let (code, text) = p.merge(&[]);
    assert_eq!(code, 0, "{text}");
}

#[test]
fn a_failed_check_still_rejects_beside_an_unclear_store_file_and_a_broken_record_hides_nothing() {
    let p = Lab::new("enforce");
    let tree = p.tree();
    p.lock();
    let broken = build(&tree, "broken");
    p.tested(&tree);
    p.submit(&broken);
    assert_eq!(p.see(&tree, "main", &[]).words(), ["rejected"; 3]);
    save(&p.root, ".bee/cells/foreign-1.json", "[]");
    let verdict = p.decide(&[]);
    assert_eq!(verdict["verification"], "rejected", "{verdict:#}");
    assert!(reasons(&verdict).contains("store_unreadable"), "{verdict:#}");
    std::fs::remove_file(p.root.join(".bee/cells/foreign-1.json")).unwrap();
    let records = ["affected", "full"].map(|stage| record_of(&p, stage, &broken));
    records.iter().for_each(|record| save(&p.root, record, "{\"schema\":"));
    let verdict = p.decide(&[]);
    assert_eq!(verdict["verification"], "unverified", "{verdict:#}");
    assert!(reasons(&verdict).contains("store_unreadable"), "{verdict:#}");
    p.refused(&[]);
}

#[test]
fn the_door_refuses_a_config_layer_that_is_there_and_unclear() {
    let layers = ["repo/.bee/config.local.json", "global/config.json"];
    let unclear = ["not JSON", "no object", "not text", "a folder"];
    let cases: Vec<(&str, &str, &str)> = layers.iter().flat_map(|layer| unclear.iter().chain(&["good"]).flat_map(|what| ["enforce", "off"].map(|mode| (*layer, *what, mode)))).collect();
    side_by_side(&cases, |(layer, what, mode)| {
        let p = Lab::new("enforce");
        let tree = p.tree();
        p.lock();
        let broken = build(&tree, "broken");
        p.tested(&tree);
        p.submit(&broken);
        save(&p.root, ".bee/config.json", config(mode, json!({})));
        git(&p.root, &["commit", "-q", "--allow-empty", "-am", "the mode"]);
        match *what {
            "not JSON" => save(&p.base, layer, "{\"acceptance\": {\"mode\": \"enforce\"},}"),
            "no object" => save(&p.base, layer, "[]"),
            "not text" => save(&p.base, layer, b"{\"note\": \"caf\xe9\"}"),
            "a folder" => save(&p.base, &format!("{layer}/inner.txt"), "x"),
            _ => save(&p.base, layer, "{}"),
        }
        let before = head(&p.root);
        let (code, text) = p.merge(&[]);
        let merges = *what == "good" && *mode == "off";
        assert_eq!((code == 0, head(&p.root) != before), (merges, merges), "{layer} {what} {mode}: {text}");
        assert_eq!(text.contains("does not know the acceptance mode"), *what != "good", "{layer} {what} {mode}: {text}");
        if *what != "good" {
            assert!(text.contains(layer.rsplit('/').next().unwrap()), "{layer} {what}: {text}");
        }
    });
}

fn linked(dir: &Path, at: &str, to: &str) {
    std::fs::create_dir_all(dir.join(at).parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(to, dir.join(at)).unwrap();
}

fn scripted(what: &str, body: &[u8]) -> Lab {
    let p = Lab::at("enforce", "main");
    let run = match what {
        "a linked script" => {
            save(&p.root, "tools/real.sh", body);
            linked(&p.root, "tool.sh", "tools/real.sh");
            "sh tool.sh"
        }
        "a linked folder" => {
            save(&p.root, "tools/real.sh", body);
            linked(&p.root, "scripts", "tools");
            "sh scripts/real.sh"
        }
        "a linked Makefile" => {
            save(&p.root, "tools/real.mk", [b"run:\n\t@".as_slice(), body].concat());
            linked(&p.root, "Makefile", "tools/real.mk");
            "make -s run"
        }
        _ => {
            save(&p.root, "tool.sh", [b"# caf\xe9\n".as_slice(), body].concat());
            "sh tool.sh"
        }
    };
    save(&p.root, &format!("{PAGES}/api.md"), page(&[value("seed"), runs("tool", run, "seed")]));
    commit(&p.root, what);
    p
}

const SCRIPTED: [&str; 4] = ["a linked script", "a linked folder", "a linked Makefile", "a byte that is no text"];

#[test]
fn a_right_build_is_verified_when_its_check_runs_an_odd_script() {
    side_by_side(&SCRIPTED, |what| {
        let p = scripted(what, b"cat app.txt\n");
        flows_to_the_merge(&p, "main", "seed and more", what);
    });
}

#[test]
fn a_command_that_goes_outward_is_seen_inside_an_odd_script() {
    side_by_side(&SCRIPTED, |what| {
        let p = scripted(what, b"cat app.txt\n");
        let tree = p.tree();
        p.lock();
        let script = if *what == "a byte that is no text" { "tool.sh" } else if *what == "a linked Makefile" { "tools/real.mk" } else { "tools/real.sh" };
        let body = if *what == "a linked Makefile" { b"run:\n\t@cat app.txt\n\t@false && terraform apply\n".to_vec() } else { b"cat app.txt\n# caf\xe9\nfalse && terraform apply\n".to_vec() };
        save(&tree, script, body);
        let run = match *what {
            "a linked script" => "sh tool.sh",
            "a linked folder" => "sh scripts/real.sh",
            "a linked Makefile" => "make -s run",
            _ => "sh tool.sh",
        };
        save(&tree, &format!("{PAGES}/api.md"), page(&[value("seed"), runs("tool", run, "seed"), runs("again", run, "seed")]));
        let sha = build(&tree, "seed and more");
        p.tested(&tree);
        p.submit(&sha);
        let affected = p.affected(&tree, "main", &[]);
        let refused: Vec<&str> = affected["planned"].as_array().into_iter().flatten().filter(|item| item.to_string().contains("run_refused")).filter_map(|item| item["check"].as_str()).collect();
        assert_eq!(refused, ["again"], "{what}: {affected:#}");
    });
}

fn ready(p: &Lab, text: &str) -> (PathBuf, String) {
    let tree = p.tree();
    p.lock();
    let sha = build(&tree, text);
    p.tested(&tree);
    p.submit(&sha);
    (tree, sha)
}

#[test]
fn the_ways_out_for_main_and_master_work_when_a_person_follows_them() {
    for (hosted, text, wanted) in [(true, "seed and more", "verified"), (true, "broken", "rejected"), (false, "seed and more", "verified"), (false, "broken", "rejected")] {
        let p = Lab::at("enforce", "master");
        map(&p.root, "bro");
        git(&p.root, &["checkout", "-q", "--orphan", "main"]);
        map(&p.root, "seed");
        if hosted {
            let bare = p.base.join("origin.git");
            git(&p.base, &["init", "-q", "--bare", "-b", "main", bare.to_str().unwrap()]);
            git(&p.root, &["remote", "add", "origin", bare.to_str().unwrap()]);
            git(&p.root, &["push", "-q", "origin", "main", "master"]);
            git(&p.root, &["remote", "set-head", "origin", "-d"]);
        }
        let (tree, _) = ready(&p, text);
        let before = p.see(&tree, "main", &[]);
        assert!(!before.words().contains(&"verified"), "{hosted} {text}: {:?}", before.said());
        assert!(before.said()[0].contains("git remote set-head origin --auto"), "{}", before.said()[0]);
        if hosted {
            git(&p.root, &["remote", "set-head", "origin", "--auto"]);
        } else {
            git(&p.root, &["branch", "-m", "master", "old-master"]);
        }
        let after = p.see(&tree, "main", &[]);
        assert_eq!(after.words(), [wanted; 3], "{hosted} {text}: {:?}", after.said());
        assert_eq!(p.merge(&[]).0 == 0, wanted == "verified", "{hosted} {text}");
    }
}

#[test]
fn a_build_of_the_old_history_is_never_verified_or_merged_beside_a_new_main() {
    for how in ["no remote", "both pushed", "origin names main", "a new history of an agent"] {
        let p = Lab::at("enforce", if how == "a new history of an agent" { "main" } else { "master" });
        if how == "a new history of an agent" {
            map(&p.root, "seed");
            git(&p.root, &["checkout", "-q", "--orphan", "x"]);
            map(&p.root, "bro");
            git(&p.root, &["branch", "master"]);
        } else {
            map(&p.root, "bro");
            git(&p.root, &["checkout", "-q", "--orphan", "main"]);
            map(&p.root, "seed");
            if how != "no remote" {
                let bare = p.base.join("origin.git");
                git(&p.base, &["init", "-q", "--bare", "-b", "main", bare.to_str().unwrap()]);
                git(&p.root, &["remote", "add", "origin", bare.to_str().unwrap()]);
                git(&p.root, &["push", "-q", "origin", "main", "master"]);
                git(&p.root, &["remote", "set-head", "origin", if how == "both pushed" { "-d" } else { "--auto" }]);
            }
            git(&p.root, &["checkout", "-q", "-b", "x", "master"]);
        }
        let (tree, _) = ready(&p, "broken");
        let seen = p.see(&tree, "x", &[]);
        assert_eq!(seen.words(), ["unverified"; 3], "{how}: {:?}", seen.said());
        assert!(reasons(&seen.verdict).contains("target_unreadable"), "{how}: {:#}", seen.verdict);
        p.refused(&[]);
    }
}

#[test]
fn a_normal_or_an_old_store_refuses_no_right_build() {
    let p = Lab::new("enforce");
    let (tree, _) = ready(&p, "seed and more");
    assert_eq!(p.see(&tree, "main", &[]).words(), ["verified"; 3]);
    let files = [
        (".bee/cells/old-1.json", r#"{"id": "old-1", "feature": "past", "status": "capped"}"#),
        (".bee/cells/old-2.json", r#"{"id": "old-2", "title": "no feature", "status": "done", "verify": null}"#),
        (".bee/cells/.gitkeep", ""),
        (".bee/cells/README.md", "words"),
        (".bee/cells/one.json.tmp-1-0-00000000", "{\"id\":"),
        (".bee/cells/archive/past/old-3.json", r#"{"id": "old-3", "feature": "past", "status": "capped"}"#),
        (".bee/reviews/notes.md", "words"),
        (".bee/reviews/past.json", r#"{"id": "past", "status": "closed", "findings": []}"#),
        (".bee/runtime/workflows/past/state.json", r#"{"id": "past", "feature": "past", "status": "closed", "gates": {"context": true, "shape": false}}"#),
        (".bee/runtime/workflows/lone/state.json", r#"{"id": "lone"}"#),
        (".bee/runtime/workflows/empty/notes.txt", "x"),
        (".bee/runtime/workflows/.DS_Store", "x"),
        (".bee/verdict-runs/.DS_Store", "x"),
        (".bee/verdict-runs/run-old/record.json", r#"{"schema": "bee-verify/1", "stage": "full", "conclusion": "rejected"}"#),
        (".bee/verdict-runs/run-half/owner.json", "{"),
        (".bee/verdict-runs/run-half/record.json.tmp-1", "{"),
        (".bee/state.json", r#"{"schema_version": "1.0", "phase": "idle", "approved_gates": {"context": false}, "workers": []}"#),
    ];
    for (file, body) in files {
        save(&p.root, file, body);
        let verdict = p.decide(&[]);
        assert_eq!(verdict["verification"], "verified", "{file}: {verdict:#}");
    }
    assert_eq!(p.json(&tree, &["verdict", "show", "--request-id", "req-1", "--json"], &[])["verification"], "verified");
    save(&tree, "app.txt", "seed not committed");
    assert_ne!(p.affected(&tree, "main", &[])["conclusion"], "verified");
    git(&tree, &["checkout", "-q", "app.txt"]);
    assert_eq!(p.decide(&[])["verification"], "verified");
    let (code, text) = p.merge(&[]);
    assert_eq!(code, 0, "{text}");
}

fn started(p: &Lab, dir: &Path, args: &[&str]) -> std::process::Child {
    let null = std::process::Stdio::null;
    let mut command = Command::new(env!("CARGO_BIN_EXE_bee"));
    command.args(args).current_dir(dir).env_clear().env("PATH", std::env::var("PATH").unwrap()).env("HOME", &p.base).env("BEEHIVE_CONFIG_DIR", p.base.join("global"));
    command.stdout(null()).stderr(null()).spawn().unwrap()
}

#[test]
fn a_run_that_was_killed_in_the_middle_blocks_nothing_and_a_half_row_is_named() {
    let p = Lab::at("enforce", "main");
    let mut slow = runs("slow", "sleep 2; cat app.txt", "seed");
    slow["cost"]["secs"] = json!(5);
    save(&p.root, &format!("{PAGES}/api.md"), page(&[value("seed"), slow]));
    commit(&p.root, "a slow check");
    let (tree, _) = ready(&p, "seed and more");
    let held = || std::fs::read_dir(p.root.join(".bee/verdict-runs")).unwrap().flatten().filter(|run| !run.path().join("run.json").exists()).count();
    let mut child = started(&p, &tree, &["verify", "affected", "--json", "--fresh", "--base", "main", "--with-full-tests", "no test map"]);
    for _ in 0..200 {
        if held() > 0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    std::thread::sleep(std::time::Duration::from_millis(200));
    child.kill().unwrap();
    child.wait().unwrap();
    let unfinished = std::fs::read_dir(p.root.join(".bee/verdict-runs")).unwrap().flatten().filter(|run| !run.path().join("run.json").exists() && !run.path().join("record.json").exists()).count();
    assert_eq!(unfinished, 1);
    let seen = p.see(&tree, "main", &[]);
    assert_eq!(seen.words(), ["verified"; 3], "{:?}", seen.said());
    let events = p.root.join(".bee/verdict-events.jsonl");
    let was = std::fs::read(&events).unwrap();
    std::fs::write(&events, [&was[..], b"{\"request_id\": \"req-9\", \"ki"].concat()).unwrap();
    let verdict = p.decide(&[]);
    assert_eq!(verdict["verification"], "unverified", "{verdict:#}");
    assert!(verdict["map_gaps"].to_string().contains("verdict-events.jsonl holds a line that cannot be read"), "{verdict:#}");
    std::fs::write(&events, was).unwrap();
    assert_eq!(p.decide(&[])["verification"], "verified");
    let (code, text) = p.merge(&[]);
    assert_eq!(code, 0, "{text}");
}

#[test]
fn a_verdict_stays_while_other_commands_write_the_store() {
    use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
    let p = Lab::new("enforce");
    let (tree, _) = ready(&p, "seed and more");
    assert_eq!(p.see(&tree, "main", &[]).words(), ["verified"; 3]);
    let (code, text) = p.text(&p.root, &["worktree", "new", "--feature", "side"], &[]);
    assert_eq!(code, 0, "{text}");
    let side = p.base.join("repo--wt--side");
    build(&side, "seed aside");
    save(&p.root, ".bee/state.json", r#"{"phase": "swarming", "approved_gates": {"context": true, "shape": true, "execution": true, "review": false}}"#);
    let plan = std::fs::read_to_string(p.base.join("plan.json")).unwrap().replace("\"feature\":\"demo\"", "\"feature\":\"side\"");
    let done = AtomicBool::new(false);
    let seen = std::thread::scope(|scope| {
        let cells = scope.spawn(|| {
            for n in 0..12 {
                let id = format!("side-{n}");
                let cell = json!({"id": id, "feature": "side", "title": "t", "lane": "tiny", "role": "code", "action": "x ".repeat(20000), "verify": "true", "files": ["other.txt"], "must_haves": {"truths": ["t"]}, "deps": [], "affects_skills": [], "affects_specs": []});
                save(&p.base, "cell.json", cell.to_string());
                let report = r#"{"outcome":"done","commit":"none","files":["other.txt"],"tests":"true — green:unit — x","deviations":[]}"#;
                for args in [&["cells", "add", "--file", p.base.join("cell.json").to_str().unwrap()][..], &["cells", "claim", "--id", &id, "--worker", "w1"], &["cells", "cap", "--id", &id, "--report", report, "--files", "other.txt", "--outcome", "done"]] {
                    let (code, text) = p.text(&p.root, args, &[]);
                    if code != 0 {
                        done.store(true, SeqCst);
                        panic!("{args:?}: {text}");
                    }
                }
            }
            done.store(true, SeqCst);
        });
        scope.spawn(|| {
            while !done.load(SeqCst) {
                p.affected(&side, "main", &[]);
            }
        });
        scope.spawn(|| {
            for n in 0.. {
                if done.load(SeqCst) {
                    break;
                }
                save(&p.base, "other.json", plan.replace("req-1", &format!("other-{n}")));
                p.text(&p.root, &["verdict", "plan", "lock", "--file", p.base.join("other.json").to_str().unwrap(), "--json"], &[]);
            }
        });
        let mut seen = Vec::new();
        while !done.load(SeqCst) {
            seen.push(p.show());
        }
        cells.join().unwrap();
        seen
    });
    assert!(!seen.is_empty());
    for verdict in seen {
        assert_eq!(verdict["verification"], "verified", "{verdict:#}");
    }
}

#[test]
fn the_door_treats_each_form_of_each_config_layer_the_same_in_each_mode() {
    let layers = ["repo/.bee/config.json", "repo/.bee/config.local.json", "global/config.json", "repo/.bee/team.json"];
    let forms = ["absent", "right", "", "{\"acceptance\": {\"mo", "[]", "null"];
    let cases: Vec<(&str, &str, &str)> = layers.iter().flat_map(|layer| forms.iter().flat_map(|form| ["off", "observe", "enforce"].map(|mode| (*layer, *form, mode)))).collect();
    side_by_side(&cases, |(layer, form, mode)| {
        let p = Lab::new("enforce");
        ready(&p, "broken");
        save(&p.root, ".bee/config.json", config(mode, json!({})));
        let project = *layer == "repo/.bee/config.json";
        match *form {
            "absent" if project => std::fs::remove_file(p.base.join(layer)).unwrap(),
            "right" if !project => save(&p.base, layer, "{}"),
            "absent" | "right" => {}
            _ => save(&p.base, layer, form),
        }
        commit(&p.root, "the layer");
        let (code, text) = p.merge(&[]);
        let unclear = !["absent", "right"].contains(form) && *layer != "repo/.bee/team.json";
        let enforced = *mode == "enforce" && !(project && *form == "absent");
        assert_eq!(code == 0, !unclear && !enforced, "{layer} {form:?} {mode}: {text}");
        assert_eq!(text.contains("does not know the acceptance mode"), unclear, "{layer} {form:?} {mode}: {text}");
    });
}

#[test]
fn a_chain_of_links_is_followed_and_an_outward_command_behind_a_link_is_never_verified() {
    side_by_side(&["a chain", "a loop"], |what| {
        let p = Lab::at("enforce", "main");
        let at = match *what {
            "a chain" => {
                linked(&p.root, "tool.sh", "links/two.sh");
                linked(&p.root, "links/two.sh", "../three.sh");
                linked(&p.root, "three.sh", "tools/real.sh");
                "repo/tools/real.sh"
            }
            _ => {
                linked(&p.root, "tool.sh", "two.sh");
                linked(&p.root, "two.sh", "tool.sh");
                "repo/tools/real.sh"
            }
        };
        save(&p.base, at, "cat app.txt\n");
        let run = if *what == "a loop" { "sh tool.sh; cat app.txt" } else { "sh tool.sh" };
        save(&p.root, &format!("{PAGES}/api.md"), page(&[value("seed"), runs("tool", run, "seed")]));
        commit(&p.root, what);
        if *what == "a chain" {
            let (tree, _) = ready(&p, "seed and more");
            let seen = p.see(&tree, "main", &[]);
            assert_eq!(seen.words(), ["verified"; 3], "{:?}", seen.said());
        }
        let tree = if *what == "a chain" { p.base.join("repo--wt--demo") } else { ready(&p, "seed").0 };
        save(&p.base, &at.replace("repo/", "repo--wt--demo/"), "cat app.txt\nfalse && terraform apply\ntrue\n");
        save(&tree, &format!("{PAGES}/api.md"), page(&[value("seed"), runs("tool", run, "seed"), runs("again", run, "seed")]));
        let sha = build(&tree, "seed and even more");
        p.tested(&tree);
        p.submit(&sha);
        let seen = p.see(&tree, "main", &[]);
        assert_eq!(seen.words(), ["unverified"; 3], "{what}: {:?}", seen.said());
        assert_eq!(seen.affected.to_string().contains("run_refused"), *what == "a chain", "{what}: {:#}", seen.affected);
        p.refused(&[]);
    });
}

#[test]
fn a_plan_locked_while_main_was_unclear_gives_way_to_a_new_plan_after_the_repair() {
    let p = Lab::new("enforce");
    save(&p.root, &format!("{PAGES}/api.md"), not_text("seed"));
    commit(&p.root, "an unclear page");
    let (tree, _) = ready(&p, "seed and more");
    let unclear = p.see(&tree, "main", &[]);
    assert_eq!(unclear.words(), ["unverified"; 3]);
    assert!(unclear.said()[2].contains("make a new plan with a new request id"), "{}", unclear.said()[2]);
    save(&p.root, &format!("{PAGES}/api.md"), page(&[value("seed")]));
    commit(&p.root, "a person repairs the page");
    git(&tree, &["merge", "-q", "--no-edit", "main"]);
    let sha = head(&tree);
    p.tested(&tree);
    p.affected(&tree, "main", &[]);
    save(&p.base, "next.json", std::fs::read_to_string(p.base.join("plan.json")).unwrap().replace("req-1", "req-2"));
    for args in [&["plan", "lock", "--file", p.base.join("next.json").to_str().unwrap()][..], &["submit", "--request-id", "req-2", "--revision", &sha, "--worker", "worker-1"], &["run", "--request-id", "req-2", "--revision", &sha]] {
        let (code, text) = p.text(&p.root, &[&["verdict"], args, &["--json"]].concat(), &[]);
        assert_eq!(code, 0, "{text}");
    }
    let verdict = p.json(&p.root, &["verdict", "decide", "--request-id", "req-2", "--json"], &[]);
    assert_eq!(verdict["verification"], "verified", "{verdict:#}");
    let (code, text) = p.merge(&[]);
    assert_eq!(code, 0, "{text}");
}

fn marked(dir: &Path, at: &str) {
    let was = std::fs::read(dir.join(at)).unwrap();
    save(dir, at, [b"\xef\xbb\xbf".as_slice(), &was].concat());
}

#[test]
fn a_review_with_an_open_p1_and_a_byte_order_mark_still_rejects() {
    for finding in ["open", "none"] {
        let p = Lab::new("enforce");
        let (tree, _) = ready(&p, "seed and more");
        let findings = if finding == "open" { json!([{"id": "f1", "severity": "P1", "status": "open", "cell": "task-1"}]) } else { json!([]) };
        save(&p.root, ".bee/reviews/r1.json", json!({"id": "r1", "findings": findings}).to_string());
        marked(&p.root, ".bee/reviews/r1.json");
        let seen = p.see(&tree, "main", &[]);
        if finding == "open" {
            assert_eq!(seen.verdict["verification"], "rejected", "{:#}", seen.verdict);
            assert!(reasons(&seen.verdict).contains("open_p1"), "{:#}", seen.verdict);
            p.refused(&[]);
        } else {
            assert_eq!(seen.verdict["verification"], "verified", "{:#}", seen.verdict);
            let (code, text) = p.merge(&[]);
            assert_eq!(code, 0, "{text}");
        }
    }
}

#[test]
fn a_failed_run_record_with_a_byte_order_mark_still_rejects_a_later_pass() {
    let p = Lab::at("enforce", "main");
    let run = format!("cat {}", p.base.join("flag.txt").display());
    save(&p.root, &format!("{PAGES}/api.md"), page(&[value("seed"), runs("flaky", &run, "good")]));
    commit(&p.root, "a check that reads a flag");
    let (tree, right) = ready(&p, "seed and more");
    save(&p.base, "flag.txt", "bad");
    p.affected(&tree, "main", &[]);
    let record = record_of(&p, "affected", &right);
    save(&p.base, "flag.txt", "good");
    p.affected(&tree, "main", &[]);
    marked(&p.root, &record);
    let verdict = p.decide(&[]);
    assert_eq!(verdict["verification"], "rejected", "{verdict:#}");
    assert!(reasons(&verdict).contains("duty_failed"), "{verdict:#}");
    p.refused(&[]);
}

#[test]
fn a_row_store_with_a_byte_order_mark_is_read() {
    let p = Lab::new("enforce");
    let (tree, _) = ready(&p, "seed and more");
    assert_eq!(p.see(&tree, "main", &[]).words(), ["verified"; 3]);
    marked(&p.root, ".bee/verdict-events.jsonl");
    marked(&p.root, ".bee/verdicts.jsonl");
    let verdict = p.decide(&[]);
    assert_eq!(verdict["verification"], "verified", "{verdict:#}");
    let (code, text) = p.merge(&[]);
    assert_eq!(code, 0, "{text}");
}

#[test]
fn a_user_gate_in_a_workflow_record_with_a_byte_order_mark_is_read() {
    let p = Lab::new("enforce");
    let tree = p.tree();
    p.lock();
    let right = build(&tree, "seed and more");
    p.tested(&tree);
    let plan = std::fs::read_to_string(p.base.join("plan.json")).unwrap().replace("req-1", "req-2").replace("\"uat_required\":false", "\"uat_required\":true");
    save(&p.base, "uat.json", plan);
    let line = json!({"case": "one", "outcome": "pass", "expected": "right", "actual": "right", "evidence": ["note.txt"], "reproduce": "sh journeys/replay.sh"});
    save(&p.base, "lines.jsonl", format!("{line}\n"));
    let file = p.base.join("uat.json");
    for args in [&["plan", "lock", "--file", file.to_str().unwrap()][..], &["submit", "--request-id", "req-2", "--revision", &right, "--worker", "worker-1"], &["run", "--request-id", "req-2", "--revision", &right]] {
        let (code, text) = p.text(&p.root, &[&["verdict"], args, &["--json"]].concat(), &[]);
        assert_eq!(code, 0, "{text}");
    }
    p.affected(&tree, "main", &[]);
    let decide = || p.json(&p.root, &["verdict", "decide", "--request-id", "req-2", "--json"], &[]);
    let waiting = decide();
    let at = ".bee/runtime/workflows/demo-flow/state.json";
    let gates = json!({"uat": {"approved": true, "actor": "user", "at": "2099-01-01T00:00:00.000Z"}});
    save(&p.root, at, json!({"id": "demo-flow", "feature": "demo", "status": "open", "gates": gates}).to_string());
    let plain = decide();
    assert_eq!((&waiting["acceptance"]["state"], &plain["acceptance"]["state"]), (&json!("pending_human"), &json!("accepted")), "{waiting:#} {plain:#}");
    marked(&p.root, at);
    let with_mark = decide();
    assert_eq!(with_mark["acceptance"]["state"], "accepted", "{with_mark:#}");
}

#[test]
fn a_name_that_a_scan_only_tries_behind_a_link_refuses_no_right_build() {
    side_by_side(&["make -C", "an optional source", "python -c", "a link to the top"], |what| {
        let p = Lab::at("enforce", "main");
        let run = match *what {
            "make -C" => {
                save(&p.root, "tools/Makefile", "run:\n\t@cat ../app.txt\n");
                linked(&p.root, "scripts", "tools");
                "make -s -C scripts run"
            }
            "an optional source" => {
                save(&p.root, "tools/real.sh", "if [ -f gen/env.sh ]; then . gen/env.sh; fi\ncat app.txt\n");
                linked(&p.root, "scripts", "tools");
                "sh scripts/real.sh"
            }
            "python -c" => {
                save(&p.root, "tools/real.sh", "python3 -c 'print(1)'\ncat app.txt\n");
                linked(&p.root, "scripts", "tools");
                "sh scripts/real.sh"
            }
            _ => {
                save(&p.root, "tool.sh", "cat app.txt\n");
                linked(&p.root, "src/example", "..");
                "sh src/example/tool.sh"
            }
        };
        save(&p.root, &format!("{PAGES}/api.md"), page(&[value("seed"), runs("tool", run, "seed")]));
        commit(&p.root, what);
        flows_to_the_merge(&p, "main", "seed and more", what);
    });
}

#[test]
fn a_script_link_that_leaves_the_commit_is_like_the_same_path_without_a_link() {
    side_by_side(&["outside the repository", "a program of the system", "an ignored file", "no link"], |what| {
        let p = Lab::at("enforce", "main");
        let run = match *what {
            "outside the repository" => {
                save(&p.base, "outside/real.sh", "cat app.txt\n");
                linked(&p.root, "tool.sh", p.base.join("outside/real.sh").to_str().unwrap());
                "sh tool.sh"
            }
            "a program of the system" => {
                linked(&p.root, "bin/show", "/bin/grep");
                "bin/show seed app.txt"
            }
            _ => {
                save(&p.root, ".gitignore", ".bee/*\n!.bee/config.json\n!.bee/onboarding.json\n!.bee/verify/\ngen/\n");
                save(&p.root, "make.sh", "mkdir -p gen\necho 'cat app.txt' > gen/tool.sh\n");
                if *what == "an ignored file" {
                    linked(&p.root, "tool.sh", "gen/tool.sh");
                    "sh make.sh; sh tool.sh"
                } else {
                    "sh make.sh; sh gen/tool.sh"
                }
            }
        };
        save(&p.root, &format!("{PAGES}/api.md"), page(&[value("seed"), runs("tool", run, "seed")]));
        commit(&p.root, what);
        flows_to_the_merge(&p, "main", "seed and more", what);
    });
}

#[test]
fn an_outward_command_is_seen_behind_two_dots_after_a_linked_folder_and_behind_a_long_chain() {
    side_by_side(&["two dots", "a long chain"], |what| {
        let p = Lab::at("enforce", "main");
        let script = if *what == "two dots" {
            save(&p.root, "tools/sub/keep.txt", "kept");
            save(&p.root, "tools/real.sh", "cat app.txt\n");
            save(&p.root, "real.sh", "cat app.txt\n");
            linked(&p.root, "sub", "tools/sub");
            linked(&p.root, "tool.sh", "sub/../real.sh");
            "tools/real.sh"
        } else {
            save(&p.root, "tools/real.sh", "cat app.txt\n");
            linked(&p.root, "tool.sh", "links/1.sh");
            for step in 1..12 {
                linked(&p.root, &format!("links/{step}.sh"), &format!("{}.sh", step + 1));
            }
            linked(&p.root, "links/12.sh", "../tools/real.sh");
            "tools/real.sh"
        };
        save(&p.root, &format!("{PAGES}/api.md"), page(&[value("seed"), runs("tool", "sh tool.sh", "seed")]));
        commit(&p.root, what);
        let (tree, _) = ready(&p, "seed and more");
        let seen = p.see(&tree, "main", &[]);
        assert_eq!(seen.words(), ["verified"; 3], "{what}: {:?}", seen.said());
        save(&tree, script, "cat app.txt\nfalse && terraform apply\ntrue\n");
        save(&tree, &format!("{PAGES}/api.md"), page(&[value("seed"), runs("tool", "sh tool.sh", "seed"), runs("again", "sh tool.sh", "seed")]));
        let sha = build(&tree, "seed and even more");
        p.tested(&tree);
        p.submit(&sha);
        let affected = p.affected(&tree, "main", &[]);
        assert!(affected.to_string().contains("run_refused"), "{what}: {affected:#}");
        assert_eq!(p.decide(&[])["verification"], "unverified", "{what}");
        p.refused(&[]);
    });
}

const BROKEN_MANIFESTS: [(&str, &str); 8] = [
    ("an open inline table", "[package]\nname = \"b\"\n\n[dependencies]\na = { path = \"../a\"\n"),
    ("an open section header", "[package]\nname = \"b\"\n\n[dependencies\na = { path = \"../a\" }\n"),
    ("an open string", "[package]\nname = \"b\n\n[dependencies]\na = { path = \"../a\" }\n"),
    ("an open array", "[workspace]\nmembers = [\"x\",\n\n[package]\nname = \"b\"\n\n[dependencies]\na = { path = \"../a\" }\n"),
    ("a path with no quotes", "[package]\nname = \"b\"\n\n[dependencies]\na = { path = ../a }\n"),
    ("a merge marker", "[package]\nname = \"b\"\n\n[dependencies]\n<<<<<<< HEAD\na = { path = \"../a\" }\n"),
    ("a package with no name", "[package]\nversion = \"1\"\n\n[dependencies]\na = { path = \"../a\" }\n"),
    ("a name that is no string", "[package]\nname = 5\n\n[dependencies]\na = { path = \"../a\" }\n"),
];

const RIGHT_MANIFESTS: [(&str, &str); 4] = [
    ("an inline table over lines", "[package]\nname = \"b\"\n\n[dependencies]\na = {\n    path = \"../a\", # here\n}\n"),
    ("quoted and dotted keys", "package.name = 'b'\n\n[\"dependencies\"]\n\"a\".\"path\" = '../a'\n"),
    ("a renamed package in a target section", "[package]\nname = \"b\"\n\n[target.'cfg(unix)'.dependencies.other]\npackage = \"a\"\npath = \"../a\"\n"),
    ("long strings", "[package]\nname = \"\"\"b\"\"\"\ndescription = '''\n[dependencies]\n'''\n\n[dependencies]\na = { path = \"\"\"../a\"\"\" }\n"),
];

fn manifests(manifest: &str, at_main: bool) -> (Lab, PathBuf) {
    let p = Lab::at("enforce", "main");
    let good = "[package]\nname = \"b\"\n\n[dependencies]\na = { path = \"../a\" }\n";
    save(&p.root, "app.txt", "bro seed");
    save(&p.root, &format!("{PAGES}/api.md"), page(&[value("bro")]));
    save(&p.root, "a/Cargo.toml", "[package]\nname = \"a\"\n");
    save(&p.root, "a/app.txt", "seed");
    save(&p.root, &format!("{PAGES}/b.md"), page_of(&["b/**"], &[runs("inner", "cat a/app.txt", "seed")]));
    save(&p.root, &format!("{PAGES}/a.md"), page_of(&["a/**"], &[runs("outer", "echo outer", "outer")]));
    save(&p.root, "b/Cargo.toml", if at_main { manifest } else { good });
    commit(&p.root, "main");
    let tree = p.tree();
    p.lock();
    if !at_main {
        save(&tree, "b/Cargo.toml", manifest);
    }
    save(&tree, "a/app.txt", "broken");
    let sha = build(&tree, "broken");
    p.tested(&tree);
    p.submit(&sha);
    (p, tree)
}

#[test]
fn a_cargo_manifest_that_bee_cannot_read_merges_nothing() {
    let cases: Vec<(bool, &str, &str)> = BROKEN_MANIFESTS.iter().flat_map(|(what, text)| [true, false].map(|at_main| (at_main, *what, *text))).collect();
    side_by_side(&cases, |(at_main, what, text)| {
        let (p, tree) = manifests(text, *at_main);
        let seen = narrow(&p, &tree);
        assert!(!seen.words().contains(&"verified"), "{what} {at_main}: {:?}", seen.said());
        assert!(reasons(&seen.verdict).contains("commit_unreadable"), "{what} {at_main}: {:#}", seen.verdict);
        assert!(seen.said()[0].contains("b/Cargo.toml at "), "{what} {at_main}: {}", seen.said()[0]);
        p.refused(&[]);
    });
}

#[test]
fn a_valid_cargo_manifest_in_another_form_keeps_its_dependency() {
    side_by_side(&RIGHT_MANIFESTS, |(what, text)| {
        let (p, tree) = manifests(text, true);
        let seen = p.see(&tree, "main", &[]);
        assert_eq!(seen.words(), ["rejected"; 3], "{what}: {:?}", seen.said());
        assert!(!reasons(&seen.verdict).contains("commit_unreadable"), "{what}: {:#}", seen.verdict);
        p.refused(&[]);
    });
}

#[test]
fn an_unclear_base_of_a_caller_is_named_as_that_base() {
    let p = Lab::new("enforce");
    let tree = p.tree();
    p.lock();
    save(&tree, &format!("{PAGES}/api.md"), not_text("seed"));
    let odd = commit(&tree, "an unclear page on the branch");
    save(&tree, &format!("{PAGES}/api.md"), page(&[value("seed")]));
    let sha = build(&tree, "seed and more");
    p.tested(&tree);
    p.submit(&sha);
    let said = p.affected(&tree, &odd, &[])["reasons"].to_string();
    assert!(said.contains("it is a part of the base ") && !said.contains("part of the default branch"), "{said}");
    assert!(said.contains("new request id"), "{said}");
}

#[test]
fn a_review_with_a_byte_order_mark_still_blocks_a_cap() {
    side_by_side(&["no review", "plain", "marked"], |what| {
        let p = Lab::at("off", "main");
        save(&p.root, ".bee/config.json", config("off", json!({"cells": {"cap_proof_mode": "enforce"}})));
        save(&p.root, ".bee/state.json", r#"{"phase": "swarming", "approved_gates": {"context": true, "shape": true, "execution": true, "review": false}}"#);
        save(&p.root, "other.txt", "x");
        let cell = json!({"id": "side-1", "feature": "side", "title": "t", "lane": "tiny", "role": "code", "action": "x", "verify": "true", "files": ["other.txt"], "must_haves": {"truths": ["t"]}, "deps": [], "affects_skills": [], "affects_specs": []});
        save(&p.base, "cell.json", cell.to_string());
        for args in [&["cells", "add", "--file", p.base.join("cell.json").to_str().unwrap()][..], &["cells", "claim", "--id", "side-1", "--worker", "w1"]] {
            let (code, text) = p.text(&p.root, args, &[]);
            assert_eq!(code, 0, "{text}");
        }
        let review = ".bee/reviews/r1.json";
        if *what != "no review" {
            save(&p.root, review, json!({"id": "r1", "findings": [{"id": "f1", "severity": "P1", "status": "open", "cell": "side-1"}]}).to_string());
        }
        if *what == "marked" {
            marked(&p.root, review);
        }
        let report = r#"{"outcome":"done","commit":"none","files":["other.txt"],"tests":"true — green:unit — x","deviations":[]}"#;
        let (code, text) = p.text(&p.root, &["cells", "cap", "--id", "side-1", "--report", report, "--files", "other.txt", "--outcome", "done"], &[]);
        assert_eq!((code == 0, text.contains("open P1 review finding")), (*what == "no review", *what != "no review"), "{what}: {text}");
    });
}

#[test]
fn a_byte_order_mark_on_any_other_store_file_or_config_layer_hides_nothing_and_refuses_no_right_build() {
    let files = [
        (".bee/state.json", "{\"feature\": \"demo\"}"),
        (".bee/runtime/workflows/demo-flow/state.json", "{\"id\": \"demo-flow\", \"feature\": \"demo\", \"status\": \"active\"}"),
        (".bee/runtime/workflows/other/state.json", "{\"id\": \"other\", \"feature\": \"other\", \"status\": \"closed\"}"),
        (".bee/cells/other-2.json", "{\"id\": \"other-2\", \"feature\": \"other\", \"status\": \"capped\"}"),
        (".bee/config.json", ""),
        (".bee/config.local.json", "{}"),
        ("../global/config.json", "{}"),
        (".bee/team.json", "{}"),
        ("../repo--wt--demo/.bee/runtime/worktree-identity.json", ""),
        ("run.json", ""),
    ];
    let cases: Vec<(&str, &str, &str)> = files.iter().flat_map(|(file, body)| ["seed and more", "broken"].map(|text| (*file, *body, text))).collect();
    side_by_side(&cases, |(file, body, text)| {
        let p = Lab::new("enforce");
        let (tree, _) = ready(&p, text);
        let right = *text == "seed and more";
        assert_eq!(p.see(&tree, "main", &[]).words(), [if right { "verified" } else { "rejected" }; 3], "{file}");
        let at = if *file == "run.json" {
            let run = std::fs::read_dir(p.root.join(".bee/verdict-runs")).unwrap().flatten().find(|run| run.path().join("run.json").is_file()).unwrap();
            format!(".bee/verdict-runs/{}/run.json", run.file_name().to_str().unwrap())
        } else {
            file.to_string()
        };
        if !p.root.join(&at).exists() {
            save(&p.root, &at, body);
        }
        marked(&p.root, &at);
        let verdict = p.decide(&[]);
        if *file == "run.json" {
            assert_eq!(verdict["verification"], "unverified", "{text}: {verdict:#}");
            assert!(reasons(&verdict).contains("run_record_changed"), "{text}: {verdict:#}");
            p.refused(&[]);
            return;
        }
        assert_eq!(verdict["verification"], if right { "verified" } else { "rejected" }, "{file}: {verdict:#}");
        git(&p.root, &["commit", "-q", "--allow-empty", "-am", "a mark"]);
        if right {
            let (code, text) = p.merge(&[]);
            assert_eq!(code, 0, "{file}: {text}");
        } else {
            p.refused(&[]);
        }
    });
}

#[test]
fn a_broken_entry_beside_a_user_gate_gives_no_gate_that_no_user_gave() {
    let gate = |approved: Value, actor: Value, at: &str| json!({"approved": approved, "actor": actor, "at": at});
    let (later, earlier) = ("2099-01-01T00:00:00.000Z", "2001-01-01T00:00:00.000Z");
    let cases = [
        ("the user", "uat", gate(json!(true), json!("user"), later), "f1", "active", true),
        ("bee itself", "uat", gate(json!(true), json!("auto"), later), "f1", "active", false),
        ("nobody", "uat", gate(json!(true), Value::Null, later), "f1", "active", false),
        ("no approval", "uat", gate(json!(false), json!("user"), later), "f1", "active", false),
        ("a text for the approval", "uat", gate(json!("true"), json!("user"), later), "f1", "active", false),
        ("before the build", "uat", gate(json!(true), json!("user"), earlier), "f1", "active", false),
        ("another gate", "execution", gate(json!(true), json!("user"), later), "f1", "active", false),
        ("a closed workflow", "uat", gate(json!(true), json!("user"), later), "f1", "closed", false),
        ("another name", "uat", gate(json!(true), json!("user"), later), "f2", "active", false),
    ];
    side_by_side(&cases, |(what, name, entry, id, status, counts)| {
        let p = Lab::new("enforce");
        let tree = p.tree();
        p.lock();
        let right = build(&tree, "seed and more");
        p.tested(&tree);
        let plan = std::fs::read_to_string(p.base.join("plan.json")).unwrap().replace("req-1", "req-2").replace("\"uat_required\":false", "\"uat_required\":true");
        save(&p.base, "uat.json", plan);
        let line = json!({"case": "one", "outcome": "pass", "expected": "right", "actual": "right", "evidence": ["note.txt"], "reproduce": "sh journeys/replay.sh"});
        save(&p.base, "lines.jsonl", format!("{line}\n"));
        let file = p.base.join("uat.json");
        for args in [&["plan", "lock", "--file", file.to_str().unwrap()][..], &["submit", "--request-id", "req-2", "--revision", &right, "--worker", "worker-1"], &["run", "--request-id", "req-2", "--revision", &right]] {
            let (code, text) = p.text(&p.root, &[&["verdict"], args, &["--json"]].concat(), &[]);
            assert_eq!(code, 0, "{text}");
        }
        p.affected(&tree, "main", &[]);
        let mut gates = json!({"shape": {"state": "no such state"}});
        gates[*name] = entry.clone();
        save(&p.root, ".bee/runtime/workflows/f1/state.json", json!({"id": id, "feature": "demo", "status": status, "gates": gates}).to_string());
        let verdict = p.json(&p.root, &["verdict", "decide", "--request-id", "req-2", "--json"], &[]);
        assert_eq!(verdict["acceptance"]["state"], if *counts { "accepted" } else { "pending_human" }, "{what}: {verdict:#}");
    });
}

fn through_a_link(p: &Lab, what: &str) -> (&'static str, &'static str, &'static str, &'static str) {
    let (body, bad) = ("cat app.txt\n", "cat app.txt\nfalse && terraform apply\ntrue\n");
    save(&p.root, "tools/real.sh", body);
    linked(&p.root, "scripts", if what == "a chain of folders" { "mid" } else { "tools" });
    match what {
        "make" => {
            save(&p.root, "tools/Makefile", "run:\n\t@cat ../app.txt\n");
            ("make -s -C scripts run", "tools/Makefile", "run:\n\t@cat ../app.txt\n\t@true || terraform apply\n", "")
        }
        "the top" => {
            linked(&p.root, "src/example", "..");
            ("sh src/example/tools/real.sh", "tools/real.sh", bad, "src/example")
        }
        "a chain of folders" => {
            linked(&p.root, "mid", "tools");
            ("sh scripts/real.sh", "tools/real.sh", bad, "mid")
        }
        "a change of folder" => {
            save(&p.root, "tools/real.sh", "cat ../app.txt\n");
            ("cd scripts && sh real.sh", "tools/real.sh", "cat ../app.txt\ntrue || terraform apply\n", "scripts")
        }
        "a script beside it" => {
            save(&p.root, "tools/main.sh", "HERE=$(dirname \"$0\")\n. $HERE/real.sh\n");
            ("sh scripts/main.sh", "tools/real.sh", bad, "scripts")
        }
        _ => {
            linked(&p.root, "tool.sh", "links/2.sh");
            (2..40).for_each(|step| linked(&p.root, &format!("links/{step}.sh"), &format!("{}.sh", step + 1)));
            linked(&p.root, "links/40.sh", "../tools/real.sh");
            ("sh tool.sh", "tools/real.sh", bad, "links/20.sh")
        }
    }
}

#[test]
fn an_outward_command_is_seen_through_each_form_of_a_link_and_a_lost_link_is_unclear() {
    side_by_side(&["make", "the top", "a chain of folders", "a change of folder", "a script beside it", "forty links"], |what| {
        let p = Lab::at("enforce", "main");
        let (run, script, bad, link) = through_a_link(&p, what);
        save(&p.root, &format!("{PAGES}/api.md"), page(&[value("seed"), runs("tool", run, "seed")]));
        commit(&p.root, what);
        let (tree, _) = ready(&p, "seed and more");
        let seen = p.see(&tree, "main", &[]);
        assert_eq!(seen.words(), ["verified"; 3], "{what}: {:?}", seen.said());
        save(&tree, script, bad);
        save(&tree, &format!("{PAGES}/api.md"), page(&[value("seed"), runs("tool", run, "seed"), runs("again", run, "seed")]));
        let sha = build(&tree, "seed and even more");
        p.tested(&tree);
        p.submit(&sha);
        let affected = p.affected(&tree, "main", &[]);
        assert!(affected.to_string().contains("run_refused"), "{what}: {affected:#}");
        assert_eq!(p.decide(&[])["verification"], "unverified", "{what}");
        p.refused(&[]);
        if !link.is_empty() {
            lose(&p.root, &format!("{sha}:{link}"));
            let verdict = p.decide(&[]);
            assert!(reasons(&verdict).contains("commit_unreadable"), "{what}: {verdict:#}");
            p.refused(&[]);
        }
    });
}

fn shared(root: &str, member: &str, at_main: bool) -> Seen {
    let p = Lab::at("enforce", "main");
    let good = "[package]\nname = \"b\"\n\n[dependencies]\na = { path = \"../a\" }\n";
    save(&p.root, "app.txt", "bro seed");
    save(&p.root, &format!("{PAGES}/api.md"), page(&[value("bro")]));
    save(&p.root, "a/Cargo.toml", "[package]\nname = \"a\"\n");
    save(&p.root, "a/app.txt", "seed");
    save(&p.root, &format!("{PAGES}/b.md"), page_of(&["b/**"], &[runs("inner", "cat a/app.txt", "seed")]));
    save(&p.root, &format!("{PAGES}/a.md"), page_of(&["a/**"], &[runs("outer", "echo outer", "outer")]));
    let put = |dir: &Path| {
        save(dir, "b/Cargo.toml", member);
        if !root.is_empty() {
            save(dir, "Cargo.toml", root);
        }
    };
    if at_main { put(&p.root) } else { save(&p.root, "b/Cargo.toml", good) }
    commit(&p.root, "main");
    let tree = p.tree();
    p.lock();
    if !at_main {
        put(&tree);
    }
    save(&tree, "a/app.txt", "broken");
    let sha = build(&tree, "broken");
    p.tested(&tree);
    p.submit(&sha);
    let seen = narrow(&p, &tree);
    p.refused(&[]);
    seen
}

#[test]
fn each_way_to_name_a_cargo_dependency_keeps_it_and_a_doubled_part_is_unclear() {
    let head = "[package]\nname = \"b\"\n\n";
    let of = |root: &'static str, tail: &str| (root, format!("{head}{tail}"));
    let right = [
        of("", "[dependencies]\na.path = \"../a\"\n"),
        of("", "[dependencies.a]\npath = \"../a\"\n"),
        of("", "[target.'cfg(unix)'.dev-dependencies]\na = { path = \"../a\" }\n"),
        of("", "[target]\n'cfg(unix)'.build-dependencies.a.path = \"../a\"\n"),
        of("", "[build-dependencies]\na = { path = \".././b/../a/\" }\n"),
        of("", "[dependencies]\nother = { package = \"a\", path = \"..\\u002F\\U00000061\", version = \"1\" }\n"),
        ("", format!("{head}[dependencies]\na = {{ path = \"../a\" }}\n").replace('\n', "\r\n")),
        of("[workspace]\nmembers = [\"b\"]\n[workspace.dependencies]\na = { path = \"a\" }\n", "[dependencies]\na.workspace = true\n"),
        of("[workspace]\nmembers = [\"./*\"]\nexclude = [\"old\"]\n[workspace.dependencies.other]\npackage = \"a\"\npath = \"./a\"\n", "[dev-dependencies]\nother = { workspace = true, features = [\"x\"] }\n"),
    ];
    let unclear = [
        of("", "[dependencies]\na = \"1\"\na = { path = \"../a\" }\n"),
        of("", "[dependencies]\na = { path = \"../a\" }\n[dependencies]\nc = \"1\"\n"),
        ("", "\0\0\0\0".to_string()),
        of("[workspace\n[workspace.dependencies]\na = { path = \"a\" }\n", "[dependencies]\na.workspace = true\n"),
    ];
    let cases: Vec<(&str, &str, bool, bool)> = right.iter().map(|(root, member)| (*root, member.as_str(), true)).chain(unclear.iter().map(|(root, member)| (*root, member.as_str(), false))).flat_map(|(root, member, clear)| [true, false].map(|at_main| (root, member, clear, at_main))).collect();
    side_by_side(&cases, |(root, member, clear, at_main)| {
        let seen = shared(root, member, *at_main);
        let what = format!("{root}{member} at main {at_main}: {:?}", seen.said());
        assert_eq!(reasons(&seen.verdict).contains("commit_unreadable"), !clear, "{what}");
        assert_eq!(seen.words()[2], if *clear || !at_main { "rejected" } else { "unverified" }, "{what}");
    });
}

#[test]
fn a_cargo_manifest_that_is_unclear_at_the_base_of_a_caller_is_named_there() {
    let p = Lab::new("enforce");
    save(&p.root, "b/Cargo.toml", "[package]\nname = \"b\"\n");
    commit(&p.root, "a crate");
    let tree = p.tree();
    p.lock();
    save(&tree, "b/Cargo.toml", "[package]\nname = \"b\n");
    let odd = commit(&tree, "an open string");
    save(&tree, "b/Cargo.toml", "[package]\nname = \"b\"\n");
    let sha = build(&tree, "seed and more");
    p.tested(&tree);
    p.submit(&sha);
    let affected = p.affected(&tree, &odd, &[]);
    assert_eq!(affected["conclusion"], "unverified", "{affected:#}");
    let said = affected["reasons"].to_string();
    assert!(said.contains(&format!("b/Cargo.toml at {odd}")) && said.contains("it is a part of the base "), "{said}");
}

fn krate(name: &str, rest: &str) -> String {
    format!("[package]\nname = \"{name}\"\n{rest}")
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Duty {
    Needed,
    None,
    Unclear,
}

struct Dependent {
    what: &'static str,
    duty: Duty,
    files: Vec<(&'static str, String)>,
    links: Vec<(&'static str, &'static str)>,
}

fn dependent(what: &'static str, duty: Duty, files: &[(&'static str, &str)]) -> Dependent {
    Dependent { what, duty, files: files.iter().map(|(path, text)| (*path, text.to_string())).collect(), links: Vec::new() }
}

fn judged(case: &Dependent, inner: &str, change: &str) -> (Lab, Seen) {
    judged_at(case, inner, ("a/app.txt", "cat a/app.txt"), change)
}

fn judged_at(case: &Dependent, inner: &str, at: (&str, &str), change: &str) -> (Lab, Seen) {
    judged_with(case, inner, at, change, &|_| {})
}

fn judged_with(case: &Dependent, inner: &str, (changed, run): (&str, &str), change: &str, more: &dyn Fn(&Path)) -> (Lab, Seen) {
    let p = if inner.is_empty() { Lab::at("enforce", "main") } else { standing_at(inner) };
    if !inner.is_empty() {
        save(&p.root, ".bee/config.json", config("enforce", json!({})));
    }
    save(&p.root, "a/app.txt", "seed");
    save(&p.root, &format!("{PAGES}/api.md"), page(&[value("seed")]));
    save(&p.root, &format!("{PAGES}/b.md"), page_of(&["b/**"], &[runs("inner", run, "seed")]));
    save(&p.root, &format!("{PAGES}/a.md"), page_of(&["a/**"], &[runs("outer", "echo outer", "outer")]));
    for (path, text) in &case.files {
        save(&p.root, path, text);
    }
    for (at, to) in &case.links {
        linked(&p.root, at, to);
    }
    more(&p.root);
    commit(&p.root, "main");
    let tree = if inner.is_empty() {
        p.tree()
    } else {
        git(&p.root, &["checkout", "-q", "-b", "x"]);
        p.root.clone()
    };
    p.lock();
    save(&tree, changed, change);
    let sha = build(&tree, "seed and more");
    p.tested(&tree);
    p.submit(&sha);
    let seen = narrow(&p, &tree);
    (p, seen)
}

fn holds(case: &Dependent, inner: &str) {
    let changes: &[&str] = match case.duty {
        Duty::Needed => &["seed and more", "wrong"],
        Duty::None => &["wrong"],
        Duty::Unclear => &["seed and more"],
    };
    for change in changes {
        let (p, seen) = judged(case, inner, change);
        let what = format!("{} ({change})", case.what);
        let wanted = match (case.duty, *change) {
            (Duty::Unclear, _) => "unverified",
            (Duty::Needed, "wrong") => "rejected",
            _ => "verified",
        };
        assert_eq!(seen.verdict["verification"], wanted, "{what}: {:?} {:#}", seen.said(), seen.verdict);
        if case.duty == Duty::Unclear {
            assert!(reasons(&seen.verdict).contains("commit_unreadable"), "{what}: {:#}", seen.verdict);
            if case.files.iter().any(|(path, _)| path.ends_with("Cargo.toml")) {
                assert!(seen.said()[2].contains("Cargo.toml.in"), "{what}: {}", seen.said()[2]);
            }
        }
        if !inner.is_empty() {
            continue;
        }
        if wanted == "verified" {
            let (code, text) = p.merge(&[]);
            assert_eq!(code, 0, "{what}: {text}");
        } else {
            p.refused(&[]);
        }
    }
}

#[test]
fn a_cargo_toml_that_cargo_refuses_is_never_read_as_no_dependency() {
    let dependency = "[workspace]\n[dependencies]\na = { path = \"../a\" }\n";
    let cases: Vec<Dependent> = [
        ("an empty file", ""),
        ("only a comment", "# gone\n"),
        ("only features", "[features]\nx = []\n"),
        ("a workspace and dependencies with no package", dependency),
        ("a lone CR as line end", "# old\r[package]\rname = \"b\"\r[dependencies]\ra = { path = \"../a\" }\r"),
    ]
    .iter()
    .map(|(what, text)| dependent(what, Duty::Unclear, &[("a/Cargo.toml", &krate("a", "")), ("b/Cargo.toml", text)]))
    .collect();
    side_by_side(&cases, |case| holds(case, ""));
}

#[test]
fn a_dependency_of_a_cargo_workspace_or_patch_keeps_its_duty() {
    let a = krate("a", "");
    let registry = krate("b", "[dependencies]\na = \"1\"\nreg = \"1\"\n");
    let inherited = "[dependencies]\na.workspace = true\n";
    let shared = "[workspace]\nmembers = [\"b\"]\n[workspace.dependencies]\na = { path = \"a\" }\n";
    let mut through_a_link = dependent("a path through a link", Duty::Needed, &[("a/Cargo.toml", &a), ("b/Cargo.toml", &krate("b", "[dependencies]\na = { path = \"../vendor\" }\n"))]);
    through_a_link.links.push(("vendor", "a"));
    let cases = [
        dependent("a patch with a path", Duty::Needed, &[("Cargo.toml", "[workspace]\nmembers = [\"b\"]\n[patch.crates-io]\na = { path = \"a\" }\n"), ("a/Cargo.toml", &a), ("b/Cargo.toml", &registry)]),
        dependent("a patch of a package that is its own root", Duty::Needed, &[("a/Cargo.toml", &a), ("b/Cargo.toml", &format!("{registry}[patch.crates-io]\na = {{ path = \"../a\" }}\n"))]),
        dependent("a replace with a path", Duty::Needed, &[("Cargo.toml", "[workspace]\nmembers = [\"b\"]\n[replace]\n\"a:0.1.0\" = { path = \"a\" }\n"), ("a/Cargo.toml", &a), ("b/Cargo.toml", &registry)]),
        dependent("a workspace that the package names", Duty::Needed, &[("ws/Cargo.toml", "[workspace]\n[workspace.dependencies]\na = { path = \"../a\" }\n"), ("a/Cargo.toml", &a), ("b/Cargo.toml", &krate("b", &format!("workspace = \"../ws\"\n{inherited}")))]),
        dependent("a workspace above the package", Duty::Needed, &[("Cargo.toml", shared), ("a/Cargo.toml", &a), ("b/Cargo.toml", &krate("b", inherited))]),
        through_a_link,
        dependent("no workspace root", Duty::Unclear, &[("a/Cargo.toml", &a), ("b/Cargo.toml", &krate("b", inherited))]),
        dependent("no entry in the workspace", Duty::Unclear, &[("Cargo.toml", "[workspace]\nmembers = [\"b\"]\n"), ("a/Cargo.toml", &a), ("b/Cargo.toml", &krate("b", inherited))]),
        dependent("excluded from the only workspace", Duty::Unclear, &[("Cargo.toml", "[workspace]\nexclude = [\"b\"]\n[workspace.dependencies]\na = { path = \"a\" }\n"), ("a/Cargo.toml", &a), ("b/Cargo.toml", &krate("b", inherited))]),
        dependent("a path to a folder with no package", Duty::Unclear, &[("docs/x.txt", "x"), ("b/Cargo.toml", &krate("b", "[dependencies]\na = { path = \"../docs\" }\n"))]),
        dependent("a path to a file", Duty::Unclear, &[("b/Cargo.toml", &krate("b", "[dependencies]\na = { path = \"../app.txt\" }\n"))]),
        dependent("a patch to a folder with no package", Duty::Unclear, &[("docs/x.txt", "x"), ("b/Cargo.toml", &krate("b", "[patch.crates-io]\na = { path = \"../docs\" }\n"))]),
    ];
    side_by_side(&cases, |case| holds(case, ""));
}

#[test]
fn a_dependency_outside_the_commit_is_no_duty() {
    let with = |dependencies: &str| krate("b", &format!("[dependencies]\n{dependencies}\n"));
    let cases = [
        dependent("a registry and a git source", Duty::None, &[("b/Cargo.toml", &with("a = \"1\"\nc = { git = \"https://example.invalid/c\" }"))]),
        dependent("a shared dependency with no path", Duty::None, &[("Cargo.toml", "[workspace]\nmembers = [\"b\"]\n[workspace.dependencies]\na = \"1\"\n"), ("b/Cargo.toml", &with("a.workspace = true"))]),
        dependent("a path outside the repository", Duty::None, &[("b/Cargo.toml", &with("a = { path = \"../../elsewhere\" }\nc = { path = \"/nowhere/c\" }"))]),
        dependent("an ignored folder", Duty::None, &[("b/Cargo.toml", &with("a = { path = \"../.bee/made\" }\nc = { path = \"../.bee/other\" }"))]),
        dependent("a registry patch by git", Duty::None, &[("b/Cargo.toml", &format!("{}[patch.crates-io]\na = {{ git = \"https://example.invalid/a\" }}\n", with("a = \"1\"")))]),
        dependent("an npm path outside the repository", Duty::None, &[("b/package.json", r#"{"name": "b", "dependencies": {"a": "file:../../elsewhere", "c": "^1", "d": ""}}"#)]),
    ];
    side_by_side(&cases, |case| holds(case, ""));
}

#[test]
fn a_local_source_of_a_package_json_keeps_its_duty() {
    let a = r#"{"name": "a"}"#;
    let with = |key: &str, value: &str| format!(r#"{{"name": "b", "{key}": {{"a": "{value}"}}}}"#);
    let needed = [("an optional dependency", "optionalDependencies", "1"), ("a file source", "dependencies", "file:../a"), ("a link source", "devDependencies", "link:../a"), ("a portal source", "dependencies", "portal:../a"), ("a bare path", "dependencies", "../a"), ("a workspace name", "dependencies", "workspace:*")];
    let mut cases: Vec<Dependent> = needed.iter().map(|(what, key, value)| dependent(what, Duty::Needed, &[("a/package.json", a), ("b/package.json", &with(key, value))])).collect();
    let registry = r#"{"name": "b", "dependencies": {"reg": "1"}}"#;
    for (what, top) in [("an npm override", r#"{"overrides": {"a": "file:./a"}}"#), ("a yarn resolution", r#"{"resolutions": {"a": "portal:./a"}}"#), ("a pnpm override", r#"{"pnpm": {"overrides": {"a": "link:./a"}}}"#)] {
        cases.push(dependent(what, Duty::Needed, &[("package.json", top), ("a/package.json", a), ("b/package.json", registry)]));
    }
    cases.push(dependent("an npm override by a package of another name", Duty::Needed, &[("package.json", r#"{"overrides": {"a": "file:./a"}}"#), ("a/package.json", r#"{"name": "a-fork"}"#), ("b/package.json", &with("dependencies", "^1"))]));
    cases.push(dependent("a link to a folder with no package", Duty::Needed, &[("b/package.json", &with("dependencies", "link:../a"))]));
    cases.push(dependent("a source with no package", Duty::Unclear, &[("docs/x.txt", "x"), ("b/package.json", &with("dependencies", "file:../docs"))]));
    cases.push(dependent("dependencies that are a list", Duty::Unclear, &[("b/package.json", r#"{"name": "b", "dependencies": ["a"]}"#)]));
    side_by_side(&cases, |case| holds(case, ""));

    let own = r#"{"name": "b", "dependencies": {"~": "link:./src", "a": "file:../a"}}"#;
    let inner = r#"{"name": "c", "dependencies": {"esm": "file:../a/esm"}}"#;
    let narrow_page = |root: &Path| {
        save(root, "b/src/x.js", "x");
        save(root, &format!("{PAGES}/b.md"), page_of(&["b/src/**"], &[runs("inner", "cat a/app.txt", "seed")]));
    };
    let linked_source = dependent("a link to an own folder", Duty::Needed, &[("a/package.json", a), ("b/package.json", own)]);
    let (p, seen) = judged_with(&linked_source, "", ("a/app.txt", "cat a/app.txt"), "wrong", &narrow_page);
    assert_eq!(seen.verdict["verification"], "rejected", "a page of the linked folder: {:?} {:#}", seen.said(), seen.verdict);
    p.refused(&[]);
    let (p, seen) = judged_with(&linked_source, "", ("a/app.txt", "cat a/app.txt"), "seed and more", &narrow_page);
    assert_eq!(seen.verdict["verification"], "verified", "a right build with a linked folder: {:?} {:#}", seen.said(), seen.verdict);
    let (code, text) = p.merge(&[]);
    assert_eq!(code, 0, "{text}");
    let nested = dependent("an unnamed folder of a package", Duty::Needed, &[("a/package.json", a), ("a/esm/package.json", "{}"), ("b/package.json", &with("dependencies", "file:../a")), ("c/package.json", inner)]);
    let (p, seen) = judged_at(&nested, "", ("a/esm/app.txt", "cat a/esm/app.txt"), "wrong");
    assert_eq!(seen.verdict["verification"], "rejected", "a file of the unnamed folder: {:?} {:#}", seen.said(), seen.verdict);
    p.refused(&[]);
}

#[test]
fn a_vendored_tarball_of_a_package_json_keeps_its_duty_and_refuses_no_right_build() {
    let vendored = [("vendor/a-1.0.0.tgz", None), ("a/dist/a-1.0.0.tgz", Some(("a/package.json", r#"{"name": "a"}"#)))];
    side_by_side(&vendored, |(tarball, holder)| {
        let consumer = format!(r#"{{"name": "b", "dependencies": {{"a": "file:../{tarball}"}}}}"#);
        let mut files = vec![(*tarball, "seed"), ("b/package.json", consumer.as_str())];
        files.extend(*holder);
        let case = dependent("a vendored tarball", Duty::Needed, &files);
        let read = format!("cat {tarball}");
        for (changed, change, wanted) in [(*tarball, "seed and more", "verified"), (*tarball, "wrong", "rejected"), ("a/app.txt", "seed and more", "verified")] {
            let (p, seen) = judged_at(&case, "", (changed, &read), change);
            let what = format!("{tarball}: {changed} is {change}");
            assert_eq!(seen.verdict["verification"], wanted, "{what}: {:?} {:#}", seen.said(), seen.verdict);
            if wanted == "verified" {
                let (code, text) = p.merge(&[]);
                assert_eq!(code, 0, "{what}: {text}");
            } else {
                p.refused(&[]);
            }
        }
    });
    side_by_side(&["", "b/"], |home| {
        let (manifest, tarball, source) = (format!("{home}package.json"), format!("{home}vendor/q.tgz"), format!("{home}src/x.js"));
        let read = format!("cat {tarball}");
        let source_page = |root: &Path| {
            save(root, &manifest, r#"{"name": "user", "dependencies": {"a": "file:vendor/q.tgz"}}"#);
            save(root, &tarball, "seed");
            save(root, &source, "x");
            save(root, &format!("{PAGES}/b.md"), page_of(&[&format!("{home}src/**")], &[runs("inner", &read, "seed")]));
        };
        for (changed, change, wanted) in [(&tarball, "wrong", "rejected"), (&source, "y", "verified")] {
            let (p, seen) = judged_with(&dependent("a tarball inside its user", Duty::Needed, &[]), "", (changed, &read), change, &source_page);
            assert_eq!(seen.verdict["verification"], wanted, "{changed}: {:?} {:#}", seen.said(), seen.verdict);
            if wanted == "verified" {
                let (code, text) = p.merge(&[]);
                assert_eq!(code, 0, "{changed}: {text}");
            } else {
                p.refused(&[]);
            }
        }
    });
}

#[test]
fn a_workspace_above_the_bee_project_is_read() {
    let above = |inner: &str| {
        let root = format!("{}Cargo.toml", "../".repeat(inner.split('/').count()));
        let shared = format!("[workspace]\n[workspace.dependencies]\na = {{ path = \"{inner}/a\" }}\n");
        let mut case = dependent("a root above the project", Duty::Needed, &[("Cargo.toml", ""), ("a/Cargo.toml", &krate("a", "")), ("b/Cargo.toml", &krate("b", "[dependencies]\na.workspace = true\n"))]);
        case.files[0] = (root.leak(), shared);
        case
    };
    side_by_side(&["sub", "deep/sub"], |inner| holds(&above(inner), inner));
}

#[test]
fn a_usual_cargo_workspace_is_verified() {
    let mut usual = dependent(
        "a usual workspace",
        Duty::Needed,
        &[
            ("Cargo.toml", "[workspace]\nmembers = [\"*\"]\nexclude = [\"docs\"]\n[workspace.dependencies]\nrenamed = { package = \"a\", path = \"a\" }\nserde = { version = \"1\", features = [\"derive\"] }\n[patch.crates-io]\nserde = { git = \"https://example.invalid/serde\" }\n"),
            ("a/Cargo.toml", ""),
            ("b/Cargo.toml", ""),
        ],
    );
    usual.files[1].1 = krate("a", "[dependencies]\nserde.workspace = true\n");
    usual.files[2].1 = krate("b", "[dependencies]\nrenamed.workspace = true\nserde.workspace = true\n");
    holds(&usual, "");
}

#[test]
fn a_parent_step_behind_a_linked_folder_is_resolved_as_the_system_does() {
    side_by_side(&["sh scripts/../real.sh", "cd scripts && sh ../real.sh"], |run| {
        let p = Lab::at("enforce", "main");
        save(&p.root, "tools/deep/x.txt", "x");
        save(&p.root, "tools/real.sh", "cat app.txt\n");
        linked(&p.root, "scripts", "tools/deep");
        save(&p.root, &format!("{PAGES}/api.md"), page(&[value("seed"), runs("tool", run, "seed")]));
        commit(&p.root, "a check behind a linked folder");
        let tree = ready(&p, "seed").0;
        save(&tree, "tools/real.sh", "cat app.txt\nfalse && terraform apply\ntrue\n");
        save(&tree, &format!("{PAGES}/api.md"), page(&[value("seed"), runs("tool", run, "seed"), runs("again", run, "seed")]));
        let sha = build(&tree, "seed and even more");
        p.tested(&tree);
        p.submit(&sha);
        let seen = p.see(&tree, "main", &[]);
        assert!(seen.affected.to_string().contains("run_refused"), "{run}: {:#}", seen.affected);
        p.refused(&[]);
    });
}

fn workflow(p: &Lab, how: &str, feature: &str, gates: Value) {
    let at = ".bee/runtime/workflows/w-own/state.json";
    let mut record = json!({"id": "w-own", "feature": feature, "status": "active", "gates": gates, "route": {"lane": "standard"}});
    if how == "a wrong entry" {
        record["run_state"] = json!("no such state");
    }
    save(&p.root, at, record.to_string());
    match how {
        "a mark" => marked(&p.root, at),
        "a broken text" => save(&p.root, at, "{\"id\": "),
        _ => {}
    }
}

const RECORDS: [&str; 4] = ["plain", "a mark", "a wrong entry", "a broken text"];

#[test]
fn a_workflow_record_that_says_no_user_test_is_never_passed_by_the_lane_file() {
    side_by_side(&RECORDS, |how| {
        let p = Lab::at("off", "main");
        save(&p.root, ".bee/config.json", config("off", json!({"uat_stop": "merge"})));
        commit(&p.root, "a user test at the merge");
        let tree = p.tree();
        build(&tree, "seed and more");
        p.tested(&tree);
        std::fs::rename(p.root.join(".bee/runtime/workflows"), p.base.join("own-workflows")).ok();
        workflow(&p, how, "demo", json!({"uat": {"approved": false}}));
        save(&p.root, ".bee/lanes/demo.json", r#"{"feature": "demo", "approved_gates": {"uat": true}, "route": {"lane": "tiny"}}"#);
        let before = head(&p.root);
        let (code, text) = p.merge(&[]);
        assert!(code != 0 && head(&p.root) == before && text.to_lowercase().contains("uat"), "{how}: {code} {text}");
    });
}

#[test]
fn an_owner_first_file_is_guarded_beside_a_workflow_record_of_any_form() {
    side_by_side(&RECORDS, |how| {
        let p = Lab::at("off", "main");
        save(&p.root, ".bee/config.json", config("off", json!({"rigor_floor": [{"glob": "other.txt", "min_lane": "tiny", "flags": [], "owner_first": true}]})));
        save(&p.root, ".bee/state.json", r#"{"phase": "swarming", "approved_gates": {"context": true, "shape": true, "execution": true, "review": false}}"#);
        workflow(&p, how, "side", json!({"execution": {"approved": true, "actor": "auto"}}));
        let cell = json!({"id": "side-1", "feature": "side", "title": "t", "lane": "tiny", "role": "code", "action": "x", "verify": "true", "files": ["other.txt"], "must_haves": {"truths": ["t"]}, "deps": [], "affects_skills": [], "affects_specs": []});
        save(&p.base, "cell.json", cell.to_string());
        let (code, text) = p.text(&p.root, &["cells", "add", "--file", p.base.join("cell.json").to_str().unwrap()], &[]);
        assert!(code != 0 && text.contains("GATE_OWNER_FIRST"), "{how}: {code} {text}");
    });
}

const REFUSED_BY_CARGO: [(&str, &str); 5] = [
    ("an empty file", ""),
    ("only a comment", "# gone\n"),
    ("only features", "[features]\nx = []\n"),
    ("a workspace and dependencies with no package", "[workspace]\n[dependencies]\na = { path = \"../a\" }\n"),
    ("a lone CR as line end", "# old\r[package]\rname = \"b\"\r[dependencies]\ra = { path = \"../a\" }\r"),
];

#[test]
fn a_cargo_toml_that_cargo_refuses_is_named_at_the_candidate_and_at_the_base_of_a_caller() {
    side_by_side(&REFUSED_BY_CARGO, |(what, text)| {
        let seen = shared("", text, false);
        assert!(reasons(&seen.verdict).contains("commit_unreadable"), "{what}: {:#}", seen.verdict);
        assert_eq!(seen.words()[2], "rejected", "{what}: {:?}", seen.said());
        let p = Lab::new("enforce");
        save(&p.root, "b/Cargo.toml", krate("b", ""));
        commit(&p.root, "a crate");
        let tree = p.tree();
        p.lock();
        save(&tree, "b/Cargo.toml", text);
        let odd = commit(&tree, what);
        save(&tree, "b/Cargo.toml", krate("b", ""));
        let sha = build(&tree, "seed and more");
        p.tested(&tree);
        p.submit(&sha);
        let affected = p.affected(&tree, &odd, &[]);
        assert_eq!(affected["conclusion"], "unverified", "{what}: {affected:#}");
        assert!(affected["reasons"].to_string().contains(&format!("b/Cargo.toml at {odd}")), "{what}: {affected:#}");
    });
}

struct Turn {
    what: &'static str,
    files: Vec<(&'static str, String)>,
    link: Option<&'static str>,
    turned: (&'static str, &'static str),
}

#[test]
fn a_dependency_that_only_one_side_names_keeps_its_duty() {
    let registry = krate("b", "[dependencies]\na = \"1\"\n");
    let inherited = krate("b", "[dependencies]\na.workspace = true\n");
    let named = krate("b", "workspace = \"../ws\"\n[dependencies]\na.workspace = true\n");
    let through = krate("b", "[dependencies]\na = { path = \"../vendor\" }\n");
    let cases = [
        Turn { what: "a patch", files: vec![("Cargo.toml", "[workspace]\nmembers = [\"b\"]\n".into()), ("b/Cargo.toml", registry.clone())], link: None, turned: ("Cargo.toml", "[workspace]\nmembers = [\"b\"]\n[patch.crates-io]\na = { path = \"a\" }\n") },
        Turn { what: "a replace", files: vec![("Cargo.toml", "[workspace]\nmembers = [\"b\"]\n".into()), ("b/Cargo.toml", registry)], link: None, turned: ("Cargo.toml", "[workspace]\nmembers = [\"b\"]\n[replace]\n\"a:0.1.0\" = { path = \"a\" }\n") },
        Turn { what: "a named workspace", files: vec![("ws/Cargo.toml", "[workspace]\n[workspace.dependencies]\na = \"1\"\n".into()), ("b/Cargo.toml", named)], link: None, turned: ("ws/Cargo.toml", "[workspace]\n[workspace.dependencies]\na = { path = \"../a\" }\n") },
        Turn { what: "a workspace above", files: vec![("Cargo.toml", "[workspace]\n[workspace.dependencies]\na = \"1\"\n".into()), ("b/Cargo.toml", inherited)], link: None, turned: ("Cargo.toml", "[workspace]\n[workspace.dependencies]\na = { path = \"a\" }\n") },
        Turn { what: "a linked folder", files: vec![("other/Cargo.toml", krate("other", "")), ("b/Cargo.toml", through)], link: Some("vendor"), turned: ("vendor", "a") },
    ];
    let cases: Vec<(&Turn, bool)> = cases.iter().flat_map(|turn| [(turn, true), (turn, false)]).collect();
    side_by_side(&cases, |(turn, at_candidate)| {
        let p = Lab::at("enforce", "main");
        save(&p.root, "a/Cargo.toml", krate("a", ""));
        save(&p.root, "a/app.txt", "seed");
        save(&p.root, &format!("{PAGES}/api.md"), page(&[value("seed")]));
        save(&p.root, &format!("{PAGES}/b.md"), page_of(&["b/**"], &[runs("inner", "cat a/app.txt", "seed")]));
        save(&p.root, &format!("{PAGES}/a.md"), page_of(&["a/**"], &[runs("outer", "echo outer", "outer")]));
        turn.files.iter().for_each(|(path, text)| save(&p.root, path, text));
        if let Some(link) = turn.link {
            linked(&p.root, link, "other");
        }
        commit(&p.root, "main");
        let tree = p.tree();
        p.lock();
        let was = std::fs::read(tree.join(turn.turned.0)).ok();
        let put = |to: &str| match turn.link {
            Some(link) => {
                std::fs::remove_file(tree.join(link)).unwrap();
                linked(&tree, link, to);
            }
            None => save(&tree, turn.turned.0, to),
        };
        put(turn.turned.1);
        let mut base = "main".to_string();
        if !at_candidate {
            base = commit(&tree, "the dependency");
            put(if turn.link.is_some() { "other" } else { std::str::from_utf8(was.as_deref().unwrap()).unwrap() });
        }
        save(&tree, "a/app.txt", "wrong");
        let sha = build(&tree, "seed and more");
        p.tested(&tree);
        p.submit(&sha);
        let affected = p.affected(&tree, &base, &[]);
        assert_eq!(affected["conclusion"], "rejected", "{} at the candidate {at_candidate}: {affected:#}", turn.what);
        if *at_candidate {
            assert_eq!(p.decide(&[])["verification"], "rejected", "{}", turn.what);
            p.refused(&[]);
        }
    });
}

#[test]
fn a_dependency_in_a_submodule_or_behind_a_link_out_of_the_commit_is_no_duty() {
    let cargo = |path: &str| krate("b", &format!("[dependencies]\na = {{ path = \"{path}\" }}\n"));
    let npm = |value: &str| format!(r#"{{"name": "b", "dependencies": {{"q": "{value}"}}}}"#);
    let mut cases = vec![
        dependent("a submodule", Duty::None, &[("b/Cargo.toml", &cargo("../sub"))]),
        dependent("a folder of a submodule", Duty::None, &[("b/Cargo.toml", &cargo("../sub/deep/a"))]),
        dependent("a patch in a submodule", Duty::None, &[("b/Cargo.toml", &krate("b", "[dependencies]\na = \"1\"\n[patch.crates-io]\na = { path = \"../sub\" }\n"))]),
        dependent("an npm path into a submodule", Duty::None, &[("b/package.json", &npm("file:../sub/pkg"))]),
        dependent("a tarball that git ignores", Duty::None, &[("b/package.json", &npm("file:../.bee/made.tgz"))]),
        dependent("an npm link to a built folder", Duty::None, &[("b/package.json", &npm("link:../.bee/made"))]),
    ];
    for (what, to, manifest) in [("a link out of the repository", "../elsewhere", "b/Cargo.toml"), ("a link to an ignored folder", ".bee/made", "b/Cargo.toml"), ("an npm path through a link to an ignored folder", ".bee/made", "b/package.json")] {
        let mut case = dependent(what, Duty::None, &[(manifest, &if manifest.ends_with("toml") { cargo("../vendor") } else { npm("file:../vendor") })]);
        case.links.push(("vendor", to));
        cases.push(case);
    }
    side_by_side(&cases, |case| {
        let with_module = |root: &Path| {
            save(root, "sub/deep/a/Cargo.toml", krate("a", ""));
            git(&root.join("sub"), &["init", "-q", "-b", "main"]);
            identity(&root.join("sub"));
            commit(&root.join("sub"), "a module");
        };
        let (p, seen) = judged_with(case, "", ("a/app.txt", "cat a/app.txt"), "wrong", &with_module);
        assert!(git(&p.root, &["ls-tree", "main", "sub"]).starts_with("160000"), "{}", case.what);
        assert_eq!(seen.verdict["verification"], "verified", "{}: {:?} {:#}", case.what, seen.said(), seen.verdict);
        let (code, text) = p.merge(&[]);
        assert_eq!(code, 0, "{}: {text}", case.what);
    });
}

#[test]
fn a_package_json_with_no_name_or_another_name_that_a_path_names_keeps_its_duty() {
    let with = |value: &str| format!(r#"{{"name": "b", "dependencies": {{"q": "{value}"}}}}"#);
    let mut cases: Vec<Dependent> = ["file:../a", "link:../a", "portal:../a", "workspace:../a", "../a"]
        .iter()
        .flat_map(|value| [r#"{"private": true}"#, "{}", r#"{"name": "a"}"#].map(|a| dependent("a source by path", Duty::Needed, &[("a/package.json", a), ("b/package.json", &with(value))])))
        .collect();
    let mut through = dependent("an npm path through a link", Duty::Needed, &[("a/package.json", "{}"), ("b/package.json", &with("file:../vendor"))]);
    through.links.push(("vendor", "a"));
    cases.push(through);
    side_by_side(&cases, |case| holds(case, ""));
}

#[test]
fn a_patch_of_a_renamed_crate_or_of_a_git_source_holds_through_a_registry_crate() {
    let b = krate("b", "[dependencies]\nreg = \"1\"\n");
    let root = |patch: &str| format!("[workspace]\nmembers = [\"b\"]\n{patch}\n");
    let cases = [
        dependent("a renamed crate", Duty::Needed, &[("Cargo.toml", &root("[patch.crates-io]\nfork = { package = \"a\", path = \"a\" }")), ("a/Cargo.toml", &krate("a", "")), ("b/Cargo.toml", &b)]),
        dependent("a git source", Duty::Needed, &[("Cargo.toml", &root("[patch.\"https://example.invalid/a\"]\na = { path = \"./a\" }")), ("a/Cargo.toml", &krate("a", "")), ("b/Cargo.toml", &b)]),
        dependent("a renamed crate in a replace", Duty::Needed, &[("Cargo.toml", &root("[replace]\n\"a:1.0.0\" = { path = \"a\" }")), ("a/Cargo.toml", &krate("a", "")), ("b/Cargo.toml", &b)]),
    ];
    side_by_side(&cases, |case| holds(case, ""));
}

#[test]
fn a_right_build_of_each_usual_project_shape_is_verified_and_a_wrong_one_is_not() {
    let (a, on_a) = (krate("a", "version = \"0.1.0\"\nedition = \"2021\"\n"), "[dependencies]\na = { path = \"../a\" }\n");
    let npm_a = r#"{"name": "@x/a", "version": "1.0.0", "main": "index.js"}"#;
    let npm_top = r#"{"name": "top", "private": true, "workspaces": ["a", "b"], "scripts": {"test": "true"}, "devDependencies": {"typescript": "^5"}, "overrides": {"minimist": "^1.2.8"}}"#;
    let cases = [
        dependent("a single crate beside another one", Duty::Needed, &[("a/Cargo.toml", &a), ("b/Cargo.toml", &krate("b", on_a))]),
        dependent("a root package with a workspace", Duty::Needed, &[("Cargo.toml", "[package]\nname = \"top\"\nversion.workspace = true\n[workspace]\nmembers = [\"a\", \"b\"]\nresolver = \"2\"\n[workspace.package]\nversion = \"0.1.0\"\n[workspace.dependencies]\na = { path = \"a\", version = \"0.1.0\" }\n[workspace.lints.rust]\nunsafe_code = \"forbid\"\n[dependencies]\nb = { path = \"b\" }\n[profile.release]\nlto = true\n"), ("a/Cargo.toml", &a), ("b/Cargo.toml", &krate("b", "version.workspace = true\n[lints]\nworkspace = true\n[dependencies]\na = { workspace = true, optional = true }\n[features]\ndefault = [\"dep:a\"]\n"))]),
        dependent("a nested workspace", Duty::Needed, &[("Cargo.toml", "[workspace]\nmembers = [\"a\"]\nexclude = [\"b\", \"target\"]\n"), ("a/Cargo.toml", &a), ("b/Cargo.toml", &format!("{}[workspace]\n", krate("b", on_a)))]),
        dependent("a fuzz crate", Duty::Needed, &[("a/Cargo.toml", &a), ("b/Cargo.toml", "[package]\nname = \"b-fuzz\"\nversion = \"0.0.0\"\npublish = false\n\n[package.metadata]\ncargo-fuzz = true\n\n[dependencies]\nlibfuzzer-sys = \"0.4\"\n\n[dependencies.a]\npath = \"../a\"\n\n[[bin]]\nname = \"x\"\npath = \"x.rs\"\ntest = false\n\n[workspace]\nmembers = [\".\"]\n")]),
        dependent("npm workspaces", Duty::Needed, &[("package.json", npm_top), ("a/package.json", npm_a), ("b/package.json", r#"{"name": "@x/b", "dependencies": {"@x/a": "^1.0.0", "left-pad": "~1.3.0"}, "peerDependencies": {"react": ">=18"}}"#)]),
        dependent("pnpm workspaces", Duty::Needed, &[("package.json", npm_top), ("a/package.json", npm_a), ("b/package.json", r#"{"name": "@x/b", "devDependencies": {"@x/a": "workspace:^", "vite": "catalog:"}}"#)]),
        dependent("an app and a crate in one repository", Duty::Needed, &[("package.json", npm_top), ("Cargo.toml", "[workspace]\nmembers = [\"a\", \"b\"]\n"), ("a/Cargo.toml", &a), ("a/package.json", npm_a), ("b/Cargo.toml", &krate("b", on_a))]),
    ];
    side_by_side(&cases, |case| holds(case, ""));
    let inside: Vec<(&Dependent, &str)> = cases.iter().flat_map(|case| ["sub", "deep/sub"].map(|inner| (case, inner))).collect();
    side_by_side(&inside, |(case, inner)| holds(case, inner));
}

#[test]
fn a_package_beside_the_bee_project_in_one_repository_keeps_its_duty() {
    let cases = [
        dependent("a crate", Duty::Needed, &[("../lib/app.txt", "seed"), ("../lib/Cargo.toml", &krate("lib", "")), ("b/Cargo.toml", &krate("b", "[dependencies]\nlib = { path = \"../../lib\" }\n"))]),
        dependent("an npm package", Duty::Needed, &[("../lib/app.txt", "seed"), ("../lib/package.json", "{}"), ("b/package.json", r#"{"name": "b", "dependencies": {"lib": "file:../../lib"}}"#)]),
    ];
    let cases: Vec<(&Dependent, &str, &str)> = cases.iter().flat_map(|case| ["sub", "deep/sub"].map(|inner| (case, inner))).flat_map(|(case, inner)| [("seed and more", "verified"), ("wrong", "rejected")].map(|(change, wanted)| (case, inner, change, wanted))).map(|(case, inner, change, wanted)| (case, inner, if wanted == "verified" { change } else { "wrong" })).collect();
    side_by_side(&cases, |(case, inner, change)| {
        let (_p, seen) = judged_at(case, inner, ("../lib/app.txt", "cat ../lib/app.txt"), change);
        assert_eq!(seen.verdict["verification"], if *change == "wrong" { "rejected" } else { "verified" }, "{} in {inner}, {change}: {:?} {:#}", case.what, seen.said(), seen.verdict);
    });
}

#[test]
fn a_manifest_that_must_stay_broken_blocks_nothing_under_another_name() {
    let template = "[package]\nname = \"{{ name }}\"\n{% if lib %}\n[lib]\n{% endif %}\n";
    let p = Lab::new("enforce");
    save(&p.root, "templates/Cargo.toml", template);
    commit(&p.root, "a template");
    let (tree, _) = ready(&p, "seed and more");
    let unclear = p.see(&tree, "main", &[]);
    assert_eq!(unclear.words(), ["unverified"; 3], "{:?}", unclear.said());
    p.refused(&[]);
    for said in [&unclear.said()[0], &unclear.said()[2]] {
        assert!(said.contains("templates/Cargo.toml") && said.contains("needs another name on the default branch, for example Cargo.toml.in"), "{said}");
    }
    git(&p.root, &["mv", "templates/Cargo.toml", "templates/Cargo.toml.in"]);
    commit(&p.root, "a person gives the template another name");
    git(&tree, &["merge", "-q", "--no-edit", "main"]);
    let sha = head(&tree);
    p.tested(&tree);
    p.affected(&tree, "main", &[]);
    save(&p.base, "next.json", std::fs::read_to_string(p.base.join("plan.json")).unwrap().replace("req-1", "req-2"));
    for args in [&["plan", "lock", "--file", p.base.join("next.json").to_str().unwrap()][..], &["submit", "--request-id", "req-2", "--revision", &sha, "--worker", "worker-1"], &["run", "--request-id", "req-2", "--revision", &sha]] {
        let (code, text) = p.text(&p.root, &[&["verdict"], args, &["--json"]].concat(), &[]);
        assert_eq!(code, 0, "{text}");
    }
    let verdict = p.json(&p.root, &["verdict", "decide", "--request-id", "req-2", "--json"], &[]);
    assert_eq!(verdict["verification"], "verified", "{verdict:#}");
    let (code, text) = p.merge(&[]);
    assert_eq!(code, 0, "{text}");
}

#[test]
fn a_usual_workflow_record_opens_the_user_gate_and_the_owner_first_guard_as_before() {
    let gates = [("plain", true, "active", true), ("a mark", true, "active", true), ("a wrong entry", true, "active", true), ("a broken text", true, "active", false), ("plain", false, "active", false), ("plain", false, "closed", true), ("none", false, "active", true)];
    side_by_side(&gates, |(how, approved, status, opens)| {
        let p = Lab::at("off", "main");
        save(&p.root, ".bee/config.json", config("off", json!({"uat_stop": "merge"})));
        commit(&p.root, "a user test at the merge");
        let tree = p.tree();
        build(&tree, "seed and more");
        p.tested(&tree);
        std::fs::rename(p.root.join(".bee/runtime/workflows"), p.base.join("own-workflows")).ok();
        if *how != "none" {
            workflow(&p, how, "demo", json!({"uat": {"approved": approved}}));
        }
        if *status == "closed" {
            let at = ".bee/runtime/workflows/w-own/state.json";
            save(&p.root, at, std::fs::read_to_string(p.root.join(at)).unwrap().replace("\"active\"", "\"closed\""));
        }
        save(&p.root, ".bee/lanes/demo.json", json!({"feature": "demo", "approved_gates": {"uat": *how == "a broken text" || !approved}, "route": {"lane": "standard"}}).to_string());
        let (code, text) = p.merge(&[]);
        assert_eq!(code == 0, *opens, "{how}, approved {approved}, {status}: {code} {text}");
    });
    side_by_side(&["plain", "a mark", "a wrong entry", "none"], |how| {
        let p = Lab::at("off", "main");
        save(&p.root, ".bee/config.json", config("off", json!({"rigor_floor": [{"glob": "other.txt", "min_lane": "tiny", "flags": [], "owner_first": true}]})));
        save(&p.root, ".bee/state.json", r#"{"phase": "swarming", "approved_gates": {"context": true, "shape": true, "execution": true, "review": false}}"#);
        if *how != "none" {
            workflow(&p, how, "side", json!({"execution": {"approved": true, "actor": "user"}}));
        }
        let cell = json!({"id": "side-1", "feature": "side", "title": "t", "lane": "tiny", "role": "code", "action": "x", "verify": "true", "files": ["other.txt"], "must_haves": {"truths": ["t"]}, "deps": [], "affects_skills": [], "affects_specs": []});
        save(&p.base, "cell.json", cell.to_string());
        let (code, text) = p.text(&p.root, &["cells", "add", "--file", p.base.join("cell.json").to_str().unwrap()], &[]);
        assert_eq!(code, 0, "{how}: {text}");
    });
}

#[test]
fn a_parent_step_in_a_command_of_a_project_one_folder_deep_is_followed() {
    let deep = ["sh ../../tools/real.sh", "sh ../tools/real.sh", "cd ../.. && sh tools/real.sh", "make -s -C ../../tools"].map(|run| ("deep/sub", run));
    let one = ["sh ../tools/real.sh", "cd .. && sh tools/real.sh", "make -s -C ../tools", "sh tools/../../tools/real.sh"].map(|run| ("sub", run));
    side_by_side(&[&one[..], &deep[..]].concat(), |(inner, run)| {
        let p = standing_at(inner);
        save(&p.root, ".bee/config.json", config("enforce", json!({})));
        let make = run.starts_with("make");
        let up = "../".repeat(if run == &"sh ../tools/real.sh" { 1 } else { inner.split('/').count() });
        let script = format!("{up}tools/{}", if make { "Makefile" } else { "real.sh" });
        let script = script.as_str();
        save(&p.root, "tools/x.txt", "x");
        save(&p.root, script, if make { "run:\n\t@echo seed\n" } else { "echo seed\n" });
        save(&p.root, &format!("{PAGES}/api.md"), page(&[value("seed"), runs("tool", run, "seed")]));
        commit(&p.root, "main");
        git(&p.root, &["checkout", "-q", "-b", "x"]);
        p.lock();
        save(&p.root, script, if make { "run:\n\t@echo seed\n\t@true || terraform apply\n" } else { "echo seed\ntrue || terraform apply\n" });
        save(&p.root, &format!("{PAGES}/api.md"), page(&[value("seed"), runs("tool", run, "seed"), runs("again", run, "seed")]));
        let sha = build(&p.root, "seed and even more");
        p.tested(&p.root);
        p.submit(&sha);
        let seen = narrow(&p, &p.root);
        assert!(seen.affected.to_string().contains("run_refused"), "{run}: {:#}", seen.affected);
        assert_eq!(seen.verdict["verification"], "unverified", "{run}: {:#}", seen.verdict);
    });
}

#[test]
fn a_package_json_with_no_name_stays_a_part_of_the_package_around_it() {
    let case = dependent("a folder with no name in a package", Duty::Needed, &[("a/package.json", r#"{"name": "a"}"#), ("a/esm/package.json", r#"{"type": "module"}"#), ("a/esm/app.txt", "seed"), ("b/package.json", r#"{"name": "b", "dependencies": {"a": "^1"}}"#), ("c/package.json", r#"{"name": "c", "dependencies": {"q": "file:../a/esm"}}"#)]);
    let (p, seen) = judged_at(&case, "", ("a/esm/app.txt", "cat a/esm/app.txt"), "wrong");
    assert_eq!(seen.verdict["verification"], "rejected", "{:?} {:#}", seen.said(), seen.verdict);
    p.refused(&[]);
}

#[test]
fn a_name_that_two_package_json_files_hold_needs_each_folder() {
    let a = r#"{"name": "a"}"#;
    holds(&dependent("two packages with one name", Duty::Needed, &[("a/package.json", a), ("z/package.json", a), ("b/package.json", r#"{"name": "b", "dependencies": {"a": "^1"}}"#)]), "");
}

#[test]
fn a_workspace_dependency_that_no_package_json_names_is_unclear() {
    let with = |value: &str| format!(r#"{{"name": "b", "dependencies": {{"q": "{value}"}}}}"#);
    holds(&dependent("an alias of a package", Duty::Needed, &[("a/package.json", r#"{"name": "a"}"#), ("b/package.json", &with("workspace:a@*"))]), "");
    side_by_side(&["workspace:a@*", "workspace:*"], |value| holds(&dependent("no package of that name", Duty::Unclear, &[("b/package.json", &with(value))]), ""));
}

#[test]
fn a_name_of_a_package_beside_the_bee_project_is_a_need_of_its_folder() {
    let beside = |range: &str| dependent("a package beside the project", Duty::Needed, &[("../package.json", r#"{"workspaces": ["lib", "sub/*"]}"#), ("../lib/app.txt", "seed"), ("../lib/package.json", r#"{"name": "a"}"#), ("b/package.json", &format!(r#"{{"name": "b", "dependencies": {{"a": "{range}"}}}}"#))]);
    let cases = [beside("*"), beside("workspace:*")];
    let cases: Vec<(&Dependent, &str, &str)> = cases.iter().flat_map(|case| [("wrong", "rejected"), ("seed and more", "verified")].map(|(change, wanted)| (case, change, wanted))).collect();
    side_by_side(&cases, |(case, change, wanted)| {
        let (_p, seen) = judged_at(case, "sub", ("../lib/app.txt", "cat ../lib/app.txt"), change);
        assert_eq!(seen.verdict["verification"], *wanted, "{}, {change}: {:?} {:#}", case.files[3].1, seen.said(), seen.verdict);
    });
}

#[test]
fn a_package_json_beside_the_bee_project_that_bee_cannot_read_counts_only_when_a_dependency_leads_to_it() {
    let broken = ("../other/package.json", r#"{"name": "o", "dependencies": 1}"#);
    let with = |name: &str| format!(r#"{{"name": "b", "dependencies": {{"{name}": "*"}}}}"#);
    side_by_side(&[("react", "verified"), ("o", "unverified")], |(name, wanted)| {
        let case = dependent("an unreadable package beside the project", Duty::None, &[broken, ("b/package.json", &with(name))]);
        let (_p, seen) = judged_at(&case, "sub", ("a/app.txt", "cat a/app.txt"), "seed and more");
        assert_eq!(seen.verdict["verification"], *wanted, "{name}: {:?} {:#}", seen.said(), seen.verdict);
    });
}

#[test]
fn a_cargo_member_behind_a_link_is_never_read_as_no_dependency() {
    let mut case = dependent("a member behind a link", Duty::Unclear, &[("Cargo.toml", "[workspace]\nmembers = [\"b\"]\n"), ("a/Cargo.toml", &krate("a", "")), ("ext/deep/b/Cargo.toml", &krate("b", "[dependencies]\na = { path = \"../a\" }\n"))]);
    case.links.push(("b", "ext/deep/b"));
    holds(&case, "");
}

#[test]
fn a_workspace_named_in_a_command_of_a_project_two_folders_deep_is_scanned() {
    let p = standing_at("deep/sub");
    save(&p.root, ".bee/config.json", config("enforce", json!({})));
    let tool = |script: &str| json!({"name": "tool", "scripts": {"x": script}}).to_string();
    save(&p.root, "../../tool/package.json", tool("echo seed"));
    save(&p.root, "b/package.json", r#"{"name": "b", "dependencies": {"tool": "file:../../../tool"}}"#);
    save(&p.root, "tools/x.txt", "x");
    save(&p.root, &format!("{PAGES}/api.md"), page(&[value("seed")]));
    commit(&p.root, "main");
    git(&p.root, &["checkout", "-q", "-b", "x"]);
    p.lock();
    save(&p.root, "../../tool/package.json", tool("echo seed && { true || terraform apply; }"));
    save(&p.root, &format!("{PAGES}/api.md"), page(&[value("seed"), runs("again", "npm -w tool run x", "seed")]));
    let sha = build(&p.root, "seed and even more");
    p.tested(&p.root);
    p.submit(&sha);
    let seen = narrow(&p, &p.root);
    assert!(seen.affected.to_string().contains("run_refused"), "{:#}", seen.affected);
    assert_eq!(seen.verdict["verification"], "unverified", "{:#}", seen.verdict);
}
