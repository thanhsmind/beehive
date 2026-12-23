use crate::herding::paseo::{self, PaseoCli, RealPaseoCli};
use crate::lock;
use crate::verbs::workspace_store as ws;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::Duration;

fn recorded_id(record: &serde_json::Map<String, Value>) -> Option<String> {
    record
        .get("paseo_workspace_id")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(str::to_string)
}

pub(crate) fn recorded_for_dir(main_root: &Path, dir: &Path) -> Option<String> {
    ws::record_for_dir(main_root, dir).as_ref().and_then(recorded_id)
}

const LOCK_ATTEMPTS: u32 = 900;
const BUSY_HINT: &str = "another bee process is making this Paseo workspace; run the command again";

pub(crate) fn is_busy(error: &str) -> bool {
    error.ends_with(BUSY_HINT)
}

fn checkout_root(record: Option<&Map<String, Value>>, dir: &Path) -> PathBuf {
    if let Some(root) = record.and_then(|r| r.get("root")).and_then(Value::as_str) {
        return PathBuf::from(root);
    }
    let dir = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    dir.ancestors()
        .find(|d| d.join(".git").symlink_metadata().is_ok())
        .unwrap_or(&dir)
        .to_path_buf()
}

fn lock_name(target: &Path) -> String {
    let canonical = std::fs::canonicalize(target).unwrap_or_else(|_| target.to_path_buf());
    let hash = format!("{:x}", Sha256::digest(canonical.as_os_str().as_encoded_bytes()));
    format!("paseo-workspace-{}", &hash[..16])
}

fn name_extras(rows: &[Value], target: &Path, chosen: &str) {
    let extras: Vec<&str> =
        paseo::workspaces_at(rows, target).into_iter().filter(|id| *id != chosen).collect();
    if extras.is_empty() {
        return;
    }
    let commands: Vec<String> = extras.iter().map(|id| format!("paseo workspace archive {id}")).collect();
    eprintln!(
        "paseo: extra workspaces for {}: {} — an archive also archives the agents in it — to remove: {}",
        target.display(),
        extras.join(", "),
        commands.join("; ")
    );
}

pub(crate) fn ensure_and_record(cli: &dyn PaseoCli, main_root: &Path, dir: &Path) -> Result<String, String> {
    let record = ws::record_for_dir(main_root, dir);
    let target = checkout_root(record.as_ref(), dir);
    if let Some(id) = record.as_ref().and_then(recorded_id) {
        match paseo::list_workspaces(cli) {
            Ok(rows) if !paseo::workspace_is_listed(&rows, &id) => {}
            Ok(rows) => {
                name_extras(&rows, &target, &id);
                return Ok(id);
            }
            Err(_) => return Ok(id),
        }
    }
    let project = paseo::find_project(cli, main_root)?;
    let mut guard = lock::acquire_store_lock(main_root, &lock_name(&target), LOCK_ATTEMPTS)
        .map_err(|busy| format!("{} — {BUSY_HINT}", busy.message()))?;
    let out = ensure_locked(cli, main_root, dir, &target, project.as_deref());
    guard.release();
    out
}

fn ensure_locked(
    cli: &dyn PaseoCli,
    main_root: &Path,
    dir: &Path,
    target: &Path,
    project: Option<&str>,
) -> Result<String, String> {
    let record = ws::record_for_dir(main_root, dir);
    let recorded = record.as_ref().and_then(recorded_id);
    let listed = paseo::list_workspaces(cli);
    if let Some(id) = &recorded {
        match &listed {
            Ok(rows) if !paseo::workspace_is_listed(rows, id) => {}
            Ok(rows) => {
                name_extras(rows, target, id);
                return Ok(id.clone());
            }
            Err(_) => return Ok(id.clone()),
        }
    }
    let rows = listed?;
    let id = paseo::ensure_workspace(cli, target, &rows, project)?;
    name_extras(&rows, target, &id);
    if let Some(record_id) = record.as_ref().and_then(|r| r.get("id")).and_then(Value::as_str) {
        ws::set_paseo_workspace_id(main_root, record_id, &id).map_err(|e| e.message().to_string())?;
    }
    Ok(id)
}

