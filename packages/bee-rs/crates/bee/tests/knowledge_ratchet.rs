use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;

const UNRATCHETED: &[&str] = &["stale_anchor"];

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).ancestors().nth(4).unwrap().to_path_buf()
}

fn run_json(args: &[&str]) -> serde_json::Value {
    let out = Command::new(env!("CARGO_BIN_EXE_bee"))
        .args(args)
        .arg("--json")
        .current_dir(repo_root())
        .output()
        .unwrap();
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "bee {} --json did not print JSON ({e}): {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr)
        )
    })
}

fn current_counts() -> BTreeMap<String, u64> {
    let report = run_json(&["knowledge", "check"]);
    let mut counts = BTreeMap::new();
    for section in ["okf", "profile"] {
        for level in ["errors", "warnings"] {
            let Some(findings) = report[section][level].as_array() else { continue };
            for finding in findings {
                let code = finding["code"].as_str().unwrap_or("unknown").to_string();
                if UNRATCHETED.contains(&code.as_str()) {
                    continue;
                }
                *counts.entry(code).or_insert(0) += 1;
            }
        }
    }
    counts
}

fn baseline() -> BTreeMap<String, u64> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/knowledge_ratchet.json");
    let text = std::fs::read_to_string(&path).unwrap();
    serde_json::from_str(&text).unwrap()
}

#[test]
fn knowledge_check_findings_never_exceed_the_baseline() {
    let now = current_counts();
    let base = baseline();
    let mut problems = Vec::new();
    for kind in now.keys().chain(base.keys()) {
        let have = now.get(kind).copied().unwrap_or(0);
        let allowed = base.get(kind).copied().unwrap_or(0);
        if have > allowed {
            problems.push(format!(
                "{kind}: {have} findings, baseline {allowed} — fix the new `{kind}` findings \
                 (run `bee knowledge check` and filter on {kind}); never raise the baseline by hand"
            ));
        } else if have < allowed {
            problems.push(format!(
                "{kind}: {have} findings, baseline {allowed} — the ratchet only tightens: lower \
                 \"{kind}\" to {have} in packages/bee-rs/crates/bee/tests/fixtures/knowledge_ratchet.json"
            ));
        }
    }
    problems.sort();
    problems.dedup();
    assert!(problems.is_empty(), "knowledge check ratchet:\n{}", problems.join("\n"));
}

#[test]
fn knowledge_index_has_no_stale_generated_file() {
    let report = run_json(&["knowledge", "index", "--check"]);
    let stale = report["stale"].as_array().cloned().unwrap_or_default();
    assert!(
        stale.is_empty() && report["drift"] == false,
        "stale generated knowledge index: {stale:?} — run `bee knowledge index` and commit the result"
    );
}
