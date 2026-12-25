#![cfg(unix)]

use serde_json::{json, Value};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Output};

const FAKE_GH: &str = r#"#!/usr/bin/env bash
set -euo pipefail
printf '%s\n' "$*" >> "$STATE/calls"
body_file=""
notes_file=""
previous=""
for word in "$@"; do
  case "$previous" in
    --body-file) body_file="$word" ;;
    --notes-file) notes_file="$word" ;;
  esac
  previous="$word"
done
change() {
  jq "$@" "$STATE/issues.json" > "$STATE/issues.next"
  mv "$STATE/issues.next" "$STATE/issues.json"
}
case "$1 $2" in
  "run view")
    case "$*" in
      *--log-failed*) cat "$STATE/log" ;;
      *) cat "$STATE/jobs.json" ;;
    esac
    ;;
  "label create") ;;
  "issue list") jq '[.[] | select(.state == "open") | del(.state)]' "$STATE/issues.json" ;;
  "issue create")
    change --rawfile body "$body_file" --arg title "$4" \
      '. + [{number: (length + 1), title: $title, state: "open", body: $body, comments: []}]'
    ;;
  "issue comment")
    change --rawfile body "$body_file" --argjson number "$3" \
      'map(if .number == $number then .comments += [{body: $body}] else . end)'
    ;;
  "release view")
    left="$(cat "$STATE/absent" 2> /dev/null || echo 0)"
    if [ "$left" -gt 0 ]; then
      echo "$((left - 1))" > "$STATE/absent"
      echo "release not found" >&2
      exit 1
    fi
    [ -f "$STATE/notes" ] || { echo "release not found" >&2; exit 1; }
    case "$*" in
      *isDraft*) echo false ;;
      *) cat "$STATE/notes" ;;
    esac
    ;;
  "release edit") cp "$notes_file" "$STATE/notes" ;;
  "api repos/"*)
    job="${2#repos/owner/repo/check-runs/}"
    cat "$STATE/annotations/${job%/annotations}.json" 2> /dev/null || { echo "HTTP 403" >&2; exit 1; }
    ;;
  *) exit 9 ;;
esac
"#;

fn repo_file(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).ancestors().nth(4).unwrap().join(rel)
}

fn script() -> PathBuf {
    repo_file("scripts/ci-result.sh")
}

fn workflow_env(payload: &Value) -> Vec<(String, String)> {
    let workflow =
        std::fs::read_to_string(repo_file(".github/workflows/ci-result.yml")).unwrap();
    workflow
        .lines()
        .filter_map(|line| {
            let (key, rest) = line.trim().split_once(": ${{ github.event.workflow_run.")?;
            let field = rest.strip_suffix(" }}")?;
            let value = match &payload[field] {
                Value::String(text) => text.clone(),
                Value::Number(number) => number.to_string(),
                _ => panic!("the workflow_run payload has no field {field}"),
            };
            Some((key.to_string(), value))
        })
        .collect()
}

fn red_log(names: &[&str]) -> String {
    names
        .iter()
        .map(|n| format!("verify\tRun verify chain\t2026-01-01T00:00:00.0000000Z test {n} ... FAILED\r\n"))
        .chain(["verify\tRun verify chain\t2026-01-01T00:00:01.0000000Z test fine ... ok\n".to_string()])
        .collect()
}

#[derive(Clone)]
struct Run {
    id: u64,
    event: &'static str,
    conclusion: &'static str,
    name: &'static str,
    path: &'static str,
    branch: &'static str,
    title: &'static str,
}

const TAG_RUN: Run = Run {
    id: 100,
    event: "push",
    conclusion: "failure",
    name: "CI",
    path: ".github/workflows/ci.yml",
    branch: "v1.2.0",
    title: "Release 1.2.0",
};

const WINDOWS_RUN: Run =
    Run { name: "Windows", path: ".github/workflows/windows.yml", ..TAG_RUN };

const BINARIES_RUN: Run = Run {
    name: "Release binaries v1.2.0",
    path: ".github/workflows/release-binaries.yml",
    title: "Release binaries v1.2.0",
    ..TAG_RUN
};

