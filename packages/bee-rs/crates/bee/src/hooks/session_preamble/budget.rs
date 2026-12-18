// the preamble budget and the block it assembles
//
// Split out of the single 3.1k-line hooks/session_preamble.rs. Code unchanged; only module placement and item visibility moved.
#![allow(unused_imports)]

use super::*;
use crate::fsutil::{read_json, warn_corrupt_json, ReadJson};
use crate::jsjson;
use crate::state::{bypass_level, doc_viewer_prefix, ship_visibility};
use serde_json::{json, Map, Value};
use std::cmp::Ordering;
use std::collections::HashMap;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use crate::version::BEE_VERSION;
// D3: the digest ranks by relevance using kl-1's shared anchor resolver and
// the same IDF ranker context.rs uses — aliased so they never collide with
// this module's own re-derived Concept/parse_frontmatter/read_file_lossy
// port above (a deliberately separate, cheaper reading path — see the module
// banner's "may not edit that file" note).
use crate::verbs::knowledge::{
    parse_frontmatter as verbs_parse_frontmatter, resolve_anchor as verbs_resolve_anchor,
    score_critical_relevance, Anchor as VerbsAnchor, Concept as VerbsConcept, Fm as VerbsFm,
};
// D2 (kf-1): the SAME lane-first resolution `state gate`/`state set`/
// `state route` already read through (explicit id, then the
// BEE_SESSION_ID/CLAUDE_CODE_SESSION_ID env chain, then single-live-session
// adoption) — reused here rather than re-derived, because the SessionStart
// hook's own `session_id` frequently does not (yet) name a session record
// carrying a `lane` field even when the calling process IS lane-bound by
// this identical chain.
use crate::verbs::state_group::session_binding;

/// inject.mjs criticalPatternsDigest — routes on the ONE bundle predicate
/// (G12), same line cap in both branches.
// ── preamble budget ────────────────────────────────────────────────────────
//
// The preamble is injected into EVERY session, so its bytes are the most
// expensive in the harness — and three of its sections grew with the store
// rather than with what the reader can act on. Measured on this repo before
// these caps: 11,390 bytes, of which 3,169 (28%) was a single line listing
// 176 uncaptured cell ids grouped by feature. No reader acts on 176 ids; the
// COUNT is the signal, and the fix for it is one command.
//
// The rule these constants enforce: a section may carry a number that grows,
// never a list that grows. Everything past the cap is named as a count and
// left where it can be fetched. `the_preamble_stays_inside_its_budget` pins
// the whole block against a deliberately pathological store.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) const HOST_INLINE_LIMIT_CHARS: usize = 10_000;

/// NOT the law decision `8f63adb4` (budget-fence-removal D1) abolished. That
/// one forbids a standing size ceiling on bee's AUTHORED INSTRUCTION TEXT —
/// skill bodies, AGENTS.md — because a number there makes people trim for
/// smallness instead of writing for information. This caps a GENERATED
/// payload, the same family as the `status --brief --json` payload cap and
/// `knowledge context --budget`, which that feature's own boundary listed as
/// out of scope and explicitly kept. Nobody edits prose to satisfy it; it
/// bounds how much of the STORE the renderer is allowed to paste.
///
/// Every section switched on at once, over a pathological store, must fit
/// here: the whole session-start stdout, belt line and intent anchor included.
/// Claude Code moves hook output over HOST_INLINE_LIMIT_CHARS out of context,
/// so the budget sits below it and `build_session_preamble_within` drops the
/// optional sections in DROPPABLE order until the render fits (token-thrift).
pub(crate) const PREAMBLE_BUDGET_BYTES: usize = 9500;

pub(crate) const ORPHAN_FEATURES_SHOWN: usize = 3;

pub(crate) const DEBT_CELLS_SHOWN: usize = 8;

/// One header line + this many patterns.
pub(crate) const PATTERN_DIGEST_LINES: usize = 4;

pub(crate) const DECISION_CHARS: usize = 160;

pub(crate) const HANDOFF_ACTION_CHARS: usize = 400;

// ── command surface (csc-1, slimmed by preamble-surface-slim) ───────────────
//
// csc-1 put the whole flag index here (name + required marker + type,
// ~7.9KB) because guessed-flag failures were wrong NAMES and, until 2.2.4,
// per-command help was blocked for exactly the commands that needed it.
// preamble-surface-slim superseded that V2 shape once `bee <cmd> --help`
// began rendering the FULL flag surface (hah-4) and unknown-flag refusals
// began suggesting the nearest declared spelling (csc-2): the section now
// carries grouped command NAMES only, and flags live one
// `bee <command> --help` away — see
// docs/history/cli-surface-in-context/plan.md for the original pricing and
// the supersede decision in .bee/decisions.jsonl (2026-08-07).
//
// Built from the EMBEDDED registry (`catalog::entries()`, itself parsed
// from `registry::REGISTRY_PAYLOAD`) — never a checked-in copy, which would
// drift the moment a verb changes.

/// The section renders one line per command GROUP (~30 today) plus a
/// two-line header; this bounds it so a future verb explosion is caught
/// here rather than silently paid for on every session.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) const COMMAND_SURFACE_BUDGET_CHARS: usize = 3200;

/// One line per command GROUP, path-sorted (dotted name, ascending) for
/// byte-stability across regenerations that reorder the source array. A
/// dotted name splits at its first segment: `cells.claim-next` files under
/// `cells` as verb `claim-next`, deeper dots join with a space
/// (`state.plan-rev.bump` -> `plan-rev bump`). Verbs join with `, ` so a
/// multi-word verb stays one token. A single-segment command renders its
/// bare name. Flags are deliberately absent — `bee <command> --help`
/// renders the full flag surface since hah-4.
pub(crate) fn command_surface_lines() -> Vec<String> {
    let mut entries: Vec<&crate::catalog::Entry> = crate::catalog::entries().iter().collect();
    entries.sort_by(|a, b| a.name.cmp(&b.name));
    let mut lines: Vec<String> = Vec::new();
    let mut group: Option<(String, bool, Vec<String>)> = None;
    let flush = |lines: &mut Vec<String>, g: (String, bool, Vec<String>)| {
        let (name, bare, verbs) = g;
        // A name that is both a bare command and a group (`doctor`,
        // `doctor attest`) renders both spellings, bare first.
        if bare {
            lines.push(name.clone());
        }
        if !verbs.is_empty() {
            lines.push(format!("{name}: {}", verbs.join(", ")));
        }
    };
    for e in entries {
        let (head, rest) = match e.name.split_once('.') {
            Some((h, r)) => (h.to_string(), Some(r.replace('.', " "))),
            None => (e.name.clone(), None),
        };
        match &mut group {
            Some((g, bare, verbs)) if *g == head => match rest {
                Some(v) => verbs.push(v),
                None => *bare = true,
            },
            _ => {
                if let Some(g) = group.take() {
                    flush(&mut lines, g);
                }
                group = Some(match rest {
                    Some(v) => (head, false, vec![v]),
                    None => (head, true, Vec::new()),
                });
            }
        }
    }
    if let Some(g) = group {
        flush(&mut lines, g);
    }
    lines
}

