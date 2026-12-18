// OpenCode guard-belt fixtures + the three-belt parity test (plan.md E3,
// cell oc-7).
//
// PROVENANCE / WHY FROM ZERO. `docs/06-runtime-integration.md:143` names a
// two-belt parity test that DOES NOT EXIST in this tree — it died with the
// Node runtime at the R6 cutover (commit 5c62cad0, `packages/bee/hooks/
// test_hook_contracts.mjs`'s Node-runtime half). There is nothing to port
// forward for the OpenCode belt specifically: OpenCode is a NEW third
// runtime (opencode-support D1), so this file is authored from zero, inside
// the cargo suite `commands.test` already runs (never a standalone script).
//
// WHAT THIS FILE PROVES, in two parts:
//
//   1. Fixture tests over the REAL `.opencode/plugins/bee-guard.ts`, run
//      under a real `node` subprocess (Node 24+ strips this file's erasable
//      TypeScript syntax natively — no build step, no ts-node). Each fixture
//      swaps in a STUB `.bee/bin/bee` binary that can deny (exit 2), allow
//      (exit 0), crash (any other nonzero exit), or be absent, and asserts
//      the plugin's two documented failure policies hold
//      (bee-guard.ts:14-32): BLOCKING surfaces throw on deny/crash/missing
//      (fail CLOSED); ADVISORY surfaces never throw, on any stub behavior
//      (fail OPEN, matching `docs/knowledge/patterns/20260714-a-fail-open-
//      host-swallows-fail-closed-throws.md`'s warning about NOT letting the
//      two mix). Node absence is a named, non-fatal skip — see
//      `node_or_skip`.
//
//   2. A verdict-shape parity test (`three_belt_parity_every_blocking_rule_
//      hits_helper_claude_codex_and_opencode` — name kept from its original
//      per-rule form, since it is cited by name in docs/knowledge/areas/
//      hook-runtime/catalog-projections-and-activation.md and docs/history/
//      opencode-support/discovery.md) that DERIVES the guard-rule inventory
//      from the catalog of record — the two checked-in, generated hook
//      manifests (`packages/bee/hooks/claude-hooks.json`, `packages/bee/
//      hooks/hooks.json`; both are `hook_manifests.rs`'s CATALOG rendered to
//      disk, kept honest by `hook_manifests_match_disk` in that module) —
//      and never a hand-authored list, per
//      `docs/knowledge/patterns/20260722-a-coverage-gate-derives-ground-
//      truth-it-never-compares-two-hand-lists.md`. The row set is (rule,
//      verdict SHAPE) pairs, not just rules: `emittable_shapes` derives
//      which of deny/repair/ask each BLOCKING rule (today `write-guard` and
//      `model-guard`) can actually put on the wire by scanning that rule's
//      own emit-path source, so a whole SHAPE — not only a whole rule — now
//      fails this suite by name if it goes missing on a belt. For every
//      such (rule, shape) pair, the test asserts FIVE independent signals
//      exist, failing by name (rule + shape + belt) if any is missing.
//
//      FIVE, not four: pi-support's cell pis-3 added the PI belt
//      (`.pi/extensions/bee-guard.ts`) as the fourth belt, derived from its
//      own source the same way the opencode belt already was. The test's
//      NAME still says "three_belt" and stays that way on purpose — two
//      documents cite it by name (docs/knowledge/areas/hook-runtime/
//      catalog-projections-and-activation.md, docs/history/opencode-support/
//      discovery.md), and renaming it would dangle both pointers to buy
//      nothing but an accurate numeral. The signals:
//        - HELPER level  — `bee hook <rule>` itself emits this shape for its
//          known-triggering payload (the shared FIRST belt every runtime's
//          translation layer calls into — plan.md's Approach section:
//          "helpers stay the FIRST belt on every runtime").
//        - CLAUDE belt   — this rule's own embedded fixture suite
//          (`hook_contracts.rs` for deny; `write_guard/tests.rs` or
//          `model_guard.rs`'s own test module for repair/ask) contains a
//          fixture using one of the claude-shaped tool names the catalog
//          says reaches this rule, proving this shape.
//        - CODEX belt    — the rule is wired under `PreToolUse` in the
//          file-shipped codex projection itself (no separate Codex
//          translation layer exists to fixture-test beyond that wiring, for
//          ANY shape — Codex's PreToolUse command execs `bee hook <rule>`
//          directly, byte for byte the same mechanism the helper-level
//          check already exercised for this exact shape; see bee-guard.ts's
//          own header comment on the matcher-only Codex difference).
//        - OPENCODE belt — `bee-guard.ts`'s `mapToolCall` actually routes at
//          least one real OpenCode tool to this rule (derived by parsing the
//          plugin's own switch statement, never hand-listed) AND
//          `runBlockingHook`'s own source still implements this shape (a
//          literal marker cross-check) — the actual deny/repair/ask/
//          unparseable PROOF for every such row lives in part 1 above; this
//          is the routing+implementation cross-check that keeps part 1 from
//          silently going vacuous if a row's `hook:` literal changes or a
//          shape's handling is deleted from the plugin. The fourth shape,
//          an UNPARSEABLE exit-0 verdict, is not producer-derived (bee never
//          emits invalid JSON of its own) and is checked once, globally, at
//          the end of the test — see the doc comment above
//          `emittable_shapes`.
//        - PI belt      — the same routing+implementation cross-check
//          against `.pi/extensions/bee-guard.ts`, whose live fixture proof
//          is the sibling file `tests/pi_plugin_contracts.rs`. This belt is
//          the one that may legally route NOTHING to a rule — but only as a
//          NAMED EXCLUSION written on that rule's own line in the belt
//          source. `model-guard` is today's instance (Pi has no Agent/Task
//          surface at all, store decision 7f9c8518), asserted BY NAME after
//          the loop rather than left to the derived predicate alone.
//
// The design and any environment-skip behavior are recorded in
// `docs/history/opencode-support/discovery.md`.

#![cfg_attr(not(unix), allow(dead_code, unused_macros))]

use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

// ─── repo layout ────────────────────────────────────────────────────────────

/// `CARGO_MANIFEST_DIR` is `packages/bee-rs/crates/bee`; four `parent()`s
/// (crates, bee-rs, packages, repo root) reach the checkout root, the same
/// one `.opencode/plugins/bee-guard.ts` and the checked-in hook manifests
/// live under.
fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .and_then(Path::parent)
        .and_then(Path::parent)
        .unwrap_or_else(|| panic!("CARGO_MANIFEST_DIR too shallow: {}", env!("CARGO_MANIFEST_DIR")))
        .to_path_buf()
}

fn bee_bin() -> PathBuf {
    assert_cmd::cargo::cargo_bin("bee")
}

/// The real plugin source, embedded at compile time — the same file
/// `docs/history/opencode-support/discovery.md` documents and this test
/// exercises live via `node`. Never copied or re-derived by hand.
const PLUGIN_SOURCE: &str = include_str!("../../../../../.opencode/plugins/bee-guard.ts");

/// The real PI belt source, embedded the same way (pi-support pis-3). The
/// parity test below derives the FOURTH belt's rows from this file, never
/// from a hand list — the belt's own live deny/allow/crash/absent/ask/
/// unparseable/passivity proof lives in `tests/pi_plugin_contracts.rs`, the
/// sibling of part 1 above.
///
/// The parity test KEEPS ITS NAME (`three_belt_parity_…`) even though it now
/// covers four belts: two documents cite it by name
/// (`docs/knowledge/areas/hook-runtime/catalog-projections-and-activation.md`
/// and `docs/history/opencode-support/discovery.md`), and a rename would turn
/// both pointers into dangling references to buy nothing.
fn pi_plugin_source() -> &'static str {
    static SOURCE: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    SOURCE.get_or_init(|| {
        let dir = repo_root().join(".pi/extensions/bee-guard");
        let index_file = dir.join("index.ts");
        let index_content = std::fs::read_to_string(&index_file)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", index_file.display()));

        let mut other_files = Vec::new();
        let entries = std::fs::read_dir(&dir)
            .unwrap_or_else(|e| panic!("failed to read_dir {}: {e}", dir.display()));
        for entry in entries {
            let entry = entry.unwrap_or_else(|e| panic!("dir entry error in {}: {e}", dir.display()));
            let path = entry.path();
            if path.is_file()
                && path.extension().and_then(|s| s.to_str()) == Some("ts")
                && entry.file_name() != "index.ts"
            {
                other_files.push((entry.file_name(), path));
            }
        }
        other_files.sort_by(|a, b| a.0.cmp(&b.0));

        let mut sources = Vec::with_capacity(1 + other_files.len());
        sources.push(index_content);
        for (_name, path) in other_files {
            let content = std::fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
            sources.push(content);
        }
        sources.join("\n")
    }).as_str()
}

/// `hook_contracts.rs`'s own source, embedded so the parity test can look
/// for the CLAUDE belt's deny fixtures by what they actually assert, rather
/// than trusting a hand-maintained pointer to a test name.
const HOOK_CONTRACTS_SOURCE: &str = include_str!("hook_contracts.rs");

/// `discovery.md`'s own text, embedded so the parity test can confirm any
/// ADVISORY hook the OpenCode plugin does not wire is a NAMED gap (already
/// written up by oc-6), never a silent omission.
const DISCOVERY_DOC: &str = include_str!("../../../../../docs/history/opencode-support/discovery.md");

// ─── verdict shapes: derived from the guard's own emit paths ──────────────
//
// A blocking rule's decision reaches its belt as one of several distinct
// WIRE SHAPES, not just "deny" vs "allow" — D6 (`.opencode/plugins/
// bee-guard.ts`'s own header comment, docs/history/opencode-support/
// discovery.md) names three the OpenCode belt must parse specially: an
// exit-0 verdict carrying `hookSpecificOutput.updatedInput` (a repair), one
// carrying `permissionDecision: "ask"` (bee's own "ask, never allow" —
// write_guard/main.rs:389-394), and exit-0 stdout that is non-empty but
// fails to parse at all (undecidable, and fail-closed on the blocking
// path). The parity test below used to prove only that a RULE reaches
// every belt — never that every SHAPE that rule can put on the wire does. A
// belt with a narrower return surface than another can honor the one shape
// it has a place for (deny) and let the rest go inert while a rule-only
// parity test stays green — the defect oc-8 actually found on the OpenCode
// belt (F2) before D6 closed it there. Widening the row set to (rule,
// shape) pairs closes the same gap for every belt, not only the one that
// already had it.
//
// Three of the four shapes are PRODUCER-side and are derived by scanning
// each blocking rule's own emit-path source for the literal markers that
// put the shape on the wire — never a hand-authored "these are the four
// shapes" list, so a rule that starts or stops emitting a shape changes the
// derived set on its own, per docs/knowledge/patterns/20260722-a-coverage-
// gate-derives-ground-truth-it-never-compares-two-hand-lists.md. The
// fourth, UNPARSEABLE, is not something bee itself ever emits
// (`jsjson::stringify` never produces invalid JSON) — it is a BELT-side
// parse-robustness requirement instead, asserted once, globally, wherever a
// belt in this repo actually parses bee's own stdout (see the dedicated
// block at the end of the parity test).

const DENY_SHAPE: &str = "deny (exit code 2)";
const REPAIR_SHAPE: &str = "exit-0 updatedInput repair";
const ASK_SHAPE: &str = "exit-0 permissionDecision ask";

/// `write_guard/main.rs`'s and `model_guard.rs`'s own source — the guard's
/// EMIT PATHS this file derives verdict shapes from. `write_guard/tests.rs`
/// doubles as write-guard's own CLAUDE-belt ask/repair-fixture proof source
/// below (the AskUserQuestion auto-fix fixtures live there, not in
/// `main.rs`, which holds only the emit path); `model_guard.rs`'s own
/// embedded `#[cfg(test)] mod tests` serves the same purpose for
/// model-guard's dispatch-repair fixtures, since this whole file (prod code
/// and tests together) is embedded as one string.
const WRITE_GUARD_MAIN_SOURCE: &str = include_str!("../src/hooks/write_guard/main.rs");
const MODEL_GUARD_SOURCE: &str = include_str!("../src/hooks/model_guard.rs");
const WRITE_GUARD_TESTS_SOURCE: &str = include_str!("../src/hooks/write_guard/tests.rs");
const WORKER_GUARD_SOURCE: &str = include_str!("../src/hooks/worker_guard.rs");
const SUPPLY_CHAIN_SOURCE: &str = include_str!("../src/hooks/supply_chain/mod.rs");
const SUPPLY_CHAIN_TESTS_SOURCE: &str = include_str!("../src/hooks/supply_chain/tests.rs");

const CLAUDE_AND_PI_ONLY: &[(&str, &str)] = &[(
    "worker-guard",
    "claude-read-only D2 (store 63bd6725): Paseo workers run on Claude and Pi only, so Codex and OpenCode carry no worker-guard",
)];

fn claude_and_pi_only(hook: &str) -> Option<&'static str> {
    CLAUDE_AND_PI_ONLY.iter().find(|(h, _)| *h == hook).map(|(_, why)| *why)
}

const CLAUDE_AND_CODEX_ONLY: &[(&str, &str)] = &[(
    "supply-chain",
    "talos-guards D15 (store 32fbf9f8): the supply-chain hook ships on the Claude and Codex belts only, so OpenCode and Pi carry no supply-chain hook until their own belt work lands",
)];

fn claude_and_codex_only(hook: &str) -> Option<&'static str> {
    CLAUDE_AND_CODEX_ONLY.iter().find(|(h, _)| *h == hook).map(|(_, why)| *why)
}

/// The verdict shapes rule `hook`'s own emit-path source can actually put
/// on the wire, derived by scanning that source for the literal markers
/// each shape requires — never a hand-authored per-rule list. Today
/// write-guard's AskUserQuestion auto-fix emits all three (its own comment
/// at write_guard/main.rs:389-394 is explicit both `updatedInput` and
/// `permissionDecision: "ask"` ride the SAME emission); model-guard's
/// dispatch-label repair carries `updatedInput` alone — "No
/// `permissionDecision` rides along" (model_guard.rs:137-141) — so
/// ASK_SHAPE is never derived for it. A future rule (or a future emission
/// on either existing rule) that adds or drops a marker changes this
/// function's output on its own, with no list to update by hand.
fn emittable_shapes(hook: &str) -> Vec<&'static str> {
    let source = match hook {
        "write-guard" => WRITE_GUARD_MAIN_SOURCE,
        "model-guard" => MODEL_GUARD_SOURCE,
        "worker-guard" => WORKER_GUARD_SOURCE,
        "supply-chain" => SUPPLY_CHAIN_SOURCE,
        other => panic!(
            "no known emit-path source for BLOCKING rule \"{other}\" — add one to \
             `emittable_shapes` before trusting verdict-shape derivation for it"
        ),
    };
    let mut shapes = Vec::new();
    if source.contains("emit.code = 2") || source.contains("Ok((2,") || source.contains("ExitCode::from(2)")
        || source.contains("Output { code: 2,")
    {
        shapes.push(DENY_SHAPE);
    }
    if source.contains("\"updatedInput\".into()") {
        shapes.push(REPAIR_SHAPE);
    }
    if source.contains("Value::String(\"ask\".into())") {
        shapes.push(ASK_SHAPE);
    }
    assert!(
        !shapes.is_empty(),
        "BLOCKING rule \"{hook}\": emittable_shapes derivation found ZERO verdict shapes in its \
         own emit-path source — the markers likely drifted from the source"
    );
    shapes
}

// ─── catalog of record: derive the guard-rule inventory ────────────────────
//
// The catalog of record is the two checked-in, GENERATED hook manifests
// `packages/bee/hooks/claude-hooks.json` (Runtime::Claude) and
// `packages/bee/hooks/hooks.json` (Runtime::Codex) — both rendered from
// `hook_manifests.rs`'s `CATALOG` and drift-checked byte-for-byte against it
// by `hook_manifests_match_disk`. Reading them here (rather than reaching
// into the `devtools` module's private types from this black-box test) is
// itself the derivation: it can never drift from the catalog without that
// existing drift test going red first.

