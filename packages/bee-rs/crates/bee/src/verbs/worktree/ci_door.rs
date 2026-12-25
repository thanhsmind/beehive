use super::*;
use crate::verbs::ci_group::{self, MergeMode, Report};
use crate::verbs::reservations::js_trim;
use std::path::Path;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Decision {
    Skip,
    Record(String),
    Refuse(String),
}

pub(crate) fn decide(mode: MergeMode, id: &str, head: &str, verdict: &Result<Report, String>) -> Decision {
    match (mode, verdict) {
        (MergeMode::Off, _) => Decision::Skip,
        (MergeMode::Observe, Ok(report)) => Decision::Record(format!(
            "ci observe: {} for {head} ({})",
            report.overall.as_str(),
            report.rows.iter().map(|r| format!("{} {}", r.name, r.verdict.as_str())).collect::<Vec<_>>().join(", ")
        )),
        (MergeMode::Observe, Err(why)) => Decision::Record(format!("ci observe: unknown for {head} ({why})")),
        (MergeMode::Enforce, Ok(report)) if report.overall == ci_group::Overall::Pass => Decision::Record(format!("ci enforce: pass for {head}")),
        (MergeMode::Enforce, Ok(report)) => Decision::Refuse(format!(
            "[WORKTREE_MERGE_CI_{}] worktree {id}'s head {head} is not green on the required workflows ({}) and config ci.merge_mode is \"enforce\". FIX: push the branch, wait for {} to pass on exactly {head} (check with: bee ci check --sha {head}), then merge again — or set ci.merge_mode to observe or off",
            report.overall.as_str().to_uppercase(),
            report.failing().join(", "),
            report.required.join(" and ")
        )),
        (MergeMode::Enforce, Err(why)) => Decision::Refuse(format!(
            "[WORKTREE_MERGE_CI_UNKNOWN] worktree {id}'s head {head} has no readable CI verdict ({why}) and config ci.merge_mode is \"enforce\". FIX: make `gh run list` work here (gh auth login), push the branch and wait for the required workflows, then merge again — or set ci.merge_mode to observe or off"
        )),
    }
}

pub(crate) fn check(main_root: &Path, id: &str) -> Result<(), String> {
    let config = crate::state::read_config_value(main_root);
    let mode = ci_group::merge_mode_from_config(&config)?;
    if mode == MergeMode::Off {
        return Ok(());
    }
    let Some(worktree_root) = resolve_worktree_by_id(main_root, id).filter(|r| r.exists()) else {
        return Ok(());
    };
    let out = run_git(&worktree_root, &["rev-parse", "HEAD"]);
    let head = match (out.status, out.stdout) {
        (Some(0), Some(h)) => js_trim(&h).to_string(),
        _ => return Ok(()),
    };
    let verdict = ci_group::required_from_config(&config).and_then(|required| ci_group::check_sha(main_root, &head, &required));
    match decide(mode, id, &head, &verdict) {
        Decision::Skip => Ok(()),
        Decision::Refuse(message) => Err(message),
        Decision::Record(note) => {
            let feature = resolve_worktree_feature(&worktree_root).feature.unwrap_or_else(|| "(unresolved)".to_string());
            crate::audit::append(main_root, "merge", &feature, None, &note, "worktree merge", None)
                .map(|_| ())
                .map_err(|e| format!("could not write the merge audit row: {e}"))
        }
    }
}
