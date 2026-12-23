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
}
