// bee cells dissent — a dispatched worker's recorded disagreement with the
// cell it was handed — and bee cells dissent-verdict, the orchestrator's
// obligated answer to it (slp-dissent-stop-and-ask, decisions 4b7aa303 and
// a2affcba). The question and its answer live in ONE module because they
// share one record: the second half's header sits above `DISSENT_VERDICTS`.
//
// WHY A VERB AND NOT PROSE. A worker that disagrees today can only say so in
// its `[BLOCKED]` report, which is prose the orchestrator may summarize away.
// 4b7aa303 gives that voice teeth: the disagreement is a RECORD — target,
// claim, alternative, severity — that the close and merge doors can refuse on
// until the orchestrator answers it. This module writes the record and, at
// `blocker` severity, arms the tooth.
//
// THE NAME. a2affcba forbids reusing `bee cells escalate`, which means MODEL
// TIER and keeps that meaning. `dissent` is its own verb in the same group.
//
// THREE THINGS BEYOND THE PLAIN WRITE, each one a locked requirement:
//
//   1. The free text is SECRET-SCANNED. `claim` and `alternative` are written
//      by one session and read by another, and cell-trace text is scanned
//      nowhere else in this crate — `run_block` writes its reason straight
//      through. Both fields go through `assert_safe_decision_fields`, the same
//      write-time refusal the decision log uses, so there is ONE scanner and
//      one message rather than a second, drifting copy. (Its message says
//      "Decision rejected" because that is the shared refusal's wording; the
//      field name it prints is `claim` or `alternative`.)
//
// THE FLAG SPELLING. The record's field is `claim` (a2affcba names it), but
// the FLAG that carries it is `--reason`. `claim` is a member of
// `FLAG_ALONE_BOOLEANS` (verbs/reservations/flags.rs) — a closed, GLOBAL set
// that makes `--claim` boolean for every verb in the CLI, because
// `dispatch prepare --claim` means "claim the cell". A `--claim <text>` here
// would swallow its own value token and decline the whole argv, and widening
// that set would silently change `dispatch prepare`. `--reason` already means
// "why this act" on block, drop, reopen, escalate and gate, which is exactly
// what a dissent's claim is.
//
//   2. The writer's CLAIM IS RELEASED. A worker that dissents is exiting. If
//      the claim stayed, the orchestrator's verdict on this same cell would
//      trip the ownership guard, making `--force-ownership` — an AUDITED
//      override — the routine path for the ordinary answer.
//
//   3. At `blocker` severity ONLY, the target cell is BLOCKED. That is the
//      real tooth: `compute_schedule` (schedule.rs) treats a blocked
//      dependency as unsatisfiable, so every cell that depends on this one
//      stops being schedulable while the question is open. A `consider`
//      dissent changes no status at all — it is recorded and answered, and it
//      pauses nothing.
//
// The severity set is CLOSED — `blocker` and `consider`, nothing else — for
// the same reason the mailbox's departure kinds are closed
// (verbs/mailbox.rs): a third grade is a decision the humans take, never a
// worker's word choice. An unknown severity refuses BY NAME and writes
// nothing; so does an empty claim, an empty alternative, or unsafe text. Every
// check runs before the store lock is taken, so a refused call leaves the cell
// file byte-identical.
#![allow(unused_imports)]

use super::*;
use crate::jsjson;
use crate::verbs::reservations as rsv;
use crate::verbs::reservations::{FlagV, Out};
use serde_json::{Map, Value};
use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

/// The closed severity set (a2affcba). `blocker` is the one a2affcba names;
/// `consider` is the grade the surface research found has no carrier at all
/// today — the cap report has no `concerns` key, so a worker's non-blocking
/// misgiving currently dies in prose.
pub(crate) const DISSENT_SEVERITIES: [&str; 2] = ["blocker", "consider"];