const MANUAL_BINARIES_RUN: Run = Run {
    event: "workflow_dispatch",
    name: "Release binaries v1.1.0",
    branch: "main",
    title: "Release binaries v1.1.0",
    ..BINARIES_RUN
};

struct World {
    dir: tempfile::TempDir,
    wait_secs: &'static str,
}

impl World {
    fn new() -> World {
        let world = World { dir: tempfile::tempdir().unwrap(), wait_secs: "60" };
        world.write("bin/gh", FAKE_GH);
        std::fs::set_permissions(world.path("bin/gh"), std::fs::Permissions::from_mode(0o755))
            .unwrap();
        world.write(".claude-plugin/plugin.json", r#"{"version":"1.2.0"}"#);
        world.write("issues.json", "[]");
        world.write("notes", "the release notes\n");
        world.write("log", &red_log(&["b::second", "a::first"]));
        world.write(
            "jobs.json",
            &json!({"jobs": [
                {"name": "verify", "conclusion": "failure", "steps": [
                    {"name": "Build the binary", "conclusion": "success"},
                    {"name": "Run verify chain", "conclusion": "failure"},
                ]},
                {"name": "other", "conclusion": "success", "steps": []},
            ]})
            .to_string(),
        );
        world
    }

    fn path(&self, rel: &str) -> PathBuf {
        self.dir.path().join(rel)
    }

    fn write(&self, rel: &str, body: &str) {
        let path = self.path(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, body).unwrap();
    }

    fn read(&self, rel: &str) -> String {
        std::fs::read_to_string(self.path(rel)).unwrap_or_default()
    }

    fn issues(&self) -> Vec<Value> {
        serde_json::from_str(&self.read("issues.json")).unwrap()
    }

    fn output(&self, run: &Run) -> Output {
        let path = format!("{}:{}", self.path("bin").display(), std::env::var("PATH").unwrap());
        let payload = json!({
            "id": run.id,
            "event": run.event,
            "conclusion": run.conclusion,
            "name": run.name,
            "path": run.path,
            "head_branch": run.branch,
            "display_title": run.title,
            "head_sha": "0123456789abcdef",
            "html_url": format!("https://example.invalid/runs/{}", run.id),
        });
        Command::new("bash")
            .arg(script())
            .current_dir(self.dir.path())
            .env("PATH", path)
            .env("STATE", self.dir.path())
            .env("GH_REPO", "owner/repo")
            .env("CI_RESULT_WAIT_SECS", self.wait_secs)
            .env("CI_RESULT_POLL_SECS", "0")
            .envs(workflow_env(&payload))
            .output()
            .expect("bash runs")
    }

    fn run(&self, run: &Run) -> String {
        let out = self.output(run);
        let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
        assert!(out.status.success(), "{stderr}");
        stderr
    }
}

const OUT_OF_TIME: &str = "The job has exceeded the maximum execution time of 40m0s";
const REPLACED: &str =
    "Canceling since a higher priority waiting request for ci-CI-refs/heads/main exists";

fn cancelled_world(message: Option<&str>) -> World {
    let world = World::new();
    world.write("log", "");
    world.write(
        "jobs.json",
        &json!({"jobs": [
            {"databaseId": 11, "name": "lint", "conclusion": "success", "steps": []},
            {"databaseId": 22, "name": "verify-windows", "conclusion": "cancelled", "steps": [
                {"name": "Run the tests", "conclusion": "cancelled"},
            ]},
        ]})
        .to_string(),
    );
    if let Some(message) = message {
        world.write(
            "annotations/22.json",
            &json!([{"annotation_level": "failure", "message": message}]).to_string(),
        );
    }
    world
}

fn body(issue: &Value) -> &str {
    issue["body"].as_str().unwrap()
}

#[test]
fn a_red_run_with_tests_files_a_bug_with_the_version_the_workflow_and_the_sorted_names() {
    let world = World::new();
    world.run(&TAG_RUN);
    let issues = world.issues();
    assert_eq!(issues.len(), 1);
    let text = body(&issues[0]);
    assert!(text.contains("Version: v1.2.0\n"), "{text}");
    assert!(text.contains("Workflow: CI\n"), "{text}");
    assert!(text.contains("```text\na::first\nb::second\n```"), "{text}");
    assert!(!text.contains("fine"), "{text}");
    assert!(issues[0]["title"].as_str().unwrap().contains("v1.2.0"));
    assert!(world.read("calls").contains("--label verify-red"));
    let notes = world.read("notes");
    assert!(notes.contains("the release notes"), "{notes}");
    assert!(notes.contains("- CI result, CI: red (https://example.invalid/runs/100)"), "{notes}");
}

#[test]
fn a_test_name_from_the_log_stays_inside_its_block_and_is_cut() {
    let world = World::new();
    let long = "x".repeat(400);
    world.write("log", &red_log(&["a::```\u{20}@someone", &long, "$(touch pwned) --repo other"]));
    world.run(&TAG_RUN);
    let issues = world.issues();
    let text = body(&issues[0]);
    assert_eq!(text.matches("```").count(), 2, "{text}");
    let inside = text.split("```").nth(1).unwrap();
    assert!(inside.contains("@someone"), "{text}");
    assert!(inside.contains("$(touch pwned) --repo other"), "{text}");
    assert!(!text.contains(&"x".repeat(201)), "{text}");
    assert!(!world.path("pwned").exists());
    assert!(!world.read("calls").contains("--repo other"));
}

#[test]
fn a_red_run_with_no_failed_test_names_the_failed_job_and_step() {
    let world = World::new();
    world.write("log", "verify\tBuild\t2026-01-01T00:00:00Z error: could not compile\n");
    world.run(&TAG_RUN);
    let text = body(&world.issues()[0]).to_string();
    assert!(text.contains("verify: Run verify chain"), "{text}");
    assert!(!text.contains("other:"), "{text}");
}

#[test]
fn a_timed_out_run_files_a_bug() {
    let world = World::new();
    world.write("log", "");
    world.write(
        "jobs.json",
        &json!({"jobs": [{"name": "verify-windows", "conclusion": "timed_out", "steps": []}]})
            .to_string(),
    );
    world.run(&Run { conclusion: "timed_out", ..WINDOWS_RUN });
    let text = body(&world.issues()[0]).to_string();
    assert!(text.contains("Result: timed_out"), "{text}");
    assert!(text.contains("verify-windows: no failed step"), "{text}");
}

#[test]
fn the_same_failures_again_give_one_comment_for_each_run_id_and_no_second_issue() {
    let world = World::new();
    world.run(&TAG_RUN);
    world.run(&TAG_RUN);
    assert_eq!(world.issues()[0]["comments"].as_array().unwrap().len(), 0);
    let windows = Run { id: 200, ..WINDOWS_RUN };
    world.run(&windows);
    world.run(&windows);
    let issues = world.issues();
    assert_eq!(issues.len(), 1);
    let comments = issues[0]["comments"].as_array().unwrap();
    assert_eq!(comments.len(), 1, "{comments:?}");
    assert!(comments[0]["body"].as_str().unwrap().contains("Workflow: Windows"));

    world.write("log", &red_log(&["c::other"]));
    world.run(&Run { id: 300, ..TAG_RUN });
    assert_eq!(world.issues().len(), 2);
}

#[test]
fn a_closed_issue_with_the_same_failures_gives_a_new_issue() {
    let world = World::new();
    world.run(&TAG_RUN);
    let mut issues = world.issues();
    issues[0]["state"] = json!("closed");
    world.write("issues.json", &Value::from(issues).to_string());
    world.run(&Run { id: 101, ..TAG_RUN });
    let issues = world.issues();
    assert_eq!(issues.len(), 2);
    assert_eq!(issues[0]["comments"].as_array().unwrap().len(), 0);
}

#[test]
fn a_normal_push_and_a_pull_request_file_nothing() {
    let world = World::new();
    world.run(&Run { branch: "main", ..TAG_RUN });
    world.run(&Run { branch: "v2-rewrite", ..TAG_RUN });
    world.run(&Run { event: "pull_request", ..TAG_RUN });
    assert_eq!(world.read("calls"), "");
}

#[test]
fn a_nightly_or_manual_run_files_a_bug_and_writes_no_release_note() {
    for event in ["schedule", "workflow_dispatch"] {
        let world = World::new();
        world.run(&Run { event, branch: "main", ..TAG_RUN });
        let text = body(&world.issues()[0]).to_string();
        assert!(text.contains("Version: 1.2.0, not tagged (branch `main` at 01234567)"), "{text}");
        assert!(!world.read("calls").contains("release "), "{}", world.read("calls"));
    }
}

#[test]
fn a_manual_release_binaries_run_takes_its_tag_from_the_run_name() {
    let world = World::new();
    world.run(&MANUAL_BINARIES_RUN);
    let issues = world.issues();
    let text = body(&issues[0]);
    assert!(text.contains("Version: v1.1.0\n"), "{text}");
    assert!(text.contains("Workflow: Release binaries\n"), "{text}");
    assert_eq!(issues[0]["title"], "verify-red: Release binaries is red on v1.1.0");
    assert!(world.read("calls").contains("release edit v1.1.0"));
    assert!(world.read("notes").contains("- CI result, Release binaries: red ("));
}

#[test]
fn a_green_manual_release_binaries_run_notes_the_release_of_its_tag_input() {
    let world = World::new();
    world.run(&Run { conclusion: "success", ..MANUAL_BINARIES_RUN });
    assert_eq!(world.issues().len(), 0);
    let calls = world.read("calls");
    assert!(calls.contains("release edit v1.1.0"), "{calls}");
    let notes = world.read("notes");
    assert!(notes.contains("- CI result, Release binaries: green ("), "{notes}");
}

fn run_with_a_start_tag_and_another_tag_input(conclusion: &'static str, result: &str) -> World {
    let world = World::new();
    world.run(&Run { conclusion, branch: "v1.2.0", ..MANUAL_BINARIES_RUN });
    let calls = world.read("calls");
    assert!(calls.contains("release edit v1.1.0"), "{calls}");
    assert!(!calls.contains("v1.2.0"), "{calls}");
    let notes = world.read("notes");
    let line = format!("- CI result, Release binaries: {result} (");
    assert!(notes.contains(&line), "{notes}");
    world
}

#[test]
fn the_tag_input_of_a_red_manual_release_binaries_run_wins_over_its_start_tag() {
    let world = run_with_a_start_tag_and_another_tag_input("failure", "red");
    assert_eq!(world.issues()[0]["title"], "verify-red: Release binaries is red on v1.1.0");
}

#[test]
fn the_tag_input_of_a_green_manual_release_binaries_run_wins_over_its_start_tag() {
    let world = run_with_a_start_tag_and_another_tag_input("success", "green");
    assert_eq!(world.issues().len(), 0);
}

#[test]
fn a_release_binaries_title_with_no_version_tag_keeps_the_tag_of_the_branch() {
    let world = World::new();
    world.run(&Run { name: "Release 1.2.0", title: "Release 1.2.0", ..BINARIES_RUN });
    assert_eq!(world.issues()[0]["title"], "verify-red: Release binaries is red on v1.2.0");
    let calls = world.read("calls");
    assert!(calls.contains("release edit v1.2.0"), "{calls}");
}

#[test]
fn a_manual_release_binaries_run_with_no_tag_in_its_title_touches_no_release() {
    let world = World::new();
    world.run(&Run {
        name: "Release binaries main",
        title: "Release binaries main",
        ..MANUAL_BINARIES_RUN
    });
    let issues = world.issues();
    assert_eq!(issues.len(), 1);
    assert_eq!(
        issues[0]["title"],
        "verify-red: Release binaries is red on a workflow_dispatch run"
    );
    let text = body(&issues[0]);
    assert!(text.contains("not tagged (branch `main` at 01234567)"), "{text}");
    assert!(!world.read("calls").contains("release "), "{}", world.read("calls"));
}

#[test]
fn a_red_release_binaries_tag_run_files_one_bug_under_the_fixed_name() {
    let world = World::new();
    world.run(&BINARIES_RUN);
    let issues = world.issues();
    assert_eq!(issues.len(), 1);
    let text = body(&issues[0]);
    assert!(text.contains("Workflow: Release binaries\n"), "{text}");
    assert_eq!(issues[0]["title"], "verify-red: Release binaries is red on v1.2.0");
    let notes = world.read("notes");
    assert!(notes.contains("- CI result, Release binaries: red ("), "{notes}");
}

#[test]
fn a_green_release_binaries_tag_run_writes_the_green_line_and_files_nothing() {
    let world = World::new();
    world.run(&Run { conclusion: "success", ..BINARIES_RUN });
    assert_eq!(world.issues().len(), 0);
    let notes = world.read("notes");
    assert!(notes.contains("- CI result, Release binaries: green ("), "{notes}");
}

#[test]
fn ci_and_windows_tag_runs_keep_their_names() {
    let world = World::new();
    world.run(&Run { conclusion: "success", ..TAG_RUN });
    world.run(&Run { conclusion: "success", ..WINDOWS_RUN });
    let notes = world.read("notes");
    assert!(notes.contains("- CI result, CI: green ("), "{notes}");
    assert!(notes.contains("- CI result, Windows: green ("), "{notes}");
}

#[test]
fn a_ci_or_windows_title_that_ends_in_a_tag_names_no_release() {
    let title = "Prepare v1.1.0";
    for run in [TAG_RUN, WINDOWS_RUN] {
        let world = World::new();
        world.run(&Run { branch: "main", title, ..run.clone() });
        assert_eq!(world.read("calls"), "");

        world.run(&Run { event: "schedule", branch: "main", title, ..run.clone() });
        let issue_title = world.issues()[0]["title"].as_str().unwrap().to_string();
        assert!(issue_title.ends_with(" is red on a schedule run"), "{issue_title}");
        assert!(!world.read("calls").contains("release "), "{}", world.read("calls"));

        world.run(&Run { id: 101, title, ..run });
        let calls = world.read("calls");
        assert!(calls.contains("release edit v1.2.0"), "{calls}");
        assert!(!calls.contains("v1.1.0"), "{calls}");
    }
}

#[test]
fn a_path_with_a_ref_suffix_is_accepted() {
    for (run, path, name) in [
        (TAG_RUN, ".github/workflows/ci.yml@refs/heads/main", "CI"),
        (WINDOWS_RUN, ".github/workflows/windows.yml@refs/heads/main", "Windows"),
        (
            BINARIES_RUN,
            ".github/workflows/release-binaries.yml@refs/tags/v1.2.0",
            "Release binaries",
        ),
    ] {
        let world = World::new();
        world.run(&Run { path, ..run });
        let text = body(&world.issues()[0]).to_string();
        assert!(text.contains(&format!("Workflow: {name}\n")), "{text}");
    }
}

#[test]
fn an_unknown_or_empty_path_stops_the_script_before_any_gh_call() {
    for path in [
        "",
        "@refs/heads/main",
        "CI",
        ".github/workflows/other.yml",
        "other/.github/workflows/ci.yml",
    ] {
        let world = World::new();
        let out = world.output(&Run { path, ..TAG_RUN });
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(1), "{path}: {stderr}");
        assert!(stderr.contains("RUN_PATH"), "{path}: {stderr}");
        assert_eq!(world.read("calls"), "", "{path}");
    }
}

