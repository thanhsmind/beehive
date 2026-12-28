// bee hook model-guard (PreToolUse, Agent|Task|spawn_agent). HOT path: the
// deny/allow decision, the stderr deny reason, the dispatch.jsonl audit line
// and the hooks.jsonl deny line are all fully native.
//
// A present-but-corrupt .bee/config.json or .bee/config.local.json is native:
// crate::state::read_config_raw warns in bee's own words and takes its
// fallback, so the unreadable file reads as absent and the merge proceeds
// from whatever survives (the sibling overlay still applies).
//
// No branch in this hook still returns Outcome::Delegate; every decision is
// native.

use crate::fsutil::{read_json, ReadJson};
use crate::hooks::adapter::{append_hook_log, now_iso, read_hook_context, HookContext};
use crate::hooks::{deliver, Outcome, Reply};
use crate::textutil::truncate_chars_head;
use crate::jsjson;
use crate::state::read_config_raw;
use crate::verbs::drivers::{declared_model_for, effort_for_dispatch, normalize_models, resolve_tier, EffortChoice, Resolved};
use serde_json::{Map, Value};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const HOOK_NAME: &str = "model-guard";
const CODEX_SPAWN_TOOL: &str = "spawn_agent";

pub fn run(argv: &[String], stdin: &str) -> Outcome {
    deliver(reply(argv, stdin))
}

pub(crate) fn reply(argv: &[String], stdin: &str) -> Result<Reply, ()> {
    run_inner(argv, stdin).map(|(code, stdout, stderr)| Reply { stdout, stderr, code })
}

/// Returns (exit code, stdout bytes, stderr bytes) or Err(()) => delegate.
fn run_inner(argv: &[String], stdin: &str) -> Result<(u8, String, String), ()> {
    run_with(read_hook_context(HOOK_NAME, argv, stdin))
}

fn run_with(ctx: HookContext) -> Result<(u8, String, String), ()> {
    let Some(root) = ctx.root.clone() else {
        return Ok((0, String::new(), String::new()));
    };

    // Vendored-lib presence gate (fs.existsSync — any file type counts).
    if !crate::hooks::adapter::bee_installed(&root) {
        return Ok((0, String::new(), String::new()));
    }

    // const toolName = payload.tool_name || payload.toolName || "";
    let tool_name_val = pick_truthy(&ctx.payload, &["tool_name", "toolName"]);
    let is_codex_spawn =
        ctx.payload.get("tool_name").and_then(Value::as_str) == Some(CODEX_SPAWN_TOOL);
    let tool_name: Option<String> = match &tool_name_val {
        Value::String(s) => Some(s.clone()),
        _ => None,
    };
    let is_dispatch_tool =
        matches!(tool_name.as_deref(), Some("Agent") | Some("Task"));
    if !is_codex_spawn && !is_dispatch_tool {
        return Ok((0, String::new(), String::new()));
    }
    // Reachable only with a string toolName ("Agent"/"Task"/"spawn_agent").
    let tool_name = tool_name.expect("dispatch tools are string-named");

    // hookEnabled over the merged config. read_config_raw warns and treats an
    // unparseable file as absent (readConfig's readJson fallback), so a
    // corrupt config just reads as {} — no fallible arm to handle here.
    let config = read_config_raw(&root);
    if matches!(config.get("hooks").and_then(|h| h.get(HOOK_NAME)), Some(Value::Bool(false))) {
        return Ok((0, String::new(), String::new()));
    }

    let models = normalize_models(config.get("team"));
    let cfg = Value::Object(config);
    let tool_input = ctx.payload.get("tool_input").cloned().unwrap_or(Value::Null);

    let mut verdict = if is_codex_spawn {
        evaluate_codex_spawn(Some(&root), &tool_input, &models)
    } else {
        let session_id = ctx.payload.get("session_id").and_then(Value::as_str);
        evaluate_claude_dispatch(Some(&root), &tool_input, &models, session_id)
    };

    let Some(transport) = verdict.transport else {
        // No opinion — never log, exit 0 silently.
        return Ok((0, String::new(), String::new()));
    };

    let economics = derive_dispatch_economics(&cfg, &models, is_codex_spawn, &verdict);

    // toolInput is a plain object on every verdict-carrying path.
    let input_map = match &tool_input {
        Value::Object(m) => m.clone(),
        _ => Map::new(),
    };

    if verdict.deny {
        log_dispatch(&root, &tool_name, &input_map, transport, &verdict, economics.as_ref());
        log_deny(&root, &tool_name, &input_map);
        return Ok((2, String::new(), verdict.reason.unwrap_or_default()));
    }
    // dispatch-label-chokepoint (dlc-2): every dispatch reaches this point,
    // including one written by hand that never called `prepare` — the one
    // case no amount of fixing `prepare` can reach. Runs on top of whatever
    // the verdict above already changed, so a param-tier repair and a label
    // repair on the same dispatch both land in one updatedInput.
    let label_base = verdict
        .updated_input
        .clone()
        .unwrap_or_else(|| Value::Object(input_map.clone()));
    if let Some((fixed, note)) = repair_dispatch_label(&root, is_codex_spawn, &label_base) {
        verdict.updated_input = Some(fixed);
        verdict.notes.push(note);
    }

    // A repaired dispatch is audited as the request that will actually run —
    // logging the field the guard just replaced would put a value in the
    // audit trail that never reached the runtime.
    let audited_input = verdict
        .updated_input
        .as_ref()
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_else(|| input_map.clone());
    log_dispatch(&root, &tool_name, &audited_input, transport, &verdict, economics.as_ref());
    let stdout = match &verdict.updated_input {
        Some(fixed) => repair_stdout(fixed, &verdict.notes),
        None => String::new(),
    };
    Ok((0, stdout, String::new()))
}

/// The repair emission. No `permissionDecision` rides along: a guard that
/// corrects a field is not thereby approving the call — the dispatch takes the
/// host's ordinary permission flow, exactly as an untouched one would
/// (hook-runtime R23). The rewrite is announced twice: to the agent as
/// additionalContext, to the human as a systemMessage.
fn repair_stdout(fixed: &Value, notes: &[String]) -> String {
    let joined = notes.join("; ");
    let mut hso = Map::new();
    hso.insert("hookEventName".into(), Value::String("PreToolUse".into()));
    hso.insert("updatedInput".into(), fixed.clone());
    hso.insert(
        "additionalContext".into(),
        Value::String(format!("bee-model-guard auto-fixed this dispatch: {joined}")),
    );
    let mut out = Map::new();
    out.insert("hookSpecificOutput".into(), Value::Object(hso));
    out.insert("systemMessage".into(), Value::String(format!("bee-model-guard: {joined}")));
    jsjson::stringify(&Value::Object(out))
}

// ─── JS semantics helpers ───────────────────────────────────────────────────

fn js_truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().map(|f| f != 0.0).unwrap_or(true),
        Value::String(s) => !s.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

/// `payload.a || payload.b || ""` — first truthy value, else "".
fn pick_truthy(payload: &Map<String, Value>, keys: &[&str]) -> Value {
    for key in keys {
        if let Some(v) = payload.get(*key)
            && js_truthy(v) {
                return v.clone();
            }
    }
    Value::String(String::new())
}

/// JS regex \s (no /u flag): ASCII whitespace + NBSP + Unicode spaces + BOM.
fn is_js_ws(c: char) -> bool {
    matches!(c,
        '\t' | '\n' | '\u{000b}' | '\u{000c}' | '\r' | ' ' | '\u{00a0}' | '\u{1680}'
        | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}'
        | '\u{3000}' | '\u{feff}')
}

// ─── anchored role marker (ANCHORED_TIER_MARKER_RE / _CODEX_) ─────────────
// /^\s*\[bee-tier:\s*(<role>)\]/i
//
// model-role-split D2 (store 06e49368): the capture group used to be a
// hand-maintained alternation of legal names, kept TWICE — CLAUDE_TIERS with
// four entries, CODEX_TIERS with five — and the two had already drifted with
// nothing intending it (`advisor` was a name a Codex spawn could open with
// and an Agent dispatch could not). Both lists are retired. The parser reads
// whatever NAME the marker carries, and legality is one question asked in one
// place: is this role configured for this runtime.

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct PromptAnchoredMarkers {
    pub tier: Option<String>,
    pub feature: Option<String>,
    pub stage: Option<String>,
    pub cell: Option<String>,
    pub kind: Option<String>,
    pub lane: Option<String>,
}

pub(crate) fn parse_anchored_markers(text: &str) -> PromptAnchoredMarkers {
    let mut markers = PromptAnchoredMarkers::default();
    let mut rest = text;
    loop {
        rest = rest.trim_start_matches(is_js_ws);
        let prefixes = ["[bee-tier:", "[bee-feature:", "[bee-stage:", "[bee-cell:", "[bee-kind:", "[bee-lane:"];
        let Some((index, tail)) =
            prefixes.iter().enumerate().find_map(|(i, p)| strip_prefix_ascii_ci(rest, p).map(|t| (i, t)))
        else {
            break;
        };
        let Some((name, after)) = tail.trim_start_matches(is_js_ws).split_once(']') else { break };
        if name.is_empty() || name.contains(is_js_ws) || name.contains('[') {
            break;
        }
        let slot = match index {
            0 => &mut markers.tier,
            1 => &mut markers.feature,
            2 => &mut markers.stage,
            3 => &mut markers.cell,
            4 => &mut markers.kind,
            _ => &mut markers.lane,
        };
        slot.get_or_insert_with(|| name.to_string());
        rest = after;
    }
    markers
}

/// The role name a `[bee-tier: <name>]` marker opens with, exactly as
/// written. Parsing decides SHAPE only — anchored at the start, one
/// whitespace-free token, closed by `]` — never legality: under an open role
/// set there is no closed list to decide legality against.
fn marker_role_name(value: &Value) -> Option<String> {
    let text = value.as_str()?;
    parse_anchored_markers(text).tier
}

fn parse_claude_anchored_markers(tool_input: &Map<String, Value>) -> PromptAnchoredMarkers {
    let desc_markers = tool_input
        .get("description")
        .and_then(Value::as_str)
        .map(parse_anchored_markers)
        .unwrap_or_default();
    let prompt_markers = tool_input
        .get("prompt")
        .and_then(Value::as_str)
        .map(parse_anchored_markers)
        .unwrap_or_default();

    PromptAnchoredMarkers {
        tier: desc_markers.tier.or(prompt_markers.tier),
        feature: desc_markers.feature.or(prompt_markers.feature),
        stage: desc_markers.stage.or(prompt_markers.stage),
        cell: desc_markers.cell.or(prompt_markers.cell),
        kind: desc_markers.kind.or(prompt_markers.kind),
        lane: desc_markers.lane.or(prompt_markers.lane),
    }
}

