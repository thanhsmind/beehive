// verbs/supervisor — the supervisor observation store (Phase 1 of
// docs/history/slp-supervisor-heartbeat/plan.md; decisions da7cb49b and
// c80debd7).
//
// The supervisor role of `bee herding control-loop` wakes COLD on an
// interval, reads bee's existing state surfaces, and must leave a durable
// trace of what it saw — including the legitimate outcome "I looked and
// chose silence" (SLP §4.7). A cold tick keeps nothing in context, so the
// record IS the memory: an append-only JSONL store at the CONTROL root
// (shared across worktrees, exactly the `verbs/triggers` topology, which
// re-roots its store through `rsv::control_root_for`):
//
//   .bee/supervisor/observations.jsonl
//
// Row shape, one JSON object per line:
//   {ts, kind, signal, note, target_session, tick}
//
//   ts              write time, ISO-8601 with milliseconds
//   kind            `observation` | `silence` (closed set)
//   signal          `struggling-loop` | `big-decision` | `danger-op` |
//                   `none` (closed set — the day-1 signals of da7cb49b)
//   note            one or two sentences, whitespace-collapsed to one line
//   target_session  the OBSERVED session's id, or null when the note is
//                   about the herd rather than one session
//   tick            the control loop's tick index, or null when the verb
//                   is run outside a loop
//
// Phase 2 adds the INTERVENTION MAILBOX (c80debd7) beside it, in its own
// store at the same control root:
//
//   .bee/supervisor/interventions.jsonl
//
// An intervention has a different life from an observation. An observation is
// written once and never touched again; an intervention is addressed to ONE
// session, read by that session at its next turn boundary, and then stamped
// delivered. A stamp is a mutation, and this store stays APPEND-ONLY like its
// neighbour, so the file is event-sourced and folded — exactly the shape
// `verbs/deferred_queue` already uses:
//
//   {ts, event:"record", id, kind, signal, point_key, question,
//    target_session, tick}
//   {ts, event:"delivered", id, delivered_at}
//
//   id              8 hex characters, minted at record time and stable
//   kind            `intervention` | `escalation` | `urgent` (closed set)
//   point_key       stable slug naming the POINT being touched — the cap key
//   question        an open question, at most 2 sentences (SLP §4.7)
//   target_session  REQUIRED here: a question with no addressee is not a
//                   mailbox row
//   delivered_at    null until `mark-delivered` stamps it
//
// THE FREQUENCY CAP (c80debd7, "same point twice = escalate, never repeat").
// The second `--kind intervention` for the same (target_session, point_key)
// is REFUSED, and the refusal names its one remedy: record it with
// `--kind escalation`. The cap is why `point_key` is normalised to a slug
// before it is compared — two spellings of one point would be two rows, and
// a cap with a spelling hole is not a cap.
//
// THE URGENT ALERT (c80debd7, "danger-class UrgentAlerts notify immediately").
// `--kind urgent` is the third mailbox kind. It takes the SAME fields and goes
// through the SAME validation seam as an intervention — target session,
// point key, a one-line question of at most two sentences, the same
// control-token and credential refusal. Exactly two things differ:
//
//   1. THE CAP DOES NOT APPLY. A danger notice is never suppressed because the
//      same point was raised calmly an hour ago.
//   2. ONE best-effort desktop notification fires immediately, in-process, on
//      a successful write (`notify-send`, argv built by `notifier_argv` and
//      spawned detached). Every failure of it is swallowed: a host with no
//      notifier still gets the row, and the verb is still green. The opt-out
//      is the config key `supervisor.notify`, default enabled.
//
// An urgent row is otherwise an ORDINARY mailbox row: `pending` lists it and
// the turn boundary renders it through the one `delivery_line` renderer, with
// the same URGENT prefix an escalation carries.
//
// Phase 3 adds the PRESENCE MARK (9f5cd250) in the third store at the same
// control root, event-sourced and folded exactly like the mailbox:
//
//   .bee/supervisor/presence.jsonl
//
//   {ts, event:"away", id, note}      opens one window
//   {ts, event:"back", id, back_at}   closes it
//
// A presence mark has EXACTLY TWO EFFECTS and no others (9f5cd250 —
// "permission control never hides in a presence flag"):
//
//   1. THE REPORT WINDOW. A closed window carries `away_at` and `back_at`,
//      which is the span the WakeReport is written over. `current_window` and
//      `last_closed_window` are the shared read surface, so no other module
//      ever re-derives the fold.
//   2. THE QUIET QUEUE. While a window is open, a NON-URGENT mailbox row
//      (`intervention` | `escalation`) is stamped `queued` at record time and
//      takes NO immediate path — it earns no notification. `back` appends one
//      `released` event per queued row, which clears the flag.
//
// Everything else is deliberately untouched: no gate, no gate-bypass level, no
// permission or approval path, no waiting-on behavior. `urgent` is untouched
// too — it is never queued and still notifies immediately (sup-7) — and so is
// turn-boundary DELIVERY: a queued row is still `pending` for its target
// session and still read at its next turn. The queue is about the human's
// attention, never the agent's.
//
// Refusals, both writing nothing: `away` while a window is already open, and
// `back` with no open window.
//
// The second half of Phase 3 is THE WAKE REPORT (9f5cd250, ordered by
// 66c4c251), stored in the fourth file at the same control root:
//
//   .bee/supervisor/reports.jsonl
//
//   {ts, window_id, away_at, back_at, markdown, lines, more}
//
// `back` closes a window and, on that same path, renders EXACTLY ONE report
// over it. The shape is fixed: markdown, at most 10 lines, exactly four
// sections in one order — What happened / What was decided / What needs you /
// Next action. Nothing is computed by a new subsystem; every line comes from a
// record that already exists — observation rows inside the window, decision-log
// events inside the window, the queued rows `back` just released plus any
// urgent row and the waiting-on mark, and one next-action line.
//
// TRUNCATION IS THE SHAPE, NOT A BUG. Ten lines is four headings plus six
// lines of content, so an honest report that would run long keeps its
// highest-impact items and ends with a `+N more` count. It never silently
// drops an item, and it never prints "nothing happened" over a section whose
// items were cut. An empty window still renders a legal report that says
// plainly that nothing happened.
//
// EXACTLY ONCE is a property of the STORE, not of a call site: the row is
// keyed by window id and `ensure_report_for_window` is the one door, so a
// second `back` cannot produce a second report and `supervisor report` — which
// only ever READS — answers with the same bytes every time. One best-effort
// notification fires per closed window through the same seam the urgent alert
// uses (same program, same detached spawn, same `supervisor.notify` opt-out),
// and a notifier that fails never fails `back`.
//
// Verbs:
//   supervisor record --kind observation|silence [--signal <s>] --note <text>
//                     [--target-session <id>] [--tick <n>] [--json]
//   supervisor record --kind intervention|escalation|urgent
//                     --target-session <id> --point-key <slug>
//                     --question <text> [--signal <s>] [--tick <n>] [--json]
//   supervisor list   [--json]
//   supervisor pending --target-session <id> [--json]
//   supervisor mark-delivered --id <row-id> [--json]
//   supervisor away  [--note <one line>] [--json]
//   supervisor back  [--json]
//   supervisor presence [--json]
//   supervisor report [--window <id>] [--json]
//   supervisor metrics [--window <id>] [--json]
//   supervisor consent-sweep [--json]
//
// Phase 4's first half adds the HEALTH COUNTERS (66c4c251 and a8f4b8ab) — no
// fifth store, because a counter that had to be persisted could drift from the
// records it counts. Every number is DERIVED at read time from records bee
// already holds, each carries a TWO-SIDED band and its sample count, and
// `not-measurable` is a first-class verdict. The full contract is at the
// section header below; the report's half is exactly ONE of its existing
// content lines.
//
// Phase 4's second half adds SILENCE-IS-CONSENT (c706053e) — the one place in
// this module where the absence of a human answer moves anything. It is OFF
// unless a human typed it on, it reaches exactly one kind of row, its timeout
// is a number out of config rather than a judgement call, and every use of it
// leaves two records and a line the human cannot miss. The full contract is at
// its own section header below; `bee supervisor consent-sweep` is its whole
// runtime surface, and with the switch off that verb reads a config key, finds
// nothing, and stops.
//
// CLI-ONLY STATE. Nothing else in the tree writes this file; `record` is
// the one door, and it VALIDATES BEFORE IT WRITES — a refused row leaves
// the store byte-identical (`record_into` below is the seam both the verb
// and the tests go through, so "refuses typed and writes nothing" is one
// assertion, not two code paths that have to agree).
//
// Fail-open reads: one unparseable line warns (fsutil::warn_corrupt_jsonl_line)
// and is skipped with a count, never a crash — a store this role appends to
// unattended must stay readable after a partial write.
//
// This module OBSERVES. It never dispatches, merges, approves, or writes any
// other bee record (787a9eb0).

use super::feedback::{
    emit_error, emit_success, has_injection, has_secret, hex_lower, js_trim, now_iso, parse_shape,
    random_bytes, ParsedArgs,
};
use crate::fsutil::{append_jsonl, warn_corrupt_jsonl_line};
use crate::registry::check_manifest_drift;
use crate::roots::{resolve_store_root_worktree, RootsWt};
use crate::verbs::reservations as rsv;
use crate::verbs::{emit_no_root_error, emit_unsupported_root};
use serde_json::{json, Value};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

// ─── store paths ────────────────────────────────────────────────────────

pub(crate) fn supervisor_dir(control: &Path) -> PathBuf {
    control.join(".bee").join("supervisor")
}

fn observations_path(control: &Path) -> PathBuf {
    supervisor_dir(control).join("observations.jsonl")
}

fn interventions_path(control: &Path) -> PathBuf {
    supervisor_dir(control).join("interventions.jsonl")
}

fn presence_path(control: &Path) -> PathBuf {
    supervisor_dir(control).join("presence.jsonl")
}

/// The control root for a (possibly linked-worktree) repo root — the same
/// cycle-free git walk `verbs/triggers` and `deferred_queue` already reuse.
/// A supervisor tick and a worktree session must see ONE store.
pub(crate) fn control_root_path(root: &Path) -> PathBuf {
    let root_s = root.to_string_lossy().into_owned();
    PathBuf::from(rsv::control_root_for(&root_s).unwrap_or(root_s))
}

// ─── record ─────────────────────────────────────────────────────────────

/// The TICK's own row kinds — what a cold tick writes about what it saw.
/// `herding::control_loop` pins the SHIPPED supervisor prompt to this exact
/// set, so widening it obliges the prompt to teach the new word in the same
/// change; the mailbox kinds below are deliberately a separate set for that
/// reason (their prompt half lands with the delivery cell).
pub(crate) const KNOWN_KINDS: [&str; 2] = ["observation", "silence"];

/// The MAILBOX row kinds (c80debd7) — a question addressed to ONE session.
/// `urgent` is the danger-class member: same fields, same validation, two
/// differences only (no frequency cap, one immediate notification).
///
/// `advisor-nudge` (3cfd9980) is one more KIND of this same record, never a
/// second store: on poor-work evidence the supervisor RECOMMENDS an advisor
/// consult to the struggling session's own lead, which reads it at its next
/// turn boundary and decides for itself. The supervisor still only writes
/// records — 704b691c holds untouched.
pub(crate) const MAILBOX_KINDS: [&str; 6] =
    ["intervention", "escalation", "urgent", "advisor-nudge", "broker-notice", "permission"];

/// The mailbox kinds the frequency cap COUNTS AGAINST. A kind outside this set
/// is never refused for repeating a point: escalation IS the remedy the cap
/// names, and `urgent` is danger-class — c80debd7 gives an UrgentAlert an
/// immediate path, and a danger notice suppressed because the same point was
/// raised calmly an hour ago is the one failure this store must not have.
///
/// `advisor-nudge` is counted for the reason 9e5eda5b names: the same nudge
/// twice is the ignored-twice case, and it must ESCALATE into the human's
/// report rather than repeat at the lead that already passed on it.
const CAPPED_KINDS: [&str; 2] = ["intervention", "advisor-nudge"];

/// Every kind `record` accepts, in the order its refusal names them.
/// `all_kinds_is_the_two_sets` keeps this from drifting out of the two above.
pub(crate) const ALL_KINDS: [&str; 8] =
    ["observation", "silence", "intervention", "escalation", "urgent", "advisor-nudge", "broker-notice", "permission"];

/// The two waiting-on kinds that mean a HUMAN is being waited on. `turn-end`
/// is deliberately not one of them: it is the ordinary end of a turn with
/// nothing owed (see [`live_waiting_on`]).
pub(crate) const WAITING_ON_GATE: &str = "gate";
pub(crate) const WAITING_ON_QUESTION: &str = "question";

/// a7e6f237's needs-human-decision flag, as the ONE derivation both reading
/// surfaces call — the WakeReport here, and the human-mailbox letter in
/// `verbs/mailbox.rs`. A rule checked at two points needs one shared read: two
/// copies of this list would let a letter and a report disagree about the same
/// row and both stay green.
///
/// YES is "only the human can answer this": a `gate` or a `question` the
/// session is waited on for, plus the three mailbox kinds that are an ask on
/// the human's desk rather than a note to a session — `escalation` (the
/// frequency cap's own remedy, so the point was already passed over once),
/// `urgent` (danger class), and `advisor-nudge` (3cfd9980: the lead may
/// decline it, and 9e5eda5b turns silence on it into the human's call).
///
/// Everything else is NO, `intervention` included — that one is addressed to a
/// SESSION, and the session answers it.
pub(crate) const HUMAN_DECISION_KINDS: [&str; 6] =
    [WAITING_ON_GATE, WAITING_ON_QUESTION, "escalation", "urgent", ADVISOR_NUDGE_KIND, "permission"];

/// The flag itself. TOTAL on a `&str` by construction: an unknown, empty or
/// malformed kind derives `false` and the row still renders. A queue row is
/// data, never a control token — a renderer that can panic on a hand-edited
/// kind is a renderer that loses the human's whole report over one bad line.
pub(crate) fn needs_human_decision(kind: &str) -> bool {
    HUMAN_DECISION_KINDS.contains(&kind)
}

/// The poor-work vocabulary. `same-region-resubmit` is the 3cfd9980 name
/// beside `struggling-loop`; the telemetry that produces it landed with
/// a8f4b8ab, so the word is what was missing.
///
/// `dead-lead` is the one signal the tick does not infer from a pane: it reads
/// `bee status --json` → `recovery.candidates`, which the recovery sweep
/// already builds and already gates on a work signal. The observer NEVER
/// starts a successor — the note it writes carries the facts and a resume line,
/// and the human's keystroke is the spawn. The automatic half of the ported
/// idea was refused at its plan check (`docs/history/slp-lead-recovery/`).
pub(crate) const KNOWN_SIGNALS: [&str; 10] = [
    "struggling-loop",
    "big-decision",
    "danger-op",
    "same-region-resubmit",
    "dead-lead",
    "self-correction",
    "boundary-approach",
    "test-on-unstable-contract",
    "budget-80",
    "none",
];

pub(crate) const INTERVENTION_SIGNALS: [&str; 11] = [
    "struggling-loop",
    "big-decision",
    "danger-op",
    "same-region-resubmit",
    "dead-lead",
    "self-correction",
    "boundary-approach",
    "test-on-unstable-contract",
    "budget-80",
    "none",
    "worker-question",
];

/// The bound on one note. Two sentences fit in a fraction of it; the cap
/// exists because these rows are rendered back into a ≤10-line WakeReport
/// (9f5cd250), and an unbounded note there is a broken report.
const MAX_NOTE_CHARS: usize = 500;

/// The bound on one question. Same reason and same number as a note: an
/// intervention is rendered back into a ≤10-line WakeReport (9f5cd250), and
/// the 2-sentence law below is the semantic cap this backs with a hard stop.
const MAX_QUESTION_CHARS: usize = 500;

/// SLP §4.7: an intervention is at most two sentences. More than that is a
/// briefing, and a briefing delivered mid-work is the interruption this whole
/// role exists to avoid.
const MAX_QUESTION_SENTENCES: usize = 2;

/// The bound on a point key. It is a slug a human reads in a refusal, not a
/// sentence.
pub(crate) const MAX_POINT_KEY_CHARS: usize = 80;

#[derive(Debug)]
pub(crate) struct Observation {
    pub(crate) ts: String,
    pub(crate) kind: String,
    pub(crate) signal: String,
    pub(crate) note: String,
    pub(crate) target_session: Option<String>,
    pub(crate) tick: Option<u64>,
    pub(crate) events: Vec<String>,
}

impl Observation {
    fn to_value(&self) -> Value {
        let mut v = json!({
            "ts": self.ts,
            "kind": self.kind,
            "signal": self.signal,
            "note": self.note,
            "target_session": self.target_session,
            "tick": self.tick,
        });
        with_events(&mut v, &self.events);
        v
    }

    /// `None` for anything JSON-shaped but missing a required field or
    /// carrying a kind/signal outside the closed set — read exactly like a
    /// parse failure by every caller (skipped with a warning, never a crash).
    fn from_value(v: &Value) -> Option<Self> {
        let m = v.as_object()?;
        let ts = m.get("ts")?.as_str()?.to_string();
        let kind = m.get("kind")?.as_str()?.to_string();
        if !KNOWN_KINDS.contains(&kind.as_str()) {
            return None;
        }
        let signal = m.get("signal")?.as_str()?.to_string();
        if !KNOWN_SIGNALS.contains(&signal.as_str()) {
            return None;
        }
        let note = m.get("note")?.as_str()?.to_string();
        let target_session = m.get("target_session").and_then(Value::as_str).map(str::to_string);
        let tick = m.get("tick").and_then(Value::as_u64);
        Some(Self { ts, kind, signal, note, target_session, tick, events: read_events_field(m) })
    }

    fn line(&self) -> String {
        let target = self.target_session.as_deref().unwrap_or("-");
        let tick = self.tick.map(|t| t.to_string()).unwrap_or_else(|| "-".to_string());
        format!(
            "- {} [{}/{}] tick {} {} — {}{}",
            self.ts,
            self.kind,
            self.signal,
            tick,
            target,
            self.note,
            events_suffix(&self.events)
        )
    }
}

