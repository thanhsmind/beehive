use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

const GLOBAL_FLAGS: &[&str] = &["help", "version", "json", "all"];
const SEPARATORS: &[&str] = &["&&", "||", ";", "|", "&", ">", ">>", "2>&1", "<"];

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(4)
        .unwrap()
        .to_path_buf()
}

fn registry() -> BTreeMap<String, BTreeSet<String>> {
    let out = Command::new(env!("CARGO_BIN_EXE_bee"))
        .args(["--help", "--all", "--json"])
        .output()
        .unwrap();
    let index: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    index["commands"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            let invoke = c["invoke"].as_str().unwrap();
            let path = invoke.strip_prefix("bee ").unwrap_or(invoke).to_string();
            let flags = c["parameters"]["properties"]
                .as_object()
                .map(|p| p.keys().cloned().collect())
                .unwrap_or_default();
            (path, flags)
        })
        .collect()
}

fn markdown_files(dir: &Path, into: &mut Vec<PathBuf>) {
    let Ok(read) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = read.map(|e| e.unwrap().path()).collect();
    entries.sort();
    for entry in entries {
        if entry.is_dir() {
            markdown_files(&entry, into);
        } else if entry.extension().is_some_and(|e| e == "md") {
            into.push(entry);
        }
    }
}

fn code_spans(text: &str) -> Vec<String> {
    let mut spans = Vec::new();
    let mut fenced = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            spans.push(line.to_string());
        } else {
            for (i, part) in line.split('`').enumerate() {
                if i % 2 == 1 {
                    spans.push(part.to_string());
                }
            }
        }
    }
    spans
}

fn is_bee_token(token: &str) -> bool {
    token == "bee" || token == ".bee/bin/bee" || token.ends_with("/.bee/bin/bee")
}

fn starts_command(tokens: &[&str], at: usize) -> bool {
    let mut before = at;
    while before > 0 && (tokens[before - 1] == "$" || tokens[before - 1].ends_with("=") || is_env_assignment(tokens[before - 1])) {
        before -= 1;
    }
    before == 0 || SEPARATORS.contains(&tokens[before - 1]) || tokens[before - 1].ends_with("$(")
}

fn is_env_assignment(token: &str) -> bool {
    token.split_once('=').is_some_and(|(k, _)| {
        !k.is_empty() && k.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
    })
}

