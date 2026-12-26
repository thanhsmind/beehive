mod agent_context_surface;

use serde_json::Value;
use std::collections::BTreeSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const SHAPE_DENIAL: &str = "bee CLI-shape guard";

const KNOWN_SELF_CONTRADICTING_EXAMPLES: [&str; 1] =
    ["bee knowledge context --work okf-foundation --lane standard --json"];

const KNOWN_HISTORICAL_EXCEPTIONS: [&str; 26] = [
    r#"bee state waiting-on set --kind gate"#,
    r#"bee state waiting-on set --kind question"#,
    r#"bee cells rebind-session --from --to""#,
    r#"bee dispatch prepare --stage deployment"#,
    r#"node .bee/bin/bee.mjs decisions log --decision "auto-approved Gate 3 (bypass): proceed with required validation repairs" --rationale "Advisor verdict was PROCEED-WITH-CHANGES; repairs are bounded and required before implementation."' in /home/thanhsmind/projects/goglbe/beegog"#,
    r#"node .bee/bin/bee_backlog.mjs add --type kind --title x   # rejected, exit 1"#,
    r#"bee state advisor-ref record and show: find where they reach emit_unsupported_root (rg -n emit_unsupported_root packages/bee-rs/crates/bee/src/verbs/state_group) and serve those two from main_root only. Every other verb keeps its refusal. For a non-cell dispatch with no --feature, resolve the feature in this order: the session's bound lane (today, prepare.rs session_binding), then the granted worktree the command runs in (new), then main's default .bee/state.json feature (today, unchanged). Write the tests first: prepare run from a granted worktree returns the same payload as the same call from main; a non-cell dispatch from that worktree with no --feature and no bound lane carries --cwd of that worktree even when main's state.json names another feature; advisor-ref show from the worktree returns the same result as from main; another state verb still refuses there.""#,
    r#"bee dispatch prepare --runtime"#,
    r#"bee dispatch prepare --runtime command with held values filled and placeholders for the rest""#,
    r#"bee worktree enter --id, bee state handoff show --json, bee dispatch wave with the caller's real runtime and feature, bee discovery list --json, or null""#,
    r#"bee dispatch wave with the caller's real runtime and feature, bee discovery list --json, or null""#,
    r#"bee worktree enter --id"#,
    r#"bee cells finish --from-job with --proof-result and a mistakes answer caps a cell whose job result is done, with tests built from the cell verify, the leader's proof result and the worker proof text""#,
    r#"bee cells judge-record --from-text"#,
    r#"bee cells finish --from-job""#,
    r#"bee dispatch prepare runs the same checks when the role resolves to Resolved::Herding (prepare.rs:228) and refuses with the role_not_configured shape (prepare.rs:2129). Add --explain: print each check (role, claim, limits) with pass or refuse, plain and --json, and return before any claim, reservation or record write. Document herding.limits in docs/config-reference.md. Red first: unit tests for each reason, the no-limits byte-identical case, the Paseo-without-panes count, and --explain writing nothing.""#,
    r#"bee cells dissent passes --new-evidence to the sibling", "registry_payload.json declares --new-evidence on cells dissent""#,
    r#"bee backlog pbi add --brief-file"#,
    r#"bee backlog propose --brief-file"#,
    r#"bee backlog briefs --id""#,
    r#"bee backlog pbi add --brief-file with the reason and cost in the cost paragraph""#,
    r#"bee herding notify --kind progress writes progress.jsonl only, refuses a note over 120 characters, and accepts --job with no job.json""#,
    r#"bee knowledge pack --stage shaping and Lock fills the read set from it""#,
    r#"bee knowledge pack --stage planning and adds the writer consolidation cell""#,
    r#"bee knowledge pack --stage shaping"#,
    r#"bee knowledge consolidate --feature"#,
];

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(4).unwrap().to_path_buf()
}