#[test]
fn a_green_tag_run_replaces_the_line_of_its_workflow_and_files_nothing() {
    let world = World::new();
    world.run(&TAG_RUN);
    world.run(&Run { id: 200, conclusion: "success", ..WINDOWS_RUN });
    world.write("issues.json", "[]");
    world.run(&Run { id: 101, conclusion: "success", ..TAG_RUN });
    assert_eq!(world.issues().len(), 0);
    let notes = world.read("notes");
    let lines: Vec<&str> = notes.lines().collect();
    assert_eq!(
        lines,
        [
            "the release notes",
            "- CI result, Windows: green (https://example.invalid/runs/200)",
            "- CI result, CI: green (https://example.invalid/runs/101)",
        ]
    );
}

#[test]
fn a_cancelled_tag_run_shows_as_no_result_and_files_nothing() {
    let world = World::new();
    world.run(&Run { conclusion: "cancelled", ..TAG_RUN });
    assert_eq!(world.issues().len(), 0);
    assert!(world.read("notes").contains("- CI result, CI: no result"));
}

#[test]
fn a_job_that_ran_out_of_time_in_a_cancelled_tag_run_files_one_bug() {
    let world = cancelled_world(Some(OUT_OF_TIME));
    let run = Run { conclusion: "cancelled", ..WINDOWS_RUN };
    world.run(&run);
    world.run(&run);
    let issues = world.issues();
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0]["comments"].as_array().unwrap().len(), 0);
    let text = body(&issues[0]);
    assert!(text.contains("Result: timed_out\n"), "{text}");
    assert!(text.contains("verify-windows: Run the tests"), "{text}");
    assert!(world.read("notes").contains("- CI result, Windows: red"));
    assert!(!world.read("calls").contains("check-runs/11/"), "{}", world.read("calls"));
}