fn parse_codex_anchored_markers(tool_input: &Map<String, Value>) -> PromptAnchoredMarkers {
    tool_input
        .get("message")
        .and_then(Value::as_str)
        .map(parse_anchored_markers)
        .unwrap_or_default()
}

fn strip_prefix_ascii_ci<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    if text.len() < prefix.len() {
        return None;
    }
    let (head, tail) = text.split_at_checked(prefix.len())?;
    head.eq_ignore_ascii_case(prefix).then_some(tail)
}

/// A well-formed marker, classified against what this runtime can resolve.
enum Marker {
    /// Names a role bee can resolve, in the spelling the config carries.
    Role(String),
    /// Well-formed, but names a role nothing configures — the loud case.
    Unconfigured(String),
}

/// Is this declared name a role — and under which spelling?
///
/// The predicate itself lives in `verbs::drivers` (T012a, store 8ff6e79e):
/// `bee dispatch prepare --role` asks the SAME question at the door that this
/// hook asks at the guard, and two copies of "is this role legal" is the
/// defect this whole feature exists to remove. One home, two callers — and
/// the shared thing is the ANSWER, matching included, not just the set the
/// two doors then matched against differently.
fn known_role_named(models: &Map<String, Value>, runtime: &str, name: &str) -> Option<String> {
    crate::verbs::drivers::known_role_named(models, runtime, name)
}

/// The configured roles as one FIX-line fragment.
fn role_list(models: &Map<String, Value>, runtime: &str) -> String {
    crate::verbs::drivers::role_list(models, runtime)
}

/// Case-insensitive, exactly as the old alternation matched — `[BEE-TIER:
/// Generation]` declares the `generation` role — and the answer is the
/// CONFIG's own spelling, so every downstream read (the audit line,
/// `resolve_role`, the FIX text) gets a key it can look up.
///
/// The match itself is `verbs::drivers::known_role_named`, which is what
/// `bee dispatch prepare --role` now asks too: the two doors share the ANSWER
/// and not merely the set, so a mixed-case name cannot be admitted at one and
/// refused at the other.
fn classify_marker(name: &str, models: &Map<String, Value>, runtime: &str) -> Marker {
    match known_role_named(models, runtime, name) {
        Some(canonical) => Marker::Role(canonical),
        None => Marker::Unconfigured(name.to_string()),
    }
}

fn marker_of(value: &Value, models: &Map<String, Value>, runtime: &str) -> Option<Marker> {
    marker_role_name(value).map(|name| classify_marker(&name, models, runtime))
}

/// The claude dispatch's marker: description FIRST, then prompt. A marker in
/// `description` wins even when it names nothing configured — it is a role
/// declaration either way, and reading past it to `prompt` would let a typo
/// in the field the host displays pass unremarked.
fn marker_tier(tool_input: &Map<String, Value>, models: &Map<String, Value>) -> Option<Marker> {
    tool_input
        .get("description")
        .and_then(|d| marker_of(d, models, "claude"))
        .or_else(|| tool_input.get("prompt").and_then(|p| marker_of(p, models, "claude")))
}

/// The refusal a marker naming a role nothing configures earns. Never a
/// silent fall-through: a name bee cannot resolve would run the subagent on
/// the session model while the audit line recorded a role that selects no
/// model at all (model-role-split D2, store 06e49368 — "a name nothing
/// configures is warned, never silently accepted").
fn unconfigured_role_reason(name: &str, models: &Map<String, Value>, runtime: &str) -> String {
    let roles = role_list(models, runtime);
    format!(
        "bee-model-guard: [bee-tier: {name}] names a role nothing configures — \
team.{runtime} in .bee/config.json carries no \"{name}\" entry, so the dispatch would \
silently inherit the session model while dispatch.jsonl recorded a role that selects no \
model.\n\
FIX: open with a configured role ({roles}), or configure this one — add \
\"{name}\": \"<model>\" to team.{runtime} in .bee/config.json. Any role name you \
configure is legal; bee holds no fixed list."
    )
}

// ─── model config (the ONE parser lives in verbs::drivers) ────────────────
//
// model-role-split D1 (store cd72ec97): this hook used to carry a SECOND
// implementation of the `team.<runtime>` shape — its own Slot/Slots/Models
// normalize plus a private resolve_tier/resolve_advisor. The two copies had
// already drifted (four tier names against five) with nothing intending it,
// so `verbs::drivers` is now the single parser and this hook calls it. No
// behavior moved with the deletion; see GUARD_PURPOSE for the one place the
// two parsers were not interchangeable.

/// The dispatch purpose every resolution in this hook asks with.
///
/// The surviving parser is purpose-parameterized (`purpose_is_gather`, which
/// is `kind != "cell"`); the deleted one was purpose-BLIND and refused every
/// `{kind:"cli"}` slot unconditionally. This hook's whole surface is
/// Agent/Task/spawn_agent — an in-family subagent, which can no more BE an
/// external cli process than it can be a herding pane — so "cell", the one
/// non-gather purpose, is the deliberate choice at every call site here: it
/// is exactly the purpose under which a cli slot resolves to
/// `Resolved::Refused`, reproducing the deleted parser's blanket refusal.
/// Widening any call site to a gather purpose would hand an Agent/Task
/// dispatch a `Resolved::Cli` it has no transport for.
const GUARD_PURPOSE: &str = "cell";

/// The model name a resolved slot names, if it names one — the accessor the
/// deleted private enum carried as `Resolved::model_name`. Native counts
/// here (it carries an equally readable model string) exactly as it did
/// before; `configured_model_set` deliberately does NOT use this, because
/// membership admits `Resolved::Model` only.
fn resolved_model_name(resolved: &Resolved) -> Option<&str> {
    match resolved {
        Resolved::Model { model, .. } | Resolved::Native { model, .. } => Some(model),
        _ => None,
    }
}


/// One resolved role, as the door publishes it — or `None` when the role
/// selects no model at all (`Resolved::Budget`: a name the table does not
/// carry, or a slot the config explicitly turned off), which the door drops
/// rather than printing a name with nothing behind it.
///
/// This display still omits effort; it describes the configured role, not
/// observed execution settings. Configuration delivery and enforcement are
/// separate facts:
///
/// * `normalize_tier_value` retains configured `{model, effort}` values.
/// * Codex payload preparation carries model and effort for both Model and
///   Native settings when that route is supported. Read-only jobs use the
///   CLI's model and effort arguments instead.
/// * A prepared setting is not proof of host enforcement. Codex 0.154.0
///   hides the native role message from installed hooks, so preparation
///   refuses that native cell route. Effective-model reporting remains
///   separate from this role display.
///
/// leader-sees-team D1/D4: render a role as `<model> (native)` for a native slot,
/// `<declared-model> (herding: <agent>)` for a herding slot with a declared model,
/// `model chosen by the agent (herding: <agent>)` when none is declared,
/// `<declared-model> (cli)` for a cli slot.
fn render_role(cfg: &Value, resolved: &Resolved, runtime: &str) -> Option<String> {
    Some(match resolved {
        Resolved::Model { model, .. } | Resolved::Native { model, .. } => {
            format!("{model} (native)")
        }
        Resolved::Herding { agent, .. } => {
            let declared = crate::verbs::drivers::declared_model_for(cfg, resolved, runtime);
            let agent_str = match agent {
                Some(a) => format!("herding: {a}"),
                None => "herding".to_string(),
            };
            match declared {
                Some(dm) => format!("{dm} ({agent_str})"),
                None => format!("model chosen by the agent ({agent_str})"),
            }
        }
        Resolved::Cli { .. } | Resolved::Refused { .. } => {
            let declared = crate::verbs::drivers::declared_model_for(cfg, resolved, runtime);
            match declared {
                Some(dm) => format!("{dm} (cli)"),
                None => "cli".to_string(),
            }
        }
        Resolved::Inherit => "session default (native)".to_string(),
        Resolved::Budget => return None,
    })
}

/// The roles this host actually configures, each resolved to what it selects.
///
/// leader-sees-team D1/D4: `role_slot_display` takes the whole config so it
/// can call `declared_model_for` for herding and cli slots.
pub(crate) fn role_slot_display(
    config: Option<&Map<String, Value>>,
    runtime: &str,
) -> Vec<(String, String)> {
    use crate::verbs::drivers::{
        normalize_models, resolve_role, slot_for_kind, DISPATCH_KINDS, ESCALATION_WORD,
    };
    let cfg_val = config.map(|m| Value::Object(m.clone())).unwrap_or_else(|| Value::Object(Map::new()));
    let team_raw = config.and_then(|c| {
        if c.contains_key("team") {
            c.get("team")
        } else if c.contains_key("models") {
            c.get("models")
        } else {
            Some(&cfg_val)
        }
    });
    let map = normalize_models(team_raw);
    let table = map.get(runtime).and_then(Value::as_object);
    let mut order: Vec<String> = Vec::new();
    for kind in DISPATCH_KINDS {
        if let Some(slot) = slot_for_kind(kind)
            && table.is_some_and(|t| t.contains_key(slot)) && !order.iter().any(|n| n == slot) {
                order.push(slot.to_string());
            }
    }
    if let Some(t) = table {
        for name in t.keys() {
            if name == ESCALATION_WORD || order.iter().any(|n| n == name) {
                continue;
            }
            order.push(name.clone());
        }
    }
    order
        .into_iter()
        .filter_map(|name| {
            let resolved = resolve_role(&map, &[name.as_str()], runtime, "gather");
            render_role(&cfg_val, &resolved, runtime).map(|text| (name, text))
        })
        .collect()
}

/// The dispatch door block — both lines, in ONE place.
///
/// token-thrift D4: prints one line per distinct rendered target — `- <render_role>: <role>, <role>`
/// — in first-appearance order, in full and never cut with `…`, no descriptions.
pub(crate) fn dispatch_door_lines(config: Option<&Map<String, Value>>, runtime: &str) -> Vec<String> {
    let roles = role_slot_display(config, runtime);
    let mut lines = vec![
        format!(
            "- Every subagent/worker dispatch starts with `.bee/bin/bee dispatch prepare --runtime {runtime} --kind cell|gather|reviewer|advisor [--role <name>] --json` — run the exact tool+payload it returns; never hand-pick subagent_type, model, or a [bee-tier] marker."
        ),
    ];
    if roles.is_empty() {
        lines.push("- none configured".to_string());
    } else {
        let mut grouped: Vec<(String, Vec<String>)> = Vec::new();
        for (role, rendered) in roles {
            match grouped.iter_mut().find(|(target, _)| *target == rendered) {
                Some((_, names)) => names.push(role),
                None => grouped.push((rendered, vec![role])),
            }
        }
        for (rendered, names) in grouped {
            lines.push(format!("- {rendered}: {}", names.join(", ")));
        }
    }
    lines.push(format!(
        "- open set: any name team.{runtime} configures is legal; one nothing configures refuses by name."
    ));
    lines
}