fn read_events_field(m: &serde_json::Map<String, Value>) -> Vec<String> {
    m.get("events")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
        .unwrap_or_default()
}

fn with_events(v: &mut Value, events: &[String]) {
    if events.is_empty() {
        return;
    }
    if let Some(map) = v.as_object_mut() {
        map.insert("events".to_string(), Value::Array(events.iter().map(|e| json!(e)).collect()));
    }
}

fn events_suffix(events: &[String]) -> String {
    if events.is_empty() {
        String::new()
    } else {
        format!(" [events: {}]", events.join(","))
    }
}

/// One line of free text, safe to append as one JSONL row and to render
/// back into a report: every whitespace run (newlines and tabs included)
/// collapses to a single space, and C0/C7F control characters are dropped.
/// A note that carries its own line breaks would otherwise re-shape any
/// surface that later prints it.
pub(crate) fn one_line(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut pending_space = false;
    for c in text.chars() {
        if c.is_whitespace() {
            pending_space = !out.is_empty();
            continue;
        }
        if (c as u32) < 0x20 || c as u32 == 0x7f {
            continue;
        }
        if pending_space {
            out.push(' ');
            pending_space = false;
        }
        out.push(c);
    }
    out
}

fn closed_set_error(cmd: &str, flag: &str, got: &str, allowed: &[&str]) -> String {
    format!("bee {cmd}: --{flag} must be one of {}, got {got:?}.", allowed.join(", "))
}

/// `--tick` for either store: absent, or a non-negative whole number.
fn parse_tick(cmd: &str, tick: Option<&str>) -> Result<Option<u64>, String> {
    match tick {
        None => Ok(None),
        Some(raw) => raw
            .parse::<u64>()
            .map(Some)
            .map_err(|_| format!("bee {cmd}: --tick must be a non-negative whole number, got {raw:?}.")),
    }
}

fn check_events(control: &Path, cmd: &str, raw: Option<&str>) -> Result<Vec<String>, String> {
    let Some(raw) = raw else {
        return Ok(Vec::new());
    };
    let known: std::collections::HashSet<String> =
        crate::verbs::detector::read_events(control).into_iter().map(|e| e.id).collect();
    let mut out: Vec<String> = Vec::new();
    for part in raw.split(',') {
        let id = one_line(part);
        if id.is_empty() {
            return Err(format!("bee {cmd}: --events is a comma-separated list of event ids."));
        }
        if !known.contains(&id) {
            return Err(format!(
                "bee {cmd}: --events names {id:?}, and the detector event store holds no such \
                 event. Read them with `bee detector events` and name only the ids it lists."
            ));
        }
        if !out.contains(&id) {
            out.push(id);
        }
    }
    Ok(out)
}

/// Validate, then append. THE one write door for this store: every refusal
/// below returns before a single byte is written, so a refused `record`
/// leaves the store exactly as it found it (including still absent).
pub(crate) fn record_into(
    control: &Path,
    cmd: &str,
    kind: Option<&str>,
    signal: Option<&str>,
    note: Option<&str>,
    target_session: Option<&str>,
    tick: Option<&str>,
    events: Option<&str>,
) -> Result<Observation, String> {
    let Some(kind) = kind else {
        return Err(format!("bee {cmd}: --kind is required ({}).", ALL_KINDS.join("|")));
    };
    if !ALL_KINDS.contains(&kind) {
        return Err(closed_set_error(cmd, "kind", kind, &ALL_KINDS));
    }
    // A mailbox kind is a different row in a different store. It reaches this
    // seam only when a caller goes around `run_record`'s routing, and it says
    // so rather than writing a half-shaped row into the observation log.
    if MAILBOX_KINDS.contains(&kind) {
        return Err(format!(
            "bee {cmd}: --kind {kind} is a mailbox row, not an observation — it needs \
             --target-session, --point-key and --question."
        ));
    }
    // Absent `--signal` is the ordinary case for a `silence` row and for an
    // observation that carries no day-1 signal; it is spelled `none` in the
    // record so every row answers the question.
    let signal = signal.unwrap_or("none");
    if !KNOWN_SIGNALS.contains(&signal) {
        return Err(closed_set_error(cmd, "signal", signal, &KNOWN_SIGNALS));
    }
    let Some(note) = note else {
        return Err(format!(
            "bee {cmd}: --note is required — a record with no note tells the next cold tick nothing."
        ));
    };
    let note = one_line(note);
    if note.is_empty() {
        return Err(format!("bee {cmd}: --note must not be empty."));
    }
    if note.chars().count() > MAX_NOTE_CHARS {
        return Err(format!(
            "bee {cmd}: --note is {} characters; keep it to one or two sentences ({MAX_NOTE_CHARS} max).",
            note.chars().count()
        ));
    }
    let tick = parse_tick(cmd, tick)?;
    let events = check_events(control, cmd, events)?;
    let rec = Observation {
        ts: now_iso(),
        kind: kind.to_string(),
        signal: signal.to_string(),
        note,
        target_session: target_session.map(one_line).filter(|s| !s.is_empty()),
        tick,
        events,
    };
    // Creates .bee/supervisor/ on the first write (append_jsonl ensures the
    // parent directory) — the store never needs a separate init step.
    if append_jsonl(&observations_path(control), &rec.to_value()).is_err() {
        return Err(format!("bee {cmd}: could not append to the observation store."));
    }
    Ok(rec)
}

pub(crate) struct ReadStore {
    pub(crate) rows: Vec<Observation>,
    /// 1-based line numbers that did not parse into a row.
    pub(crate) unreadable: Vec<usize>,
}

/// Read the store oldest-first. A missing store reads as empty (the loop's
/// first tick has not run yet), never an error.
pub(crate) fn read_observations(control: &Path) -> ReadStore {
    let path = observations_path(control);
    let Ok(text) = std::fs::read_to_string(&path) else {
        return ReadStore { rows: Vec::new(), unreadable: Vec::new() };
    };
    let mut rows = Vec::new();
    let mut unreadable = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        let line_no = i + 1;
        if js_trim(raw).is_empty() {
            continue;
        }
        match serde_json::from_str::<Value>(raw).ok().as_ref().and_then(Observation::from_value) {
            Some(rec) => rows.push(rec),
            None => {
                warn_corrupt_jsonl_line(&path, line_no);
                unreadable.push(line_no);
            }
        }
    }
    ReadStore { rows, unreadable }
}

// ─── intervention mailbox ───────────────────────────────────────────────

/// One folded mailbox row: the `record` event, plus whatever the `delivered`
/// event later said about it.
#[derive(Debug, Clone)]
pub(crate) struct Intervention {
    pub(crate) id: String,
    pub(crate) ts: String,
    pub(crate) kind: String,
    pub(crate) signal: String,
    pub(crate) point_key: String,
    pub(crate) question: String,
    pub(crate) target_session: String,
    pub(crate) tick: Option<u64>,
    pub(crate) delivered_at: Option<String>,
    /// Effect TWO of the presence mark (9f5cd250): this row was recorded while
    /// an away window was open, so it took no immediate path. `back` clears it.
    pub(crate) queued: bool,
    pub(crate) released_at: Option<String>,
    /// Phase 4's second half (c706053e): this ask was AUTO-PROCEEDED by the
    /// deterministic consent sweep instead of being answered. `None` for every
    /// row a human actually answered, and for every row while the switch is
    /// off — which is every row anywhere until somebody types it on.
    pub(crate) consented_at: Option<String>,
    /// The timeout that applied when it was auto-proceeded, in seconds. It is
    /// stamped ON the row rather than read back out of config, so editing the
    /// config later can never rewrite what the human is told happened.
    pub(crate) consent_timeout_seconds: Option<u64>,
    /// The feature the target session was working in when this row was
    /// written, derived once at record time from its live claim (3cfd9980's
    /// nudge only). 423871d7 makes this the ONLY honest place for it: the
    /// supervisor is a cold tick, so a later reader that needs to know which
    /// work a nudge answers must find it ON the record — re-deriving it later
    /// would read a claim that has since moved. `None` when the target held
    /// no claim, and then the key is absent from the row entirely.
    pub(crate) feature: Option<String>,
    pub(crate) events: Vec<String>,
}

impl Intervention {
    /// The `record` event as it is appended — the row minus anything a later
    /// event owns.
    fn record_event(&self) -> Value {
        let mut v = json!({
            "ts": self.ts,
            "event": "record",
            "id": self.id,
            "kind": self.kind,
            "signal": self.signal,
            "point_key": self.point_key,
            "question": self.question,
            "target_session": self.target_session,
            "tick": self.tick,
            "queued": self.queued,
        });
        with_feature(&mut v, self.feature.as_deref());
        with_events(&mut v, &self.events);
        v
    }

    /// The folded row every reader answers with.
    pub(crate) fn to_value(&self) -> Value {
        let mut v = json!({
            "id": self.id,
            "ts": self.ts,
            "kind": self.kind,
            "signal": self.signal,
            "point_key": self.point_key,
            "question": self.question,
            "target_session": self.target_session,
            "tick": self.tick,
            "delivered_at": self.delivered_at,
            "queued": self.queued,
            "released_at": self.released_at,
            "consented_at": self.consented_at,
            "consent_timeout_seconds": self.consent_timeout_seconds,
            // a7e6f237: every queued ask CARRIES the flag, derived here rather
            // than stored, so no reader has to know the kind table and no
            // hand-edited row can claim a flag its kind does not give it.
            "needs_human_decision": needs_human_decision(&self.kind),
        });
        with_feature(&mut v, self.feature.as_deref());
        with_events(&mut v, &self.events);
        v
    }
}

/// Attach the derived feature to a row — ABSENT rather than null when there is
/// none, so every row shape that existed before this field is byte-identical
/// to what it was. One owner for that rule, used by both row renderings.
fn with_feature(v: &mut Value, feature: Option<&str>) {
    if let (Some(map), Some(feature)) = (v.as_object_mut(), feature) {
        map.insert("feature".to_string(), Value::String(feature.to_string()));
    }
}

impl Intervention {
    /// `None` for anything missing a required field or carrying a kind or
    /// signal outside its closed set — read exactly like a parse failure.
    fn from_record_event(v: &Value) -> Option<Self> {
        let m = v.as_object()?;
        let kind = m.get("kind")?.as_str()?.to_string();
        if !MAILBOX_KINDS.contains(&kind.as_str()) {
            return None;
        }
        let signal = m.get("signal")?.as_str()?.to_string();
        if !INTERVENTION_SIGNALS.contains(&signal.as_str()) {
            return None;
        }
        let non_empty = |name: &str| {
            m.get(name).and_then(Value::as_str).map(str::to_string).filter(|s| !s.is_empty())
        };
        Some(Self {
            id: non_empty("id")?,
            ts: non_empty("ts")?,
            kind,
            signal,
            point_key: non_empty("point_key")?,
            question: non_empty("question")?,
            target_session: non_empty("target_session")?,
            tick: m.get("tick").and_then(Value::as_u64),
            delivered_at: None,
            queued: m.get("queued").and_then(Value::as_bool).unwrap_or(false),
            released_at: None,
            consented_at: None,
            consent_timeout_seconds: None,
            // Optional by construction: every row written before this field
            // existed, and every row whose target held no claim, has no key
            // here — which reads as "counts against no feature", never as a
            // parse failure.
            feature: non_empty("feature"),
            events: read_events_field(m),
        })
    }

    fn line(&self) -> String {
        // An auto-proceeded row says so BEFORE it says anything else about
        // its state: whatever else is true of it, the thing the reader must
        // not miss is that it went ahead without them (c706053e).
        let state = match (&self.consented_at, &self.delivered_at, self.queued) {
            (Some(at), _, _) => format!("{CONSENT_MARKER} {at}"),
            (None, Some(at), _) => format!("delivered {at}"),
            (None, None, true) => "pending, queued".to_string(),
            (None, None, false) => "pending".to_string(),
        };
        format!(
            "- {} [{}/{}] {} {} for {} ({state}) — {}{}",
            self.ts,
            self.kind,
            self.signal,
            self.id,
            self.point_key,
            self.target_session,
            self.question,
            events_suffix(&self.events)
        )
    }
}

/// The feature a session is working in RIGHT NOW, read claim → cell → feature
/// out of the control root's own stores.
///
/// The walk is deliberately total: an unreadable claim, an unparseable cell,
/// or a cell naming no feature is passed over rather than raised — this runs
/// inside a write door whose whole contract is that it refuses BEFORE it
/// writes, and a corrupt neighbouring file is not a reason to refuse a nudge.
/// The entries are sorted so a session holding two claims derives the same
/// answer on every run rather than whatever order the filesystem hands back.
fn feature_of_session(control: &Path, session: &str) -> Option<String> {
    let mut cells: Vec<String> = std::fs::read_dir(control.join(".bee").join("claims"))
        .ok()?
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            // The file STEM is the cell id, and it is already a safe path
            // segment because the store wrote it as one. The claim's own
            // `cell` field is never joined into a path here — a hand-edited
            // one could carry `..`, and this read is not worth that door.
            name.strip_suffix(".json").map(str::to_string)
        })
        .collect();
    cells.sort();
    for cell in cells {
        let claim = std::fs::read_to_string(control.join(".bee").join("claims").join(format!("{cell}.json")))
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok());
        let Some(claim) = claim else { continue };
        if claim.get("session").and_then(Value::as_str) != Some(session) {
            continue;
        }
        let feature = std::fs::read_to_string(control.join(".bee").join("cells").join(format!("{cell}.json")))
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .and_then(|c| c.get("feature").and_then(Value::as_str).map(str::to_string))
            .filter(|f| !f.is_empty());
        if feature.is_some() {
            return feature;
        }
    }
    None
}

/// A stable row id: 8 hex characters, the same short shape a decision id
/// carries, because a human retypes this one into `mark-delivered`.
fn new_row_id() -> String {
    hex_lower(&random_bytes(4))
}

/// The cap key, canonicalised. Case and surrounding whitespace never make two
/// points out of one, so they are folded away before anything is compared;
/// everything else must already BE a slug, because silently rewriting a key
/// would hide the cap from the caller that has to reuse it.
pub(crate) fn normalise_point_key(cmd: &str, raw: Option<&str>) -> Result<String, String> {
    let Some(raw) = raw else {
        return Err(format!(
            "bee {cmd}: --point-key is required — the frequency cap is counted per point, and a \
             row with no point key cannot be capped."
        ));
    };
    let key = one_line(raw).to_lowercase();
    if key.is_empty() {
        return Err(format!("bee {cmd}: --point-key must not be empty."));
    }
    if key.chars().count() > MAX_POINT_KEY_CHARS {
        return Err(format!(
            "bee {cmd}: --point-key is {} characters; it is a slug, not a sentence \
             ({MAX_POINT_KEY_CHARS} max).",
            key.chars().count()
        ));
    }
    let shaped = key.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && !key.starts_with('-')
        && !key.ends_with('-');
    if !shaped {
        return Err(format!(
            "bee {cmd}: --point-key must be a slug of a-z, 0-9 and inner hyphens (e.g. \
             retry-loop-on-auth), got {key:?}."
        ));
    }
    Ok(key)
}

/// Sentences in one already-collapsed line: every run of `.`, `!` or `?`
/// closes one, and any non-empty tail after the last terminator is one more
/// (a question typed without its mark is still one sentence).
fn sentence_count(text: &str) -> usize {
    let mut count = 0usize;
    let mut in_terminator = false;
    let mut tail = false;
    for c in text.chars() {
        if matches!(c, '.' | '!' | '?') {
            if !in_terminator {
                count += 1;
                in_terminator = true;
            }
            tail = false;
        } else {
            in_terminator = false;
            if !c.is_whitespace() {
                tail = true;
            }
        }
    }
    count + usize::from(tail)
}

/// The open question, validated. It is the ONE field of this store that is
/// written by a model and later read into ANOTHER session's context, so it
/// carries the same content guard `capture add` puts on the text it stores.
fn check_question(cmd: &str, raw: Option<&str>) -> Result<String, String> {
    let Some(raw) = raw else {
        return Err(format!(
            "bee {cmd}: --question is required — an intervention IS the open question it carries."
        ));
    };
    let question = one_line(raw);
    if question.is_empty() {
        return Err(format!("bee {cmd}: --question must not be empty."));
    }
    if question.chars().count() > MAX_QUESTION_CHARS {
        return Err(format!(
            "bee {cmd}: --question is {} characters; keep it to at most two sentences \
             ({MAX_QUESTION_CHARS} max).",
            question.chars().count()
        ));
    }
    let sentences = sentence_count(&question);
    if sentences > MAX_QUESTION_SENTENCES {
        return Err(format!(
            "bee {cmd}: --question is {sentences} sentences; an intervention is at most \
             {MAX_QUESTION_SENTENCES} — ask the one open question and stop."
        ));
    }
    if has_secret(&question) || has_injection(&question) {
        return Err(format!(
            "bee {cmd}: --question carries credential-shaped or control-token text, and it lands \
             in another session's context. Rewrite it as a plain open question."
        ));
    }
    Ok(question)
}

