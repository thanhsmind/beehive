// onboard::notices — the four advisory notice sources, plus the
// lib/commands_detect.mjs port they lean on.
//
// Provenance: onboard_bee.mjs commandsNotices (l. 2594), staleAdvisorNotices
// (l. 2645), trackedGitignorePaths (l. 2665), trackedPathsNotices (l. 2678)
// and repoHooksTransitionNotices (l. 3512) — plus lib/commands_detect.mjs
// detectCommands, which this script imports.

use super::plan::verify_source_root;
use super::templates::{
    COMMAND_KEYS, DESIGN_PACKS_OFFER, GITIGNORE_BLOCK_PATTERNS, NO_TEST_VERIFICATION_OFFER,
    RETIRED_VERIFY_KEY_NO_TEST_WARNING, RETIRED_VERIFY_KEY_WARNING, STALE_ADVISOR_KEY_WARNING,
    STATIC_CHECK_FIRST_OFFER, STATIC_CHECK_HOW_TO_OFFER, STATIC_CHECK_MISSING_OFFER,
    TESTED_REPO_VERIFICATION_OFFER, VERIFICATION_UPKEEP_POINTER, VERIFY_APP_SKILL_NAME,
};
use super::util::{exists, join_rel, read_dir_sorted, read_json_if_exists, read_text_if_exists, split_lines};
use crate::verbs::protocol::{gather_facts, protocol_state, render_protocol, ProtocolState, PROTOCOL_FILE};
use crate::config_layers::{build_layers, global_config_dir, CorruptPolicy, Layer};
use serde_json::{json, Value};
use std::path::Path;

// ── lib/commands_detect.mjs ────────────────────────────────────────────────

pub struct Candidate {
    pub key: &'static str,
    pub value: String,
    pub source: String,
}

fn read_manifest_json(file: &Path) -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(file).ok()?).ok()
}

/// scriptNames: keys of a `scripts` object whose value is a non-empty string
/// or a non-empty array (composer allows script arrays).
fn script_names(manifest: Option<Value>) -> Vec<String> {
    let Some(Value::Object(scripts)) =
        manifest.as_ref().filter(|m| m.is_object()).and_then(|m| m.get("scripts")).cloned()
    else {
        return Vec::new();
    };
    scripts
        .iter()
        .filter(|(_, v)| match v {
            Value::String(s) => !s.trim().is_empty(),
            Value::Array(a) => !a.is_empty(),
            _ => false,
        })
        .map(|(k, _)| k.clone())
        .collect()
}

/// makefileTargets: names declared at column 0 (never recipe bodies) —
/// `/^([A-Za-z0-9._-]+)\s*:(?!=)/`, skipping `.`-prefixed targets.
fn makefile_targets(text: &str) -> Vec<String> {
    let mut targets = Vec::new();
    for line in split_lines(text) {
        if line.starts_with('\t') || line.starts_with(' ') {
            continue;
        }
        let name_len = line
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-'))
            .unwrap_or(line.len());
        if name_len == 0 {
            continue;
        }
        let (name, rest) = line.split_at(name_len);
        let rest = rest.trim_start_matches(char::is_whitespace);
        if !rest.starts_with(':') || rest.starts_with(":=") {
            continue;
        }
        if !name.starts_with('.') {
            targets.push(name.to_string());
        }
    }
    targets
}

const MANIFEST_SKIPPED_DIRS: &[&str] = &["node_modules", "target", "vendor", "dist", "build"];
const MANIFEST_MAX_DEPTH: usize = 2;

fn find_manifests(root: &Path, matches: &dyn Fn(&str) -> bool) -> Vec<String> {
    let mut out = Vec::new();
    let mut level = vec![String::new()];
    for _ in 0..=MANIFEST_MAX_DEPTH {
        let mut found = Vec::new();
        let mut next = Vec::new();
        for dir in &level {
            for e in read_dir_sorted(&join_rel(root, dir)) {
                let rel = if dir.is_empty() { e.name.clone() } else { format!("{dir}/{}", e.name) };
                if e.is_file && matches(&e.name) {
                    found.push(rel);
                } else if e.is_dir && !e.name.starts_with('.') && !MANIFEST_SKIPPED_DIRS.contains(&e.name.as_str()) {
                    next.push(rel);
                }
            }
        }
        found.sort();
        out.extend(found);
        level = next;
    }
    out
}