/// Every model a bare `model:` param may name — derived from what the
/// resolver can publish for this runtime, never from a list kept beside it.
///
/// model-role-split D2 (store 06e49368): this walked the literal
/// `["extraction", "generation", "review"]` plus the advisor slot, so a model
/// configured under any OTHER role (`team.claude.test`) failed membership
/// and the dispatch DENIED — the hard blocker on an open role set. It now
/// walks whatever `team.claude` carries, which is that map's keys after
/// `normalize_models`: the operator's roles plus bee's own seeded defaults.
/// `advisor` needs no special case any more — it is one of those keys when it
/// is configured, and `resolve_tier` reads its slot directly (mrs-2), so the
/// separate `resolve_advisor` call was a second read of the same value.
///
/// hgf-1: a herding slot carrying `fallback:"default"` also contributes its
/// runtime default model. `dispatch prepare`'s Resolved::Herding arm publishes
/// exactly that model as `payload.fallback.model` — bee telling the
/// orchestrator to re-dispatch through the Agent path on a failed herding run
/// — so refusing it here would deny a dispatch bee itself prepared. The name
/// comes from drivers::models::default_models, the same table prepare reads;
/// a second copy in this hook would drift the moment either door moved.
fn configured_model_set(models: &Map<String, Value>) -> BTreeSet<String> {
    let mut set = BTreeSet::new();
    let roles: Vec<String> = models
        .get("claude")
        .and_then(Value::as_object)
        .map(|table| table.keys().cloned().collect())
        .unwrap_or_default();
    for role in &roles {
        // Resolved::Model ONLY. A native slot carries a model string too, and
        // matching it here would silently widen what a bare `model:` param may
        // name — a native slot is a transport this hook's Agent/Task surface
        // does not dispatch, so it contributes no member. Deliberate, and the
        // reason the port is a match on one variant rather than a model_name()
        // call.
        if let Resolved::Model { model, .. } = resolve_tier(models, role, "claude", GUARD_PURPOSE)
            && !model.trim().is_empty() {
                set.insert(model.trim().to_string());
            }
    }
    // hgf-1: the herding-fallback contribution covers exactly the slots a
    // PREPARED dispatch can publish a fallback for — `slot_for_kind` over
    // `DISPATCH_KINDS`, read from prepare.rs itself instead of restated here
    // as ["generation", "review"]. `extraction` is not among them (no --kind
    // resolves it), so no prepared dispatch ever publishes an extraction
    // fallback and admitting one would widen the guard past the door it
    // mirrors; `advisor` IS among them, and contributes nothing because
    // `default_models` carries no advisor entry to publish.
    //
    // model-role-split, decision 8dad7c2e's second consequence: that decision
    // said this member set "must widen to the extraction slot, since prepare
    // can now publish an extraction fallback". It does NOT widen here, and
    // nothing is left to widen by hand. a2f85972's rule is "exactly the set
    // prepare can publish — no wider, no narrower", and the loop below is a
    // DERIVED view of that set rather than a fence around it: the day
    // `slot_for_kind` can reach the extraction role, this loop admits it in
    // the same commit, with no edit here and no chance of the two doors
    // disagreeing again. Until then `prepare` still publishes only
    // read/generation/review/advisor, so admitting haiku today would make the
    // guard wider than the door — the exact defect a2f85972 was logged for.
    //
    // gather-reads-the-read-slot D8 — the WALK, not the head. Each kind's
    // slot is the HEAD of an ordered list (`tier_role_list`), and the name
    // that WINS that walk is the one prepare's fallback is keyed on. A
    // head-only lookup broke the moment `--kind gather` moved to `read`: on a
    // host with no `read` key and `generation: {kind:"herding",
    // fallback:"default"}`, prepare publishes sonnet while the head `read`
    // has no `default_models` entry at all, so the guard would have stopped
    // admitting the very model it just told the orchestrator to re-dispatch
    // with.
    for kind in crate::verbs::drivers::DISPATCH_KINDS {
        let Some(slot) = crate::verbs::drivers::slot_for_kind(kind) else { continue };
        let roles = crate::verbs::drivers::tier_role_list(slot);
        // The shared parser carries the flag on the resolved value itself
        // (`Resolved::Herding { fallback }` mirrors the normalized
        // `"fallback": "default"` verbatim), so the raw-slot peek the deleted
        // private enum forced — its Herding was a unit variant — is gone. The
        // review-falls-back-to-generation rule for an explicitly null or
        // absent review slot IS this walk, the same rule applied at the same
        // moment as before.
        let (winner, resolved) =
            crate::verbs::drivers::resolve_role_named(models, &roles, "claude", GUARD_PURPOSE);
        // The name prepare TRAVELS under, which is what it keys the published
        // fallback on: the winner on the default-gather path, and the asked
        // head everywhere else (D2 — a reviewer keeps stamping `review` even
        // when the walk fell through to generation, and
        // `an_explicitly_null_review_slot_inherits_the_generation_herding_fallback`
        // pins that prepare publishes opus there).
        let published = if kind == "gather" { winner.unwrap_or(slot) } else { slot };
        if matches!(resolved, Resolved::Herding { fallback: Some(ref f), .. } if f == "default")
            && let Some(Value::String(m)) =
                crate::verbs::drivers::default_models("claude").get(published)
                && !m.trim().is_empty() {
                    set.insert(m.trim().to_string());
                }
    }
    set
}

// ─── the verdict ────────────────────────────────────────────────────────────

struct Verdict {
    deny: bool,
    /// None = no opinion — the caller never logs.
    transport: Option<&'static str>,
    reason: Option<String>,
    tier: Option<String>,
    model: Option<String>,
    /// The audit line reads subagent_type straight from tool_input.
    #[allow(dead_code)]
    subagent_type: Option<String>,
    /// Set when the guard repaired the request instead of refusing it. Carries
    /// the WHOLE tool_input with the offending field rewritten — never a
    /// partial object, because the host's merge-vs-replace semantics for
    /// updatedInput are not something a guard should bet a dropped prompt on.
    updated_input: Option<Value>,
    notes: Vec<String>,
    effort: Option<EffortChoice>,
}

fn no_opinion() -> Verdict {
    Verdict { deny: false, transport: None, reason: None, tier: None, model: None, subagent_type: None, updated_input: None, notes: Vec::new(), effort: None }
}

fn allow(transport: &'static str, tier: Option<String>, model: Option<String>, subagent_type: Option<String>) -> Verdict {
    Verdict { deny: false, transport: Some(transport), reason: None, tier, model, subagent_type, updated_input: None, notes: Vec::new(), effort: None }
}

fn deny(reason: String, transport: &'static str, tier: Option<String>, model: Option<String>, subagent_type: Option<String>) -> Verdict {
    Verdict { deny: true, transport: Some(transport), reason: Some(reason), tier, model, subagent_type, updated_input: None, notes: Vec::new(), effort: None }
}

/// Allow, with one field of the request rewritten on a replacement copy.
fn repair(
    transport: &'static str,
    tier: Option<String>,
    model: Option<String>,
    subagent_type: Option<String>,
    updated_input: Value,
    note: String,
) -> Verdict {
    Verdict {
        deny: false,
        transport: Some(transport),
        reason: None,
        tier,
        model,
        subagent_type,
        updated_input: Some(updated_input),
        notes: vec![note],
        effort: None,
    }
}

/// The whole request with one key replaced — the original map is never mutated.
fn with_field(tool_input: &Map<String, Value>, key: &str, value: Value) -> Value {
    let mut copy = tool_input.clone();
    copy.insert(key.to_string(), value);
    Value::Object(copy)
}

/// The rendered bee agent a ROLE is served by — `None` when the role has none
/// of its own.
///
/// model-role-split D2/D3: this hook used to carry its own copy of the
/// role→agent table, a hand-maintained twin of `verbs::drivers::ROLE_AGENTS`.
/// One table now, in the drivers module, exactly as D1 did for the config
/// parser: the guard ASKS it and never restates it, so the two cannot drift
/// the way the two tier lists already had.
///
/// `None` is live and legal. The old `unwrap_or("undefined")` was unreachable
/// while only four names could reach the lookup; under an open role set most
/// configured roles have no rendered agent at all, and rewriting a dispatch's
/// `subagent_type` to a generic — or to the literal "undefined" — would be a
/// repair that breaks the call it repairs. The caller skips the repair.
///
/// `generation` is answered by bee-forager, the read-only one of the two
/// agents that serve it: the guard cannot tell a gather from a cell execution
/// by the role alone, so it refuses to guess and asks the caller instead
/// (the `generic-type-denied` branch below).
fn pinned_type_for(role: &str) -> Option<&'static str> {
    crate::verbs::drivers::agent_for_role(role)
}

/// The role a rendered bee agent type already stands for. These files are
/// generated FROM the role's configured model at onboarding, so naming one is
/// a role declaration in every sense that matters — the guard reading it as
/// one is what keeps the role decision off the caller's memory.
fn role_for_pinned_type(subagent_type: &str) -> Option<&'static str> {
    crate::verbs::drivers::role_for_agent(subagent_type)
}

fn retired_agent_replacement(agent: &str) -> Option<&'static str> {
    crate::onboard::templates::RETIRED_AGENT_NAMES
        .iter()
        .find(|(old, _)| *old == agent)
        .map(|(_, new)| *new)
}

fn is_read_only_role(role: &str) -> bool {
    matches!(
        role,
        "read" | "review" | "reviewer" | "gather" | "advisor" | "extraction"
    ) || crate::verbs::drivers::SEAT_ROLES.contains(&role)
}

fn store_main_root(root: &Path) -> PathBuf {
    match crate::roots::resolve_store_root_worktree(root) {
        crate::roots::RootsWt::Go(store_roots) => store_roots.main_root(),
        _ => root.to_path_buf(),
    }
}