/// The cell-trace key the record appends to. An ARRAY, like
/// `trace.semantic_judge`: several workers may dissent on one cell across
/// several attempts, and an existing entry is never overwritten.
pub(crate) const DISSENT_TRACE_KEY: &str = "dissent";

/// The verb name every refusal in this module leads with, matching the
/// `<mutatorName>: …` shape the rest of the cells group throws.
const VERB: &str = "recordDissent";

pub(crate) fn run_dissent(flags: rsv::Flags, use_json: bool, t0: Instant) -> Option<ExitCode> {
    if !rsv::keys_known(
        &flags,
        &[
            "id",
            "reason",
            "alternative",
            "severity",
            "new-evidence",
            "session-id",
            "force-ownership",
        ],
    ) {
        return None;
    }
    // All four are `required` in the registry, so a missing one is the
    // dispatcher's own "missing required argument" refusal, not ours.
    let id = flags.req_str("id")?.to_string();
    // `--reason` carries the record's `claim` field — see THE FLAG SPELLING.
    let claim = flags.req_str("reason")?.to_string();
    let alternative = flags.req_str("alternative")?.to_string();
    let severity = flags.req_str("severity")?.to_string();
    let new_evidence = flags.truthy_str("new-evidence").map(str::to_string);
    let (session_flag, force) = ownership_args(&flags)?;
    dispatch("cells dissent", use_json, t0, move |ctx| {
        let cell = record_dissent_with_evidence(
            &ctx.root,
            &id,
            &claim,
            &alternative,
            &severity,
            new_evidence.as_deref(),
            session_flag.as_deref(),
            force,
        )?;
        let text = dissent_text(&cell, js_trim(&severity));
        Ok(Out::Emit(cell, text, 0))
    })
}

fn dissent_text(cell: &Value, severity: &str) -> String {
    let id = js_string_or_undefined(cell.get("id"));
    if severity == "blocker" {
        format!(
            "Recorded a blocker dissent on {id} — the cell is blocked and its dependents are unschedulable until a verdict is recorded."
        )
    } else {
        format!("Recorded a consider dissent on {id} — status unchanged.")
    }
}

