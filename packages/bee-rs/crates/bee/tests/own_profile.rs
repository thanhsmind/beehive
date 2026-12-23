use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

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

fn slashed(path: &Path) -> String {
    path.display().to_string().replace('\\', "/")
}

fn cargo() -> String {
    slashed(Path::new(env!("CARGO")))
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().expect("a parent folder")).expect("create folders");
    std::fs::write(path, text).expect("write file");
}

fn checkout(parent: &Path, name: &str) -> PathBuf {
    let root = parent.join(name);
    let script = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(4)
        .expect("CARGO_MANIFEST_DIR is four levels below the checkout root")
        .join("scripts/own-profile.sh");
    write(&root.join("scripts/own-profile.sh"), &std::fs::read_to_string(script).expect("script"));
    write(
        &root.join("Cargo.toml"),
        "[package]\nname = \"probe\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    );
    write(
        &root.join("src/main.rs"),
        &format!(
            "fn main() {{\n    let args: Vec<String> = std::env::args().skip(1).collect();\n    \
             println!(\"program of {name} {{}}\", args.join(\"|\"));\n    \
             if args.iter().any(|a| a == \"fail\") {{\n        std::process::exit(7);\n    }}\n}}\n\n\
             #[cfg(test)]\nmod tests {{\n    #[test]\n    fn runs_in_{name}() {{}}\n}}\n"
        ),
    );
    root
}

fn own_profile(root: &Path, target: Option<&Path>, args: &[&str]) -> Command {
    let mut path = vec![Path::new(env!("CARGO")).parent().expect("cargo folder").to_path_buf()];
    path.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()));
    let mut command = Command::new(bash_program());
    command
        .arg(slashed(&root.join("scripts/own-profile.sh")))
        .args(args)
        .current_dir(root)
        .env("PATH", std::env::join_paths(path).expect("PATH"))
        .env_remove("CARGO_BUILD_TARGET")
        .env_remove("CARGO_BUILD_TARGET_DIR");
    match target {
        Some(dir) => command.env("CARGO_TARGET_DIR", dir),
        None => command.env_remove("CARGO_TARGET_DIR"),
    };
    command
}

fn run(mut command: Command) -> Output {
    command.output().expect("bash runs own-profile.sh")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn passed(output: Output) -> String {
    assert!(
        output.status.success(),
        "{}\n{}",
        stdout(&output),
        String::from_utf8_lossy(&output.stderr)
    );
    stdout(&output)
}

fn shell_path(root: &Path) -> String {
    let output = Command::new(bash_program())
        .args(["-c", "pwd -P"])
        .current_dir(root)
        .output()
        .expect("bash runs pwd");
    passed(output).trim_end_matches('\n').to_string()
}

fn profile_of(root: &Path) -> String {
    let digest = Sha256::digest(shell_path(root).as_bytes());
    let head: String = digest.iter().take(4).map(|byte| format!("{byte:02x}")).collect();
    format!("wt-{head}")
}

fn built_folder(root: &Path, target: Option<&Path>) -> PathBuf {
    let printed = passed(run(own_profile(root, target, &["--dir", "--manifest-path", "Cargo.toml"])));
    PathBuf::from(printed.trim())
}

fn same_folder(left: &Path, right: &Path) {
    assert_eq!(
        dunce::canonicalize(left).expect("left folder"),
        dunce::canonicalize(right).expect("right folder")
    );
}

#[test]
fn two_checkouts_with_one_target_folder_each_run_their_own_program_and_test() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let shared = tmp.path().join("shared-target");
    let a = checkout(tmp.path(), "a");
    let b = checkout(tmp.path(), "b");
    let cargo = cargo();

    for (root, own, other) in [(&a, "a", "b"), (&b, "b", "a"), (&a, "a", "b")] {
        let tests = passed(run(own_profile(
            root,
            Some(&shared),
            &[&cargo, "test", "--release", "--offline", "--manifest-path", "Cargo.toml"],
        )));
        assert!(tests.contains(&format!("test tests::runs_in_{own} ... ok")), "{tests}");
        assert!(!tests.contains(&format!("runs_in_{other}")), "{tests}");

        passed(run(own_profile(
            root,
            Some(&shared),
            &[&cargo, "build", "--release", "--offline"],
        )));
        let folder = built_folder(root, Some(&shared));
        let program = folder.join(format!("probe{}", std::env::consts::EXE_SUFFIX));
        let said = passed(Command::new(program).output().expect("the built program runs"));
        assert_eq!(said.trim(), format!("program of {own}"));
    }

    for root in [&a, &b] {
        let folder = built_folder(root, Some(&shared));
        same_folder(&folder, &shared.join(profile_of(root)));
        assert_eq!(
            std::fs::read_to_string(folder.join("checkout-path")).expect("checkout-path"),
            format!("{}\n", shell_path(root))
        );
    }

    assert!(!shared.join("release").exists(), "a build wrote the shared release folder");
}