fn door_effort(root: Option<&Path>, markers: &PromptAnchoredMarkers, resolved: &Resolved) -> Option<EffortChoice> {
    let kind = markers.kind.as_deref()?;
    let stored_lane = root.zip(markers.cell.as_deref()).and_then(|(root, id)| {
        let cell = crate::verbs::cells::read_cell(&store_main_root(root), id).ok().flatten()?;
        cell.get("lane").and_then(Value::as_str).map(String::from)
    });
    let lane = stored_lane.or_else(|| markers.lane.clone());
    let base = match resolved {
        Resolved::Model { effort, .. } | Resolved::Native { effort, .. } => effort.as_deref(),
        _ => None,
    };
    Some(effort_for_dispatch(base, kind, lane.as_deref()))
}

fn evaluate_semantic_role_routing(
    root: Option<&Path>,
    runtime: &str,
    markers: &PromptAnchoredMarkers,
    declared_role: Option<&str>,
) -> Result<(), (String, &'static str)> {
    let Some(root) = root else {
        return Ok(());
    };

    let main_root = store_main_root(root);

    let mut feature = markers.feature.clone();

    // If cell marker is present, load cell and resolve/check feature
    let cell_opt = if let Some(cell_id) = markers.cell.as_deref() {
        let cell = crate::verbs::cells::read_cell(&main_root, cell_id)
            .map_err(|_| (
                format!("bee-model-guard: planned_role_mismatch: could not read cell \"{cell_id}\""),
                "planned-role-mismatch",
            ))?;
        if cell.is_none() {
            return Err((
                format!("bee-model-guard: planned_role_mismatch: cell \"{cell_id}\" not found in store"),
                "planned-role-mismatch",
            ));
        }
        cell
    } else {
        None
    };

    if let Some(cell) = &cell_opt {
        let cell_feat = cell.get("feature").and_then(Value::as_str);
        if let Some(f) = &feature {
            if cell_feat != Some(f.as_str()) {
                return Err((
                    format!(
                        "bee-model-guard: planned_role_mismatch: cell \"{}\" belongs to feature \"{}\", but dispatch specified feature \"{f}\"",
                        markers.cell.as_deref().unwrap_or(""),
                        cell_feat.unwrap_or("unknown")
                    ),
                    "planned-role-mismatch",
                ));
            }
        } else if let Some(cf) = cell_feat {
            feature = Some(cf.to_string());
        }
    }

    if feature.is_none() && markers.stage.is_some() {
        let state_file = main_root.join(".bee").join("state.json");
        if let crate::fsutil::ReadJson::Parsed(Value::Object(m)) = crate::fsutil::read_json(&state_file)
            && let Some(f) = m.get("feature").and_then(Value::as_str) {
                feature = Some(f.to_string());
            }
    }

    let Some(feature) = feature else {
        // Without anchored feature/cell/stage identity, legacy behavior is preserved.
        return Ok(());
    };

    let Some(role_plan) = crate::verbs::state_group::get_approved_role_plan(&main_root, &feature) else {
        // Without approved v2 role plan, legacy behavior stays byte-identical.
        return Ok(());
    };

    // 1. Runtime validation
    let plan_runtime = role_plan
        .get("runtime")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if plan_runtime != runtime {
        let reason = format!(
            "bee-model-guard: role_plan_runtime_mismatch: feature \"{feature}\" approved role plan is for runtime \"{plan_runtime}\", not \"{runtime}\". FIX: revise plan.md for runtime \"{runtime}\" and approve a new revision."
        );
        return Err((reason, "role-plan-runtime-mismatch"));
    }

    // 2. Cell dispatch validation
    if let Some(cell_id) = markers.cell.as_deref() {
        let cell = cell_opt.unwrap();
        let approved_packet = crate::verbs::cells::get_approved_preview_packet(&main_root, &feature)
            .ok_or_else(|| (
                format!("bee-model-guard: planned_role_mismatch: approved preview packet not found for feature \"{feature}\""),
                "planned-role-mismatch",
            ))?;

        let original_role = approved_packet
            .get("cells")
            .and_then(Value::as_array)
            .and_then(|arr| {
                arr.iter().find(|c| c.get("id").and_then(Value::as_str) == Some(cell_id))
            })
            .and_then(|c| c.get("role").and_then(Value::as_str))
            .ok_or_else(|| (
                format!("bee-model-guard: planned_role_mismatch: cell \"{cell_id}\" not found in approved preview packet"),
                "planned-role-mismatch",
            ))?;

        let effective_role = crate::verbs::cells::validate_cell_role_chain(original_role, &cell)
            .map_err(|err| (
                format!("bee-model-guard: planned_role_mismatch: cell \"{cell_id}\" role chain invalid: {err}"),
                "planned-role-mismatch",
            ))?;

        let declared = declared_role.unwrap_or_default();
        let escalated_ceiling = declared == crate::verbs::drivers::ESCALATION_WORD
            && crate::verbs::cells::cell_is_escalated(&cell);
        if declared != effective_role && !escalated_ceiling {
            return Err((
                format!(
                    "bee-model-guard: planned_role_mismatch: cell \"{cell_id}\" planned effective role is \"{effective_role}\", dispatch declared \"{declared}\". FIX: use planned role [bee-tier: {effective_role}] or run bee cells reroute."
                ),
                "planned-role-mismatch",
            ));
        }
    } else {
        // 3. Non-cell stage dispatch validation
        let Some(stage_name) = markers.stage.as_deref() else {
            return Err((
                format!(
                    "bee-model-guard: stage_required: non-cell dispatch for feature \"{feature}\" with approved v2 role plan requires an anchored [bee-stage: <stage>] marker. FIX: provide the approved stage name."
                ),
                "stage-required",
            ));
        };

        let stages = role_plan
            .get("stages")
            .and_then(Value::as_array)
            .ok_or_else(|| (
                format!("bee-model-guard: stage_unknown: no stages found in approved role plan for feature \"{feature}\""),
                "stage-unknown",
            ))?;

        let stage_entry = stages.iter().find(|s| {
            s.get("stage").and_then(Value::as_str) == Some(stage_name)
        }).ok_or_else(|| (
            format!(
                "bee-model-guard: stage_unknown: stage \"{stage_name}\" is not defined in feature \"{feature}\" role plan. FIX: supply one of the approved stages or revise plan.md."
            ),
            "stage-unknown",
        ))?;

        let classification = stage_entry
            .get("classification")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if classification == "not-applicable" {
            return Err((
                format!(
                    "bee-model-guard: stage_not_applicable: stage \"{stage_name}\" is classified as not-applicable for feature \"{feature}\". FIX: do not dispatch this stage, or revise plan.md."
                ),
                "stage-not-applicable",
            ));
        }

        let stage_role = stage_entry
            .get("role")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let declared = declared_role.unwrap_or_default();
        if declared != stage_role {
            return Err((
                format!(
                    "bee-model-guard: planned_role_mismatch: stage \"{stage_name}\" requires role \"{stage_role}\", got \"{declared}\". FIX: dispatch with [bee-tier: {stage_role}]."
                ),
                "planned-role-mismatch",
            ));
        }
    }

    Ok(())
}

