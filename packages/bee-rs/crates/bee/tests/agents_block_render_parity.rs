// The AGENTS.md render fence.
//
// `AGENTS.md` is the file agents actually load; the bee-owned part of it is
// RENDERED from `packages/bee/AGENTS.block.md` by `bee dev regen`. Nothing
// caught an edit to the source that was never regenerated. `rule_index_parity`
// compares the two surfaces' rule-marker SETS, so a body edit that leaves the
// markers alone passes it, and CI has no regen-then-diff step. A doctrine line
// added to the block and never rendered is a rule no agent ever reads.
//
// What is pinned: the bytes between `<!-- BEE:START -->` and `<!-- BEE:END -->`
// in `AGENTS.md` equal what `render_agents_block`
// (`packages/bee-rs/crates/bee/src/onboard/merge.rs`) produces from
// `packages/bee/AGENTS.block.md` — marker line, body with trailing whitespace
// trimmed, marker line, trailing newline. That is the same equality
// `onboard::plan` tests to decide `update_agents_block`.
//
// The PowerShell tail follows the REPOSITORY, never the machine. When the
// resolved host shell is PowerShell, `render_agents_block` appends
// `packages/bee/AGENTS.windows.md` INSIDE the same block. The fence reads only
// the repo half of that resolution — `host_shell` in `.bee/config.json`
// (decision f05e6583: the repository decides before the machine does): declared
// `"powershell"` pins the render WITH the tail; declared `"posix"`, absent, or
// unrecognised pins the posix render. `cfg!(windows)` is deliberately not
// consulted, so the pinned bytes are the same on a Windows workstation and on
// Linux CI. A repo whose maintainers regen on PowerShell declares `powershell`;
// leaving the key absent and regenerating on Windows turns this red —
// correctly: the committed doctrine would then depend on who last ran regen.
//
// Two marker details, taken from `merge.rs` rather than assumed. The AGENTS
// markers are matched by plain `find` — FIRST occurrence, not whole-line
// anchored. Only the gitignore pair is line-anchored, and only there does a
// `# BEE:START custom notes` decoy matter. This fence copies the loose form on
// purpose, so it sees the same block onboarding would splice.
//
// Shape, deliberately: pure filesystem, std only, NOTHING imported from the bee
// crate — the model is `rule_index_parity.rs` beside it. A fence that imported
// the renderer would agree with a broken renderer.

use std::path::PathBuf;

/// The generated file, and the source it is rendered from.
const AGENTS_MD: &str = "AGENTS.md";
const AGENTS_BLOCK: &str = "packages/bee/AGENTS.block.md";
/// The PowerShell tail, appended inside the block only when `host_shell` is
/// declared `"powershell"` (`onboard::merge::host_shell_is_powershell`).
const AGENTS_WINDOWS: &str = "packages/bee/AGENTS.windows.md";
const BEE_CONFIG: &str = ".bee/config.json";

/// `onboard::templates::MARKER_START` / `MARKER_END`.
const MARKER_START: &str = "<!-- BEE:START -->";
const MARKER_END: &str = "<!-- BEE:END -->";

const REGEN: &str = ".bee/bin/bee dev regen";

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).ancestors().nth(4).unwrap().to_path_buf()
}

fn read(rel: &str) -> String {
    let path = repo_root().join(rel);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read {rel}: {e}"))
}

/// `extract_agents_block`, re-derived from text: first `MARKER_START`, first
/// `MARKER_END`, both markers included, one trailing newline.
fn extract_block(text: &str) -> Option<String> {
    let start = text.find(MARKER_START)?;
    let end = text.find(MARKER_END)?;
    if end < start {
        return None;
    }
    Some(format!("{}\n", &text[start..end + MARKER_END.len()]))
}

