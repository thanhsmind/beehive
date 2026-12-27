#![cfg(any(target_os = "linux", target_os = "macos"))]

use serde_json::{json, Value};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const STANDIN: &str = include_str!("nav_contract.rs");

const SHARED: &str = "// @blocks\nexport function notify(to) {\n  return to\n}\n";
const CHANGED: &str = "// @blocks\nexport function notify(to) {\n  return to.trim()\n}\n";
const SCREEN: &str = "// @blocks\nimport { notify } from \"../shared/notify.ts\"\nexport function reworkButton(id) {\n  return notify(id)\n}\n";

fn stub(name: &str) -> &'static str {
    let opening = format!("const {name}: &str = r#\"");
    let from = STANDIN.find(&opening).expect("the stand-in of nav_contract") + opening.len();
    &STANDIN[from..from + STANDIN[from..].find("\"#;").expect("the end of the stand-in")]
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn program(path: &Path, text: &str) {
    write(path, text);
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn page(paths: &str, behavior: &str, entries: Value) -> String {
    let check = json!({"id": "api", "method": "command", "run": format!("echo {behavior} ok"), "expect": [{"contains": "ok"}], "cost": {"secs": 2, "starts": []}});
    let block = json!({"paths": [paths], "behaviors": [{"id": behavior, "line": format!("{behavior} button"), "risk": "low", "entry_points": entries, "checks": [check]}]});
    format!("# Feature\n\n## How to get to it\n\n- {behavior} button\n\n```json bee-map\n{block}\n```\n")
}

struct Bench {
    _tmp: tempfile::TempDir,
    base: PathBuf,
    root: PathBuf,
}

impl Drop for Bench {
    fn drop(&mut self) {
        self.command(&["nav", "stop", "--all"]).output().unwrap();
    }
}

impl Bench {
    fn new() -> Bench {
        let tmp = tempfile::Builder::new().prefix("navmap").tempdir_in("/tmp").unwrap();
        let base = tmp.path().canonicalize().unwrap();
        let bench = Bench { _tmp: tmp, root: base.join("repo"), base };
        let tools = bench.base.join("tools");
        program(&tools.join("python"), stub("WRAPPER"));
        program(&tools.join("node"), stub("NODE"));
        for (name, version, entry) in [("typescript-language-server", "5.1.3", "cli.mjs"), ("typescript", "5.9.3", "tsserver.js")] {
            write(&tools.join(name).join("package.json"), &json!({"version": version}).to_string());
            write(&tools.join(name).join("lib").join(entry), "");
        }
        for (path, text) in [
            ("serena/__init__.py", ""),
            ("serena/config/__init__.py", ""),
            ("serena/config/serena_config.py", "class SerenaConfig:\n    pass\n"),
            ("swelsp_core/__init__.py", ""),
            ("swelsp_core/analysis_scope.py", stub("SCOPE")),
            ("serena_agent/__init__.py", ""),
            ("serena_agent/bridge.py", stub("BRIDGE")),
            ("solidlsp/__init__.py", ""),
            ("solidlsp/ls_process.py", stub("LS_PROCESS")),
            ("solidlsp/language_servers/__init__.py", ""),
            ("solidlsp/language_servers/typescript_language_server.py", stub("SERVER")),
            ("serena_agent-1.1.2.dist-info/METADATA", "Name: serena-agent\nVersion: 1.1.2\n"),
            ("swelsp_workspace-0.1.0.dist-info/METADATA", "Name: swelsp-workspace\nVersion: 0.1.0\n"),
        ] {
            write(&tools.join("stubs").join(path), text);
        }
        std::fs::create_dir_all(bench.base.join("run")).unwrap();
        bench.mode("auto");
        bench.put(".bee/onboarding.json", r#"{"version":1,"completed":true}"#);
        bench.put(".bee/config.json", "{}");
        std::fs::create_dir_all(bench.root.join(".bee/bin")).unwrap();
        std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_bee"), bench.root.join(".bee/bin/bee")).unwrap();
        bench.put(".gitignore", ".bee/*\n!.bee/config.json\n!.bee/onboarding.json\n!.bee/verify/\n");
        bench.put("tsconfig.json", "{}");
        bench.put("src/shared/notify.ts", SHARED);
        bench.put("src/screens/review.ts", SCREEN);
        bench.put("src/screens/menu.ts", "export const menu = []\n");
        let entries = json!([{"file": "src/screens/review.ts", "symbol": "reworkButton"}, {"file": "src/screens/menu.ts"}]);
        bench.put(".bee/verify/verify-app/features/screen.md", &page("src/screens/**", "rework", entries));
        bench.put(".bee/verify/verify-app/features/shared.md", &page("src/shared/**", "mail", json!([])));
        bench.git(&["init", "-q", "-b", "main"]);
        bench.git(&["config", "user.email", "t@example.com"]);
        bench.git(&["config", "user.name", "t"]);
        bench.commit();
        bench.git(&["checkout", "-q", "-b", "work"]);
        bench
    }

    fn mode(&self, mode: &str) {
        let tools = self.base.join("tools");
        let backend = json!({
            "kind": "swelsp",
            "python": tools.join("python"),
            "node": tools.join("node"),
            "typescript_language_server": tools.join("typescript-language-server/lib/cli.mjs"),
            "tsserver": tools.join("typescript/lib/tsserver.js"),
        });
        let code_nav = json!({"mode": mode, "start_secs": 20, "query_secs": 10, "backend": backend});
        write(&self.base.join("config/config.json"), &json!({"code_nav": code_nav}).to_string());
    }

    fn put(&self, path: &str, text: &str) {
        write(&self.root.join(path), text);
    }

    fn git(&self, args: &[&str]) {
        let out = Command::new("git").args(args).current_dir(&self.root).output().unwrap();
        assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    }

    fn commit(&self) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", "step"]);
    }

    fn change(&self) {
        self.put("src/shared/notify.ts", CHANGED);
        self.commit();
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_bee"));
        command
            .args(args)
            .current_dir(&self.root)
            .env("HOME", &self.base)
            .env("BEEHIVE_CONFIG_DIR", self.base.join("config"))
            .env("XDG_RUNTIME_DIR", self.base.join("run"))
            .env_remove("BEE_NAV");
        command
    }

    fn said(&self, args: &[&str]) -> String {
        let out = self.command(args).output().unwrap();
        let said = String::from_utf8_lossy(&out.stdout).into_owned();
        assert!(!said.is_empty(), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
        said
    }

    fn report(&self, args: &[&str]) -> Value {
        serde_json::from_str(&self.said(args)).unwrap()
    }

    fn impact(&self) -> Value {
        self.report(&["verify", "impact", "--base", "main", "--json"])
    }

    fn untouched(&self) -> bool {
        std::fs::read_dir(self.base.join("run")).unwrap().next().is_none() && !self.base.join("tools/grandchildren").exists()
    }
}

fn items(report: &Value) -> Vec<&Value> {
    ["planned", "deferred"].iter().flat_map(|key| report[key].as_array().unwrap()).collect()
}

fn named<'a>(report: &'a Value, feature: &str) -> Option<&'a Value> {
    items(report).into_iter().find(|item| item["feature"] == feature)
}