fn evaluate_codex_spawn(root: Option<&Path>, tool_input: &Value, models: &Map<String, Value>) -> Verdict {
    let Value::Object(obj) = tool_input else { return no_opinion() };
    let Some(message) = obj.get("message").and_then(Value::as_str) else { return no_opinion() };
    if message.is_empty() {
        return no_opinion();
    }
    let marker = match marker_of(&Value::String(message.to_string()), models, "codex") {
        Some(m) => m,
        None => {
            let roles = role_list(models, "codex");
            let reason = format!(
                "bee-model-guard: every Codex spawn_agent needs an explicit role — its \
message must OPEN with a [bee-tier: <role>] marker (decision 0023 \
parity, codex-native-runtime-v2 D4, i54-closeout D1). A marker anywhere but the \
start of the message does not count, and a marker in any other field is ignored; \
without one the spawned worker silently inherits the session model.\n\
FIX: begin the spawn message with the marker, e.g. \
\"[bee-tier: generation] <task>\" (configured roles: {roles}). \
If that marker was already present, the host hid the message from this hook. \
Codex 0.154.0 has this observed limitation: use a configured herding/CLI transport, \
or return the refusal to the leader for an escalated cell. Do not retry the same opaque native input."
            );
            return deny(reason, "codex-spawn-unmarked", None, None, None);
        }
    };

    let role = match marker {
        Marker::Role(r) => r,
        Marker::Unconfigured(name) => {
            let reason = unconfigured_role_reason(&name, models, "codex");
            return deny(reason, "codex-spawn-role-unconfigured", Some(name), None, None);
        }
    };

    let markers = parse_codex_anchored_markers(obj);
    let model_param = obj
        .get("model")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from);

    if let Err((reason, transport)) = evaluate_semantic_role_routing(root, "codex", &markers, Some(&role)) {
        return deny(reason, transport, Some(role), model_param, None);
    }
    let effort_param = obj
        .get("reasoning_effort")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from);
    let fork_turns_val = obj.get("fork_turns");
    let is_explicit_fork = match fork_turns_val {
        Some(Value::String(s)) => {
            let trimmed = s.trim();
            trimmed == "none" || (trimmed.parse::<u64>().is_ok_and(|n| n > 0))
        }
        Some(Value::Number(n)) => n.as_u64().is_some_and(|num| num > 0),
        _ => false,
    };
    let is_full_fork = !is_explicit_fork;

    // Full-history fork inherits parent model/effort and cannot carry overrides
    if is_full_fork && (model_param.is_some() || effort_param.is_some()) {
        let reason = "bee-model-guard: a full-history fork (\"fork_turns\": \"all\" or omitted) inherits the parent \
session's model and reasoning effort, so it cannot carry model or reasoning_effort overrides.\n\
FIX: remove the overrides to inherit the parent session settings, or set \"fork_turns\" to \"none\" \
or a numeric turn count to apply explicit settings.".to_string();
        return deny(reason, "codex-spawn-full-fork-override-denied", Some(role), model_param, None);
    }

    // Escalated role preserves parent model without overrides
    if role == crate::verbs::drivers::ESCALATION_WORD {
        if model_param.is_some() || effort_param.is_some() {
            let reason = format!(
                "bee-model-guard: an escalated role (\"[bee-tier: {role}]\") preserves the parent \
model without overrides (codex parity D1).\n\
FIX: omit model and reasoning_effort from the spawn_agent input to run on the parent model."
            );
            return deny(reason, "codex-spawn-escalation-override-denied", Some(role), model_param, None);
        }
        return allow("codex-spawn-marker", Some(role), None, None);
    }

    // Read-only roles cannot be safely enforced via native spawn_agent
    if is_read_only_role(&role) {
        let reason = format!(
            "bee-model-guard: native Codex spawn_agent cannot enforce read-only filesystem restrictions \
for role \"{role}\" (current spawn schema carries no sandbox field).\n\
FIX: use prepare to obtain a CLI read-only sandbox dispatch (\"codex exec --sandbox read-only --ephemeral\"), \
or run via herding/CLI if configured."
        );
        return deny(reason, "codex-spawn-read-only-unenforceable", Some(role), model_param, None);
    }

    let resolved = resolve_tier(models, &role, "codex", GUARD_PURPOSE);
    match resolved {
        Resolved::Herding { .. } => {
            let reason = format!(
                "bee-model-guard: role \"{role}\" resolves to a herding-executor pane, not a native spawn_agent.\n\
FIX: dispatch this role via `bee herding run` (or `bee dispatch prepare --runtime codex --role {role}`)."
            );
            deny(reason, "codex-spawn-herding-tier-denied", Some(role), model_param, None)
        }
        Resolved::Cli { .. } | Resolved::Refused { .. } => {
            let reason = format!(
                "bee-model-guard: role \"{role}\" resolves to a cli executor, not a native spawn_agent.\n\
FIX: execute the configured CLI command directly."
            );
            deny(reason, "codex-spawn-cli-tier-denied", Some(role), model_param, None)
        }
        Resolved::Budget => {
            if let Some(param) = &model_param {
                let reason = format!(
                    "bee-model-guard: [bee-tier: {role}] resolves to no model name, but the dispatch carries model: \"{param}\". \
The marker would record one thing in dispatch.jsonl while the subagent actually runs on the param.\n\
FIX: drop the model param (the marker alone selects the tier), or drop the marker and declare the tier whose configured model equals the param you intended."
                );
                deny(reason, "param-on-nameless-tier", Some(role), model_param, None)
            } else if effort_param.is_some() {
                let reason = format!(
                    "bee-model-guard: [bee-tier: {role}] resolves to no model name, but the dispatch carries reasoning_effort.\n\
FIX: drop the reasoning_effort parameter."
                );
                deny(reason, "codex-spawn-effort-mismatch", Some(role), model_param, None)
            } else {
                allow("codex-spawn-marker", Some(role), None, None)
            }
        }
        Resolved::Model { model: ref cfg_model, effort: ref cfg_effort }
        | Resolved::Native { model: ref cfg_model, effort: ref cfg_effort, .. } => {
            match &model_param {
                None => {
                    let reason = format!(
                        "bee-model-guard: role \"{role}\" requires configured model \"{cfg_model}\", but spawn_agent carries no model parameter (which would silently inherit a different parent model).\n\
FIX: specify model: \"{cfg_model}\" in spawn_agent."
                    );
                    return deny(reason, "codex-spawn-model-mismatch", Some(role), None, None);
                }
                Some(m) if m != cfg_model => {
                    let reason = format!(
                        "bee-model-guard: spawn_agent model: \"{m}\" does not match configured model \"{cfg_model}\" for role \"{role}\".\n\
FIX: set model: \"{cfg_model}\"."
                    );
                    return deny(reason, "codex-spawn-model-mismatch", Some(role), model_param, None);
                }
                _ => {}
            }

            let choice = door_effort(root, &markers, &resolved);
            let expected = choice.as_ref().map_or_else(|| cfg_effort.clone(), |c| c.effort.clone());
            match (expected.as_deref(), effort_param.as_deref()) {
                (Some(expected), None) => {
                    let reason = format!(
                        "bee-model-guard: role \"{role}\" requires configured reasoning effort \"{expected}\", but spawn_agent carries no reasoning_effort parameter.\n\
FIX: specify reasoning_effort: \"{expected}\" in spawn_agent."
                    );
                    return deny(reason, "codex-spawn-effort-mismatch", Some(role), model_param, None);
                }
                (Some(expected), Some(actual)) if actual != expected => {
                    let reason = format!(
                        "bee-model-guard: spawn_agent reasoning_effort: \"{actual}\" does not match configured reasoning effort \"{expected}\" for role \"{role}\".\n\
FIX: set reasoning_effort: \"{expected}\"."
                    );
                    return deny(reason, "codex-spawn-effort-mismatch", Some(role), model_param, None);
                }
                (None, Some(actual)) => {
                    let reason = format!(
                        "bee-model-guard: role \"{role}\" has no configured reasoning effort, but spawn_agent carries reasoning_effort: \"{actual}\".\n\
FIX: omit the reasoning_effort parameter."
                    );
                    return deny(reason, "codex-spawn-effort-mismatch", Some(role), model_param, None);
                }
                _ => {}
            }
            Verdict { effort: choice, ..allow("codex-spawn-marker", Some(role), model_param, None) }
        }
        Resolved::Inherit => {
            if model_param.is_some() || effort_param.is_some() {
                let reason = format!(
                    "bee-model-guard: role \"{role}\" inherits the session model without overrides.\n\
FIX: omit model and reasoning_effort parameters."
                );
                deny(reason, "codex-spawn-escalation-override-denied", Some(role), model_param, None)
            } else {
                allow("codex-spawn-marker", Some(role), None, None)
            }
        }
    }
}

/// D1(d): the `--kind` a FIX message hands to `dispatch prepare` so it reads
/// the same slot the guard just resolved by role name.
///
/// DERIVED from `slot_for_kind` over `DISPATCH_KINDS`, never listed here
/// (model-role-split D2/D3, the same rule `known_roles` and the
/// herding-fallback loop already follow). The hand-written table this
/// replaces answered `reviewer` and `gather` and `None` for everything else,
/// which was already WRONG for `advisor`: `--kind advisor` resolves the
/// advisor slot and prepare handles every transport it can carry, yet the
/// FIX told the reader no `--kind` existed. A derived answer cannot go stale
/// when a kind's slot changes, and it cannot name a `--kind` that would
/// resolve a DIFFERENT slot than the one just refused.
///
/// `cell` is skipped: it is not a door a reader can walk through from a
/// refusal (it requires an already-claimed cell id and a worker name), and it
/// shares `gather`'s slot, so skipping it costs no coverage.
///
/// `None` means this role has no `--kind` at all — and under D3 it never
/// will, because a job role is not published as a dispatch kind. A FIX for
/// such a role names the refused slot's OWN transport, and says nothing about
/// a `--kind` that is not coming.
///
/// gather-reads-the-read-slot D1/D8: the match is against the kind's whole
/// ordered list, never its head alone. `--kind gather` resolves
/// `[read, generation]`, so both names answer `gather` — a head-only match
/// would have left `generation` with no door the day the gather kind moved.
/// `generation` sits in the reviewer list too; `DISPATCH_KINDS` order (`cell`
/// filtered, then `gather` before `reviewer`) is what makes it answer
/// `gather`, and the test pins that order. `extraction` is in no list and
/// still answers `None`.
fn dispatch_kind_for_role(role: &str) -> Option<&'static str> {
    crate::verbs::drivers::DISPATCH_KINDS
        .into_iter()
        .filter(|kind| *kind != "cell")
        .find(|kind| {
            crate::verbs::drivers::slot_for_kind(kind)
                .is_some_and(|slot| crate::verbs::drivers::tier_role_list(slot).contains(&role))
        })
}

fn evaluate_claude_dispatch(
    root: Option<&Path>,
    tool_input: &Value,
    models: &Map<String, Value>,
    session_id: Option<&str>,
) -> Verdict {
    let mut verdict = evaluate_claude_model(root, tool_input, models, session_id);
    let (Value::Object(obj), Some(t), false, Some(_)) =
        (tool_input, verdict.tier.clone(), verdict.deny, verdict.transport)
    else {
        return verdict;
    };
    let resolved = resolve_tier(models, &t, "claude", GUARD_PURPOSE);
    let Some(choice) = door_effort(root, &parse_claude_anchored_markers(obj), &resolved) else { return verdict };
    let param = obj.get("effort").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());
    if param != choice.effort.as_deref() {
        let mut fixed = match verdict.updated_input.take() {
            Some(Value::Object(map)) => map,
            _ => obj.clone(),
        };
        let carried = param.map_or_else(|| "no effort".to_string(), |p| format!("\"{p}\""));
        let note = match &choice.effort {
            Some(e) => {
                fixed.insert("effort".into(), Value::String(e.clone()));
                format!("[bee-tier: {t}] expects effort \"{e}\", dispatch carried {carried} → \"{e}\" (D4: the door picks effort)")
            }
            None => {
                fixed.remove("effort");
                format!("[bee-tier: {t}] expects no effort, dispatch carried {carried} → removed (D4: the door picks effort)")
            }
        };
        if verdict.notes.is_empty() {
            verdict.transport = Some("effort-param-repaired");
        }
        verdict.notes.push(note);
        verdict.updated_input = Some(Value::Object(fixed));
    }
    verdict.effort = Some(choice);
    verdict
}

const ROLE_BRIEF_NOUNS: [&str; 7] = ["forager", "scout", "guard", "elder", "comb", "execution", "peer"];

const ROLE_BRIEF_REASON: &str = "bee-model-guard: this Agent prompt holds a bee role brief (a line starting \"You are a bee <role>\") but carries no [bee-tier: ...] marker, so it was not built by `bee dispatch prepare`. A hand-assembled dispatch of a bee brief is refused.\n\
FIX: run `bee dispatch prepare` and run the exact tool and payload it returns.";

fn role_brief_guard_enabled(root: Option<&Path>) -> bool {
    let Some(root) = root else { return true };
    let config = read_config_raw(root);
    !matches!(
        config.get("guards").and_then(|g| g.get("role_brief_guard")),
        Some(Value::String(s)) if s == "off"
    )
}

fn prompt_has_role_brief(obj: &Map<String, Value>) -> bool {
    let Some(prompt) = obj.get("prompt").and_then(Value::as_str) else { return false };
    prompt.lines().any(|line| {
        line.trim_start()
            .strip_prefix("You are a bee ")
            .is_some_and(|rest| {
                let word = rest.split(|c: char| !c.is_ascii_alphanumeric()).next().unwrap_or("");
                ROLE_BRIEF_NOUNS.contains(&word)
            })
    })
}

fn stored_cell_ids(main_root: &Path) -> BTreeSet<String> {
    let cells_dir = crate::verbs::cells::cells_dir(main_root);
    let mut dirs = vec![cells_dir.clone()];
    if let Ok(entries) = std::fs::read_dir(cells_dir.join(crate::verbs::cells::ARCHIVE_DIR_NAME)) {
        dirs.extend(entries.flatten().map(|entry| entry.path()));
    }
    dirs.iter()
        .filter_map(|dir| std::fs::read_dir(dir).ok())
        .flat_map(|entries| entries.flatten())
        .filter_map(|entry| entry.file_name().to_str()?.strip_suffix(".json").map(String::from))
        .collect()
}