/// Validate, then append — the mailbox half of the one write door. Every
/// refusal returns before a byte is written, the frequency cap included, so a
/// capped point leaves the store exactly as it found it.
pub(crate) fn record_intervention_into(
    control: &Path,
    cmd: &str,
    kind: &str,
    signal: Option<&str>,
    target_session: Option<&str>,
    point_key: Option<&str>,
    question: Option<&str>,
    tick: Option<&str>,
    events: Option<&str>,
) -> Result<Intervention, String> {
    if !MAILBOX_KINDS.contains(&kind) {
        return Err(closed_set_error(cmd, "kind", kind, &MAILBOX_KINDS));
    }
    let signal = signal.unwrap_or("none");
    if !INTERVENTION_SIGNALS.contains(&signal) {
        return Err(closed_set_error(cmd, "signal", signal, &INTERVENTION_SIGNALS));
    }
    let target_session = target_session.map(one_line).filter(|s| !s.is_empty());
    let Some(target_session) = target_session else {
        return Err(format!(
            "bee {cmd}: --target-session is required for a {kind} — a question with no addressee \
             is not a mailbox row."
        ));
    };
    let point_key = normalise_point_key(cmd, point_key)?;
    let question = check_question(cmd, question)?;
    let tick = parse_tick(cmd, tick)?;
    let events = check_events(control, cmd, events)?;

    // The frequency cap (c80debd7). Only a plain intervention is counted
    // against it: escalation is the remedy this refusal names, and `urgent` is
    // danger-class, which c80debd7 puts on an immediate path — neither is ever
    // refused for touching a point that already carries a row.
    let store = read_interventions(control);
    if CAPPED_KINDS.contains(&kind) {
        let prior = store
            .rows
            .iter()
            .find(|r| r.target_session == target_session && r.point_key == point_key);
        if let Some(prior) = prior {
            return Err(format!(
                "bee {cmd}: the point {point_key:?} was already raised with session \
                 {target_session} ({} {} at {}). Never repeat the same point — record it with \
                 --kind escalation instead.",
                prior.kind, prior.id, prior.ts
            ));
        }
    }

    // Effect TWO of the presence mark (9f5cd250): while a window is open a
    // NON-URGENT row is stamped queued and takes no immediate path. `urgent` is
    // the danger class and is never queued — c80debd7 puts it on an immediate
    // path, and a presence flag that could swallow an alert would be a third
    // effect this mark is not allowed to have.
    let queued = kind != "urgent" && current_window(control).is_some();

    // The nudge, and only the nudge, learns which work it is about (3cfd9980
    // + 423871d7): the debt this record creates is owed by the target's own
    // feature, and a cold tick has no memory to look it up in later. Every
    // other kind's row shape is left exactly as it was.
    let feature = if kind == ADVISOR_NUDGE_KIND {
        feature_of_session(control, &target_session)
    } else {
        None
    };

    let rec = Intervention {
        id: new_row_id(),
        ts: now_iso(),
        kind: kind.to_string(),
        signal: signal.to_string(),
        point_key,
        question,
        target_session,
        tick,
        delivered_at: None,
        queued,
        released_at: None,
        consented_at: None,
        consent_timeout_seconds: None,
        feature,
        events,
    };
    if append_jsonl(&interventions_path(control), &rec.record_event()).is_err() {
        return Err(format!("bee {cmd}: could not append to the intervention mailbox."));
    }
    Ok(rec)
}

pub(crate) struct MailboxStore {
    /// Folded rows, oldest first.
    pub(crate) rows: Vec<Intervention>,
    /// 1-based line numbers that did not fold into anything.
    pub(crate) unreadable: Vec<usize>,
}

/// Read the mailbox oldest-first, folding `delivered` onto its `record`. A
/// missing store reads as empty; an unreadable line warns and is skipped with
/// its number, never a crash. A duplicate id keeps the FIRST record
/// (deferred_queue's fold rule), and a `delivered` event naming no known row
/// has nothing to fold onto and is passed over.
pub(crate) fn read_interventions(control: &Path) -> MailboxStore {
    let path = interventions_path(control);
    let Ok(text) = std::fs::read_to_string(&path) else {
        return MailboxStore { rows: Vec::new(), unreadable: Vec::new() };
    };
    let mut rows: Vec<Intervention> = Vec::new();
    let mut unreadable: Vec<usize> = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        let line_no = i + 1;
        if js_trim(raw).is_empty() {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(raw) else {
            warn_corrupt_jsonl_line(&path, line_no);
            unreadable.push(line_no);
            continue;
        };
        let mut folded = true;
        match v.get("event").and_then(Value::as_str) {
            Some("record") => match Intervention::from_record_event(&v) {
                Some(rec) => {
                    if !rows.iter().any(|r| r.id == rec.id) {
                        rows.push(rec);
                    }
                }
                None => folded = false,
            },
            Some("delivered") => {
                let id = v.get("id").and_then(Value::as_str).map(str::to_string);
                let at = v
                    .get("delivered_at")
                    .and_then(Value::as_str)
                    .or_else(|| v.get("ts").and_then(Value::as_str))
                    .map(str::to_string);
                match (id, at) {
                    (Some(id), Some(at)) => {
                        if let Some(row) = rows.iter_mut().find(|r| r.id == id) {
                            row.delivered_at = Some(at);
                        }
                    }
                    _ => folded = false,
                }
            }
            // `back` releasing one queued row (9f5cd250). Same fold shape as
            // `delivered`: a stamp for an id this store never recorded lands
            // nowhere and is not an unreadable line.
            Some("released") => {
                let id = v.get("id").and_then(Value::as_str).map(str::to_string);
                let at = v
                    .get("released_at")
                    .and_then(Value::as_str)
                    .or_else(|| v.get("ts").and_then(Value::as_str))
                    .map(str::to_string);
                match (id, at) {
                    (Some(id), Some(at)) => {
                        if let Some(row) = rows.iter_mut().find(|r| r.id == id) {
                            row.queued = false;
                            row.released_at = Some(at);
                        }
                    }
                    _ => folded = false,
                }
            }
            // The consent sweep stamping ONE row it auto-proceeded
            // (c706053e). Same fold shape as the two stamps above, and the
            // timeout that applied travels with the stamp rather than being
            // read back out of a config file that may since have changed.
            Some("consented") => {
                let id = v.get("id").and_then(Value::as_str).map(str::to_string);
                let at = v
                    .get("consented_at")
                    .and_then(Value::as_str)
                    .or_else(|| v.get("ts").and_then(Value::as_str))
                    .map(str::to_string);
                match (id, at) {
                    (Some(id), Some(at)) => {
                        if let Some(row) = rows.iter_mut().find(|r| r.id == id) {
                            // FIRST stamp wins, exactly like `back_at` next
                            // door: a row can only go ahead without the human
                            // once, and a second stamp must never move the
                            // moment it happened.
                            if row.consented_at.is_none() {
                                row.consented_at = Some(at);
                                row.consent_timeout_seconds =
                                    v.get("timeout_seconds").and_then(Value::as_u64);
                            }
                        }
                    }
                    _ => folded = false,
                }
            }
            _ => folded = false,
        }
        if !folded {
            warn_corrupt_jsonl_line(&path, line_no);
            unreadable.push(line_no);
        }
    }
    MailboxStore { rows, unreadable }
}

/// The undelivered rows addressed to ONE session, oldest first.
pub(crate) fn pending_for<'a>(store: &'a MailboxStore, target: &str) -> Vec<&'a Intervention> {
    store.rows.iter().filter(|r| r.delivered_at.is_none() && r.target_session == target).collect()
}

// ─── the advisor-nudge response debt (9e5eda5b) ─────────────────────────
//
// The debt both boundary doors and the cap path read (an-3). Same placement
// rule `feature_dissent_debt` (verbs/cells/dissent.rs) states for the same
// reason: an obligation read two ways at three doors is three obligations, so
// the count and its escape live HERE, beside the record and its ONE reading of
// "unanswered". Each door still writes its own headline, remedy and command —
// what is shared is a `{count, ids}`-shaped summary in, door prose out.

/// The tag a clearing decision must carry. `advisor-nudge` is also the record
/// kind: one word for one thing, so the reader who saw the nudge already knows
/// the tag to type.
pub(crate) const ADVISOR_NUDGE_KIND: &str = "advisor-nudge";

/// Every unanswered `advisor-nudge` row whose derived feature is `feature`,
/// oldest first, with the offending row ids named in full — a door that names
/// one of three sends the reader back twice.
///
/// Pure read over two stores, and that is forced by 423871d7: the supervisor is
/// a cold tick, so the debt exists only in records. The two stores are the
/// mailbox (`interventions.jsonl`, under the CONTROL root so a worktree session
/// and a supervisor tick read one store) and the decision log.
///
/// The feature is the one DERIVED ONTO the row at record time, never re-derived
/// here: the target's claim has since moved on, and re-reading it would answer
/// about today's work instead of the work the nudge was about. A row with no
/// feature — its target held no claim — therefore counts against NO feature and
/// blocks no door, which is the honest reading of "we cannot tell what work
/// this is about", never a licence to block everything.
///
/// "Unanswered" is `advisor_nudge_is_cleared` and nothing else: one reading,
/// shared by every door that arms this debt.
pub(crate) fn feature_advisor_nudge_debt(
    root: &Path,
    feature: &str,
) -> Result<crate::verbs::drivers::DebtSummary, crate::verbs::drivers::Delegate> {
    let store = read_interventions(&control_root_path(root));
    let clearing = advisor_nudge_clearing_decisions(root)?;
    let mut ids: Vec<Value> = Vec::new();
    for row in &store.rows {
        if row.kind != ADVISOR_NUDGE_KIND || row.feature.as_deref() != Some(feature) {
            continue;
        }
        if advisor_nudge_is_cleared(&clearing, &row.id)? {
            continue;
        }
        ids.push(Value::String(row.id.clone()));
    }
    Ok(crate::verbs::drivers::DebtSummary { count: ids.len(), ids })
}

/// Every ACTIVE decision tagged `advisor-nudge` — the candidate clearings, read
/// once per debt count rather than once per row.
///
/// Tag-exact and active-only, exactly as `has_dissent_deferral_decision` reads
/// its own escape: a superseded or redacted decision has stopped being the
/// answer, and a row it once cleared is owed again.
fn advisor_nudge_clearing_decisions(
    root: &Path,
) -> Result<Vec<Value>, crate::verbs::drivers::Delegate> {
    let active = crate::verbs::decisions::active_decisions(root, false)
        .map_err(|_| crate::verbs::drivers::Delegate)?;
    crate::verbs::decisions::filter_decision_events(
        active,
        &crate::verbs::decisions::DecisionFilters {
            tag: Some(ADVISOR_NUDGE_KIND.to_string()),
            ..Default::default()
        },
    )
    .map_err(|_| crate::verbs::drivers::Delegate)
}

/// Whether one of those tagged decisions NAMES this row — the per-row escape.
///
/// This DIVERGES from the dissent-deferral precedent (dissent.rs) on purpose,
/// and the divergence is the point. That escape matches tag + feature, so one
/// decision lifts the refusal for every dissent in the feature; here 9e5eda5b
/// puts the obligation on each nudge ("consult ran, or a reasoned decline
/// recorded"), so a decision clears exactly the row whose id it carries in its
/// text and nothing else. A clearing decision that names no row id clears
/// nothing — feature-level clearing is the rejected alternative, not an
/// accident of matching. Both halves are covered: "consulted, outcome X" and
/// "declined because Y" are the same shape of record, tagged the same way.
///
/// The match itself invents no rule: it is `DecisionFilters.text`, the same
/// scorer `bee decisions search --text` already answers with.
fn advisor_nudge_is_cleared(
    tagged: &[Value],
    row_id: &str,
) -> Result<bool, crate::verbs::drivers::Delegate> {
    if row_id.is_empty() {
        return Ok(false);
    }
    let named = crate::verbs::decisions::filter_decision_events(
        tagged.to_vec(),
        &crate::verbs::decisions::DecisionFilters {
            text: Some(row_id.to_string()),
            ..Default::default()
        },
    )
    .map_err(|_| crate::verbs::drivers::Delegate)?;
    Ok(!named.is_empty())
}

/// Stamp one row delivered. An unknown id is a typed refusal that writes
/// nothing; an already-delivered row is a no-op success that writes nothing
/// (the `mailbox mark` rule — a consumer retrying after a dropped response is
/// never punished). The bool is whether this call changed anything.
pub(crate) fn mark_delivered_into(
    control: &Path,
    cmd: &str,
    id: Option<&str>,
) -> Result<(Intervention, bool), String> {
    let id = id.map(one_line).filter(|s| !s.is_empty());
    let Some(id) = id else {
        return Err(format!(
            "bee {cmd}: --id is required — it is the row id `bee supervisor pending --json` prints."
        ));
    };
    let store = read_interventions(control);
    let Some(row) = store.rows.iter().find(|r| r.id == id) else {
        return Err(format!(
            "bee {cmd}: no intervention record with id {id:?}. \
             `bee supervisor pending --target-session <id> --json` lists the undelivered rows."
        ));
    };
    if row.delivered_at.is_some() {
        return Ok((row.clone(), false));
    }
    let at = now_iso();
    let event = json!({"ts": at, "event": "delivered", "id": row.id, "delivered_at": at});
    if append_jsonl(&interventions_path(control), &event).is_err() {
        return Err(format!("bee {cmd}: could not append to the intervention mailbox."));
    }
    let mut stamped = row.clone();
    stamped.delivered_at = Some(at);
    Ok((stamped, true))
}

// ─── urgent notification (c80debd7) ─────────────────────────

/// The desktop notifier this machine already has. Deliberately ONE program
/// name and no provider abstraction: c80debd7 asks for an immediate notice,
/// not a notification subsystem. A host without it simply never notifies —
/// `spawn_notifier` swallows that, and the mailbox row is the durable half
/// either way.
const NOTIFIER: &str = "notify-send";

/// `supervisor.notify` out of the merged tracked+overlay config, defaulting to
/// ENABLED. Absent, non-boolean, or an unreadable config all read as enabled:
/// the opt-out has to be typed on purpose, because a danger notice silenced by
/// a typo is worse than one that fires when it was not wanted.
fn notify_enabled(control: &Path) -> bool {
    crate::state::read_config_raw(control)
        .get("supervisor")
        .and_then(Value::as_object)
        .and_then(|m| m.get("notify"))
        .map(|v| v != &Value::Bool(false))
        .unwrap_or(true)
}

/// THE INJECTABLE SEAM: the argv of the one notification a row earns, or
/// `None` when it earns none. Pure — it reads no clock, spawns nothing, and
/// touches no disk — so the tests assert exactly what would be run without a
/// notification ever appearing on anyone's desktop.
///
/// `None` for every non-`urgent` kind (an ordinary intervention reaches the
/// human through a report, never a popup), for `enabled == false`, and for a
/// row queued behind an open away window (9f5cd250, effect two) — the queue is
/// spelled here as a law rather than left to follow from the kind, so a queued
/// row can never earn an immediate path by some other route.
pub(crate) fn notifier_argv(row: &Intervention, enabled: bool) -> Option<Vec<String>> {
    if !enabled || row.queued || row.kind != "urgent" {
        return None;
    }
    Some(vec![
        NOTIFIER.to_string(),
        "--urgency".to_string(),
        "critical".to_string(),
        "--app-name".to_string(),
        "bee".to_string(),
        format!("bee supervisor URGENT — {}", row.target_session),
        row.question.clone(),
    ])
}

/// Fire and forget. EVERY failure is ignored on purpose: a missing notifier, a
/// notifier that exits non-zero, a host with no desktop at all — none of them
/// may fail the record, panic, or block. The child is spawned detached with all
/// three standard streams on the null device and is never waited on, so a
/// notifier that hangs cannot hold the verb open.
fn spawn_notifier(argv: &[String]) {
    let Some((program, rest)) = argv.split_first() else {
        return;
    };
    let _ = std::process::Command::new(program)
        .args(rest)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}

/// Build the argv for a freshly written row and hand it to `spawn`. Returns
/// what it built (`None` = nothing to fire), which is the whole observable
/// half: the spawn's outcome is deliberately unobservable, because the record
/// is green whatever the notifier did.
fn notify_urgent_with(
    control: &Path,
    row: &Intervention,
    spawn: impl FnOnce(&[String]),
) -> Option<Vec<String>> {
    let argv = notifier_argv(row, notify_enabled(control))?;
    spawn(&argv);
    Some(argv)
}

/// The verb-level step: exactly ONE best-effort notification, immediately,
/// in-process, on a successful urgent write.
fn notify_urgent(control: &Path, row: &Intervention) -> Option<Vec<String>> {
    notify_urgent_with(control, row, spawn_notifier)
}

// ─── turn-boundary delivery (c80debd7) ──────────────────────────────────

/// One pending row as the turn boundary spells it to the AGENT session it is
/// addressed to. Ordinary interventions reach the HUMAN only through a report
/// (c80debd7), so this wording talks to the agent and asks — the question text
/// is already an open question with no asserted fault (`check_question`), and
/// nothing is added to it here.
///
/// An escalation (the second time one point comes up) and an `urgent` row (the
/// danger class of c80debd7) are the two kinds marked differently: their line
/// is prefixed so it reads as urgent. There is ONE renderer for all three
/// kinds — an urgent row is an ordinary mailbox row on the wire, and a second
/// renderer would be a second place the prefix could drift.
pub(crate) fn delivery_line(row: &Intervention) -> String {
    if row.kind == "escalation" || row.kind == "urgent" {
        format!("bee supervisor URGENT: {}", row.question)
    } else if row.kind == "broker-notice" {
        format!("bee broker: {}", row.question)
    } else {
        format!("bee supervisor: {}", row.question)
    }
}

/// The READ half of turn-boundary delivery: the undelivered rows addressed to
/// `target`, oldest first, as `(row id, line)` pairs. `root` is a WORK root —
/// the mailbox's control root is resolved in here, so the caller (the
/// UserPromptSubmit hook) never learns where the store lives or how a row
/// folds. Total: a missing or unreadable store reads as "nothing pending".
pub(crate) fn pending_delivery_for_session(root: &Path, target: &str) -> Vec<(String, String)> {
    let target = one_line(target);
    if target.is_empty() {
        return Vec::new();
    }
    let control = control_root_path(root);
    let store = read_interventions(&control);
    pending_for(&store, &target).into_iter().map(|r| (r.id.clone(), delivery_line(r))).collect()
}

/// The WRITE half: stamp one row delivered, addressed by work root the same
/// way. An error is the caller's to swallow — a row that fails to stamp stays
/// pending and is offered again at the next turn boundary, which is the safe
/// direction: c80debd7 forbids repeating a point, so a line is only ever
/// printed once its stamp is on disk.
pub(crate) fn mark_delivered_for_session(root: &Path, id: &str) -> Result<(), String> {
    mark_delivered_into(&control_root_path(root), "supervisor mark-delivered", Some(id)).map(|_| ())
}

