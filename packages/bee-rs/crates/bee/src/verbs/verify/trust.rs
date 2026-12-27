use super::plan::State;
use super::{add_items, assemble, config_of, duty_identity, At, Assembled, Checkout, Report, Stage, Tree};
use crate::verbs::verdict;
use std::collections::BTreeSet;
use std::path::Path;

pub(super) fn add(work: &Path, store: &Path, report: &mut Report) -> Result<Option<String>, String> {
    let Some(commit) = report.commit.clone() else { return Ok(Some("the checkout has no commit".to_string())) };
    let trusted = verdict::trusted_base(store, &commit);
    report.default_bases = trusted.default_bases();
    let bases = trusted.bases;
    let checkout = Checkout::new(work);
    let config = config_of(work).map_err(|refusal| refusal.message)?;
    for base in &bases {
        let found = checkout.changed(base, true).ok();
        let recorded = verdict::changed_files(work, base, &commit);
        if found.is_none() || recorded.is_none() {
            checkout.cannot_read(format!("git cannot read the files that changed between {base} and {commit}"));
        }
        let mut changed: BTreeSet<String> = found.map(|(_, files)| files).into_iter().flatten().collect();
        changed.extend(recorded.into_iter().flatten());
        let changed: Vec<String> = changed.into_iter().collect();
        let at = At { tree: Tree::Commit(commit.clone()), base: Some(base), drafted: None };
        let Assembled { planned, few_checks, .. } = assemble(&checkout, &at, report.kind, &changed, &config);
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
    for what in checkout.unread() {
        if !report.unread.contains(&what) {
            report.unread.push(what);
        }
    }
    let proves_it_works_only = report.kind == Stage::Full && trusted.held_by_default;
    Ok(trusted.missing.filter(|_| !proves_it_works_only))
}