/// `render_agents_block(block, tail)` — body, then the tail after one blank
/// line when it is `Some` and non-blank, both with trailing whitespace trimmed.
fn render_block(body: &str, tail: Option<&str>) -> String {
    let extra = match tail.map(str::trim_end).unwrap_or_default() {
        s if s.trim().is_empty() => String::new(),
        s => format!("\n\n{s}"),
    };
    format!("{MARKER_START}\n{}{extra}\n{MARKER_END}\n", body.trim_end())
}

/// The repo half of `host_shell_is_powershell`: `"host_shell": "powershell"`
/// declared in `.bee/config.json`. No JSON crate — a std-only fence must not
/// agree with a broken parser either — so this is a plain key/value scan of a
/// flat, hand-written config: a top-level key on its own line is what it reads.
fn repo_declares_powershell() -> bool {
    let Ok(text) = std::fs::read_to_string(repo_root().join(BEE_CONFIG)) else {
        return false;
    };
    text.lines().any(|line| {
        let Some((key, value)) = line.trim().trim_end_matches(',').split_once(':') else {
            return false;
        };
        key.trim() == "\"host_shell\"" && value.trim() == "\"powershell\""
    })
}

/// Line number and both texts' lines at the first place they differ. Lines are
/// clipped so a wrapped paragraph does not bury the message.
fn first_difference(actual: &str, expected: &str) -> String {
    fn clip(line: &str) -> String {
        match line.char_indices().nth(90) {
            Some((i, _)) => format!("{}…", &line[..i]),
            None => line.to_string(),
        }
    }
    let mut a = actual.lines();
    let mut e = expected.lines();
    let mut n = 0usize;
    loop {
        n += 1;
        match (a.next(), e.next()) {
            (None, None) => return "the texts differ only in trailing bytes".to_string(),
            (x, y) if x == y => continue,
            (x, y) => {
                return format!(
                    "first difference at block line {n}:\n    {AGENTS_MD}:    {}\n    \
                     {AGENTS_BLOCK}: {}",
                    x.map(clip).unwrap_or_else(|| "<end of block>".into()),
                    y.map(clip).unwrap_or_else(|| "<end of block>".into()),
                );
            }
        }
    }
}

#[test]
fn agents_md_block_is_the_rendered_source_byte_for_byte() {
    let rendered_file = read(AGENTS_MD);
    let source = read(AGENTS_BLOCK);

    assert!(
        !source.trim().is_empty(),
        "{AGENTS_BLOCK} is empty, so this fence would be comparing nothing — the exact silence \
         it exists to break"
    );

    let actual = extract_block(&rendered_file).unwrap_or_else(|| {
        panic!(
            "{AGENTS_MD} carries no {MARKER_START} … {MARKER_END} block (or the end marker \
             precedes the start).\n\nThat block is where every agent reads bee's doctrine; \
             without it the rendered file and its source cannot be compared at all. FIX: run \
             `{REGEN}`."
        )
    });
    let tail = repo_declares_powershell().then(|| read(AGENTS_WINDOWS));
    let expected = render_block(&source, tail.as_deref());

    assert!(
        actual == expected,
        "the bee block in {AGENTS_MD} is not the render of {AGENTS_BLOCK}.\n\n{}\n\n{AGENTS_MD} \
         is GENERATED: {AGENTS_BLOCK} is the only place to edit, and the rendered copy must be \
         regenerated after every edit to it. FIX: run `{REGEN}` and commit the resulting \
         {AGENTS_MD}; never hand-edit the block inside {AGENTS_MD}.\n\n(The `{AGENTS_WINDOWS}` tail is expected \
         only when {BEE_CONFIG} declares \"host_shell\": \"powershell\" — a regen on a \
         PowerShell host without that key, or on a posix host with it, is the usual \
         difference.)",
        first_difference(&actual, &expected),
    );
}

#[cfg(unix)]
mod verify_copies {
    use serde_json::Value;
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::time::Duration;

    const SKILL: &str = ".bee/verify/verify-app/SKILL.md";
    const INDEX: &str = ".bee/verify/verify-app/features/README.md";
    const COPY: &str = ".claude/skills/verify-app/SKILL.md";