// ─── the presence mark (Phase 3, 9f5cd250) ──────────────────────────────

/// One away window, folded from its two events. A window with no `back_at` is
/// OPEN; a closed one carries the `away_at`/`back_at` pair the WakeReport is
/// written over (effect one).
#[derive(Debug, Clone)]
pub(crate) struct PresenceWindow {
    pub(crate) id: String,
    pub(crate) away_at: String,
    pub(crate) note: Option<String>,
    pub(crate) back_at: Option<String>,
}

impl PresenceWindow {
    /// The `away` event as it is appended — the window minus what `back` owns.
    fn away_event(&self) -> Value {
        json!({"ts": self.away_at, "event": "away", "id": self.id, "note": self.note})
    }

    pub(crate) fn to_value(&self) -> Value {
        json!({
            "id": self.id,
            "away_at": self.away_at,
            "note": self.note,
            "back_at": self.back_at,
            "open": self.back_at.is_none(),
        })
    }

    /// `None` for anything missing a required field — read exactly like a
    /// parse failure by every caller.
    fn from_away_event(v: &Value) -> Option<Self> {
        let m = v.as_object()?;
        let non_empty = |name: &str| {
            m.get(name).and_then(Value::as_str).map(str::to_string).filter(|s| !s.is_empty())
        };
        Some(Self {
            id: non_empty("id")?,
            away_at: non_empty("ts")?,
            note: non_empty("note"),
            back_at: None,
        })
    }
}

pub(crate) struct PresenceStore {
    /// Folded windows, oldest first.
    pub(crate) windows: Vec<PresenceWindow>,
    /// 1-based line numbers that did not fold into anything.
    pub(crate) unreadable: Vec<usize>,
}

/// Read the presence store oldest-first, folding `back` onto its `away`. A
/// missing store reads as PRESENT (nobody has ever marked away), never an
/// error; an unreadable line warns and is skipped with its number. A duplicate
/// id keeps the first window, and a `back` naming no known window has nothing
/// to fold onto — the same rules the mailbox fold uses next door.
pub(crate) fn read_presence(control: &Path) -> PresenceStore {
    let path = presence_path(control);
    let Ok(text) = std::fs::read_to_string(&path) else {
        return PresenceStore { windows: Vec::new(), unreadable: Vec::new() };
    };
    let mut windows: Vec<PresenceWindow> = Vec::new();
    let mut unreadable: Vec<usize> = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        let line_no = i + 1;
        if js_trim(raw).is_empty() {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(raw) else {
            warn_corrupt_jsonl_line(&path, line_no);
            unreadable.push(line_no);
            continue;
        };
        let mut folded = true;
        match v.get("event").and_then(Value::as_str) {
            Some("away") => match PresenceWindow::from_away_event(&v) {
                Some(w) => {
                    if !windows.iter().any(|x| x.id == w.id) {
                        windows.push(w);
                    }
                }
                None => folded = false,
            },
            Some("back") => {
                let id = v.get("id").and_then(Value::as_str).map(str::to_string);
                let at = v
                    .get("back_at")
                    .and_then(Value::as_str)
                    .or_else(|| v.get("ts").and_then(Value::as_str))
                    .map(str::to_string);
                match (id, at) {
                    (Some(id), Some(at)) => {
                        if let Some(w) = windows.iter_mut().find(|w| w.id == id)
                            && w.back_at.is_none() {
                                w.back_at = Some(at);
                            }
                    }
                    _ => folded = false,
                }
            }
            _ => folded = false,
        }
        if !folded {
            warn_corrupt_jsonl_line(&path, line_no);
            unreadable.push(line_no);
        }
    }
    PresenceStore { windows, unreadable }
}

/// THE shared read surface, half one: the open window, or `None` when the
/// human is present. `away` refuses a second window, so there is at most one;
/// the newest open window is answered either way rather than guessing.
pub(crate) fn current_window(control: &Path) -> Option<PresenceWindow> {
    read_presence(control).windows.into_iter().rev().find(|w| w.back_at.is_none())
}

/// THE shared read surface, half two: the most recently CLOSED window — the
/// `away_at`/`back_at` pair the WakeReport uses as its report window, so that
/// report never re-derives this fold.
pub(crate) fn last_closed_window(control: &Path) -> Option<PresenceWindow> {
    read_presence(control).windows.into_iter().rev().find(|w| w.back_at.is_some())
}

/// Open a window. Validate, then append — the same seam shape the two stores
/// beside it use, so a refusal leaves the store byte-identical (still absent
/// included).
pub(crate) fn away_into(
    control: &Path,
    cmd: &str,
    note: Option<&str>,
) -> Result<PresenceWindow, String> {
    if let Some(open) = current_window(control) {
        return Err(format!(
            "bee {cmd}: presence is already away since {} (window {}). Close that window with \
             `bee supervisor back` before opening another.",
            open.away_at, open.id
        ));
    }
    let note = note.map(one_line).filter(|s| !s.is_empty());
    if let Some(text) = &note
        && text.chars().count() > MAX_NOTE_CHARS {
            return Err(format!(
                "bee {cmd}: --note is {} characters; it is one line on a report \
                 ({MAX_NOTE_CHARS} max).",
                text.chars().count()
            ));
        }
    let win = PresenceWindow { id: new_row_id(), away_at: now_iso(), note, back_at: None };
    if append_jsonl(&presence_path(control), &win.away_event()).is_err() {
        return Err(format!("bee {cmd}: could not append to the presence store."));
    }
    Ok(win)
}

/// Close the open window and RELEASE what queued behind it: one `released`
/// event per queued mailbox row, which clears the flag on the next fold. The
/// closed window is returned with the ids it released.
///
/// The window is closed FIRST on purpose: if a release append fails, presence
/// still reads present and the row simply stays flagged, which a later read can
/// see. The other order would leave the human away with an emptied queue.
pub(crate) fn back_into(
    control: &Path,
    cmd: &str,
) -> Result<(PresenceWindow, Vec<String>), String> {
    let Some(open) = current_window(control) else {
        return Err(format!(
            "bee {cmd}: presence is present — there is no open away window to close. \
             `bee supervisor away` opens one."
        ));
    };
    let at = now_iso();
    let event = json!({"ts": at, "event": "back", "id": open.id, "back_at": at});
    if append_jsonl(&presence_path(control), &event).is_err() {
        return Err(format!("bee {cmd}: could not append to the presence store."));
    }
    let mut closed = open;
    closed.back_at = Some(at.clone());

    let mut released: Vec<String> = Vec::new();
    for row in read_interventions(control).rows.iter().filter(|r| r.queued) {
        let ev = json!({"ts": at, "event": "released", "id": row.id, "released_at": at});
        if append_jsonl(&interventions_path(control), &ev).is_ok() {
            released.push(row.id.clone());
        }
    }
    // The WakeReport is rendered HERE, on the one path that closes a window,
    // so no caller can close one and skip the report. Storing it is
    // idempotent per window id (`ensure_report_for_window`), which is what
    // makes "exactly one report" a property of the store rather than of this
    // call site. The notification is the verb's half — see `run_back`.
    ensure_report_for_window(control, &closed, &released);
    Ok((closed, released))
}

/// How many mailbox rows are still queued behind an open window — the one
/// number `presence` and a later report both want, counted in one place.
pub(crate) fn queued_count(control: &Path) -> usize {
    read_interventions(control).rows.iter().filter(|r| r.queued).count()
}

// ─── silence-is-consent (Phase 4, second half — c706053e) ───────────────

// c706053e allows a NARROW opt-in silence-is-consent mode, and every word of
// that sentence is a constraint made structural here rather than left as a
// habit:
//
//   NARROW. It reaches exactly ONE thing: a mailbox row of kind
//   `intervention` that sup-8 stamped `queued` while the human was away. A
//   gate, an `urgent` row, an `escalation` and a one-way-door low-confidence
//   ask are each refused BY NAME by ONE predicate (`consent_refusal`), never
//   by an inline condition at a call site — a scope spread across call sites
//   is a scope that drifts, and this one is the whole point of the mode.
//
//   OPT-IN, AND FAIL CLOSED. The switch is `supervisor.consent` in
//   .bee/config.json — the same config seam `supervisor.notify` uses — read as
//   `{enabled: bool, timeout_seconds: number}`. Absent, not an object, not
//   exactly `true`, or carrying no usable timeout: all OFF. That is the
//   OPPOSITE default to `notify`, on purpose. Guessing wrong about a
//   notification costs a popup nobody wanted; guessing wrong here means going
//   ahead without the human, so the guess is never taken. OFF also means the
//   path does not exist at runtime: `consent_sweep_into` reads the switch,
//   finds it off, and returns before it opens the mailbox.
//
//   THE TIMEOUT IS DETERMINISTIC. It is a number the HUMAN wrote in config,
//   compared against a clock this layer reads ONCE per tick. No model supplies
//   it and no model decides an ask has waited long enough — `bee supervisor
//   consent-sweep` is a pure tick, and an enabled switch with no usable
//   timeout is OFF rather than "on with some default", because inventing that
//   default here is exactly the model-supplied timeout c706053e forbids.
//
//   EVERY AUTO-PROCEED LEAVES TWO MARKS. The row is stamped `consented_at`
//   with the timeout that applied, and ONE decision is logged into bee's own
//   decision log naming the row, the point key and the elapsed time. The
//   decision is written FIRST: a row whose decision could not be written is
//   NOT proceeded and simply stays queued. An auto-proceed that left no record
//   is the one failure mode this whole mode is judged on, so the ordering is
//   the guarantee, not the comment.
//
//   AND IT IS SAID OUT LOUD. An auto-proceeded row takes the FIRST line of the
//   WakeReport's "What needs you", above every other item whatever sup-9's
//   impact order says, marked `WENT AHEAD WITHOUT YOU`; the report's next
//   action points at it; and the count reaches sup-10's one metrics line as
//   its own two-sided counter.
//
// NOTHING HERE READS OR WRITES A GATE. No gate, no gate-bypass level, no
// approval record is touched on this path. c706053e is a recorded exception in
// the gate_bypass SPIRIT, never a second door into it — `gate` is a word in
// the kind space this predicate refuses, not a state it consults.

/// The marker an auto-proceeded row wears everywhere it is rendered. It is
/// deliberately blunt: the one thing a human must never have to INFER from a
/// report is that something already happened without them.
pub(crate) const CONSENT_MARKER: &str = "WENT AHEAD WITHOUT YOU";

/// The impact-if-wrong rank of an auto-proceeded row — above `urgent` (4) and
/// therefore above every rank `needs_you_rank` can return. 66c4c251 orders the
/// report by impact-if-wrong, and nothing on a report is worse to get wrong
/// than a thing that has already been done.
const CONSENT_RANK: u8 = 5;

/// The config key, inside the same `supervisor` object `notify` lives in.
const CONSENT_KEY: &str = "consent";

/// The shortest timeout that means anything. Zero would make "silence is
/// consent" mean "consent", and a sub-second one is the same thing with a
/// decimal point in it.
const CONSENT_MIN_TIMEOUT_SECONDS: f64 = 1.0;

/// How long the sweep waits for the decision store's own lock. The same bound
/// `decisions log` itself uses, because it IS that store's lock.
const CONSENT_LOCK_RETRIES: u32 = 15;

/// The switch, resolved. There is no third state: everything that is not a
/// well-formed enabled record is `CONSENT_OFF`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ConsentConfig {
    pub(crate) enabled: bool,
    pub(crate) timeout_seconds: u64,
}

/// OFF — and off is the only thing a bad read can produce.
pub(crate) const CONSENT_OFF: ConsentConfig = ConsentConfig { enabled: false, timeout_seconds: 0 };

/// Read `supervisor.consent` out of a raw config value. PURE and TOTAL, so the
/// malformed shapes are walked in tests as VALUES rather than as files, and
/// every one of them lands on the same closed answer.
pub(crate) fn parse_consent(raw: Option<&Value>) -> ConsentConfig {
    let Some(Value::Object(m)) = raw else { return CONSENT_OFF };
    // Exactly `true`, never "truthy". A `"yes"`, a `1` or a `"true"` is a
    // config somebody guessed at, and a guess must not switch this on.
    if m.get("enabled") != Some(&Value::Bool(true)) {
        return CONSENT_OFF;
    }
    let seconds = match m.get("timeout_seconds") {
        Some(Value::Number(n)) => n.as_f64(),
        _ => None,
    };
    match seconds.filter(|s| s.is_finite() && *s >= CONSENT_MIN_TIMEOUT_SECONDS) {
        None => CONSENT_OFF,
        Some(s) => ConsentConfig { enabled: true, timeout_seconds: s as u64 },
    }
}

/// The switch of one control root, through the same merged tracked+overlay
/// config seam `notify_enabled` reads — one config door for this module.
fn consent_config(control: &Path) -> ConsentConfig {
    parse_consent(
        crate::state::read_config_raw(control)
            .get("supervisor")
            .and_then(Value::as_object)
            .and_then(|m| m.get(CONSENT_KEY)),
        )
}

/// Why an ask is NOT eligible. Every case c706053e names is its OWN variant,
/// so a refusal is asserted by name rather than as a bare `false` — a boolean
/// guard cannot tell you which law it enforced, and a law nobody can name is a
/// law that quietly loses a member.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ConsentRefusal {
    /// A gate. Never, under any config, at any timeout: permission is the
    /// human's, and c706053e says gates always wait.
    Gate,
    /// The danger class of c80debd7. A danger notice is never answered by
    /// nobody answering it.
    Urgent,
    /// The second pass on one point. It already went unanswered once — that is
    /// what made it an escalation.
    Escalation,
    /// A kind this mode was not designed for. Closed by default: an unknown
    /// kind is refused, never allowed through on the grounds that no rule
    /// mentioned it.
    UnknownKind,
    /// A one-way door asked about with no answer to offer (a8f4b8ab: "one-way
    /// door + low confidence always waits").
    OneWayLowConfidence,
    /// Not queued behind an away window — the human was here to answer.
    NotQueued,
    /// Already auto-proceeded once. A thing can only go ahead without you the
    /// first time.
    AlreadyConsented,
}

impl ConsentRefusal {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            ConsentRefusal::Gate => "gate",
            ConsentRefusal::Urgent => "urgent",
            ConsentRefusal::Escalation => "escalation",
            ConsentRefusal::UnknownKind => "unknown-kind",
            ConsentRefusal::OneWayLowConfidence => "one-way-low-confidence",
            ConsentRefusal::NotQueued => "not-queued",
            ConsentRefusal::AlreadyConsented => "already-consented",
        }
    }
}

/// The signals that mark a ONE-WAY door. An intervention is BY CONSTRUCTION
/// the low-confidence half of a8f4b8ab's predicate — `check_question` makes it
/// an open question with no suggested answer, which IS the supervisor saying
/// it does not know — so the door is the half left to decide, and these are
/// the two day-1 signals of da7cb49b that name one.
const ONE_WAY_SIGNALS: [&str; 2] = ["danger-op", "big-decision"];

/// The facts the predicate judges. `kind` is the SAME kind space
/// `needs_you_rank` ranks — the three mailbox kinds plus `gate` and `question`
/// off the waiting-on mark — so an ask the report can SHOW is an ask this
/// predicate can REFUSE, in one vocabulary rather than two.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ConsentAsk<'a> {
    pub(crate) kind: &'a str,
    pub(crate) signal: &'a str,
    pub(crate) queued: bool,
    pub(crate) already_consented: bool,
}

impl<'a> ConsentAsk<'a> {
    fn from_row(row: &'a Intervention) -> Self {
        Self {
            kind: &row.kind,
            signal: &row.signal,
            queued: row.queued,
            already_consented: row.consented_at.is_some(),
        }
    }

    /// A GATE, as this predicate sees one. The sweep can never actually be
    /// handed one — it walks the mailbox, and a gate is not a mailbox row — so
    /// this exists to keep the refusal a LAW rather than an accident of what
    /// the caller happens to iterate over. Nothing here reads gate state: the
    /// word `gate` is a member of the kind space, never a door consulted.
    //
    // Only the law test calls it, and it stays in the source anyway: the
    // refusal is spelled beside the predicate it belongs to, never only inside
    // the test that checks it.
    #[allow(dead_code)]
    pub(crate) fn gate() -> ConsentAsk<'static> {
        ConsentAsk { kind: "gate", signal: "none", queued: true, already_consented: false }
    }
}

/// THE predicate. `None` means eligible; anything else names the law that
/// refused it. Every call site of the sweep goes through this and only this.
pub(crate) fn consent_refusal(ask: &ConsentAsk) -> Option<ConsentRefusal> {
    match ask.kind {
        "gate" => return Some(ConsentRefusal::Gate),
        "urgent" => return Some(ConsentRefusal::Urgent),
        "escalation" => return Some(ConsentRefusal::Escalation),
        "intervention" => {}
        _ => return Some(ConsentRefusal::UnknownKind),
    }
    if ONE_WAY_SIGNALS.contains(&ask.signal) {
        return Some(ConsentRefusal::OneWayLowConfidence);
    }
    if !ask.queued {
        return Some(ConsentRefusal::NotQueued);
    }
    if ask.already_consented {
        return Some(ConsentRefusal::AlreadyConsented);
    }
    None
}

/// Was this ask AUTO-PROCEEDED inside this window? One owner for the question,
/// because the report's third section, its last section and the metrics
/// counter all ask it and must never disagree.
fn auto_proceeded_in(row: &Intervention, win: &PresenceWindow) -> bool {
    row.consented_at.as_deref().map(|at| in_window(at, win)).unwrap_or(false)
}

