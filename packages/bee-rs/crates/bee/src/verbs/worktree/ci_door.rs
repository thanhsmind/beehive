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
        (MergeMode::Observe, Ok(report)) if report.fixture => Decision::Record(format!("ci observe: fixture for {head}, not counted as pass")),
        (MergeMode::Enforce, Ok(report)) if report.fixture => Decision::Refuse(format!(
            "[WORKTREE_MERGE_CI_FIXTURE] worktree {id}'s head {head} has only a fixture CI report (source: fixture), which never counts as pass at the merge door and config ci.merge_mode is \"enforce\". FIX: unset the CI runs file environment variable, push the branch, wait for {} to pass on exactly {head} (check with: bee ci check --sha {head}), then merge again",
            report.required.join(" and ")
        )),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::verbs::ci_group::{evaluate, Run};

    const HEAD: &str = "abc123";

    fn fixture_report(conclusion: &str) -> Result<Report, String> {
        report(conclusion).map(|mut r| {
            r.fixture = true;
            r
        })
    }

    fn report(conclusion: &str) -> Result<Report, String> {
        let runs = vec![
            Run { name: "CI".into(), head_sha: HEAD.into(), status: "completed".into(), conclusion: conclusion.into(), database_id: 1, event: "push".into() },
            Run { name: "Windows".into(), head_sha: HEAD.into(), status: "completed".into(), conclusion: "success".into(), database_id: 2, event: "push".into() },
        ];
        Ok(evaluate(HEAD, &["CI".to_string(), "Windows".to_string()], &runs))
    }

    #[test]
    fn ci_check_merge_off_never_looks_and_never_refuses() {
        assert_eq!(decide(MergeMode::Off, "w1", HEAD, &report("failure")), Decision::Skip);
        assert_eq!(decide(MergeMode::Off, "w1", HEAD, &Err("no gh".into())), Decision::Skip);
    }

    #[test]
    fn ci_check_merge_observe_records_and_never_refuses() {
        for verdict in [report("success"), report("failure"), report("cancelled"), Err("no gh".to_string())] {
            assert!(matches!(decide(MergeMode::Observe, "w1", HEAD, &verdict), Decision::Record(_)));
        }
        let Decision::Record(note) = decide(MergeMode::Observe, "w1", HEAD, &report("failure")) else { panic!() };
        assert!(note.contains("fail") && note.contains("CI red"), "{note}");
    }

    #[test]
    fn ci_check_merge_enforce_passes_only_on_pass() {
        assert!(matches!(decide(MergeMode::Enforce, "w1", HEAD, &report("success")), Decision::Record(_)));
        for verdict in [report("failure"), report("cancelled"), report("timed_out")] {
            let Decision::Refuse(message) = decide(MergeMode::Enforce, "w1", HEAD, &verdict) else { panic!("must refuse") };
            assert!(message.contains("FIX:") && message.contains(HEAD), "{message}");
        }
    }

    #[test]
    fn ci_check_merge_enforce_refuses_when_the_verdict_cannot_be_read() {
        let Decision::Refuse(message) = decide(MergeMode::Enforce, "w1", HEAD, &Err("gh missing".into())) else { panic!("must refuse") };
        assert!(message.contains("FIX:") && message.contains("gh missing"), "{message}");
    }

    #[test]
    fn ci_check_merge_a_fixture_report_never_passes_enforce_and_is_recorded_as_fixture_in_observe() {
        let Decision::Refuse(message) = decide(MergeMode::Enforce, "w1", HEAD, &fixture_report("success")) else { panic!("a fixture pass must refuse") };
        assert!(message.contains("FIX:") && message.contains("fixture") && message.contains(HEAD), "{message}");
        let Decision::Record(note) = decide(MergeMode::Observe, "w1", HEAD, &fixture_report("success")) else { panic!("observe records") };
        assert!(note.contains("fixture") && note.contains("not counted as pass") && !note.contains("pass for"), "{note}");
        assert_eq!(decide(MergeMode::Off, "w1", HEAD, &fixture_report("success")), Decision::Skip);
    }

    #[test]
    fn ci_check_merge_a_github_report_still_passes_enforce() {
        assert_eq!(decide(MergeMode::Enforce, "w1", HEAD, &report("success")), Decision::Record(format!("ci enforce: pass for {HEAD}")));
    }

    #[test]
    fn ci_check_merge_door_off_by_default_without_config() {
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(check(tmp.path(), "w1"), Ok(()));
    }
}
