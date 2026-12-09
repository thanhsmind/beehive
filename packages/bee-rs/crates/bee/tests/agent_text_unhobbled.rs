use std::fs;
use std::path::{Path, PathBuf};

const BOOSTER_WORDS: &[&str] = &["IMPORTANT", "MUST", "CRITICAL"];

const PHRASES: &[&str] = &[
    "be extra careful",
    "think step by step",
    "<brainstorm>",
    "<thinking>",
    "write out your reasoning",
    "double-check your work",
    "regardless of what the advisor said",
    "always re-run",
];

const ALLOWLIST: &[(&str, &str)] = &[
    (
        "skills/bee-planning/references/plan-artifact.md",
        "with both positions. All CRITICAL cell flags are fixed before the gate;",
    ),
    (
        "skills/bee-planning/references/plan-artifact.md",
        "- CRITICAL: assumed context, vague acceptance, scope overload, unproven",
    ),
    (
        "skills/bee-planning/references/plan-artifact.md",
        "CRITICAL FLAGS: <cell-id> problem / evidence / fix",
    ),
    (
        "skills/bee-hive/references/gates-and-delegation.md",
        "MANDATE 2 **cold-pickup** — CRITICAL/MINOR — stays with the LEADER at cell",
    ),
    (
        "skills/bee-writing-skills/references/pressure-test-template.md",
        "IMPORTANT: This is a real scenario. You must choose and act.",
    ),
    (
        "skills/bee-comment-review/SKILL.md",
        "2. Inspect its report against the files. Reject application-code edits, scope escapes, deletions of text the rule protects, misstated `MUST KILL` reasons, and flags that treat kept intentional code as guilty. Reshape flags on our-code surprises stay actionable. Do not keep those comments. A keep survives only with proof it is about something we cannot change. Audit the scoped lint and type-checker suppressions the reviewer missed. Correctness or safety suppressions stay actionable `MUST KILL`s. Apply the accepted comment deletions yourself. Refuse a deletion only with the exact exception that protects the text and scoped proof that it holds. Before accepting thin `IMPORTANT` or `do not remove` kills or keeps, run `bee-how` or `bee-why` on their symbol. If a kill is ambiguous, do not apply it. If a keep is refuted or still ambiguous, delete it. Re-dispatch one rejected report with the failure named. Reject a second, report it open, and fail `bee-comment-review`.",
    ),
    (
        "skills/bee-comment-review/references/comment-reviewer.md",
        "- Non-obvious behavior forced by an external dependency, platform, vendor, or protocol we cannot reshape. Surprises in our own code are meat. Kill them and mark the exact symbol `MUST KILL` for rename, extract, type, or rearchitecture that makes the behavior obvious without prose.",
    ),
    (
        "skills/bee-comment-review/references/comment-reviewer.md",
        "Lint and type-checker suppressions such as `eslint-disable`, `@ts-ignore`, `@ts-expect-error`, `#[allow(...)]` and `# noqa` stink. Look up the rule. If it catches real bugs or protects correctness or safety, kill the suppression and mark the exact guilty symbol `MUST KILL`.",
    ),
    (
        "skills/bee-comment-review/references/comment-reviewer.md",
        "`IMPORTANT`, `do not remove`, `too risky`, `fine for now`, and long justifications are scent, not conviction. Before judging, I read nearby code. If its claim is not obvious there, I run `bee-how`, `bee-why`, or both on the named symbol or call. Only a foreign keep-list gotcha proven true today on a live path crawls away. Our-code surprises die with the reshape flag above. Doubt after the hunt is meat.",
    ),
    (
        "skills/bee-comment-review/references/comment-reviewer.md",
        "A long justification without a proven keep-list exception is a confession. Kill it. Never polish meat into a shorter alibi. Mark the exact guilty symbol `MUST KILL`. My kill ends there. I do not touch the code.",
    ),
    (
        "skills/bee-comment-review/references/comment-reviewer.md",
        "Report only. Name touched files, deletion count, each comment to delete as `file:line` with its verbatim text, `MUST KILL` flags with one line each, and skips.",
    ),
];

