use super::*;
use crate::config_layers::Layer;
use crate::verbs::reservations::js_trim;
use crate::verbs::verdict::policy::{self, Mode};
use crate::verbs::verdict::{object as unclear_object, open_duties, standing, Standing};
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
        Sight::Planned { standing, .. } if !standing.unclear.is_empty() => {
            format!("{}; then run bee verdict decide --request-id {}", standing.unclear.join("; "), standing.request_id)
        }
        Sight::Planned { standing, .. } if standing.reasons.iter().any(|reason| reason == crate::verbs::verdict::fields::R_TARGET_UNREADABLE) => {
            format!("see bee verdict report --request-id {}; a second submit of the same build stores nothing", standing.request_id)
        }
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
    let identity = worktree_root.join(".bee").join("runtime").join("worktree-identity.json");
    if let Err(why) = unclear_object(&identity) {
        let why = format!("{} {why}; a person repairs or removes it", identity.display());
        return (unresolved, Sight::Blind { head: head_of(&worktree_root), why });
    }
    let feature = resolve_worktree_feature(&worktree_root).feature;
    let Some(head) = head_of(&worktree_root) else {
        return (feature.unwrap_or(unresolved), Sight::Blind { head: None, why: format!("the head of worktree {id} cannot be read") });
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

fn head_of(root: &Path) -> Option<String> {
    let out = run_git(root, &["rev-parse", "HEAD"]);
    match (out.status, out.stdout) {
        (Some(0), Some(head)) => Some(js_trim(&head).to_string()),
        _ => None,
    }
}

fn duty_line(main_root: &Path, id: &str) -> Option<String> {
    let worktree = resolve_worktree_by_id(main_root, id).filter(|r| r.exists())?;
    let (base, head) = (head_of(main_root)?, head_of(&worktree)?);
    let open = open_duties(main_root, &base, &head);
    (!open.is_empty()).then(|| format!("worktree merge: {} open duty(ies) of the feature map: {} — bee verify affected --base {base}", open.len(), open.join(", ")))
}

fn config_is_clear(main_root: &Path) -> Result<(), String> {
    let global = crate::config_layers::global_config_dir();
    for layer in [Layer::Global, Layer::Tracked, Layer::Local] {
        let Some(file) = layer.path(main_root, global.as_deref()) else { continue };
        if let Err(why) = unclear_object(&file) {
            let shown = crate::path_identity::strip_root_lexical(&file, main_root).map_or_else(|| file.display().to_string(), |inside| format!("{} of the main checkout", inside.display()));
            return Err(format!("[WORKTREE_MERGE_ACCEPTANCE] bee cannot read {shown}, so it does not know the acceptance mode: it {why}. FIX: repair the file, then merge again"));
        }
    }
    Ok(())
}

pub(crate) fn check(main_root: &Path, id: &str, old: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
    config_is_clear(main_root)?;
    let mode = policy::mode_from_config(&crate::state::read_config_value(main_root)).map_err(|why| format!("[WORKTREE_MERGE_ACCEPTANCE] {why}"))?;
    if mode == Mode::Off {
        if let Some(line) = duty_line(main_root, id) {
            eprintln!("{line}");
        }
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