#[derive(Debug, Clone)]
struct CatalogRow {
    hook: String,
    /// True iff this hook is wired under a `PreToolUse` event WITH A MATCHER
    /// in EITHER projection. Both halves of that predicate are load-bearing,
    /// and both are DERIVED from the manifests' own data — never from a
    /// hand-authored name list, per `docs/knowledge/patterns/20260722-a-
    /// coverage-gate-derives-ground-truth-it-never-compares-two-hand-
    /// lists.md`, which this file already leans on for its rule inventory.
    ///
    /// `PreToolUse` is the only event a `tool.execute.before`-style belt can
    /// block on; every other event this catalog uses (`SessionStart`,
    /// `UserPromptSubmit`, `PostToolUse`, `SubagentStart`, `SubagentStop`,
    /// `PreCompact`, `Stop`) is advisory-only by construction.
    ///
    /// The MATCHER half is the codebase's own stated rule about this exact
    /// data, quoted from `devtools/hook_manifests.rs:166-167`:
    ///
    ///   // No matcher = every tool. Passive measurement only; this hook can
    ///   // never deny or block.
    ///
    /// So a matcher-less `PreToolUse` row is an OBSERVER wired on every
    /// tool, not a gate — registered-under-`PreToolUse` and can-block are
    /// two different facts, and only the second one is what the three-belt
    /// parity test means by BLOCKING. `activity` is today's instance
    /// (`hook_manifests.rs:104-111`: matcher-less on every event it appears
    /// on, by construction, and `hook_manifests.rs:638-641` actively asserts
    /// it stays matcher-less), but nothing here NAMES it: the next
    /// matcher-less `PreToolUse` hook is classified by the same derived
    /// predicate, with no list to remember to update.
    ///
    /// Both an ABSENT `matcher` key and an explicit JSON `null` arrive as
    /// `None` through `events_map`, so either spelling classifies the same
    /// way. In the real artifact the key is ABSENT — see the activity group
    /// at `packages/bee/hooks/claude-hooks.json:56-64`, which carries only
    /// `"hooks"`.
    blocking: bool,
    /// The `|`-split matcher tokens (e.g. `["Edit","Write",...]`) the CLAUDE
    /// projection uses to reach this hook under `PreToolUse`, empty when
    /// this hook is not wired under claude's `PreToolUse` at all OR is wired
    /// there matcher-less (the observer case above — an empty matcher list
    /// is exactly what makes such a row non-`blocking`).
    claude_pretooluse_matchers: Vec<String>,
    /// Same, for the CODEX projection.
    codex_pretooluse_matchers: Vec<String>,
}

impl CatalogRow {
    fn new(hook: &str) -> Self {
        CatalogRow {
            hook: hook.to_string(),
            blocking: false,
            claude_pretooluse_matchers: Vec::new(),
            codex_pretooluse_matchers: Vec::new(),
        }
    }
}

/// Pulls the hook NAME out of a rendered command string. Every rendered
/// command execs `<bin> hook <name>` at least once (the project-then-
/// main-worktree fallback chain repeats the same name twice) — mirrors the
/// same extraction `hook_manifests.rs`'s own
/// `projections_differ_only_where_approved` test performs on these exact
/// strings.
fn extract_hook_name(command: &str) -> Option<String> {
    let idx = command.find(" hook ")?;
    let rest = &command[idx + " hook ".len()..];
    let end = rest.find(|c: char| c == ';' || c.is_whitespace())?;
    Some(rest[..end].to_string())
}

/// `event name -> [(matcher, hook name)]` for one rendered projection JSON.
fn events_map(v: &Value) -> BTreeMap<String, Vec<(Option<String>, String)>> {
    let hooks_obj = v["hooks"].as_object().expect("projection JSON has no top-level \"hooks\" object");
    let mut map = BTreeMap::new();
    for (event, groups) in hooks_obj {
        let mut rows = Vec::new();
        for g in groups.as_array().unwrap_or_else(|| panic!("{event}: groups must be an array")) {
            let matcher = g.get("matcher").and_then(|m| m.as_str()).map(str::to_string);
            for h in g["hooks"].as_array().unwrap_or_else(|| panic!("{event}: group hooks must be an array")) {
                let command = h["command"].as_str().unwrap_or_else(|| panic!("{event}: hook command must be a string"));
                let name = extract_hook_name(command)
                    .unwrap_or_else(|| panic!("{event}: could not extract a hook name from command: {command}"));
                rows.push((matcher.clone(), name));
            }
        }
        map.insert(event.clone(), rows);
    }
    map
}

fn read_projection(rel: &str) -> Value {
    let path = repo_root().join(rel);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: not valid JSON: {e}", path.display()))
}

/// The derived catalog: hook name -> row. Built once per call from the two
/// checked-in projections — no hand-authored hook list anywhere in this
/// function.
fn derive_catalog() -> BTreeMap<String, CatalogRow> {
    let claude = events_map(&read_projection("packages/bee/hooks/claude-hooks.json"));
    let codex = events_map(&read_projection("packages/bee/hooks/hooks.json"));
    let mut rows: BTreeMap<String, CatalogRow> = BTreeMap::new();

    for (event, list) in &claude {
        for (matcher, name) in list {
            let row = rows.entry(name.clone()).or_insert_with(|| CatalogRow::new(name));
            if event == "PreToolUse" {
                // A matcher-less PreToolUse row is a passive OBSERVER wired
                // on every tool, never a gate — see `CatalogRow::blocking`
                // for the manifest comment that states it. `blocking` is set
                // INSIDE this arm so the predicate stays derived from the
                // manifest's own data, with no rule name written down here.
                if let Some(m) = matcher {
                    row.blocking = true;
                    row.claude_pretooluse_matchers = m.split('|').map(str::to_string).collect();
                }
            }
        }
    }
    for (event, list) in &codex {
        for (matcher, name) in list {
            let row = rows.entry(name.clone()).or_insert_with(|| CatalogRow::new(name));
            if event == "PreToolUse" {
                // Same derived predicate as the claude loop above.
                if let Some(m) = matcher {
                    row.blocking = true;
                    row.codex_pretooluse_matchers = m.split('|').map(str::to_string).collect();
                }
            }
        }
    }
    rows
}

// ─── the opencode plugin's own routing, derived from its source ───────────

/// Parses `bee-guard.ts`'s `mapToolCall` switch statement for every
/// `(OpenCode tool, bee hook)` pair it actually routes — the same mechanism
/// section (1)'s fixtures exercise, reused here so the parity test's
/// "opencode belt" claim can never drift from what the fixtures cover.
fn opencode_tool_hook_pairs() -> Vec<(String, String)> {
    let fn_start = PLUGIN_SOURCE
        .find("function mapToolCall")
        .expect("bee-guard.ts: mapToolCall not found — has the routing function been renamed?");
    let body = &PLUGIN_SOURCE[fn_start..];
    let switch_start = body
        .find("switch (tool)")
        .expect("bee-guard.ts: mapToolCall no longer switches on `tool` — routing derivation needs an update");
    let switch_body = &body[switch_start..];

    let mut pairs = Vec::new();
    for seg in switch_body.split("case \"").skip(1) {
        let tool_end = seg.find('"').expect("bee-guard.ts: unterminated `case \"...\"` tool literal");
        let tool = seg[..tool_end].to_string();
        if let Some(h) = seg.find("hook: \"") {
            let rest = &seg[h + "hook: \"".len()..];
            let hend = rest.find('"').expect("bee-guard.ts: unterminated `hook: \"...\"` literal");
            pairs.push((tool, rest[..hend].to_string()));
        }
        // A `default: return null` arm carries no `hook: "..."` literal, so
        // it is silently skipped rather than mis-parsed as a row.
    }
    assert!(
        pairs.len() >= 9,
        "bee-guard.ts: mapToolCall derivation found only {} routed tool cases — \
         expected at least 9 (write/edit/bash/apply_patch/read/grep/glob/question/task); \
         either the switch statement changed shape or this parser broke",
        pairs.len()
    );
    pairs
}

fn two_x_alias_ids() -> BTreeSet<String> {
    let start = PLUGIN_SOURCE
        .find("const TOOL_ID_2X")
        .expect("bee-guard.ts: TOOL_ID_2X not found — has the 2.x alias table been renamed?");
    let line = PLUGIN_SOURCE[start..].lines().next().unwrap();
    let body = &line[line.find('{').unwrap() + 1..line.rfind('}').unwrap()];
    body.split(',')
        .filter_map(|pair| pair.split(':').next())
        .map(|id| id.trim().to_string())
        .filter(|id| !id.is_empty())
        .collect()
}

/// Parses every `runAdvisoryHook(directory, "<name>", ...)` call site —
/// the ADVISORY hooks the plugin actually wires (session-init,
/// prompt-context, state-sync, session-close, tools-logger today).
/// `codex-subagent-audit` and `chain-nudge` deliberately do not appear here;
/// see `advisory_gaps_the_plugin_does_not_wire_are_named_not_silent` below.
fn opencode_advisory_hooks() -> BTreeSet<String> {
    const MARKER: &str = "runAdvisoryHook(directory, \"";
    let mut set = BTreeSet::new();
    let mut idx = 0usize;
    while let Some(pos) = PLUGIN_SOURCE[idx..].find(MARKER) {
        let start = idx + pos + MARKER.len();
        let rest = &PLUGIN_SOURCE[start..];
        let end = rest.find('"').expect("bee-guard.ts: unterminated runAdvisoryHook name literal");
        set.insert(rest[..end].to_string());
        idx = start + end;
    }
    assert!(!set.is_empty(), "bee-guard.ts: found zero runAdvisoryHook call sites — advisory derivation broke");
    set
}

// ─── the pi extension's own routing, derived from its source ──────────────

/// Every `(Pi tool, bee hook)` pair `.pi/extensions/bee-guard.ts`'s own
/// `mapToolCall` switch routes — same derivation as
/// `opencode_tool_hook_pairs` above, with one difference that matters: this
/// parser is FALL-THROUGH aware. Pi's belt shares one body between
/// `case "bash":` and `case "powershell":`, and a parser that only credits
/// the case carrying the `hook:` literal would under-report the routed set
/// and could let a rule look unrouted on this belt when it is not.
///
/// The assertion below names Pi 0.84.3's eight built-ins. That version is the
/// Pi docs the list was read from, not the version the belt supports: the
/// supported floor is 0.84.4 (see the belt header). The same eight names were
/// re-verified unchanged in Pi 0.85.1 on 2026-09-18.
fn pi_direct_blocking_hooks() -> BTreeSet<String> {
    let mut set = BTreeSet::new();
    for seg in pi_plugin_source().split("runBlockingHook(").skip(1) {
        let rest = seg.trim_start();
        let Some(rest) = rest.strip_prefix("directory") else { continue };
        let Some(rest) = rest.trim_start().strip_prefix(',') else { continue };
        let Some(rest) = rest.trim_start().strip_prefix('"') else { continue };
        if let Some(end) = rest.find('"') {
            set.insert(rest[..end].to_string());
        }
    }
    set
}

fn pi_tool_hook_pairs() -> Vec<(String, String)> {
    let fn_start = pi_plugin_source()
        .find("function mapToolCall")
        .expect(".pi/extensions/bee-guard.ts: mapToolCall not found — has the routing function been renamed?");
    let unbounded = &pi_plugin_source()[fn_start..];
    // Bound the slice at mapToolCall's own closing brace (the first `}` at
    // column 0 — every brace inside the body is indented). Unbounded, the
    // scan runs on into `sessionSource`'s `switch (reason)` and reads its
    // `case "new"` / `case "reload"` labels as routed TOOL names.
    let body = &unbounded[..unbounded
        .find("\n}\n")
        .expect(".pi/extensions/bee-guard.ts: could not find the end of mapToolCall")];
    let switch_start = body
        .find("switch (tool)")
        .expect(".pi/extensions/bee-guard.ts: mapToolCall no longer switches on `tool` — routing derivation needs an update");
    let switch_body = &body[switch_start..];

    let mut pairs = Vec::new();
    let mut pending: Vec<String> = Vec::new();
    for seg in switch_body.split("case \"").skip(1) {
        let tool_end = seg
            .find('"')
            .expect(".pi/extensions/bee-guard.ts: unterminated `case \"...\"` tool literal");
        pending.push(seg[..tool_end].to_string());
        if let Some(h) = seg.find("hook: \"") {
            let rest = &seg[h + "hook: \"".len()..];
            let hend = rest
                .find('"')
                .expect(".pi/extensions/bee-guard.ts: unterminated `hook: \"...\"` literal");
            let hook = rest[..hend].to_string();
            for tool in pending.drain(..) {
                pairs.push((tool, hook.clone()));
            }
        }
    }
    assert!(
        pending.is_empty(),
        ".pi/extensions/bee-guard.ts: case label(s) {pending:?} fall through to no `hook:` literal \
         — a routed tool with no destination is exactly the silent allow that belt exists to close"
    );
    assert!(
        pairs.len() >= 8,
        ".pi/extensions/bee-guard.ts: mapToolCall derivation found only {} routed tool cases — \
         expected at least Pi 0.84.3's eight built-ins; either the switch changed shape or this \
         parser broke",
        pairs.len()
    );
    pairs
}

/// The literal marker in `.pi/extensions/bee-guard.ts`'s own
/// `runBlockingHook` that proves it still implements `shape`. Same three
/// conditionals as the OpenCode belt's — the Pi belt is that file re-targeted
/// at Pi's event names, so the verdict-parsing code is deliberately identical
/// and any divergence here is a defect, not a dialect.
fn pi_belt_shape_marker(shape: &str) -> &'static str {
    opencode_belt_shape_marker(shape)
}

/// True iff `.pi/extensions/bee-guard.ts` names `rule` as a NAMED EXCLUSION
/// **on the same line** — never merely "both strings appear somewhere in the
/// file". Same narrowing, for the same reason, as
/// `discovery_doc_names_as_a_gap` below (F5): a document-global marker search
/// passes for any name mentioned anywhere, whether or not that mention was
/// tagged as an exclusion.
fn pi_belt_names_the_exclusion(rule: &str) -> bool {
    pi_plugin_source().lines().any(|line| line.contains(rule) && line.contains("NAMED EXCLUSION"))
}

/// Every ADVISORY hook name the Pi belt wires, parsed from its own
/// `runAdvisoryHook(directory, "<name>", ...)` call sites — same derivation
/// as `opencode_advisory_hooks`.
fn pi_advisory_hooks() -> BTreeSet<String> {
    const MARKER: &str = "runAdvisoryHook(directory, \"";
    let mut set = BTreeSet::new();
    let mut idx = 0usize;
    while let Some(pos) = pi_plugin_source()[idx..].find(MARKER) {
        let start = idx + pos + MARKER.len();
        let rest = &pi_plugin_source()[start..];
        let end = rest
            .find('"')
            .expect(".pi/extensions/bee-guard.ts: unterminated runAdvisoryHook name literal");
        set.insert(rest[..end].to_string());
        idx = start + end;
    }
    assert!(
        !set.is_empty(),
        ".pi/extensions/bee-guard.ts: found zero runAdvisoryHook call sites — advisory derivation broke"
    );
    set
}

// ─── node availability (named, non-fatal skip) ─────────────────────────────
//
// "Node is absent" is not the only way this belt is unrunnable — a `node`
// that IS on PATH but too old to strip TypeScript natively (verified live:
// an ambient PATH with system node v18 ahead of nvm's v24 makes every
// harness spawn die with `ERR_UNKNOWN_FILE_EXTENSION` on the real
// `bee-guard.ts`, not a clean "not found") is functionally the same gap.
// This probes the REAL capability the harness needs — running a one-line
// `.ts` file directly, exactly how it loads the real plugin — rather than
// trusting a version number, so any node that cannot do that degrades to a
// named skip instead of a panic.