fn manifest_dir(rel: &str) -> Option<&str> {
    rel.rsplit_once('/').map(|(dir, _)| dir)
}

/// detectCommands(root): at most one candidate per key. Priority when
/// sources conflict: package.json, Makefile, composer.json, then conventions.
pub fn detect_commands(root: &Path) -> Vec<Candidate> {
    let mut by_key: Vec<(&'static str, Candidate)> = Vec::new();
    let push = |c: Candidate, by_key: &mut Vec<(&'static str, Candidate)>| {
        if !by_key.iter().any(|(k, _)| *k == c.key) {
            by_key.push((c.key, c));
        }
    };

    let pkg = script_names(read_manifest_json(&root.join("package.json")));
    for key in COMMAND_KEYS {
        if pkg.iter().any(|n| n == key) {
            let value =
                if *key == "test" { "npm test".to_string() } else { format!("npm run {key}") };
            push(Candidate { key, value, source: "package.json".into() }, &mut by_key);
        }
    }
    if let Ok(text) = std::fs::read_to_string(root.join("Makefile")) {
        let targets = makefile_targets(&text);
        for key in COMMAND_KEYS {
            if targets.iter().any(|n| n == key) {
                push(
                    Candidate { key, value: format!("make {key}"), source: "Makefile".into() },
                    &mut by_key,
                );
            }
        }
    }
    let composer = script_names(read_manifest_json(&root.join("composer.json")));
    for key in COMMAND_KEYS {
        if composer.iter().any(|n| n == key) {
            push(
                Candidate { key, value: format!("composer {key}"), source: "composer.json".into() },
                &mut by_key,
            );
        }
    }

    let first = |matches: &dyn Fn(&str) -> bool| find_manifests(root, matches).into_iter().next();
    let at = |rel: &str, root_cmd: &str, nested_cmd: &str| match manifest_dir(rel) {
        Some(dir) => nested_cmd.replace("{dir}", dir).replace("{rel}", rel),
        None => root_cmd.to_string(),
    };
    let conventions: Vec<(&'static str, Option<(String, String)>)> = vec![
        ("test", first(&|n| n == "pyproject.toml").map(|rel| (at(&rel, "pytest", "pytest {dir}"), rel))),
        (
            "test",
            first(&|n| n.to_lowercase().ends_with(".csproj"))
                .map(|rel| (at(&rel, "dotnet test", "dotnet test {rel}"), rel)),
        ),
        ("test", first(&|n| n == "go.mod").map(|rel| (at(&rel, "go test ./...", "go -C {dir} test ./..."), rel))),
    ];
    for (key, hit) in conventions {
        if by_key.iter().any(|(k, _)| *k == key) {
            continue;
        }
        if let Some((value, source)) = hit {
            push(Candidate { key, value, source }, &mut by_key);
        }
    }

    // Emitted in COMMAND_KEYS order, not discovery order.
    COMMAND_KEYS
        .iter()
        .filter_map(|key| {
            by_key.iter().position(|(k, _)| k == key).map(|i| {
                let (_, c) = &by_key[i];
                Candidate { key: c.key, value: c.value.clone(), source: c.source.clone() }
            })
        })
        .collect()
}

pub struct StaticCheck {
    pub command: String,
    pub source: String,
    pub marker: String,
}

fn package_runner(root: &Path, name: &str) -> String {
    if exists(&root.join("pnpm-lock.yaml")) {
        format!("pnpm run {name}")
    } else if exists(&root.join("yarn.lock")) {
        format!("yarn {name}")
    } else if exists(&root.join("bun.lockb")) || exists(&root.join("bun.lock")) {
        format!("bun run {name}")
    } else {
        format!("npm run {name}")
    }
}

fn static_check_for(root: &Path, names: &[&str], conventions: &[(&str, &str, &str, &str)]) -> Option<StaticCheck> {
    let pkg = script_names(read_manifest_json(&root.join("package.json")));
    if let Some(name) = names.iter().find(|n| pkg.iter().any(|p| p == *n)) {
        return Some(StaticCheck {
            command: package_runner(root, name),
            source: "package.json".into(),
            marker: (*name).into(),
        });
    }
    let targets = std::fs::read_to_string(root.join("Makefile"))
        .map(|t| makefile_targets(&t))
        .unwrap_or_default();
    if let Some(name) = names.iter().find(|n| targets.iter().any(|t| t == *n)) {
        return Some(StaticCheck {
            command: format!("make {name}"),
            source: "Makefile".into(),
            marker: (*name).into(),
        });
    }
    if names.contains(&"lint") {
        let composer = script_names(read_manifest_json(&root.join("composer.json")));
        if composer.iter().any(|n| n == "lint") {
            return Some(StaticCheck {
                command: "composer lint".into(),
                source: "composer.json".into(),
                marker: "lint".into(),
            });
        }
    }
    for (file, table, command_marker, nested_command) in conventions {
        let (command, marker) = command_marker.split_once('|').unwrap_or((command_marker, ""));
        for rel in find_manifests(root, &|n| n == *file) {
            let satisfied = std::fs::read_to_string(join_rel(root, &rel))
                .map(|t| table.is_empty() || t.contains(table))
                .unwrap_or(false);
            if !satisfied {
                continue;
            }
            let command = match manifest_dir(&rel) {
                Some(dir) => nested_command.replace("{dir}", dir).replace("{rel}", &rel),
                None => command.to_string(),
            };
            return Some(StaticCheck { command, source: rel, marker: marker.into() });
        }
    }
    None
}

pub fn detect_static_checks(root: &Path) -> Vec<StaticCheck> {
    [
        static_check_for(
            root,
            &["lint"],
            &[
                (
                    "Cargo.toml",
                    "",
                    "cargo clippy -- -D warnings|clippy",
                    "cargo clippy --manifest-path {rel} -- -D warnings",
                ),
                ("pyproject.toml", "[tool.ruff", "ruff check .|ruff", "ruff check {dir}"),
                ("go.mod", "", "go vet ./...|vet", "go -C {dir} vet ./..."),
            ],
        ),
        static_check_for(
            root,
            &["typecheck", "type-check"],
            &[("pyproject.toml", "[tool.mypy", "mypy .|mypy", "mypy {dir}")],
        ),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn test_entries(commands: Option<&serde_json::Map<String, Value>>) -> Vec<String> {
    match commands.and_then(|c| c.get("test")) {
        Some(Value::String(s)) if !s.trim().is_empty() => vec![s.clone()],
        Some(Value::Array(a)) => a
            .iter()
            .filter_map(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .map(str::to_string)
            .collect(),
        _ => Vec::new(),
    }
}

fn static_check_list(checks: &[&StaticCheck]) -> String {
    checks.iter().map(|c| format!("{} — {}", c.command, c.source)).collect::<Vec<_>>().join("; ")
}

// ── notices ────────────────────────────────────────────────────────────────

/// host-packaging-gaps D2: name the two keys the one-time `add_pi_team` item
/// adds to an existing `.bee/config.json` (planned or applied — `items` is
/// whichever list this run reports).
pub fn pi_team_notices(items: &[Value]) -> Vec<String> {
    items
        .iter()
        .filter(|i| i["action"] == "add_pi_team")
        .map(|i| {
            let table = i["table"].as_str().unwrap_or("team");
            format!(
                "Pi role table: .bee/config.json gains {table}.pi (every role a herding slot on \
agent \"pi\") and herding.agents.pi = [\"pi\"] (your own Pi default model), each only if absent. \
Onboarding adds them once; delete them to opt out and they stay deleted."
            )
        })
        .collect()
}

pub fn split_team_notices(repo_root: &Path) -> Vec<String> {
    let Some(Value::Object(tracked)) = read_json_if_exists(&repo_root.join(".bee").join("config.json")) else {
        return Vec::new();
    };
    let holds = tracked.contains_key("team")
        || tracked.get("herding").and_then(Value::as_object).is_some_and(|h| {
            h.contains_key("agents") || h.contains_key("agent_command")
        });
    if !holds {
        return Vec::new();
    }
    let global_team = build_layers(repo_root, global_config_dir().as_deref(), CorruptPolicy::FailOpen)
        .into_iter()
        .any(|(layer, parsed)| layer == Layer::Global && parsed.is_some_and(|g| g.contains_key("team")));
    let mut line = String::from(
        "Team table: .bee/config.json still holds team, herding.agents or herding.agent_command. \
They can move to .bee/team.json with `bee config split-team`; the move keeps every value and the \
merged config is unchanged. Ask the project owner first, and commit .bee/config.json and \
.bee/team.json together. Onboarding never moves them.",
    );
    if global_team {
        line.push_str(
            " The global config also sets team: `bee config split-team --drop-global` moves the table \
and drops each value equal to the global one, so the project keeps only its differences.",
        );
    }
    vec![line]
}

pub fn claude_settings_notices(
    items: &[Value],
    kept: &super::hooks_wiring::ClaudeSettingsKept,
    full: bool,
) -> Vec<String> {
    if !full || !items.iter().any(|i| i["action"] == "merge_claude_settings") {
        return Vec::new();
    }
    let mut line = String::from(
        "Claude settings baseline: permission prompts are turned off for this project \
(permissions.defaultMode bypassPermissions) and the baseline tools are denied. The baseline \
is written even when bee's guard hooks are not wired, so on a --no-hooks install bee's guards \
are not the safety net behind it.",
    );
    if !kept.kept_keys.is_empty() {
        line.push_str(&format!(
            " Left at this project's own value: {}.",
            kept.kept_keys.join(", ")
        ));
    }
    if !kept.allowed_then_denied.is_empty() {
        line.push_str(&format!(
            " Your allow list still carries {}, which the baseline also denies.",
            kept.allowed_then_denied.join(", ")
        ));
    }
    line.push_str(
        " The write is add-only: no value this project already set is overwritten. Opt out with \
`bee onboard --no-claude-settings`, or for good with \
`.bee/config.json` \"claude_settings\": false.",
    );
    vec![line]
}

/// commandsNotices (l. 2594): propose-only (decision D3) — this script never
/// writes detected values to .bee/config.json.
pub fn commands_notices(repo_root: &Path, first_onboard: bool) -> Vec<String> {
    let config = read_json_if_exists(&repo_root.join(".bee").join("config.json"));
    let raw = config.as_ref().and_then(|c| c.get("commands")).filter(|c| c.is_object()).cloned();
    let commands_map = raw.as_ref().and_then(Value::as_object);
    let entries = test_entries(commands_map);
    let recorded = !entries.is_empty()
        || ["setup", "start"].iter().any(|key| {
            raw.as_ref()
                .and_then(|r| r.get(*key))
                .and_then(Value::as_str)
                .is_some_and(|v| !v.trim().is_empty())
        });
    let checks = detect_static_checks(repo_root);
    if !entries.is_empty() {
        if entries.iter().any(|e| e.trim() == "none") {
            return Vec::new();
        }
        let missing: Vec<&StaticCheck> = checks
            .iter()
            .filter(|c| !entries.iter().any(|e| e.to_lowercase().contains(&c.marker.to_lowercase())))
            .collect();
        if missing.is_empty() {
            return Vec::new();
        }
        return vec![format!(
            "{} {}",
            STATIC_CHECK_MISSING_OFFER.replace("{checks}", &static_check_list(&missing)),
            STATIC_CHECK_HOW_TO_OFFER
        )];
    }
    if recorded {
        return Vec::new();
    }
    let static_sentence = if checks.is_empty() {
        String::new()
    } else {
        let all: Vec<&StaticCheck> = checks.iter().collect();
        format!(
            " {} {}",
            STATIC_CHECK_FIRST_OFFER.replace("{checks}", &static_check_list(&all)),
            STATIC_CHECK_HOW_TO_OFFER
        )
    };
    let candidates = detect_commands(repo_root);
    if !candidates.is_empty() {
        let proposals: Vec<String> = candidates
            .iter()
            .map(|c| format!("{}: {} — {}", c.key, c.value, c.source))
            .collect();
        return vec![format!(
            "No standard commands recorded. Detected candidates: {}. Present them to the user as one pre-filled confirmation question (skippable) and write each confirmed value with `bee config set --key commands.<key> --value '<value>'` (commands.test takes a JSON list) — never write unconfirmed values (D3). They power the session CI status gate.{}",
            proposals.join("; "),
            static_sentence
        )];
    }
    let mut notices = vec![
        format!("No standard commands recorded. Ask the user for the host project's setup/start/test commands and write each confirmed value with `bee config set --key commands.<key> --value '<value>'` (commands.test takes a JSON list; skippable — never invent values). They power the session CI status gate.{static_sentence}"),
    ];
    if first_onboard {
        notices.push("Greenfield init lane (docs/09 item 6): this is the first onboard and no build was detected. Offer the init lane before any feature work — the first planning slice is one init cell whose must_haves are exactly: setup succeeds from scratch, one passing test exists, standard commands are recorded in .bee/config.json, and the repo has a clean first commit.".to_string());
    }
    notices
}

pub const KNOWLEDGE_SETUP_OFFER: &str = "This project has no knowledge bundle yet (docs/knowledge/index.md is absent). The bee-knowledge-setup skill builds one: a short, anchored record of what the code does and why, which agents read before they work. Offer it, and let the user decide whether to run it.";

pub const KNOWLEDGE_UPKEEP_POINTER: &str = "This project's knowledge bundle is due for upkeep. The bee-knowledge-upkeep skill re-reads it against the code, repairs what has drifted and reports what it cannot fix. Run bee upkeep due --kind knowledge to see why.";

pub fn knowledge_notices(repo_root: &Path) -> Vec<String> {
    if !exists(&repo_root.join("docs").join("knowledge").join("index.md")) {
        return vec![KNOWLEDGE_SETUP_OFFER.to_string()];
    }
    if crate::verbs::upkeep_group::knowledge_due_codes(repo_root).is_some() {
        return vec![KNOWLEDGE_UPKEEP_POINTER.to_string()];
    }
    Vec::new()
}

/// staleAdvisorNotices (l. 2645): warn, never error.
///
/// Also carries the `commands.verify` retirement notice (2.1.0). Same shape,
/// same never-error contract — and it is not cosmetic: a host that recorded
/// ONLY `commands.verify` used to have a merge gate and now has none, and a
/// host that declared itself no-test with `verify: "none"` no longer does.
/// Both failures are silent without this line, which is exactly the class of
/// break a warning exists for.
pub fn stale_advisor_notices(repo_root: &Path) -> Vec<String> {
    let config = read_json_if_exists(&repo_root.join(".bee").join("config.json"));
    let obj = config.as_ref().and_then(Value::as_object);
    let mut notices = Vec::new();
    if obj.is_some_and(|o| o.contains_key("advisor")) {
        notices.push(STALE_ADVISOR_KEY_WARNING.to_string());
    }
    let commands = obj.and_then(|o| o.get("commands")).and_then(Value::as_object);
    let has_test = declares_test(commands);
    // ARM ORDER, deliberate and asserted: the retired `commands.verify` key
    // is read FIRST and keeps every case it answered before. A host carrying
    // it lost its test gate and must delete the key; that instruction outranks
    // anything about verification, and stacking a second notice beside it
    // would only compete for the reader's one next action. Exactly one arm
    // fires, so no repo ever draws two of these notices.
    if commands.is_some_and(|c| c.contains_key("verify")) {
        notices.push(if has_test {
            RETIRED_VERIFY_KEY_WARNING.to_string()
        } else {
            RETIRED_VERIFY_KEY_NO_TEST_WARNING.to_string()
        });
    } else if exists(&verify_app_skill_file(repo_root)) {
        // Has the skill already: point at its upkeep, never re-offer it
        // (verification-in-the-flow D3).
        notices.push(VERIFICATION_UPKEEP_POINTER.to_string());
    } else {
        // Has no verification skill: offer to build one. The wording splits
        // on the test command, but the ARM never does - a test command asks
        // whether the code stayed correct, which is a different question from
        // whether the product works, so a tested repo needs this offer too.
        notices.push(if has_test {
            TESTED_REPO_VERIFICATION_OFFER.to_string()
        } else {
            NO_TEST_VERIFICATION_OFFER.to_string()
        });
    }
    if design_offer_due(repo_root) {
        notices.push(DESIGN_PACKS_OFFER.to_string());
    }
    notices
}

pub fn workspace_protocol_notice(repo_root: &Path) -> (Value, Option<String>) {
    let report = protocol_state(repo_root);
    let unedited = report.state == ProtocolState::Valid
        && std::fs::read(repo_root.join(PROTOCOL_FILE))
            .map(|bytes| bytes == render_protocol(&gather_facts(repo_root)).into_bytes())
            .unwrap_or(false);
    let action_needed = report.state != ProtocolState::Valid || unedited;
    let what = match report.state {
        ProtocolState::Missing => "missing".to_string(),
        ProtocolState::Unreadable => "unreadable".to_string(),
        ProtocolState::Invalid => format!("invalid ({})", report.issues.join("; ")),
        ProtocolState::Valid => "still bee's unedited render".to_string(),
    };
    let notice = action_needed.then(|| {
        format!(
            "workspace protocol: {PROTOCOL_FILE} is {what} — finish it now with the Workspace protocol procedure in bee-hive references/onboarding.md"
        )
    });
    let value = json!({
        "state": report.state.as_str(),
        "unedited": unedited,
        "issues": report.issues,
        "action_needed": action_needed,
    });
    (value, notice)
}

pub fn design_offer_due(repo_root: &Path) -> bool {
    let config = read_json_if_exists(&repo_root.join(".bee").join("config.json"));
    let picked = config
        .as_ref()
        .and_then(Value::as_object)
        .and_then(|o| o.get("design"))
        .and_then(|d| d.get("packs"))
        .is_some();
    !picked && has_ui_file(repo_root)
}

const UI_FILE_EXTENSIONS: &[&str] = &["html", "css", "scss", "jsx", "tsx", "vue", "svelte"];
const UI_SCAN_SKIPPED_DIRS: &[&str] = &["node_modules", "target", "dist"];
const UI_SCAN_MAX_DEPTH: usize = 6;
const UI_SCAN_MAX_ENTRIES: usize = 10_000;

fn has_ui_file(repo_root: &Path) -> bool {
    let mut queue = std::collections::VecDeque::from([(repo_root.to_path_buf(), 0usize)]);
    let mut seen = 0usize;
    while let Some((dir, depth)) = queue.pop_front() {
        for entry in read_dir_sorted(&dir) {
            seen += 1;
            if seen > UI_SCAN_MAX_ENTRIES {
                return false;
            }
            if entry.is_dir {
                let skipped = entry.name.starts_with('.') || UI_SCAN_SKIPPED_DIRS.contains(&entry.name.as_str());
                if depth < UI_SCAN_MAX_DEPTH && !skipped {
                    queue.push_back((dir.join(&entry.name), depth + 1));
                }
            } else if entry.is_file
                && Path::new(&entry.name)
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| UI_FILE_EXTENSIONS.contains(&e))
            {
                return true;
            }
        }
    }
    false
}

/// The ONE path that answers "does this repo have a verification skill": its
/// SOURCE file (verification-in-the-flow D8), never a rendered runtime copy.
/// A fresh clone has the source before it has ever run `--apply`, so reading a
/// rendered home would branch on clone state instead of on what the repo has.
fn verify_app_skill_file(repo_root: &Path) -> std::path::PathBuf {
    verify_source_root(repo_root).join(VERIFY_APP_SKILL_NAME).join("SKILL.md")
}

/// The ONE definition of "this repo declares a test command": a non-empty
/// string, or an array (the multi-command list shape). The retired-verify
/// warnings and the verification offer read it through this function so the
/// two can never disagree about what "declared" means.
fn declares_test(commands: Option<&serde_json::Map<String, Value>>) -> bool {
    commands
        .and_then(|c| c.get("test"))
        .is_some_and(|v| v.as_str().is_some_and(|s| !s.trim().is_empty()) || v.is_array())
}

/// trackedGitignorePaths (l. 2665): `git ls-files -z -- <patterns>` with an
/// argv array (never a shell string). Degrades to silence on any failure.
fn tracked_gitignore_paths(repo_root: &Path) -> Vec<String> {
    use std::process::{Command, Stdio};
    let out = Command::new("git")
        .arg("ls-files")
        .arg("-z")
        .arg("--")
        .args(GITIGNORE_BLOCK_PATTERNS)
        .current_dir(repo_root)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output();
    let Ok(out) = out else { return Vec::new() };
    if !out.status.success() {
        return Vec::new();
    }
    String::from_utf8_lossy(&out.stdout)
        .split('\0')
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

/// trackedPathsNotices (l. 2678).
pub fn tracked_paths_notices(repo_root: &Path) -> Vec<String> {
    let tracked = tracked_gitignore_paths(repo_root);
    if tracked.is_empty() {
        return Vec::new();
    }
    vec![format!(
        "{} managed path(s) are still git-tracked; the ignore block cannot silence them — run: git rm -r --cached {}",
        tracked.len(),
        tracked.join(" ")
    )]
}

/// hasRepoHooksRecorded (l. 3460): the sticky --repo-hooks opt-in.
pub fn has_repo_hooks_recorded(repo_root: &Path) -> bool {
    let text = read_text_if_exists(&repo_root.join(".bee").join("onboarding.json"));
    let Ok(parsed) = serde_json::from_str::<Value>(&text) else { return false };
    parsed
        .get("managed")
        .and_then(|m| m.get("repo_hooks"))
        .and_then(Value::as_object)
        .is_some_and(|o| !o.is_empty())
}

/// repoHooksTransitionNotices (l. 3512).
pub fn repo_hooks_transition_notices(
    repo_root: &Path,
    plugin_source: bool,
    codex_hybrid: bool,
) -> Vec<String> {
    if !plugin_source || !has_repo_hooks_recorded(repo_root) {
        return Vec::new();
    }
    if codex_hybrid {
        return vec!["This repo previously opted into --repo-hooks (full repo-local Claude + Codex hook wiring). Onboarding as --plugin-source retires the repo-local Claude entries in .claude/settings.json (Claude's own plugin hooks take over) and keeps Codex mechanically enforced through the codex-hybrid .codex/hooks.json projection instead — no action needed.".to_string()];
    }
    vec!["This repo previously opted into --repo-hooks (full repo-local Claude + Codex hook wiring). Onboarding as --plugin-source with --runtime claude retires ALL repo-local hook entries, including Codex's — pass --runtime codex or --runtime both to keep Codex mechanically enforced via the codex-hybrid path, or use --distribution repo-copy to keep the full repo-local install as-is.".to_string()]
}

/// composeAgentsHeader (l. 2213): mechanically provable parts only.
pub fn compose_agents_header(repo_root: &Path) -> String {
    let mut lines: Vec<String> = vec![
        format!("# {}", super::util::basename(repo_root)),
        String::new(),
        "<!-- [unknown] one-line project description - replace me -->".to_string(),
    ];
    let pointers: Vec<&str> = super::templates::HEADER_POINTER_CANDIDATES
        .iter()
        .copied()
        .filter(|rel| exists(&super::util::join_rel(repo_root, rel)))
        .collect();
    if !pointers.is_empty() {
        lines.push(String::new());
        for rel in pointers {
            lines.push(format!("- {rel}"));
        }
    }
    lines.push(String::new());
    format!("{}\n", lines.join("\n"))
}

/// hasProseOutsideBlock (l. 2200): the mechanical stand-in for "does this
/// answer what this project is?". Whitespace-only and comment-only lines
/// never count as prose; an UNCLOSED comment stays in place and counts.
pub fn has_prose_outside_block(text: &str) -> bool {
    let start = text.find(super::templates::MARKER_START);
    let end = text.find(super::templates::MARKER_END);
    let outside = match (start, end) {
        (Some(s), Some(e)) if e >= s => {
            format!("{}{}", &text[..s], &text[e + super::templates::MARKER_END.len()..])
        }
        _ => text.to_string(),
    };
    // `outside.replace(/<!--[\s\S]*?-->/g, "")` — non-greedy, multi-line.
    let mut stripped = String::new();
    let mut rest = outside.as_str();
    loop {
        match rest.find("<!--") {
            Some(open) => match rest[open..].find("-->") {
                Some(close_rel) => {
                    stripped.push_str(&rest[..open]);
                    rest = &rest[open + close_rel + 3..];
                }
                None => {
                    stripped.push_str(rest);
                    break;
                }
            },
            None => {
                stripped.push_str(rest);
                break;
            }
        }
    }
    stripped.split('\n').any(|line| !line.trim().is_empty())
}