fn coverage_gaps(report: &Value) -> Vec<&Value> {
    report["map"]["gaps"].as_array().unwrap().iter().filter(|gap| gap["kind"] == "reference_coverage").collect()
}

#[test]
fn a_changed_shared_function_adds_the_behavior_of_its_caller_and_removes_no_duty() {
    let bench = Bench::new();
    let saved = bench.report(&["nav", "references", "--file", "src/shared/notify.ts", "--symbol", "notify", "--save", "--json"]);
    let record: Value = serde_json::from_str(&std::fs::read_to_string(bench.root.join(saved["data"]["saved"].as_str().unwrap())).unwrap()).unwrap();
    assert_eq!(record["backend"], saved["backend"], "{record}");
    assert_eq!(record["document"], saved["document"], "{record}");
    bench.change();
    bench.mode("off");
    let before = bench.impact();
    assert!(named(&before, "screen").is_none(), "{before}");
    bench.mode("auto");
    let after = bench.impact();
    let caller = named(&after, "screen").unwrap_or_else(|| panic!("{after}"));
    assert_eq!(caller["why"]["hit"], "reference", "{after}");
    assert_eq!(caller["why"]["reference"]["source"], "src/shared/notify.ts#notify", "{after}");
    let location = caller["why"]["reference"]["location"].as_str().unwrap();
    assert!(location.starts_with("src/screens/review.ts:"), "{after}");
    assert!(caller["why"]["reference"]["coverage"].is_string(), "{after}");
    for duty in items(&before) {
        assert!(items(&after).contains(&duty), "{duty} is gone: {after}");
    }
    assert_eq!(after["references"]["declarations"], 1, "{after}");
    assert!(after["references"]["elapsed_ms"].is_u64(), "{after}");
    assert!(!coverage_gaps(&after).iter().any(|gap| gap["detail"].as_str().unwrap().contains("no saved answer")), "{after}");
    let quick = bench.said(&["verify", "quick", "--base", "main", "--json"]);
    assert!(!quick.contains("reference"), "{quick}");
}