fn names_stored_cell(main_root: &Path, obj: &Map<String, Value>) -> bool {
    let ids = stored_cell_ids(main_root);
    ["description", "prompt"]
        .iter()
        .filter_map(|field| obj.get(*field).and_then(Value::as_str))
        .flat_map(|text| text.split(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))))
        .map(|word| word.trim_matches(['.', '_', '-']))
        .any(|word| ids.contains(word.strip_suffix(".json").unwrap_or(word)))
}

fn bare_call_is_cell_work(root: &Path, obj: &Map<String, Value>, session_id: Option<&str>) -> bool {
    let main_root = store_main_root(root);
    let pipeline = crate::hooks::session_preamble::resolve_pipeline(&main_root, session_id);
    let planned = pipeline
        .record
        .get("feature")
        .and_then(Value::as_str)
        .is_some_and(|feature| crate::verbs::state_group::get_approved_role_plan(&main_root, feature).is_some());
    planned || names_stored_cell(&main_root, obj)
}

fn default_for_bare_call(
    root: Option<&Path>,
    obj: &Map<String, Value>,
    models: &Map<String, Value>,
    subagent_type: Option<&str>,
    session_id: Option<&str>,
) -> Option<Verdict> {
    let role = match subagent_type.filter(|t| !t.is_empty()) {
        Some("Explore" | "Plan" | "web-fetch") => "read",
        None | Some("general-purpose" | "claude") => {
            if root.is_some_and(|root| bare_call_is_cell_work(root, obj, session_id)) {
                return None;
            }
            "generation"
        }
        Some(_) => return None,
    };
    let Resolved::Model { model, .. } = resolve_tier(models, role, "claude", GUARD_PURPOSE) else {
        return None;
    };
    if model.trim().is_empty() {
        return None;
    }
    let kinds = crate::verbs::drivers::DISPATCH_KINDS.join("|");
    let note = format!(
        "no role, no model and no bee agent named → model: \"{model}\" picked by default (the {role} role). \
To choose the role yourself, run \".bee/bin/bee dispatch prepare --runtime claude --kind <{kinds}> --json\""
    );
    Some(repair(
        "bare-default-picked",
        Some(role.to_string()),
        Some(model.clone()),
        subagent_type.map(String::from),
        with_field(obj, "model", Value::String(model)),
        note,
    ))
}

