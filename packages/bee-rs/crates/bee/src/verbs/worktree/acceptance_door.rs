use super::*;
use crate::verbs::reservations::js_trim;
use crate::verbs::verdict::policy::{self, Mode};
use crate::verbs::verdict::{standing, Standing};
use std::path::Path;

pub(crate) enum Sight {
    Planned { head: String, standing: Standing },
    NoPlan { head: String, feature: String },
    Blind { head: Option<String>, why: String },
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Decision {
    Skip,
    Observed { row: String, line: String },
    Passed(String),
    Refused(String),
}

struct Reading<'a> {
    verified: bool,
    head: &'a str,
    verification: &'a str,
    reasons: Vec<String>,
}

fn reading(sight: &Sight) -> Reading<'_> {
    match sight {
        Sight::Planned { head, standing } => {
            let same_build = standing.revision.as_deref() == Some(head.as_str());
            let mut reasons = standing.reasons.clone();
            if !same_build && standing.revision.is_some() {
                reasons.push(crate::verbs::verdict::fields::R_WRONG_REVISION.to_string());
            }
            let verification = if same_build { standing.verification.as_str() } else { "unverified" };
            Reading { verified: verification == "verified", head, verification, reasons }
        }
        Sight::NoPlan { head, feature } => Reading { verified: false, head, verification: "unverified", reasons: vec![format!("no acceptance plan for feature {feature}")] },
        Sight::Blind { head, why } => Reading { verified: false, head: head.as_deref().unwrap_or("(unknown head)"), verification: "unknown", reasons: vec![why.clone()] },
    }
}

fn old_doors(result: &Result<(), String>) -> String {
    match result {
        Ok(()) => "old doors passed".to_string(),
        Err(message) => format!("old doors refused: {}", message.lines().next().unwrap_or_default().chars().take(200).collect::<String>()),
    }
}

pub(crate) fn decide(mode: Mode, id: &str, sight: &Sight, old: &Result<(), String>) -> Decision {
    if mode == Mode::Off {
        return Decision::Skip;
    }
    let Reading { verified, head, verification, reasons } = reading(sight);
    let reasons = if reasons.is_empty() { "none".to_string() } else { reasons.join(", ") };
    let summary = format!("{verification} for {head} (reasons: {reasons})");
    if mode == Mode::Observe {
        let would = if verified { "would pass" } else { "would block" };
        let report = match sight {
            Sight::Planned { standing, .. } => format!("; see: bee verdict report --request-id {}", standing.request_id),
            Sight::NoPlan { .. } | Sight::Blind { .. } => String::new(),
        };
        return Decision::Observed {
            row: format!("acceptance observe: {summary}; {}", old_doors(old)),
            line: format!("acceptance observe: {would}: {summary}{report}"),
        };
    }
    if verified {
        return Decision::Passed(format!("acceptance enforce: {summary}"));
    }
    let fix = match sight {
        Sight::Planned { standing, .. } => {
            let request = &standing.request_id;
            format!("run bee verdict submit --request-id {request} --revision {head} --worker <name>, then bee verdict run --request-id {request} and bee verdict decide --request-id {request} (bee verdict report --request-id {request} says what is left)")
        }
        Sight::NoPlan { feature, .. } => format!("lock a plan whose feature is {feature} with bee verdict plan lock --file <plan>, then submit, run and decide it"),
        Sight::Blind { .. } => "repair what the reason names".to_string(),
    };
    Decision::Refused(format!(
        "[WORKTREE_MERGE_ACCEPTANCE] worktree {id} has no verified verdict on its head: {summary} and config acceptance.mode is \"enforce\". FIX: {fix}, then merge again — or the owner sets acceptance.mode to observe or off"
    ))
}