/// The whole verb, minus flag parsing: validate, scan, append, release the
/// claim, and — at `blocker` — block.
///
/// Order is load-bearing. Every refusal below happens BEFORE `mutate_cell`
/// takes the `cells:<id>` lock, so a rejected dissent leaves the cell file
/// byte-identical (data-integrity probe 9) and never removes a claim.
pub(crate) fn record_dissent_with_evidence(
    root: &Path,
    id: &str,
    claim: &str,
    alternative: &str,
    severity: &str,
    new_evidence: Option<&str>,
    session_flag: Option<&str>,
    force: bool,
) -> MR<Value> {
    let severity = js_trim(severity);
    if !DISSENT_SEVERITIES.contains(&severity) {
        return Err(Fail::Thrown(format!(
            "{VERB}: severity \"{severity}\" is not one of {} — the dissent severity set is closed (a2affcba), so a new grade is a recorded decision and never a worker's word choice. Nothing was written.",
            DISSENT_SEVERITIES.join(", ")
        )));
    }
    let claim_text = js_trim(claim);
    if claim_text.is_empty() {
        return Err(Fail::Thrown(format!(
            "{VERB}: --reason is required — it carries the dissent's claim, which names what is wrong with the cell as it was handed to you."
        )));
    }
    let alternative_text = js_trim(alternative);
    if alternative_text.is_empty() {
        return Err(Fail::Thrown(format!(
            "{VERB}: --alternative is required — a dissent with no alternative is a complaint, and the orchestrator cannot accept, reject or escalate a complaint."
        )));
    }
    // The one scanner (audit.rs). Both fields reach another session's reader,
    // and nothing else on the cell-trace write path scans anything.
    // Labelled by the FLAG the caller typed, not the stored field name: the
    // refusal is only useful if it names the thing they can edit.
    let new_evidence_text = new_evidence.map(js_trim).filter(|text| !text.is_empty());
    assert_safe_decision_fields(&[
        ("reason", Some(claim_text)),
        ("alternative", Some(alternative_text)),
        ("new-evidence", new_evidence_text),
    ])?;

    if new_evidence_text.is_none() {
        let entries = read_cell_norm(root, id)?
            .and_then(|cell| cell.get("trace").and_then(|trace| trace.get(DISSENT_TRACE_KEY)).cloned())
            .and_then(|value| value.as_array().cloned())
            .unwrap_or_default();
        if let Some((verdict, reason)) = newest_answered_dissent(&entries) {
            return Err(Fail::Thrown(format!(
                "{VERB}: cell \"{id}\" already carries an answered dissent — the newest verdict is \"{verdict}\" ({reason}). A point is dissented once (b2baf5e0): follow the ruling, or bring what is new with --new-evidence \"<what is new>\". Nothing was written."
            )));
        }
    }

    let is_blocker = severity == "blocker";
    // The blocked reason a `blocker` dissent writes: it must read as a
    // sentence on `bee cells show` without the reader chasing the trace.
    let block_reason =
        format!("blocker dissent on {id}: {claim_text} — alternative: {alternative_text}");
    let root2 = root.to_path_buf();
    let id2 = id.to_string();
    let claim_owned = claim_text.to_string();
    let alternative_owned = alternative_text.to_string();
    let severity_owned = severity.to_string();
    let new_evidence_owned = new_evidence_text.map(str::to_string);

    // `clear_claim_after = true` — requirement 2. `mutate_cell` releases the
    // claim FILE after a successful write, which is what
    // `check_claim_ownership` reads, so the orchestrator's verdict on this
    // cell needs no audited override. The trace keeps `worker`: who dissented
    // is part of the record, and `append_attempt` reads it.
    mutate_cell(root, id, VERB, Some(VERB), true, move |cell_map| {
        let trace = merge_trace(cell_map.get("trace"))?;
        let mut trace =
            guard_claim_ownership(&root2, &id2, trace, VERB, session_flag, force)?;
        let mut entry = Map::new();
        entry.insert("target".into(), Value::String(id2.clone()));
        entry.insert("claim".into(), Value::String(claim_owned));
        entry.insert("alternative".into(), Value::String(alternative_owned));
        entry.insert("severity".into(), Value::String(severity_owned));
        if let Some(evidence) = new_evidence_owned {
            entry.insert("new_evidence".into(), Value::String(evidence));
        }
        entry.insert(
            "worker".into(),
            match trace.get("worker") {
                Some(Value::String(s)) => Value::String(s.clone()),
                _ => Value::Null,
            },
        );
        entry.insert("recorded_at".into(), Value::String(utc_now()));
        // Append-only: read what is there, push, write back. An existing
        // record is never overwritten and a non-array value never silently
        // replaces the history it is standing in for.
        let mut next: Vec<Value> = match trace.get(DISSENT_TRACE_KEY) {
            Some(Value::Array(a)) => a.clone(),
            _ => Vec::new(),
        };
        next.push(Value::Object(entry));
        trace.insert(DISSENT_TRACE_KEY.into(), Value::Array(next));
        if is_blocker {
            // Requirement 3, through the SAME mutation `cells block` runs —
            // one blocked-status write in this crate, two callers.
            apply_block_mutation(&root2, &id2, cell_map, trace, &block_reason)?;
        } else {
            // A `consider` dissent touches no status at all.
            cell_map.insert("trace".into(), Value::Object(trace));
        }
        Ok(())
    })
}