/// Was this ask ever queued behind THIS window — the pool an auto-proceed
/// count is honestly measured against? Three stamps can say so and any one is
/// enough: the row was recorded inside the window, `back` released it inside
/// the window, or the sweep proceeded it inside the window.
fn queued_behind(row: &Intervention, win: &PresenceWindow) -> bool {
    let ever_queued = row.queued || row.released_at.is_some() || row.consented_at.is_some();
    let touched = in_window(&row.ts, win)
        || row.released_at.as_deref().map(|at| in_window(at, win)).unwrap_or(false)
        || auto_proceeded_in(row, win);
    ever_queued && touched
}

/// How long an ask has been waiting, in seconds, against a clock the caller
/// read ONCE. `None` when the stamp is not a readable date or the arithmetic
/// runs backwards — an age that cannot be read is never "old enough".
fn age_seconds(now_ms: f64, ts: &str) -> Option<f64> {
    let then = parse_iso_ms(ts)?;
    let secs = (now_ms - then) / 1000.0;
    (secs.is_finite() && secs >= 0.0).then_some(secs)
}

/// MARK ONE of an auto-proceed: one `decide` event in bee's OWN decision log,
/// at the same control root every supervisor store sits at, under that store's
/// own lock and in that store's own event shape (`decisions log` and `cells`'
/// `log_decision` write this same object).
///
/// It is deliberately NOT the `decisions log` VERB path. That path resolves a
/// mutation target, requires a `--relation`, and can refuse outright on a
/// taxonomy that wants tags — and a refusal there would produce an
/// auto-proceed that left no record, which is the one outcome this mode may
/// not have. This narrow write cannot refuse for a reason that has nothing to
/// do with consent.
///
/// The text is assembled from STRUCTURED fields only: the row id (8 hex), the
/// point key (a validated slug), the target session (one collapsed line) and
/// two numbers. The question's free text is deliberately not copied in — the
/// row id is one `bee supervisor pending` away, and model-written prose does
/// not belong inside a record that reads as bee's own agreement.
fn log_consent_decision(
    control: &Path,
    cmd: &str,
    row: &Intervention,
    elapsed_seconds: u64,
    timeout_seconds: u64,
) -> Result<String, String> {
    let id = rsv::pseudo_uuid_v4();
    let event = json!({
        "id": id,
        "type": "decide",
        "date": now_iso(),
        "decision": format!(
            "Silence is consent: supervisor intervention {} on point {} went ahead without the \
             human after {elapsed_seconds}s.",
            row.id, row.point_key
        ),
        "rationale": format!(
            "supervisor.consent is enabled with timeout_seconds={timeout_seconds}. The queued \
             non-gate ask for session {} waited {elapsed_seconds}s unanswered, so the \
             deterministic sweep `bee supervisor consent-sweep` proceeded it (c706053e). No \
             gate and no gate-bypass level was read or written.",
            row.target_session
        ),
        "alternatives": Value::Null,
        "scope": "repo",
        "source": "supervisor",
        "confidence": Value::Null,
        "tags": ["orchestration"],
        "relation": "none",
    });
    let guard = crate::verbs::decisions::acquire_decisions_lock(control, CONSENT_LOCK_RETRIES)
        .map_err(|why| format!("bee {cmd}: {why}"))?;
    let wrote = append_jsonl(&decisions_log_path(control), &event);
    drop(guard);
    if wrote.is_err() {
        return Err(format!(
            "bee {cmd}: could not append to the decision log, so nothing was proceeded — an \
             auto-proceed with no record is not allowed to happen."
        ));
    }
    Ok(id)
}

/// What one sweep tick did.
pub(crate) struct ConsentSweep {
    pub(crate) config: ConsentConfig,
    /// The clock, read ONCE for the whole tick.
    pub(crate) at: String,
    /// The rows this tick proceeded, already stamped.
    pub(crate) proceeded: Vec<Intervention>,
    /// The decision-log ids it wrote — one per proceeded row, same order.
    pub(crate) decisions: Vec<String>,
    /// Every queued row it did NOT proceed, with the law that refused it. A
    /// sweep that quietly does nothing is indistinguishable from a broken one,
    /// so the tick says which rule stopped each row rather than leaving the
    /// operator to guess.
    pub(crate) skipped: Vec<(String, &'static str)>,
}

/// THE deterministic tick. It reads the switch, reads the clock once, and
/// auto-proceeds every ELIGIBLE queued ask whose age has passed the human's
/// timeout. Nothing about it is a judgement: eligibility is one predicate, the
/// timeout is one config number, and the clock is arithmetic.
///
/// An unwritable decision log stops the tick with a typed error. Rows already
/// proceeded in this same tick keep BOTH their marks and stay proceeded; the
/// row that failed keeps neither and stays queued, so the next tick picks it
/// up exactly where this one stopped.
pub(crate) fn consent_sweep_into(control: &Path, cmd: &str) -> Result<ConsentSweep, String> {
    let config = consent_config(control);
    let at = now_iso();
    let mut sweep = ConsentSweep {
        config,
        at: at.clone(),
        proceeded: Vec::new(),
        decisions: Vec::new(),
        skipped: Vec::new(),
    };
    // OFF means the path does not exist at runtime — no mailbox read, no clock
    // arithmetic, no write, nothing to render.
    if !config.enabled {
        return Ok(sweep);
    }
    let Some(now_ms) = parse_iso_ms(&at) else {
        return Err(format!("bee {cmd}: could not read the clock as an ISO-8601 stamp ({at})."));
    };
    for row in read_interventions(control).rows {
        if let Some(why) = consent_refusal(&ConsentAsk::from_row(&row)) {
            sweep.skipped.push((row.id.clone(), why.as_str()));
            continue;
        }
        let Some(elapsed) = age_seconds(now_ms, &row.ts) else {
            sweep.skipped.push((row.id.clone(), "unreadable-age"));
            continue;
        };
        if elapsed <= config.timeout_seconds as f64 {
            sweep.skipped.push((row.id.clone(), "still-inside-the-timeout"));
            continue;
        }
        let elapsed = elapsed.round() as u64;
        // MARK ONE, and first. A row whose record cannot be written is not
        // proceeded at all.
        let decision = log_consent_decision(control, cmd, &row, elapsed, config.timeout_seconds)?;
        // MARK TWO.
        let event = json!({
            "ts": at,
            "event": "consented",
            "id": row.id,
            "consented_at": at,
            "timeout_seconds": config.timeout_seconds,
            "elapsed_seconds": elapsed,
            "decision": decision,
        });
        if append_jsonl(&interventions_path(control), &event).is_err() {
            return Err(format!("bee {cmd}: could not append to the intervention mailbox."));
        }
        let mut stamped = row;
        stamped.consented_at = Some(at.clone());
        stamped.consent_timeout_seconds = Some(config.timeout_seconds);
        sweep.proceeded.push(stamped);
        sweep.decisions.push(decision);
    }
    Ok(sweep)
}

// ─── the WakeReport (Phase 3, second half — 9f5cd250 + 66c4c251) ────────

/// The four sections, in the ONE order 9f5cd250 fixes. Every renderer and
/// every test reads THIS constant, so a heading can never drift in one of the
/// two and stay green in the other.
pub(crate) const REPORT_SECTIONS: [&str; 4] =
    ["## What happened", "## What was decided", "## What needs you", "## Next action"];

/// The hard bound of 9f5cd250. Ten lines is FOUR headings plus six lines of
/// content, and the truncation below is part of that shape, never a bug: an
/// honest report that would run long keeps its highest-impact items and says
/// how many it dropped.
const REPORT_MAX_LINES: usize = 10;

/// One item is one LINE, and a line a human has to scroll is not a line they
/// read. Longer text is clipped with an ellipsis rather than wrapped — the
/// count 9f5cd250 bounds is lines, and the full text is always one
/// `bee supervisor pending` or `bee decisions show` away.
const MAX_ITEM_CHARS: usize = 110;

/// Where the rendered reports live, one JSON row per window:
///   {ts, window_id, away_at, back_at, markdown, lines, more}
fn reports_path(control: &Path) -> PathBuf {
    supervisor_dir(control).join("reports.jsonl")
}

/// The decision log of the SAME root the presence window lives at. The report
/// reads bee's existing surfaces (da7cb49b) and re-roots none of them: the
/// supervisor's own three stores sit at the control root, so its "what was
/// decided" half reads the control root's log too, and one worktree's report
/// never disagrees with another's about which window it covers.
fn decisions_log_path(control: &Path) -> PathBuf {
    control.join(".bee").join("decisions.jsonl")
}

/// One rendered line plus the two keys that ORDER it.
///
/// `needs_human` is a7e6f237's flag and is the FIRST key: a line only the
/// human can answer prints above every line that is merely important. `rank`
/// is impact-if-wrong (66c4c251) and orders inside each group; equal keys keep
/// store order, which a stable sort gives for free.
#[derive(Debug, Clone)]
struct ReportItem {
    needs_human: bool,
    rank: u8,
    text: String,
}

/// The ONE comparison every ordering of report items goes through: flag first
/// (a7e6f237), then impact-if-wrong (66c4c251), both descending. Written once
/// so the section order and the truncation's keep-list can never disagree.
fn report_order(a: &ReportItem, b: &ReportItem) -> std::cmp::Ordering {
    b.needs_human.cmp(&a.needs_human).then(b.rank.cmp(&a.rank))
}

/// Impact-if-wrong for one observation row: the day-1 signal set of da7cb49b,
/// danger first. A signal-less row is the floor — it was worth recording, but
/// nothing about it says "getting this wrong costs".
fn observation_rank(signal: &str) -> u8 {
    match signal {
        "danger-op" => 4,
        // A lead that stopped with unfinished work is the one row whose whole
        // value is being READ on return — at the `_ => 0` floor it is the
        // first line a busy report truncates, which is exactly the report it
        // exists for. Above the poor-work signals, below the danger class.
        "dead-lead" => 3,
        "big-decision" => 2,
        "struggling-loop" => 1,
        _ => 0,
    }
}

/// Impact-if-wrong for one row of "what needs you" (66c4c251): urgent before
/// escalation before intervention, with a GATE the human is waited on for
/// sitting between the danger class and a second ask about one point — a gate
/// blocks a whole session, an escalation blocks one point.
fn needs_you_rank(kind: &str) -> u8 {
    match kind {
        "urgent" => 4,
        "gate" => 3,
        "escalation" => 2,
        _ => 1,
    }
}

/// One line, clipped to something a human reads at a glance.
fn clip(text: &str) -> String {
    let text = one_line(text);
    if text.chars().count() <= MAX_ITEM_CHARS {
        return text;
    }
    let kept: String = text.chars().take(MAX_ITEM_CHARS - 1).collect();
    format!("{}…", kept.trim_end())
}

/// Does this ISO-8601 stamp fall inside the window? Every timestamp compared
/// here is written by `now_iso` (or by the decision log, which uses the same
/// UTC `…Z` millisecond spelling), and that format sorts lexicographically —
/// so this is a string comparison on purpose, with no date parsing to get
/// wrong. A window with no `back_at` is still open and has no upper bound.
fn in_window(ts: &str, win: &PresenceWindow) -> bool {
    if ts < win.away_at.as_str() {
        return false;
    }
    match win.back_at.as_deref() {
        Some(back) => ts <= back,
        None => true,
    }
}

/// "What happened" — the observation rows the cold ticks wrote inside the
/// window. Store order, ranked by signal.
fn collect_happened(control: &Path, win: &PresenceWindow) -> Vec<ReportItem> {
    read_observations(control)
        .rows
        .iter()
        .filter(|r| in_window(&r.ts, win))
        .map(|r| ReportItem {
            // An observation is something that HAPPENED, never an open ask —
            // nothing here is waiting on the human's answer (a7e6f237).
            needs_human: false,
            rank: observation_rank(&r.signal),
            text: format!("- {}: {}", r.signal, clip(&r.note)),
        })
        .collect()
}

/// Whether a decision event closed a ONE-WAY door (66c4c251). The decision log
/// carries no explicit door field, so this reads the irreversible member it
/// DOES carry: an event that retires an already-agreed decision, by type or by
/// a non-empty `supersedes`. Undoing one of those means restoring a rule two
/// moves back, while an ordinary `decide` is simply logged over. The fuller
/// confidence×door predicate is Phase 4's (a8f4b8ab), and lands with the
/// metrics that can measure it.
fn decision_is_one_way(e: &Value) -> bool {
    if e.get("type").and_then(Value::as_str) == Some("supersede") {
        return true;
    }
    match e.get("supersedes") {
        Some(Value::String(s)) => !js_trim(s).is_empty(),
        Some(Value::Array(a)) => !a.is_empty(),
        _ => false,
    }
}

/// "What was decided" — decision-log events whose timestamp falls inside the
/// window. Nothing is re-derived here and nothing new is stored: this is the
/// existing log, filtered by the existing window.
fn collect_decided(control: &Path, win: &PresenceWindow) -> Vec<ReportItem> {
    let mut items = Vec::new();
    for e in crate::verbs::decisions::read_jsonl(&decisions_log_path(control)) {
        match e.get("type").and_then(Value::as_str) {
            Some("decide") | Some("supersede") => {}
            _ => continue,
        }
        let Some(date) = e.get("date").and_then(Value::as_str) else { continue };
        if !in_window(date, win) {
            continue;
        }
        let Some(text) = e.get("decision").and_then(Value::as_str) else { continue };
        let text = clip(text);
        if text.is_empty() {
            continue;
        }
        items.push(ReportItem {
            // Already decided, so nothing here needs deciding (a7e6f237).
            needs_human: false,
            rank: if decision_is_one_way(&e) { 2 } else { 1 },
            text: format!("- {text}"),
        });
    }
    items
}

/// The live waiting-on mark of the control root, as `(kind, subject)`, or
/// `None`. `turn-end` is deliberately not a member: it is the ordinary end of
/// a turn with nothing owed, so putting it under "what needs you" would be the
/// report crying wolf. Total — a missing or unreadable state file reads as no
/// mark, never an error.
fn live_waiting_on(control: &Path) -> Option<(String, String)> {
    let text = std::fs::read_to_string(crate::state::state_path(control)).ok()?;
    let v: Value = serde_json::from_str(&text).ok()?;
    let m = v.get("waiting_on")?.as_object()?;
    let kind = m.get("kind")?.as_str()?.to_string();
    let subject = js_trim(m.get("subject")?.as_str()?).to_string();
    if subject.is_empty() || !matches!(kind.as_str(), WAITING_ON_GATE | WAITING_ON_QUESTION) {
        return None;
    }
    Some((kind, subject))
}

/// "What needs you" — the queued rows `back` just released, the urgent rows
/// that came in during the window (never queued, and still the human's to
/// answer), and the waiting-on mark. Store order inside a rank.
fn collect_needs_you(control: &Path, win: &PresenceWindow, released: &[String]) -> Vec<ReportItem> {
    let mut items = Vec::new();
    for row in read_interventions(control).rows.iter() {
        let is_released = released.iter().any(|id| id == &row.id);
        let is_urgent_in_window = row.kind == "urgent" && in_window(&row.ts, win);
        // c706053e: a row that went ahead without the human is on this list
        // whatever else is true of it, and it is on it FIRST.
        let went_ahead = auto_proceeded_in(row, win);
        if !is_released && !is_urgent_in_window && !went_ahead {
            continue;
        }
        let item = if went_ahead {
            ReportItem {
                // Flagged YES whatever its kind: an ask that went ahead
                // without the human is the one line on this list they must
                // not miss (c706053e), so a7e6f237's first sort key must
                // never push it below a row that is merely waiting.
                needs_human: true,
                // Above every rank `needs_you_rank` can return, deliberately.
                // sup-9 orders this section by impact-if-wrong; an ask that was
                // already answered by nobody outranks every ask still waiting.
                rank: CONSENT_RANK,
                text: clip(&format!(
                    "- {CONSENT_MARKER}: {} ({}) went ahead after {}s — {}",
                    row.kind,
                    row.target_session,
                    row.consent_timeout_seconds.unwrap_or(0),
                    row.question
                )),
            }
        } else {
            ReportItem {
                needs_human: needs_human_decision(&row.kind),
                rank: needs_you_rank(&row.kind),
                text: format!("- {} ({}): {}", row.kind, row.target_session, clip(&row.question)),
            }
        };
        items.push(item);
    }
    if let Some((kind, subject)) = live_waiting_on(control) {
        items.push(ReportItem {
            needs_human: needs_human_decision(&kind),
            rank: needs_you_rank(&kind),
            text: format!("- waiting on you ({kind}): {}", clip(&subject)),
        });
    }
    for (id, question) in crate::verbs::cells::parked_cells(control) {
        items.push(ReportItem {
            needs_human: needs_human_decision(WAITING_ON_QUESTION),
            rank: needs_you_rank(WAITING_ON_QUESTION),
            text: format!(
                "- parked question ({id}): {} — {}",
                clip(&question),
                crate::verbs::cells::answer_remedy(&id)
            ),
        });
    }
    items
}

/// The ONE next-action line. It names the single highest-impact thing to do
/// and its command, in exactly the order the section above is ranked, so the
/// report's last section never disagrees with its third.
fn next_action_line(
    control: &Path,
    win: &PresenceWindow,
    released: &[String],
    decided: usize,
    happened: usize,
) -> String {
    let store = read_interventions(control);
    // c706053e first, above the urgent row: the section above ranks an
    // auto-proceeded ask top, and this line must never disagree with it. What
    // already happened is checked before what still needs doing.
    if let Some(row) = store.rows.iter().find(|r| auto_proceeded_in(r, win)) {
        return clip(&format!(
            "- {CONSENT_MARKER} — check what went ahead: `bee supervisor pending \
             --target-session {}`",
            row.target_session
        ));
    }
    let urgent = store
        .rows
        .iter()
        .find(|r| r.kind == "urgent" && in_window(&r.ts, win) && r.delivered_at.is_none());
    if let Some(row) = urgent {
        return format!(
            "- Answer the urgent question first: `bee supervisor pending --target-session {}`",
            row.target_session
        );
    }
    let waiting = live_waiting_on(control);
    if let Some((_, subject)) = waiting.as_ref().filter(|(k, _)| k == WAITING_ON_GATE) {
        return format!("- Answer the gate waiting on you: {}", clip(subject));
    }
    let read_the_queue = || {
        format!(
            "- Read the {} queued question(s): `bee supervisor pending --target-session <id>`",
            released.len()
        )
    };
    // a7e6f237 splits what was one branch. A released row the HUMAN must
    // decide (escalation, urgent, advisor-nudge) now sorts above the waiting
    // `question` in the section above, so it must sit above it here too; a
    // released `intervention` is a session's own ask and does not, and then
    // the question waiting on the human is the higher line. Without this
    // split, the flag would reorder the third section and leave the fourth
    // pointing at the row it no longer puts first.
    let released_needs_human = store
        .rows
        .iter()
        .any(|r| released.iter().any(|id| id == &r.id) && needs_human_decision(&r.kind));
    if released_needs_human {
        return read_the_queue();
    }
    if let Some((_, subject)) = waiting {
        return format!("- Answer the question waiting on you: {}", clip(&subject));
    }
    if !released.is_empty() {
        return read_the_queue();
    }
    if decided + happened > 0 {
        return "- Nothing needs you — skim the two sections above and carry on.".to_string();
    }
    "- Nothing needs you.".to_string()
}

/// Render the four sections into markdown of AT MOST `REPORT_MAX_LINES` lines.
/// Pure — no clock, no disk — so the whole shape law is one assertion over a
/// value, not a walk of the store.
///
/// THE BUDGET. Four headings, the one next-action line and the ONE metrics
/// line (66c4c251) are fixed, and each of the three content sections keeps at
/// least one line (its highest-impact item, or a plain statement that nothing
/// happened). That floor is 9 lines, which leaves 1 for further items. When
/// more items than that are honest, the LAST line becomes a `+N more` count
/// and the spare drops to 0: the report never silently drops an item, and it
/// never lies by printing "nothing happened" over a section whose items were
/// cut.
///
/// The metrics line is a FIXED content line inside the first section, never a
/// ranked item, so a report always carries its health readout — the four
/// sections and the ten-line ceiling of 9f5cd250 do not move; the readout
/// takes one of the six content lines that ceiling already allowed.
///
/// Returns the markdown and the number of items it could not fit.
fn render_report_markdown(
    happened: &[ReportItem],
    decided: &[ReportItem],
    needs: &[ReportItem],
    next_action: &str,
    metrics: &str,
) -> (String, usize) {
    let empty_text = ["- Nothing happened.", "- Nothing was decided.", "- Nothing needs you."];
    // Needs-human-decision first (a7e6f237), then impact-if-wrong descending
    // (66c4c251); `sort_by` is stable, so equal keys keep the order the store
    // handed them over in — the order inside each group never wobbles.
    let mut sections: Vec<Vec<ReportItem>> =
        vec![happened.to_vec(), decided.to_vec(), needs.to_vec()];
    for section in sections.iter_mut() {
        section.sort_by(report_order);
    }

    let extras: usize = sections.iter().map(|s| s.len().saturating_sub(1)).sum();
    // 4 headings + one line per content section + the metrics line + the
    // next-action line.
    const FLOOR: usize = 4 + 3 + 1 + 1;
    let (allowance, more) = if FLOOR + extras <= REPORT_MAX_LINES {
        (extras, 0)
    } else {
        // The `+N more` count takes the last line, so the content budget loses
        // one.
        let allowance = REPORT_MAX_LINES - 1 - FLOOR;
        (allowance, extras - allowance)
    };

    // Which extra items survive: the same two keys the sections were ordered
    // by — needs-human-decision first, then highest impact — ties broken by
    // section order and then store order (the order this vector is built in,
    // kept by a stable sort). One comparison for both, so truncation can never
    // drop a line the order above put on top.
    let mut candidates: Vec<(bool, u8, usize, usize)> = Vec::new();
    for (si, section) in sections.iter().enumerate() {
        for (ii, item) in section.iter().enumerate().skip(1) {
            candidates.push((item.needs_human, item.rank, si, ii));
        }
    }
    candidates.sort_by_key(|a| std::cmp::Reverse((a.0, a.1)));
    let kept: Vec<(usize, usize)> =
        candidates.iter().take(allowance).map(|(_, _, si, ii)| (*si, *ii)).collect();

    let mut lines: Vec<String> = Vec::new();
    for (si, section) in sections.iter().enumerate() {
        lines.push(REPORT_SECTIONS[si].to_string());
        if section.is_empty() {
            lines.push(empty_text[si].to_string());
        } else {
            for (ii, item) in section.iter().enumerate() {
                if ii == 0 || kept.contains(&(si, ii)) {
                    lines.push(item.text.clone());
                }
            }
        }
        if si == 0 {
            // The ONE metrics line of 66c4c251, on a fixed line rather than as
            // a ranked item: a health readout that truncation can drop is a
            // health readout the report does not carry.
            lines.push(one_line(metrics));
        }
    }
    lines.push(REPORT_SECTIONS[3].to_string());
    lines.push(one_line(next_action));
    if more > 0 {
        lines.push(format!("+{more} more"));
    }
    debug_assert!(lines.len() <= REPORT_MAX_LINES, "the report ran long: {lines:?}");
    (lines.join("\n"), more)
}

/// One rendered report, exactly as it is stored and read back.
#[derive(Debug, Clone)]
pub(crate) struct WakeReport {
    pub(crate) window_id: String,
    pub(crate) away_at: String,
    pub(crate) back_at: String,
    pub(crate) ts: String,
    pub(crate) markdown: String,
    pub(crate) more: usize,
}

impl WakeReport {
    fn to_value(&self) -> Value {
        json!({
            "ts": self.ts,
            "window_id": self.window_id,
            "away_at": self.away_at,
            "back_at": self.back_at,
            "markdown": self.markdown,
            "lines": self.markdown.lines().count(),
            "more": self.more,
        })
    }

