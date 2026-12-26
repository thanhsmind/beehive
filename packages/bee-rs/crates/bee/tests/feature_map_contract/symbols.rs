use super::Project;
use serde_json::{json, Value};
use std::process::{Command, Output};

const PAGE: &str = ".bee/verify/verify-app/features/review.md";
const COPY: &str = ".claude/skills/verify-app/features/review.md";
const SERVICE: &str = "src/review.ts";
const BODY: &str = "export class ReviewService {\n  requestRework(id: string): string {\n    return `rework ${id}`;\n  }\n}\n";

fn bee(project: &Project, args: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_bee"));
    for (key, _) in std::env::vars() {
        if key.starts_with("BEE_") || key.starts_with("HERDR_") || key == "TMUX" {
            command.env_remove(key);
        }
    }
    command
        .args(args)
        .current_dir(&project.root)
        .env("HOME", project.root.parent().unwrap())
        .env("BEEHIVE_CONFIG_DIR", project.root.parent().unwrap().join("config"))
        .output()
        .unwrap()
}

fn said(out: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr))
}

fn json_of(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout).unwrap_or_else(|_| panic!("{}", said(out)))
}

fn ok(project: &Project, args: &[&str]) -> String {
    let out = bee(project, args);
    assert!(out.status.success(), "{args:?}: {}", said(&out));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn offer(entries: Value) -> Value {
    json!({"feature": "review", "title": "Review", "paths": ["app/**"], "behaviors": [{
        "id": "rework", "line": "Rework button",
        "checks": [{"id": "api", "method": "command", "run": "true", "expect": [{"contains": "ok"}], "cost": {"secs": 1, "starts": []}}],
        "entry_points": entries
    }]})
}

fn propose(project: &Project, name: &str, entries: Value) -> (i32, Value) {
    let file = project.propose(name, &offer(entries));
    project.map(&["--proposal", &file, "--apply"])
}

fn block(project: &Project) -> Value {
    let page = project.read(PAGE);
    let json = page.split("```json bee-map\n").nth(1).unwrap().split("\n```").next().unwrap();
    serde_json::from_str(json).unwrap()
}

fn points(project: &Project) -> Value {
    block(project)["behaviors"][0]["entry_points"].clone()
}

fn mapped() -> Project {
    let project = Project::new();
    project.write(SERVICE, BODY);
    let (code, report) = propose(&project, "first", json!([{"file": SERVICE, "symbol": "ReviewService.requestRework"}]));
    assert_eq!(code, 0, "{report}");
    project.commit();
    project.git(&["checkout", "-q", "-b", "work"]);
    project
}

fn impact(project: &Project) -> Value {
    json_of(&bee(project, &["verify", "impact", "--stage", "affected", "--base", "main", "--json"]))
}

fn unresolved(report: &Value) -> Vec<String> {
    report["map"]["gaps"].as_array().unwrap().iter().filter(|g| g["kind"] == "entry_unresolved" && g["open"] == true).map(|g| g["detail"].as_str().unwrap().to_string()).collect()
}

fn planned(report: &Value) -> usize {
    report["planned"].as_array().unwrap().iter().filter(|i| i["behavior"] == "rework").count()
}

#[test]
fn sp1_a_page_without_the_key_gets_no_diff() {
    let project = Project::new();
    project.write(".bee/state.json", &json!({"phase": "swarming", "feature": "fx", "approved_gates": {"context": true, "shape": true, "execution": true, "review": false}}).to_string());
    let page = "# Review\n\n## Driving it\n\n```json bee-map\n{\"paths\":[\"app/**\"],\"behaviors\":[{\"id\":\"rework\",\"line\":\"POST /rework\"}]}\n```\n";
    project.write(PAGE, page);
    project.write(".bee/verify/verify-app/features/README.md", "# Features\n\n- [Review](review.md)\n");
    project.write("app/a.ts", "export const a = 1;\n");
    project.commit();
    project.git(&["checkout", "-q", "-b", "work"]);
    ok(&project, &["orient", "--json"]);
    impact(&project);
    ok(&project, &["verify", "map"]);
    ok(&project, &["state", "route", "--set", "--class", "feature", "--lane", "tiny", "--flags", "", "--files", "1"]);
    let cell = json!({"id": "one", "feature": "fx", "title": "Send one", "lane": "tiny", "role": "code", "action": "do it", "verify": "true", "files": ["src/send.js"], "must_haves": {"truths": ["a mail leaves"]}, "deps": [], "affects_skills": [], "affects_specs": []});
    project.write(".bee/tmp/one.json", &cell.to_string());
    ok(&project, &["cells", "add", "--file", ".bee/tmp/one.json"]);
    ok(&project, &["cells", "claim", "--id", "one", "--worker", "w1"]);
    project.write("src/send.js", "export default 2\n");
    project.git(&["add", "-A"]);
    project.git(&["commit", "-q", "-m", "work\n\ncell: one"]);
    let report = json!({"outcome": "done", "commit": "none", "files": ["src/send.js"], "tests": "true — green:unit — the send file", "deviations": []});
    ok(&project, &["cells", "cap", "--id", "one", "--report", &report.to_string(), "--files", "src/send.js", "--outcome", "done"]);
    assert_eq!(project.read(PAGE), page);
    assert!(project.read(".bee/verify/verify-app/features/fx.md").contains("\"file\": \"src/send.js\""));
}

#[test]
fn sp2_a_symbol_is_stored_rendered_and_stays_byte_for_byte() {
    let project = mapped();
    assert_eq!(points(&project), json!([{"file": SERVICE, "symbol": "ReviewService.requestRework"}]));
    assert_eq!(project.read(COPY), project.read(PAGE));
    let first = project.bytes();
    for _ in 0..2 {
        let (code, report) = propose(&project, "first", json!([{"file": SERVICE, "symbol": "ReviewService::requestRework"}]));
        assert_eq!((code, &report["files_written"]), (0, &json!([])), "{report}");
    }
    assert_eq!(first, project.bytes());
}

#[test]
fn sp3_a_moved_file_keeps_the_id_the_criteria_and_the_symbol() {
    let project = mapped();
    let page = project.read(PAGE).replace("\"line\": \"Rework button\",", "\"line\": \"Rework button\",\n      \"criteria\": [\"the author sees the reason\"],");
    project.write(PAGE, &page);
    project.commit();
    std::fs::create_dir_all(project.root.join("src/services")).unwrap();
    project.git(&["mv", SERVICE, "src/services/review.ts"]);
    project.commit();
    let report = impact(&project);
    assert_eq!(unresolved(&report), Vec::<String>::new(), "{report}");
    assert!(planned(&report) > 0, "{report}");
    let (code, report) = project.map(&["--apply"]);
    assert_eq!(code, 0, "{report}");
    assert_eq!(points(&project), json!([{"file": "src/services/review.ts", "symbol": "ReviewService.requestRework"}]));
    let behavior = block(&project)["behaviors"][0].clone();
    assert_eq!((behavior["id"].as_str(), &behavior["criteria"]), (Some("rework"), &json!(["the author sees the reason"])));
    project.commit();
    let again = project.bytes();
    assert_eq!(project.map(&["--apply"]).0, 0);
    assert_eq!(again, project.bytes());
}

#[test]
fn sp3_a_renamed_function_with_the_same_body_is_followed() {
    let project = mapped();
    project.write(SERVICE, &BODY.replace("requestRework", "askForRework"));
    project.commit();
    let report = impact(&project);
    assert_eq!(unresolved(&report), Vec::<String>::new(), "{report}");
    assert!(planned(&report) > 0, "{report}");
    let (code, report) = project.map(&["--apply"]);
    assert_eq!(code, 0, "{report}");
    assert_eq!(points(&project), json!([{"file": SERVICE, "symbol": "ReviewService.askForRework"}]));
    assert_eq!(block(&project)["behaviors"][0]["id"], "rework");
}

#[test]
fn sp4_two_declarations_and_an_overload_choose_nothing() {
    let project = Project::new();
    project.write("src/two.py", "if x:\n    def run():\n        pass\nelse:\n    def run():\n        pass\n");
    project.write("src/over.ts", "function load(a: string): void\nfunction load(a: number): void\nfunction load(a: any) {}\n");
    let (code, report) = propose(&project, "two", json!([{"file": "src/two.py", "symbol": "run"}, {"file": "src/over.ts", "symbol": "load"}]));
    assert_eq!(code, 0, "{report}");
    assert_eq!(points(&project), json!([{"file": "src/two.py"}, {"file": "src/over.ts"}]));
    let text = report["gaps"].to_string();
    assert!(text.contains("2 declarations") && text.contains("run (line 2)") && text.contains("run (line 5)") && text.contains("3 declarations"), "{text}");
}

#[test]
fn sp4_an_unclear_new_symbol_leaves_the_present_item_and_the_page() {
    let project = mapped();
    let page = project.read(PAGE);
    project.write(SERVICE, &format!("{BODY}function twice() {{}}\nfunction twice() {{}}\n"));
    let (_, report) = propose(&project, "unclear", json!([{"file": SERVICE, "symbol": "twice"}]));
    assert_eq!(project.read(PAGE), page);
    let asked = report["actions"].as_array().unwrap().iter().find(|a| a["action"] == "needs_review").unwrap();
    assert!(asked["why"].as_str().unwrap().contains("twice (line 6)"), "{asked}");
}

#[test]
fn sp4_a_rename_with_two_candidates_keeps_the_old_entry_and_names_both() {
    let project = mapped();
    let page = project.read(PAGE);
    let two = BODY.replace("requestRework", "first").replace("  }\n}\n", "  }\n  second(id: string): string {\n    return `rework ${id}`;\n  }\n}\n");
    project.write(SERVICE, &two);
    project.commit();
    let report = impact(&project);
    let found = unresolved(&report);
    assert!(found.len() == 1 && found[0].contains("ReviewService.first") && found[0].contains("ReviewService.second"), "{report}");
    assert!(planned(&report) > 0, "{report}");
    let (code, report) = project.map(&["--apply"]);
    assert_eq!(code, 0, "{report}");
    assert_eq!(project.read(PAGE), page);
    assert!(report["gaps"].to_string().contains("entry_unresolved"), "{report}");
}

#[test]
fn sp5_a_path_that_leaves_the_project_is_refused_and_not_opened() {
    let project = Project::new();
    let pipe = project.root.parent().unwrap().join("outside.ts");
    assert!(Command::new("mkfifo").arg(&pipe).status().unwrap().success());
    std::os::unix::fs::symlink(&pipe, project.root.join("src/out.ts")).unwrap();
    std::os::unix::fs::symlink(project.root.parent().unwrap(), project.root.join("away")).unwrap();
    for file in [pipe.to_str().unwrap(), "../outside.ts", "src/out.ts", "away/outside.ts"] {
        let (code, report) = propose(&project, "out", json!([{"file": file, "symbol": "a"}]));
        assert_eq!((code, report["kind"].as_str()), (2, Some("invalid_proposal")), "{file}: {report}");
        assert!(!project.root.join(PAGE).exists());
    }
    let cell = json!({"id": "out", "feature": "fx", "title": "Out", "lane": "tiny", "role": "code", "action": "do it", "verify": "true", "files": ["src/send.js"], "map": offer(json!([{"file": "src/out.ts"}])), "must_haves": {"truths": ["a mail leaves"]}, "deps": [], "affects_skills": [], "affects_specs": []});
    project.write(".bee/tmp/out.json", &cell.to_string());
    let added = bee(&project, &["cells", "add", "--file", ".bee/tmp/out.json"]);
    assert!(!added.status.success() && said(&added).contains("leads outside the project"), "{}", said(&added));
    let page = "# Review\n\n```json bee-map\n{\"behaviors\":[{\"id\":\"rework\",\"paths\":[\"src/**\"],\"entry_points\":[{\"file\":\"src/out.ts\",\"symbol\":\"a\"}]}]}\n```\n";
    project.write(PAGE, page);
    project.commit();
    project.git(&["checkout", "-q", "-b", "work"]);
    project.write("src/send.js", "export default 2\n");
    project.commit();
    let report = impact(&project);
    assert!(unresolved(&report).iter().any(|d| d.contains("leads outside")), "{report}");
    assert_eq!(project.map(&["--apply"]).0, 0);
    assert_eq!(project.read(PAGE), page);
}

fn stored(source: &str, file: &str, symbol: &str) -> Option<String> {
    let project = Project::new();
    project.write(file, source);
    let (code, report) = propose(&project, "one", json!([{"file": file, "symbol": symbol}]));
    assert_eq!(code, 0, "{report}");
    points(&project)[0]["symbol"].as_str().map(str::to_string)
}

#[test]
fn text_in_strings_comments_templates_and_expressions_opens_no_scope() {
    let script = "// function ghost() {\n/* class Ghost { */\nconst a = 'function ghost() {';\nconst b = `x ${a + `{`} function ghost() {}`;\nconst c = /[{}]'\"/g;\nconst d = 4 / 2; const e = d / 1;\nif (a) /}/.test(a);\nexport class Outer {\n  static Inner = class {\n    go() { return '}'; }\n  };\n  Ünï = (x: number): { ok: boolean } => ({ ok: x > 0 });\n}\nexport const api = { nested: { save<T>(value: T): Promise<T> { return Promise.resolve(value); } } };\nnamespace Space { export async function later() {} }\n";
    let crlf = script.replace('\n', "\r\n");
    for source in [script, crlf.as_str()] {
        for name in ["Outer.Inner.go", "Outer.Ünï", "api.nested.save", "Space.later"] {
            assert_eq!(stored(source, "src/a.ts", name), Some(name.to_string()), "{name}");
        }
        assert_eq!(stored(source, "src/a.ts", "ghost"), None);
    }
    let view = "export function Card({ title }) {\n  const close = () => title;\n  return <div onClick={close}>don't {title ? <b>{'}'}</b> : null} // {\"(\"}</div>;\n}\nexport const after = () => <>{`)`}</>;\n";
    for name in ["Card", "Card.close", "after"] {
        assert_eq!(stored(view, "src/card.tsx", name), Some(name.to_string()), "{name}");
    }
    let ambient = "declare module 'x' {\n  export function inside(): void\n}\nfunction inside() {}\n";
    assert_eq!(stored(ambient, "src/b.ts", "inside"), None);
    assert_eq!(stored("export function open() {\n  return 1;\n", "src/broken.ts", "open"), None);
    assert_eq!(stored("function go() {}\n", "src/a.go", "go"), None);
}

#[test]
fn python_and_rust_names_carry_their_scope() {
    let python = "class A:\n    \"\"\"def ghost():\n    \"\"\"\n\n    @property\n    def name(self):\n        def inner():\n            return f\"{self.x[\"y\"]} {{\"\n        return inner()\n\ndef name():\n    pass\n";
    for symbol in ["A.name", "A.name.inner", "name"] {
        assert_eq!(stored(python, "app/a.py", symbol), Some(symbol.to_string()), "{symbol}");
    }
    assert_eq!(stored(python, "app/a.py", "ghost"), None);
    let rust = "struct A;\nstruct B;\nimpl A {\n    fn run(&self) -> char { '{' }\n}\nimpl<'a> Trait<'a> for B {\n    fn run(&self) -> &'a str { r#\"}\"# }\n}\nmod m {\n    pub(crate) fn deep<const N: usize>() where [u8; N]: Sized { /* /* } */ */ }\n}\nquote! { fn made() {} }\n";
    for symbol in ["A::run", "B::run", "m::deep"] {
        assert_eq!(stored(rust, "app/a.rs", symbol), Some(symbol.to_string()), "{symbol}");
    }
    assert_eq!(stored(rust, "app/a.rs", "run"), None);
    assert_eq!(stored(rust, "app/a.rs", "made"), None);
}

#[test]
fn a_file_over_the_limit_keeps_the_item_without_the_symbol_and_an_edit_by_hand_stays() {
    let big = format!("function go() {{}}\n//{}\n", "x".repeat(1024 * 1024));
    assert_eq!(stored(&big, "src/big.ts", "go"), None);
    let project = mapped();
    let edited = project.read(PAGE).replace("ReviewService.requestRework", "ReviewService.byHand");
    project.write(PAGE, &edited);
    let (code, report) = project.map(&["--apply"]);
    assert_eq!(code, 0, "{report}");
    assert_eq!(project.read(PAGE), edited);
}

#[test]
fn the_cap_follows_a_rename_drafts_the_changed_function_and_the_prompt_names_it() {
    let project = mapped();
    project.write(".bee/state.json", &json!({"phase": "swarming", "feature": "fx", "approved_gates": {"context": true, "shape": true, "execution": true, "review": false}}).to_string());
    project.write("src/mail.ts", "export function send(to: string) {\n  return to;\n}\n\nexport function other() {}\n");
    project.commit();
    ok(&project, &["state", "route", "--set", "--class", "feature", "--lane", "tiny", "--flags", "", "--files", "1"]);
    let cell = json!({"id": "one", "feature": "fx", "title": "Send one", "lane": "tiny", "role": "code", "action": "do it", "verify": "true", "files": ["src/mail.ts", SERVICE], "map": {"feature": "review", "behaviors": [{"id": "rework"}, {"id": "mail"}]}, "must_haves": {"truths": ["a mail leaves"]}, "deps": [], "affects_skills": [], "affects_specs": []});
    project.write(".bee/tmp/one.json", &cell.to_string());
    ok(&project, &["cells", "add", "--file", ".bee/tmp/one.json"]);
    ok(&project, &["cells", "claim", "--id", "one", "--worker", "w1"]);
    let prompt = ok(&project, &["dispatch", "prepare", "--kind", "cell", "--cell", "one", "--worker", "w1", "--runtime", "claude", "--json"]);
    assert!(prompt.contains("entry points: src/review.ts#ReviewService.requestRework"), "{prompt}");
    project.write("src/mail.ts", "export function send(to: string) {\n  return to.trim();\n}\n\nexport function other() {}\n");
    project.write(SERVICE, &BODY.replace("requestRework", "askForRework"));
    project.git(&["add", "-A"]);
    project.git(&["commit", "-q", "-m", "work\n\ncell: one"]);
    let report = json!({"outcome": "done", "commit": "none", "files": ["src/mail.ts", SERVICE], "tests": "true — green:unit — the mail files", "deviations": []});
    ok(&project, &["cells", "cap", "--id", "one", "--report", &report.to_string(), "--files", &format!("src/mail.ts,{SERVICE}"), "--outcome", "done"]);
    assert_eq!(points(&project), json!([{"file": SERVICE, "symbol": "ReviewService.askForRework"}]), "{}", project.read(PAGE));
    let pages: String = std::fs::read_dir(project.root.join(".bee/verify/verify-app/features")).unwrap().map(|e| std::fs::read_to_string(e.unwrap().path()).unwrap()).collect();
    assert!(pages.contains("\"symbol\": \"send\"") || pages.contains("\"symbol\":\"send\""), "{pages}");
}