#[test]
fn with_the_mode_off_or_shadow_impact_gives_the_bytes_of_v3_4() {
    let bench = Bench::new();
    bench.change();
    let config = bench.base.join("config/config.json");
    std::fs::remove_file(&config).unwrap();
    let plain = bench.said(&["verify", "impact", "--base", "main", "--json"]);
    for mode in ["off", "shadow"] {
        bench.mode(mode);
        assert_eq!(bench.said(&["verify", "impact", "--base", "main", "--json"]), plain, "{mode}");
        assert!(bench.untouched(), "{mode} starts a process");
    }
    assert!(!plain.contains("reference"), "{plain}");
}

#[test]
fn a_partial_answer_leaves_the_conclusion_as_it_was() {
    let bench = Bench::new();
    bench.put("src/dispatch.ts", "export const table = [\"notify\"]\n");
    bench.commit();
    bench.git(&["branch", "-f", "main"]);
    bench.change();
    let affected = || bench.report(&["verify", "affected", "--base", "main", "--json"]);
    bench.mode("off");
    let before = affected();
    bench.mode("auto");
    let after = affected();
    let gaps = coverage_gaps(&after);
    assert!(gaps.iter().any(|gap| gap["detail"].as_str().unwrap().contains("partial")), "{after}");
    assert!(gaps.iter().all(|gap| gap["open"] == false), "{after}");
    assert_eq!(after["conclusion"], before["conclusion"], "{after}");
    assert_eq!(named(&after, "screen").unwrap()["state"], "passed", "{after}");
}