#[test]
fn a_job_that_ran_out_of_time_in_a_cancelled_nightly_run_files_one_bug() {
    let world = cancelled_world(Some(OUT_OF_TIME));
    let run = Run { event: "schedule", branch: "main", conclusion: "cancelled", ..TAG_RUN };
    world.run(&run);
    world.run(&run);
    let issues = world.issues();
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0]["comments"].as_array().unwrap().len(), 0);
    assert!(body(&issues[0]).contains("Result: timed_out\n"));
    assert!(!world.read("calls").contains("release "), "{}", world.read("calls"));
}

#[test]
fn a_replaced_run_files_nothing_and_shows_as_no_result() {
    let world = cancelled_world(Some(REPLACED));
    world.run(&Run { conclusion: "cancelled", ..TAG_RUN });
    assert_eq!(world.issues().len(), 0);
    assert!(world.read("notes").contains("- CI result, CI: no result"));
    assert!(world.read("calls").contains("check-runs/22/annotations"));
}

#[test]
fn unreadable_annotations_file_nothing_and_say_so() {
    let world = cancelled_world(None);
    let stderr = world.run(&Run { conclusion: "cancelled", ..TAG_RUN });
    assert!(stderr.contains("cannot read the annotations of job 22"), "{stderr}");
    assert_eq!(world.issues().len(), 0);
    assert!(world.read("notes").contains("- CI result, CI: no result"));
}

