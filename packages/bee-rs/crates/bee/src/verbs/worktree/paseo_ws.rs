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