    /// `None` for anything missing a required field — read exactly like a
    /// parse failure by every caller, the same rule the three stores beside
    /// this one use.
    fn from_value(v: &Value) -> Option<Self> {
        let m = v.as_object()?;
        let non_empty = |name: &str| {
            m.get(name).and_then(Value::as_str).map(str::to_string).filter(|s| !s.is_empty())
        };
        Some(Self {
            window_id: non_empty("window_id")?,
            away_at: non_empty("away_at")?,
            back_at: non_empty("back_at")?,
            ts: non_empty("ts")?,
            markdown: non_empty("markdown")?,
            more: m.get("more").and_then(Value::as_u64).unwrap_or(0) as usize,
        })
    }
}

pub(crate) struct ReportStore {
    /// Stored reports, oldest first, at most one per window.
    pub(crate) rows: Vec<WakeReport>,
    /// 1-based line numbers that did not read as a report.
    pub(crate) unreadable: Vec<usize>,
}

/// Read the stored reports oldest-first. EXACTLY ONCE is enforced on the read
/// side too: a second row for a window already present is passed over, so even
/// a store that somehow grew a duplicate answers with the first report and the
/// same bytes for ever.
pub(crate) fn read_reports(control: &Path) -> ReportStore {
    let path = reports_path(control);
    let Ok(text) = std::fs::read_to_string(&path) else {
        return ReportStore { rows: Vec::new(), unreadable: Vec::new() };
    };
    let mut rows: Vec<WakeReport> = Vec::new();
    let mut unreadable: Vec<usize> = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        let line_no = i + 1;
        if js_trim(raw).is_empty() {
            continue;
        }
        match serde_json::from_str::<Value>(raw).ok().as_ref().and_then(WakeReport::from_value) {
            Some(rep) => {
                if !rows.iter().any(|r| r.window_id == rep.window_id) {
                    rows.push(rep);
                }
            }
            None => {
                warn_corrupt_jsonl_line(&path, line_no);
                unreadable.push(line_no);
            }
        }
    }
    ReportStore { rows, unreadable }
}

/// The stored report for one window, or `None`.
pub(crate) fn report_for_window(control: &Path, window_id: &str) -> Option<WakeReport> {
    read_reports(control).rows.into_iter().find(|r| r.window_id == window_id)
}

/// Build the report for a closed window from records that already exist: the
/// observation rows in the window, the decision-log events in the window, the
/// queued rows `back` just released plus any urgent row, and the waiting-on
/// mark. Nothing here is a new subsystem and nothing here writes.
fn build_wake_report(control: &Path, win: &PresenceWindow, released: &[String]) -> WakeReport {
    let happened = collect_happened(control, win);
    let decided = collect_decided(control, win);
    let needs = collect_needs_you(control, win, released);
    let next = next_action_line(control, win, released, decided.len(), happened.len());
    // The health readout is computed here, out of the same records — one more
    // read of stores this function already reads, and never a new subsystem.
    let metrics = metrics_report_line(&health_metrics(control, win));
    let (markdown, more) = render_report_markdown(&happened, &decided, &needs, &next, &metrics);
    WakeReport {
        window_id: win.id.clone(),
        away_at: win.away_at.clone(),
        back_at: win.back_at.clone().unwrap_or_default(),
        ts: now_iso(),
        markdown,
        more,
    }
}

/// EXACTLY ONE report per window (9f5cd250). The store is keyed by window id
/// and this is the ONE door into it: a window that already carries a report
/// gets that report back untouched, so a second `back` — or any second call
/// through any path — can never render a second one, and `report` always
/// answers with the same bytes.
///
/// `None` only when the row could not be appended; the caller treats that the
/// way `back` treats every other best-effort half — the window is already
/// closed and the release events are already on disk.
pub(crate) fn ensure_report_for_window(
    control: &Path,
    win: &PresenceWindow,
    released: &[String],
) -> Option<WakeReport> {
    if let Some(existing) = report_for_window(control, &win.id) {
        return Some(existing);
    }
    let rep = build_wake_report(control, win, released);
    if append_jsonl(&reports_path(control), &rep.to_value()).is_err() {
        return None;
    }
    Some(rep)
}

/// The report's half of the sup-7 notifier seam. It is a SIBLING of
/// `notifier_argv`, not a second transport: same program, same detached
/// `spawn_notifier`, same `supervisor.notify` opt-out. It is not that function
/// called with a made-up mailbox row, because a WakeReport is not an urgent
/// intervention — it is the calm one-per-window notice 9f5cd250 asks for, so
/// it carries normal urgency and says what it is.
pub(crate) fn report_notifier_argv(rep: &WakeReport, enabled: bool) -> Option<Vec<String>> {
    if !enabled {
        return None;
    }
    let last = rep.markdown.lines().last().unwrap_or("").to_string();
    Some(vec![
        NOTIFIER.to_string(),
        "--urgency".to_string(),
        "normal".to_string(),
        "--app-name".to_string(),
        "bee".to_string(),
        "bee supervisor — welcome back".to_string(),
        one_line(&last),
    ])
}

/// Build the report notification and hand it to `spawn`. Returns what it built
/// (`None` = nothing to fire); the spawn's outcome is deliberately
/// unobservable, exactly like the urgent path — a failed notifier never fails
/// `back`.
fn notify_report_with(
    control: &Path,
    rep: &WakeReport,
    spawn: impl FnOnce(&[String]),
) -> Option<Vec<String>> {
    let argv = report_notifier_argv(rep, notify_enabled(control))?;
    spawn(&argv);
    Some(argv)
}

/// The verb-level step: exactly ONE best-effort notification per closed
/// window, fired where the urgent one is — at the verb, never inside the store
/// seam, so nothing but a real `bee supervisor back` ever reaches a desktop.
fn notify_report(control: &Path, rep: &WakeReport) -> Option<Vec<String>> {
    notify_report_with(control, rep, spawn_notifier)
}

// ─── health counters (Phase 4, first half — 66c4c251 + a8f4b8ab) ────────

// 66c4c251 asks the report to carry "a small health-metric set with two-sided
// bands". Two properties make that set honest, and both are structural here
// rather than a habit:
//
//   1. EVERY NUMBER IS DERIVED. A counter is computed by this deterministic
//      layer out of records bee already holds — cell files, the decision log,
//      the mailbox, the observation store. Nothing here asks a model for a
//      number and nothing here reads a number a worker reported about itself
//      (a8f4b8ab: "measured by the harness, never self-reported").
//   2. A BAND HAS TWO SIDES. Each counter carries a LOW bound and a HIGH
//      bound, and `below-band` is rendered exactly as loudly as `above-band`:
//      a supervisor that never speaks is as broken as one that never stops,
//      and a metric set that can only say "too much" cannot see that half.
//
// `not-measurable` is a FIRST-CLASS verdict, never a quiet synonym for
// `in-band`. A counter with no usable input has said nothing, and a report
// that renders silence as health is the exact failure these counters exist to
// catch. Every counter therefore carries its SAMPLE COUNT too, so a band
// verdict on 2 samples never reads like one on 200.
//
// The verb:
//   supervisor metrics [--window <id>] [--json]
//
// With no --window it measures the last CLOSED presence window through sup-8's
// shared surface (`last_closed_window`); with --window it measures the named
// one, open or closed. It reads and computes; it writes nothing.
//
// The REPORT's half is exactly ONE line (see `metrics_report_line`). The
// WakeReport's four sections and its ten-line ceiling do not move: the metrics
// line takes one of the six content lines the ceiling already allowed.
//
// One thing this code deliberately cannot do: the earned-autonomy streak of
// 66c4c251 is reported as a NUMBER and nothing else. Raising silence-is-consent
// is EARNED, and the human still flips the switch — so no path here writes a
// config key, a consent level or any other switch.

/// Escalations per capped cell, LOW. Zero is the good end: an escalation is
/// the remedy the frequency cap names, never a target to hit.
const BAND_ESCALATIONS_LOW: f64 = 0.0;
/// Escalations per capped cell, HIGH. More than one escalation for every two
/// capped cells means the same points keep coming back after being raised.
const BAND_ESCALATIONS_HIGH: f64 = 0.5;

/// Blocked rate, LOW. Zero is the good end: a window where nothing blocked is
/// a window whose plan held.
const BAND_BLOCKED_LOW: f64 = 0.0;
/// Blocked rate, HIGH. One cell in four blocked says the plan is wrong, not
/// the work — that is a re-plan, not more attempts.
const BAND_BLOCKED_HIGH: f64 = 0.25;

/// Wrong-assumption rate, LOW. Zero is the good end here: the "nobody is
/// checking" failure shows up as a silent supervisor in the self-answered
/// band below, and measuring one symptom in two counters double-counts it.
const BAND_WRONG_ASSUMPTION_LOW: f64 = 0.0;
/// Wrong-assumption rate, HIGH. One decision in five later superseded means
/// the decisions are being taken before the facts are in.
const BAND_WRONG_ASSUMPTION_HIGH: f64 = 0.2;

/// Self-answered band, LOW. A supervisor whose ticks NEVER end in silence is
/// manufacturing questions to justify itself — under one tick in ten quiet is
/// that failure, and it is why this band has a bottom at all.
const BAND_SELF_ANSWERED_LOW: f64 = 0.1;
/// Self-answered band, HIGH. Over nine ticks in ten quiet is an observer that
/// has stopped observing — the same failure from the other side.
const BAND_SELF_ANSWERED_HIGH: f64 = 0.9;

/// Earned-autonomy streak, LOW. 66c4c251 spells the earn window as 40–60
/// tasks with zero human-reversed one-way decisions; under 40 it is not
/// earned yet, and that is a below-band reading, not a failure.
const BAND_STREAK_LOW: f64 = 40.0;
/// Earned-autonomy streak, HIGH. Past 60 the streak is above the earn window
/// and the switch is still un-flipped — a fact for the human to read, never a
/// permission for this code to take.
const BAND_STREAK_HIGH: f64 = 60.0;

/// Same-region repeat, LOW. Zero repeats is the good end.
const BAND_SAME_REGION_LOW: f64 = 0.0;
/// Same-region repeat, HIGH. Zero as well: a8f4b8ab makes TWO consecutive
/// submissions in the same region the signal, so the first such pair is
/// already out of band.
const BAND_SAME_REGION_HIGH: f64 = 0.0;

/// Auto-proceeded asks, LOW — and the HIGH bound is the same number. Zero is
/// both ends on purpose: silence-is-consent is an opt-in exception (c706053e),
/// so ANY use of it is worth saying on the report's one metrics line. It is
/// not an alarm, it is a fact the human is told rather than left to find.
const BAND_AUTO_PROCEEDED_LOW: f64 = 0.0;
/// Auto-proceeded asks, HIGH. See the low bound — deliberately identical.
const BAND_AUTO_PROCEEDED_HIGH: f64 = 0.0;

/// The literal state where no ask ever queued behind the window. An empty pool
/// is not "zero went ahead without you" — it is nothing to count, and the same
/// first-class `not-measurable` rule the six counters beside it obey.
const NO_QUEUED_ASK_STATE: &str = "no queued asks in this window";

/// The report's metrics line when every counter is healthy.
const METRICS_IN_BAND_LINE: &str = "- metrics in band";

/// One counter's verdict against its band. `NotMeasurable` is a member of
/// this enum precisely so it can never be spelled as `InBand` by accident.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Verdict {
    BelowBand,
    InBand,
    AboveBand,
    NotMeasurable,
}

impl Verdict {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Verdict::BelowBand => "below-band",
            Verdict::InBand => "in-band",
            Verdict::AboveBand => "above-band",
            Verdict::NotMeasurable => "not-measurable",
        }
    }

    /// Does this verdict belong on the report's one metrics line? Everything
    /// except `in-band` does — and `below-band` is on that list for exactly
    /// the same reason `above-band` is.
    pub(crate) fn is_worth_saying(self) -> bool {
        !matches!(self, Verdict::InBand)
    }
}

/// What a counter's value COUNTS. A rate reads as a fraction; a streak or a
/// repeat count is a whole number, and printing `12.00` for twelve cells
/// would be a number pretending to a precision it does not have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unit {
    Rate,
    Count,
}