#[test]
fn a_run_keeps_the_program_arguments_and_the_exit_code() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let shared = tmp.path().join("shared-target");
    let a = checkout(tmp.path(), "a");

    let output = run(own_profile(
        &a,
        Some(&shared),
        &[&cargo(), "run", "--release", "--offline", "-q", "--", "--release", "two words", "fail"],
    ));

    assert_eq!(output.status.code(), Some(7));
    assert_eq!(stdout(&output).trim(), "program of a --release|two words|fail");
}

#[test]
fn without_a_target_variable_the_build_stays_in_the_target_folder_of_the_checkout() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let a = checkout(tmp.path(), "a");

    passed(run(own_profile(&a, None, &[&cargo(), "build", "--release", "--offline"])));

    same_folder(&built_folder(&a, None), &a.join("target").join(profile_of(&a)));
}

fn fake_cargo(root: &Path) -> String {
    let path = root.join("fake-cargo");
    write(
        &path,
        "#!/usr/bin/env bash\n\
         if [ \"$1\" = metadata ]; then exit 1; fi\n\
         printf '%s\\n' \"$@\" > \"$FAKE_LOG\"\n\
         printf '%s\\n' \"${CARGO_TARGET_DIR-unset}\" >> \"$FAKE_LOG\"\n\
         exit \"$FAKE_EXIT\"\n",
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    }
    slashed(&path)
}

#[test]
fn each_verb_gets_the_profile_before_the_separator_and_keeps_the_rest() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let a = checkout(tmp.path(), "a");
    let fake = fake_cargo(&a);
    let log = a.join("fake.log");
    let profile = profile_of(&a);
    let inherits = format!("profile.{profile}.inherits=\"release\"");

    for (verb, code) in [("test", 0), ("build", 3), ("run", 101), ("clippy", 1)] {
        let mut command = own_profile(
            &a,
            None,
            &[
                &fake, verb, "--release", "--no-fail-fast", "-p", "two words", "--", "-D",
                "warnings", "--release",
            ],
        );
        command.env("FAKE_LOG", slashed(&log)).env("FAKE_EXIT", code.to_string());
        let output = run(command);

        assert_eq!(output.status.code(), Some(code), "{verb}");
        let seen = std::fs::read_to_string(&log).expect("fake cargo log");
        assert_eq!(
            seen.lines().collect::<Vec<_>>(),
            [
                verb, "--config", &inherits, "--profile", &profile, "--no-fail-fast", "-p",
                "two words", "--", "-D", "warnings", "--release", "unset",
            ]
        );
    }
}

#[test]
fn a_verb_with_no_build_profile_is_refused_before_cargo_runs() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let a = checkout(tmp.path(), "a");
    let fake = fake_cargo(&a);
    let log = a.join("fake.log");

    let mut command = own_profile(&a, None, &[&fake, "publish", "--release"]);
    command.env("FAKE_LOG", slashed(&log)).env("FAKE_EXIT", "0");
    let output = run(command);

    assert_eq!(output.status.code(), Some(2));
    assert!(!log.exists(), "cargo ran");
}
