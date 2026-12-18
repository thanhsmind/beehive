use std::path::{Path, PathBuf};

struct Copy {
    file: String,
    line: usize,
    name: String,
    members: Vec<String>,
}

fn src_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            src_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

fn phase_membership_copies(file: &str, text: &str) -> Vec<Copy> {
    let mut out = Vec::new();
    for (idx, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        let Some(rest) = trimmed.strip_prefix("const ").or_else(|| trimmed.strip_prefix("pub(crate) const ")) else { continue };
        let Some((name, tail)) = rest.split_once(':') else { continue };
        let Some((_, array)) = tail.split_once('=') else { continue };
        if !tail.contains("[&str;") || !(array.contains("\"compounding-complete\"") && array.contains("\"idle\"")) {
            continue;
        }
        let inner = array.trim().trim_start_matches('[').trim_end_matches(';').trim_end_matches(']');
        let mut members: Vec<String> = inner.split(',').map(|m| m.trim().trim_matches('"').to_string()).filter(|m| !m.is_empty()).collect();
        members.sort();
        out.push(Copy { file: file.to_string(), line: idx + 1, name: name.trim().to_string(), members });
    }
    out
}

fn drift(copies: &[Copy]) -> Vec<String> {
    let Some(first) = copies.first() else { return vec!["no copy of the terminal phase membership found".to_string()] };
    copies
        .iter()
        .filter(|c| c.members != first.members)
        .map(|c| format!("{}:{} {} is {:?} but {}:{} {} is {:?}", c.file, c.line, c.name, c.members, first.file, first.line, first.name, first.members))
        .collect()
}

#[test]
fn terminal_phase_membership_copies_agree_and_are_the_known_four() {
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    src_files(&src, &mut files);
    files.sort();
    let mut copies = Vec::new();
    for path in &files {
        let rel = path.strip_prefix(&src).unwrap().to_string_lossy().replace('\\', "/");
        copies.extend(phase_membership_copies(&rel, &std::fs::read_to_string(path).unwrap()));
    }
    let mut names: Vec<String> = copies.iter().map(|c| format!("{}:{}", c.file, c.name)).collect();
    names.sort();
    assert_eq!(
        names,
        [
            "hooks/compaction.rs:TERMINAL_PHASES",
            "hooks/prompt_context.rs:NO_WORK_PHASES",
            "hooks/session_preamble/mod.rs:NO_WORK_PHASES",
            "verbs/status_full/mod.rs:TERMINAL_LANE_PHASES",
        ],
        "a terminal phase membership copy was added or removed: add it to this list and keep it equal to the others"
    );
    let bad = drift(&copies);
    assert!(bad.is_empty(), "{bad:#?}");
}

#[test]
fn the_terminal_phase_drift_check_refuses_a_copy_that_drifted() {
    let agree = "const A: [&str; 2] = [\"idle\", \"compounding-complete\"];\nconst B: [&str; 2] = [\"compounding-complete\", \"idle\"];\n";
    let drifted = "const A: [&str; 2] = [\"idle\", \"compounding-complete\"];\nconst B: [&str; 3] = [\"idle\", \"compounding-complete\", \"grooming\"];\n";
    assert!(drift(&phase_membership_copies("x.rs", agree)).is_empty());
    let bad = drift(&phase_membership_copies("x.rs", drifted));
    assert_eq!(bad.len(), 1, "{bad:?}");
    assert!(bad[0].contains("x.rs:2"), "{bad:?}");
}