fn bee(cwd: &Path, args: &[&str], stdin: &str) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_bee"));
    for (name, _) in std::env::vars_os() {
        let name = name.to_string_lossy().into_owned();
        if ["BEE_", "PASEO_", "CLAUDE", "CODEX_", "PI_", "HERDR_", "GIT_"].iter().any(|p| name.starts_with(p)) {
            command.env_remove(name);
        }
    }
    let mut child = command
        .args(args)
        .current_dir(cwd)
        .env("BEEHIVE_CONFIG_DIR", Path::new(env!("CARGO_TARGET_TMPDIR")).join("no-global-config"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("bee starts");
    child.stdin.take().unwrap().write_all(stdin.as_bytes()).unwrap();
    child.wait_with_output().expect("bee ends")
}

struct Guard {
    dir: tempfile::TempDir,
}

impl Guard {
    fn new() -> Guard {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join(".git")).unwrap();
        std::fs::create_dir_all(dir.path().join(".bee")).unwrap();
        std::fs::write(dir.path().join(".bee/onboarding.json"), "{}\n").unwrap();
        Guard { dir }
    }

    fn shape_denial(&self, command: &str) -> Option<String> {
        let event = serde_json::json!({
            "hook_event_name": "PreToolUse",
            "cwd": self.dir.path(),
            "tool_name": "Bash",
            "tool_input": { "command": command },
        });
        let out = bee(self.dir.path(), &["hook", "write-guard"], &event.to_string());
        let said = String::from_utf8_lossy(&out.stderr).into_owned();
        said.contains(SHAPE_DENIAL).then_some(said)
    }
}

fn markdown_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            markdown_files(&path, out);
        } else if path.extension().is_some_and(|x| x == "md") {
            out.push(path);
        }
    }
}

fn fenced_commands(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut fenced = false;
    let mut continued = String::new();
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            continued.clear();
            continue;
        }
        if !fenced {
            continue;
        }
        if let Some(head) = line.trim_end().strip_suffix('\\') {
            if !continued.is_empty() {
                continued.push(' ');
            }
            continued.push_str(head.trim_end());
            continue;
        }
        let whole = if continued.is_empty() {
            line.to_string()
        } else {
            format!("{} {}", std::mem::take(&mut continued), line.trim_start())
        };
        out.extend(invocations(&whole));
    }
    out
}

#[test]
fn no_shipped_command_spelling_is_refused_by_the_shape_guard() {
    let root = repo_root();
    let mut files = Vec::new();
    for sub in ["skills", "expertise", "docs"] {
        markdown_files(&root.join(sub), &mut files);
    }
    for top in ["AGENTS.md", "README.md", "CLAUDE.md", "LLM.md", "INSTALL.md"] {
        files.push(root.join(top));
    }
    let guard = Guard::new();
    let mut checked = 0usize;
    let mut denied = Vec::new();
    let mut known_hits = BTreeSet::new();
    for file in &files {
        let Ok(text) = std::fs::read_to_string(file) else { continue };
        for command in fenced_commands(&text) {
            checked += 1;
            let Some(reason) = guard.shape_denial(&command) else { continue };
            match KNOWN_HISTORICAL_EXCEPTIONS.iter().find(|e| **e == command.as_str()) {
                Some(known) => {
                    known_hits.insert(*known);
                }
                None => denied.push(format!("{}\n    {command}\n    {reason}", file.display())),
            }
        }
    }
    assert!(checked > 50, "only {checked} fenced bee commands found under {}", root.display());
    assert!(denied.is_empty(), "the shape guard refuses shipped commands:\n{}", denied.join("\n"));
    assert_eq!(
        known_hits.len(),
        KNOWN_HISTORICAL_EXCEPTIONS.len(),
        "a known historical line is no longer refused: remove it from the list"
    );
}

#[test]
fn no_registry_example_is_refused_by_the_shape_guard() {
    let guard = Guard::new();
    let out = bee(guard.dir.path(), &["--help", "--all", "--json"], "");
    let help: Value = serde_json::from_slice(&out.stdout).expect("help prints JSON");
    let examples: Vec<&str> = help["commands"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|entry| entry["examples"].as_array().into_iter().flatten())
        .filter_map(Value::as_str)
        .collect();
    assert!(examples.len() > 100, "only {} registry examples", examples.len());
    let mut denied = Vec::new();
    let mut known_hits = 0usize;
    for example in examples {
        let Some(reason) = guard.shape_denial(example) else { continue };
        if KNOWN_SELF_CONTRADICTING_EXAMPLES.contains(&example) {
            known_hits += 1;
        } else {
            denied.push(format!("  {example}\n    {reason}"));
        }
    }
    assert!(denied.is_empty(), "the shape guard refuses registry examples:\n{}", denied.join("\n"));
    assert_eq!(known_hits, KNOWN_SELF_CONTRADICTING_EXAMPLES.len(), "remove the fixed example from the list");
    assert!(guard.shape_denial("bee cells show --id demo-1").is_none());
    assert!(guard.shape_denial("bee cells show").is_some());
}

