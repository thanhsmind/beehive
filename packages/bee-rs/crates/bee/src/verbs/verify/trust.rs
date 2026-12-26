use super::plan::State;
use super::{add_items, assemble, config_of, duty_identity, At, Assembled, Checkout, Knowledge, Report, Tree};
use crate::verbs::verdict;
use std::collections::BTreeSet;
use std::path::Path;

pub(super) fn add(work: &Path, store: &Path, report: &mut Report) -> Result<Option<String>, String> {
    let Some(commit) = report.commit.clone() else { return Ok(Some("the checkout has no commit".to_string())) };
    let trusted = verdict::trusted_base(store, &commit);
    let bases = match trusted.bases {
        Ok(bases) => bases,
        Err(why) => return Ok(Some(why)),
    };
    let checkout = Checkout { root: work };
    let config = config_of(work).map_err(|refusal| refusal.message)?;
    for base in &bases {
        let mut changed: BTreeSet<String> = checkout.changed(base, true)?.1.into_iter().collect();
        let Some(recorded) = verdict::changed_files(work, base, &commit) else {
            return Ok(Some(format!("the files that changed since {base} cannot be read")));
        };
        changed.extend(recorded);
        let changed: Vec<String> = changed.into_iter().collect();
        let at = At { tree: Tree::Commit(commit.clone()), base: Some(base), drafted: None };
        let Assembled { planned, few_checks, .. } = assemble(&checkout, &at, report.kind, &changed, &config, Knowledge::Decisions);
        add_items(&mut report.planned, planned.planned);
        add_items(&mut report.deferred, planned.deferred);
        for gap in planned.gaps {
            if !report.map.gaps.contains(&gap) {
                report.map.gaps.push(gap);
            }
        }
        for what in few_checks {
            if !report.few_checks.contains(&what) {
                report.few_checks.push(what);
            }
        }
    }
    let due: BTreeSet<String> = report.planned.iter().map(duty_identity).collect();
    report.deferred.retain(|item| !matches!(item.state, State::Deferred(_)) || !due.contains(&duty_identity(item)));
    if matches!(report.map.state, super::MapState::Ok) && !report.map.gaps.is_empty() {
        report.map.state = super::MapState::Gaps;
    }
    report.trusted_base = bases;
    Ok(None)
}
