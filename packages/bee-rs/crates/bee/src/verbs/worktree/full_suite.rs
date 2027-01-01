use super::*;
use crate::state::read_config_raw;
use crate::verbs::reservations::js_trim;
use crate::verbs::test_impact::{changed_files, input_globs, select, Selection};
use crate::verbs::test_inputs::{changed_inputs, is_input};
use serde_json::Value;
use std::path::Path;

const RECORD_RELATIVE: &str = ".bee/logs/test-results.json";

fn git_ok(cwd: &Path, args: &[&str]) -> Option<String> {
    let out = run_git(cwd, args);
    if out.status != Some(0) {
        return None;
    }
    Some(out.stdout.unwrap_or_default())
}

fn first_input_path<'a>(paths: &'a [String], impact: &[String]) -> Option<&'a str> {
    paths.iter().map(String::as_str).find(|f| is_input(f, impact))
}

fn unproven_content(main_root: &Path, worktree_root: &Path, record: &Value, worktree_head: &str) -> Option<String> {
    let field = |name: &str| record.get(name).and_then(Value::as_str).filter(|v| !v.is_empty());
    let (Some(checkout), Some(tree), Some(changed)) =
        (field("checkout"), field("inputs_tree"), record.get("inputs_changed").and_then(Value::as_array))
    else {
        return Some("has a bee test record that does not name the checkout and the content that ran".to_string());
    };
    if !worktree_root.canonicalize().is_ok_and(|root| root == Path::new(checkout)) {
        return Some(format!("has a bee test record of another checkout ({checkout})"));
    }
    if !changed.is_empty() {
        return Some("has a bee test record whose inputs changed during the run".to_string());
    }
    let mut impact = input_globs(&read_config_raw(main_root));
    impact.extend(input_globs(&read_config_raw(worktree_root)));
    let differing = changed_inputs(worktree_root, tree, worktree_head, &impact).and_then(|mut paths| {
        paths.extend(changed_inputs(worktree_root, worktree_head, tree, &impact)?);
        Ok(paths)
    });
    match differing {
        Ok(paths) => paths
            .first()
            .map(|path| format!("has a bee test record older than a later code change ({path})")),
        Err(cause) => Some(format!("has a bee test record whose content cannot be compared: {cause}")),
    }
}

enum Need {
    Affected(Vec<String>),
    Full(String),
}

struct Demand {
    need: Need,
    base: Option<String>,
    files: Vec<String>,
}

fn selection(config: &serde_json::Map<String, Value>, declared: &[String], files: &[String]) -> Selection {
    if config.get("test_impact").is_none_or(Value::is_null) && first_input_path(files, &[]).is_none() {
        return Selection::Nothing;
    }
    select(config, declared, files)
}

pub(crate) fn merge_asks_test_record(main_root: &Path, files: &[String]) -> bool {
    crate::verbs::test_runner::declared_test_commands(main_root).is_some_and(|declared| {
        !matches!(selection(&read_config_raw(main_root), &declared, files), Selection::Nothing)
    })
}

fn demand(main_root: &Path, worktree_root: &Path, declared: &[String]) -> Result<Option<Demand>, String> {
    let config = read_config_raw(main_root);
    let mapped = config.get("test_impact").is_some_and(|m| !m.is_null());
    let change = git_ok(main_root, &["rev-parse", "HEAD"])
        .ok_or_else(|| "the HEAD of the main checkout cannot be read".to_string())
        .and_then(|head| changed_files(worktree_root, js_trim(&head), true));
    let change = match change {
        Ok(change) => change,
        Err(cause) if mapped => {
            return Ok(Some(Demand {
                need: Need::Full(format!("the diff cannot be read: {cause}")),
                base: None,
                files: Vec::new(),
            }))
        }
        Err(cause) => return Err(cause),
    };
    let need = match selection(&config, declared, &change.files) {
        Selection::Nothing => return Ok(None),
        Selection::Affected { commands } => Need::Affected(commands),
        Selection::Full { reason } => Need::Full(reason),
    };
    Ok(Some(Demand { need, base: Some(change.base), files: change.files }))
}

fn fix_command(worktree_root: &Path, declared: &[String], demand: &Demand) -> String {
    let local = select(&read_config_raw(worktree_root), declared, &demand.files);
    match (&demand.need, &demand.base, local) {
        (Need::Affected(needed), Some(base), Selection::Affected { commands })
            if needed.iter().all(|c| commands.contains(c)) =>
        {
            format!("bee test --affected --base {base}")
        }
        _ => "bee test".to_string(),
    }
}