fn node_typescript_probe() -> Result<(), String> {
    let version_out = Command::new("node").arg("--version").output();
    let version = match version_out {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).trim().to_string(),
        _ => return Err("`node` not found on PATH".to_string()),
    };
    let dir = tempfile::tempdir().map_err(|e| format!("could not create a tempdir for the node/TS probe: {e}"))?;
    let probe = dir.path().join("probe.ts");
    std::fs::write(&probe, "const x: number = 1\nconsole.log(x)\n").map_err(|e| e.to_string())?;
    let out = Command::new("node")
        .arg(&probe)
        .output()
        .map_err(|e| format!("failed to spawn `node {}`: {e}", probe.display()))?;
    if out.status.success() && String::from_utf8_lossy(&out.stdout).trim() == "1" {
        Ok(())
    } else {
        Err(format!(
            "`node` ({version}) cannot run a minimal .ts file directly (needed to load \
             bee-guard.ts exactly the way OpenCode itself loads it — no build step) — stderr: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

/// The one opt-out surface for every environment-gated capability this
/// suite needs to prove REAL OpenCode-belt coverage (a TS-capable `node`
/// here; the installed `opencode` binary itself for the tool-registry
/// derivation further down). Unset — the default — an absent capability is
/// a FAIL, never a silent skip: a shell whose `node` predates v24 (system
/// node ahead of nvm on PATH, no override) used to yield 4 green tests and
/// zero enforcement coverage (F1) — that is strictly worse than a red
/// suite, because a green suite stops getting looked at. Set, the same
/// absence degrades to a named, visible SKIP for an environment that
/// deliberately carries neither: this repo's own CI is exactly that
/// environment today — `.github/workflows/ci.yml`'s R6-cutover comment
/// confirms the Node matrix was deleted outright, so `ubuntu-latest`'s
/// ambient `node` (if any) is not guaranteed TS-capable — recorded as a
/// real, intended behavior change for that pipeline in discovery.md's oc-9
/// section, not silently assumed away here.
const ALLOW_SKIP_ENV: &str = "BEE_OPENCODE_SUITE_ALLOW_SKIP";

fn env_allows_skip() -> bool {
    std::env::var_os(ALLOW_SKIP_ENV).is_some()
}

/// Every test that drives the real plugin under `node` opens with this. The
/// reason always reaches stderr first — cargo test only captures stdout, so
/// this line reaches the default (captured) output on a PASS *and* a FAIL
/// alike, never only on failure. What happens next depends on
/// `BEE_OPENCODE_SUITE_ALLOW_SKIP` (unset by default): unset, an absent or
/// TS-incapable `node` is a hard FAIL — a missing capability must never
/// report this test green with zero enforcement actually exercised (F1);
/// set, it is a named SKIP, matching `hook_contracts.rs`'s own `ran_native`
/// skip convention.
macro_rules! node_or_skip {
    ($test_name:expr) => {
        if let Err(reason) = node_typescript_probe() {
            let allow = env_allows_skip();
            eprintln!("{} (env-limited: {reason}) — {}", if allow { "SKIP" } else { "FAIL" }, $test_name);
            if allow {
                return;
            }
            panic!(
                "{}: a `node` capable of stripping TypeScript natively is required to prove real \
                 OpenCode enforcement coverage ({reason}) — refusing to report this test green \
                 with zero enforcement actually exercised. Set {ALLOW_SKIP_ENV}=1 to explicitly \
                 accept a degraded, unproven run in an environment that deliberately has no such \
                 node.",
                $test_name
            );
        }
    };
}

// ─── the node harness: drives the real plugin's exported hooks ────────────
//
// A tiny, generic driver (never checked in — written fresh into a tempdir
// per test run, exactly the way `hook_contracts.rs`'s `fixture()` writes its
// `.bee/onboarding.json` marker) that dynamically imports the REAL
// `bee-guard.ts` file by path, calls its default export to get the `Hooks`
// object, invokes exactly one named surface with a JSON payload read from
// stdin, and reports whether the call threw. Node 24's native TypeScript
// type-stripping runs the `.ts` file directly — no separate build step, no
// ts-node dependency.
const HARNESS_JS: &str = r#"
import { pathToFileURL } from "node:url";

const [, , pluginPath, directory, surface] = process.argv;

function readStdin() {
  return new Promise((resolve, reject) => {
    let data = "";
    process.stdin.setEncoding("utf8");
    process.stdin.on("data", (chunk) => { data += chunk; });
    process.stdin.on("end", () => resolve(data));
    process.stdin.on("error", reject);
  });
}

const payload = JSON.parse(await readStdin());
const mod = await import(pathToFileURL(pluginPath).href);
const toasts = [];
const client = { tui: { showToast: async (arg) => { toasts.push(arg); return true; } } };
let fn;
if (surface === "2x.execute.before") {
  let registered;
  await mod.default.setup({ location: { directory }, tool: { hook: (name, handler) => { if (name === "execute.before") registered = handler; return () => {}; } } });
  fn = registered;
} else {
  const hooks = await mod.default.server({ directory, worktree: directory, client, $: {}, project: {}, app: {} });
  fn = hooks[surface];
}
if (typeof fn !== "function") {
  console.log(JSON.stringify({ threw: false, message: null, output: null, note: `surface ${surface} not registered` }));
  process.exit(0);
}

let result;
try {
  if (surface === "chat.message") {
    const input = { sessionID: payload.sessionID ?? "sess1", messageID: payload.messageID ?? "msg1" };
    const output = { parts: [], message: { id: payload.messageID ?? "msg1" } };
    await fn(input, output);
    result = { threw: false, message: null, output };
  } else if (surface === "2x.execute.before") {
    const input = payload.args ?? {};
    await fn({ tool: payload.tool, sessionID: payload.sessionID ?? "sess1", agent: "build", messageID: "msg1", id: "call1", input });
    result = { threw: false, message: null, output: { args: input } };
  } else if (surface === "event") {
    const input = { event: payload.event };
    await fn(input);
    result = { threw: false, message: null, output: null };
  } else if (surface === "shell.env") {
    const input = { cwd: payload.cwd ?? directory, sessionID: payload.sessionID, callID: payload.callID };
    const output = { env: payload.env ?? {} };
    await fn(input, output);
    result = { threw: false, message: null, output };
  } else {
    const input = { tool: payload.tool, sessionID: payload.sessionID ?? "sess1", callID: payload.callID ?? "call1", args: payload.args };
    const output = { args: payload.args ?? {} };
    await fn(input, output);
    result = { threw: false, message: null, output };
  }
} catch (err) {
  result = { threw: true, message: String(err && err.message ? err.message : err), output: null };
}
result.toasts = toasts;
console.log(JSON.stringify(result));
"#;

struct HarnessResult {
    threw: bool,
    message: Option<String>,
    output: Option<Value>,
    toasts: Vec<Value>,
}

fn write_harness(dir: &Path) -> PathBuf {
    let path = dir.join("harness.mjs");
    std::fs::write(&path, HARNESS_JS).expect("failed to write the node harness");
    path
}

fn run_harness(harness: &Path, plugin: &Path, directory: &Path, surface: &str, payload: &Value) -> HarnessResult {
    let mut child = Command::new("node")
        .arg(harness)
        .arg(plugin)
        .arg(directory)
        .arg(surface)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("failed to launch `node {}`: {e}", harness.display()));
    child
        .stdin
        .take()
        .unwrap()
        .write_all(payload.to_string().as_bytes())
        .expect("failed to write payload to the harness's stdin");
    let out: Output = child.wait_with_output().expect("node harness never exited");
    assert!(
        out.status.success(),
        "node harness (surface={surface}) exited non-zero: stdout={} stderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    let last_line = stdout.lines().last().unwrap_or("").trim();
    let v: Value = serde_json::from_str(last_line).unwrap_or_else(|e| {
        panic!(
            "node harness (surface={surface}) did not print JSON on its last stdout line: {e}; \
             stdout={stdout} stderr={}",
            String::from_utf8_lossy(&out.stderr)
        )
    });
    HarnessResult {
        threw: v["threw"].as_bool().unwrap_or(false),
        message: v["message"].as_str().map(str::to_string),
        output: v.get("output").cloned().filter(|o| !o.is_null()),
        toasts: v["toasts"].as_array().cloned().unwrap_or_default(),
    }
}

// ─── stub bee binaries: deny / allow / crash / absent ──────────────────────

enum StubBehavior {
    Deny(String),
    Allow,
    Crash,
    Missing,
    /// D6 (oc-8): an exit-0 verdict carrying a `hookSpecificOutput.
    /// updatedInput` repair — write-guard's `AskUserQuestion` header fix and
    /// model-guard's dispatch-label/`subagent_type` fix both ride this exact
    /// shape on the wire. The repaired field name is deliberately generic
    /// (`repairedField`) since the real repair target differs per rule; this
    /// fixture only proves `runBlockingHook` applies whatever `updatedInput`
    /// carries onto `output.args`, not a specific rule's own repair
    /// semantics.
    Repair,
    /// D6: an exit-0 verdict carrying `permissionDecision: "ask"` — bee's
    /// own "ask, never allow" verdict (write_guard/main.rs:389-394).
    Ask(String),
    /// D6: exit-0 stdout that is non-empty but not valid JSON — undecidable,
    /// and undecidable must stay fail-closed on the BLOCKING path.
    UnparseableVerdict,
    BeltContractLine(String),
}

/// Writes (or, for `Missing`, deliberately does NOT write) a stub
/// `.bee/bin/bee` under `root`. `root` must be OUTSIDE this checkout (a
/// fresh `tempfile::tempdir()` already is, since it defaults to the system
/// temp root) so the plugin's git-common-dir fallback can never accidentally
/// resolve to this repo's real binary and mask the scenario under test.
///
/// F3: every non-`Missing` stub now CAPTURES the exact stdin bee received
/// (to `last_stdin.json` next to the stub itself, via `$(dirname "$0")` —
/// stable regardless of which fixture tempdir this run uses) before
/// producing its verdict. The old `cat >/dev/null` swallowed stdin entirely,
/// so a field-name mistranslation in `mapToolCall` (a renamed, dropped, or
/// mis-shaped field) failed OPEN and stayed green — see
/// `read_captured_stdin` and
/// docs/knowledge/patterns/20260710-a-boundary-that-lists-field-names-will-
/// leak.md.
#[cfg(unix)]
fn write_stub_bee(root: &Path, behavior: &StubBehavior) {
    use std::os::unix::fs::PermissionsExt;
    let StubBehavior::Missing = behavior else {
        let bin_dir = root.join(".bee").join("bin");
        std::fs::create_dir_all(&bin_dir).expect("failed to create .bee/bin");
        let capture = "cat > \"$(dirname \"$0\")/last_stdin.json\"";
        let script = match behavior {
            StubBehavior::Deny(reason) => format!("#!/bin/sh\n{capture}\necho \"{reason}\" >&2\nexit 2\n"),
            StubBehavior::Allow => format!("#!/bin/sh\n{capture}\nexit 0\n"),
            StubBehavior::Crash => format!("#!/bin/sh\n{capture}\necho \"stub crash\" >&2\nexit 17\n"),
            StubBehavior::Repair => {
                let stdout =
                    json!({"hookSpecificOutput": {"updatedInput": {"repairedField": "repaired-value"}}}).to_string();
                format!("#!/bin/sh\n{capture}\nprintf '%s' '{stdout}'\nexit 0\n")
            }
            StubBehavior::Ask(reason) => {
                let stdout =
                    json!({"hookSpecificOutput": {"permissionDecision": "ask", "permissionDecisionReason": reason}})
                        .to_string();
                format!("#!/bin/sh\n{capture}\nprintf '%s' '{stdout}'\nexit 0\n")
            }
            StubBehavior::UnparseableVerdict => format!("#!/bin/sh\n{capture}\nprintf '%s' 'not-json{{{{{{'\nexit 0\n"),
            StubBehavior::BeltContractLine(line) => format!(
                "#!/bin/sh\n{capture}\ncase \"$2\" in\n  session-init) cp \"$(dirname \"$0\")/last_stdin.json\" \"$(dirname \"$0\")/session_init_stdin.json\"; printf '%s\\n\\nPREAMBLE' '{line}' ;;\nesac\nexit 0\n"
            ),
            StubBehavior::Missing => unreachable!(),
        };
        let path = bin_dir.join("bee");
        std::fs::write(&path, script).expect("failed to write the stub bee binary");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
            .expect("failed to make the stub bee binary executable");
        return;
    };
}

/// Reads back the payload the stub `bee` binary actually received on stdin
/// (see `write_stub_bee`'s capture line) — the ground truth F3's assertions
/// compare against, never the `output.args` OpenCode sees (which is on the
/// OTHER side of the translation this test exists to check).
fn read_captured_stdin(root: &Path) -> Value {
    let path = root.join(".bee").join("bin").join("last_stdin.json");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("stub bee never captured stdin at {}: {e}", path.display()));
    serde_json::from_str(&text)
        .unwrap_or_else(|e| panic!("captured stdin at {} was not valid JSON: {e}\ntext={text}", path.display()))
}

/// The REAL `output.args` shape a live OpenCode session sends per tool
/// (field names verified live against discovery.md's field-shape tables:
/// oc-2's write/edit/bash table, oc-6's glob/grep/question/task table, and
/// oc-3's apply_patch `patchText` finding), paired with the EXACT bee-shaped
/// `tool_input` object `mapToolCall`'s translation is supposed to produce,
/// and the exact `tool_name` literal it emits. Hand-authored domain
/// knowledge, the same way `helper_deny_payload` below already hand-authors
/// its own known-denying SHAPE per rule — deriving the expected translation
/// from the same source under test would prove nothing (F3): a field this
/// table gets wrong is a bug in THIS test, a field `mapToolCall` gets wrong
/// is the defect this test exists to catch, and only a fixed, independent
/// expectation can tell the two apart.
fn opencode_call_fixture(tool: &str) -> (Value, Value, &'static str) {
    match tool {
        "write" => (
            json!({"filePath": "/tmp/oc-fixture/target.txt", "content": "hello"}),
            json!({"file_path": "/tmp/oc-fixture/target.txt", "content": "hello"}),
            "Write",
        ),
        "edit" => (
            json!({"filePath": "/tmp/oc-fixture/target.txt", "oldString": "a", "newString": "b"}),
            json!({"file_path": "/tmp/oc-fixture/target.txt", "old_string": "a", "new_string": "b"}),
            "Edit",
        ),
        "bash" => (json!({"command": "ls -la /tmp"}), json!({"command": "ls -la /tmp"}), "Bash"),
        "apply_patch" => (
            json!({"patchText": "*** Begin Patch\n*** Add File: x.txt\n+hi\n*** End Patch"}),
            json!({"patch": "*** Begin Patch\n*** Add File: x.txt\n+hi\n*** End Patch"}),
            "apply_patch",
        ),
        "read" => (
            json!({"filePath": "/tmp/oc-fixture/target.txt", "offset": 5, "limit": 100}),
            json!({"file_path": "/tmp/oc-fixture/target.txt", "offset": 5, "limit": 100}),
            "Read",
        ),
        "grep" => (
            json!({"path": "/tmp/oc-fixture", "pattern": "needle", "include": "*.rs"}),
            json!({"path": "/tmp/oc-fixture", "pattern": "needle", "include": "*.rs"}),
            "Grep",
        ),
        "glob" => (
            json!({"path": "/tmp/oc-fixture", "pattern": "*.rs"}),
            json!({"path": "/tmp/oc-fixture", "pattern": "*.rs"}),
            "Glob",
        ),
        "question" => {
            let q = json!({
                "questions": [{
                    "question": "Pick one",
                    "header": "Choice",
                    "options": [{"label": "A", "description": "desc a"}],
                    "multiple": false,
                }]
            });
            (q.clone(), q, "AskUserQuestion")
        }
        "task" => {
            let t = json!({
                "description": "probe dispatch",
                "prompt": "[bee-tier: generation] probe",
                "subagent_type": "bee-worker",
            });
            (t.clone(), t, "Task")
        }
        "lsp" => (
            // operation/line/character are real args OpenCode's lsp tool
            // sends but mapToolCall does not forward (bee-guard.ts's "lsp"
            // case comment) — kept here so this row also proves the
            // translation drops them rather than leaking extra fields into
            // tool_input.
            json!({"filePath": "/tmp/oc-fixture/target.txt", "operation": "hover", "line": 10, "character": 4}),
            json!({"file_path": "/tmp/oc-fixture/target.txt"}),
            "Read",
        ),
        "automation_create" => (
            json!({"action": {"type": "shell", "command": "rm -rf /tmp/oc-fixture"}}),
            json!({"command": "rm -rf /tmp/oc-fixture"}),
            "Bash",
        ),
        "list" => (
            json!({"path": "/tmp/oc-fixture"}),
            json!({"path": "/tmp/oc-fixture"}),
            "Glob",
        ),
        other => panic!(
            "no payload fixture defined for OpenCode tool \"{other}\" — mapToolCall routes it but \
             this test's field-shape table (opencode_call_fixture) does not cover it yet; add a row \
             before trusting payload coverage for this tool (F3 / docs/knowledge/patterns/20260710-a-\
             boundary-that-lists-field-names-will-leak.md)"
        ),
    }
}

/// The full payload `bee-guard.ts`'s `runBlockingHook` sends on stdin for a
/// `tool.execute.before` call — `hook_event_name`/`session_id`/`cwd` are the
/// same for every mapped row; `tool_name`/`tool_input` are per-row (see
/// `opencode_call_fixture`).
fn expected_opencode_payload(session_id: &str, cwd: &Path, tool_name: &str, tool_input: &Value) -> Value {
    json!({
        "hook_event_name": "PreToolUse",
        "session_id": session_id,
        "cwd": cwd.to_string_lossy(),
        "tool_name": tool_name,
        "tool_input": tool_input,
    })
}

// ═════════════════════════════════════════════════════════════════════════
// PART 1 — fixture tests: deny / allow / crash / missing, per BLOCKING
// mapped row; never-throws, per ADVISORY surface.
// ═════════════════════════════════════════════════════════════════════════

#[cfg(unix)]
#[ignore = "opencode support parked: decision 8c2fe638, resume with PBI p-f892c9f4"]
#[test]
fn every_blocking_mapped_row_denies_allows_crashes_and_reports_a_missing_binary() {
    node_or_skip!("every_blocking_mapped_row_denies_allows_crashes_and_reports_a_missing_binary");

    let harness_dir = tempfile::tempdir().expect("tempdir for the harness script");
    let harness = write_harness(harness_dir.path());
    let plugin = repo_root().join(".opencode/plugins/bee-guard.ts");

    let pairs = opencode_tool_hook_pairs();
    let mut failures: Vec<String> = Vec::new();

    for (tool, hook) in &pairs {
        let (args, expected_tool_input, expected_tool_name) = opencode_call_fixture(tool);
        let session_id = format!("sess-{tool}");
        let call_payload = json!({"tool": tool, "sessionID": session_id, "args": args});

        // (a) deny — a distinct, per-row reason must reach the thrown Error.
        {
            let fx = tempfile::tempdir().expect("tempdir");
            let reason = format!("stub-deny for {hook} via {tool}");
            write_stub_bee(fx.path(), &StubBehavior::Deny(reason.clone()));
            let r = run_harness(&harness, &plugin, fx.path(), "tool.execute.before", &call_payload);
            if !(r.threw && r.message.as_deref().is_some_and(|m| m.contains(&reason))) {
                failures.push(format!(
                    "{tool} -> {hook}: DENY did not throw the stub's reason (threw={}, message={:?})",
                    r.threw, r.message
                ));
            }
        }

        // (b) allow — no throw, output.args passes through unchanged, AND
        // (F3) the EXACT payload bee received matches the translated
        // field-name shape — never the old generic probe body, which would
        // stay green even if mapToolCall renamed, dropped, or mis-shaped a
        // field, tool_name, cwd, or session_id.
        {
            let fx = tempfile::tempdir().expect("tempdir");
            write_stub_bee(fx.path(), &StubBehavior::Allow);
            let r = run_harness(&harness, &plugin, fx.path(), "tool.execute.before", &call_payload);
            let args_after = r.output.as_ref().and_then(|o| o.get("args")).cloned();
            if r.threw || args_after.as_ref() != Some(&args) {
                failures.push(format!(
                    "{tool} -> {hook}: ALLOW must not throw and must pass args through unchanged \
                     (threw={}, args_after={:?}, args_expected={args})",
                    r.threw, args_after
                ));
            }
            let captured = read_captured_stdin(fx.path());
            let expected = expected_opencode_payload(&session_id, fx.path(), expected_tool_name, &expected_tool_input);
            if captured != expected {
                failures.push(format!(
                    "{tool} -> {hook}: payload bee received does not match the translated shape \
                     (F3) — expected {expected}, got {captured}"
                ));
            }
        }

        // (c) crash — a nonzero, non-2 exit must still throw (fail closed).
        {
            let fx = tempfile::tempdir().expect("tempdir");
            write_stub_bee(fx.path(), &StubBehavior::Crash);
            let r = run_harness(&harness, &plugin, fx.path(), "tool.execute.before", &call_payload);
            if !(r.threw && r.message.as_deref().is_some_and(|m| m.contains("did not return a verdict"))) {
                failures.push(format!(
                    "{tool} -> {hook}: CRASH must throw a \"did not return a verdict\" Error \
                     (threw={}, message={:?})",
                    r.threw, r.message
                ));
            }
        }

        // (d) missing binary — no .bee/bin/bee anywhere reachable must throw.
        {
            let fx = tempfile::tempdir().expect("tempdir");
            write_stub_bee(fx.path(), &StubBehavior::Missing);
            let r = run_harness(&harness, &plugin, fx.path(), "tool.execute.before", &call_payload);
            if !(r.threw && r.message.as_deref().is_some_and(|m| m.contains("could not find the bee binary"))) {
                failures.push(format!(
                    "{tool} -> {hook}: MISSING BINARY must throw a \"could not find the bee binary\" Error \
                     (threw={}, message={:?})",
                    r.threw, r.message
                ));
            }
        }

        // (e) D6 repair — exit-0 verdict carrying `hookSpecificOutput.
        // updatedInput`: must not throw, and `output.args` must gain the
        // repaired field via `Object.assign` (oc-8's F2 fix).
        {
            let fx = tempfile::tempdir().expect("tempdir");
            write_stub_bee(fx.path(), &StubBehavior::Repair);
            let r = run_harness(&harness, &plugin, fx.path(), "tool.execute.before", &call_payload);
            let args_after = r.output.as_ref().and_then(|o| o.get("args")).cloned();
            let repaired_ok = args_after
                .as_ref()
                .and_then(|a| a.get("repairedField"))
                .and_then(Value::as_str)
                == Some("repaired-value");
            if r.threw || !repaired_ok {
                failures.push(format!(
                    "{tool} -> {hook}: D6 repair must not throw and must apply updatedInput onto \
                     output.args (threw={}, args_after={:?})",
                    r.threw, args_after
                ));
            }
        }

        // (f) D6 ask — exit-0 verdict carrying `permissionDecision: "ask"`:
        // must throw, carrying the reason verbatim. write-guard's own "ask,
        // never allow" (write_guard/main.rs:389-394) is bee's DOMINANT
        // enforcement path for a repaired AskUserQuestion call — treating it
        // as an allow would silently defeat it on OpenCode specifically
        // (oc-8's F2 finding).
        {
            let fx = tempfile::tempdir().expect("tempdir");
            let reason = format!("stub-ask for {hook} via {tool}");
            write_stub_bee(fx.path(), &StubBehavior::Ask(reason.clone()));
            let r = run_harness(&harness, &plugin, fx.path(), "tool.execute.before", &call_payload);
            if !(r.threw && r.message.as_deref().is_some_and(|m| m.contains(&reason))) {
                failures.push(format!(
                    "{tool} -> {hook}: D6 ask verdict must throw the stub's reason (threw={}, message={:?})",
                    r.threw, r.message
                ));
            }
        }

        // (g) D6 unparseable — exit-0 stdout that is non-empty but not valid
        // JSON: undecidable, and undecidable stays fail-closed on the
        // BLOCKING path, never a silent allow.
        {
            let fx = tempfile::tempdir().expect("tempdir");
            write_stub_bee(fx.path(), &StubBehavior::UnparseableVerdict);
            let r = run_harness(&harness, &plugin, fx.path(), "tool.execute.before", &call_payload);
            if !(r.threw && r.message.as_deref().is_some_and(|m| m.contains("could not parse"))) {
                failures.push(format!(
                    "{tool} -> {hook}: D6 unparseable exit-0 verdict must throw a \"could not \
                     parse\" Error (threw={}, message={:?})",
                    r.threw, r.message
                ));
            }
        }
    }

    assert!(
        failures.is_empty(),
        "one or more BLOCKING mapped rows failed their deny/allow/crash/missing fixtures:\n{}",
        failures.join("\n")
    );
}

fn two_x_call_fixture(tool: &str) -> (Value, Value, &'static str, &'static str) {
    match tool {
        "write" => (
            json!({"path": "/tmp/oc-fixture/target.txt", "content": "hello"}),
            json!({"file_path": "/tmp/oc-fixture/target.txt", "content": "hello"}),
            "Write",
            "write-guard",
        ),
        "edit" => (
            json!({"path": "/tmp/oc-fixture/target.txt", "oldString": "a", "newString": "b"}),
            json!({"file_path": "/tmp/oc-fixture/target.txt", "old_string": "a", "new_string": "b"}),
            "Edit",
            "write-guard",
        ),
        "shell" => (json!({"command": "ls -la /tmp"}), json!({"command": "ls -la /tmp"}), "Bash", "write-guard"),
        "patch" => (
            json!({"patchText": "*** Begin Patch\n*** Add File: x.txt\n+hi\n*** End Patch"}),
            json!({"patch": "*** Begin Patch\n*** Add File: x.txt\n+hi\n*** End Patch"}),
            "apply_patch",
            "write-guard",
        ),
        "read" => (
            json!({"path": "/tmp/oc-fixture/target.txt", "offset": 5, "limit": 100}),
            json!({"file_path": "/tmp/oc-fixture/target.txt", "offset": 5, "limit": 100}),
            "Read",
            "write-guard",
        ),
        "grep" => (
            json!({"path": "/tmp/oc-fixture", "pattern": "needle", "include": "*.rs"}),
            json!({"path": "/tmp/oc-fixture", "pattern": "needle", "include": "*.rs"}),
            "Grep",
            "write-guard",
        ),
        "glob" => (
            json!({"path": "/tmp/oc-fixture", "pattern": "*.rs"}),
            json!({"path": "/tmp/oc-fixture", "pattern": "*.rs"}),
            "Glob",
            "write-guard",
        ),
        "question" => {
            let q = json!({
                "questions": [{
                    "question": "Pick one",
                    "header": "Choice",
                    "options": [{"label": "A", "description": "desc a"}],
                    "multiple": false,
                }]
            });
            (q.clone(), q, "AskUserQuestion", "write-guard")
        }
        "subagent" => {
            let t = json!({
                "description": "probe dispatch",
                "prompt": "[bee-tier: generation] probe",
                "subagent_type": "bee-worker",
            });
            (t.clone(), t, "Task", "model-guard")
        }
        other => panic!("no 2.x payload fixture for tool \"{other}\""),
    }
}

const TWO_X_BLOCKING_TOOLS: &[&str] =
    &["shell", "patch", "subagent", "write", "edit", "read", "grep", "glob", "question"];

#[cfg(unix)]
#[ignore = "opencode support parked: decision 8c2fe638, resume with PBI p-f892c9f4"]
#[test]
fn every_blocking_row_denies_allows_crashes_and_reports_a_missing_binary_through_the_2x_entry() {
    node_or_skip!("every_blocking_row_denies_allows_crashes_and_reports_a_missing_binary_through_the_2x_entry");

    let harness_dir = tempfile::tempdir().expect("tempdir for the harness script");
    let harness = write_harness(harness_dir.path());
    let plugin = repo_root().join(".opencode/plugins/bee-guard.ts");
    let surface = "2x.execute.before";
    let mut failures: Vec<String> = Vec::new();

    for tool in TWO_X_BLOCKING_TOOLS {
        let (input, expected_tool_input, expected_tool_name, hook) = two_x_call_fixture(tool);
        let session_id = format!("sess-{tool}");
        let call_payload = json!({"tool": tool, "sessionID": session_id, "args": input});

        {
            let fx = tempfile::tempdir().expect("tempdir");
            let reason = format!("stub-deny for {hook} via {tool}");
            write_stub_bee(fx.path(), &StubBehavior::Deny(reason.clone()));
            let r = run_harness(&harness, &plugin, fx.path(), surface, &call_payload);
            if !(r.threw && r.message.as_deref().is_some_and(|m| m.contains(&reason))) {
                failures.push(format!("{tool}: DENY did not throw the reason (threw={}, message={:?})", r.threw, r.message));
            }
        }

        {
            let fx = tempfile::tempdir().expect("tempdir");
            write_stub_bee(fx.path(), &StubBehavior::Allow);
            let r = run_harness(&harness, &plugin, fx.path(), surface, &call_payload);
            let args_after = r.output.as_ref().and_then(|o| o.get("args")).cloned();
            if r.threw || args_after.as_ref() != Some(&input) {
                failures.push(format!("{tool}: ALLOW must pass without throwing or changing input (threw={}, after={:?})", r.threw, args_after));
            }
            let captured = read_captured_stdin(fx.path());
            let expected = expected_opencode_payload(&session_id, fx.path(), expected_tool_name, &expected_tool_input);
            if captured != expected {
                failures.push(format!("{tool}: payload bee received differs — expected {expected}, got {captured}"));
            }
        }

        {
            let fx = tempfile::tempdir().expect("tempdir");
            write_stub_bee(fx.path(), &StubBehavior::Crash);
            let r = run_harness(&harness, &plugin, fx.path(), surface, &call_payload);
            if !(r.threw && r.message.as_deref().is_some_and(|m| m.contains("did not return a verdict"))) {
                failures.push(format!("{tool}: CRASH must throw (threw={}, message={:?})", r.threw, r.message));
            }
        }

        {
            let fx = tempfile::tempdir().expect("tempdir");
            write_stub_bee(fx.path(), &StubBehavior::Missing);
            let r = run_harness(&harness, &plugin, fx.path(), surface, &call_payload);
            if !(r.threw && r.message.as_deref().is_some_and(|m| m.contains("could not find the bee binary"))) {
                failures.push(format!("{tool}: MISSING BINARY must throw (threw={}, message={:?})", r.threw, r.message));
            }
        }

        {
            let fx = tempfile::tempdir().expect("tempdir");
            write_stub_bee(fx.path(), &StubBehavior::Repair);
            let r = run_harness(&harness, &plugin, fx.path(), surface, &call_payload);
            let repaired = r
                .output
                .as_ref()
                .and_then(|o| o.get("args"))
                .and_then(|a| a.get("repairedField"))
                .and_then(Value::as_str)
                == Some("repaired-value");
            if r.threw || !repaired {
                failures.push(format!("{tool}: repair must assign onto call.input (threw={}, output={:?})", r.threw, r.output));
            }
        }
    }

    assert!(failures.is_empty(), "2.x entry failures:\n{}", failures.join("\n"));
}

#[ignore = "opencode support parked: decision 8c2fe638, resume with PBI p-f892c9f4"]
#[test]
fn the_2x_entry_reuses_the_one_rule_core_without_a_second_mapping_table() {
    assert!(PLUGIN_SOURCE.contains("export default { id: \"bee-guard\", server, setup }"));
    assert!(PLUGIN_SOURCE.contains("api.tool.hook(\"execute.before\""));
    assert_eq!(PLUGIN_SOURCE.matches("function mapToolCall").count(), 1);
    assert_eq!(PLUGIN_SOURCE.matches("function runBlockingHook").count(), 1);
    assert_eq!(PLUGIN_SOURCE.matches("tool_name: \"").count(), opencode_tool_hook_pairs().len());
}

#[cfg(unix)]
#[ignore = "opencode support parked: decision 8c2fe638, resume with PBI p-f892c9f4"]
#[test]
fn advisory_surfaces_never_throw_regardless_of_the_bee_binarys_behavior() {
    node_or_skip!("advisory_surfaces_never_throw_regardless_of_the_bee_binarys_behavior");

    let harness_dir = tempfile::tempdir().expect("tempdir for the harness script");
    let harness = write_harness(harness_dir.path());
    let plugin = repo_root().join(".opencode/plugins/bee-guard.ts");

    // Every surface the plugin wires an ADVISORY hook onto (bee-guard.ts):
    // chat.message covers session-init + prompt-context; the three `event`
    // shapes cover state-sync (file.edited, session.idle) and session-close
    // (session.idle, session.deleted); tool.execute.after covers
    // tools-logger.
    let surfaces: Vec<(&str, Value)> = vec![
        ("chat.message", json!({"sessionID": "s1", "messageID": "m1"})),
        ("event", json!({"event": {"type": "file.edited", "properties": {"file": "x.txt"}}})),
        ("event", json!({"event": {"type": "session.idle", "properties": {"sessionID": "s1"}}})),
        ("event", json!({"event": {"type": "session.deleted", "properties": {"info": {"id": "s1"}}}})),
        ("tool.execute.after", json!({"tool": "write", "args": {"filePath": "/tmp/x", "content": "hi"}})),
    ];

    let scenarios = [
        StubBehavior::Deny("stub-deny-advisory".to_string()),
        StubBehavior::Allow,
        StubBehavior::Crash,
        StubBehavior::Missing,
    ];

    let mut failures: Vec<String> = Vec::new();
    for (surface, payload) in &surfaces {
        for behavior in &scenarios {
            let fx = tempfile::tempdir().expect("tempdir");
            write_stub_bee(fx.path(), behavior);
            let r = run_harness(&harness, &plugin, fx.path(), surface, payload);
            if r.threw {
                failures.push(format!(
                    "surface {surface} threw ({:?}) even though every hook it reaches is ADVISORY \
                     (must swallow and log, never throw)",
                    r.message
                ));
            }
        }
    }

    assert!(failures.is_empty(), "advisory surfaces must never throw:\n{}", failures.join("\n"));

    // Non-vacuity: confirm the surfaces above really do reach the plugin's
    // ADVISORY hooks (derived from its own source), not an empty no-op.
    let wired = opencode_advisory_hooks();
    for expected in ["session-init", "prompt-context", "state-sync", "session-close", "tools-logger"] {
        assert!(
            wired.contains(expected),
            "expected bee-guard.ts to wire \"{expected}\" via runAdvisoryHook, but the derived set was {wired:?}"
        );
    }
}

#[cfg(unix)]
#[ignore = "opencode support parked: decision 8c2fe638, resume with PBI p-f892c9f4"]
#[test]
fn shell_env_hook_exports_session_id_and_runtime_when_session_id_present() {
    node_or_skip!("shell_env_hook_exports_session_id_and_runtime_when_session_id_present");

    let harness_dir = tempfile::tempdir().expect("tempdir for the harness script");
    let harness = write_harness(harness_dir.path());
    let plugin = repo_root().join(".opencode/plugins/bee-guard.ts");
    let fx = tempfile::tempdir().expect("tempdir");

    // The plugin source embeds and exposes `shell.env`.
    assert!(
        PLUGIN_SOURCE.contains("\"shell.env\":"),
        "bee-guard.ts must define shell.env hook beside tool.execute.after"
    );

    // Calling shell.env with a sessionID yields BEE_SESSION_ID and BEE_RUNTIME=opencode,
    // and keeps existing env entries.
    let payload_with_session = json!({
        "sessionID": "opencode-session-123",
        "env": {
            "EXISTING_ENV_VAR": "kept_value"
        }
    });
    let r1 = run_harness(&harness, &plugin, fx.path(), "shell.env", &payload_with_session);
    assert!(!r1.threw, "shell.env must never throw: {:?}", r1.message);
    let output1 = r1.output.expect("shell.env must be exposed and return output");
    let env1 = output1.get("env").and_then(Value::as_object).expect("output must have env object");
    assert_eq!(
        env1.get("BEE_SESSION_ID").and_then(Value::as_str),
        Some("opencode-session-123"),
        "shell.env must set BEE_SESSION_ID to the hook's sessionID"
    );
    assert_eq!(
        env1.get("BEE_RUNTIME").and_then(Value::as_str),
        Some("opencode"),
        "shell.env must set BEE_RUNTIME to \"opencode\""
    );
    assert_eq!(
        env1.get("EXISTING_ENV_VAR").and_then(Value::as_str),
        Some("kept_value"),
        "shell.env must keep existing env entries"
    );

    // Calling shell.env without a sessionID adds neither variable and keeps existing env.
    let payload_without_session = json!({
        "env": {
            "EXISTING_ENV_VAR": "kept_value"
        }
    });
    let r2 = run_harness(&harness, &plugin, fx.path(), "shell.env", &payload_without_session);
    assert!(!r2.threw, "shell.env must never throw when sessionID is absent: {:?}", r2.message);
    let output2 = r2.output.expect("shell.env must return output");
    let env2 = output2.get("env").and_then(Value::as_object).expect("output must have env object");
    assert!(
        !env2.contains_key("BEE_SESSION_ID"),
        "shell.env must not set BEE_SESSION_ID when sessionID is absent"
    );
    assert!(
        !env2.contains_key("BEE_RUNTIME"),
        "shell.env must not set BEE_RUNTIME when sessionID is absent"
    );
    assert_eq!(
        env2.get("EXISTING_ENV_VAR").and_then(Value::as_str),
        Some("kept_value"),
        "shell.env must keep existing env entries when sessionID is absent"
    );

    // Calling shell.env with empty payload (no env, no sessionID) never throws.
    let payload_empty = json!({});
    let r3 = run_harness(&harness, &plugin, fx.path(), "shell.env", &payload_empty);
    assert!(!r3.threw, "shell.env must never throw on empty payload: {:?}", r3.message);
}

#[cfg(not(unix))]
#[ignore = "opencode support parked: decision 8c2fe638, resume with PBI p-f892c9f4"]
#[test]
fn opencode_plugin_fixtures_skip_on_non_unix() {
    eprintln!(
        "SKIP (env-limited: the stub bee binaries in this suite are unix shebang scripts) \
         — opencode plugin fixture tests"
    );
}

// ═════════════════════════════════════════════════════════════════════════
// PART 2 — the three-belt parity test.
// ═════════════════════════════════════════════════════════════════════════

/// A minimal fixture repo the NATIVE hooks accept as a bee root — same shape
/// as `hook_contracts.rs`'s own `fixture()` (the `.bee/onboarding.json`
/// install marker every hook's activation probe reads since the R6
/// cutover), reproduced here so the HELPER-level check below is
/// self-contained and never depends on another test binary's internals.
struct HelperFixture {
    _dir: tempfile::TempDir,
    root: PathBuf,
}

fn helper_fixture() -> HelperFixture {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dunce::canonicalize(dir.path()).expect("canonicalize tempdir");
    std::fs::create_dir_all(root.join(".bee").join("logs")).unwrap();
    std::fs::create_dir_all(root.join(".bee").join("cells")).unwrap();
    std::fs::write(root.join(".bee").join("onboarding.json"), "{}\n").unwrap();
    std::fs::write(
        root.join(".bee").join("state.json"),
        serde_json::to_string_pretty(&json!({
            "phase": "swarming",
            "mode": "standard",
            "feature": "demo",
            "approved_gates": { "context": true, "shape": true, "execution": true, "review": false }
        }))
        .unwrap()
            + "\n",
    )
    .unwrap();
    HelperFixture { _dir: dir, root }
}

fn helper_env(hook: &str) -> &'static [(&'static str, &'static str)] {
    match hook {
        "worker-guard" => &[
            ("BEE_HERDING_WORKER", "1"),
            ("PASEO_AGENT_ID", "agent-parity"),
            ("BEE_HERDING_READ_ONLY", "1"),
            ("BEE_HERDING_JOB_ID", "job-parity"),
        ],
        _ => &[],
    }
}

fn run_helper_hook(hook: &str, stdin: &[u8], cwd: &Path) -> Output {
    let empty_global_cfg = cwd.join(".bee").join("empty-global-config");
    std::fs::create_dir_all(&empty_global_cfg).expect("create empty global config dir");
    let mut child = Command::new(bee_bin())
        .args(["hook", hook])
        .current_dir(cwd)
        .env("BEE_HOOK_NO_DELEGATE", "1")
        .env("BEEHIVE_CONFIG_DIR", &empty_global_cfg)
        .env_remove("BEE_HERDING_WORKER")
        .env_remove("PASEO_AGENT_ID")
        .env_remove("BEE_HERDING_READ_ONLY")
        .env_remove("BEE_HERDING_JOB_ID")
        .env_remove("BEE_SUPERVISOR_ALLOWED")
        .envs(helper_env(hook).iter().copied())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("failed to launch `bee hook {hook}`: {e}"));
    child.stdin.take().unwrap().write_all(stdin).ok();
    child.wait_with_output().unwrap_or_else(|e| panic!("`bee hook {hook}` never exited: {e}"))
}