/// One health counter, judged.
#[derive(Debug, Clone)]
pub(crate) struct Counter {
    /// The stable name, as `--json` answers it.
    pub(crate) name: &'static str,
    /// The short name the one report line uses.
    pub(crate) label: &'static str,
    pub(crate) unit: Unit,
    /// `None` for exactly one reason: the counter is not measurable.
    pub(crate) value: Option<f64>,
    /// How many records the value was computed over. A band verdict on 2
    /// samples must never read like one on 200, so this travels with it.
    pub(crate) samples: usize,
    pub(crate) low: f64,
    pub(crate) high: f64,
    pub(crate) verdict: Verdict,
    /// The named literal state when there is no usable input. `None` means
    /// the ordinary no-samples case, which the sample count already explains.
    pub(crate) state: Option<&'static str>,
}

/// Build one counter and JUDGE it in the same place, so nothing can compute a
/// value and forget its verdict. Zero samples is `not-measurable` even when a
/// ratio could be spelled: 0/0 is not 0, and a band verdict over nothing is
/// the exact lie this whole surface is built to refuse.
fn counter(
    name: &'static str,
    label: &'static str,
    unit: Unit,
    low: f64,
    high: f64,
    value: Option<f64>,
    samples: usize,
    state: Option<&'static str>,
) -> Counter {
    let measurable = samples > 0 && value.map(f64::is_finite).unwrap_or(false);
    let verdict = match value {
        Some(v) if measurable && v < low => Verdict::BelowBand,
        Some(v) if measurable && v > high => Verdict::AboveBand,
        Some(_) if measurable => Verdict::InBand,
        _ => Verdict::NotMeasurable,
    };
    Counter {
        name,
        label,
        unit,
        value: if measurable { value } else { None },
        samples,
        low,
        high,
        verdict,
        state: if measurable { None } else { state },
    }
}

impl Counter {
    fn fmt_value(&self, v: f64) -> String {
        match self.unit {
            Unit::Rate => format!("{v:.2}"),
            Unit::Count => format!("{v:.0}"),
        }
    }

    fn to_value(&self) -> Value {
        json!({
            "name": self.name,
            "value": self.value,
            "samples": self.samples,
            "band": {"low": self.low, "high": self.high},
            "unit": match self.unit { Unit::Rate => "rate", Unit::Count => "count" },
            "verdict": self.verdict.as_str(),
            "state": self.state,
        })
    }

    /// The verb's line: value, verdict, sample count and the band it was
    /// judged against, so the number is arguable rather than magic.
    fn line(&self) -> String {
        match self.value {
            Some(v) => format!(
                "- {}: {} {} (n={}, band {}–{})",
                self.name,
                self.fmt_value(v),
                self.verdict.as_str(),
                self.samples,
                self.fmt_value(self.low),
                self.fmt_value(self.high)
            ),
            None => format!(
                "- {}: not-measurable — {} (n={})",
                self.name,
                self.state.unwrap_or("no records in this window"),
                self.samples
            ),
        }
    }

    /// The compact spelling the report's one line uses.
    fn short(&self) -> String {
        match self.value {
            Some(v) => format!(
                "{} {} {} (n={})",
                self.label,
                self.fmt_value(v),
                match self.verdict {
                    Verdict::BelowBand => "below band",
                    Verdict::AboveBand => "above band",
                    _ => "in band",
                },
                self.samples
            ),
            None => match self.state {
                Some(state) => format!("{} ({state})", self.label),
                None => self.label.to_string(),
            },
        }
    }
}

/// The whole counter set for one window.
pub(crate) struct HealthMetrics {
    pub(crate) window: PresenceWindow,
    pub(crate) counters: Vec<Counter>,
}

impl HealthMetrics {
    fn names_where(&self, f: impl Fn(&Counter) -> bool) -> Vec<&'static str> {
        self.counters.iter().filter(|c| f(c)).map(|c| c.name).collect()
    }

    pub(crate) fn to_value(&self) -> Value {
        json!({
            "window": self.window.to_value(),
            "counters": self.counters.iter().map(Counter::to_value).collect::<Vec<_>>(),
            "out_of_band": self.names_where(|c| {
                matches!(c.verdict, Verdict::BelowBand | Verdict::AboveBand)
            }),
            "not_measurable": self.names_where(|c| c.verdict == Verdict::NotMeasurable),
        })
    }

    fn text(&self) -> String {
        let head = format!(
            "Health counters for away window {} ({} → {}).",
            self.window.id,
            self.window.away_at,
            self.window.back_at.as_deref().unwrap_or("still open")
        );
        let body: Vec<String> = self.counters.iter().map(Counter::line).collect();
        format!("{head}\n{}", body.join("\n"))
    }
}

// ─── the records the counters read ──────────────────────────────────────

/// Every cell record of the CONTROL root, as the raw JSON objects `bee cells`
/// already writes. This derives nothing new: a counter reads only fields a
/// cell carries today (`status`, `trace.capped_at`, `trace.claimed_at`,
/// `trace.attempts`, `trace.files_changed`). Fail-open like every other read
/// in this module — an unreadable cell file is skipped, never a crash — and
/// the `archive` child is a directory, never a cell.
fn read_cells(control: &Path) -> Vec<Value> {
    let dir = control.join(".bee").join("cells");
    let Ok(rd) = std::fs::read_dir(&dir) else { return Vec::new() };
    let mut out: Vec<Value> = Vec::new();
    for entry in rd.flatten() {
        if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            continue;
        }
        if !entry.file_name().to_string_lossy().ends_with(".json") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(entry.path()) else { continue };
        if let Ok(v) = serde_json::from_str::<Value>(&text)
            && v.is_object() {
                out.push(v);
            }
    }
    out
}

fn cell_status(cell: &Value) -> &str {
    cell.get("status").and_then(Value::as_str).unwrap_or("")
}

fn trace_str<'a>(cell: &'a Value, key: &str) -> Option<&'a str> {
    cell.get("trace")?.get(key)?.as_str().filter(|s| !s.is_empty())
}

/// The cap stamp of a cell capped INSIDE this window, or `None`.
fn capped_at_in_window<'a>(cell: &'a Value, win: &PresenceWindow) -> Option<&'a str> {
    if cell_status(cell) != "capped" {
        return None;
    }
    trace_str(cell, "capped_at").filter(|at| in_window(at, win))
}

/// Did this cell go BLOCKED inside the window? Two stamps say so and both are
/// already written: a `blocked` attempt in the revision ledger (`bee cells
/// block`), and `trace.swept_at` (the claim sweep, which blocks a cell whose
/// owner died). Reading only the first would miss every swept cell.
fn blocked_in_window(cell: &Value, win: &PresenceWindow) -> bool {
    if cell_status(cell) != "blocked" {
        return false;
    }
    if trace_str(cell, "swept_at").map(|at| in_window(at, win)).unwrap_or(false) {
        return true;
    }
    cell.get("trace")
        .and_then(|t| t.get("attempts"))
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter().any(|e| {
                e.get("verdict").and_then(Value::as_str) == Some("blocked")
                    && e.get("at")
                        .and_then(Value::as_str)
                        .map(|at| in_window(at, win))
                        .unwrap_or(false)
            })
        })
        .unwrap_or(false)
}

fn claimed_in_window(cell: &Value, win: &PresenceWindow) -> bool {
    trace_str(cell, "claimed_at").map(|at| in_window(at, win)).unwrap_or(false)
}

/// The REGION one cell touched: its recorded `files_changed`, sorted and
/// deduplicated so two spellings of one set compare equal.
fn files_changed_set(cell: &Value) -> Vec<String> {
    let mut files: Vec<String> = cell
        .get("trace")
        .and_then(|t| t.get("files_changed"))
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
        .unwrap_or_default();
    files.sort();
    files.dedup();
    files
}

fn parse_iso_ms(iso: &str) -> Option<f64> {
    rsv::date_parse_val(Some(&Value::String(iso.to_string()))).ok().flatten()
}

/// Every `(superseded id, date of the event that retired it)` pair in the
/// decision log — the derivable form of "this assumption turned out wrong".
fn supersede_marks(events: &[Value]) -> Vec<(String, String)> {
    let mut marks: Vec<(String, String)> = Vec::new();
    for e in events {
        let Some(date) = e.get("date").and_then(Value::as_str) else { continue };
        let mut push = |raw: &str| {
            let id = js_trim(raw);
            if !id.is_empty() {
                marks.push((id.to_string(), date.to_string()));
            }
        };
        match e.get("supersedes") {
            Some(Value::String(s)) => push(s),
            Some(Value::Array(a)) => {
                for x in a {
                    if let Some(s) = x.as_str() {
                        push(s);
                    }
                }
            }
            _ => {}
        }
    }
    marks
}

/// Did a ONE-WAY door get reversed while this cell was being worked? The span
/// is the cell's own claim-to-cap stamps, and a reversal is the irreversible
/// event the decision log actually carries (`decision_is_one_way`).
fn cell_saw_a_reversal(cell: &Value, events: &[Value]) -> bool {
    let Some(capped_at) = trace_str(cell, "capped_at") else { return false };
    let from = trace_str(cell, "claimed_at").unwrap_or(capped_at);
    events.iter().any(|e| {
        decision_is_one_way(e)
            && e.get("date")
                .and_then(Value::as_str)
                .map(|d| d >= from && d <= capped_at)
                .unwrap_or(false)
    })
}

/// THE computation. Every counter of 66c4c251 and a8f4b8ab, over ONE window,
/// out of records that already exist. No model, no self-report, no write.
pub(crate) fn health_metrics(control: &Path, win: &PresenceWindow) -> HealthMetrics {
    let cells = read_cells(control);
    let events = crate::verbs::decisions::read_jsonl(&decisions_log_path(control));
    let mailbox = read_interventions(control);
    let observations = read_observations(control);

    // (1) Escalations per capped cell. The mailbox already knows what a second
    // pass on one point is: an `escalation` row is the remedy the frequency
    // cap names, so counting them needs no new record.
    let mut capped: Vec<&Value> =
        cells.iter().filter(|c| capped_at_in_window(c, win).is_some()).collect();
    capped.sort_by(|a, b| {
        capped_at_in_window(a, win).unwrap_or("").cmp(capped_at_in_window(b, win).unwrap_or(""))
    });
    let escalations =
        mailbox.rows.iter().filter(|r| r.kind == "escalation" && in_window(&r.ts, win)).count();
    let c_escalations = counter(
        "escalations-per-capped-cell",
        "esc/cell",
        Unit::Rate,
        BAND_ESCALATIONS_LOW,
        BAND_ESCALATIONS_HIGH,
        (!capped.is_empty()).then_some(escalations as f64 / capped.len() as f64),
        capped.len(),
        None,
    );

    // (2) Blocked rate. The denominator is the cells this window WORKED —
    // claimed inside it, plus any it blocked. A swept block nulls `claimed_at`,
    // so "blocked over claimed" alone could report a rate above 1; taking the
    // union keeps the numerator a subset of its own denominator.
    let blocked = cells.iter().filter(|c| blocked_in_window(c, win)).count();
    let worked =
        cells.iter().filter(|c| claimed_in_window(c, win) || blocked_in_window(c, win)).count();
    let c_blocked = counter(
        "blocked-rate",
        "blocked",
        Unit::Rate,
        BAND_BLOCKED_LOW,
        BAND_BLOCKED_HIGH,
        (worked > 0).then_some(blocked as f64 / worked as f64),
        worked,
        None,
    );

    // (3) Wrong-assumption rate. A decision taken in the window that a LATER
    // event retired is an assumption that turned out wrong — the decision log
    // carries both halves already.
    let marks = supersede_marks(&events);
    let mut decided_in_window = 0usize;
    let mut later_superseded = 0usize;
    for e in &events {
        if !matches!(e.get("type").and_then(Value::as_str), Some("decide") | Some("supersede")) {
            continue;
        }
        let Some(date) = e.get("date").and_then(Value::as_str) else { continue };
        if !in_window(date, win) {
            continue;
        }
        decided_in_window += 1;
        let Some(id) = e.get("id").and_then(Value::as_str).filter(|s| !s.is_empty()) else {
            continue;
        };
        if marks.iter().any(|(target, at)| target == id && at.as_str() >= date) {
            later_superseded += 1;
        }
    }
    let c_assumptions = counter(
        "wrong-assumption-rate",
        "assumptions",
        Unit::Rate,
        BAND_WRONG_ASSUMPTION_LOW,
        BAND_WRONG_ASSUMPTION_HIGH,
        (decided_in_window > 0).then_some(later_superseded as f64 / decided_in_window as f64),
        decided_in_window,
        None,
    );

    // (4) Self-answered band. "Looked and chose silence" is a logged, legitimate
    // outcome (SLP §4.7) — this is the share of ticks that ended in it.
    let seen: Vec<&Observation> =
        observations.rows.iter().filter(|r| in_window(&r.ts, win)).collect();
    let silent = seen.iter().filter(|r| r.kind == "silence").count();
    let c_self_answered = counter(
        "self-answered-band",
        "self-answered",
        Unit::Rate,
        BAND_SELF_ANSWERED_LOW,
        BAND_SELF_ANSWERED_HIGH,
        (!seen.is_empty()).then_some(silent as f64 / seen.len() as f64),
        seen.len(),
        None,
    );

    // (5) Earned-autonomy streak — consecutive capped cells, newest first, with
    // zero human-reversed one-way decisions inside their own claim-to-cap span.
    // A streak crosses windows by nature, so it is counted over the whole capped
    // history UP TO the end of this window and never past it.
    let mut history: Vec<&Value> = cells
        .iter()
        .filter(|c| cell_status(c) == "capped")
        .filter(|c| match (trace_str(c, "capped_at"), win.back_at.as_deref()) {
            (Some(at), Some(end)) => at <= end,
            (Some(_), None) => true,
            _ => false,
        })
        .collect();
    history.sort_by(|a, b| {
        trace_str(a, "capped_at").unwrap_or("").cmp(trace_str(b, "capped_at").unwrap_or(""))
    });
    let mut streak = 0usize;
    for cell in history.iter().rev() {
        if cell_saw_a_reversal(cell, &events) {
            break;
        }
        streak += 1;
    }
    let c_streak = counter(
        "earned-autonomy-streak",
        "streak",
        Unit::Count,
        BAND_STREAK_LOW,
        BAND_STREAK_HIGH,
        (!history.is_empty()).then_some(streak as f64),
        history.len(),
        None,
    );

    // (6) Same-region repeat — consecutive capped cells whose recorded
    // `files_changed` sets are identical. That is the derivable form of
    // a8f4b8ab's "two submissions differing only in the same region": bee holds
    // the region each cap touched, and two caps over the same region in a row
    // is the loop the signal is about. An empty set is never a repeat — a cell
    // that recorded nothing says nothing about where it worked.
    let regions: Vec<Vec<String>> = capped.iter().map(|c| files_changed_set(c)).collect();
    let pairs = regions.len().saturating_sub(1);
    let repeats = regions.windows(2).filter(|w| !w[0].is_empty() && w[0] == w[1]).count();
    let c_same_region = counter(
        "same-region-repeat",
        "same-region",
        Unit::Count,
        BAND_SAME_REGION_LOW,
        BAND_SAME_REGION_HIGH,
        (pairs > 0).then_some(repeats as f64),
        pairs,
        None,
    );

    // (7) Auto-proceeded without you (c706053e). The POOL is every ask that
    // queued behind this window; the value is how many of them the consent
    // sweep proceeded inside it. An empty pool is not-measurable and says so —
    // rendering "0 went ahead" over a window where nothing could have is the
    // same comforting lie the six counters above already refuse.
    let pool: Vec<&Intervention> = mailbox.rows.iter().filter(|r| queued_behind(r, win)).collect();
    let auto_proceeded = pool.iter().filter(|r| auto_proceeded_in(r, win)).count();
    let c_auto_proceeded = counter(
        "auto-proceeded-without-you",
        "auto-proceeded",
        Unit::Count,
        BAND_AUTO_PROCEEDED_LOW,
        BAND_AUTO_PROCEEDED_HIGH,
        (!pool.is_empty()).then_some(auto_proceeded as f64),
        pool.len(),
        Some(NO_QUEUED_ASK_STATE),
    );

    HealthMetrics {
        window: win.clone(),
        counters: vec![
            c_escalations,
            c_blocked,
            c_assumptions,
            c_self_answered,
            c_streak,
            c_same_region,
            c_auto_proceeded,
        ],
    }
}

/// The REPORT's half of the counter set: exactly ONE line (66c4c251). It lists
/// only what is worth saying — every counter that is out of band or not
/// measurable — and says `metrics in band` when all six are healthy. An
/// `in-band` counter is deliberately unnamed here: the ten-line ceiling is the
/// whole budget, and `bee supervisor metrics` is the full surface.
pub(crate) fn metrics_report_line(m: &HealthMetrics) -> String {
    // ONE predicate decides what reaches this line, and `below-band` is inside
    // it for exactly the same reason `above-band` is.
    let worth_saying: Vec<&Counter> =
        m.counters.iter().filter(|c| c.verdict.is_worth_saying()).collect();
    if worth_saying.is_empty() {
        return METRICS_IN_BAND_LINE.to_string();
    }
    let flagged: Vec<&Counter> = worth_saying
        .iter()
        .copied()
        .filter(|c| matches!(c.verdict, Verdict::BelowBand | Verdict::AboveBand))
        .collect();
    let mut unmeasured: Vec<&Counter> = worth_saying
        .iter()
        .copied()
        .filter(|c| c.verdict == Verdict::NotMeasurable)
        .collect();
    // A counter carrying a NAMED state says more than
    // a bare label, so it leads the list: this line is clipped to one readable
    // width, and what is clipped away must be the least informative end of it.
    unmeasured.sort_by_key(|c| c.state.is_none());
    // The whole set silent: say that once, plainly, instead of listing them all
    // names.
    if flagged.is_empty() && unmeasured.len() == m.counters.len() {
        return clip(
            "- metrics: not measurable — no cells, observations or decisions in this window",
        );
    }
    let mut parts: Vec<String> = flagged.iter().map(|c| c.short()).collect();
    if !unmeasured.is_empty() {
        parts.push(format!(
            "not measurable: {}",
            unmeasured.iter().map(|c| c.short()).collect::<Vec<_>>().join(", ")
        ));
    }
    clip(&format!("- metrics: {}", parts.join("; ")))
}