fn verdict(
    main_root: &Path,
    worktree_root: &Path,
    declared: &[String],
    need: &Need,
    worktree_head: &str,
) -> Option<(&'static str, String)> {
    let record: Value = match std::fs::read_to_string(worktree_root.join(RECORD_RELATIVE))
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
    {
        Some(v) => v,
        None => {
            return Some((
                "WORKTREE_MERGE_FULL_SUITE_MISSING",
                format!("has no readable bee test record at {RECORD_RELATIVE}"),
            ))
        }
    };
    if record.get("green") != Some(&Value::Bool(true)) {
        return Some((
            "WORKTREE_MERGE_FULL_SUITE_RED",
            "has a bee test record that is not green".to_string(),
        ));
    }
    let recorded: Vec<&str> = record
        .get("commands")
        .and_then(Value::as_array)
        .map(|c| c.iter().filter_map(|e| e.get("command").and_then(Value::as_str)).collect())
        .unwrap_or_default();
    let full_scope = record.get("scope").is_none_or(|s| s == "full");
    let declared_ran = recorded == declared.iter().map(String::as_str).collect::<Vec<_>>();
    match need {
        Need::Full(why) if !full_scope => {
            return Some((
                "WORKTREE_MERGE_FULL_SUITE_STALE",
                format!("has a bee test record of the affected tests only, and this diff needs the full suite ({why})"),
            ))
        }
        Need::Full(_) if !declared_ran => {
            return Some((
                "WORKTREE_MERGE_FULL_SUITE_STALE",
                "has a bee test record taken for a different commands.test".to_string(),
            ))
        }
        Need::Affected(selected) if !(full_scope && declared_ran) => {
            let missed: Vec<&str> = selected.iter().map(String::as_str).filter(|c| !recorded.contains(c)).collect();
            if !missed.is_empty() {
                return Some((
                    "WORKTREE_MERGE_FULL_SUITE_STALE",
                    format!("has a bee test record that misses these selected commands: {}", missed.join("; ")),
                ));
            }
        }
        _ => {}
    }
    unproven_content(main_root, worktree_root, &record, worktree_head)
        .map(|reason| ("WORKTREE_MERGE_FULL_SUITE_STALE", reason))
}

pub(crate) fn proof_facts(main_root: &Path, worktree_root: Option<&Path>) -> Value {
    let worktree_root = worktree_root.filter(|r| r.exists());
    let head = worktree_root
        .and_then(|r| git_ok(r, &["rev-parse", "HEAD"]))
        .map(|h| js_trim(&h).to_string())
        .filter(|h| !h.is_empty());
    let dirty = worktree_root
        .and_then(|r| git_ok(r, &["status", "--porcelain", "--", ".", ":(exclude).bee"]))
        .map(|listing| !js_trim(&listing).is_empty());
    let record_path = worktree_root.map(|r| r.join(RECORD_RELATIVE));
    let record: Result<Option<Value>, ()> = match record_path.as_deref().map(std::fs::read_to_string) {
        Some(Ok(raw)) => serde_json::from_str(&raw).map(Some).map_err(|_| ()),
        Some(Err(e)) if e.kind() != std::io::ErrorKind::NotFound => Err(()),
        _ => Ok(None),
    };
    let proof = record.as_ref().ok().and_then(Option::as_ref);
    let (state, reason) = proof_state(main_root, worktree_root, head.as_deref(), record.is_ok());
    serde_json::json!({
        "state": state,
        "head": head,
        "proof_head": proof.and_then(|r| r.get("head")).and_then(Value::as_str),
        "scope": proof.map(|r| r.get("scope").and_then(Value::as_str).unwrap_or("full")),
        "reason": reason,
        "dirty": dirty,
        "record_path": record_path.as_deref().map(p),
    })
}

fn proof_state(
    main_root: &Path,
    worktree_root: Option<&Path>,
    head: Option<&str>,
    record_readable: bool,
) -> (&'static str, String) {
    let Some(worktree_root) = worktree_root else {
        return ("unknown", "the worktree cannot be found".to_string());
    };
    let Some(declared) = crate::verbs::test_runner::declared_test_commands(main_root) else {
        return ("not_required", "the project declares no test command".to_string());
    };
    let Some(head) = head else {
        return ("unknown", "the HEAD of the worktree cannot be read".to_string());
    };
    let demand = match demand(main_root, worktree_root, &declared) {
        Ok(Some(demand)) if demand.base.is_some() => demand,
        Ok(Some(_)) => return ("unknown", "the diff of the worktree cannot be read".to_string()),
        Ok(None) => return ("not_required", "the diff asks for no test record".to_string()),
        Err(cause) => return ("unknown", format!("the diff of the worktree cannot be read: {cause}")),
    };
    if !record_readable {
        return ("unknown", format!("{RECORD_RELATIVE} exists and cannot be read"));
    }
    match verdict(main_root, worktree_root, &declared, &demand.need, head) {
        None => ("fresh", "the record is green and no code changed after it".to_string()),
        Some((code, reason)) => {
            let state = match code {
                "WORKTREE_MERGE_FULL_SUITE_MISSING" => "missing",
                "WORKTREE_MERGE_FULL_SUITE_RED" => "red",
                _ => "old",
            };
            (state, format!("the worktree {reason}"))
        }
    }
}