fn is_word(token: &str) -> bool {
    let mut chars = token.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn long_flag(token: &str) -> Option<&str> {
    let name = token.strip_prefix("--")?.split('=').next()?;
    let valid = !name.is_empty()
        && name.chars().next().unwrap().is_ascii_lowercase()
        && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    valid.then_some(name)
}

fn invocation_offences(span: &str, commands: &BTreeMap<String, BTreeSet<String>>) -> Vec<String> {
    let tokens: Vec<&str> = span.split_whitespace().collect();
    let mut found = Vec::new();
    for (at, token) in tokens.iter().enumerate() {
        if !is_bee_token(token) || !starts_command(&tokens, at) {
            continue;
        }
        let mut path: Vec<&str> = Vec::new();
        let mut next = at + 1;
        while next < tokens.len() && is_word(tokens[next]) && path.len() < 3 {
            path.push(tokens[next]);
            next += 1;
            let joined = path.join(" ");
            if commands.contains_key(&joined) {
                break;
            }
            if !commands.keys().any(|c| c.starts_with(&format!("{joined} "))) {
                break;
            }
        }
        if path.is_empty() {
            continue;
        }
        let joined = path.join(" ");
        let Some(flags) = commands.get(&joined) else {
            let group = commands.keys().any(|c| c.starts_with(&format!("{joined} ")));
            let placeholder_next = tokens.get(next).is_some_and(|t| !is_word(t) && !t.starts_with('-'));
            let at_end = next >= tokens.len() || SEPARATORS.contains(&tokens[next]);
            if !(group && (at_end || placeholder_next)) {
                found.push(format!("bee {joined}"));
            }
            continue;
        };
        for flag_token in &tokens[next..] {
            if SEPARATORS.contains(flag_token) {
                break;
            }
            if let Some(name) = long_flag(flag_token) {
                if !flags.contains(name) && !GLOBAL_FLAGS.contains(&name) {
                    found.push(format!("bee {joined} --{name}"));
                }
            }
        }
    }
    found
}

fn frontmatter_name(text: &str) -> Option<String> {
    let mut lines = text.lines();
    if lines.next()?.trim() != "---" {
        return None;
    }
    for line in lines {
        if line.trim() == "---" {
            return None;
        }
        if let Some(value) = line.strip_prefix("name:") {
            return Some(value.trim().trim_matches(['"', '\'']).to_string());
        }
    }
    None
}

fn frontmatter_offences(root: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut dirs: Vec<_> = std::fs::read_dir(root.join("skills"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();
    for dir in dirs {
        let dirname = dir.file_name().unwrap().to_string_lossy().to_string();
        let Ok(text) = std::fs::read_to_string(dir.join("SKILL.md")) else {
            continue;
        };
        let rel = format!("skills/{dirname}/SKILL.md");
        match frontmatter_name(&text) {
            None => found.push(format!("{rel} :: frontmatter has no name")),
            Some(name) => {
                if name != dirname {
                    found.push(format!("{rel} :: name `{name}` differs from directory `{dirname}`"));
                }
                if dirname.starts_with("bee-") && !name.starts_with("bee-") {
                    found.push(format!("{rel} :: name `{name}` does not start with bee-"));
                }
            }
        }
    }
    found
}

fn text_offences(text: &str, commands: &BTreeMap<String, BTreeSet<String>>) -> Vec<String> {
    code_spans(text)
        .iter()
        .flat_map(|span| invocation_offences(span, commands))
        .collect()
}

fn command_offences(root: &Path) -> Vec<String> {
    let commands = registry();
    let mut files = Vec::new();
    markdown_files(&root.join("skills"), &mut files);
    markdown_files(&root.join("packages/bee"), &mut files);
    let mut found = BTreeSet::new();
    for file in files {
        let rel = file.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
        let text = std::fs::read_to_string(&file).unwrap();
        for offence in text_offences(&text, &commands) {
            found.insert(format!("{rel} :: {offence}"));
        }
    }
    found.into_iter().collect()
}

fn allowlist() -> BTreeSet<String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/skill_command_refs_allow.txt");
    std::fs::read_to_string(path)
        .unwrap()
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_string)
        .collect()
}

fn allowlist_problems(current: &BTreeSet<String>, allowed: &BTreeSet<String>) -> Vec<String> {
    let mut problems = Vec::new();
    for offence in current.difference(&allowed) {
        problems.push(format!("new offender: {offence}"));
    }
    for stale in allowed.difference(&current) {
        problems.push(format!("stale allowlist entry no longer offends: {stale}"));
    }
    problems
}

#[test]
fn every_quoted_bee_command_and_skill_name_resolves() {
    let root = repo_root();
    let mut offences = command_offences(&root);
    offences.extend(frontmatter_offences(&root));
    let current: BTreeSet<String> = offences.into_iter().collect();
    let problems = allowlist_problems(&current, &allowlist());
    assert!(problems.is_empty(), "\n{}", problems.join("\n"));
}

#[test]
fn scanner_flags_unknown_verbs_flags_and_skips_placeholders() {
    let commands = registry();
    assert!(invocation_offences("bee nonesuch thing", &commands).len() == 1);
    assert!(invocation_offences("bee cells show --id x --bogus-flag", &commands).len() == 1);
    assert!(invocation_offences("bee cells show --id x --json", &commands).is_empty());
    assert!(invocation_offences("bee <verb> --flag", &commands).is_empty());
    assert!(invocation_offences("bee cells <subverb>", &commands).is_empty());
    assert!(invocation_offences(".bee/bin/bee cells frobnicate", &commands).len() == 1);
    assert!(invocation_offences("bee status && bee nonesuch", &commands).len() == 1);
    assert!(invocation_offences("a note that bee nonesuch is prose", &commands).is_empty());
    assert!(invocation_offences("$ BEE_X=1 bee nonesuch", &commands).len() == 1);
}

#[test]
fn frontmatter_name_is_read_from_the_header_only() {
    assert_eq!(frontmatter_name("---\nname: bee-x\n---\nname: no\n").as_deref(), Some("bee-x"));
    assert_eq!(frontmatter_name("---\ndescription: d\n---\nname: no\n"), None);
}

const FIXTURE: &str = "# Skill\n\nRun `bee nonesuch --id x` first.\n\n```bash\nbee cells show --id x --bogus-flag\nbee <verb> <subverb> --<flag>\nbee cells show --id <id>\nbee cells [subverb]\nbee cells <subverb> --flag\n```\n\nThen `bee cells <verb>` and `bee <verb>`.\n";

#[test]
fn fixture_fake_verb_fails() {
    let found = text_offences(FIXTURE, &registry());
    assert!(found.contains(&"bee nonesuch".to_string()), "{found:?}");
}

#[test]
fn fixture_fake_flag_on_real_verb_fails() {
    let found = text_offences(FIXTURE, &registry());
    assert!(found.contains(&"bee cells show --bogus-flag".to_string()), "{found:?}");
}

#[test]
fn fixture_placeholders_do_not_fail() {
    let found = text_offences(FIXTURE, &registry());
    let mut expected = vec!["bee cells show --bogus-flag".to_string(), "bee nonesuch".to_string()];
    expected.sort();
    let mut sorted = found.clone();
    sorted.sort();
    assert_eq!(sorted, expected);
}

#[test]
fn stale_allowlist_line_fails() {
    let current: BTreeSet<String> = ["a.md :: bee nonesuch".to_string()].into();
    let allowed: BTreeSet<String> = ["a.md :: bee nonesuch".to_string(), "b.md :: bee gone".to_string()].into();
    let problems = allowlist_problems(&current, &allowed);
    assert_eq!(problems, vec!["stale allowlist entry no longer offends: b.md :: bee gone".to_string()]);
}

#[test]
fn unlisted_offender_fails_and_matching_allowlist_passes() {
    let current: BTreeSet<String> = ["a.md :: bee nonesuch".to_string()].into();
    assert_eq!(
        allowlist_problems(&current, &BTreeSet::new()),
        vec!["new offender: a.md :: bee nonesuch".to_string()]
    );
    assert!(allowlist_problems(&current, &current).is_empty());
}