// ─── argv plumbing ──────────────────────────────────────────────────────

struct Ctx {
    root: PathBuf,
    control: PathBuf,
    drift: crate::registry::Drift,
}

fn preamble(cmd: &str, pre_json: bool, t0: Instant) -> Result<Option<Ctx>, ExitCode> {
    let Ok(cwd) = std::env::current_dir() else { return Ok(None) };
    let root = match resolve_store_root_worktree(&cwd) {
        RootsWt::Go(r) => r.root,
        RootsWt::Unsupported(why) => return Err(emit_unsupported_root(&cwd, cmd, pre_json, t0, &why)),
        RootsWt::None => return Err(emit_no_root_error(&cwd, cmd, pre_json, t0)),
    };
    let control = control_root_path(&root);
    let drift = check_manifest_drift(&root);
    Ok(Some(Ctx { root, control, drift }))
}

fn flag<'a>(parsed: &'a ParsedArgs, name: &str) -> Option<&'a str> {
    parsed.flags.get(name).map(|s| js_trim(s)).filter(|s| !s.is_empty())
}

/// Every value flag `record` accepts. One list for both row shapes: which
/// ones are REQUIRED is decided by --kind, inside the validating seam.
const RECORD_FLAGS: [&str; 8] =
    ["kind", "signal", "note", "target-session", "tick", "point-key", "question", "events"];

pub fn try_native(args: &[OsString], t0: Instant) -> Option<ExitCode> {
    if args.first()?.to_str()? != "supervisor" {
        return None;
    }
    let verb = args.get(1)?.to_str()?;
    let rest = &args[2..];
    match verb {
        "record" => run_record(parse_shape(rest, &RECORD_FLAGS)?, t0),
        "list" => run_list(parse_shape(rest, &[])?, t0),
        "pending" => run_pending(parse_shape(rest, &["target-session"])?, t0),
        "mark-delivered" => run_mark_delivered(parse_shape(rest, &["id"])?, t0),
        "away" => run_away(parse_shape(rest, &["note"])?, t0),
        "back" => run_back(parse_shape(rest, &[])?, t0),
        "presence" => run_presence(parse_shape(rest, &[])?, t0),
        "report" => run_report(parse_shape(rest, &["window"])?, t0),
        "metrics" => run_metrics(parse_shape(rest, &["window"])?, t0),
        "consent-sweep" => run_consent_sweep(parse_shape(rest, &[])?, t0),
        _ => None,
    }
}

// ─── record ──────────────────────────────────────────────────────────────

fn run_record(parsed: ParsedArgs, t0: Instant) -> Option<ExitCode> {
    let cmd = "supervisor record";
    let ctx = match preamble(cmd, parsed.pre_json, t0) {
        Err(code) => return Some(code),
        Ok(c) => c?,
    };
    // Which store this row belongs in is decided by --kind and nothing else.
    // Anything not a mailbox kind — including a missing or bogus one — goes to
    // the observation seam, which owns those refusals.
    if let Some(kind) = flag(&parsed, "kind").filter(|k| MAILBOX_KINDS.contains(k)) {
        return Some(emit_intervention(&ctx, cmd, kind, &parsed, t0));
    }
    let rec = match record_into(
        &ctx.control,
        cmd,
        flag(&parsed, "kind"),
        flag(&parsed, "signal"),
        flag(&parsed, "note"),
        flag(&parsed, "target-session"),
        flag(&parsed, "tick"),
        flag(&parsed, "events"),
    ) {
        Ok(rec) => rec,
        Err(msg) => return Some(emit_error(&ctx.root, cmd, parsed.json, &msg, t0)),
    };
    let text = format!("Recorded {} ({}) in the supervisor observation store.", rec.kind, rec.signal);
    Some(emit_success(&ctx.root, cmd, parsed.json, &ctx.drift, &rec.to_value(), &text, t0))
}

fn emit_intervention(ctx: &Ctx, cmd: &str, kind: &str, parsed: &ParsedArgs, t0: Instant) -> ExitCode {
    let rec = match record_intervention_into(
        &ctx.control,
        cmd,
        kind,
        flag(parsed, "signal"),
        flag(parsed, "target-session"),
        flag(parsed, "point-key"),
        flag(parsed, "question"),
        flag(parsed, "tick"),
        flag(parsed, "events"),
    ) {
        Ok(rec) => rec,
        Err(msg) => return emit_error(&ctx.root, cmd, parsed.json, &msg, t0),
    };
    // The row is on disk; the notification is the best-effort half. It fires
    // only for `urgent`, only once, and its outcome never reaches this result.
    notify_urgent(&ctx.control, &rec);
    let text = format!(
        "Recorded {} {} for session {} on point {}.",
        rec.kind, rec.id, rec.target_session, rec.point_key
    );
    emit_success(&ctx.root, cmd, parsed.json, &ctx.drift, &rec.to_value(), &text, t0)
}

// ─── list ────────────────────────────────────────────────────────────────

fn run_list(parsed: ParsedArgs, t0: Instant) -> Option<ExitCode> {
    let cmd = "supervisor list";
    let ctx = match preamble(cmd, parsed.pre_json, t0) {
        Err(code) => return Some(code),
        Ok(c) => c?,
    };
    let store = read_observations(&ctx.control);
    let text = if store.rows.is_empty() {
        "No supervisor observations.".to_string()
    } else {
        store.rows.iter().map(Observation::line).collect::<Vec<_>>().join("\n")
    };
    let result = json!({
        "observations": store.rows.iter().map(Observation::to_value).collect::<Vec<_>>(),
        "unreadable_lines": store.unreadable,
    });
    Some(emit_success(&ctx.root, cmd, parsed.json, &ctx.drift, &result, &text, t0))
}

// ─── pending ─────────────────────────────────────────────────────────────

fn run_pending(parsed: ParsedArgs, t0: Instant) -> Option<ExitCode> {
    let cmd = "supervisor pending";
    let ctx = match preamble(cmd, parsed.pre_json, t0) {
        Err(code) => return Some(code),
        Ok(c) => c?,
    };
    let Some(target) = flag(&parsed, "target-session") else {
        let msg = format!(
            "bee {cmd}: --target-session is required — pending is answered for exactly one session."
        );
        return Some(emit_error(&ctx.root, cmd, parsed.json, &msg, t0));
    };
    let store = read_interventions(&ctx.control);
    let rows = pending_for(&store, target);
    let text = if rows.is_empty() {
        format!("No pending supervisor questions for {target}.")
    } else {
        rows.iter().map(|r| r.line()).collect::<Vec<_>>().join("\n")
    };
    let result = json!({
        "target_session": target,
        "pending": rows.iter().map(|r| r.to_value()).collect::<Vec<_>>(),
        "unreadable_lines": store.unreadable,
    });
    Some(emit_success(&ctx.root, cmd, parsed.json, &ctx.drift, &result, &text, t0))
}

// ─── mark-delivered ──────────────────────────────────────────────────────

fn run_mark_delivered(parsed: ParsedArgs, t0: Instant) -> Option<ExitCode> {
    let cmd = "supervisor mark-delivered";
    let ctx = match preamble(cmd, parsed.pre_json, t0) {
        Err(code) => return Some(code),
        Ok(c) => c?,
    };
    let (rec, changed) = match mark_delivered_into(&ctx.control, cmd, flag(&parsed, "id")) {
        Ok(out) => out,
        Err(msg) => return Some(emit_error(&ctx.root, cmd, parsed.json, &msg, t0)),
    };
    let text = if changed {
        format!("Marked {} {} delivered to session {}.", rec.kind, rec.id, rec.target_session)
    } else {
        format!("{} {} was already delivered; nothing changed.", rec.kind, rec.id)
    };
    let mut result = rec.to_value();
    result["changed"] = Value::Bool(changed);
    Some(emit_success(&ctx.root, cmd, parsed.json, &ctx.drift, &result, &text, t0))
}

// ─── away / back / presence ──────────────────────────────────────────────

fn run_away(parsed: ParsedArgs, t0: Instant) -> Option<ExitCode> {
    let cmd = "supervisor away";
    let ctx = match preamble(cmd, parsed.pre_json, t0) {
        Err(code) => return Some(code),
        Ok(c) => c?,
    };
    let win = match away_into(&ctx.control, cmd, flag(&parsed, "note")) {
        Ok(win) => win,
        Err(msg) => return Some(emit_error(&ctx.root, cmd, parsed.json, &msg, t0)),
    };
    let text = format!(
        "Away since {} (window {}). Non-urgent supervisor questions queue quietly until \
         `bee supervisor back`; urgent alerts still come through.",
        win.away_at, win.id
    );
    Some(emit_success(&ctx.root, cmd, parsed.json, &ctx.drift, &win.to_value(), &text, t0))
}

fn run_back(parsed: ParsedArgs, t0: Instant) -> Option<ExitCode> {
    let cmd = "supervisor back";
    let ctx = match preamble(cmd, parsed.pre_json, t0) {
        Err(code) => return Some(code),
        Ok(c) => c?,
    };
    let (win, released) = match back_into(&ctx.control, cmd) {
        Ok(out) => out,
        Err(msg) => return Some(emit_error(&ctx.root, cmd, parsed.json, &msg, t0)),
    };
    // `back_into` already stored the ONE report for this window; this reads it
    // back rather than rendering a second copy, and fires the single
    // best-effort notification 9f5cd250 asks for. A window can only be closed
    // once (a second `back` is refused above), so reaching here IS the
    // exactly-once boundary for that notification — and whatever the notifier
    // does, `back` is already green.
    let report = report_for_window(&ctx.control, &win.id);
    if let Some(rep) = report.as_ref() {
        notify_report(&ctx.control, rep);
    }
    let head = format!(
        "Back at {}. Away window {} opened at {}; {} queued question(s) released.",
        win.back_at.as_deref().unwrap_or("-"),
        win.id,
        win.away_at,
        released.len()
    );
    let text = match report.as_ref() {
        Some(rep) => format!("{head}\n\n{}", rep.markdown),
        None => head,
    };
    let mut result = win.to_value();
    result["released"] = json!(released);
    result["report"] = report.as_ref().map(WakeReport::to_value).unwrap_or(Value::Null);
    Some(emit_success(&ctx.root, cmd, parsed.json, &ctx.drift, &result, &text, t0))
}

// ─── report ──────────────────────────────────────────────────────────────

/// READ ONLY. This verb never renders a report: `back` did that once, at the
/// moment the window closed, and re-rendering later would answer with a
/// different report than the one the human was notified about. Called twice,
/// it returns the same bytes because it returns the same stored row.
fn run_report(parsed: ParsedArgs, t0: Instant) -> Option<ExitCode> {
    let cmd = "supervisor report";
    let ctx = match preamble(cmd, parsed.pre_json, t0) {
        Err(code) => return Some(code),
        Ok(c) => c?,
    };
    let store = read_reports(&ctx.control);
    let wanted = flag(&parsed, "window");
    let found = match wanted {
        Some(id) => match store.rows.iter().find(|r| r.window_id == id) {
            Some(rep) => Some(rep),
            None => {
                let msg = format!(
                    "bee {cmd}: no WakeReport for window {id:?}. \
                     `bee supervisor report --json` answers with the newest one, and \
                     `bee supervisor presence --json` names the last closed window."
                );
                return Some(emit_error(&ctx.root, cmd, parsed.json, &msg, t0));
            }
        },
        // No --window is "the window I just came back from", read through
        // sup-8's shared surface rather than re-derived here. The newest
        // stored report is the fallback for the odd case where the last
        // closed window carries none.
        None => match last_closed_window(&ctx.control) {
            Some(w) => store
                .rows
                .iter()
                .find(|r| r.window_id == w.id)
                .or_else(|| store.rows.last()),
            None => store.rows.last(),
        },
    };
    let text = match found {
        Some(rep) => rep.markdown.clone(),
        None => "No WakeReport has been written yet — one is rendered when `bee supervisor back` \
                 closes an away window."
            .to_string(),
    };
    let result = json!({
        "report": found.map(WakeReport::to_value),
        "unreadable_lines": store.unreadable,
    });
    Some(emit_success(&ctx.root, cmd, parsed.json, &ctx.drift, &result, &text, t0))
}

// ─── metrics ─────────────────────────────────────────────────────────────

/// READ AND COMPUTE ONLY. Every number comes from a record bee already holds,
/// and nothing on this path writes a store, a config key or a consent level —
/// the earned-autonomy streak is answered as a NUMBER, and flipping the switch
/// stays the human's (66c4c251).
fn run_metrics(parsed: ParsedArgs, t0: Instant) -> Option<ExitCode> {
    let cmd = "supervisor metrics";
    let ctx = match preamble(cmd, parsed.pre_json, t0) {
        Err(code) => return Some(code),
        Ok(c) => c?,
    };
    let win = match flag(&parsed, "window") {
        Some(id) => match read_presence(&ctx.control).windows.into_iter().find(|w| w.id == id) {
            Some(w) => w,
            None => {
                let msg = format!(
                    "bee {cmd}: no away window {id:?}. \
                     `bee supervisor presence --json` names the open window and the last \
                     closed one."
                );
                return Some(emit_error(&ctx.root, cmd, parsed.json, &msg, t0));
            }
        },
        // No --window is "the window I just came back from", read through
        // sup-8's shared surface rather than re-derived here.
        None => match last_closed_window(&ctx.control) {
            Some(w) => w,
            None => {
                let msg = format!(
                    "bee {cmd}: no closed away window to measure. \
                     `bee supervisor away` opens one and `bee supervisor back` closes it; \
                     `--window <id>` measures a named window, open or closed."
                );
                return Some(emit_error(&ctx.root, cmd, parsed.json, &msg, t0));
            }
        },
    };
    let metrics = health_metrics(&ctx.control, &win);
    let text = metrics.text();
    Some(emit_success(&ctx.root, cmd, parsed.json, &ctx.drift, &metrics.to_value(), &text, t0))
}

// ─── consent-sweep ───────────────────────────────────────────────────────

/// THE DETERMINISTIC TICK of c706053e, and the whole runtime surface of
/// silence-is-consent. It reads one config key and one clock; no model is
/// consulted about whether an ask has waited long enough, and no gate or
/// gate-bypass level is read or written on this path.
///
/// With the switch off it writes nothing at all and says so, naming the exact
/// key that would turn it on — the mode is opt-in, so the verb's job with the
/// switch off is to be boring and honest about it.
fn run_consent_sweep(parsed: ParsedArgs, t0: Instant) -> Option<ExitCode> {
    let cmd = "supervisor consent-sweep";
    let ctx = match preamble(cmd, parsed.pre_json, t0) {
        Err(code) => return Some(code),
        Ok(c) => c?,
    };
    let sweep = match consent_sweep_into(&ctx.control, cmd) {
        Ok(sweep) => sweep,
        Err(msg) => return Some(emit_error(&ctx.root, cmd, parsed.json, &msg, t0)),
    };
    let text = if !sweep.config.enabled {
        "Silence-is-consent is off, so nothing was proceeded. It is opt-in: set \
         supervisor.consent to {\"enabled\": true, \"timeout_seconds\": <n>} in .bee/config.json. \
         Gates, urgent alerts and escalations never take this path at any setting."
            .to_string()
    } else if sweep.proceeded.is_empty() {
        format!(
            "Silence-is-consent is on with a {}s timeout. No queued question had waited that \
             long; nothing went ahead.",
            sweep.config.timeout_seconds
        )
    } else {
        let head = format!(
            "{CONSENT_MARKER}: {} queued question(s) went ahead after {}s, each logged as a \
             decision.",
            sweep.proceeded.len(),
            sweep.config.timeout_seconds
        );
        let body: Vec<String> = sweep.proceeded.iter().map(Intervention::line).collect();
        format!("{head}\n{}", body.join("\n"))
    };
    let result = json!({
        "enabled": sweep.config.enabled,
        "timeout_seconds": sweep.config.timeout_seconds,
        "at": sweep.at,
        "proceeded": sweep.proceeded.iter().map(Intervention::to_value).collect::<Vec<_>>(),
        "proceeded_ids": sweep.proceeded.iter().map(|r| r.id.clone()).collect::<Vec<_>>(),
        "decisions": sweep.decisions,
        "skipped": sweep
            .skipped
            .iter()
            .map(|(id, why)| json!({"id": id, "refused_by": why}))
            .collect::<Vec<_>>(),
    });
    Some(emit_success(&ctx.root, cmd, parsed.json, &ctx.drift, &result, &text, t0))
}

fn run_presence(parsed: ParsedArgs, t0: Instant) -> Option<ExitCode> {
    let cmd = "supervisor presence";
    let ctx = match preamble(cmd, parsed.pre_json, t0) {
        Err(code) => return Some(code),
        Ok(c) => c?,
    };
    let store = read_presence(&ctx.control);
    let open = store.windows.iter().rev().find(|w| w.back_at.is_none());
    let last_closed = store.windows.iter().rev().find(|w| w.back_at.is_some());
    let queued = queued_count(&ctx.control);
    let text = match open {
        Some(w) => {
            let note = w.note.as_deref().map(|n| format!(" — {n}")).unwrap_or_default();
            format!("Away since {} (window {}){note}. {queued} question(s) queued.", w.away_at, w.id)
        }
        None => match last_closed {
            Some(w) => format!(
                "Present. The last away window {} ran {} to {}.",
                w.id,
                w.away_at,
                w.back_at.as_deref().unwrap_or("-")
            ),
            None => "Present. No away window has ever been opened.".to_string(),
        },
    };
    let result = json!({
        "state": if open.is_some() { "away" } else { "present" },
        "window": open.map(PresenceWindow::to_value),
        "last_closed_window": last_closed.map(PresenceWindow::to_value),
        "queued": queued,
        "unreadable_lines": store.unreadable,
    });
    Some(emit_success(&ctx.root, cmd, parsed.json, &ctx.drift, &result, &text, t0))
}
