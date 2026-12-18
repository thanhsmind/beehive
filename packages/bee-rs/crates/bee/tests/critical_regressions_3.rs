use std::path::PathBuf;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).ancestors().nth(4).unwrap().to_path_buf()
}

fn suite_run_lines(workflow: &str) -> Vec<String> {
    let text = std::fs::read_to_string(repo_root().join(".github").join("workflows").join(workflow))
        .unwrap_or_else(|e| panic!("cannot read {workflow}: {e}"));
    text.lines()
        .map(str::trim)
        .filter(|l| !l.starts_with('#') && l.contains("cargo test"))
        .map(str::to_string)
        .collect()
}

#[test]
fn every_ci_lane_runs_the_suite_with_no_fail_fast() {
    for workflow in ["ci.yml", "windows.yml"] {
        let lines = suite_run_lines(workflow);
        assert!(!lines.is_empty(), "{workflow} no longer runs cargo test, so this check read nothing");
        for line in &lines {
            assert!(
                line.contains("--no-fail-fast"),
                "{workflow} runs the suite without --no-fail-fast, so the first failing target hides every red behind it: {line}"
            );
        }
    }
}