pub(crate) fn active_recorded_for_dir(cli: &dyn PaseoCli, main_root: &Path, dir: &Path) -> Option<String> {
    let id = recorded_for_dir(main_root, dir)?;
    match paseo::list_workspaces(cli) {
        Ok(rows) if !paseo::workspace_is_listed(&rows, &id) => None,
        _ => Some(id),
    }
}

pub(crate) fn real_cli(main_root: &Path) -> RealPaseoCli {
    let cfg = crate::state::read_config_value(main_root);
    RealPaseoCli::new(paseo::paseo_command(&cfg)).with_timeout(Duration::from_secs(8))
}

pub(crate) fn register_with_cli(cli: &dyn PaseoCli, main_root: &Path, worktree_root: &Path) -> Value {
    match ensure_and_record(cli, main_root, worktree_root) {
        Ok(id) => json!({ "id": id }),
        Err(error) => json!({ "error": error }),
    }
}

pub(crate) fn register(main_root: &Path, worktree_root: &Path) -> Option<Value> {
    if !paseo::inside_paseo() {
        return None;
    }
    eprintln!("▸ paseo: registering workspace…");
    Some(register_with_cli(&real_cli(main_root), main_root, worktree_root))
}

pub(crate) fn archive_with_cli(cli: &dyn PaseoCli, main_root: &Path, id: &str) {
    let Some(wks) = ws::read_workspace(main_root, id).ok().as_ref().and_then(recorded_id) else {
        return;
    };
    match paseo::archive_workspace(cli, &wks) {
        Ok(()) => eprintln!("paseo: archived workspace {wks}"),
        Err(error) => eprintln!(
            "paseo: could not archive workspace {wks}: {error} — FIX: paseo workspace archive {wks}"
        ),
    }
}