/// Stated once, in the header: names live below, everything else lives
/// behind per-command help. The `json` remark is kept so the one
/// machine-output flag nearly every command takes is still discoverable.
pub(crate) fn command_surface_header_note() -> String {
    let entries = crate::catalog::entries();
    let total = entries.len();
    let with_json = entries.iter().filter(|e| e.properties.contains_key("json")).count();
    format!(
        "Names only ({total} commands). Flags: a wrong flag is refused and lists the verb's flags; see them first with `bee <verb> --help --brief`; most commands also take a `json` flag ({with_json} of {total})."
    )
}

/// `### Command surface` heading + header note + the per-command lines,
/// assembled once so `build_session_preamble` and the budget test read the
/// identical bytes.
pub(crate) fn command_surface_section() -> Vec<String> {
    let mut lines = vec!["### Command surface".to_string(), command_surface_header_note()];
    lines.extend(command_surface_lines());
    lines
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PreambleLayer {
    Core,
    Project,
    Task,
    Reference,
}

impl PreambleLayer {
    pub(crate) const ALL: [PreambleLayer; 4] =
        [PreambleLayer::Core, PreambleLayer::Project, PreambleLayer::Task, PreambleLayer::Reference];
    pub(crate) const DEFAULT: [PreambleLayer; 3] =
        [PreambleLayer::Core, PreambleLayer::Project, PreambleLayer::Task];

    pub(crate) fn name(self) -> &'static str {
        match self {
            PreambleLayer::Core => "core",
            PreambleLayer::Project => "project",
            PreambleLayer::Task => "task",
            PreambleLayer::Reference => "reference",
        }
    }

    fn parse(raw: &str) -> Option<PreambleLayer> {
        PreambleLayer::ALL.into_iter().find(|l| l.name() == raw)
    }
}

pub(crate) fn preamble_layers(config: &Map<String, Value>) -> Vec<PreambleLayer> {
    let listed = config
        .get("preamble")
        .and_then(|p| p.get("layers"))
        .and_then(Value::as_array)
        .map(|items| items.iter().filter_map(|v| v.as_str().and_then(PreambleLayer::parse)).collect::<Vec<_>>());
    let mut layers = listed.unwrap_or_else(|| PreambleLayer::DEFAULT.to_vec());
    if !layers.contains(&PreambleLayer::Core) {
        layers.insert(0, PreambleLayer::Core);
    }
    layers
}

pub(crate) const REFERENCE_POINTER_LINE: &str = "- Leader verbs, names only (preamble layer `reference` is off; `bee <verb> --help --brief` shows a verb's flags and the groups not listed):";

pub(crate) const LEADER_VERB_GROUPS: [&str; 14] = [
    "backlog", "cells", "config", "decisions", "dispatch", "knowledge", "mailbox", "orient", "policy", "report", "state", "status",
    "test", "worktree",
];

pub(crate) fn leader_verb_lines() -> Vec<String> {
    command_surface_lines()
        .into_iter()
        .filter(|l| LEADER_VERB_GROUPS.contains(&l.split_once(':').map_or(l.as_str(), |(h, _)| h)))
        .collect()
}

const TEST_COMMAND_NOTE: &str = "full suite, once per feature: `bee test` before `bee worktree merge`; a cell verify adds a filter";

pub(crate) fn standard_command_line(key: &str, command: &str) -> String {
    if key == "test" && command != NO_TEST_SENTINEL {
        format!("- {key}: `{command}` — {TEST_COMMAND_NOTE}")
    } else {
        format!("- {key}: `{command}`")
    }
}

/// Truncate on a CHARACTER boundary (never mid-UTF-8) and say so, so a reader
/// never mistakes a cut for the end of the text.
pub(crate) fn clamp_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let head: String = s.chars().take(max).collect();
    format!("{} […]", head.trim_end())
}

/// A bundle index row is `- [Title](path) — gloss`, and for most patterns the
/// gloss restates the title verbatim. The title IS the pattern statement, so
/// the gloss is dropped; the linked file holds the full text.
pub(crate) fn strip_row_gloss(row: &str) -> String {
    let after_link = row.find("](").and_then(|i| row[i..].find(')').map(|j| i + j)).unwrap_or(0);
    match row[after_link..].find(" — ") {
        Some(rel) => row[..after_link + rel].to_string(),
        None => row.to_string(),
    }
}

pub(crate) fn critical_patterns_digest(
    root: &Path,
    max_lines: usize,
    bundle: bool,
    feature: Option<&str>,
) -> Option<Vec<String>> {
    if bundle {
        bundle_critical_patterns_digest(root, max_lines, feature)
    } else {
        legacy_critical_patterns_digest(root, max_lines)
    }
}

pub(crate) fn legacy_critical_patterns_digest(root: &Path, max_lines: usize) -> Option<Vec<String>> {
    let file = root
        .join("docs")
        .join("history")
        .join("learnings")
        .join("critical-patterns.md");
    let text = read_file_lossy(&file)?;
    let lines: Vec<String> = text
        .split('\n')
        .map(|l| js_trim(l.strip_suffix('\r').unwrap_or(l)).to_string())
        .filter(|l| !l.is_empty() && !l.starts_with("<!--"))
        .collect();
    if lines.is_empty() {
        return None;
    }
    Some(lines.into_iter().take(max_lines).collect())
}

