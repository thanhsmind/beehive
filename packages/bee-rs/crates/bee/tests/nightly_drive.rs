use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const SESSION_VARS: &[&str] = &[
    "BEE_HERDING_WORKER",
    "BEE_HERDING_JOB_ID",
    "BEE_SESSION_ID",
    "CLAUDE_CODE_SESSION_ID",
    "PI_SESSION_ID",
    "ANTIGRAVITY_CONVERSATION_ID",
    "CODEX_THREAD_ID",
];

const OLD_DEPLOY_NOTICE: &str = "deploy goes live without driving the product";

fn checkout_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(4)
        .expect("CARGO_MANIFEST_DIR is four levels below the checkout root")
        .to_path_buf()
}

fn git(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .args(args)
        .current_dir(dir)
        .status()
        .expect("git runs");
    assert!(status.success(), "git {args:?} failed in {}", dir.display());
}

struct Repo {
    _dir: tempfile::TempDir,
    root: PathBuf,
}

fn git_repo() -> Repo {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dunce::canonicalize(dir.path()).expect("canonical tempdir");
    git(&root, &["init", "-q"]);
    Repo { _dir: dir, root }
}

fn write(root: &Path, rel: &str, body: &str) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, body).unwrap();
}

fn nightly_repo(controls: &[(&str, &str)]) -> Repo {
    let repo = git_repo();
    let template = std::fs::read_to_string(
        checkout_root().join("skills/bee-deploying/references/nightly-drive.sh.template"),
    )
    .expect("nightly drive template reads");
    write(&repo.root, "scripts/nightly-drive.sh", &template);
    for (name, body) in controls {
        write(&repo.root, &format!(".bee/verify/verify-app/{name}"), body);
    }
    repo
}

fn bash_program() -> PathBuf {
    if cfg!(windows) {
        let exec = Command::new("git").arg("--exec-path").output().expect("git runs");
        let exec = PathBuf::from(String::from_utf8_lossy(&exec.stdout).trim());
        if let Some(root) = exec.ancestors().nth(3) {
            let bash = root.join("bin").join("bash.exe");
            if bash.exists() {
                return bash;
            }
        }
    }
    PathBuf::from("bash")
}

fn run_nightly(repo: &Repo) -> Output {
    Command::new(bash_program())
        .arg("scripts/nightly-drive.sh")
        .current_dir(&repo.root)
        .output()
        .expect("bash runs the nightly drive script")
}

fn latest(repo: &Repo) -> String {
    std::fs::read_to_string(repo.root.join(".bee/logs/nightly-drive/latest"))
        .expect("the nightly script writes .bee/logs/nightly-drive/latest")
}

fn one_line(body: &str) -> &str {
    let line = body.strip_suffix('\n').unwrap_or(body);
    assert!(!line.is_empty() && !line.contains('\n'), "latest must hold one line, got {body:?}");
    line
}

fn describe(out: &Output) -> String {
    format!(
        "exit {:?}\nstdout: {}\nstderr: {}",
        out.status.code(),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn assert_fails(repo: &Repo, out: &Output) {
    assert_eq!(out.status.code(), Some(1), "{}", describe(out));
    let body = latest(repo);
    let line = one_line(&body);
    assert!(line.contains("FAIL"), "latest must say FAIL, got {line:?}");
    assert!(!line.contains(" ok "), "a failed run must not say ok, got {line:?}");
}

#[test]
fn passing_control_exits_zero_and_records_ok_with_its_log() {
    let repo = nightly_repo(&[(
        "control-x",
        "#!/usr/bin/env bash\necho \"drove the product with $*\"\nexit 0\n",
    )]);
    let out = run_nightly(&repo);
    assert_eq!(out.status.code(), Some(0), "{}", describe(&out));
    let body = latest(&repo);
    let line = one_line(&body);
    assert!(line.contains(" ok "), "latest must say ok, got {line:?}");
    let log_rel = line.split(" ok ").nth(1).expect("ok line names its log").trim();
    let log = std::fs::read_to_string(repo.root.join(log_rel))
        .unwrap_or_else(|e| panic!("named log {log_rel} reads: {e}"));
    assert!(
        log.contains("drove the product with drive --full"),
        "the log must hold the control output, got {log:?}"
    );
}

#[test]
fn failing_control_exits_one_and_records_fail() {
    let repo = nightly_repo(&[("control-x", "#!/usr/bin/env bash\necho broken\nexit 1\n")]);
    let out = run_nightly(&repo);
    assert_fails(&repo, &out);
}

#[test]
fn missing_control_exits_one_and_records_fail() {
    let repo = nightly_repo(&[]);
    let out = run_nightly(&repo);
    assert_fails(&repo, &out);
}

#[test]
fn two_controls_exit_one_and_record_fail() {
    let repo = nightly_repo(&[
        ("control-a", "#!/usr/bin/env bash\nexit 0\n"),
        ("control-b", "#!/usr/bin/env bash\nexit 0\n"),
    ]);
    let out = run_nightly(&repo);
    assert_fails(&repo, &out);
}

#[test]
fn onboard_says_nothing_about_a_deploy_that_drives_no_product() {
    let repo = git_repo();
    write(&repo.root, "README.md", "# nightly drive fixture\n");
    write(&repo.root, "docs/DEPLOY.md", "# Deploy\n\nPush the image and restart the service.\n");
    git(&repo.root, &["add", "."]);
    git(
        &repo.root,
        &[
            "-c",
            "user.name=Bee Tester",
            "-c",
            "user.email=tester@example.com",
            "commit",
            "-q",
            "-m",
            "initial",
        ],
    );
    let global = tempfile::tempdir().expect("isolated global config dir");
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_bee"));
    for var in SESSION_VARS {
        cmd.env_remove(var);
    }
    let out = cmd
        .env("BEEHIVE_CONFIG_DIR", global.path())
        .env("HOME", global.path())
        .env("USERPROFILE", global.path())
        .args(["onboard", "--repo-root", repo.root.to_str().unwrap(), "--apply", "--json"])
        .current_dir(checkout_root())
        .output()
        .expect("bee onboard runs");
    assert!(out.status.success(), "bee onboard failed\n{}", describe(&out));
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stdout.contains("bee-verifying"),
        "the verification offer must still reach the notices, so this check is live\nstdout: {stdout}"
    );
    assert!(!stdout.contains(OLD_DEPLOY_NOTICE), "stdout carries the old deploy notice: {stdout}");
    assert!(!stderr.contains(OLD_DEPLOY_NOTICE), "stderr carries the old deploy notice: {stderr}");
}