// ── cells dissent-verdict ──────────────────────────────────────────────────
//
// THE ORCHESTRATOR'S OBLIGATED ANSWER (4b7aa303). A dissent that can be
// recorded and never answered is the decorative dissent this feature exists
// to prevent, so 4b7aa303 puts the obligation on the other side: ONE of three
// answers — accept and log, reject with reasoning, escalate a rung —
// RECORDED IN THE DECISION LOG before the related work resumes.
//
// Four things here are deliberate, each with its reason, because each one
// departs from a pattern a reader would otherwise expect:
//
//   1. PLAIN FLAGS, NOT A `--file` PAYLOAD. `cells judge-record` takes its
//      verdict as a file validated against a versioned schema string, and it
//      does so because a judge verdict is FOREIGN-MODEL output: prose can
//      arrive where JSON was asked for, so the schema is the airlock. A
//      dissent verdict is session-authored — the orchestrator types it — so a
//      schema module would buy nothing and add a file to lose. A recorded
//      deviation from the established pattern, not an oversight.
//
//   2. NO CLAIM-OWNERSHIP GUARD. Every neighbouring mutator runs
//      `guard_claim_ownership`, and this one must not. By 4b7aa303 the
//      verdict is the ORCHESTRATOR's act on a cell a WORKER dissented
//      against; a worker-shaped guard here would make `--force-ownership` —
//      an AUDITED override, meant to be rare and noticed — the routine path
//      for the ordinary answer, which is how an audit trail stops meaning
//      anything. `cells dissent` releases the writer's claim for the same
//      reason, from the other end.
//
//   3. FAIL CLOSED ON THE DECISION-LOG WRITE. `log_decision` runs INSIDE the
//      cell mutation, before `write_cell`. If it throws, the mutation aborts:
//      no `verdict` key is stamped, the status is untouched, and the dissent
//      stays UNANSWERED so the debt doors go on refusing. A half-answered
//      dissent that clears a door is worse than no answer, and a host that
//      swallowed the throw into a success would be exactly that.
//
//   4. THE RELEASE IS WRITTEN HERE. `cells reopen` is the only unblock path
//      today and it is claim-guarded, so shelling into it would trip on the
//      very ownership question point 2 settles. The status write goes through
//      `apply_release_mutation` (util.rs), which sits beside the
//      `apply_block_mutation` a blocker dissent armed — the block and its
//      release in one place, never two drifting copies. `cells reopen` is
//      untouched.
//
// WHICH DISSENT AN ANSWER ANSWERS. A cell may carry several. The verdict
// lands on the OLDEST UNANSWERED one, so several dissents take several
// answers and none is cleared by someone else's reasoning. When every dissent
// already carries a verdict the call refuses by name — a recorded answer is
// never overwritten.
//
// THE DEBT SHAPE THE DOORS WILL READ. The answer is stamped ONTO the dissent
// entry as three flat keys — `verdict`, `verdict_reason`, `answered_at`. An
// entry with no non-empty `verdict` string is unanswered; that is the whole
// debt condition, readable by a counter without joining two arrays.

/// The closed, exhaustive verdict set (4b7aa303 names exactly these three).
/// `escalate` here means ESCALATE A RUNG — raise the question to the next
/// authority up. It is not `bee cells escalate`, which means model tier and
/// keeps that meaning (a2affcba).
pub(crate) const DISSENT_VERDICTS: [&str; 3] = ["accept", "reject", "escalate"];

/// The three keys a verdict stamps onto the dissent entry it answers.
pub(crate) const DISSENT_VERDICT_KEY: &str = "verdict";
pub(crate) const DISSENT_VERDICT_REASON_KEY: &str = "verdict_reason";
pub(crate) const DISSENT_ANSWERED_AT_KEY: &str = "answered_at";

const VERDICT_VERB: &str = "recordDissentVerdict";

/// True when this dissent entry already carries an answer. A non-object entry
/// is not answerable at all and reads as ANSWERED, so a corrupt row can never
/// swallow the verdict meant for the record beside it.
pub(crate) fn dissent_is_answered(entry: &Value) -> bool {
    match entry {
        Value::Object(m) => {
            matches!(m.get(DISSENT_VERDICT_KEY), Some(Value::String(s)) if !js_trim(s).is_empty())
        }
        _ => true,
    }
}