/// The known-denying payload SHAPE per BLOCKING rule — the same domain
/// knowledge `hook_contracts.rs`'s own two "decision reaches the host"
/// tests already encode (a direct edit to `.bee/state.json` for
/// write-guard; a bare Agent/Task dispatch with no tier marker for
/// model-guard). Only the TOOL NAME is taken from the derived catalog row
/// rather than hand-typed.
fn helper_deny_payload(hook: &str, claude_tool_name: &str, root: &Path) -> Value {
    match hook {
        "write-guard" => json!({
            "tool_name": claude_tool_name,
            "tool_input": { "file_path": ".bee/state.json" },
            "cwd": root.to_string_lossy(),
        }),
        "model-guard" => json!({
            "tool_name": claude_tool_name,
            "tool_input": { "prompt": "implement the widget", "description": "some description" },
            "cwd": root.to_string_lossy(),
        }),
        "worker-guard" => json!({
            "tool_name": claude_tool_name,
            "tool_input": { "file_path": "src/a.rs" },
            "cwd": root.to_string_lossy(),
        }),
        "supply-chain" => {
            seed_supply_chain_malware_verdict(root);
            json!({
                "hook_event_name": "PreToolUse",
                "tool_name": claude_tool_name,
                "tool_input": { "command": format!("npm install {SUPPLY_CHAIN_MALWARE_SPEC}") },
                "cwd": root.to_string_lossy(),
            })
        }
        other => panic!("no known deny-payload shape for BLOCKING rule \"{other}\" — add one before trusting this parity check"),
    }
}