    struct Project {
        _tmp: tempfile::TempDir,
        root: PathBuf,
    }

    impl Project {
        fn new() -> Project {
            let tmp = tempfile::tempdir().unwrap();
            let root = tmp.path().canonicalize().unwrap().join("repo");
            let project = Project { _tmp: tmp, root };
            project.write(".bee/config.json", "{}");
            project.write(".gitignore", ".bee/*\n!.bee/config.json\n!.bee/onboarding.json\n!.bee/verify/\n");
            project.git(&["init", "-q", "-b", "main"]);
            project.git(&["config", "user.email", "t@example.com"]);
            project.git(&["config", "user.name", "t"]);
            project
        }

        fn git(&self, args: &[&str]) {
            let out = Command::new("git").args(args).current_dir(&self.root).output().unwrap();
            assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
        }

        fn write(&self, path: &str, text: &str) {
            let full = self.root.join(path);
            std::fs::create_dir_all(full.parent().unwrap()).unwrap();
            std::fs::write(full, text).unwrap();
        }

        fn read(&self, path: &str) -> String {
            std::fs::read_to_string(self.root.join(path)).unwrap()
        }

        fn commit(&self) {
            self.git(&["add", "-A"]);
            self.git(&["commit", "-q", "--allow-empty", "-m", "step"]);
        }

        fn bytes(&self) -> BTreeMap<PathBuf, Vec<u8>> {
            let mut out = BTreeMap::new();
            collect(&self.root, &mut out);
            out
        }
    }