pub(crate) fn newest_answered_dissent(entries: &[Value]) -> Option<(String, String)> {
    entries.iter().rev().find_map(|entry| {
        if !dissent_is_answered(entry) {
            return None;
        }
        let Value::Object(map) = entry else { return None };
        let text = |key: &str| match map.get(key) {
            Some(Value::String(s)) => js_trim(s).to_string(),
            _ => String::new(),
        };
        Some((text(DISSENT_VERDICT_KEY), text(DISSENT_VERDICT_REASON_KEY)))
    })
}

/// What the verdict did, for the one-line confirmation. Filled inside the
/// mutation and read after it — the mutation is the only place that knows
/// which entry it answered and whether the status moved.
#[derive(Clone, Default)]
pub(crate) struct VerdictOutcome {
    pub(crate) severity: String,
    pub(crate) released: bool,
}

pub(crate) fn run_dissent_verdict(
    flags: rsv::Flags,
    use_json: bool,
    t0: Instant,
) -> Option<ExitCode> {
    if !rsv::keys_known(&flags, &["id", "verdict", "reason"]) {
        return None;
    }
    // All three are `required` in the registry, so a missing one is the
    // dispatcher's own "missing required argument" refusal, not ours.
    let id = flags.req_str("id")?.to_string();
    let verdict = flags.req_str("verdict")?.to_string();
    let reason = flags.req_str("reason")?.to_string();
    dispatch("cells dissent-verdict", use_json, t0, move |ctx| {
        let (cell, outcome) = record_dissent_verdict(&ctx.root, &id, &verdict, &reason)?;
        let text = verdict_text(&cell, js_trim(&verdict), &outcome);
        Ok(Out::Emit(cell, text, 0))
    })
}

fn verdict_text(cell: &Value, verdict: &str, outcome: &VerdictOutcome) -> String {
    let id = js_string_or_undefined(cell.get("id"));
    let head = format!(
        "Answered the {} dissent on {id}: {verdict} — recorded in the decision log.",
        outcome.severity
    );
    if outcome.released {
        format!("{head} The cell is open again and its dependents are schedulable.")
    } else {
        head
    }
}