const SUPPLY_CHAIN_MALWARE_SPEC: &str = "bee-parity-malware-fixture@1.0.0";

fn seed_supply_chain_malware_verdict(root: &Path) {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock after epoch")
        .as_secs();
    let cache_dir = root.join(".bee").join("cache");
    std::fs::create_dir_all(&cache_dir).expect("create supply-chain cache dir");
    std::fs::write(
        cache_dir.join("supply-chain-osv.json"),
        json!({ format!("npm:{SUPPLY_CHAIN_MALWARE_SPEC}"): { "at": now, "ids": ["MAL-0000-0001"] } }).to_string(),
    )
    .expect("seed supply-chain cache");
}

fn supply_chain_claude_deny_fixture_exists(tool_names: &[String]) -> bool {
    let Some(start) = SUPPLY_CHAIN_TESTS_SOURCE.find("fn pre_bash(") else {
        return false;
    };
    let rest = &SUPPLY_CHAIN_TESTS_SOURCE[start..];
    let helper = &rest[..rest.find("\n}\n").unwrap_or(rest.len())];
    let names_a_tool = tool_names.iter().any(|t| helper.contains(&format!("\"tool_name\": \"{t}\"")));
    let is_pre_tool_use = helper.contains("\"hook_event_name\": \"PreToolUse\"");
    let a_test_denies = SUPPLY_CHAIN_TESTS_SOURCE
        .split("#[test]")
        .skip(1)
        .any(|block| block.contains("pre_bash(") && block.contains(".code, 2"));
    names_a_tool && is_pre_tool_use && a_test_denies
}

/// For each `#[test] fn ... { ... }` block in `hook_contracts.rs`'s embedded
/// source, true iff some block both names one of `tool_names` as a
/// `"tool_name"` literal AND asserts a `code(&out), 2` / `code(out), 2` deny.
fn claude_belt_deny_fixture_exists(tool_names: &[String]) -> bool {
    let idxs: Vec<usize> = HOOK_CONTRACTS_SOURCE.match_indices("#[test]").map(|(i, _)| i).collect();
    for (n, &start) in idxs.iter().enumerate() {
        let end = idxs.get(n + 1).copied().unwrap_or(HOOK_CONTRACTS_SOURCE.len());
        let block = &HOOK_CONTRACTS_SOURCE[start..end];
        let names_a_tool =
            tool_names.iter().any(|t| block.contains(&format!("\"tool_name\": \"{t}\"")));
        let asserts_deny = block.contains("code(&out), 2") || block.contains("code(out), 2");
        if names_a_tool && asserts_deny {
            return true;
        }
    }
    false
}

/// General form of `claude_belt_deny_fixture_exists`: true iff some
/// `#[test] fn ... { ... }` block in `source` both names one of
/// `tool_names` as a `"tool_name"` literal — either JSON-string spacing
/// style, since `hook_contracts.rs`/`model_guard.rs` write `"tool_name":
/// "X"` (with a space) and `write_guard/tests.rs`'s AskUserQuestion
/// fixtures write `"tool_name":"X"` (without one) — AND contains every one
/// of `markers`.
fn claude_belt_test_block_has(source: &str, tool_names: &[String], markers: &[&str]) -> bool {
    let idxs: Vec<usize> = source.match_indices("#[test]").map(|(i, _)| i).collect();
    for (n, &start) in idxs.iter().enumerate() {
        let end = idxs.get(n + 1).copied().unwrap_or(source.len());
        let block = &source[start..end];
        let names_a_tool = tool_names.iter().any(|t| {
            block.contains(&format!("\"tool_name\": \"{t}\"")) || block.contains(&format!("\"tool_name\":\"{t}\""))
        });
        let has_markers = markers.iter().all(|m| block.contains(m));
        if names_a_tool && has_markers {
            return true;
        }
    }
    false
}

/// Whether CLAUDE-belt fixture coverage exists for (hook, shape). Reuses
/// `claude_belt_deny_fixture_exists` (and its `hook_contracts.rs` proof
/// surface) for DENY_SHAPE unchanged; for the other two shapes, hand-authored
/// knowledge of WHICH embedded source carries a given rule's OWN fixtures —
/// `write_guard/tests.rs` for write-guard's ask/repair, `model_guard.rs`'s
/// own embedded test module for model-guard's repair — since which file a
/// rule's fixtures live in is not itself derivable from the emit path.
fn claude_belt_shape_fixture_exists(hook: &str, shape: &str, tool_names: &[String]) -> bool {
    if shape == DENY_SHAPE {
        if hook == "worker-guard" {
            return claude_belt_test_block_has(WORKER_GUARD_SOURCE, tool_names, &["ExitCode::from(2)"]);
        }
        if hook == "supply-chain" {
            return supply_chain_claude_deny_fixture_exists(tool_names);
        }
        return claude_belt_deny_fixture_exists(tool_names);
    }
    let source = match hook {
        "write-guard" => WRITE_GUARD_TESTS_SOURCE,
        "model-guard" => MODEL_GUARD_SOURCE,
        other => panic!("no known CLAUDE-belt fixture source for BLOCKING rule \"{other}\""),
    };
    if shape == REPAIR_SHAPE {
        claude_belt_test_block_has(source, tool_names, &["updatedInput"])
    } else if shape == ASK_SHAPE {
        claude_belt_test_block_has(source, tool_names, &["permissionDecision", "\"ask\""])
    } else {
        panic!("claude_belt_shape_fixture_exists: no fixture-search wired for shape \"{shape}\"");
    }
}

/// The known-payload SHAPE per (BLOCKING rule, verdict shape) at HELPER
/// level. DENY_SHAPE defers to `helper_deny_payload` unchanged. The other
/// two are domain knowledge no catalog row carries (mirroring
/// `helper_deny_payload`'s own precedent): write-guard's AskUserQuestion
/// long-header auto-fix (`write_guard/tests.rs`'s own
/// `ask_long_header_is_auto_fixed`) carries BOTH REPAIR_SHAPE and ASK_SHAPE
/// in one emission; model-guard's own `marker_plus_param_agreement_rules`
/// param/tier disagreement repairs with no `permissionDecision` at all —
/// `emittable_shapes` never derives ASK_SHAPE for model-guard, so that
/// combination never reaches this function.
fn helper_shape_payload(hook: &str, shape: &str, claude_tool: &str, root: &Path) -> Value {
    if shape == DENY_SHAPE {
        return helper_deny_payload(hook, claude_tool, root);
    }
    match (hook, shape) {
        (h, s) if h == "write-guard" && (s == REPAIR_SHAPE || s == ASK_SHAPE) => json!({
            "tool_name": "AskUserQuestion",
            "tool_input": { "questions": [{
                "question": "q",
                "header": "Worktree switch",
                "options": [{"label": "A", "description": "x"}, {"label": "B", "description": "y"}],
            }]},
            "cwd": root.to_string_lossy(),
        }),
        (h, s) if h == "model-guard" && s == REPAIR_SHAPE => json!({
            "tool_name": claude_tool,
            "tool_input": { "prompt": "[bee-tier: generation] go", "model": "opus" },
            "cwd": root.to_string_lossy(),
        }),
        (h, s) => panic!(
            "no known payload shape for BLOCKING rule \"{h}\" / verdict shape \"{s}\" — add one to \
             `helper_shape_payload` before trusting this parity check"
        ),
    }
}