#[test]
fn dispatch_prepare_names_one_command_for_each_entry_point_and_starts_no_process() {
    let bench = Bench::new();
    bench.put(".bee/state.json", &json!({"phase": "swarming", "feature": "fx", "approved_gates": {"context": true, "shape": true, "execution": true, "review": false}}).to_string());
    bench.said(&["state", "route", "--set", "--class", "feature", "--lane", "tiny", "--flags", "", "--files", "1", "--json"]);
    let cell = json!({"id": "one", "feature": "fx", "title": "Rework", "lane": "tiny", "role": "code", "action": "do it", "verify": "true", "files": ["src/screens/review.ts"], "map": {"feature": "screen", "behaviors": [{"id": "rework"}]}, "must_haves": {"truths": ["a mail leaves"]}, "deps": [], "affects_skills": [], "affects_specs": []});
    bench.put(".bee/tmp/one.json", &cell.to_string());
    bench.said(&["cells", "add", "--file", ".bee/tmp/one.json", "--json"]);
    bench.said(&["cells", "claim", "--id", "one", "--worker", "w1", "--json"]);
    let prepare = || {
        let out = bench.report(&["dispatch", "prepare", "--kind", "cell", "--cell", "one", "--worker", "w1", "--runtime", "claude", "--json"]);
        fn prompt(value: &Value) -> Option<String> {
            match value {
                Value::String(text) if text.contains("Proof rules:") => Some(text.clone()),
                Value::Object(map) => map.values().find_map(prompt),
                Value::Array(rows) => rows.iter().find_map(prompt),
                _ => None,
            }
        }
        prompt(&out).unwrap_or_else(|| panic!("{out}"))
    };
    bench.mode("off");
    let plain = prepare();
    bench.mode("shadow");
    assert_eq!(prepare(), plain);
    bench.mode("auto");
    let offered = prepare();
    assert!(bench.untouched(), "dispatch prepare starts a process");
    let added: Vec<&str> = offered.lines().filter(|line| line.contains("from the project root: .bee/bin/bee nav")).collect();
    assert_eq!(
        added,
        [
            "    - offer, not a duty; from the project root: .bee/bin/bee nav definition --file 'src/screens/review.ts' --symbol 'reworkButton'",
            "    - from the project root: .bee/bin/bee nav overview --file 'src/screens/menu.ts'",
        ],
        "{offered}"
    );
    let without: Vec<&str> = offered.lines().filter(|line| !added.contains(line)).collect();
    assert_eq!(without, plain.lines().collect::<Vec<_>>());
    for line in added {
        let command = line.split("project root: ").nth(1).unwrap();
        let mut shell = Command::new("sh");
        let envs = bench.command(&[]);
        shell.args(["-c", &format!("{command} --json")]).current_dir(&bench.root);
        for (key, value) in envs.get_envs() {
            match value {
                Some(value) => shell.env(key, value),
                None => shell.env_remove(key),
            };
        }
        let out = shell.env("PATH", "/usr/bin:/bin").output().unwrap();
        let answer: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|_| panic!("{command}: {}", String::from_utf8_lossy(&out.stderr)));
        assert_eq!(answer["status"], "ok", "{command}: {answer}");
    }
}

#[test]
fn the_end_of_the_shared_limit_stops_no_backend_and_counts_no_failure() {
    let bench = Bench::new();
    let functions = |body: &str| (0..10).map(|n| format!("export function step{n}() {{\n  return {body}\n}}\n")).collect::<String>();
    bench.put("src/shared/notify.ts", &format!("// @blocks @step\n{}", functions("1")));
    bench.commit();
    bench.git(&["branch", "-f", "main"]);
    bench.put("src/shared/notify.ts", &format!("// @blocks @step\n{}", functions("2")));
    bench.commit();
    let config = bench.base.join("config/config.json");
    let mut limits: Value = serde_json::from_str(&std::fs::read_to_string(&config).unwrap()).unwrap();
    limits["code_nav"]["start_secs"] = json!(3);
    limits["code_nav"]["query_secs"] = json!(5);
    write(&config, &limits.to_string());
    let began = std::time::Instant::now();
    let report = bench.impact();
    assert!(began.elapsed() < std::time::Duration::from_secs(12), "{report}");
    assert!(coverage_gaps(&report).iter().any(|gap| gap["detail"].as_str().unwrap().contains("busy")), "{report}");
    let status = bench.report(&["nav", "status", "--json"]);
    assert_eq!(status["data"]["running"], true, "{status}");
    let users = std::fs::read_dir(bench.base.join("run")).unwrap().flatten();
    let folders = users.flat_map(|user| std::fs::read_dir(user.path()).unwrap().flatten());
    let held: Vec<String> = folders.flat_map(|folder| std::fs::read_dir(folder.path()).unwrap().flatten()).map(|file| file.file_name().to_string_lossy().into_owned()).collect();
    assert!(!held.iter().any(|name| name.starts_with("failures-") || name == "interrupted"), "{held:?}");
}