/// `.replace(/\]\((?!https?:|\/)/g, '](docs/knowledge/')` — index links are
/// bundle-relative, and the preamble is read from the repo root.
pub(crate) fn rewrite_bundle_links(row: &str) -> String {
    let b = row.as_bytes();
    let mut out = String::with_capacity(row.len());
    let mut i = 0usize;
    while i < b.len() {
        if b[i] == b']' && i + 1 < b.len() && b[i + 1] == b'(' {
            let rest = &row[i + 2..];
            let excluded = rest.starts_with('/')
                || rest.starts_with("http:")
                || rest.starts_with("https:");
            out.push_str(if excluded { "](" } else { "](docs/knowledge/" });
            i += 2;
            continue;
        }
        // Push one whole char (indices only advance on char boundaries above).
        let ch = row[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// A bundle index row is `- [Title](target) — gloss`; the target is the raw,
/// bundle-relative link before `rewrite_bundle_links` prefixes it for
/// display — the shape the relevance ranker needs to resolve a row to an
/// on-disk concept file.
pub(crate) fn link_target(row: &str) -> Option<&str> {
    let start = row.find("](")? + 2;
    let end = row[start..].find(')')? + start;
    Some(&row[start..end])
}

/// D3 (decision), phase 4: rank `rows` (raw, unrewritten) by relevance to
/// `work`'s anchor and return the top `keep`, display-formatted, plus how
/// many rows were dropped (target file missing) and how many concept files
/// were actually opened to score them — the cost evidence a caller/test can
/// pin against the whole-bundle count `collect_concepts` would cost.
///
/// `Err(reason)` on any of: no anchor for `work`, or no row resolved to a
/// file — the caller renders today's recency pick instead and names the
/// reason in the header (must always say which mode produced the rows).
pub(crate) fn rank_critical_rows(
    root: &Path,
    rows: &[String],
    work: &str,
    keep: usize,
) -> Result<(Vec<String>, usize, usize), String> {
    let dir = bundle_dir(root);

    // Cost discipline: an empty concepts slice means resolve_anchor can only
    // ever land on the History arm (docs/history/<work>/CONTEXT.md and/or
    // plan.md), the Ledger arm (U5: a scribing-ledger entry, a bare
    // .bee/lanes/<work>.json record, or another docs/history/<work>/ file),
    // the Backlog arm (backlog-anchor D1: a folded .bee/backlog.jsonl PBI
    // row), or None — never the WorkItem arm, which would need
    // collect_concepts to find. That is the deliberate cheaper reading this
    // digest takes (see the module's "may not edit that file" banner).
    let empty: &[VerbsConcept] = &[];
    let anchor = verbs_resolve_anchor(empty, root, work).ok_or_else(|| format!("no anchor for \"{work}\""))?;
    let (meta, body) = match &anchor {
        VerbsAnchor::History { meta, body, .. }
        | VerbsAnchor::Ledger { meta, body, .. }
        | VerbsAnchor::Backlog { meta, body, .. } => (meta, body),
        // Unreachable with an empty concepts slice: WorkItem needs
        // collect_concepts to match, which this digest never calls.
        VerbsAnchor::WorkItem(_) => return Err(format!("no anchor for \"{work}\"")),
    };

    // Parse every row's target into a candidate path, dropping rows whose
    // file is missing on disk (counted, never silent) and skipping external
    // links (never a bundle concept, so never "dropped").
    let mut candidates: Vec<(String, String)> = Vec::new(); // (raw row, bundle-relative path)
    let mut dropped = 0usize;
    for row in rows {
        let Some(target) = link_target(row) else { continue };
        if target.starts_with('/') || target.starts_with("http:") || target.starts_with("https:") {
            continue;
        }
        if join_rel(&dir, target).is_file() {
            candidates.push((row.clone(), target.to_string()));
        } else {
            dropped += 1;
        }
    }
    if candidates.is_empty() {
        return Err(format!("no critical row resolved to a file for \"{work}\""));
    }

    // Read ONLY the candidate concepts' bodies — never collect_concepts,
    // which would parse every concept in the bundle for data this digest
    // does not use.
    let mut concepts: Vec<VerbsConcept> = Vec::with_capacity(candidates.len());
    for (_, rel) in &candidates {
        let raw = read_file_lossy(&join_rel(&dir, rel)).unwrap_or_default();
        let data = match verbs_parse_frontmatter(&raw) {
            VerbsFm::Parsed { data, .. } => data,
            _ => Map::new(),
        };
        concepts.push(VerbsConcept { path: rel.clone(), data });
    }
    let opened = concepts.len();
    let criticals: Vec<&VerbsConcept> = concepts.iter().collect();
    // Neither a history nor a ledger anchor carries tags/areas of its own
    // (context.rs D7) — the same IDF ranker, the same empty query sets both
    // arms use.
    let query_tags: HashSet<String> = HashSet::new();
    let query_areas: HashSet<&str> = HashSet::new();
    let scores = score_critical_relevance(&dir, &criticals, meta, body, &query_tags, &query_areas)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("the ranker had nothing to score for \"{work}\""))?;

    let score_of = |path: &str| scores.iter().find(|(p, _)| p == path).map(|(_, s)| *s).unwrap_or(0.0);
    let mut order: Vec<usize> = (0..candidates.len()).collect();
    order.sort_by(|&a, &b| {
        score_of(&candidates[b].1)
            .partial_cmp(&score_of(&candidates[a].1))
            .unwrap_or(Ordering::Equal)
            .then_with(|| candidates[a].1.cmp(&candidates[b].1))
    });
    let top: Vec<String> = order
        .into_iter()
        .take(keep)
        .map(|i| strip_row_gloss(&rewrite_bundle_links(&candidates[i].0)))
        .collect();
    Ok((top, dropped, opened))
}

fn recency_digest(rows: &[String], keep: usize, reason: &str) -> Vec<String> {
    let mut recent: Vec<String> = rows[rows.len().saturating_sub(keep)..]
        .iter()
        .map(|r| strip_row_gloss(&rewrite_bundle_links(r)))
        .collect();
    recent.reverse();
    let mut out = vec![format!(
        "- {} critical pattern(s) in the bundle — recency fallback ({reason}), the {} most recent below; full list: docs/knowledge/index.md (\"Critical patterns\").",
        rows.len(),
        recent.len()
    )];
    out.extend(recent);
    out
}

pub(crate) fn bundle_critical_patterns_digest(
    root: &Path,
    max_lines: usize,
    feature: Option<&str>,
) -> Option<Vec<String>> {
    let text = read_file_lossy(&bundle_dir(root).join("index.md"))?;
    let all: Vec<String> = text
        .split('\n')
        .map(|l| js_trim(l.strip_suffix('\r').unwrap_or(l)).to_string())
        .collect();
    let start = all.iter().position(|l| l == CRITICAL_PATTERNS_HEADING)?;
    // Raw (unrewritten) rows — the relevance ranker needs the un-prefixed
    // link target; display rewriting happens once a row is actually chosen.
    let mut rows: Vec<String> = Vec::new();
    for line in all.iter().skip(start + 1) {
        if line.starts_with("## ") {
            break;
        }
        if line.starts_with("- ") {
            rows.push(line.clone());
        }
    }
    let today = crate::verbs::knowledge::today_iso();
    let dir = bundle_dir(root);
    rows.retain(|row| {
        let Some(target) = link_target(row) else { return true };
        let Some(raw) = read_file_lossy(&join_rel(&dir, target)) else { return true };
        match verbs_parse_frontmatter(&raw) {
            VerbsFm::Parsed { data, .. } => !crate::verbs::knowledge::is_expired(&data, &today),
            _ => true,
        }
    });
    if rows.is_empty() {
        return None;
    }
    let keep = std::cmp::max(1, max_lines.saturating_sub(1));

    // D3: rank by relevance to the bound feature's anchor when one is bound,
    // resolves, and the ranker has something to score; otherwise the recency
    // pick, with the header always naming which mode produced the rows.
    let work = feature.map(js_trim).filter(|f| !f.is_empty());
    let Some(work) = work else {
        return Some(recency_digest(&rows, keep, "no feature bound"));
    };
    match rank_critical_rows(root, &rows, work, keep) {
        Ok((top, dropped, _opened)) => {
            let mut out = vec![format!(
                "- {} critical pattern(s) in the bundle — ranked by relevance to \"{work}\" ({dropped} row(s) dropped: target file missing), the {} most relevant below; full list: docs/knowledge/index.md (\"Critical patterns\").",
                rows.len(),
                top.len()
            )];
            out.extend(top);
            Some(out)
        }
        Err(reason) => Some(recency_digest(&rows, keep, &reason)),
    }
}

/// D2 (kf-1): the feature `knowledge_context_lines` reads and the feature
/// the critical-pattern digest ranks against must be the session's ACTIVE
/// feature — the bound lane when the session has one, the default record
/// otherwise — never the default record unconditionally. `pipeline_record`
/// above already answers this correctly whenever the hook's own
/// `session_id` names a session record that itself carries a `lane` field;
/// this only ADDS the fallback for the frequent case where it does not
/// (yet) at hook-fire time, by falling through to the same lane-first
/// resolution `state gate`/`state set`/`state route` already read through
/// (`session_binding`) rather than re-deriving a second notion of "active".
/// Measured: a live preamble ranked its digest against a feature closed
/// hours earlier, while three features ran on lane records that same day.
fn active_record(
    root: &Path,
    session_id: Option<&str>,
    pipeline: &Pipeline,
    default_record: &JMap,
) -> (JMap, bool) {
    if pipeline.ok && pipeline.source == "lane" {
        return (pipeline.record.clone(), true);
    }
    let control_root = control_root_for(root);
    let (_sid, bound) = session_binding(session_id, &control_root).unwrap_or((None, None));
    let Some(feature) = bound else { return (default_record.clone(), false) };
    let feature_val = json!(feature);
    match read_lane(&control_root, Some(&feature_val)) {
        Some(record) => (record, true),
        None => (default_record.clone(), false),
    }
}

/// D4 (wayfinding-flow, docs/history/wayfinding-flow/CONTEXT.md): open
/// discovery maps under `docs/discovery/` — one line per effort that has a
/// frontier ticket, one count line folding every effort that has none
/// (token-thrift D3), plus one line per MAP.md this scan could not read.
/// Same "empty means silent" shape as `promote_proposal_lines` /
/// `reclaimable_worktree_lines` just above: no `docs/discovery/` at all, or
/// every effort directory empty of both, prints nothing.
fn open_maps_lines(root: &Path) -> Vec<String> {
    let (efforts, unreadable) = crate::verbs::discovery::scan_discovery(root);
    if efforts.is_empty() && unreadable.is_empty() {
        return Vec::new();
    }
    let mut lines = Vec::new();
    for e in &efforts {
        if e.frontier > 0 {
            lines.push(format!(
                "### Open discovery map(s): {} — {} frontier ticket(s)",
                e.name, e.frontier
            ));
        }
    }
    let folded = efforts.iter().filter(|e| e.frontier == 0).count();
    if folded > 0 {
        lines.push(format!(
            "### Open discovery map(s): {folded} with no frontier ticket — bee discovery list"
        ));
    }
    for p in &unreadable {
        lines.push(format!("unreadable {} — remedy: fix or delete", p.display()));
    }
    lines
}

/// inject.mjs `buildSessionPreamble(root, { sessionId, handoffOutcome })`.
/// Pure: reads state, never writes. Fail-open everywhere — orientation is
/// never a place to fail a session.
#[allow(dead_code)]
pub fn build_session_preamble(
    root: &Path,
    session_id: Option<&str>,
    handoff_outcome: Option<&HandoffOutcome>,
) -> String {
    build_session_preamble_with_runtime(root, session_id, handoff_outcome, "claude")
}

pub fn build_session_preamble_with_runtime(
    root: &Path,
    session_id: Option<&str>,
    handoff_outcome: Option<&HandoffOutcome>,
    runtime: &str,
) -> String {
    build_session_preamble_within(
        root,
        session_id,
        handoff_outcome,
        runtime,
        PREAMBLE_BUDGET_BYTES,
    )
}

const TRAILER_LINE: &str = "Everything above is already read — do not re-fetch it. Run `.bee/bin/bee orient` when you route work (claim, plan, change phase); run `.bee/bin/bee status --json` only for detail this block does not carry.";

const LEADER_DOCTRINE_LINE: &str = "Leader doctrine: read .bee/LEADER.md in full now, then LEADER.md if it exists; open a .bee/playbooks/ file only when its read-when line matches.";

const DROPPABLE: [(&str, &str); 6] = [
    ("Recent decisions", ".bee/bin/bee status --json"),
    ("Critical patterns (digest)", "docs/knowledge/index.md"),
    ("Command surface", ".bee/bin/bee --help --names"),
    ("Project map", "docs/knowledge/index.md"),
    ("Fix-at debt", "bee backlog fix-at next"),
    ("Policy ladder", "bee policy report"),
];

fn fit_blocks(
    lines: &[String],
    blocks: &[(&str, usize, usize)],
    split_at: usize,
    budget_bytes: usize,
) -> String {
    let mut dropped: Vec<&str> = Vec::new();
    loop {
        let text = compose_with_drops(lines, blocks, &dropped, split_at);
        if text.len() <= budget_bytes {
            return text;
        }
        let Some((name, _)) = DROPPABLE.iter().find(|(name, _)| !dropped.contains(name)) else {
            return text;
        };
        dropped.push(name);
    }
}

fn compose_with_drops(
    lines: &[String],
    blocks: &[(&str, usize, usize)],
    dropped: &[&str],
    split_at: usize,
) -> String {
    let mut skip = vec![false; lines.len()];
    for (name, start, end) in blocks {
        if dropped.contains(name) {
            for slot in skip.iter_mut().take(*end).skip(*start) {
                *slot = true;
            }
        }
    }
    let mut out: Vec<&str> = Vec::new();
    for (i, line) in lines.iter().enumerate().take(split_at) {
        if !skip[i] {
            out.push(line);
        }
    }
    let omitted = if dropped.is_empty() {
        None
    } else {
        let named: Vec<String> = DROPPABLE
            .iter()
            .filter(|(name, _)| dropped.contains(name))
            .map(|(name, fetch)| format!("{name} → {fetch}"))
            .collect();
        Some(format!("### Omitted to fit the host limit: {}", named.join("; ")))
    };
    if let Some(omitted) = omitted.as_deref() {
        out.push("");
        out.push(omitted);
    }
    for line in lines.iter().skip(split_at) {
        out.push(line);
    }
    out.join("\n")
}

pub fn build_session_preamble_within(
    root: &Path,
    session_id: Option<&str>,
    handoff_outcome: Option<&HandoffOutcome>,
    runtime: &str,
    budget_bytes: usize,
) -> String {
    build_session_preamble_layered(root, session_id, handoff_outcome, runtime, budget_bytes, None)
}

pub(crate) fn build_session_preamble_layered(
    root: &Path,
    session_id: Option<&str>,
    handoff_outcome: Option<&HandoffOutcome>,
    runtime: &str,
    budget_bytes: usize,
    layers_override: Option<&[PreambleLayer]>,
) -> String {
    let runtime = if crate::verbs::drivers::DISPATCH_RUNTIMES.contains(&runtime) {
        runtime
    } else {
        "claude"
    };
    let state = read_state(root);
    let onboarding = read_onboarding(root);
    let handoff = read_handoff(root);
    let pipeline = resolve_pipeline(root, session_id);
    let pipeline_record = if pipeline.ok { pipeline.record.clone() } else { state.clone() };
    // D2 (kf-1): the ACTIVE feature — never the default record
    // unconditionally — that the knowledge bridge and the digest below both
    // read.
    let (active, session_bound) = active_record(root, session_id, &pipeline, &pipeline_record);
    let route_owned = crate::principles::route_is_session_owned(
        session_bound,
        list_lanes(&control_root_for(root)).len(),
    );
    // okf-integration-close-f4 D1/D2/D3: the ONE predicate, resolved once and
    // handed to every section that branches on it (G12). Fail-safe direction
    // is the legacy branch — orientation never fails a session.
    let bundle = bundle_mode(root);
    let mut lines: Vec<String> = Vec::new();
    let mut blocks: Vec<(&'static str, usize, usize)> = Vec::new();

    lines.push(format!("## bee v{BEE_VERSION}"));
    lines.push(onboarding_line(onboarding.as_ref()));
    if root.join(".bee").join("LEADER.md").is_file() {
        lines.push(LEADER_DOCTRINE_LINE.to_string());
    }
    lines.push(format!(
        "- Phase: {} | Mode: {} | Feature: {}",
        tpl(pipeline_record.get("phase")),
        tpl_or(pipeline_record.get("mode"), "none"),
        tpl_or(pipeline_record.get("feature"), "none"),
    ));
    lines.push(format!("- Gates: {}", gates_line(&pipeline_record)));
    if pipeline.ok && pipeline.source == "lane" {
        let bound = pipeline.feature.clone().map(Value::String);
        let others: Vec<JMap> = list_lanes(root)
            .into_iter()
            .filter(|lane| {
                !strict_eq(lane.get("feature"), bound.as_ref())
                    && !str_eq(lane.get("phase"), "idle")
                    && !str_eq(lane.get("phase"), "compounding-complete")
            })
            .collect();
        if !others.is_empty() {
            let names: Vec<Value> =
                others.iter().map(|l| l.get("feature").cloned().unwrap_or(Value::Null)).collect();
            lines.push(format!(
                "- {} other active lane(s): {}",
                others.len(),
                js_join(&names, ", ")
            ));
        }
    }
    let config = read_config_raw_open(root);
    let layers: Vec<PreambleLayer> = match layers_override {
        Some(set) => set.to_vec(),
        None => preamble_layers(&config),
    };
    let on = |layer: PreambleLayer| layers.contains(&layer);
    for line in bypass_banner_lines(bypass_level(&config)) {
        lines.push(line);
    }
    // spec #81 P1 (sv-1): zero preamble cost when off — only 'draft-pr' adds
    // a line, matching bypassBannerLines' own "omit entirely when nothing to
    // report" convention just above.
    if ship_visibility(&config) == "draft-pr" {
        lines.push(
            "- Ship visibility: draft-pr — first cap opens a draft PR, every cap pushes (routing-and-contracts \"Ship visibility\")".to_string(),
        );
    }
    // explicit-triage D2: zero preamble cost when absent — only a recorded
    // route (bee state route --set) adds a line.
    if !route_owned {
        lines.push(
            "- Route: not bound to this session — classify the task, then run `bee orient --class <c>` for its playbook and principles".to_string(),
        );
    } else if let Some(route) = active.get("route").filter(|r| truthy(r)).filter(|_| on(PreambleLayer::Task)) {
        let flags = vget(route, "flags");
        let (flag_count, flag_list) = match flags {
            Some(Value::Array(items)) => (items.len().to_string(), js_join(items, ",")),
            // Node would throw on `.join` here; totality wins (see the module
            // banner's divergence list).
            _ => ("undefined".to_string(), String::new()),
        };
        lines.push(format!(
            "- Route: class={} | lane={} | flags={flag_count} [{flag_list}] | files={}",
            tpl(vget(route, "class")),
            tpl(vget(route, "lane")),
            tpl(vget(route, "product_files")),
        ));
        // expertise-principles D2: the routed principles sit BESIDE the Route
        // line they are selected by — same recorded route, one line further
        // down. The class filter lives in `crate::principles`, shared with
        // `bee orient`; here we only push what it returns, and it returns
        // nothing when the class matches no row or the index is absent.
        lines.extend(crate::principles::principle_lines(
            root,
            vget(route, "class").and_then(Value::as_str),
            &crate::principles::Hints::from_route(route),
        ));
    }
    if !on(PreambleLayer::Task) {
    } else if handoff_outcome.map(|o| o.ok).unwrap_or(false) {
        // fsh-10 (D1): adoption succeeded — start-now, no confirmation needed.
        // adoptHandoff already cleared .bee/HANDOFF.json, so `handoff` above
        // is already None by the time this renders — handoff_outcome is the
        // only surviving record of what happened.
        let outcome = handoff_outcome.unwrap();
        let next_cell_id = outcome.next_cell.clone().unwrap_or_else(|| "unknown".to_string());
        let next_cell = read_json_open(
            &root.join(".bee").join("cells").join(format!("{next_cell_id}.json")),
        );
        let title = next_cell.as_ref().and_then(|c| vget(c, "title")).filter(|v| truthy(v));
        lines.push(String::new());
        lines.push(
            "### PLANNED-NEXT ADOPTED — starting now, no confirmation needed (D1)".to_string(),
        );
        lines.push(match title {
            Some(t) => format!("- Cell: {next_cell_id} — {}", tpl(Some(t))),
            None => format!("- Cell: {next_cell_id}"),
        });
        lines.push(format!(
            "- Lane: {}",
            tpl_or(next_cell.as_ref().and_then(|c| vget(c, "lane")), "unknown")
        ));
        if let Some(verify) = next_cell.as_ref().and_then(|c| vget(c, "verify")).filter(|v| truthy(v))
        {
            lines.push(format!("- Verify: `{}`", tpl(Some(verify))));
        }
    } else if let Some(handoff) = handoff.as_ref() {
        // The leading blank is the CALLER's separator, never the block's own
        // first byte (see the blank-line ownership note above).
        lines.push(String::new());
        lines.extend(handoff_block_lines(handoff, handoff_outcome));
    }

    let commands = normalize_commands(config.get("commands"));
    let recorded_keys: Vec<&str> = COMMAND_KEYS
        .iter()
        .copied()
        .filter(|key| opt_truthy(commands.get(*key)))
        .collect();
    if !recorded_keys.is_empty() && on(PreambleLayer::Project) {
        lines.push(String::new());
        lines.push("### Standard commands (host project)".to_string());
        for key in &recorded_keys {
            lines.push(standard_command_line(key, &tpl(commands.get(*key))));
        }
        if str_eq(commands.get("test"), NO_TEST_SENTINEL) {
            // no-test-repos D1 (decision 55b951e1): the sentinel REPLACES the
            // test-gate paragraph outright with one loud line — never a
            // silent drop of the gate. Text kept in step with test-doctrine
            // D7/D8 (td-1): no door runs tests anywhere anymore, sentinel or
            // not, and every cap — this repo included — still owes a proof
            // line; a sentinel repo's proof line names its command segment
            // `none` and points the reason at the parity/docs check used.
            lines.push(format!(
                "- Test gates disabled by repo declaration (commands.test: {NO_TEST_SENTINEL}) — every cap still records a proof line (command segment `{NO_TEST_SENTINEL}`, reason naming the parity/docs proof used, e.g. `{NO_TEST_SENTINEL} — green:static — docs pointer check`); recording a real commands.test re-enables CI's full-run net."
            ));
        }
    }

    // dispatch-door-upfront D2: the prepare command and the roles this host
    // configures, rendered before any dispatch can happen.
    //
    // model-role-split D2 (store 06e49368) + `--role` (store 8ff6e79e): this
    // published a FIXED tier-slot list and a command line that knew only
    // `--kind`. Both went stale the moment the role set opened — there is no
    // fixed list of names to print any more, and the flag a caller reaches
    // for a role by is `--role`. Both lines now come from ONE home, which
    // `hooks/compaction.rs` re-injects verbatim after a compaction: two
    // copies of this literal is how a compacted session ends up being told
    // something the preamble no longer says.
    lines.push(String::new());
    lines.push("### Dispatch door".to_string());
    lines.extend(crate::hooks::model_guard::dispatch_door_lines(Some(&config), runtime));
    let raw_config = read_json_object(&root.join(".bee").join("config.json")).unwrap_or_default();
    if !raw_config.contains_key("team") {
        let mut raw_copy = raw_config;
        if crate::verbs::drivers::fold_team_key(&mut raw_copy) {
            lines.push(
                "- config: .bee/config.json uses the legacy models key — rename to team.".to_string(),
            );
        }
    }

    // csc-1: the whole command surface, always on — unlike Standard
    // commands above it never depends on host-project config. Placed right
    // after Standard commands and before Doc links, never appended at the
    // end: the closing trailer's exact bytes are pinned by
    // session_preamble/tests.rs (`ends_with`).
    let surface_start = lines.len();
    lines.push(String::new());
    if on(PreambleLayer::Reference) {
        lines.extend(command_surface_section());
    } else {
        lines.push(REFERENCE_POINTER_LINE.to_string());
        lines.extend(leader_verb_lines());
    }
    blocks.push(("Command surface", surface_start, lines.len()));

    // doc-viewer-links (decision 4205835b): rendered only when the key
    // resolves — an unset doc_viewer leaves the preamble byte-identical to
    // today. Placed right after Standard commands, never appended at the
    // end: the closing trailer's exact bytes are pinned by
    // session_preamble/tests.rs (`ends_with`).
    if let Some(prefix) = doc_viewer_prefix(&config).filter(|_| on(PreambleLayer::Project)) {
        lines.push(String::new());
        lines.push("### Doc links".to_string());
        lines.push(format!(
            "- Doc viewer: {prefix} — when you point the user at a doc, give this URL with the repo-relative path appended (e.g. {prefix}/docs/history/<feature>/plan.md), never the bare path."
        ));
    }

    // okf-8 (D38): the startup bridge sits ahead of the project map. D2:
    // reads the session's active feature, not pipeline_record unconditionally.
    let knowledge = if on(PreambleLayer::Task) { knowledge_context_lines(root, &active) } else { Vec::new() };
    if !knowledge.is_empty() {
        lines.push(String::new());
        lines.extend(knowledge);
    }

    let project_map_start = lines.len();
    lines.push(String::new());
    if on(PreambleLayer::Project) {
        lines.extend(project_map_lines(root, bundle));
        blocks.push(("Project map", project_map_start, lines.len()));
    } else {
        lines.pop();
    }

    // D11: capture-mode spine. okf-integration-close-f4 D3: the nudge names
    // the RESOLVED target rather than hardcoding docs/specs/.
    let task = on(PreambleLayer::Task);
    let (debt_count, debt_cells) = if task { scribing_debt(root) } else { (0, Vec::new()) };
    if debt_count > 0 {
        lines.push(String::new());
        lines.push(format!(
            "### Scribing debt: {debt_count} behavior_change cell(s) uncaptured"
        ));
        let shown = std::cmp::min(DEBT_CELLS_SHOWN, debt_cells.len());
        let more = debt_cells.len() - shown;
        let ids = js_join(&debt_cells[..shown], ", ");
        let tail = if more > 0 { format!(" +{more} more") } else { String::new() };
        lines.push(format!(
            "- {ids}{tail} capped since the last scribing run — capture pending (decision c8e25271): run bee-capturing when you choose; settled behavior belongs in {}.",
            if bundle { "docs/knowledge/" } else { "docs/specs/" }
        ));
    }

    // scribing-integrity si-1: the orphan sweep, one loud line.
    let (orphan_count, orphan_features) =
        if task { global_scribing_debt(root) } else { (0, Vec::new()) };
    if orphan_count > 0 {
        lines.push(String::new());
        lines.push(format!(
            "### Orphaned scribing debt: {orphan_count} cell(s) across {} feature(s)",
            orphan_features.len()
        ));
        // The cell ids used to be spelled out in full — 176 of them, 3,169
        // bytes, 28% of the whole preamble, re-injected every session. Nobody
        // acts on that list; they act on the count, and then on ONE feature.
        // So: the heaviest few features by name, the rest as a number, and
        // the command that prints the whole thing when it is actually wanted.
        let mut heaviest: Vec<&(String, Vec<Value>)> = orphan_features.iter().collect();
        heaviest.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then_with(|| a.0.cmp(&b.0)));
        let shown = std::cmp::min(ORPHAN_FEATURES_SHOWN, heaviest.len());
        let named = heaviest[..shown]
            .iter()
            .map(|(feature, cells)| format!("{feature} ({} cell(s))", cells.len()))
            .collect::<Vec<_>>()
            .join("; ");
        let more = heaviest.len() - shown;
        let tail = if more > 0 {
            format!(
                " +{more} more feature(s) — the full list is `bee status --json` → scribing_debt.orphaned."
            )
        } else {
            String::new()
        };
        lines.push(format!(
            "- Heaviest: {named}.{tail} Capped with no scribing sync ever recorded for their feature; run bee-capturing for one, then `bee state scribing-run --feature <feature> --areas \"<a,b>\" --next-action \"<n>\"` to stamp the repair."
        ));
    }

    // Decision 0017: capture stubs queued mid-flow, awaiting their flush pass.
    let queue_count = if task { capture_queue_count(root) } else { 0 };
    if queue_count > 0 {
        lines.push(String::new());
        lines.push(format!("### Capture queue: {queue_count} stub(s) pending flush"));
        lines.push(
            "- Settlements were stubbed mid-flow (decision 0017) — offer the flush now before new work: bee-capturing drains the queue oldest-first and merges each stub into its area spec.".to_string(),
        );
    }

    if let Some(debt) = crate::verbs::fix_at::debt(root, chrono::Utc::now())
        .filter(|d| d.open() > 0)
        .filter(|_| task)
    {
        let fix_at_start = lines.len();
        lines.push(String::new());
        lines.push(format!("### Fix-at debt: {}", debt.describe()));
        lines.push("- next: bee backlog fix-at next, then bee backlog fix-at promote".to_string());
        blocks.push(("Fix-at debt", fix_at_start, lines.len()));
    }

    let ladder = crate::verbs::policy::ladder(root, chrono::Utc::now()).summary();
    if ladder.tighten + ladder.add + ladder.loosen > 0 && task {
        let ladder_start = lines.len();
        lines.push(String::new());
        lines.push(format!(
            "### Policy ladder: {} tighten, {} add, {} ready to loosen",
            ladder.tighten, ladder.add, ladder.loosen
        ));
        lines.push("- next: bee policy report, then bee policy apply --tighten; a loosen step needs the owner's words".to_string());
        blocks.push(("Policy ladder", ladder_start, lines.len()));
    }

    // D3 (kf-2): a promote proposal `bee close` wrote and nobody applied.
    let promote_lines = if task { promote_proposal_lines(root) } else { Vec::new() };
    if !promote_lines.is_empty() {
        lines.push(String::new());
        lines.extend(promote_lines);
    }

    // D4 (D4a): a worktree `bee worktree merge` never reached and nobody
    // pruned — same blank-line separator as the promote-proposal block above.
    let reclaimable_lines = if task { reclaimable_worktree_lines(root) } else { Vec::new() };
    if !reclaimable_lines.is_empty() {
        lines.push(String::new());
        lines.extend(reclaimable_lines);
    }

    // D4 (wayfinding-flow): open discovery maps under docs/discovery/ —
    // resume must be un-missable. This hook renders in-process (never
    // through `bee status`, per hooks/session_init.rs), so it calls
    // `scan_discovery` (verbs/discovery.rs) independently — the same scan
    // `build_status` (verbs/status_full/build.rs) reads for the JSON status
    // field and text renderer.
    let open_maps_lines = if task { open_maps_lines(root) } else { Vec::new() };
    if !open_maps_lines.is_empty() {
        lines.push(String::new());
        lines.extend(open_maps_lines);
    }

    // P7: keep the ceiling model scarce. D6 — the subject is the escalation
    // flag and the feature's cells, never a retired tier value; the remedy
    // line names dropping the escalation, because there is no longer a
    // "generation/extraction" to re-tier a cell to.
    if let Some((pct, escalated, cells)) = ceiling_scarcity_warning(root).filter(|_| task) {
        lines.push(String::new());
        lines.push(format!(
            "### Ceiling-model scarcity: {}% of this feature's cells escalated",
            num_str(pct)
        ));
        lines.push(format!(
            "- {escalated}/{cells} cells escalated onto the session model (> {}%) — the cost lever erodes when the strongest model touches most dispatches; drop the escalation on routine cells (decision 0012).",
            num_str(js_round(CEILING_MAX_SHARE * 100.0))
        ));
    }

    // D3/D2: the digest ranks against the session's ACTIVE feature (the
    // same one the knowledge bridge above reads) — never the default
    // record's feature unconditionally.
    let bound_feature = active.get("feature").and_then(Value::as_str).filter(|f| !f.is_empty());
    let digest = if on(PreambleLayer::Project) {
        critical_patterns_digest(root, PATTERN_DIGEST_LINES, bundle, bound_feature)
    } else {
        None
    };
    if let Some(digest) = digest {
        let digest_start = lines.len();
        lines.push(String::new());
        lines.push("### Critical patterns (digest)".to_string());
        lines.extend(digest);
        blocks.push(("Critical patterns (digest)", digest_start, lines.len()));
    }

    let decisions: Vec<Value> = if on(PreambleLayer::Project) {
        crate::audit::hide_audit_tagged(active_decisions(root, None), None).into_iter().take(3).collect()
    } else {
        Vec::new()
    };
    if !decisions.is_empty() {
        let decisions_start = lines.len();
        lines.push(String::new());
        lines.push("### Recent decisions".to_string());
        for event in &decisions {
            // Clamped: a decision's full text runs to a paragraph, and three
            // paragraphs of prose the reader can re-fetch by id is not what
            // an always-on block is for. The headline is the signal.
            //
            // Clamped BEFORE datamark, never after — datamark wraps its
            // result in «…», and cutting the wrapped string would eat the
            // closing guillemet and leave the quote hanging open.
            let clamped = vget(event, "decision")
                .map(|v| Value::String(clamp_chars(&jsjson::js_to_string(v), DECISION_CHARS)));
            lines.push(format!(
                "- {} ({})",
                datamark(clamped.as_ref()),
                tpl(vget(event, "date"))
            ));
        }
        blocks.push(("Recent decisions", decisions_start, lines.len()));
    }

    let split_at = lines.len();
    lines.push(String::new());
    // CUTOVER wording divergence: inject.mjs:583 spelled the command
    // `node .bee/bin/bee.mjs status --json`. Everything else is unchanged.
    lines.push(TRAILER_LINE.to_string());
    fit_blocks(&lines, &blocks, split_at, budget_bytes)
}

#[cfg(test)]
mod fix_at_debt_tests {
    use super::*;

    fn repo() -> tempfile::TempDir {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join(".bee")).unwrap();
        std::fs::write(
            tmp.path().join(".bee/onboarding.json"),
            format!(r#"{{"bee_version":"{}"}}"#, crate::version::BEE_VERSION),
        )
        .unwrap();
        std::fs::write(tmp.path().join(".bee/state.json"), r#"{"phase":"idle"}"#).unwrap();
        tmp
    }

    fn write_backlog(root: &Path, rows: &[serde_json::Value]) {
        let body: String = rows.iter().map(|r| format!("{r}\n")).collect();
        std::fs::write(root.join(".bee/backlog.jsonl"), body).unwrap();
    }

    fn debt_rows() -> Vec<serde_json::Value> {
        vec![
            serde_json::json!({"ts": "2026-01-01T00:00:00Z", "type": "finding", "title": "alpha one", "layer": "fix-at:check"}),
            serde_json::json!({"ts": "2026-01-02T00:00:00Z", "type": "finding", "title": "beta two", "layer": "fix-at:architecture"}),
        ]
    }

    #[test]
    fn fix_at_debt_preamble_carries_the_block_with_the_ledger_numbers() {
        let tmp = repo();
        write_backlog(tmp.path(), &debt_rows());
        let debt = crate::verbs::fix_at::debt(tmp.path(), chrono::Utc::now()).unwrap();
        let text = build_session_preamble_within(tmp.path(), None, None, "claude", usize::MAX);
        assert!(text.contains(&format!("### Fix-at debt: {}", debt.describe())), "{text}");
        assert!(text.contains("2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest "), "{text}");
        assert!(text.contains("- next: bee backlog fix-at next, then bee backlog fix-at promote"), "{text}");
    }

    #[test]
    fn fix_at_debt_preamble_has_no_block_on_an_empty_store() {
        let tmp = repo();
        let missing = build_session_preamble_within(tmp.path(), None, None, "claude", usize::MAX);
        assert!(!missing.contains("Fix-at debt"), "{missing}");
        write_backlog(
            tmp.path(),
            &[
                debt_rows()[0].clone(),
                serde_json::json!({"ts": "2026-01-03T00:00:00Z", "type": "backlog-closed", "title": "alpha one", "layer": "fix-at:check"}),
            ],
        );
        let closed = build_session_preamble_within(tmp.path(), None, None, "claude", usize::MAX);
        assert!(!closed.contains("Fix-at debt"), "{closed}");
    }

    #[test]
    fn fix_at_debt_block_drops_under_a_small_budget_and_names_fix_at_next() {
        let tmp = repo();
        write_backlog(tmp.path(), &debt_rows());
        let text = build_session_preamble_within(tmp.path(), None, None, "claude", 0);
        assert!(!text.contains("### Fix-at debt"), "{text}");
        let omitted = text.lines().find(|l| l.starts_with("### Omitted to fit the host limit:")).expect("an Omitted line");
        assert!(omitted.contains("Fix-at debt → bee backlog fix-at next"), "{omitted}");
    }

    fn surface_block(text: &str) -> String {
        let start = text.find("### Command surface").expect("a Command surface block");
        let rest = &text[start + 3..];
        let end = rest.find("\n### ").map(|n| start + 3 + n).unwrap_or(text.len());
        text[start..end].to_string()
    }

    #[test]
    fn preamble_command_surface_block_has_no_help_first_line_and_names_help_brief() {
        let tmp = repo();
        with_layers(tmp.path(), &["core", "project", "task", "reference"]);
        let text = build_session_preamble_within(tmp.path(), None, None, "claude", usize::MAX);
        let block = surface_block(&text);
        assert!(!block.contains("FIRST use"), "{block}");
        assert!(block.contains("--help --brief"), "{block}");
    }

    #[test]
    fn preamble_command_surface_full_render_stays_inside_the_byte_budget() {
        let tmp = repo();
        with_layers(tmp.path(), &["core", "project", "task", "reference"]);
        write_backlog(tmp.path(), &debt_rows());
        let text = build_session_preamble_within(tmp.path(), None, None, "claude", PREAMBLE_BUDGET_BYTES);
        assert!(text.contains("### Command surface"), "{text}");
        assert!(text.len() <= PREAMBLE_BUDGET_BYTES, "{} bytes over {PREAMBLE_BUDGET_BYTES}", text.len());
    }

    fn with_layers(root: &Path, layers: &[&str]) {
        std::fs::write(
            root.join(".bee/config.json"),
            serde_json::json!({"preamble": {"layers": layers}}).to_string(),
        )
        .unwrap();
    }

    #[test]
    fn default_layers_drop_the_command_name_list_and_point_at_help_and_list_leader_verbs() {
        let tmp = repo();
        let text = build_session_preamble_within(tmp.path(), None, None, "claude", usize::MAX);
        assert!(!text.contains("### Command surface"), "{text}");
        assert!(!text.contains("Names only ("), "{text}");
        assert!(text.contains(REFERENCE_POINTER_LINE), "{text}");
        assert!(text.contains("`bee <verb> --help --brief`") && !text.contains("`bee route`"), "{text}");
        assert!(text.contains(&leader_verb_lines().join("\n")), "{text}");
        let listed = command_surface_lines().join("\n");
        assert!(!text.contains(&listed), "{text}");
    }

    #[test]
    fn listing_reference_restores_the_command_name_list() {
        let tmp = repo();
        with_layers(tmp.path(), &["core", "project", "task", "reference"]);
        let text = build_session_preamble_within(tmp.path(), None, None, "claude", usize::MAX);
        assert!(text.contains("### Command surface"), "{text}");
        assert!(text.contains(&command_surface_lines().join("\n")), "{text}");
        assert!(!text.contains(REFERENCE_POINTER_LINE), "{text}");
    }

    #[test]
    fn core_is_always_loaded_and_unknown_layer_names_are_ignored() {
        let tmp = repo();
        with_layers(tmp.path(), &["bogus"]);
        let text = build_session_preamble_within(tmp.path(), None, None, "claude", usize::MAX);
        assert!(text.contains("- Gates:"), "{text}");
        assert!(text.contains(REFERENCE_POINTER_LINE), "{text}");
        let config = read_config_raw_open(tmp.path());
        assert_eq!(preamble_layers(&config), vec![PreambleLayer::Core]);
    }

    #[test]
    fn the_task_layer_gates_the_fix_at_block() {
        let tmp = repo();
        write_backlog(tmp.path(), &debt_rows());
        with_layers(tmp.path(), &["core", "project"]);
        let without = build_session_preamble_within(tmp.path(), None, None, "claude", usize::MAX);
        assert!(!without.contains("### Fix-at debt"), "{without}");
        with_layers(tmp.path(), &["core", "project", "task"]);
        let with = build_session_preamble_within(tmp.path(), None, None, "claude", usize::MAX);
        assert!(with.contains("### Fix-at debt"), "{with}");
    }

    #[test]
    fn preamble_command_surface_leader_doc_holds_the_batching_bullet() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../..");
        let doc = std::fs::read_to_string(root.join(".bee/LEADER.md")).expect("LEADER.md at the repo root");
        assert!(doc.contains("Every tool call re-reads the whole session"));
        assert!(doc.contains("with its `--claim` flag"));
    }
}