#[test]
fn a_release_that_is_not_there_yet_is_waited_for() {
    let world = World::new();
    world.write("absent", "3");
    world.run(&Run { conclusion: "success", ..TAG_RUN });
    assert!(world.read("notes").contains("- CI result, CI: green"));
}

#[test]
fn a_release_that_never_comes_ends_the_wait_and_keeps_the_bug() {
    let world = World { wait_secs: "1", ..World::new() };
    std::fs::remove_file(world.path("notes")).unwrap();
    let stderr = world.run(&TAG_RUN);
    assert!(stderr.contains("no public release v1.2.0"), "{stderr}");
    assert_eq!(world.issues().len(), 1);
    assert!(!world.read("calls").contains("release edit"));
}

#[test]
fn the_workflow_watches_the_three_workflows_and_checks_out_only_the_default_branch() {
    let root = script().ancestors().nth(2).unwrap().to_path_buf();
    let read = |rel: &str| std::fs::read_to_string(root.join(rel)).unwrap();
    let workflow = read(".github/workflows/ci-result.yml");
    for (file, name) in
        [("ci.yml", "CI"), ("windows.yml", "Windows"), ("release-binaries.yml", "Release binaries")]
    {
        assert!(read(&format!(".github/workflows/{file}")).starts_with(&format!("name: {name}\n")));
        assert!(workflow.contains(&format!("\n      - {name}\n")), "{name}");
    }
    for needle in [
        "actions: read",
        "checks: read",
        "issues: write",
        "contents: write",
        "group: ci-result-${{ github.event.workflow_run.head_branch }}",
        "cancel-in-progress: false",
        "queue: max",
        "ref: ${{ github.event.repository.default_branch }}",
        "run: bash scripts/ci-result.sh",
    ] {
        assert!(workflow.contains(needle), "{needle}");
    }
    assert_eq!(workflow.matches("actions/checkout").count(), 1);
    assert_eq!(workflow.matches("\n        run: ").count(), 1);
    let ci = read(".github/workflows/ci.yml");
    assert!(!ci.contains("issues: write") && !ci.contains("gh issue"), "{ci}");
}