/// The whole verb, minus flag parsing: validate, find the oldest unanswered
/// dissent, LOG THE DECISION, stamp the answer, and release the cell a
/// blocker dissent parked.
///
/// Order is load-bearing twice over. Every validation refusal happens BEFORE
/// `mutate_cell` takes the `cells:<id>` lock, so a rejected verdict leaves the
/// cell file byte-identical; and `log_decision` runs BEFORE the trace is
/// stamped and before `write_cell`, so a failed decision-log write leaves the
/// dissent UNANSWERED rather than half-answered.
pub(crate) fn record_dissent_verdict(
    root: &Path,
    id: &str,
    verdict: &str,
    reason: &str,
) -> MR<(Value, VerdictOutcome)> {
    let verdict = js_trim(verdict);
    if !DISSENT_VERDICTS.contains(&verdict) {
        return Err(Fail::Thrown(format!(
            "{VERDICT_VERB}: verdict \"{verdict}\" is not one of {} — 4b7aa303 names exactly three answers, so the set is closed and exhaustive. (`escalate` means escalate A RUNG, not `bee cells escalate`, which means model tier.) Nothing was written.",
            DISSENT_VERDICTS.join(", ")
        )));
    }
    let reason_text = js_trim(reason);
    if reason_text.is_empty() {
        return Err(Fail::Thrown(format!(
            "{VERDICT_VERB}: --reason is required on every verdict, accept included — an answer with no reasoning is the decorative dissent 4b7aa303 exists to prevent. Nothing was written."
        )));
    }
    // The one scanner (audit.rs). The reason is written by this session and
    // read by another, exactly like the claim it answers.
    assert_safe_decision_fields(&[("reason", Some(reason_text))])?;

    let root2 = root.to_path_buf();
    let id2 = id.to_string();
    let verdict_owned = verdict.to_string();
    let reason_owned = reason_text.to_string();
    let sink: std::rc::Rc<std::cell::RefCell<VerdictOutcome>> = Default::default();
    let sink2 = sink.clone();

    // `clear_claim_after = false` — the verdict answers a question, it never
    // takes a claim away from whoever holds one now. `cells dissent` already
    // released the dissenting worker's own claim as it exited.
    let cell = mutate_cell(root, id, VERDICT_VERB, Some(VERDICT_VERB), false, move |cell_map| {
        let mut trace = merge_trace(cell_map.get("trace"))?;
        // NO `guard_claim_ownership` here — see point 2 in the header.
        let mut rows: Vec<Value> = match trace.get(DISSENT_TRACE_KEY) {
            Some(Value::Array(a)) => a.clone(),
            _ => Vec::new(),
        };
        if rows.is_empty() {
            return Err(Fail::Thrown(format!(
                "{VERDICT_VERB}: cell \"{id2}\" carries no dissent — there is nothing to answer. Record one with bee cells dissent first."
            )));
        }
        let Some(pos) = rows.iter().position(|r| !dissent_is_answered(r)) else {
            return Err(Fail::Thrown(format!(
                "{VERDICT_VERB}: every dissent on cell \"{id2}\" already carries a verdict — a recorded answer is never overwritten. Read them with bee cells show --id {id2}."
            )));
        };
        let Value::Object(mut row) = rows[pos].clone() else { return Err(Fail::Delegate) };
        let field = |row: &Map<String, Value>, key: &str| match row.get(key) {
            Some(Value::String(s)) => s.clone(),
            _ => String::new(),
        };
        let severity = field(&row, "severity");
        let claim = field(&row, "claim");
        let alternative = field(&row, "alternative");

        // ── FAIL CLOSED ───────────────────────────────────────────────────
        // 4b7aa303 says the answer is RECORDED IN THE DECISION LOG before the
        // related work resumes; a trace-only verdict does not satisfy it. So
        // the log write happens FIRST and its failure aborts the whole
        // mutation: `mutate_cell` never reaches `write_cell`, the trace keeps
        // no `verdict` key, the status does not move, and the doors go on
        // refusing. Tagged `cells` + `slp`, both already in the taxonomy, so
        // answering a dissent never mutates docs/decisions/taxonomy.json.
        log_decision(
            &root2,
            &format!(
                "«cells dissent-verdict: {verdict_owned} — the {severity} dissent on cell \"{id2}\" is answered: {reason_owned}»"
            ),
            &format!(
                "4b7aa303 obligates the orchestrator to ONE of three answers to a worker's dissent — accept and log, reject with reasoning, or escalate a rung — recorded in the decision log before the related work resumes. The worker claimed: {claim} Its proposed alternative: {alternative}"
            ),
            &["cells", "slp"],
        )?;

        row.insert(DISSENT_VERDICT_KEY.into(), Value::String(verdict_owned.clone()));
        row.insert(DISSENT_VERDICT_REASON_KEY.into(), Value::String(reason_owned.clone()));
        row.insert(DISSENT_ANSWERED_AT_KEY.into(), Value::String(utc_now()));
        rows[pos] = Value::Object(row);
        trace.insert(DISSENT_TRACE_KEY.into(), Value::Array(rows.clone()));

        // ── THE RELEASE ───────────────────────────────────────────────────
        // All three verdicts release: 4b7aa303 obligates an ANSWER, and
        // escalate-a-rung is one of the three answers, so the work stops
        // waiting the moment any of them is recorded. Two conditions, both
        // needed: the cell must actually be parked (`blocked`), and no OTHER
        // blocker dissent may still be unanswered — releasing while a second
        // blocker question is open would let one worker's answer clear
        // another worker's stop.
        let blocked = matches!(cell_map.get("status"), Some(Value::String(s)) if s == "blocked");
        let blocker_debt = rows.iter().any(|r| {
            !dissent_is_answered(r)
                && matches!(r.get("severity"), Some(Value::String(s)) if s == "blocker")
        });
        let released = blocked && !blocker_debt && !has_open_question(cell_map.get("trace"));
        if released {
            apply_release_mutation(
                cell_map,
                trace,
                &format!("dissent answered: {verdict_owned} — {reason_owned}"),
            );
        } else {
            cell_map.insert("trace".into(), Value::Object(trace));
        }
        *sink2.borrow_mut() = VerdictOutcome { severity, released };
        Ok(())
    })?;

    let outcome = sink.borrow().clone();
    if outcome.released {
        // merge-ready-fact D2 — the feature just grew an open cell again, so
        // it is no longer finished. The same line every other reopen path runs.
        clear_merge_ready_for(root, &cell);
    }
    Ok((cell, outcome))
}