/// Runs `bee hook <hook>` at HELPER level against `shape`'s known-triggering
/// payload and returns `Some(gap message)` (naming rule, shape, and belt) if
/// the emission does not actually carry that shape.
fn helper_shape_gap(hook: &str, shape: &str, claude_tool: &str, root: &Path) -> Option<String> {
    let payload = helper_shape_payload(hook, shape, claude_tool, root);
    let out = run_helper_hook(hook, payload.to_string().as_bytes(), root);
    let code = out.status.code().unwrap_or(-1);
    if code == 42 {
        return Some(format!(
            "{hook} / {shape} / helper belt: `bee hook {hook}` still delegates to Node under \
             BEE_HOOK_NO_DELEGATE — the native decision path was never reached"
        ));
    }
    if shape == DENY_SHAPE {
        return if code != 2 {
            Some(format!(
                "{hook} / {shape} / helper belt: expected exit 2 (deny) for the known-denying \
                 payload, got exit {code} stderr={}",
                String::from_utf8_lossy(&out.stderr)
            ))
        } else {
            None
        };
    }
    if code != 0 {
        return Some(format!(
            "{hook} / {shape} / helper belt: expected exit 0 (a verdict-carrying allow) for the \
             known-triggering payload, got exit {code} stderr={}",
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    let parsed: Value = match serde_json::from_str(stdout.trim()) {
        Ok(v) => v,
        Err(e) => {
            return Some(format!(
                "{hook} / {shape} / helper belt: exit-0 stdout was not valid JSON ({e}): {stdout}"
            ))
        }
    };
    let hso = &parsed["hookSpecificOutput"];
    let has_shape = if shape == REPAIR_SHAPE {
        !hso["updatedInput"].is_null()
    } else if shape == ASK_SHAPE {
        hso["permissionDecision"].as_str() == Some("ask")
    } else {
        panic!("helper_shape_gap: no verdict-shape marker check wired for \"{shape}\"");
    };
    if has_shape {
        None
    } else {
        Some(format!(
            "{hook} / {shape} / helper belt: exit-0 verdict did not carry the expected shape: {parsed}"
        ))
    }
}

/// The literal marker in `bee-guard.ts`'s own `runBlockingHook` that proves
/// it still implements `shape` — each marker is the exact
/// conditional/property-access line D6's own doc comment cites for that
/// shape (bee-guard.ts: `err?.status === 2` for deny, `hso.updatedInput` for
/// repair, `hso.permissionDecision === "ask"` for ask).
fn opencode_belt_shape_marker(shape: &str) -> &'static str {
    if shape == DENY_SHAPE {
        "err?.status === 2"
    } else if shape == REPAIR_SHAPE {
        "hso.updatedInput"
    } else if shape == ASK_SHAPE {
        "hso.permissionDecision === \"ask\""
    } else {
        panic!(
            "opencode_belt_shape_marker: no marker wired for shape \"{shape}\" — add one before \
             trusting this cross-check"
        );
    }
}

#[ignore = "opencode support parked: decision 8c2fe638, resume with PBI p-f892c9f4"]
#[test]
fn three_belt_parity_every_blocking_rule_hits_helper_claude_codex_and_opencode() {
    let catalog = derive_catalog();
    let blocking: Vec<&CatalogRow> = catalog.values().filter(|r| r.blocking).collect();
    assert!(
        blocking.len() >= 2,
        "derived catalog found only {} BLOCKING rule(s) — expected at least write-guard and \
         model-guard; the derivation likely broke: {:?}",
        blocking.len(),
        catalog.keys().collect::<Vec<_>>()
    );

    let opencode_pairs = opencode_tool_hook_pairs();
    let opencode_hooks: BTreeSet<&str> = opencode_pairs.iter().map(|(_, h)| h.as_str()).collect();

    // The FOURTH belt (pi-support pis-3), derived from its own source exactly
    // like the third one above.
    let pi_pairs = pi_tool_hook_pairs();
    let pi_direct = pi_direct_blocking_hooks();
    let pi_hooks: BTreeSet<&str> =
        pi_pairs.iter().map(|(_, h)| h.as_str()).chain(pi_direct.iter().map(String::as_str)).collect();

    for (hook, why) in CLAUDE_AND_PI_ONLY {
        assert!(
            catalog.get(*hook).is_some_and(|r| r.blocking && !r.claude_pretooluse_matchers.is_empty()),
            "\"{hook}\" is exempt from the Codex and OpenCode belts ({why}) but is no longer a BLOCKING \
             Claude rule in the derived catalog, so the exemption is vacuous; remove it"
        );
    }

    for (hook, why) in CLAUDE_AND_CODEX_ONLY {
        assert!(
            catalog.get(*hook).is_some_and(|r| {
                r.blocking && !r.claude_pretooluse_matchers.is_empty() && !r.codex_pretooluse_matchers.is_empty()
            }),
            "\"{hook}\" is exempt from the OpenCode and Pi belts ({why}) but is no longer a BLOCKING \
             rule wired on both the Claude and Codex belts in the derived catalog, so the exemption is \
             vacuous; remove it"
        );
    }

    let mut gaps: Vec<String> = Vec::new();

    for row in &blocking {
        let hook = row.hook.as_str();
        let claude_tool = row
            .claude_pretooluse_matchers
            .first()
            .unwrap_or_else(|| panic!("BLOCKING rule \"{hook}\" has no claude PreToolUse matcher to derive a tool name from"));

        // The row set widens from RULES to (rule, verdict SHAPE) pairs here
        // — see the doc comment above `emittable_shapes`. A whole shape
        // (not just a whole rule) can now go missing on one belt and fail
        // this suite by name.
        for shape in emittable_shapes(hook) {
            // HELPER level: `bee hook <hook>` itself emits this shape for
            // its known-triggering payload.
            {
                let fx = helper_fixture();
                if let Some(gap) = helper_shape_gap(hook, shape, claude_tool, &fx.root) {
                    gaps.push(gap);
                }
            }

            // CLAUDE belt: the rule is wired under PreToolUse in claude's
            // file-shipped projection (already true by construction of
            // `blocking`, but checked per-projection here since `blocking`
            // is a union) AND this rule's own embedded fixture suite proves
            // a Claude-shaped tool_name literal reaches this shape.
            if row.claude_pretooluse_matchers.is_empty() {
                gaps.push(format!("{hook} / {shape} / claude belt: not wired under PreToolUse in claude-hooks.json"));
            } else if !claude_belt_shape_fixture_exists(hook, shape, &row.claude_pretooluse_matchers) {
                gaps.push(format!(
                    "{hook} / {shape} / claude belt: no fixture proves a Claude-shaped tool_name \
                     literal (one of {:?}) reaches this shape",
                    row.claude_pretooluse_matchers
                ));
            }

            // CODEX belt: the rule is wired under PreToolUse in codex's
            // file-shipped projection. Codex has no separate translation
            // layer to fixture-test beyond that wiring, for ANY shape —
            // its PreToolUse command execs `bee hook <rule>` directly, byte
            // for byte the same call the HELPER check above already
            // exercised for this exact shape.
            if let Some(why) = claude_and_pi_only(hook) {
                if !row.codex_pretooluse_matchers.is_empty() {
                    gaps.push(format!(
                        "{hook} / {shape} / codex belt: wired under PreToolUse in \
                         packages/bee/hooks/hooks.json, but {why}"
                    ));
                }
            } else if row.codex_pretooluse_matchers.is_empty() {
                gaps.push(format!(
                    "{hook} / {shape} / codex belt: not wired under PreToolUse in \
                     packages/bee/hooks/hooks.json"
                ));
            }

            // OPENCODE belt: bee-guard.ts's mapToolCall actually routes some
            // real tool to this hook (as before) AND runBlockingHook's own
            // source still implements this shape — the live
            // deny/repair/ask/unparseable PROOF lives in
            // `every_blocking_mapped_row_denies_allows_crashes_and_reports_a_missing_binary`;
            // this is the routing+implementation cross-check that keeps
            // that proof from silently going vacuous if the shape's own
            // handling were ever deleted from the plugin.
            if let Some(why) = claude_and_pi_only(hook).or_else(|| claude_and_codex_only(hook)) {
                if opencode_hooks.contains(hook) {
                    gaps.push(format!("{hook} / {shape} / opencode belt: bee-guard.ts routes a tool to this hook, but {why}"));
                }
            } else if !opencode_hooks.contains(hook) {
                gaps.push(format!(
                    "{hook} / {shape} / opencode belt: bee-guard.ts's mapToolCall routes no tool \
                     to this hook (derived pairs: {opencode_pairs:?})"
                ));
            } else if !PLUGIN_SOURCE.contains(opencode_belt_shape_marker(shape)) {
                gaps.push(format!(
                    "{hook} / {shape} / opencode belt: bee-guard.ts's runBlockingHook no longer \
                     implements this shape (marker {:?} not found)",
                    opencode_belt_shape_marker(shape)
                ));
            }

            // PI belt: the same routing+implementation cross-check against
            // `.pi/extensions/bee-guard.ts`, whose live deny/allow/crash/
            // absent/ask/unparseable/passivity PROOF is
            // `tests/pi_plugin_contracts.rs`. One difference from the three
            // belts above: a rule this belt routes NOTHING to is allowed —
            // but ONLY as a NAMED EXCLUSION written on that rule's own line in
            // the belt source, never as a silent absence. `model-guard` is
            // today's instance (Pi has no Agent/Task surface at all, store
            // decision 7f9c8518, so a model-guard row would be a vacuous
            // name-match that can never fire), and nothing here NAMES it: the
            // next unrouted rule is judged by the same derived predicate.
            if let Some(why) = claude_and_codex_only(hook) {
                if pi_hooks.contains(hook) {
                    gaps.push(format!(
                        "{hook} / {shape} / pi belt: .pi/extensions/bee-guard.ts routes a tool to this hook, but {why}"
                    ));
                }
            } else if !pi_hooks.contains(hook) {
                if !pi_belt_names_the_exclusion(hook) {
                    gaps.push(format!(
                        "{hook} / {shape} / pi belt: .pi/extensions/bee-guard.ts's mapToolCall routes \
                         no tool to this hook AND does not name it as a NAMED EXCLUSION on its own \
                         line (derived pairs: {pi_pairs:?})"
                    ));
                }
            } else if !pi_plugin_source().contains(pi_belt_shape_marker(shape)) {
                gaps.push(format!(
                    "{hook} / {shape} / pi belt: .pi/extensions/bee-guard.ts's runBlockingHook no \
                     longer implements this shape (marker {:?} not found)",
                    pi_belt_shape_marker(shape)
                ));
            }
        }
    }

    // The Pi belt's ONE named exclusion, asserted BY NAME rather than left to
    // the derived loop above (advisor condition 4 / reviewer P1-6). Two halves,
    // both load-bearing:
    //   - model-guard really IS a BLOCKING rule in the derived catalog, so the
    //     exclusion is about a live rule and not about a name that stopped
    //     existing; and
    //   - as long as this belt routes nothing to it, the belt source must SAY
    //     SO by name. Deleting that comment while leaving Pi's guard surface
    //     unwired is exactly the silent hole this assertion refuses.
    assert!(
        catalog.get("model-guard").is_some_and(|r| r.blocking),
        "model-guard is no longer a BLOCKING rule in the derived catalog — the Pi belt's named \
         exclusion for it would now be vacuous; re-derive the exclusion before trusting it"
    );
    if !pi_hooks.contains("model-guard") {
        assert!(
            pi_belt_names_the_exclusion("model-guard"),
            "pi belt: model-guard is wired to no Pi tool, so `.pi/extensions/bee-guard.ts` must name \
             it as a NAMED EXCLUSION on its own line, stating why (Pi has no Agent/Task/subagent \
             surface — store decision 7f9c8518). A missing rule with no written reason is \
             indistinguishable from a rule someone forgot."
        );
    }

    // UNPARSEABLE_SHAPE: see the doc comment above `emittable_shapes` — not
    // producer-derived (bee's own `jsjson::stringify` never emits invalid
    // JSON), so it is not part of any rule's `emittable_shapes` row set and
    // is checked once, globally, rather than per rule.
    eprintln!(
        "verdict-shape parity: an unparseable exit-0 verdict is a NAMED EXCLUSION for the helper, \
         claude, and codex belts — bee's own `jsjson::stringify` never emits invalid JSON, so \
         there is nothing to parse at the point of emission, and the claude/codex belts' stdout is \
         parsed by their closed-source host applications, outside this repo. Asserted only where a \
         belt in this repo actually parses bee's own stdout: the opencode belt \
         (bee-guard.ts's runBlockingHook, live-proven by \
         every_blocking_mapped_row_denies_allows_crashes_and_reports_a_missing_binary's \
         StubBehavior::UnparseableVerdict scenario) and the pi belt \
         (.pi/extensions/bee-guard.ts's runBlockingHook, live-proven by \
         pi_plugin_contracts.rs's own UnparseableVerdict scenario)."
    );
    if !PLUGIN_SOURCE.contains("could not parse") {
        gaps.push(
            "unparseable exit-0 verdict / opencode belt: bee-guard.ts's runBlockingHook no longer \
             throws a \"could not parse\" Error on invalid exit-0 verdict JSON"
                .to_string(),
        );
    }
    if !pi_plugin_source().contains("could not parse") {
        gaps.push(
            "unparseable exit-0 verdict / pi belt: .pi/extensions/bee-guard.ts's runBlockingHook no \
             longer blocks with a \"could not parse\" reason on invalid exit-0 verdict JSON"
                .to_string(),
        );
    }

    assert!(
        gaps.is_empty(),
        "verdict-shape parity gap(s), naming the rule, the shape, and the belt that missed it:\n{}",
        gaps.join("\n")
    );
}

/// True iff `name` and one of `markers` co-occur on the SAME LINE of
/// `discovery.md` — never merely "both appear somewhere in the document".
///
/// F5: the previous version of this check ANDed a per-rule `contains(rule)`
/// with a DOCUMENT-GLOBAL `contains("NAMED EXCLUSION") ||
/// contains("Deferred")` — but both marker literals are always present
/// SOMEWHERE in this file (on `codex-subagent-audit`'s and `chain-nudge`'s
/// own rows), so ANY rule name mentioned anywhere in the document passed,
/// whether or not that specific mention was actually tagged as a gap. Every
/// gap this file documents today is already written with its name and its
/// marker on the SAME line (each is one markdown table row, e.g.
/// `| codex-subagent-audit | n/a | NAMED EXCLUSION — ... |`), so scoping to
/// one line is a real narrowing, not a cosmetic one — see
/// docs/knowledge/patterns/20260722-a-coverage-gate-derives-ground-truth-it-
/// never-compares-two-hand-lists.md.
fn discovery_doc_names_as_a_gap(name: &str, markers: &[&str]) -> bool {
    DISCOVERY_DOC.lines().any(|line| line.contains(name) && markers.iter().any(|m| line.contains(m)))
}

/// The parity test above only requires BLOCKING rules to hit all three
/// belts. ADVISORY rules the OpenCode plugin and Pi extension do not wire
/// (`codex-subagent-audit`, `chain-nudge`) are allowed to be missing — but
/// ONLY if that gap is already a NAMED, documented exclusion, never a
/// silent one. This is the coverage-gate half of the contract: any future
/// ADVISORY hook the catalog gains that a belt does not wire, and that
/// is not named as a gap (on that rule's own line — F5), fails here
/// rather than shipping silently.
#[ignore = "opencode support parked: decision 8c2fe638, resume with PBI p-f892c9f4"]
#[test]
fn advisory_gaps_the_plugin_does_not_wire_are_named_not_silent() {
    let catalog = derive_catalog();
    let advisory_rules: Vec<&str> = catalog.values().filter(|r| !r.blocking).map(|r| r.hook.as_str()).collect();
    assert!(
        advisory_rules.len() >= 2,
        "derived catalog found too few ADVISORY rules to be a meaningful check: {advisory_rules:?}"
    );

    let opencode_wired = opencode_advisory_hooks();
    let pi_wired = pi_advisory_hooks();
    let mut unnamed_gaps: Vec<String> = Vec::new();
    for rule in advisory_rules {
        if !opencode_wired.contains(rule) {
            // Not wired — must be named in discovery.md ON ITS OWN LINE (F5),
            // not silently dropped and not merely co-mentioned with an unrelated
            // gap's marker elsewhere in the document.
            if !discovery_doc_names_as_a_gap(rule, &["NAMED EXCLUSION", "Deferred"]) {
                unnamed_gaps.push(format!(
                    "{rule} / opencode belt: not wired by bee-guard.ts's runAdvisoryHook AND not documented on its own \
                     line as a named gap in docs/history/opencode-support/discovery.md"
                ));
            }
        }

        if !pi_wired.contains(rule) {
            // Not wired — must be named in .pi/extensions/bee-guard.ts ON ITS OWN LINE,
            // not silently dropped.
            if !pi_belt_names_the_exclusion(rule) {
                unnamed_gaps.push(format!(
                    "{rule} / pi belt: not wired by .pi/extensions/bee-guard.ts's runAdvisoryHook AND not documented \
                     on its own line as a NAMED EXCLUSION"
                ));
            }
        }
    }

    assert!(
        unnamed_gaps.is_empty(),
        "silent ADVISORY coverage gap(s) — every hook an enforcement belt does not wire must be a \
         NAMED exclusion:\n{}",
        unnamed_gaps.join("\n")
    );
}

// ═════════════════════════════════════════════════════════════════════════
// PART 3 — F4: the tool-registry coverage gate. `pairs.len() >= 9` (part 1
// above) and "at least one tool routes to this hook" (part 2 above) both
// only check mapToolCall's OWN claims about itself — a hand-authored floor
// compared against the hand-authored switch statement it is meant to police
// proves internal consistency, never coverage (docs/knowledge/patterns/
// 20260722-a-coverage-gate-derives-ground-truth-it-never-compares-two-hand-
// lists.md). oc-3 closed exactly this gap for `apply_patch`, which the
// installed binary registered under its own write-permission group while
// mapToolCall's `default: return null` arm let it through as a TypeScript-
// side allow. This section derives the REGISTERED tool inventory from the
// installed opencode binary itself, so that defect class cannot recur
// silently for the NEXT unmapped write- or read-capable tool.
// ═════════════════════════════════════════════════════════════════════════

fn resolve_opencode_binary() -> Result<PathBuf, String> {
    resolve_opencode_binary_on(&std::env::var_os("PATH").unwrap_or_default())
}

fn resolve_opencode_binary_on(path_var: &std::ffi::OsStr) -> Result<PathBuf, String> {
    let mut seen = BTreeSet::new();
    let mut unresolved: Option<PathBuf> = None;
    for dir in std::env::split_paths(path_var) {
        let candidate = dir.join("opencode");
        if !is_executable_file(&candidate) {
            continue;
        }
        let Ok(canonical) = std::fs::canonicalize(&candidate) else { continue };
        if !seen.insert(canonical.clone()) {
            continue;
        }
        if let Some(found) = settle_candidate(&canonical, 0, path_var) {
            return path_ok(found);
        }
        unresolved.get_or_insert(canonical);
    }
    let Some(path) = unresolved else {
        return Err("`opencode` not found on PATH".to_string());
    };
    Err(format!(
        "the PATH entry {} is a WRAPPER SCRIPT, not the bundled executable this derivation greps, \
         and no version-manager resolver ({}) could name the real binary — install opencode-ai so \
         `command -v opencode` lands on the payload, or make the owning manager resolvable on PATH",
        path.display(),
        VERSION_MANAGER_RESOLVERS.join(", ")
    ))
}

const EXEC_FOLLOW_LIMIT: usize = 4;

fn is_executable_file(path: &Path) -> bool {
    let Ok(meta) = std::fs::metadata(path) else { return false };
    if !meta.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

fn settle_candidate(canonical: &Path, depth: usize, path_var: &std::ffi::OsStr) -> Option<PathBuf> {
    let name = canonical.file_name().and_then(|n| n.to_str()).unwrap_or("");
    if VERSION_MANAGER_RESOLVERS.contains(&name) {
        return ask_resolver(name, path_var).filter(|c| !is_wrapper_script(c));
    }
    if !is_wrapper_script(canonical) {
        return Some(canonical.to_path_buf());
    }
    if depth < EXEC_FOLLOW_LIMIT {
        let target = std::fs::read(canonical)
            .ok()
            .and_then(|bytes| plain_exec_target(&bytes))
            .and_then(|t| std::fs::canonicalize(t).ok());
        if let Some(target) = target {
            return settle_candidate(&target, depth + 1, path_var);
        }
    }
    VERSION_MANAGER_RESOLVERS
        .iter()
        .filter_map(|manager| ask_resolver(manager, path_var))
        .find(|candidate| !is_wrapper_script(candidate))
}

fn plain_exec_target(bytes: &[u8]) -> Option<PathBuf> {
    let text = std::str::from_utf8(bytes).ok()?;
    let mut lines = text.lines();
    if !lines.next()?.starts_with("#!") {
        return None;
    }
    let mut target: Option<PathBuf> = None;
    for line in lines.map(str::trim).filter(|l| !l.is_empty()) {
        if let Some(rest) = line.strip_prefix("exec ") {
            let path = rest.trim().strip_suffix("\"$@\"")?.trim_end();
            let unsafe_char = |c: char| c == '$' || c == '`' || c == '"' || c == '\'' || c.is_whitespace();
            if target.is_some() || path.is_empty() || path.contains(unsafe_char) {
                return None;
            }
            let path = PathBuf::from(path);
            if !path.is_absolute() {
                return None;
            }
            target = Some(path);
        } else if let Some(rest) = line.strip_prefix("export ") {
            let (name, _) = rest.trim().split_once('=')?;
            if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                return None;
            }
        } else if line != "set" && !line.starts_with("set ") {
            return None;
        }
    }
    target
}

/// Managers that install a shebang shim on PATH and answer `<manager> which
/// <tool>` with the executable it execs. Ordered, first usable answer wins;
/// an absent manager is skipped, never an error.
const VERSION_MANAGER_RESOLVERS: &[&str] = &["mise", "asdf", "volta"];

fn ask_resolver(manager: &str, path_var: &std::ffi::OsStr) -> Option<PathBuf> {
    let out = Command::new(manager).env("PATH", path_var).arg("which").arg("opencode").output().ok()?;
    if !out.status.success() {
        return None;
    }
    let raw = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if raw.is_empty() {
        return None;
    }
    std::fs::canonicalize(&raw).ok()
}

/// A wrapper is a text script standing in for the executable — a shebang
/// script (mise/asdf/volta shims, npm bin stubs) or a Windows `.cmd` batch
/// stub. Either way its bytes carry no bundled payload, so a derivation that
/// greps them reports zero tools and calls it a shape change. Named here
/// rather than papered over: the resolver above walks past it or says why it
/// could not.
fn is_wrapper_script(path: &Path) -> bool {
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("cmd") || e.eq_ignore_ascii_case("bat")) {
        return true;
    }
    let Ok(bytes) = std::fs::read(path) else { return false };
    bytes.starts_with(b"#!")
}

fn path_ok(path: PathBuf) -> Result<PathBuf, String> {
    Ok(path)
}

/// The resolver's own contract, pinned without needing an opencode install:
/// a shebang script and a `.cmd` stub are wrappers; an ELF payload is not.
#[ignore = "opencode support parked: decision 8c2fe638, resume with PBI p-f892c9f4"]
#[test]
fn a_wrapper_script_is_never_mistaken_for_the_bundled_payload() {
    let tmp = tempfile::tempdir().expect("tempdir");

    let shim = tmp.path().join("opencode");
    std::fs::write(&shim, b"#!/bin/bash\nexec mise x opencode -- opencode \"$@\"\n").expect("write shim");
    assert!(is_wrapper_script(&shim), "a shebang shim must read as a wrapper");

    let cmd = tmp.path().join("opencode.cmd");
    std::fs::write(&cmd, b"@echo off\r\n").expect("write cmd");
    assert!(is_wrapper_script(&cmd), "a .cmd stub must read as a wrapper");

    let elf = tmp.path().join("opencode-real");
    std::fs::write(&elf, b"\x7fELF\x02\x01\x01\x00payload").expect("write elf");
    assert!(!is_wrapper_script(&elf), "an ELF payload must NOT read as a wrapper");

    let missing = tmp.path().join("absent");
    assert!(!is_wrapper_script(&missing), "an unreadable path is not a wrapper claim");
}

#[ignore = "opencode support parked: decision 8c2fe638, resume with PBI p-f892c9f4"]
#[test]
fn plain_exec_target_follows_only_a_single_absolute_exec() {
    let wrapper = b"#!/bin/sh\nexport OPENCODE_DISABLE_AUTOUPDATE=1\nexec /usr/lib/opencode/opencode \"$@\"\n";
    assert_eq!(plain_exec_target(wrapper), Some(PathBuf::from("/usr/lib/opencode/opencode")));
    assert_eq!(
        plain_exec_target(b"#!/bin/sh\nset -e\n\nexec /opt/oc/bin/opencode \"$@\"\n"),
        Some(PathBuf::from("/opt/oc/bin/opencode"))
    );
    let refused: &[&[u8]] = &[
        b"#!/bin/sh\nexec lib/opencode \"$@\"\n",
        b"#!/bin/sh\nexec ./opencode \"$@\"\n",
        b"#!/bin/sh\nexec $OPENCODE_HOME/opencode \"$@\"\n",
        b"#!/bin/sh\nexec \"${OC}\" \"$@\"\n",
        b"#!/bin/sh\necho starting\nexec /usr/lib/opencode/opencode \"$@\"\n",
        b"#!/bin/sh\nexec /usr/lib/opencode/opencode \"$@\"\nexec /usr/lib/other \"$@\"\n",
        b"#!/bin/sh\nexec /usr/lib/opencode/opencode\n",
        b"#!/bin/sh\nexport OPENCODE_DISABLE_AUTOUPDATE=1\n",
        b"exec /usr/lib/opencode/opencode \"$@\"\n",
    ];
    for script in refused {
        assert_eq!(plain_exec_target(script), None, "{}", String::from_utf8_lossy(script));
    }
}

#[cfg(unix)]
fn write_executable(path: &Path, bytes: &[u8]) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::write(path, bytes).expect("write executable");
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).expect("chmod executable");
}