pub(crate) fn check(main_root: &Path, id: &str, waiver: Option<&str>) -> Result<(), String> {
    let Some(declared) = crate::verbs::test_runner::declared_test_commands(main_root) else {
        return Ok(());
    };
    let Some(worktree_root) = resolve_worktree_by_id(main_root, id).filter(|r| r.exists()) else {
        return Ok(());
    };
    let unreadable = |what: String| {
        (
            "WORKTREE_MERGE_FULL_SUITE_STALE",
            format!("has {what}"),
            "has content that cannot be checked".to_string(),
            "bee test".to_string(),
        )
    };
    let head = git_ok(&worktree_root, &["rev-parse", "HEAD"]).map(|h| js_trim(&h).to_string());
    let refusal = match head.map(|head| (demand(main_root, &worktree_root, &declared), head)) {
        None => Some(unreadable("a HEAD that cannot be read".to_string())),
        Some((Err(cause), _)) => Some(unreadable(format!("a diff that cannot be read: {cause}"))),
        Some((Ok(None), _)) => None,
        Some((Ok(Some(demand)), _)) if demand.base.is_none() => {
            Some(unreadable("a diff that cannot be read".to_string()))
        }
        Some((Ok(Some(demand)), head)) => {
            verdict(main_root, &worktree_root, &declared, &demand.need, &head).map(|(code, reason)| {
                let impact = input_globs(&read_config_raw(main_root));
                let shown = first_input_path(&demand.files, &impact).or_else(|| demand.files.first().map(String::as_str));
                let changes = match shown {
                    Some(path) => format!("changes code ({path})"),
                    None => "has an empty diff".to_string(),
                };
                (code, reason, changes, fix_command(&worktree_root, &declared, &demand))
            })
        }
    };
    let Some((code, reason, changes, command)) = refusal else {
        return Ok(());
    };
    let feature = resolve_worktree_feature(&worktree_root)
        .feature
        .unwrap_or_else(|| "(unresolved)".to_string());
    if let Some(reason_given) = waiver {
        crate::audit::append(
            main_root,
            "merge",
            &feature,
            None,
            &format!("full-suite waiver: {reason_given}"),
            "worktree merge",
            None,
        )
        .map_err(|e| format!("could not write the merge audit row: {e}"))?;
        return Ok(());
    }
    Err(format!(
        "[{code}] worktree {id}'s feature \"{feature}\" {changes} and {reason} — the affected tests run once per feature, or the full suite when the project has no test_impact map, and \"bee worktree merge\" refuses until that run is recorded green on this code. FIX: run {command} in {}, then merge again (or pass --full-suite-waiver \"<reason>\")",
        p(&worktree_root)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::verbs::test_inputs::content_tree;
    use crate::verbs::test_inputs::tests::{git, repo, write};

    fn door(root: &Path, record: &Value) -> Option<&'static str> {
        write(root, RECORD_RELATIVE, &record.to_string());
        let head = git(root, &["rev-parse", "HEAD"]);
        verdict(root, root, &["t".to_string()], &Need::Full("why".to_string()), &head).map(|(code, _)| code)
    }

    #[test]
    fn test_inputs_the_door_takes_only_the_content_that_ran_in_this_checkout() {
        let dir = repo(&[("a.rs", "one"), (".gitignore", ".bee/logs/\n")]);
        let root = dir.path();
        let head = git(root, &["rev-parse", "HEAD"]);
        write(root, "a.rs", "two");
        let record = serde_json::json!({
            "green": true,
            "head": head,
            "commands": [{"command": "t"}],
            "checkout": root.canonicalize().unwrap(),
            "inputs_tree": content_tree(root).unwrap(),
            "inputs_changed": [],
        });
        let stale = Some("WORKTREE_MERGE_FULL_SUITE_STALE");
        assert_eq!(door(root, &record), stale);

        git(root, &["commit", "-qam", "two"]);
        assert_eq!(door(root, &record), None);

        for (field, value) in [("checkout", "/elsewhere"), ("inputs_tree", "0000000000000000000000000000000000000000")] {
            let mut wrong = record.clone();
            wrong[field] = Value::from(value);
            assert_eq!(door(root, &wrong), stale, "{field}");
        }
        let mut old = record.clone();
        old.as_object_mut().unwrap().remove("inputs_tree");
        assert_eq!(door(root, &old), stale);
    }
}