pub(crate) fn archive(main_root: &Path, id: &str) {
    let has_id = ws::read_workspace(main_root, id).ok().as_ref().and_then(recorded_id).is_some();
    if has_id {
        archive_with_cli(&real_cli(main_root), main_root, id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct ScriptedCli {
        calls: std::sync::Mutex<Vec<Vec<String>>>,
        reply: Box<dyn Fn(&[String]) -> Result<String, String> + Send + Sync>,
    }

    impl ScriptedCli {
        fn new(reply: impl Fn(&[String]) -> Result<String, String> + Send + Sync + 'static) -> Self {
            Self { calls: std::sync::Mutex::new(Vec::new()), reply: Box::new(reply) }
        }

        fn calls(&self) -> Vec<Vec<String>> {
            self.calls.lock().unwrap().clone()
        }
    }

    impl PaseoCli for ScriptedCli {
        fn call(&self, args: &[String]) -> Result<String, String> {
            self.calls.lock().unwrap().push(args.to_vec());
            (self.reply)(args)
        }
    }

    fn fixture() -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let main = tmp.path().join("main");
        let wt = tmp.path().join("main--wt--demo");
        std::fs::create_dir_all(main.join(".bee")).unwrap();
        std::fs::create_dir_all(wt.join("sub")).unwrap();
        ws::register_workspace(
            &main,
            ws::RegisterSpec {
                id: "main--wt--demo",
                kind: "worktree",
                root: &wt.to_string_lossy(),
                branch: Some("wt/demo"),
                base_sha: None,
            },
            "2026-10-15T00:00:00.000Z",
        )
        .unwrap();
        (tmp, main, wt)
    }

    fn creating_cli(reply_create: Result<String, String>) -> ScriptedCli {
        ScriptedCli::new(move |args: &[String]| {
            if args.get(1).map(String::as_str) == Some("create") {
                reply_create.clone()
            } else {
                Ok("[]".to_string())
            }
        })
    }

    #[test]
    fn set_paseo_workspace_id_round_trips_on_the_record() {
        let (_tmp, main, _wt) = fixture();
        ws::set_paseo_workspace_id(&main, "main--wt--demo", "wks_1").unwrap();
        let record = ws::read_workspace(&main, "main--wt--demo").unwrap();
        assert_eq!(record["paseo_workspace_id"], "wks_1");
        assert_eq!(record["branch"], "wt/demo");
    }

    #[test]
    fn record_for_dir_finds_the_record_for_a_subdirectory() {
        let (tmp, main, wt) = fixture();
        let record = ws::record_for_dir(&main, &wt.join("sub")).expect("record");
        assert_eq!(record["id"], "main--wt--demo");
        assert!(ws::record_for_dir(&main, tmp.path()).is_none());
    }

    #[test]
    fn ensure_and_record_records_the_created_workspace() {
        let (_tmp, main, wt) = fixture();
        let cli = creating_cli(Ok("{\"workspaceId\":\"wks_new\"}".to_string()));
        assert_eq!(ensure_and_record(&cli, &main, &wt).unwrap(), "wks_new");
        assert_eq!(recorded_for_dir(&main, &wt).as_deref(), Some("wks_new"));
    }

    #[test]
    fn ensure_and_record_keeps_a_listed_recorded_id_without_a_create() {
        let (_tmp, main, wt) = fixture();
        ws::set_paseo_workspace_id(&main, "main--wt--demo", "wks_old").unwrap();
        let cli = ScriptedCli::new(|_args: &[String]| Ok(json!([{ "workspaceId": "wks_old" }]).to_string()));
        assert_eq!(ensure_and_record(&cli, &main, &wt.join("sub")).unwrap(), "wks_old");
        assert_eq!(cli.calls(), vec![paseo::workspace_ls_argv()]);
    }

    #[test]
    fn register_reports_the_error_and_leaves_the_record_unchanged() {
        let (_tmp, main, wt) = fixture();
        let cli = creating_cli(Err("{\"error\":{\"message\":\"daemon down\"}}".to_string()));
        assert_eq!(register_with_cli(&cli, &main, &wt), json!({ "error": "daemon down" }));
        let record = ws::read_workspace(&main, "main--wt--demo").unwrap();
        assert!(record.get("paseo_workspace_id").is_none());
    }

    #[test]
    fn register_is_none_outside_paseo() {
        let (_tmp, main, wt) = fixture();
        assert!(register(&main, &wt).is_none());
    }

    #[test]
    fn archive_with_cli_archives_only_a_recorded_workspace() {
        let (_tmp, main, _wt) = fixture();
        let cli = ScriptedCli::new(|_args: &[String]| Ok("{}".to_string()));
        archive_with_cli(&cli, &main, "main--wt--demo");
        assert!(cli.calls().is_empty());
        ws::set_paseo_workspace_id(&main, "main--wt--demo", "wks_9").unwrap();
        archive_with_cli(&cli, &main, "main--wt--demo");
        assert_eq!(cli.calls(), vec![paseo::workspace_archive_argv("wks_9")]);
    }

    fn nested_fixture() -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let main = tmp.path().join("main");
        std::fs::create_dir_all(main.join(".bee")).unwrap();
        std::fs::create_dir_all(main.join(".git")).unwrap();
        let nested = main.join(".claude").join("worktrees").join("ceo-review-ux");
        std::fs::create_dir_all(nested.join("sub")).unwrap();
        std::fs::write(nested.join(".git"), "gitdir: ../../../.git/worktrees/ceo-review-ux\n").unwrap();
        ws::register_workspace(
            &main,
            ws::RegisterSpec {
                id: "main",
                kind: "main",
                root: &main.to_string_lossy(),
                branch: Some("main"),
                base_sha: None,
            },
            "2026-12-22T00:00:00.000Z",
        )
        .unwrap();
        ws::set_paseo_workspace_id(&main, "main", "wks_social").unwrap();
        (tmp, main, nested)
    }

    #[test]
    fn nested_worktree_without_a_record_has_no_recorded_id() {
        let (_tmp, main, nested) = nested_fixture();
        assert_eq!(recorded_for_dir(&main, &nested), None);
        assert_eq!(recorded_for_dir(&main, &nested.join("sub")), None);
    }

    #[test]
    fn nested_worktree_creates_its_own_workspace_and_leaves_the_main_record() {
        let (_tmp, main, nested) = nested_fixture();
        let cli = creating_cli(Ok("{\"workspaceId\":\"wks_ceo\"}".to_string()));
        assert_eq!(ensure_and_record(&cli, &main, &nested).unwrap(), "wks_ceo");
        let record = ws::read_workspace(&main, "main").unwrap();
        assert_eq!(record["paseo_workspace_id"], "wks_social");
    }

    #[test]
    fn nested_worktree_with_its_own_record_resolves_to_its_own_id() {
        let (_tmp, main, nested) = nested_fixture();
        ws::register_workspace(
            &main,
            ws::RegisterSpec {
                id: "main--wt--ceo-review-ux",
                kind: "worktree",
                root: &nested.to_string_lossy(),
                branch: Some("wt/ceo-review-ux"),
                base_sha: None,
            },
            "2026-12-22T00:00:00.000Z",
        )
        .unwrap();
        ws::set_paseo_workspace_id(&main, "main--wt--ceo-review-ux", "wks_own").unwrap();
        assert_eq!(recorded_for_dir(&main, &nested).as_deref(), Some("wks_own"));
        assert_eq!(recorded_for_dir(&main, &nested.join("sub")).as_deref(), Some("wks_own"));
    }

    #[test]
    fn plain_subdirectory_of_main_resolves_to_the_main_record() {
        let (_tmp, main, _nested) = nested_fixture();
        let plain = main.join("docs").join("notes");
        std::fs::create_dir_all(&plain).unwrap();
        assert_eq!(recorded_for_dir(&main, &plain).as_deref(), Some("wks_social"));
        assert_eq!(recorded_for_dir(&main, &main).as_deref(), Some("wks_social"));
    }

    struct CreateGate {
        entered: std::sync::mpsc::Sender<()>,
        open: std::sync::mpsc::Receiver<()>,
    }

    #[derive(Default)]
    struct FakePaseo {
        rows: std::sync::Mutex<Vec<Value>>,
        calls: std::sync::Mutex<Vec<Vec<String>>>,
        gate: std::sync::Mutex<Option<CreateGate>>,
        list_reply: Option<Result<String, String>>,
        refuses_background_flag: bool,
        create_times_out: std::sync::atomic::AtomicBool,
    }

    impl FakePaseo {
        fn with_rows(rows: Value) -> Self {
            Self { rows: std::sync::Mutex::new(rows.as_array().unwrap().clone()), ..Self::default() }
        }

        fn gated() -> (Self, std::sync::mpsc::Receiver<()>, std::sync::mpsc::Sender<()>) {
            let (entered, was_entered) = std::sync::mpsc::channel();
            let (opener, open) = std::sync::mpsc::channel();
            let fake = Self { gate: std::sync::Mutex::new(Some(CreateGate { entered, open })), ..Self::default() };
            (fake, was_entered, opener)
        }

        fn stored(&self) -> Vec<(String, String)> {
            let text = |row: &Value, key: &str| row[key].as_str().unwrap().to_string();
            self.rows.lock().unwrap().iter().map(|r| (text(r, "workspaceId"), text(r, "cwd"))).collect()
        }

        fn ran(&self, verb: &str) -> usize {
            self.calls.lock().unwrap().iter().filter(|c| c[0] == "workspace" && c[1] == verb).count()
        }

        fn list(&self, args: &[String]) -> Result<String, String> {
            if let Some(reply) = &self.list_reply {
                return reply.clone();
            }
            let all = args.iter().any(|a| a == "--background");
            if all && self.refuses_background_flag {
                return Err("error: unknown option '--background'\n".to_string());
            }
            let rows = self.rows.lock().unwrap();
            let shown: Vec<&Value> = rows.iter().filter(|r| all || r["background"] != json!(true)).collect();
            Ok(json!(shown).to_string())
        }

        fn create(&self, args: &[String]) -> Result<String, String> {
            let gate = self.gate.lock().unwrap().take();
            if let Some(gate) = gate {
                gate.entered.send(()).unwrap();
                gate.open.recv().unwrap();
            }
            std::thread::sleep(Duration::from_millis(100));
            let path = &args[args.iter().position(|a| a == "--path").unwrap() + 1];
            let mut rows = self.rows.lock().unwrap();
            let row = json!({ "workspaceId": format!("wks_made_{}", rows.len()), "cwd": path, "background": false });
            rows.push(row.clone());
            if self.create_times_out.swap(false, std::sync::atomic::Ordering::SeqCst) {
                return Err("paseo workspace create timed out".to_string());
            }
            Ok(row.to_string())
        }
    }

    impl PaseoCli for FakePaseo {
        fn call(&self, args: &[String]) -> Result<String, String> {
            self.calls.lock().unwrap().push(args.to_vec());
            match (args[0].as_str(), args[1].as_str()) {
                ("workspace", "ls") => self.list(args),
                ("workspace", "create") => self.create(args),
                ("project", "ls") => Ok("[]".to_string()),
                _ => Err(format!("unexpected call {args:?}")),
            }
        }
    }

    fn checkout_without_a_record() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let main = tmp.path().join("main");
        let wt = tmp.path().join("wt");
        std::fs::create_dir_all(main.join(".bee")).unwrap();
        std::fs::create_dir_all(wt.join("sub")).unwrap();
        std::fs::write(wt.join(".git"), "gitdir: nowhere\n").unwrap();
        (tmp, main, wt)
    }

    fn ensure_five_at_once(fake: &FakePaseo, main: &Path, wt: &Path) -> Vec<String> {
        let start = std::sync::Barrier::new(5);
        std::thread::scope(|s| {
            let runs: Vec<_> = (0..5)
                .map(|_| {
                    s.spawn(|| {
                        start.wait();
                        ensure_and_record(fake, main, wt)
                    })
                })
                .collect();
            runs.into_iter().map(|r| r.join().unwrap().unwrap()).collect()
        })
    }

    #[test]
    fn five_concurrent_ensures_without_a_record_leave_one_workspace() {
        let (_tmp, main, wt) = checkout_without_a_record();
        let fake = FakePaseo::default();
        let ids = ensure_five_at_once(&fake, &main, &wt);
        let stored = fake.stored();
        assert_eq!(stored.len(), 1, "{stored:?}");
        assert_eq!(ids, vec![stored[0].0.clone(); 5]);
    }

    #[test]
    fn five_concurrent_ensures_with_a_record_leave_one_workspace_and_record_it() {
        let (_tmp, main, wt) = fixture();
        let fake = FakePaseo::default();
        let ids = ensure_five_at_once(&fake, &main, &wt);
        let stored = fake.stored();
        assert_eq!(stored.len(), 1, "{stored:?}");
        assert_eq!(ids, vec![stored[0].0.clone(); 5]);
        assert_eq!(recorded_for_dir(&main, &wt).as_ref(), Some(&stored[0].0));
    }

    #[test]
    fn a_subdirectory_without_a_record_shares_the_workspace_of_its_checkout_root() {
        let (_tmp, main, wt) = checkout_without_a_record();
        let fake = FakePaseo::default();
        let from_sub = ensure_and_record(&fake, &main, &wt.join("sub")).unwrap();
        let from_root = ensure_and_record(&fake, &main, &wt).unwrap();
        assert_eq!(from_sub, from_root);
        let stored = fake.stored();
        assert_eq!(stored.len(), 1, "{stored:?}");
        assert!(crate::path_identity::canonical_paths_equal(Path::new(&stored[0].1), &wt), "{stored:?}");
    }

    #[test]
    fn a_recorded_id_that_is_not_active_is_replaced_on_the_record() {
        let (_tmp, main, wt) = fixture();
        ws::set_paseo_workspace_id(&main, "main--wt--demo", "wks_archived").unwrap();
        let fake = FakePaseo::with_rows(json!([
            { "workspaceId": "wks_elsewhere", "cwd": main.to_string_lossy(), "background": false }
        ]));
        let id = ensure_and_record(&fake, &main, &wt).unwrap();
        assert_ne!(id, "wks_archived");
        assert!(fake.stored().contains(&(id.clone(), wt.to_string_lossy().into_owned())));
        assert_eq!(recorded_for_dir(&main, &wt), Some(id));
    }

    #[test]
    fn a_recorded_background_workspace_is_kept() {
        let (_tmp, main, wt) = fixture();
        ws::set_paseo_workspace_id(&main, "main--wt--demo", "wks_bg").unwrap();
        let fake = FakePaseo::with_rows(json!([
            { "workspaceId": "wks_bg", "cwd": wt.to_string_lossy(), "background": true }
        ]));
        assert_eq!(ensure_and_record(&fake, &main, &wt).unwrap(), "wks_bg");
        assert_eq!(fake.stored().len(), 1);
        assert_eq!(recorded_for_dir(&main, &wt).as_deref(), Some("wks_bg"));
    }

    #[test]
    fn an_unrecorded_background_workspace_is_used_and_not_duplicated() {
        let (_tmp, main, wt) = fixture();
        let fake = FakePaseo::with_rows(json!([
            { "workspaceId": "wks_bg", "cwd": wt.to_string_lossy(), "background": true }
        ]));
        assert_eq!(ensure_and_record(&fake, &main, &wt).unwrap(), "wks_bg");
        assert_eq!(fake.stored().len(), 1);
        assert_eq!(recorded_for_dir(&main, &wt).as_deref(), Some("wks_bg"));
    }

    #[test]
    fn an_unreadable_list_keeps_a_recorded_id_and_makes_nothing_without_one() {
        for reply in [Err("daemon down".to_string()), Ok("not a workspace list".to_string())] {
            let (_tmp, main, wt) = fixture();
            let fake = FakePaseo { list_reply: Some(reply.clone()), ..FakePaseo::default() };
            assert!(ensure_and_record(&fake, &main, &wt).is_err(), "{reply:?}");
            assert_eq!(recorded_for_dir(&main, &wt), None, "{reply:?}");
            ws::set_paseo_workspace_id(&main, "main--wt--demo", "wks_kept").unwrap();
            assert_eq!(ensure_and_record(&fake, &main, &wt).unwrap(), "wks_kept", "{reply:?}");
            assert_eq!(recorded_for_dir(&main, &wt).as_deref(), Some("wks_kept"), "{reply:?}");
            assert!(fake.stored().is_empty(), "{reply:?}");
        }
    }

    #[test]
    fn a_paseo_without_the_background_flag_still_answers_the_list() {
        let (_tmp, main, wt) = fixture();
        let mut fake = FakePaseo::with_rows(json!([
            { "workspaceId": "wks_seen", "cwd": wt.to_string_lossy() }
        ]));
        fake.refuses_background_flag = true;
        assert_eq!(ensure_and_record(&fake, &main, &wt).unwrap(), "wks_seen");
        assert_eq!(fake.stored().len(), 1);
    }

    #[test]
    fn two_workspaces_of_one_directory_both_stay_and_the_visible_one_is_used() {
        let (_tmp, main, wt) = fixture();
        let cwd = wt.to_string_lossy();
        let fake = FakePaseo::with_rows(json!([
            { "workspaceId": "wks_extra", "cwd": cwd, "background": true },
            { "workspaceId": "wks_seen", "cwd": cwd, "background": false }
        ]));
        assert_eq!(ensure_and_record(&fake, &main, &wt).unwrap(), "wks_seen");
        assert_eq!(fake.ran("archive"), 0);
        assert_eq!(fake.stored().len(), 2);
    }

    #[test]
    fn an_extra_workspace_is_named_with_its_archive_command() {
        let scenario =
            "verbs::worktree::paseo_ws::tests::two_workspaces_of_one_directory_both_stay_and_the_visible_one_is_used";
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", scenario, "--nocapture"])
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{stderr}");
        assert!(stderr.contains("paseo workspace archive wks_extra"), "{stderr}");
        assert!(stderr.contains("also archives the agents"), "{stderr}");
        assert!(!stderr.contains("archive wks_seen"), "{stderr}");
    }

    #[test]
    fn a_workspace_left_by_a_timed_out_create_is_used_by_the_next_ensure() {
        let (_tmp, main, wt) = fixture();
        let fake = FakePaseo::default();
        fake.create_times_out.store(true, std::sync::atomic::Ordering::SeqCst);
        assert!(ensure_and_record(&fake, &main, &wt).unwrap_err().contains("timed out"));
        let left = fake.stored();
        assert_eq!(left.len(), 1);
        assert_eq!(ensure_and_record(&fake, &main, &wt).unwrap(), left[0].0);
        assert_eq!(fake.stored(), left);
        assert_eq!(recorded_for_dir(&main, &wt).as_ref(), Some(&left[0].0));
    }

    #[test]
    fn a_second_caller_waits_for_a_running_create_and_shares_its_workspace() {
        let (_tmp, main, wt) = checkout_without_a_record();
        let (fake, entered, opener) = FakePaseo::gated();
        let (first, second, creates_while_held) = std::thread::scope(|s| {
            let first = s.spawn(|| ensure_and_record(&fake, &main, &wt));
            entered.recv().unwrap();
            let second = s.spawn(|| ensure_and_record(&fake, &main, &wt));
            std::thread::sleep(Duration::from_millis(400));
            let creates = fake.ran("create");
            opener.send(()).unwrap();
            (first.join().unwrap(), second.join().unwrap(), creates)
        });
        assert_eq!(creates_while_held, 1);
        assert_eq!(first.unwrap(), second.unwrap());
        assert_eq!(fake.stored().len(), 1);
    }

    #[test]
    #[ignore = "waits the full lock budget of about 45 seconds"]
    fn a_run_that_never_gets_the_lock_says_to_run_again_and_creates_nothing() {
        let (_tmp, main, wt) = checkout_without_a_record();
        let (fake, entered, opener) = FakePaseo::gated();
        let (blocked, creates_while_held) = std::thread::scope(|s| {
            let holder = s.spawn(|| ensure_and_record(&fake, &main, &wt));
            entered.recv().unwrap();
            let blocked = s.spawn(|| {
                paseo::set_inside_paseo_for_test(true);
                crate::herding::run::resolve_paseo_workspace(&fake, &main, &wt)
            });
            let blocked = blocked.join().unwrap();
            let creates = fake.ran("create");
            opener.send(()).unwrap();
            holder.join().unwrap().unwrap();
            (blocked, creates)
        });
        let message = blocked.unwrap_err();
        assert!(message.contains("FIX: run the command again"), "{message}");
        assert!(!message.contains("paseo workspace create"), "{message}");
        assert_eq!(creates_while_held, 1);
        assert_eq!(fake.stored().len(), 1);
    }
}