#[test]
fn the_committed_hook_manifests_match_the_catalog() {
    let out = bee(&repo_root(), &["dev", "render-hook-manifests", "--check"], "");
    assert!(
        out.status.success(),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn the_committed_release_manifest_names_each_shipped_file() {
    let out = bee(&repo_root(), &["dev", "release-manifest", "--check"], "");
    let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    let wrong: Vec<&str> =
        said.lines().filter(|l| l.starts_with("MISMATCH ") && !l.ends_with(": sha256 differ")).collect();
    assert!(wrong.is_empty(), "{said}");
    let unbuilt = "MISSING unhashed artifact .bee/bin/bee (";
    assert!(said.lines().all(|l| !l.starts_with("MISSING ") || l.starts_with(unbuilt)), "{said}");
    let only_unbuilt = said.contains("FAIL (1 unhashed artifact(s) missing)");
    assert!(out.status.success() || only_unbuilt || said.contains("(0 missing, 0 added,"), "{said}");
}

fn invocations(line: &str) -> Vec<String> {
    const HEADS: [&str; 3] = ["node .bee/bin/bee", ".bee/bin/bee ", "bee "];
    let mut out = Vec::new();
    for head in HEADS {
        let mut from = 0usize;
        while let Some(rel) = line[from..].find(head) {
            let start = from + rel;
            from = start + head.len();
            if start > 0 {
                let prev = line[..start].chars().next_back().unwrap();
                if prev.is_alphanumeric() || prev == '/' || prev == '-' || prev == '_' {
                    continue;
                }
            }
            let rest = &line[start..];
            let end = rest.find('`').unwrap_or(rest.len());
            let candidate = rest[..end].trim_end_matches(['.', ',', ')', ']']).trim();
            if candidate.contains("--")
                && !candidate.contains(['<', '>', '[', ']', '{', '}', '\u{2026}'])
            {
                out.push(candidate.to_string());
            }
        }
    }
    out
}

fn files_below(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            files_below(&path, out);
        } else {
            out.push(path);
        }
    }
}

fn sentences(path: &Path, text: &str) -> Vec<String> {
    let blocks: Vec<String> = if path.extension().is_some_and(|x| x == "md") {
        let marked = text.replace("\n- ", "\n\n- ").replace("\n|", "\n\n|");
        marked.split("\n\n").map(|b| b.split_whitespace().collect::<Vec<_>>().join(" ")).collect()
    } else {
        text.lines().map(str::to_string).collect()
    };
    blocks.iter().flat_map(|b| b.split(". ")).map(str::to_string).collect()
}

fn asks_an_agent_to_approve(sentence: &str) -> bool {
    let flag = "--approved-by";
    let low = sentence.to_lowercase();
    sentence.match_indices(flag).any(|(at, _)| {
        let before = &sentence[..at];
        let usage = before.matches('[').count() > before.matches(']').count();
        let literal = before.ends_with('"') && sentence[at + flag.len()..].starts_with('"');
        let after = sentence[at + flag.len()..].trim_start_matches(['`', ',', ' ']);
        let says_the_value = low.contains("name of the owner") || ["<", "the name", "carries", "takes"].iter().any(|form| after.starts_with(form));
        !usage && !literal && (says_the_value || !low.contains("owner"))
    })
}

#[test]
fn no_text_for_an_agent_asks_it_to_approve_or_to_close_every_gap() {
    let root = repo_root();
    let mut files = Vec::new();
    for sub in ["skills", "expertise", "packages/bee", "docs/handbook", ".claude/skills", ".agents/skills", ".bee/expertise", "packages/bee-rs/crates/bee/src"] {
        files_below(&root.join(sub), &mut files);
    }
    files.push(root.join("docs/config-reference.md"));
    let mut read = 0usize;
    let mut wrong = Vec::new();
    for file in &files {
        let Ok(text) = std::fs::read_to_string(file) else { continue };
        read += 1;
        for sentence in sentences(file, &text) {
            let low = sentence.to_lowercase();
            if asks_an_agent_to_approve(&sentence) || low.contains("close each open gap") || low.contains("close each gap") {
                wrong.push(format!("{}: {}", file.display(), sentence.chars().take(200).collect::<String>()));
            }
        }
    }
    assert!(read > 200, "only {read} shipped texts read");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