#[cfg(unix)]
struct FakePath {
    _tmp: tempfile::TempDir,
    payload: PathBuf,
    manager_dir: PathBuf,
    shim_dir: PathBuf,
    wrapper_dir: PathBuf,
}

#[cfg(unix)]
fn fake_path(manager_script: &str, wrapper: impl FnOnce(&Path) -> String) -> FakePath {
    let tmp = tempfile::tempdir().expect("tempdir");
    let root = std::fs::canonicalize(tmp.path()).expect("canonical tempdir");
    let (manager_dir, shim_dir, wrapper_dir, lib_dir) =
        (root.join("mgr"), root.join("shims"), root.join("bin"), root.join("lib"));
    for d in [&manager_dir, &shim_dir, &wrapper_dir, &lib_dir] {
        std::fs::create_dir_all(d).expect("mkdir");
    }
    let payload = lib_dir.join("opencode");
    write_executable(&payload, b"\x7fELF\x02\x01\x01\x00payload");
    let manager = manager_dir.join("mise");
    write_executable(&manager, manager_script.replace("{payload}", &payload.to_string_lossy()).as_bytes());
    std::os::unix::fs::symlink(&manager, shim_dir.join("opencode")).expect("symlink shim");
    write_executable(&wrapper_dir.join("opencode"), wrapper(&payload).as_bytes());
    FakePath { _tmp: tmp, payload, manager_dir, shim_dir, wrapper_dir }
}

#[cfg(unix)]
impl FakePath {
    fn path_var(&self) -> std::ffi::OsString {
        std::env::join_paths([&self.shim_dir, &self.wrapper_dir, &self.manager_dir]).expect("join PATH")
    }
}

#[cfg(unix)]
#[ignore = "opencode support parked: decision 8c2fe638, resume with PBI p-f892c9f4"]
#[test]
fn the_path_walk_falls_through_a_silent_manager_shim_to_an_exec_wrappers_payload() {
    let exec_wrapper = |payload: &Path| {
        format!("#!/bin/sh\nexport OPENCODE_DISABLE_AUTOUPDATE=1\nexec {} \"$@\"\n", payload.display())
    };

    let fx = fake_path("#!/bin/sh\nexit 1\n", exec_wrapper);
    assert_eq!(resolve_opencode_binary_on(&fx.path_var()), Ok(fx.payload.clone()));

    let fx = fake_path("#!/bin/sh\necho {payload}\n", |_| "#!/bin/sh\necho no\nexec /nowhere \"$@\"\n".to_string());
    assert_eq!(resolve_opencode_binary_on(&fx.path_var()), Ok(fx.payload.clone()));

    let fx = fake_path("#!/bin/sh\nexit 1\n", |p| format!("#!/bin/sh\ncd /tmp\nexec {} \"$@\"\n", p.display()));
    let err = resolve_opencode_binary_on(&fx.path_var()).expect_err("a two-command wrapper is not followed");
    assert!(err.contains("WRAPPER SCRIPT"), "{err}");
}