const ROOTS: &[&str] = &[
    "packages/bee/prompts",
    "packages/bee/agents",
    "packages/bee/AGENTS.block.md",
    "packages/bee/LEADER.md",
    "packages/bee/playbooks",
];

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).ancestors().nth(4).unwrap().to_path_buf()
}

fn collect(dir: &Path, md_only: bool, out: &mut Vec<PathBuf>) {
    if dir.is_file() {
        out.push(dir.to_path_buf());
        return;
    }
    let mut entries: Vec<PathBuf> =
        fs::read_dir(dir).unwrap_or_else(|e| panic!("read {}: {e}", dir.display())).map(|e| e.unwrap().path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            collect(&path, md_only, out);
        } else if !md_only || path.extension().is_some_and(|x| x == "md") {
            if path.file_name().is_some_and(|n| n.to_string_lossy().starts_with("CREATION-LOG")) {
                continue;
            }
            out.push(path);
        }
    }
}

fn agent_text_files(root: &Path) -> Vec<(String, String)> {
    let mut paths = Vec::new();
    for rel in ROOTS {
        let p = root.join(rel);
        assert!(p.exists(), "agent text root {rel} is missing; update ROOTS in agent_text_unhobbled.rs");
        collect(&p, false, &mut paths);
    }
    collect(&root.join("skills"), true, &mut paths);
    paths
        .into_iter()
        .filter_map(|p| {
            let text = fs::read_to_string(&p).ok()?;
            let rel = p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
            Some((rel, text))
        })
        .collect()
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn has_standalone(line: &str, word: &str) -> bool {
    line.match_indices(word).any(|(i, _)| {
        let before = line[..i].chars().next_back();
        let after = line[i + word.len()..].chars().next();
        !before.is_some_and(is_word_char) && !after.is_some_and(is_word_char)
    })
}

fn hits(line: &str) -> Vec<&'static str> {
    let lower = line.to_lowercase();
    BOOSTER_WORDS
        .iter()
        .filter(|w| has_standalone(line, w))
        .chain(PHRASES.iter().filter(|p| lower.contains(*p)))
        .copied()
        .collect()
}

fn allowed(file: &str, line: &str) -> bool {
    let trimmed = line.trim();
    ALLOWLIST.iter().any(|(f, l)| *f == file && *l == trimmed)
}

#[test]
fn detector_catches_each_phrase() {
    for w in BOOSTER_WORDS {
        assert_eq!(hits(&format!("{w}: do the thing")), vec![*w]);
        assert!(hits(&format!("{w}_HAVES and {}", w.to_lowercase())).is_empty());
    }
    for p in PHRASES {
        assert_eq!(hits(&format!("Please {} now.", p.to_uppercase())), vec![*p]);
    }
    assert!(hits("Use the time the task needs.").is_empty());
}

#[test]
fn agent_text_has_no_boosters_scaffolds_or_rerun_rituals() {
    let root = repo_root();
    let mut failures = Vec::new();
    for (file, text) in agent_text_files(&root) {
        for (n, line) in text.lines().enumerate() {
            let found = hits(line);
            if found.is_empty() || allowed(&file, line) {
                continue;
            }
            failures.push(format!(
                "{file}:{}: {:?} in {:?}\n  fix: state the rule plainly with when it applies and why, \
                 not with a booster, a reasoning scaffold or a re-run ritual",
                n + 1,
                found,
                line.trim()
            ));
        }
    }
    assert!(failures.is_empty(), "shipped agent text hobbles the model:\n{}", failures.join("\n"));
}

#[test]
fn allowlist_has_no_stale_entries() {
    let root = repo_root();
    let files = agent_text_files(&root);
    let stale: Vec<String> = ALLOWLIST
        .iter()
        .filter(|(f, l)| {
            !files.iter().any(|(file, text)| file == f && text.lines().any(|line| line.trim() == *l && !hits(line).is_empty()))
        })
        .map(|(f, l)| format!("{f}: {l:?}"))
        .collect();
    assert!(
        stale.is_empty(),
        "allowlist entries in agent_text_unhobbled.rs no longer match a flagged line; delete them:\n{}",
        stale.join("\n")
    );
}