fn evaluate_claude_model(
    root: Option<&Path>,
    tool_input: &Value,
    models: &Map<String, Value>,
    session_id: Option<&str>,
) -> Verdict {
    let Value::Object(obj) = tool_input else { return no_opinion() };

    let model_param: Option<String> = obj
        .get("model")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from);
    let subagent_type: Option<String> =
        obj.get("subagent_type").and_then(Value::as_str).map(String::from);

    // model-role-split D2: the marker is parsed for SHAPE, then classified
    // against what this runtime can resolve. A well-formed marker naming a
    // role nothing configures refuses HERE, before any other branch — the
    // declared role is wrong whatever else the dispatch carries, and letting
    // it read as "no marker" (what the deleted CLAUDE_TIERS list did) would
    // hand a typo the bare-dispatch answer, or worse, let a pinned
    // subagent_type rescue it silently.
    let tier: Option<String> = match marker_tier(obj, models) {
        Some(Marker::Unconfigured(name)) => {
            let reason = unconfigured_role_reason(&name, models, "claude");
            return deny(
                reason,
                "role-not-configured",
                Some(name),
                model_param,
                subagent_type,
            );
        }
        Some(Marker::Role(role)) => Some(role),
        None => None,
    };

    let markers = parse_claude_anchored_markers(obj);
    let declared_role = tier.as_deref().or_else(|| subagent_type.as_deref().and_then(role_for_pinned_type));
    if let Err((reason, transport)) = evaluate_semantic_role_routing(root, "claude", &markers, declared_role) {
        return deny(reason, transport, tier, model_param, subagent_type);
    }

    if markers.tier.is_none()
        && role_brief_guard_enabled(root)
        && prompt_has_role_brief(obj)
    {
        return deny(
            ROLE_BRIEF_REASON.to_string(),
            "role-brief-without-prepare",
            None,
            model_param,
            subagent_type,
        );
    }

    if tier.is_some()
        && let Some(old) = subagent_type.as_deref()
            && let Some(new_name) = retired_agent_replacement(old) {
                let reason = format!("subagent_type \"{old}\" was renamed to \"{new_name}\"");
                return deny(
                    reason,
                    "retired-agent-type",
                    tier,
                    model_param,
                    subagent_type,
                );
            }

    // (0) Pinned-type rule (W3, AO5/AO10/AO11) — REPAIRED, not refused. The
    // tier is already stated; which agent file carries it is a lookup the
    // guard owns outright, so making the caller re-issue the dispatch to
    // supply it buys nothing but a round trip and a chance to guess again.
    if let Some(t) = &tier {
        // Two agents, one role: the guard cannot tell a gather from a cell
        // execution by the role alone, and guessing picked the read-only one
        // for years — an execution dispatch that could never write. The
        // caller says which; that is one word.
        //
        // DERIVED, never named. This condition read `t == "generation"`, and
        // `generation` is the HISTORICAL spelling: every freshly onboarded
        // host configures `code`, which aliases onto the same job, so
        // `[bee-tier: code]` walked past the check and the branch below
        // repaired it onto `bee-forager` — the read-only agent — and the
        // execution dispatch died later at the write guard with the audit
        // line naming an agent that never ran. The ambiguity is a property of
        // the TABLE ("more than one rendered agent serves this job"), so the
        // guard asks the table. A new alias, or a second agent rendered for a
        // role that has one today, is then covered by construction.
        let agents = crate::verbs::drivers::agents_for_role(t);
        if agents.len() > 1 && subagent_type.as_deref() == Some("general-purpose") {
            // The FIX tail is DERIVED from the same `agents` the condition
            // above is, for the same reason the condition stopped being keyed
            // on the literal `"generation"`: it used to spell out the
            // bee-worker/bee-forager pair by hand under a condition that no
            // longer names them, so a second ambiguous role — a third agent
            // rendered for this one, or a new role with two of its own —
            // would have been told to name a pair that does not serve it.
            let choices = agents
                .iter()
                .map(|a| match crate::verbs::drivers::agent_job_summary(a) {
                    Some(job) => format!("subagent_type \"{a}\" {job}"),
                    None => format!("subagent_type \"{a}\""),
                })
                .collect::<Vec<_>>()
                .join("; ");
            let reason = format!(
                "bee-model-guard: [bee-tier: {t}] dispatched with subagent_type \
\"general-purpose\", and the {t} role carries {} rendered agents ({}) — the guard will \
not guess which.\n\
FIX: name the one you mean. {choices}.",
                agents.len(),
                agents.join(", ")
            );
            return deny(
                reason,
                "generic-type-denied",
                tier.clone(),
                model_param,
                subagent_type,
            );
        }
        // D2: only a role that HAS a rendered agent is repaired onto it.
        // Every other configured role (`advisor`, and any job name the
        // operator invents) has no agent file to name, so the dispatch falls
        // through to the branches below, where the marker either agrees with
        // the model param or stands alone as the budget declaration.
        let is_advisor_seat = markers.kind.as_deref() == Some("advisor")
            && crate::verbs::drivers::SEAT_ROLES.contains(&t.as_str());
        let pinned = pinned_type_for(t).or(if is_advisor_seat { Some("bee-elder") } else { None });
        if let (false, Some("general-purpose"), Some(pinned)) =
            (t == "ceiling", subagent_type.as_deref(), pinned)
        {
            let note = format!(
                "[bee-tier: {t}] dispatched with subagent_type \"general-purpose\" → \"{pinned}\" \
(general-purpose carries no tier identity and would run under the runtime default, \
not the rendered bee agent for this tier)"
            );
            return repair(
                "generic-type-repaired",
                tier.clone(),
                model_param,
                Some(pinned.to_string()),
                with_field(obj, "subagent_type", Value::String(pinned.to_string())),
                note,
            );
        }
    }

    // (1) Marker + model param — AO5 strict equality.
    if let (Some(t), Some(param)) = (&tier, &model_param) {
        // GUARD_PURPOSE: an Agent/Task dispatch is a cell-execution-shaped
        // subagent, never a cli process — the cli slot must refuse here.
        let resolved = resolve_tier(models, t, "claude", GUARD_PURPOSE);
        if let Resolved::Model { model: resolved_model, .. } = &resolved {
            if param == resolved_model {
                return allow("model-param", tier, model_param, subagent_type);
            }
            // The tier and the param disagree — and AO5 already settled who
            // wins: config is the authority, the model does not get a vote.
            // With the winner named in advance there is nothing left to ask,
            // so the param is rewritten to the tier's model rather than
            // bounced back for the caller to guess a second time.
            let note = format!(
                "[bee-tier: {t}] resolves to \"{resolved_model}\", dispatch carried \
model: \"{param}\" → \"{resolved_model}\" (AO5: config is the authority)"
            );
            return repair(
                "param-tier-repaired",
                tier.clone(),
                Some(resolved_model.clone()),
                subagent_type,
                with_field(obj, "model", Value::String(resolved_model.clone())),
                note,
            );
        }
        let cli_note =
            if matches!(resolved, Resolved::Refused { .. }) { " (the slot is a cli executor)" } else { "" };
        // param-on-nameless-tier nit (round 2): the first two options both
        // demand a second dispatch attempt before the caller reaches a
        // working door. Naming the resolving verb directly closes that gap
        // in the same message, using the same Option-aware helper the
        // tier-transport denials below use.
        // The clause is appended ONLY when there is a remedy to name — a
        // resolving --kind, or a slot-own transport (herding-exec, or the
        // configured cli command on stdin). A tier that resolves to the
        // session model (ceiling, and anything else that resolves to
        // Resolved::Inherit) has no remedy to name — appending "or" with
        // nothing after it reads as a dangling clause, so the message ends
        // at "you intended." instead, exactly as it did before dod-1.
        let door: Option<String> = match dispatch_kind_for_role(t) {
            Some(kind) => Some(format!(
                "run \".bee/bin/bee dispatch prepare --runtime claude --kind {kind} \
--role {t} --json\" for the {t} role's own transport"
            )),
            None => match resolved {
                Resolved::Herding { .. } => Some(format!(
                    "run \".bee/bin/bee herding run --task-file - --json\" directly with the \
prompt on stdin — the {t} role's own transport"
                )),
                Resolved::Refused { .. } => Some(format!(
                    "run the configured command verbatim with the prompt on stdin — the {t} \
role's own transport"
                )),
                _ => None,
            },
        };
        let reason = match &door {
            Some(door) => format!(
                "bee-model-guard: [bee-tier: {t}] resolves to no model name{cli_note}\
, but the dispatch carries model: \"{param}\". The marker would record one \
thing in dispatch.jsonl while the subagent actually runs on the param.\n\
FIX: drop the model param (the marker alone selects the tier), or drop the marker \
and declare the tier whose configured model equals the param you intended; or {door}."
            ),
            None => format!(
                "bee-model-guard: [bee-tier: {t}] resolves to no model name{cli_note}\
, but the dispatch carries model: \"{param}\". The marker would record one \
thing in dispatch.jsonl while the subagent actually runs on the param.\n\
FIX: drop the model param (the marker alone selects the tier), or drop the marker \
and declare the tier whose configured model equals the param you intended."
            ),
        };
        return deny(reason, "param-on-nameless-tier", tier, model_param, subagent_type);
    }

    // (2) Model param, no marker — B5 membership against configured tier slots.
    if let Some(param) = &model_param {
        let member_set = configured_model_set(models);
        if member_set.is_empty() || member_set.contains(param) {
            return allow("model-param", None, model_param, subagent_type);
        }
        let configured = member_set.iter().cloned().collect::<Vec<_>>().join(", ");
        let reason = format!(
            "bee-model-guard: model: \"{param}\" is not a model configured for any claude \
tier — a param outside config selects an unaudited model and, for an up-dispatch, \
hides ceiling scarcity (AO5/B5: config is the sole authority; there is no hardcoded \
allowlist).\n\
FIX: use one of the configured models ({configured}); or, for a session-model \
dispatch, add [bee-tier: ceiling] (ceiling = the session model) to the \
prompt/description; or add this model to a configured tier slot in .bee/config.json."
        );
        return deny(reason, "param-not-configured", None, model_param, subagent_type);
    }

    // (3) Marker, no param — B4(1)/W10.
    if let Some(t) = &tier {
        // GUARD_PURPOSE: same cell-execution purpose as branch (1).
        let resolved = resolve_tier(models, t, "claude", GUARD_PURPOSE);
        if matches!(resolved, Resolved::Refused { .. }) {
            let fix = match dispatch_kind_for_role(t) {
                Some(kind) => format!(
                    "FIX: run \".bee/bin/bee dispatch prepare --runtime claude --kind {kind} \
--role {t} --json\" — it \
reads .bee/config.json for this slot and returns the tool and exact payload to run \
(here, a Bash call running the configured command verbatim with the prompt on \
stdin). Do not attach a model param; the cli command names its own model."
                ),
                None => format!(
                    "FIX: run the {t} role's cli slot directly — a Bash call running the \
configured command verbatim with the prompt on stdin. Do not attach a model param; \
the cli command names its own model."
                ),
            };
            let reason = format!(
                "bee-model-guard: [bee-tier: {t}] resolves to a cli executor, which an \
in-family Agent/Task subagent cannot be — a cli tier runs as an external process, \
not a spawned subagent.\n\
{fix}"
            );
            return deny(reason, "cli-tier-denied", tier, None, subagent_type);
        }
        if matches!(resolved, Resolved::Herding { .. }) {
            // herding-tier D5: mirror of the cli-tier-denied wording just
            // above — an Agent/Task subagent cannot BE the pane a herding
            // slot spawns.
            let fix = match dispatch_kind_for_role(t) {
                Some(kind) => format!(
                    "FIX: run \".bee/bin/bee dispatch prepare --runtime claude --kind {kind} \
--role {t} --json\" — it \
reads .bee/config.json for this slot and returns the tool and exact payload to run \
(here, a Bash call running \".bee/bin/bee herding run --task-file - --json\", plus \
--cwd for a granted worktree, with the prompt on stdin). Do not attach a model \
param; the herding worker names its own model."
                ),
                None => format!(
                    "FIX: run the {t} role's herding slot directly — a Bash call running \
\".bee/bin/bee herding run --task-file - --json\" (plus --cwd for a granted \
worktree) with the prompt on stdin. Do not attach a model param; the herding worker \
names its own model."
                ),
            };
            let reason = format!(
                "bee-model-guard: [bee-tier: {t}] resolves to a herding-executor pane, which \
an in-family Agent/Task subagent cannot be — a herding tier runs one bee-ignorant \
external agent in its own pane, not a spawned subagent.\n\
{fix}"
            );
            return deny(reason, "herding-tier-denied", tier, None, subagent_type);
        }
        return allow("marker", tier, None, subagent_type);
    }

    // (3b) No marker, no param — but the dispatch NAMES a rendered bee agent,
    // and that agent was generated from one tier's configured model. The tier
    // is therefore already declared, in the field that decides which agent
    // actually runs. Reading it here is what turns the single most common
    // into no event at all. Purely additive: it can only fire where the guard
    // used to have nothing to go on, so no dispatch that passes today changes
    // its verdict.
    if let Some(t) = subagent_type.as_deref().and_then(role_for_pinned_type) {
        // GUARD_PURPOSE: same cell-execution purpose as branch (1).
        let resolved = resolve_tier(models, t, "claude", GUARD_PURPOSE);
        if matches!(resolved, Resolved::Refused { .. }) {
            let fix = match dispatch_kind_for_role(t) {
                Some(kind) => format!(
                    "FIX: run \".bee/bin/bee dispatch prepare --runtime claude --kind {kind} \
--role {t} --json\" (it \
reads .bee/config.json and returns the tool and exact payload — here, a Bash call \
running the configured command verbatim with the prompt on stdin), or name a role \
whose slot is a model."
                ),
                None => format!(
                    "FIX: run the {t} role's cli slot directly (a Bash call running the \
configured command verbatim with the prompt on stdin), or name a role whose slot is \
a model."
                ),
            };
            let reason = format!(
                "bee-model-guard: subagent_type \"{}\" stands for the {t} tier, which resolves \
to a cli executor — an in-family Agent/Task subagent cannot be an external process.\n\
{fix}",
                subagent_type.as_deref().unwrap_or_default()
            );
            return deny(reason, "cli-tier-denied", Some(t.to_string()), None, subagent_type);
        }
        if matches!(resolved, Resolved::Herding { .. }) {
            // herding-tier D5: same mirror as the marker-only branch above,
            // reached here when the pinned subagent_type itself implies the
            // tier instead of an explicit marker.
            let fix = match dispatch_kind_for_role(t) {
                Some(kind) => format!(
                    "FIX: run \".bee/bin/bee dispatch prepare --runtime claude --kind {kind} \
--role {t} --json\" (it \
reads .bee/config.json and returns the tool and exact payload — here, a Bash call \
running \".bee/bin/bee herding run --task-file - --json\" with the prompt on stdin), \
or name a role whose slot is a model."
                ),
                None => format!(
                    "FIX: run the {t} role's herding slot directly (a Bash call running \
\".bee/bin/bee herding run --task-file - --json\" with the prompt on stdin), or name \
a role whose slot is a model."
                ),
            };
            let reason = format!(
                "bee-model-guard: subagent_type \"{}\" stands for the {t} tier, which resolves \
to a herding-executor pane — an in-family Agent/Task subagent cannot be an external \
pane worker.\n\
{fix}",
                subagent_type.as_deref().unwrap_or_default()
            );
            return deny(reason, "herding-tier-denied", Some(t.to_string()), None, subagent_type);
        }
        return allow("pinned-type", Some(t.to_string()), None, subagent_type);
    }

    if let Some(verdict) =
        default_for_bare_call(root, obj, models, subagent_type.as_deref(), session_id)
    {
        return verdict;
    }

    // (4) Bare — deny; resolve the generation slot for the FIX.
    // GUARD_PURPOSE: the FIX text names the generation slot's own transport,
    // so it must read the slot exactly as the branches above refuse it.
    let gen_resolved = resolve_tier(models, "generation", "claude", GUARD_PURPOSE);
    // D2: the role names this FIX offers are the CONFIGURED ones, read at the
    // moment of the refusal — naming a fixed three here would send a caller
    // whose config carries other roles to a shorter list than bee accepts.
    let roles = role_list(models, "claude");
    // gather-reads-the-read-slot D7: the ONE door leads. This FIX is the text
    // the caller in the reported failure read, and it used to teach
    // hand-naming as the FIRST move — the exact habit D5 exists to unteach.
    // The rendered-agent sentence that follows is DERIVED from `ROLE_AGENTS`
    // and described by `agent_job_summary` (keyed on the agent, so it cannot
    // drift): the retyped `bee-forager = generation` pairs went stale the day
    // the gather kind changed slots, and a pair a reader copies is a pair
    // that outranks the door.
    let kinds = crate::verbs::drivers::DISPATCH_KINDS.join("|");
    let door = format!(
        "run \".bee/bin/bee dispatch prepare --runtime claude --kind <{kinds}> --json\" — it \
reads .bee/config.json and returns the tool and exact payload to run"
    );
    let agents = {
        let mut named: Vec<&str> = Vec::new();
        for (_, agent) in crate::verbs::drivers::ROLE_AGENTS {
            if !named.contains(&agent) {
                named.push(agent);
            }
        }
        named
            .iter()
            .map(|a| match crate::verbs::drivers::agent_job_summary(a) {
                Some(job) => format!("{a} {job}"),
                None => (*a).to_string(),
            })
            .collect::<Vec<_>>()
            .join("; ")
    };
    let bare_fix = if let Resolved::Model { model: gen_model, .. } = &gen_resolved {
        format!(
            "FIX: {door}. Otherwise name one of bee's rendered agents in subagent_type \
({agents}) — that alone declares the role; or pass model: \"{gen_model}\" for the \
generation role, or open the prompt/description with [bee-tier: ceiling] (or any \
configured role: {roles})."
        )
    } else {
        let slot_kind = match gen_resolved {
            Resolved::Herding { .. } => "a herding executor",
            Resolved::Refused { .. } => "a cli executor",
            _ => "unconfigured",
        };
        format!(
            "FIX: {door} — the generation role is {slot_kind}, so what comes back is a Bash \
call (either the configured cli command or a herding-pane invocation) rather than a \
model param. Otherwise name one of bee's rendered agents in subagent_type \
({agents}) — that alone declares the role; or open the prompt/description with \
[bee-tier: ceiling] (or any configured role: {roles})."
        )
    };
    let rename_line = subagent_type
        .as_deref()
        .and_then(retired_agent_replacement)
        .map(|new_name| {
            let old = subagent_type.as_deref().unwrap();
            format!("subagent_type \"{old}\" was renamed to \"{new_name}\"\n")
        })
        .unwrap_or_default();
    let reason = format!(
        "{rename_line}bee-model-guard: every Agent/Task dispatch needs an explicit role — a rendered \
bee agent type, a `model` param, or a `[bee-tier: <role>]` marker opening the \
prompt/description (decision 0023). A bare dispatch would silently inherit the most \
expensive session model.\n{bare_fix}"
    );
    deny(reason, "bare-denied", None, None, subagent_type)
}