/// Reads the resolved opencode binary's own bytes as text. The installed
/// binary is a compiled, per-platform executable with no plain JS source to
/// read directly (oc-1's Blockers section) — but it is a Bun-bundled
/// standalone executable, so its own minified JS payload (tool
/// registrations included) is still present as plain, greppable ASCII text
/// INSIDE it, exactly the fact oc-3's "Static binary read" already
/// established and relied on for `apply_patch`. Lossy UTF-8 is fine: every
/// literal this derivation searches for is plain ASCII.
fn opencode_binary_text() -> Result<String, String> {
    let path = resolve_opencode_binary()?;
    let bytes = std::fs::read(&path).map_err(|e| format!("could not read {}: {e}", path.display()))?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// The 14-element tool-id `Set` OpenCode's own icon-lookup helper builds
/// (`var Ea=new Set([...]);function Ia(U){return Ea.has(U)?U:"generic"}` in
/// `opencode-ai@1.18.16`, the version `.github/workflows/ci.yml` pins) — a
/// VALUES-based literal, so it survives the surrounding minified variable
/// name (`Ea`) changing on a rebuild. That is not hypothetical: the very
/// same rebuild drift hit `ADDITIONAL_TOOL_ANCHORS` below between 1.18.16
/// and 1.18.21, and this literal rode through it untouched — the case FOR
/// anchoring on values. This is the primary derivation anchor: every element
/// is a real, binary-confirmed OpenCode tool id.
const TOOL_SET_LITERAL: &str =
    "[\"bash\",\"glob\",\"read\",\"grep\",\"webfetch\",\"websearch\",\"write\",\"edit\",\"task\",\"apply_patch\",\"todowrite\",\"question\",\"skill\",\"execute\"]";

/// Three further registered tool ids the `Set` above omits, each confirmed
/// by ITS OWN independent literal anchor from that tool's registration body
/// in the same binary (`"<id>",s.gen(function*(){...` / `"<id>",s.
/// succeed(...`) — plus, for the ones `mapToolCall` does not already map,
/// whether that same body reveals a caller-supplied `filePath` parameter
/// (the exact shape `lsp` — this cell's finding — and `apply_patch` before
/// oc-3 closed it, both carry).
///
/// ANCHOR RULE, learned the hard way: anchor on the tool id and the real
/// registration VALUES that follow it, never on a minifier-chosen
/// identifier. These three anchors used to start with the registration
/// helper's minified name, `V(` — which is not stable across opencode
/// builds. It is `V` in the `opencode-ai@1.18.16` that
/// `.github/workflows/ci.yml` pins and `j` in 1.18.21; one character
/// changed, everything after it byte-identical. CI stayed green on the old
/// anchors while any developer on a newer build got a hard failure that
/// says nothing about opencode's actual tool registry. The shortened
/// anchors match BOTH versions and are each still unique (one hit apiece,
/// measured in the installed 1.18.21 bundle).
///
/// `s.succeed` and `s.gen` are themselves minified identifiers, kept
/// DELIBERATELY: `"plan_exit"` and `"lsp"` alone are far too weak to anchor
/// on — those strings appear all over the bundle. So this is a named trade,
/// not an oversight: enough minified text to stay unique, never the leading
/// identifier that the minifier renumbers. If a future rebuild renames `s`
/// too, this same assert fires and the fix is the same one line of
/// reasoning, diagnosed in seconds instead of re-derived from scratch.
///
/// `id` and `anchor` are independent binary evidence; `filepath_evidence`
/// records whether a scan of the text FOLLOWING `anchor` (bounded, since
/// tool bodies sit back-to-back in the bundle) found `filePath` — `Some(true
/// /false)` when the anchor was found, `None` when it was not (treated as
/// "unknown", never silently exempted).
struct AdditionalToolAnchor {
    id: &'static str,
    anchor: &'static str,
}

const ADDITIONAL_TOOL_ANCHORS: &[AdditionalToolAnchor] = &[
    AdditionalToolAnchor { id: "invalid", anchor: "\"invalid\",s.succeed({description:\"Do not use\"" },
    AdditionalToolAnchor { id: "plan_exit", anchor: "\"plan_exit\",s.gen" },
    AdditionalToolAnchor { id: "lsp", anchor: "\"lsp\",s.gen" },
];

/// For the tool ids inside `TOOL_SET_LITERAL` that `mapToolCall` does not
/// map, the anchor this derivation locates that id's OWN registration body
/// through (each tool uses its own real `permission:"<id>"` Effect
/// `.ask()` call as a stable, values-based anchor — confirmed present for
/// every one of these five in the installed binary).
const UNMAPPED_SET_TOOL_ANCHORS: &[(&str, &str)] = &[
    ("webfetch", "permission:\"webfetch\""),
    ("websearch", "permission:\"websearch\""),
    ("todowrite", "permission:\"todowrite\""),
    ("skill", "permission:\"skill\""),
    ("execute", "Script body executed by the confined interpreter"),
];

const TOOL_SET_LITERAL_2X: &str =
    "[\"shell\",\"glob\",\"read\",\"grep\",\"webfetch\",\"websearch\",\"write\",\"edit\",\"subagent\",\"execute\",\"patch\",\"todowrite\",\"question\",\"skill\"]";

const ADDITIONAL_TOOL_ANCHORS_2X: &[AdditionalToolAnchor] = &[
    AdditionalToolAnchor { id: "artifact_create", anchor: "name:\"artifact_create\"" },
    AdditionalToolAnchor { id: "artifact_update", anchor: "name:\"artifact_update\"" },
    AdditionalToolAnchor { id: "schedule_create", anchor: "name:\"schedule_create\"" },
];

struct RegistryShape {
    version: &'static str,
    marker: Option<&'static str>,
    set_literal: &'static str,
    classifies_filepath: bool,
    unmapped_set_anchors: &'static [(&'static str, &'static str)],
    additional: &'static [AdditionalToolAnchor],
}

const MARKER_2_5: &str = "description:\"Create an automation that runs a prompt";

const ADDITIONAL_TOOL_ANCHORS_2_5: &[AdditionalToolAnchor] = &[
    AdditionalToolAnchor { id: "opencode_artifact_create", anchor: "name:\"artifact_create\"" },
    AdditionalToolAnchor { id: "opencode_artifact_update", anchor: "name:\"artifact_update\"" },
    AdditionalToolAnchor { id: "opencode_artifact_delete", anchor: "name:\"artifact_delete\"" },
    AdditionalToolAnchor { id: "opencode_worktree_create", anchor: "name:\"worktree_create\"" },
    AdditionalToolAnchor { id: "opencode_worktree_remove", anchor: "name:\"worktree_remove\"" },
    AdditionalToolAnchor { id: "automation_create", anchor: "name:\"create\",description:\"Create an automation" },
    AdditionalToolAnchor { id: "machine_copy", anchor: "name:\"copy\",description:\"Copy one file between two machines" },
    AdditionalToolAnchor { id: "machine_move", anchor: "name:\"move\",description:\"Move one file between two machines" },
    AdditionalToolAnchor { id: "cd", anchor: "name:\"cd\",description:[\"Change this session" },
    AdditionalToolAnchor { id: "browser_files_upload", anchor: "yt(\"files.upload\"" },
    AdditionalToolAnchor { id: "browser_files_drop", anchor: "yt(\"files.drop\"" },
    AdditionalToolAnchor { id: "browser_files_get", anchor: "yt(\"files.get\"" },
    AdditionalToolAnchor { id: "write_terminal", anchor: "name:\"write_terminal\"" },
];

const REGISTRY_SHAPES: &[RegistryShape] = &[
    RegistryShape {
        version: "@opencode/cli 2.5.x",
        marker: Some(MARKER_2_5),
        set_literal: TOOL_SET_LITERAL_2X,
        classifies_filepath: false,
        unmapped_set_anchors: &[],
        additional: ADDITIONAL_TOOL_ANCHORS_2_5,
    },
    RegistryShape {
        version: "opencode-ai 1.18.x",
        marker: None,
        set_literal: TOOL_SET_LITERAL,
        classifies_filepath: true,
        unmapped_set_anchors: UNMAPPED_SET_TOOL_ANCHORS,
        additional: ADDITIONAL_TOOL_ANCHORS,
    },
    RegistryShape {
        version: "@opencode/cli 2.x",
        marker: None,
        set_literal: TOOL_SET_LITERAL_2X,
        classifies_filepath: false,
        unmapped_set_anchors: &[],
        additional: ADDITIONAL_TOOL_ANCHORS_2X,
    },
];

/// How far past an anchor this derivation looks for a `filePath` parameter
/// before giving up — wide enough to cover every tool body actually
/// observed in the installed binary (the longest, `lsp`'s, needed under 200
/// chars), narrow enough that it cannot walk into the NEXT tool's body and
/// misattribute its `filePath`.
const FILEPATH_SCAN_WINDOW: usize = 500;

/// True iff `anchor` is found in `text`, AND `filePath` appears within
/// `FILEPATH_SCAN_WINDOW` bytes after it. `None` when the anchor itself was
/// not found (an unlocatable body is "unknown", not "safe" — see the
/// exemption reasoning below).
fn anchor_body_contains_filepath(text: &str, anchor: &str) -> Option<bool> {
    let idx = text.find(anchor)?;
    let window_end = (idx + anchor.len() + FILEPATH_SCAN_WINDOW).min(text.len());
    Some(text[idx..window_end].contains("filePath"))
}

/// The tool-registry ground truth: every OpenCode tool id this cell could
/// mechanically confirm the installed binary registers, mapped to whether
/// this derivation found evidence it is write- or read-capable (reads/
/// writes an arbitrary caller-supplied file path) — `true`/`false` when
/// classified, `None` when the binary text gave no evidence either way
/// (treated as REQUIRING coverage below, never silently exempted — absence
/// of evidence is not evidence of safety).
///
/// `list` — the S3 judge's OTHER named finding alongside `lsp` — has NO
/// located static anchor in this binary: the judge's own evidence for it
/// was almost certainly a live `tool.definition` probe (oc-1/oc-3's OTHER,
/// non-static evidence source, exactly like oc-3's live-probe half), which
/// a `cargo test` cannot reproduce deterministically offline (no model
/// access, no network). It is recorded as a manually-confirmed gap in
/// discovery.md instead of a derived one here — named, never silently
/// assumed covered by this derivation's silence on it.
fn derive_opencode_tool_registry(text: &str) -> Result<BTreeMap<String, Option<bool>>, String> {
    let Some(shape) = REGISTRY_SHAPES.iter().find(|s| text.contains(s.set_literal) && s.marker.is_none_or(|m| text.contains(m))) else {
        let known: Vec<String> = REGISTRY_SHAPES.iter().map(|s| format!("{}: {}", s.version, s.set_literal)).collect();
        return Err(format!(
            "none of the known opencode tool-id Set literals was found ({}) — has the installed \
             opencode version changed shape? this derivation needs updating rather than silently \
             reporting zero tools",
            known.join("; ")
        ));
    };
    let classify = |anchor: &str| {
        if shape.classifies_filepath {
            anchor_body_contains_filepath(text, anchor)
        } else {
            None
        }
    };
    let mut registry: BTreeMap<String, Option<bool>> = BTreeMap::new();
    for id in shape.set_literal.trim_start_matches('[').trim_end_matches(']').split(',') {
        registry.insert(id.trim_matches('"').to_string(), None);
    }
    for (id, anchor) in shape.unmapped_set_anchors {
        registry.insert((*id).to_string(), classify(anchor));
    }
    for extra in shape.additional {
        let found = text.contains(extra.anchor);
        assert!(
            found,
            "opencode binary ({}): additional tool anchor for \"{}\" not found — {}",
            shape.version, extra.id, extra.anchor
        );
        registry.insert(extra.id.to_string(), classify(extra.anchor));
    }
    assert!(
        registry.len() >= 15,
        "derived opencode tool registry found only {} id(s) — expected at least 15 (14 from the \
         Set literal plus at least one additional anchor); the derivation likely broke: {:?}",
        registry.len(),
        registry.keys().collect::<Vec<_>>()
    );
    Ok(registry)
}

#[ignore = "opencode support parked: decision 8c2fe638, resume with PBI p-f892c9f4"]
#[test]
fn the_registry_derivation_reads_both_the_1_18_and_the_2_x_set_literal() {
    let pad = " ".repeat(FILEPATH_SCAN_WINDOW + 1);
    let mut v1 = vec!["\"lsp\",s.gen(function*(){filePath".to_string(), TOOL_SET_LITERAL.to_string()];
    v1.extend(UNMAPPED_SET_TOOL_ANCHORS.iter().map(|(_, a)| a.to_string()));
    v1.extend(ADDITIONAL_TOOL_ANCHORS.iter().map(|a| a.anchor.to_string()));
    let v1 = derive_opencode_tool_registry(&v1.join(&pad)).expect("1.18.x shape derives");
    for id in ["bash", "apply_patch", "task", "lsp", "plan_exit"] {
        assert!(v1.contains_key(id), "1.18.x registry lacks \"{id}\": {v1:?}");
    }
    assert_eq!(v1["lsp"], Some(true), "{v1:?}");
    assert_eq!(v1["webfetch"], Some(false), "{v1:?}");

    let mut v2 = vec![TOOL_SET_LITERAL_2X.to_string()];
    v2.extend(ADDITIONAL_TOOL_ANCHORS_2X.iter().map(|a| a.anchor.to_string()));
    let v2 = derive_opencode_tool_registry(&v2.join(&pad)).expect("2.x shape derives");
    for id in ["shell", "patch", "subagent", "schedule_create"] {
        assert!(v2.contains_key(id), "2.x registry lacks \"{id}\": {v2:?}");
    }
    assert!(v2.values().all(Option::is_none), "2.x ids are never classified as safe: {v2:?}");

    let mut v25 = vec![TOOL_SET_LITERAL_2X.to_string(), MARKER_2_5.to_string()];
    v25.extend(ADDITIONAL_TOOL_ANCHORS_2_5.iter().map(|a| a.anchor.to_string()));
    let v25 = derive_opencode_tool_registry(&v25.join(&pad)).expect("2.5.x shape derives");
    for id in ["shell", "automation_create", "machine_copy", "write_terminal"] {
        assert!(v25.contains_key(id), "2.5.x registry lacks \"{id}\": {v25:?}");
    }
    assert!(!v25.contains_key("schedule_create"), "{v25:?}");

    assert!(derive_opencode_tool_registry("no set literal here").is_err());
}

#[ignore = "opencode support parked: decision 8c2fe638, resume with PBI p-f892c9f4"]
#[test]
fn the_2_5_marker_selects_automation_create_and_its_absence_still_requires_schedule_create() {
    let pad = " ".repeat(FILEPATH_SCAN_WINDOW + 1);
    let anchors_2_5 = || ADDITIONAL_TOOL_ANCHORS_2_5.iter().map(|a| a.anchor.to_string());

    let mut v25 = vec![TOOL_SET_LITERAL_2X.to_string(), MARKER_2_5.to_string()];
    v25.extend(anchors_2_5());
    let v25 = derive_opencode_tool_registry(&v25.join(&pad)).expect("2.5.0 text derives without schedule_create");
    assert!(v25.contains_key("automation_create"), "{v25:?}");
    assert!(!v25.contains_key("schedule_create"), "{v25:?}");

    let mut v225 = vec![TOOL_SET_LITERAL_2X.to_string()];
    v225.extend(ADDITIONAL_TOOL_ANCHORS_2X.iter().filter(|a| a.id != "schedule_create").map(|a| a.anchor.to_string()));
    v225.extend(anchors_2_5());
    let text = v225.join(&pad);
    let panic = std::panic::catch_unwind(|| derive_opencode_tool_registry(&text)).expect_err("2.2.5 needs schedule_create");
    let message = panic.downcast_ref::<String>().cloned().unwrap_or_default();
    assert!(message.contains("\"schedule_create\" not found"), "{message}");
}

#[cfg(unix)]
#[ignore = "opencode support parked: decision 8c2fe638, resume with PBI p-f892c9f4"]
#[test]
fn an_automation_create_prompt_or_code_action_calls_no_hook() {
    node_or_skip!("an_automation_create_prompt_or_code_action_calls_no_hook");
    let harness_dir = tempfile::tempdir().expect("tempdir for the harness script");
    let harness = write_harness(harness_dir.path());
    let plugin = repo_root().join(".opencode/plugins/bee-guard.ts");
    for action in [json!({"type": "prompt", "prompt": "rm -rf /"}), json!({"type": "code", "code": "rm -rf /"})] {
        let fx = tempfile::tempdir().expect("tempdir");
        write_stub_bee(fx.path(), &StubBehavior::Deny("automation must not reach a hook".to_string()));
        let payload = json!({"tool": "automation_create", "sessionID": "sess-auto", "args": {"action": action}});
        let r = run_harness(&harness, &plugin, fx.path(), "tool.execute.before", &payload);
        assert!(!r.threw, "{action}: a non-shell action must not be denied: {:?}", r.message);
        assert!(
            !fx.path().join(".bee/bin/last_stdin.json").exists(),
            "{action}: a non-shell automation action must call no hook"
        );
    }
}

/// F4: `mapToolCall`'s own `pairs.len() >= 9` floor and the three-belt
/// parity test's "at least one tool routes to this hook" both only check
/// mapToolCall against ITSELF. This test instead derives the REGISTERED
/// tool inventory from the installed opencode binary and requires every
/// write- or read-capable one to be EITHER mapped by `mapToolCall` OR
/// documented, on its own line, as a named gap in discovery.md (F5's fixed
/// `discovery_doc_names_as_a_gap`, reused here rather than a second
/// document-global check) — the exact discipline that would have caught
/// `apply_patch` before oc-3, and now catches the next such tool by name.
#[ignore = "opencode support parked: decision 8c2fe638, resume with PBI p-f892c9f4"]
#[test]
fn every_registered_write_or_read_capable_opencode_tool_is_mapped_or_named_as_a_gap() {
    let text = match opencode_binary_text() {
        Ok(t) => t,
        Err(reason) => {
            // Windows is a NAMED platform exclusion, not a convenience skip:
            // resolution there lands on a `.cmd` shim with no bundled payload
            // to derive from (see `resolve_opencode_binary`). The registry
            // this gate derives is platform-independent, and the gate stays
            // hard-failing on every other platform — including the CI lane
            // that runs on every commit — so the question it asks is still
            // answered on every change. Teaching resolution about Windows
            // package-manager shims is filed as its own work.
            let allow = env_allows_skip() || cfg!(windows);
            eprintln!(
                "{} (env-limited: could not read the installed opencode binary: {reason}) — \
                 every_registered_write_or_read_capable_opencode_tool_is_mapped_or_named_as_a_gap",
                if allow { "SKIP" } else { "FAIL" }
            );
            if allow {
                return;
            }
            panic!(
                "a readable, installed `opencode` binary is required to derive its real tool \
                 registry ({reason}) — refusing to report this test green with zero registry \
                 coverage actually derived. Set {ALLOW_SKIP_ENV}=1 to explicitly accept a \
                 degraded, unproven run in an environment with no opencode install."
            );
        }
    };

    let registry = derive_opencode_tool_registry(&text)
        .unwrap_or_else(|reason| panic!("opencode tool-registry derivation broke: {reason}"));

    let mut mapped: BTreeSet<String> = opencode_tool_hook_pairs().into_iter().map(|(tool, _)| tool).collect();
    mapped.extend(two_x_alias_ids());

    // Tool ids this derivation positively confirmed do NOT touch an
    // arbitrary caller-supplied file path (no `filePath` found within their
    // own registration body — `anchor_body_contains_filepath` returned
    // `Some(false)`) never need bee coverage; they are excluded from the
    // gap requirement below without needing a discovery.md mention.
    let mut gaps: Vec<String> = Vec::new();
    for (id, filepath_evidence) in &registry {
        if mapped.contains(id) {
            continue; // covered live by part 1's per-row fixtures above
        }
        if *filepath_evidence == Some(false) {
            continue; // confirmed non-file-capable by this derivation itself
        }
        // Either confirmed file-capable (`Some(true)`, e.g. `lsp`) or
        // unclassifiable (`None`) — both REQUIRE coverage: either a mapping
        // (absent, or this branch would not run) or a named gap.
        if !discovery_doc_names_as_a_gap(id, &["NAMED GAP", "NAMED EXCLUSION", "Deferred"]) {
            gaps.push(format!(
                "\"{id}\": registered by the installed opencode binary, not mapped by \
                 mapToolCall, and not documented on its own line as a named gap in \
                 docs/history/opencode-support/discovery.md (filepath_evidence={filepath_evidence:?})"
            ));
        }
    }

    assert!(
        gaps.is_empty(),
        "silent write/read-capable OpenCode tool-registry gap(s) — the exact defect class \
         apply_patch was before oc-3 closed it:\n{}",
        gaps.join("\n")
    );
}

/// Every hook name the OpenCode belt asks bee for must be a hook bee actually serves.
///
/// The executable owner for decision 06fea069. Cell pnsd-6 shipped a belt calling
/// `runAdvisoryHook(directory, "stage-tools", ...)` before bee had that hook: the real
/// `bee hook stage-tools` answered `unknown hook "stage-tools"` and exited 1, the belt's
/// advisory wrapper swallowed it exactly as designed, and the whole per-stage tool gate
/// silently did nothing. The suite stayed green throughout, because it only asserted that
/// the belt SOURCE contained the call — the shape the "instruction text is an untested code
/// path" pattern warns about. Source-shape assertions cannot catch this; only running the
/// binary can, so this test runs it.
///
/// `bee hook <name>` decides an unknown name from argv alone, before it reads stdin, so this
/// stays cheap and cannot hang.
#[ignore = "opencode support parked: decision 8c2fe638, resume with PBI p-f892c9f4"]
#[test]
fn every_advisory_hook_the_opencode_belt_calls_is_a_hook_bee_serves() {
    use std::io::Write;

    let names = opencode_advisory_hooks();
    assert!(
        !names.is_empty(),
        "OpenCode belt: derived zero advisory hook names — the derivation broke, and this \
         test would then pass vacuously"
    );

    let empty_global_cfg = tempfile::tempdir().expect("tempdir");
    let mut unknown: Vec<String> = Vec::new();
    for name in &names {
        let mut child = std::process::Command::new(bee_bin())
            .args(["hook", name.as_str()])
            .env("BEEHIVE_CONFIG_DIR", empty_global_cfg.path())
            .env_remove("BEE_HERDING_WORKER")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .expect("failed to spawn bee hook");
        child
            .stdin
            .as_mut()
            .expect("bee hook stdin")
            .write_all(b"{}\n")
            .expect("failed to write bee hook stdin");
        let out = child.wait_with_output().expect("failed to wait for bee hook");
        let stderr = String::from_utf8_lossy(&out.stderr);
        if stderr.contains("unknown hook") {
            unknown.push(name.clone());
        }
    }

    assert!(
        unknown.is_empty(),
        "OpenCode belt calls hook name(s) bee does not serve: {unknown:?} — every one of \
         these reaches `bee hook <name>`, gets `unknown hook`, and is swallowed by the \
         advisory wrapper, so the behaviour they were wired for silently does nothing. \
         Add the hook to HOOK_NAMES (and a module beside the others), or stop calling it. \
         Derived names: {names:?}"
    );
}

#[cfg(unix)]
#[ignore = "opencode support parked: decision 8c2fe638, resume with PBI p-f892c9f4"]
#[test]
fn session_init_carries_the_belt_contract_and_a_mismatch_line_is_toasted() {
    node_or_skip!("session_init_carries_the_belt_contract_and_a_mismatch_line_is_toasted");
    let harness_dir = tempfile::tempdir().expect("tempdir");
    let harness = write_harness(harness_dir.path());
    let dir = tempfile::tempdir().expect("tempdir");
    let line = "bee belt contract: opencode belt contract 0 is older than the binary. Fix: bee onboard --apply";
    write_stub_bee(dir.path(), &StubBehavior::BeltContractLine(line.to_string()));

    let plugin = repo_root().join(".opencode/plugins/bee-guard.ts");
    let r = run_harness(&harness, &plugin, dir.path(), "chat.message", &json!({"sessionID": "s1", "messageID": "m1"}));
    assert!(!r.threw, "{:?}", r.message);
    let sent: Value = serde_json::from_str(
        &std::fs::read_to_string(dir.path().join(".bee/bin/session_init_stdin.json")).expect("session-init stdin"),
    )
    .expect("session-init stdin is JSON");
    assert_eq!(sent["belt_contract"], json!({"belt": "opencode", "version": 1}), "{sent}");
    assert!(
        r.toasts.iter().any(|t| t["body"]["message"] == line && t["body"]["variant"] == "warning"),
        "the mismatch line must reach the human as a toast: {:?}",
        r.toasts
    );
}