// The debt both boundary doors read (sd-4, and the merge door that follows).
//
// a2affcba puts the obligation at TWO doors, and a debt that two doors read
// two ways is not one obligation, it is two. So the count and the escape live
// HERE, beside the record and its ONE reading of "unanswered", and each door
// reaches them through `crate::verbs::cells::`. Exactly the placement
// `feature_proof_check` (proof.rs) already uses for the same reason: two
// boundary drivers call it, and neither owns it.
//
// Each door still writes its OWN wording, headline and command: the split
// kept here is "a `{count, ids}`-shaped summary in, door prose out".

/// Every cell of `feature` (live store AND archive, ANY status) carrying at
/// least one dissent with no recorded verdict. The offending ids are named in
/// full, never just the first, because a door that names one of three sends
/// the reader back twice.
///
/// THREE things this deliberately does NOT copy from `judge_debt`
/// (drivers/close.rs), each one a locked requirement:
///
///   - NO STATUS FILTER. A dissent lands on a cell in any status: `blocker`
///     leaves it `blocked`, `consider` leaves it `open` or `claimed`. Counting
///     only `capped` cells would blind the door to exactly the cells a blocker
///     dissent parks. That is why `list_cells_including_archive` (guard.rs)
///     now takes `Option<&str>`, where `None` means every status.
///   - NO GRANDFATHER CUTOFF. `judge_debt` skips a cell capped before its own
///     door existed; a dissent record cannot predate the feature that created
///     it, so there is nothing to grandfather.
///   - NO `behavior_change` FILTER. A worker records a dissent against any
///     cell it was handed.
///
/// "Unanswered" is `dissent_is_answered` and nothing else: one reading, shared
/// by the record, the verdict, and both doors. Its corrupt-row semantics come
/// with it, a non-object row reads as ANSWERED, so a garbled entry can never
/// block a feature forever.
pub(crate) fn feature_dissent_debt(
    root: &Path,
    feature: &str,
) -> Result<crate::verbs::drivers::DebtSummary, crate::verbs::drivers::Delegate> {
    let mut ids: Vec<Value> = Vec::new();
    for cell in crate::verbs::drivers::list_cells_including_archive(root, feature, None)? {
        let entries =
            cell.get("trace").and_then(|t| t.get(DISSENT_TRACE_KEY)).and_then(Value::as_array);
        let Some(entries) = entries else { continue };
        if entries.iter().all(dissent_is_answered) {
            continue;
        }
        if let Some(id) = cell.get("id") {
            ids.push(id.clone());
        }
    }
    Ok(crate::verbs::drivers::DebtSummary { count: ids.len(), ids })
}

pub(crate) fn has_dissent_deferral_decision(
    root: &Path,
    feature: &str,
) -> Result<bool, crate::verbs::drivers::Delegate> {
    Ok(crate::verbs::drivers::deferral_reason(root, "dissent-deferral", feature)?.is_some())
}