// ─── dispatch economics (g22-2) ─────────────────────────────────────────────

fn derive_dispatch_economics(
    cfg: &Value,
    models: &Map<String, Value>,
    is_codex_spawn: bool,
    verdict: &Verdict,
) -> Option<Map<String, Value>> {
    let channel = if is_codex_spawn { "codex-native" } else { "claude-agent" };
    let runtime = if is_codex_spawn { "codex" } else { "claude" };
    // GUARD_PURPOSE — the one genuinely ambiguous site: this line is driven
    // by a [bee-tier] marker on a claude Task, which may be a cell execution
    // or a gather, and the marker does not say which. Resolved either way
    // yields the SAME audit value (a cli slot resolves to Resolved::Refused
    // under "cell" and to Resolved::Cli under a gather purpose, and neither
    // names a model), so the choice is free of behavior. It is made "cell"
    // for one reason: the audit line must record the model the verdict above
    // was reached on, and every verdict branch resolved with GUARD_PURPOSE.
    let resolved = verdict.tier.as_ref().map(|t| resolve_tier(models, t, runtime, GUARD_PURPOSE));
    let resolved_model = resolved.as_ref().and_then(resolved_model_name);
    let param_model = verdict.model.as_deref();

    let declared = resolved.as_ref().and_then(|r| match r {
        Resolved::Herding { .. } | Resolved::Cli { .. } => declared_model_for(cfg, r, runtime),
        _ => None,
    });

    let enforcement = if is_codex_spawn {
        if param_model.is_some() {
            "native-model-param"
        } else {
            "prompt-budget"
        }
    } else if param_model.is_some() {
        "model-param"
    } else {
        "prompt-budget"
    };
    let (effective_model, effective_status) = if is_codex_spawn {
        if param_model.is_some() {
            (None, "native-requested")
        } else {
            (None, "inherited-or-unknown")
        }
    } else if let Some(p) = param_model {
        (Some(p), "pinned")
    } else if declared.is_some() {
        (None, "declared")
    } else {
        (None, "unverified")
    };
    let requested_model = param_model.or(declared.as_deref()).or(resolved_model);

    let str_or_null = |v: Option<&str>| v.map_or(Value::Null, |s| Value::String(s.to_string()));
    let mut out = Map::new();
    out.insert("logical_tier".into(), str_or_null(verdict.tier.as_deref()));
    out.insert("requested_model".into(), str_or_null(requested_model));
    out.insert("effective_model".into(), str_or_null(effective_model));
    out.insert("effective_model_status".into(), Value::String(effective_status.to_string()));
    out.insert("channel".into(), Value::String(channel.to_string()));
    out.insert("enforcement".into(), Value::String(enforcement.to_string()));
    let effort = verdict.effort.as_ref();
    let text = |v: Option<&String>| v.map_or(Value::Null, |s| Value::String(s.clone()));
    out.insert("effort".into(), text(effort.and_then(|c| c.effort.as_ref())));
    out.insert("effort_base".into(), text(effort.and_then(|c| c.base.as_ref())));
    out.insert("effort_step".into(), Value::from(effort.map_or(0, |c| c.step)));
    out.insert("effort_reason".into(), Value::String(effort.map_or("none", |c| c.reason.as_str()).to_string()));
    Some(out)
}

// ─── dispatch-label chokepoint (dispatch-label-chokepoint dlc-2) ───────────
//
// Every Agent/Task/spawn_agent dispatch passes this hook, including one
// typed by hand that never called `prepare` — the exact case a fix inside
// `prepare` can never reach. When the dispatch names a cell (the worker
// prompt/message carries a line "Assigned cell id: <id>") and the label
// field does not already carry that cell's title, the label is rewritten to
// `<id>: <title>` — the same form `prepare` emits for kind=="cell" — and the
// rewrite rides the same repair_stdout announcement every other repair here
// uses.
//
// REPAIR, NEVER REFUSE (ask-guard-autofix D1/D2): a label is not worth
// losing a dispatch over. Every resolution failure — no cell id in the
// prompt/message, no cell record at the active or archived path, an
// unreadable or unparseable record, a missing or blank title — returns
// `None` and the payload passes through untouched and silent; no branch
// here can produce a deny or an error.

/// `<label field>` for Agent/Task is `description`; for codex spawn_agent it
/// is `task_name`. The cell id is read from `prompt` (Agent/Task) or
/// `message` (spawn_agent) — the field that carries the worker's full
/// dispatch text.
fn repair_dispatch_label(root: &Path, is_codex_spawn: bool, tool_input: &Value) -> Option<(Value, String)> {
    let Value::Object(obj) = tool_input else { return None };
    let search_field = if is_codex_spawn { "message" } else { "prompt" };
    let text = obj.get(search_field).and_then(Value::as_str)?;
    let cell_id = extract_assigned_cell_id(text)?;
    let title = read_cell_title(root, &cell_id)?;
    if title.is_empty() {
        return None;
    }
    let prepared = format!("{cell_id}: {title}");
    let label_field = if is_codex_spawn { "task_name" } else { "description" };
    let current = obj.get(label_field).and_then(Value::as_str).unwrap_or("");
    if current.contains(title.as_str()) {
        return None; // already carries the title — byte-identical, nothing to do
    }
    let note = format!("dispatch label rewritten to \"{prepared}\" — it did not name what cell {cell_id} does");
    Some((with_field(obj, label_field, Value::String(prepared)), note))
}

/// The one line every worker prompt/message carries: "Assigned cell id:
/// <id>". First matching line, exact prefix, trimmed. No such line, or a
/// blank id, is a dispatch naming no cell — None, and the caller leaves the
/// label alone.
fn extract_assigned_cell_id(text: &str) -> Option<String> {
    for line in text.lines() {
        if let Some(rest) = line.trim().strip_prefix("Assigned cell id:") {
            let id = rest.trim();
            if !id.is_empty() && cell_id_looks_safe(id) {
                return Some(id.to_string());
            }
        }
    }
    None
}

/// The shape lib/cells.mjs ID_PATTERN enforces — guards the path joins in
/// [`read_cell_title`] against a `..` or path-separator segment riding in on
/// hand-typed text. Anything outside the shape fails resolution silently
/// rather than erroring.
fn cell_id_looks_safe(id: &str) -> bool {
    let mut chars = id.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphanumeric() => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

/// `.bee/cells/<id>.json`, falling back to every `.bee/cells/archive/*/`
/// directory the cells store uses (lib/cells.mjs readCell) — the same shape
/// as the cells store's own read, kept local so this hot-path hook stays
/// native and self-contained. Missing, corrupt, or unparseable all read as
/// absent — no warning: this repair only ever adds a label, never a message
/// about why it could not.
fn read_cell_title(root: &Path, id: &str) -> Option<String> {
    let cells_dir = root.join(".bee").join("cells");
    let read = |file: &Path| -> Option<Value> {
        match read_json(file) {
            ReadJson::Parsed(v) => Some(v),
            ReadJson::Missing | ReadJson::Corrupt => None,
        }
    };
    let title_of = |v: &Value| v.get("title").and_then(Value::as_str).map(str::to_string);
    if let Some(v) = read(&cells_dir.join(format!("{id}.json"))) {
        return title_of(&v);
    }
    let entries = std::fs::read_dir(cells_dir.join("archive")).ok()?;
    for entry in entries.flatten() {
        if !entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            continue;
        }
        if let Some(v) = read(&entry.path().join(format!("{id}.json"))) {
            return title_of(&v);
        }
    }
    None
}

// ─── audit logs ─────────────────────────────────────────────────────────────

fn log_dispatch(
    root: &Path,
    tool_name: &str,
    tool_input: &Map<String, Value>,
    transport: &str,
    verdict: &Verdict,
    economics: Option<&Map<String, Value>>,
) {
    // Fail-open: any fs failure is swallowed — auditing never blocks a dispatch.
    let logs_dir = root.join(".bee").join("logs");
    if std::fs::create_dir_all(&logs_dir).is_err() {
        return;
    }
    let description = tool_input
        .get("description")
        .and_then(Value::as_str)
        .map(|d| truncate_chars_head(d, 120))
        .unwrap_or_default();
    let str_or_null = |v: Option<&str>| v.map_or(Value::Null, |s| Value::String(s.to_string()));
    let mut entry = Map::new();
    entry.insert("ts".into(), Value::String(now_iso()));
    entry.insert("tool".into(), Value::String(tool_name.to_string()));
    entry.insert("transport".into(), Value::String(transport.to_string()));
    entry.insert("model".into(), str_or_null(verdict.model.as_deref()));
    entry.insert("tier".into(), str_or_null(verdict.tier.as_deref()));
    entry.insert(
        "subagent_type".into(),
        str_or_null(tool_input.get("subagent_type").and_then(Value::as_str)),
    );
    entry.insert("description".into(), Value::String(description));
    if let Some(econ) = economics {
        for (k, v) in econ {
            entry.insert(k.clone(), v.clone());
        }
    }
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(logs_dir.join("dispatch.jsonl"))
    {
        let _ = f.write_all(format!("{}\n", jsjson::stringify(&Value::Object(entry))).as_bytes());
    }
}

fn log_deny(root: &Path, tool_name: &str, tool_input: &Map<String, Value>) {
    let mut entry = Map::new();
    entry.insert("ts".into(), Value::String(now_iso()));
    entry.insert("hook".into(), Value::String(HOOK_NAME.to_string()));
    entry.insert("event".into(), Value::String("deny".to_string()));
    entry.insert("tool_name".into(), Value::String(tool_name.to_string()));
    entry.insert(
        "tool_input_keys".into(),
        Value::Array(tool_input.keys().map(|k| Value::String(k.clone())).collect()),
    );
    append_hook_log(root, &Value::Object(entry));
}

// ─── tests ──────────────────────────────────────────────────────────────────