fn look(main_root: &Path, id: &str) -> (String, Sight) {
    let unresolved = "(unresolved)".to_string();
    let Some(worktree_root) = resolve_worktree_by_id(main_root, id).filter(|r| r.exists()) else {
        return (unresolved, Sight::Blind { head: None, why: format!("the worktree {id} cannot be read") });
    };
    let feature = resolve_worktree_feature(&worktree_root).feature;
    let out = run_git(&worktree_root, &["rev-parse", "HEAD"]);
    let head = match (out.status, out.stdout) {
        (Some(0), Some(h)) => js_trim(&h).to_string(),
        _ => return (feature.unwrap_or(unresolved), Sight::Blind { head: None, why: format!("the head of worktree {id} cannot be read") }),
    };
    let Some(feature) = feature else {
        return (unresolved, Sight::Blind { head: Some(head), why: format!("the feature of worktree {id} cannot be read") });
    };
    let sight = match standing(main_root, &feature) {
        Ok(Some(standing)) => Sight::Planned { head, standing },
        Ok(None) => Sight::NoPlan { head, feature: feature.clone() },
        Err(why) => Sight::Blind { head: Some(head), why },
    };
    (feature, sight)
}

fn append(main_root: &Path, feature: &str, row: &str) -> Result<(), String> {
    crate::audit::append(main_root, "merge", feature, None, row, "worktree merge", None)
        .map(|_| ())
        .map_err(|e| format!("could not write the merge audit row: {e}"))
}

pub(crate) fn check(main_root: &Path, id: &str, old: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
    let mode = policy::mode_from_config(&crate::state::read_config_value(main_root)).map_err(|why| format!("[WORKTREE_MERGE_ACCEPTANCE] {why}"))?;
    if mode == Mode::Off {
        return old();
    }
    let before = (mode == Mode::Observe).then(|| look(main_root, id));
    let result = old();
    if mode == Mode::Enforce && result.is_err() {
        return result;
    }
    let (feature, sight) = before.unwrap_or_else(|| look(main_root, id));
    match decide(mode, id, &sight, &result) {
        Decision::Skip => result,
        Decision::Observed { row, line } => {
            if let Err(why) = append(main_root, &feature, &row) {
                eprintln!("warning: {why}");
            }
            eprintln!("{line}");
            result
        }
        Decision::Passed(row) => append(main_root, &feature, &row),
        Decision::Refused(message) => Err(message),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = "abc123";

    fn planned(verification: &str, revision: &str) -> Sight {
        let standing = Standing { request_id: "r1".into(), verification: verification.into(), revision: Some(revision.into()), reasons: Vec::new() };
        Sight::Planned { head: HEAD.into(), standing }
    }

    fn project(mode: &str) -> tempfile::TempDir {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir(tmp.path().join(".bee")).unwrap();
        std::fs::write(tmp.path().join(".bee/config.json"), format!("{{\"acceptance\":{{\"mode\":\"{mode}\"}}}}")).unwrap();
        tmp
    }

    #[test]
    fn acceptance_merge_enforce_passes_only_on_a_verified_exact_head() {
        assert!(matches!(decide(Mode::Enforce, "w1", &planned("verified", HEAD), &Ok(())), Decision::Passed(_)));
        for sight in [planned("verified", "def456"), planned("rejected", HEAD), planned("unverified", HEAD)] {
            let Decision::Refused(message) = decide(Mode::Enforce, "w1", &sight, &Ok(())) else { panic!("must refuse") };
            assert!(message.starts_with("[WORKTREE_MERGE_ACCEPTANCE]") && message.contains(HEAD), "{message}");
        }
    }

    #[test]
    fn acceptance_merge_a_failed_audit_write_never_stops_observe() {
        let tmp = project("observe");
        std::fs::create_dir(tmp.path().join(".bee/audit.jsonl")).unwrap();
        assert_eq!(check(tmp.path(), "w1", || Ok(())), Ok(()));
        assert_eq!(check(tmp.path(), "w1", || Err("old".into())), Err("old".to_string()));
    }

    #[test]
    fn acceptance_merge_enforce_refuses_what_it_cannot_read() {
        let tmp = project("enforce");
        let refused = check(tmp.path(), "w1", || Ok(())).unwrap_err();
        assert!(refused.contains("cannot be read"), "{refused}");
        std::fs::write(tmp.path().join(".bee/verdict-events.jsonl"), "<<<<<<< ours\n").unwrap();
        assert!(standing(tmp.path(), "f").is_err());
    }
}
