use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

const ABLE_ON_WINDOWS: &[&str] = &[
    "K1-outward-push",
    "K1-role-guards",
    "K3-worktree-removal",
    "K5-onboard",
    "K6-gates",
    "K7-test-records",
    "K9-secrets",
];

fn case_names(core: &Path) -> Vec<String> {
    let mut names = Vec::new();
    for folder in ["cases", "exceptions"] {
        for entry in std::fs::read_dir(core.join(folder)).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_stem().unwrap().to_string_lossy().into_owned();
            let case = path.extension().is_some_and(|e| e == "py" || e == "sh");
            if case && name.split_once('-').is_some_and(|(id, _)| id.starts_with('K') && id[1..].parse::<u32>().is_ok()) {
                names.push(name);
            }
        }
    }
    names.sort();
    names
}

fn bash() -> PathBuf {
    if !cfg!(windows) {
        return PathBuf::from("bash");
    }
    let out = Command::new("git").arg("--exec-path").output().expect("git runs");
    let exec = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
    exec.ancestors().map(|dir| dir.join("bin").join("bash.exe")).find(|p| p.is_file()).expect("the bash of git")
}

fn slashed(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

#[test]
fn the_core_journeys_pass_on_the_built_program() {
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).ancestors().nth(4).unwrap().to_path_buf();
    let core = repo.join(".bee/verify/core");
    let program = Path::new(env!("CARGO_BIN_EXE_bee"));
    let out = std::env::temp_dir().join(format!("bee-core-journeys-{}", std::process::id()));
    let mut run = Command::new(bash());
    run.arg(slashed(&core.join("run-core"))).args(["--bee", &slashed(program), "--out", &slashed(&out)]);
    if cfg!(windows) {
        let left: Vec<String> =
            case_names(&core).into_iter().filter(|name| !ABLE_ON_WINDOWS.contains(&name.as_str())).collect();
        writeln!(std::io::stdout(), "core journeys not run on Windows: {}", left.join(", ")).unwrap();
        run.args(["--only", &ABLE_ON_WINDOWS.join(",")]);
    }
    let done = run.output().expect("run-core starts");
    assert!(
        done.status.success(),
        "run-core ended with {}; results in {}\n{}\n{}",
        done.status,
        out.display(),
        String::from_utf8_lossy(&done.stdout),
        String::from_utf8_lossy(&done.stderr)
    );
}