    fn collect(dir: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if entry.file_name() == ".git" || path.ends_with(".bee/logs") {
                continue;
            }
            if path.is_dir() {
                out.insert(path.clone(), Vec::new());
                collect(&path, out);
            } else {
                out.insert(path.clone(), std::fs::read(&path).unwrap());
            }
        }
    }

    fn onboard(project: &Project, args: &[&str]) -> Value {
        let home = project.root.parent().unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_bee"))
            .args(["onboard", "--json", "--repo-root"])
            .arg(&project.root)
            .args(args)
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .env("HOME", home)
            .env("BEEHIVE_CONFIG_DIR", home.join("config"))
            .env_remove("BEE_JS_ENTRY")
            .output()
            .unwrap();
        let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        assert!(out.status.success(), "{said}");
        serde_json::from_slice(&out.stdout).unwrap_or_else(|_| panic!("{said}"))
    }

    fn settles(project: &Project) {
        let before = project.bytes();
        let again = onboard(project, &["--apply"]);
        assert_eq!(again["recheck"], "up_to_date", "{again}");
        let after = project.bytes();
        let changed: Vec<_> = before.keys().chain(after.keys()).filter(|k| before.get(*k) != after.get(*k)).collect();
        assert!(changed.is_empty(), "{changed:?}");
        assert_eq!(onboard(project, &[])["status"], "up_to_date");
    }

    const RECORD_BLOCK: &str = ".bee/onboarding.json.tmp";
    const EDITS: &str = "has edits bee did not write";

    fn seeded() -> Project {
        let project = Project::new();
        project.write(SKILL, "---\nname: verify-app\ndescription: Drive the product.\n---\n\nRun `make drive`.\n");
        project.write(INDEX, "# Features\n");
        project.commit();
        onboard(&project, &["--apply"]);
        project
    }

    fn change(project: &Project, path: &str, line: &str) {
        let text = project.read(path);
        project.write(path, &format!("{text}\n{line}\n"));
    }

    fn stopped_before_the_record(project: &Project, args: &[&str]) {
        let record = project.read(".bee/onboarding.json");
        std::fs::create_dir(project.root.join(RECORD_BLOCK)).unwrap();
        let home = project.root.parent().unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_bee"))
            .args(["onboard", "--json", "--repo-root"])
            .arg(&project.root)
            .args(args)
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .env("HOME", home)
            .env("BEEHIVE_CONFIG_DIR", home.join("config"))
            .env_remove("BEE_JS_ENTRY")
            .output()
            .unwrap();
        std::fs::remove_dir(project.root.join(RECORD_BLOCK)).unwrap();
        assert!(!out.status.success(), "{}", String::from_utf8_lossy(&out.stdout));
        assert_eq!(project.read(".bee/onboarding.json"), record);
    }

    fn repairs_after_stops(args: &[&str]) {
        let project = seeded();
        for line in ["second", "third"] {
            change(&project, SKILL, line);
            stopped_before_the_record(&project, args);
            assert_eq!(project.read(COPY), project.read(SKILL));
        }
        change(&project, SKILL, "fourth");
        let repaired = onboard(&project, args);
        assert!(!repaired.to_string().contains(EDITS), "{repaired}");
        assert_eq!(project.read(COPY), project.read(SKILL));
        change(&project, SKILL, "fifth");
        let later = onboard(&project, args);
        assert!(!later.to_string().contains(EDITS), "{later}");
        assert_eq!(project.read(COPY), project.read(SKILL));
    }

    #[test]
    fn a_render_that_stopped_before_its_record_is_repaired() {
        repairs_after_stops(&["--verify-only", "--apply"]);
    }

    #[test]
    fn an_onboard_that_stopped_before_its_record_is_repaired() {
        repairs_after_stops(&["--apply"]);
    }

    #[test]
    fn a_run_with_nothing_to_copy_repairs_the_record_of_a_stopped_run() {
        let project = seeded();
        change(&project, SKILL, "second");
        stopped_before_the_record(&project, &["--verify-only", "--apply"]);
        onboard(&project, &["--verify-only", "--apply"]);
        change(&project, SKILL, "third");
        let later = onboard(&project, &["--verify-only", "--apply"]);
        assert!(!later.to_string().contains(EDITS), "{later}");
        assert_eq!(project.read(COPY), project.read(SKILL));
        settles(&project);
    }

    #[test]
    fn an_edit_of_the_owner_after_a_stopped_run_is_kept_and_named() {
        let project = seeded();
        change(&project, SKILL, "second");
        stopped_before_the_record(&project, &["--verify-only", "--apply"]);
        change(&project, COPY, "owner");
        let mine = project.read(COPY);
        change(&project, SKILL, "third");
        for args in [&["--verify-only", "--apply"][..], &["--apply"][..]] {
            let kept = onboard(&project, args);
            assert!(kept.to_string().contains(EDITS), "{kept}");
            assert!(kept.to_string().contains(".claude/skills/verify-app"), "{kept}");
            assert_eq!(project.read(COPY), mine);
        }
    }

    const OLD_RECORD: &str = ".bee/onboarding.json";

    fn marked(line: &str) -> String {
        format!("---\nname: verify-app\ndescription: Drive.\n---\n<!-- bee:only claude -->\nclaude {line}\n<!-- bee:end -->\n<!-- bee:only codex -->\ncodex {line}\n<!-- bee:end -->\n")
    }

    fn revised(project: &Project, line: &str) {
        project.write(SKILL, &marked(line));
        project.commit();
    }

    fn behind_its_record() -> Project {
        let project = seeded();
        revised(&project, "first");
        onboard(&project, &["--apply"]);
        let record = project.read(OLD_RECORD);
        revised(&project, "second");
        onboard(&project, &["--apply"]);
        project.write(OLD_RECORD, &record);
        project.commit();
        project
    }

    #[test]
    fn a_copy_of_a_committed_version_is_updated_past_an_old_record() {
        for args in [&["--verify-only", "--apply"][..], &["--apply"][..]] {
            let project = behind_its_record();
            revised(&project, "third");
            let done = onboard(&project, args);
            assert!(!done.to_string().contains(EDITS), "{done}");
            assert!(project.read(COPY).contains("claude third"), "{}", project.read(COPY));
            assert!(project.read(".agents/skills/verify-app/SKILL.md").contains("codex third"));
            settles(&project);
        }
    }

    #[test]
    fn a_copy_equal_to_its_source_gets_its_record_and_nothing_else() {
        for args in [&["--verify-only"][..], &[][..]] {
            let project = behind_its_record();
            let before = project.bytes();
            let preview = onboard(&project, args);
            let plan = preview["plan"].to_string();
            assert!(plan.contains("record_verify_skill") && !plan.contains("copy_verify_skill"), "{preview}");
            assert_eq!(preview["status"], "changes_needed", "{preview}");
            assert_eq!(project.bytes(), before);
            let mut apply = args.to_vec();
            apply.push("--apply");
            let done = onboard(&project, &apply);
            assert!(done["applied"].to_string().contains("record_verify_skill"), "{done}");
            let after = project.bytes();
            let changed: Vec<_> = after.keys().filter(|k| before.get(*k) != after.get(*k)).collect();
            assert_eq!(changed, [&project.root.join(OLD_RECORD)], "{done}");
            settles(&project);
        }
    }

    #[test]
    fn an_edit_of_the_owner_beside_an_old_copy_is_kept_and_named() {
        let project = behind_its_record();
        let index = project.read(INDEX);
        project.write(INDEX, &format!("{index}\nsecond line\n"));
        project.commit();
        onboard(&project, &["--apply"]);
        project.write(INDEX, &format!("{index}\nthird line\n"));
        revised(&project, "third");
        change(&project, COPY, "owner");
        let mine = project.read(COPY);
        let old_index = project.read(".claude/skills/verify-app/features/README.md");
        for args in [&["--verify-only", "--apply"][..], &["--apply"][..]] {
            let kept = onboard(&project, args).to_string();
            assert!(kept.contains(EDITS) && kept.contains("(SKILL.md)"), "{kept}");
            assert_eq!(project.read(COPY), mine);
            assert_eq!(project.read(".claude/skills/verify-app/features/README.md"), old_index);
        }
    }

    fn keeps_the_present_rule(project: &Project) {
        let mine = project.read(COPY);
        let kept = onboard(project, &["--verify-only", "--apply"]).to_string();
        assert!(kept.contains(EDITS), "{kept}");
        assert_eq!(project.read(COPY), mine);
    }

    #[test]
    fn no_git_a_shallow_clone_or_an_untracked_source_keeps_the_present_rule() {
        let project = behind_its_record();
        revised(&project, "third");
        std::fs::rename(project.root.join(".git"), project.root.join("../kept-git")).unwrap();
        keeps_the_present_rule(&project);

        let project = behind_its_record();
        revised(&project, "third");
        let head = Command::new("git").args(["rev-parse", "HEAD"]).current_dir(&project.root).output().unwrap();
        project.write(".git/shallow", &String::from_utf8_lossy(&head.stdout));
        keeps_the_present_rule(&project);

        let project = behind_its_record();
        revised(&project, "third");
        project.git(&["rm", "-q", "--cached", SKILL]);
        keeps_the_present_rule(&project);
    }

    const LEADS_OUT: &str = "leads out of the project through a link";

    fn files(dir: &std::path::Path) -> Vec<(std::path::PathBuf, Vec<u8>)> {
        let mut out = Vec::new();
        for entry in std::fs::read_dir(dir).unwrap().map(Result::unwrap) {
            if entry.file_type().unwrap().is_dir() {
                out.extend(files(&entry.path()));
            } else {
                out.push((entry.path(), std::fs::read(entry.path()).unwrap()));
            }
        }
        out.sort();
        out
    }

    fn link(project: &Project, at: &str, to: &std::path::Path) {
        let at = project.root.join(at);
        std::fs::rename(&at, project.root.parent().unwrap().join("moved")).unwrap();
        std::os::unix::fs::symlink(to, &at).unwrap();
    }

    #[test]
    fn a_copy_behind_a_link_that_leads_out_is_left_alone_and_named() {
        for at in [".claude", ".claude/skills"] {
            let project = seeded();
            let outside = project.root.parent().unwrap().join("outside");
            let copy = outside.join(COPY.strip_prefix(at).unwrap().trim_start_matches('/'));
            std::fs::create_dir_all(copy.parent().unwrap()).unwrap();
            std::fs::write(&copy, project.read(COPY)).unwrap();
            link(&project, at, &outside);
            let before = files(&outside);
            change(&project, SKILL, "second");

            for args in [&["--verify-only"][..], &["--verify-only", "--apply"][..]] {
                let said = onboard(&project, args).to_string();
                assert!(said.contains(LEADS_OUT) && said.contains(".claude/skills/verify-app"), "{at} {args:?} {said}");
                assert_eq!(files(&outside), before, "{at} {args:?}");
            }
            assert_eq!(project.read(".agents/skills/verify-app/SKILL.md"), project.read(SKILL));

            let home = project.root.parent().unwrap();
            let full = Command::new(env!("CARGO_BIN_EXE_bee"))
                .args(["onboard", "--apply", "--json", "--repo-root"])
                .arg(&project.root)
                .current_dir(env!("CARGO_MANIFEST_DIR"))
                .env("HOME", home)
                .env("BEEHIVE_CONFIG_DIR", home.join("config"))
                .env_remove("BEE_JS_ENTRY")
                .output()
                .unwrap();
            let said = String::from_utf8_lossy(&full.stdout);
            assert!(said.contains("resolves outside the repo root"), "{at} {said}");
            assert_eq!(files(&outside), before, "{at}");
        }
    }

    #[test]
    fn a_copy_behind_a_link_that_stays_inside_is_written() {
        let project = seeded();
        std::fs::create_dir_all(project.root.join("kept")).unwrap();
        std::fs::rename(project.root.join(".claude/skills/verify-app"), project.root.join("kept/verify-app")).unwrap();
        link(&project, ".claude/skills", std::path::Path::new("../kept"));
        change(&project, SKILL, "second");
        let said = onboard(&project, &["--verify-only", "--apply"]).to_string();
        assert!(!said.contains(LEADS_OUT), "{said}");
        assert_eq!(project.read("kept/verify-app/SKILL.md"), project.read(SKILL));
    }

    const JOURNAL: &str = ".bee/cache/onboard-copy-journal.json";

    fn mode(project: &Project, path: &str, bits: u32) {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(project.root.join(path), std::fs::Permissions::from_mode(bits)).unwrap();
    }

    #[test]
    fn a_journal_or_a_copy_that_cannot_be_written_fails_and_names_the_file() {
        for blocked in [JOURNAL, COPY] {
            let project = seeded();
            let folder = ".claude/skills/verify-app";
            if blocked == COPY {
                mode(&project, folder, 0o555);
            } else {
                std::fs::create_dir_all(project.root.join(blocked)).unwrap();
            }
            change(&project, SKILL, "second");
            let home = project.root.parent().unwrap();
            let out = Command::new(env!("CARGO_BIN_EXE_bee"))
                .args(["onboard", "--verify-only", "--apply", "--json", "--repo-root"])
                .arg(&project.root)
                .current_dir(env!("CARGO_MANIFEST_DIR"))
                .env("HOME", home)
                .env("BEEHIVE_CONFIG_DIR", home.join("config"))
                .env_remove("BEE_JS_ENTRY")
                .output()
                .unwrap();
            let said = String::from_utf8_lossy(&out.stdout);
            assert_eq!(out.status.code(), Some(1), "{said}");
            assert!(said.contains("\"failed\"") && said.contains(blocked), "{blocked} {said}");
            mode(&project, folder, 0o755);
        }
    }

    const RENDER: [&str; 2] = ["--verify-only", "--apply"];

    #[cfg(target_os = "linux")]
    #[test]
    fn a_line_saved_in_a_copy_while_a_render_waits_is_kept_and_named() {
        use std::io::Write;
        let project = seeded();
        change(&project, SKILL, "second");
        let mut held = std::fs::File::options().append(true).open(project.root.join(COPY)).unwrap();
        let said = std::thread::scope(|scope| {
            let render = scope.spawn(|| onboard(&project, &RENDER).to_string());
            std::thread::sleep(Duration::from_millis(500));
            held.write_all(b"a line of a person\n").unwrap();
            drop(held);
            render.join().unwrap()
        });
        assert!(said.contains(EDITS), "{said}");
        assert_eq!(project.read(COPY).matches("a line of a person").count(), 1);
        let again = onboard(&project, &RENDER).to_string();
        assert!(again.contains(EDITS), "{again}");
        assert_eq!(project.read(COPY).matches("a line of a person").count(), 1);
        assert_eq!(project.read(".agents/skills/verify-app/SKILL.md"), project.read(SKILL));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_copy_that_stays_held_open_is_not_written_and_is_named() {
        let project = seeded();
        let before = project.read(COPY);
        change(&project, SKILL, "second");
        let held = std::fs::File::options().append(true).open(project.root.join(COPY)).unwrap();
        let home = project.root.parent().unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_bee"))
            .args(["onboard", "--verify-only", "--apply", "--json", "--repo-root"])
            .arg(&project.root)
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .env("HOME", home)
            .env("BEEHIVE_CONFIG_DIR", home.join("config"))
            .env_remove("BEE_JS_ENTRY")
            .output()
            .unwrap();
        drop(held);
        let said = String::from_utf8_lossy(&out.stdout);
        assert_eq!(out.status.code(), Some(1), "{said}");
        assert!(said.contains("held open by another program") && said.contains(COPY), "{said}");
        assert_eq!(project.read(COPY), before);
        onboard(&project, &RENDER);
        assert_eq!(project.read(COPY), project.read(SKILL));
    }

    #[test]
    fn a_temp_file_that_vanishes_in_the_source_does_not_stop_a_render() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let project = seeded();
        let features = project.root.join(".bee/verify/verify-app/features");
        let stop = AtomicBool::new(false);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                while !stop.load(Ordering::Relaxed) {
                    let names: Vec<_> = (0..40).map(|n| features.join(format!(".v{n}.md.swp"))).collect();
                    names.iter().for_each(|at| std::fs::write(at, "x").unwrap());
                    names.iter().for_each(|at| std::fs::remove_file(at).unwrap());
                }
            });
            let runs: Vec<_> = (0..30).map(|_| std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| onboard(&project, &RENDER)))).collect();
            stop.store(true, Ordering::Relaxed);
            runs.into_iter().for_each(|run| drop(run.unwrap()));
        });
    }

    #[test]
    fn the_next_apply_completes_a_write_that_was_killed_after_the_swap() {
        use std::os::unix::fs::MetadataExt as _;
        let project = seeded();
        let page = ".bee/verify/verify-app/features/send.md";
        let hand = "# Send\n\nA note of the owner: keep me.\n";
        let bee_text = hand.replace("# Send", "# Send mail");
        project.write(page, &bee_text);
        let old = ".bee/tmp/map-1-0.tmp";
        project.write(old, &format!("{hand}\nsaved before the kill\n"));
        let ino = std::fs::metadata(project.root.join(page)).unwrap().ino();
        let head = serde_json::json!({"rel": page, "ino": ino, "base": hand.len(), "ours": bee_text.len()});
        project.write(&format!("{old}.swap"), &format!("{head}\n{hand}{bee_text}"));
        onboard(&project, &RENDER);
        let now = project.read(page);
        assert_eq!(now.matches("saved before the kill").count(), 1, "{now}");
        assert!(now.starts_with("# Send mail\n"), "{now}");
        assert!(!project.root.join(old).exists() && !project.root.join(format!("{old}.swap")).exists());
    }
}
