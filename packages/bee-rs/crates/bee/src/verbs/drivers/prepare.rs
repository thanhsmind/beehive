// dispatch prepare
//
// Split out of the single 4.9k-line verbs/drivers.rs. Code unchanged; only module placement and item visibility moved.
#![allow(unused_imports)]

use super::*;
use crate::fsutil::{ensure_dir, read_json, write_json_atomic, ReadJson};
use crate::jsjson;
use crate::roots::{resolve_store_root, Roots};
use crate::herding::{ceiling_seconds_at, transport_kind_at, TransportKind};
use crate::state::read_config_raw;
use crate::verbs::knowledge;
use crate::verbs::reservations::{
    finish, js_is_ws, parse_flags, prelude, pseudo_uuid_v4, truthy, FlagV, Flags, Out, Pre, R2,
};
use crate::verbs::{emit_no_root_error, emit_unsupported_root};
use crate::verbs::reservations::{
    release_reservations_for_agent, reserve_path_atomic, Err2, ReserveOutcome,
};
use serde_json::{Map, Number, Value};
use std::collections::HashSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::Instant;

#[cfg(test)]
pub(crate) static TEST_CWD_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

// ═══ dispatch prepare ══════════════════════════════════════════════════════

/// pi-stage-dispatch D6: `dispatch prepare` and `state advisor-ref
/// record|show` are served inside a GRANTED feature worktree against main's
/// store, where their records live. Every other door keeps the narrow
/// refusal. The second value is that worktree's root, when the command runs
/// in one.
pub(crate) fn resolve_root_serving_granted(cwd: &Path) -> (Roots, Option<PathBuf>) {
    match resolve_store_root(cwd) {
        Roots::Unsupported(crate::roots::Unsupported::GrantedWorktree { main_root }) => {
            let here = match crate::roots::resolve_store_root_worktree(cwd) {
                crate::roots::RootsWt::Go(r) => r.linked.map(|l| l.worktree_root),
                _ => None,
            };
            (Roots::Ordinary(main_root), here)
        }
        other => (other, None),
    }
}

/// `prelude` over `resolve_root_serving_granted` — the Ctx for the doors D6
/// serves from a granted worktree.
pub(crate) fn ctx_serving_granted(
    cmd: &'static str,
    use_json: bool,
    t0: Instant,
) -> Option<Result<crate::verbs::reservations::Ctx, ExitCode>> {
    let cwd = std::env::current_dir().ok()?;
    let (resolved, here) = resolve_root_serving_granted(&cwd);
    let root = match resolved {
        Roots::Ordinary(r) => {
            let served = here.is_some().then(|| r.clone());
            SERVED_CONTROL_ROOT.with(|s| *s.borrow_mut() = served);
            r
        }
        Roots::Unsupported(why) => return Some(Err(emit_unsupported_root(&cwd, cmd, use_json, t0, &why))),
        Roots::None => return Some(Err(emit_no_root_error(&cwd, cmd, use_json, t0))),
    };
    let drift = crate::registry::check_manifest_drift(&root);
    Some(Ok(crate::verbs::reservations::Ctx {
        root,
        cmd,
        use_json,
        t0,
        drift_changed: drift.manifest_changed,
        drift_hint: drift.hint,
    }))
}

thread_local! {
    pub(crate) static SERVED_CONTROL_ROOT: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

pub(crate) fn take_served_control_root() -> Option<PathBuf> {
    SERVED_CONTROL_ROOT.with(|s| s.borrow_mut().take())
}

pub(crate) fn is_serving_granted(cwd: &Path) -> Option<PathBuf> {
    match resolve_root_serving_granted(cwd) {
        (Roots::Ordinary(main_root), Some(_here)) => Some(main_root),
        _ => None,
    }
}

pub(crate) fn augment_served_output(
    result: &mut Value,
    text: &mut String,
    main_root: &Path,
) {
    if let Value::Object(map) = result {
        map.insert("control_root".to_string(), Value::String(main_root.display().to_string()));
    }
    if !text.starts_with("control plane: ") {
        *text = format!("control plane: {}\n{text}", main_root.display());
    }
}

pub(crate) fn finish_serving_granted(
    ctx: &crate::verbs::reservations::Ctx,
    mut out: crate::verbs::reservations::R2<crate::verbs::reservations::Out>,
    served_main: Option<&Path>,
) -> Option<ExitCode> {
    if let Some(main_root) = served_main
        && let Ok(crate::verbs::reservations::Out::Emit(ref mut result, ref mut text, _)) = out {
            augment_served_output(result, text, main_root);
        }
    crate::verbs::reservations::finish(ctx, out)
}


/// pi-stage-dispatch D7: a non-cell dispatch with no `--feature` and no bound
/// lane takes the feature of the granted worktree it runs in, so it runs
/// there. Main's `state.json` feature stays the last fallback, in the wire.
pub(crate) fn granted_worktree_feature(
    root: &Path,
    kind: &str,
    session_id: Option<&str>,
    worktree_root: Option<&Path>,
) -> Option<String> {
    let worktree_root = worktree_root.filter(|_| kind != "cell")?;
    let bound = crate::verbs::state_group::session_binding(session_id, root)
        .ok()
        .and_then(|(_sid, bound)| bound);
    if bound.is_some() {
        return None;
    }
    crate::verbs::status_full::read_worktree_feature(&worktree_root.to_string_lossy())
}

/// pi-support D5 (store: the pi belt's dispatch door): `pi` joins codex and
/// claude as a legal `--runtime`, resolving `team.pi` in the ONE config home
/// every other runtime reads. It is a HERDING-ONLY door — see
/// `pi_requires_herding_refusal` — because Pi ships no Agent/subagent tool
/// surface for a payload to name.
///
/// This constant is one of THREE gates a runtime name passes: the shape guard
/// reads the `runtime` enum in `generated/registry_payload.json` (declared for
/// `dispatch.prepare` AND `dispatch.wave`) BEFORE the handler runs, this list
/// gates the handlers themselves, and `devtools::render_projection_text_for`
/// carries the label arm. All three move together or the door half-opens.
pub(crate) const DISPATCH_RUNTIMES: [&str; 4] = ["codex", "claude", "pi", "agy"];

pub(crate) const DISPATCH_KINDS: [&str; 4] = ["cell", "gather", "reviewer", "advisor"];

/// provenance: dispatch-prepare.mjs slotForKind (the PURPOSE MAP, advisor A1).
///
/// D2 (decision 06e49368) — the second silent-resolve site, closed. This map
/// used to end in a catch-all `_ => "advisor"`, so ANY kind without its own
/// arm resolved the advisor slot. `kind` is enum-gated against
/// `DISPATCH_KINDS` (at the flag parse and again at `prepare_dispatch`'s
/// entry), so a typo could never reach it — the hazard was a kind added to
/// `DISPATCH_KINDS` later with no arm here, which would have routed that work
/// to the advisor model with nothing red to show for it. Every kind now names
/// its slot EXPLICITLY; an unhandled kind returns `None` and its caller
/// refuses (`unmapped_kind_refusal`).
///
/// gather-reads-the-read-slot D1 (decision 295f3d03) — `cell` and `gather` no
/// longer share one arm. A gather dispatched with no `--role` asks for the
/// READ job, which `tier_role_list("read")` walks as `[read, generation]`, so
/// a host that never configured a `read` key keeps its gathers on the
/// `generation` model byte for byte. `cell` keeps `generation` outright: a
/// cell execution writes, and no config describes the read slot that way.
pub(crate) fn slot_for_kind(kind: &str) -> Option<&'static str> {
    match kind {
        "cell" => Some("generation"),
        "gather" => Some("read"),
        "reviewer" => Some("review"),
        "advisor" => Some("advisor"),
        _ => None,
    }
}

/// The typed refusal a kind with no `slot_for_kind` arm earns: `{ok:false}`
/// naming its remedy, in the same shape as every other prepare refusal —
/// never a silent resolution onto some other consumer's model.
pub(crate) fn unmapped_kind_refusal(kind: &str) -> Value {
    let mut refusal = Map::new();
    refusal.insert("ok".into(), Value::Bool(false));
    refusal.insert("type".into(), Value::String("refused".into()));
    refusal.insert("reason".into(), Value::String("kind_slot_unmapped".into()));
    refusal.insert("kind".into(), Value::String(kind.to_string()));
    refusal.insert(
        "fix".into(),
        Value::String(format!(
            "dispatch kind \"{kind}\" has no slot mapping — add an explicit arm for it to slot_for_kind (verbs/drivers/prepare.rs) beside its DISPATCH_KINDS entry. An unmapped kind is refused, never resolved onto the advisor slot."
        )),
    );
    Value::Object(refusal)
}

/// The `reason` every pi-runtime refusal carries — ONE reason word, so a
/// caller at this door branches on one string rather than five.
pub(crate) const PI_HERDING_ONLY_REASON: &str = "pi_requires_herding";
pub(crate) const AGY_HERDING_ONLY_REASON: &str = "agy_requires_herding";

pub(crate) fn is_herding_only_runtime(runtime: &str) -> bool {
    matches!(runtime, "pi" | "agy")
}

pub(crate) fn herding_only_reason(runtime: &str) -> &'static str {
    if runtime == "agy" { AGY_HERDING_ONLY_REASON } else { PI_HERDING_ONLY_REASON }
}

/// pi-result-mailbox D6 — the `detached_delivery` instruction the pi herding
/// payload carries. It names the flag, the token to pass, and the one case
/// that must NOT carry it, because a detached pane's result reaches the
/// session through the drain or not at all.
/// pi-stage-dispatch D3: the hat wave's wall-clock budget, in seconds
/// (`bee-hive/references/gates-and-delegation.md` "Hat wave").
const HAT_WAVE_CEILING_SECONDS: u64 = 600;

pub(crate) const HERDING_DETACHED_DELIVERY_PI: &str = "One delivery path per job, never both. DETACHED (this command backgrounded, nothing waiting on its output): append --inbox-session \"$PI_SESSION_ID\" — the variable Pi's bash tool exports — before you run it. The flag writes a .bee/result-inbox/<session>/<job-id>.json marker before the pane splits, and the bee Pi drain injects the worker's result into this session once the pane closes. When $PI_SESSION_ID is empty, do not detach: run the command in the foreground and pass NO flag. On both paths the JSON summary is one line; the worker's full answer is the file at report_path — read that file.";

/// What a slot resolved to, in the words the refusal reports it under.
/// `Herding` never reaches here (it is the one resolution the pi door
/// serves); `Refused` arrives from the cli purpose gate, which on pi is a
/// cli slot either way.
pub(crate) fn pi_resolution_word(resolved: &Resolved, escalated: bool) -> &'static str {
    if escalated {
        return "escalation";
    }
    match resolved {
        Resolved::Inherit => "escalation",
        Resolved::Model { .. } => "model",
        Resolved::Native { .. } => "native",
        Resolved::Cli { .. } | Resolved::Refused { .. } => "cli",
        Resolved::Budget => "budget",
        Resolved::Herding { .. } => "herding",
    }
}

/// pi-support D5, at FULL width: on runtime `pi`, EVERY slot resolution that
/// is not `Resolved::Herding` is refused BY NAME.
///
/// Pi has no Agent tool and no `spawn_agent` (store `7f9c8518`: no native
/// subagents), so an Agent payload, a codex `spawn_agent` payload, a plain
/// `model` parameter or a bare cli command emitted for the pi runtime would
/// dispatch NOTHING while the envelope read as a successful dispatch. The
/// herding pane is the one transport Pi can actually take, so the door emits
/// the herding-exec payload or it refuses.
///
/// The escalation arm (`Resolved::Inherit` — an escalated cell, or an explicit
/// `--role ceiling`) carries its own remedy: there is no subagent to run on
/// the session model, so the escalated cell runs INLINE in the session. Every
/// other arm names the slot and the herding shape to configure.
pub(crate) fn requires_herding_refusal(
    runtime: &str,
    slot: &str,
    resolved: &Resolved,
    escalated: bool,
) -> Value {
    let resolution = pi_resolution_word(resolved, escalated);
    let label = if runtime == "pi" { "Pi" } else { runtime };
    let mut refusal = Map::new();
    refusal.insert("ok".into(), Value::Bool(false));
    refusal.insert("type".into(), Value::String("refused".into()));
    refusal.insert("reason".into(), Value::String(herding_only_reason(runtime).into()));
    refusal.insert("runtime".into(), Value::String(runtime.to_string()));
    refusal.insert("slot".into(), Value::String(slot.to_string()));
    refusal.insert("resolution".into(), Value::String(resolution.to_string()));
    let fix = if resolution == "escalation" {
        format!(
            "the \"{slot}\" dispatch asked for the session model (escalation), and the {runtime} runtime has no session subagent to hand it to — {label} ships no Agent tool surface, so the payload would dispatch nothing. FIX: {label} has no subagent surface, run the escalated cell inline in the session. Every other cell on {runtime} resolves a {{\"kind\":\"herding\"}} slot under team.{runtime}."
        )
    } else {
        format!(
            "team.{runtime}.{slot} resolved a \"{resolution}\" slot, and the {runtime} runtime dispatches ONLY through herding — {label} ships no Agent tool surface, so any other payload would dispatch nothing. FIX: set team.{runtime}.{slot} in .bee/config.json to {{\"kind\":\"herding\",\"agent\":\"<herding.agents name>\"}}."
        )
    };
    refusal.insert("fix".into(), Value::String(fix));
    Value::Object(refusal)
}

/// Extracts the first argv token from an entry in `herding.agents`, normalizing
/// BOTH shapes that configuration accepts: a bare argv array (`["pi", ...]`),
/// and an object with an `argv` key (`{"argv": ["pi", ...], ...}`).
///
/// Returns None if the entry does not match either shape or carries an empty
/// argv array.
pub(crate) fn agent_first_argv(entry: &Value) -> Option<&str> {
    match entry {
        Value::Array(tokens) => tokens.first().and_then(Value::as_str),
        Value::Object(obj) => obj
            .get("argv")
            .and_then(Value::as_array)
            .and_then(|arr| arr.first())
            .and_then(Value::as_str),
        _ => None,
    }
}

/// Returns true if the configured agent in `herding.agents` resolves to a `pi`
/// executable (D1, D3). Decided from the first argv token of the configured
/// agent, never from the role name (D8).
pub(crate) fn is_pi_agent(cfg: &Value, agent_name: &str) -> bool {
    let Some(entry) = cfg
        .get("herding")
        .and_then(|h| h.get("agents"))
        .and_then(|a| a.get(agent_name))
    else {
        return false;
    };
    let Some(first) = agent_first_argv(entry) else {
        return false;
    };
    let trimmed = first.trim();
    trimmed == "pi" || Path::new(trimmed).file_name().and_then(|f| f.to_str()) == Some("pi")
}

pub(crate) fn command_resolves_on_path(cmd: &str) -> bool {
    command_resolves_on_path_in(cmd, std::env::var_os("PATH").as_deref())
}

pub(crate) fn command_resolves_on_path_in(cmd: &str, path_var: Option<&std::ffi::OsStr>) -> bool {
    let p = Path::new(cmd);
    if p.is_absolute() || cmd.contains('/') || (cfg!(windows) && cmd.contains('\\')) {
        return p.is_file();
    }
    let Some(path_var) = path_var else {
        return false;
    };
    for dir in std::env::split_paths(path_var) {
        let candidate = dir.join(cmd);
        if candidate.is_file() {
            return true;
        }
        #[cfg(windows)]
        {
            for ext in [".exe", ".cmd", ".bat"] {
                if dir.join(format!("{cmd}{ext}")).is_file() {
                    return true;
                }
            }
        }
    }
    false
}

// ─── the LaneBrief carrier (slp-blind-lanes E1/E2, decision 5981246b D2) ───
//
// `--brief-file <path>` is the FIRST caller text that reaches a non-cell
// prompt body: every non-cell kind used to render with an empty vars slice.
// It exists so a blind lane can be handed one question, byte-identical across
// 2–3 parallel advisor dispatches, without a new dispatch kind and without a
// new store (decision f0f21142).

/// The cap on a carried brief, in bytes of the file as read from disk.
///
/// A brief is a QUESTION plus its constraints and read diet, not a document:
/// past this size the thing being carried is context, and context is what the
/// lane is supposed to go and read for itself.
pub(crate) const BRIEF_MAX_BYTES: usize = 8192;

/// The typed refusal shape every `--brief-file` failure takes — the same
/// `{ok:false, type:"refused", reason, …, fix}` `unmapped_kind_refusal`
/// returns, so a caller at this door parses ONE refusal shape, never two.
/// `fix` is inserted last so it reads at the end of the object, as it does
/// there.
pub(crate) fn brief_refusal(reason: &str, extra: &[(&str, Value)], fix: String) -> Value {
    let mut refusal = Map::new();
    refusal.insert("ok".into(), Value::Bool(false));
    refusal.insert("type".into(), Value::String("refused".into()));
    refusal.insert("reason".into(), Value::String(reason.to_string()));
    for (k, v) in extra {
        refusal.insert((*k).to_string(), v.clone());
    }
    refusal.insert("fix".into(), Value::String(fix));
    Value::Object(refusal)
}

/// Resolve `--brief-file` into the brief THIS dispatch carries.
///
/// * `Ok(None)` — no brief travels. Either the flag was absent, or the file
///   held nothing but whitespace: `{{#if}}` truthiness is `!v.is_empty()`
///   (`prompt.rs`), so a whitespace-only brief that reached the renderer
///   would splice an EMPTY block where today's bytes are. Trimmed-empty
///   therefore resolves to no brief at all, and the payload stays
///   byte-identical to a dispatch that passed no `--brief-file`.
/// * `Ok(Some(text))` — the trimmed brief, which is both what renders into
///   the prompt and what `brief_sha256` digests. Digesting the CARRIED bytes
///   rather than the file's is deliberate: equal digests then mean the lanes
///   received equal payloads, which is exactly what D2(b)'s byte-identity
///   claim is about.
/// * `Err(refusal)` — a typed `{ok:false, type:"refused", …}` value.
///
/// ADVISOR ONLY, and refused loudly everywhere else. `--kind cell` is D3: a
/// worker-cell prompt injects machine-assembled `learned_context` shared
/// across workers, which leaks the very thing blindness protects. `gather`
/// and `reviewer` carry no `{{#if brief}}` block at all, so accepting a brief
/// for them would swallow it silently — the one outcome this door must never
/// have.
///
/// The path is read AS GIVEN, relative to the process cwd, the same way every
/// other file-consuming flag in this CLI reads one (`read_file_text`,
/// verbs/cells/handlers_write.rs).
pub(crate) fn resolve_brief_file(kind: &str, path: Option<&str>) -> Result<Option<String>, Value> {
    let Some(path) = path else { return Ok(None) };
    if kind != "advisor" {
        return Err(brief_refusal(
            "brief_kind_not_advisor",
            &[("kind", Value::String(kind.to_string()))],
            format!(
                "--brief-file is only valid with --kind advisor (got --kind {kind}). A blind lane never runs as --kind cell — the worker-cell prompt injects learned_context shared across workers, which leaks what blindness protects — and the gather/reviewer prompts carry no brief block, so a brief passed to them would be swallowed with nothing to show for it. Re-run the dispatch as --kind advisor."
            ),
        ));
    }
    let trimmed_path = js_trim(path);
    if trimmed_path.is_empty() {
        return Err(brief_refusal(
            "brief_file_unreadable",
            &[("path", Value::String(path.to_string()))],
            "--brief-file needs the path of a readable file holding the brief; it was given no path at all. Pass --brief-file <path>.".to_string(),
        ));
    }
    let Ok(bytes) = std::fs::read(trimmed_path) else {
        return Err(brief_refusal(
            "brief_file_unreadable",
            &[("path", Value::String(trimmed_path.to_string()))],
            format!(
                "--brief-file \"{trimmed_path}\" could not be read. The path is resolved from the current working directory — check the spelling, or pass an absolute path."
            ),
        ));
    };
    if bytes.len() > BRIEF_MAX_BYTES {
        return Err(brief_refusal(
            "brief_too_large",
            &[
                ("path", Value::String(trimmed_path.to_string())),
                ("bytes", Value::Number(Number::from(bytes.len()))),
                ("max_bytes", Value::Number(Number::from(BRIEF_MAX_BYTES))),
            ],
            format!(
                "--brief-file \"{trimmed_path}\" is {} bytes; the cap is {BRIEF_MAX_BYTES} bytes. A brief is the QUESTION plus its constraints and read diet — anything longer is context, which the lane reads for itself from the paths the brief names. Cut it, or move the bulk into the read diet.",
                bytes.len()
            ),
        ));
    }
    let Ok(text) = String::from_utf8(bytes) else {
        return Err(brief_refusal(
            "brief_not_utf8",
            &[("path", Value::String(trimmed_path.to_string()))],
            format!(
                "--brief-file \"{trimmed_path}\" is not valid UTF-8. It is refused rather than decoded lossily: a lossy decode would change the very bytes brief_sha256 exists to pin, and every lane would agree on the corrupted text. Save the brief as UTF-8."
            ),
        ));
    };
    let trimmed = js_trim(&text);
    if trimmed.is_empty() {
        return Ok(None);
    }
    Ok(Some(trimmed.to_string()))
}

/// slp-blind-lanes-procedure P1: a reading list may NEVER ride beside a
/// brief.
///
/// `--expertise` is prose that reaches the lane's prompt exactly as the brief
/// does, and two things break when the two travel together:
///
/// * the leaning guard reads BRIEF BYTES ONLY, by deliberate design
///   (`lint_brief` is handed one `&str` and nothing more), so a reading list
///   riding alongside is an unlinted prose channel straight into a blind
///   lane — the one channel `brief_lint.rs` exists to close;
/// * `brief_sha256` would keep proving the BRIEFS were byte-identical across
///   2–3 lanes while the payloads themselves diverged, which is precisely
///   what the digest is stamped to rule out.
///
/// So the combination is a typed refusal, in the same
/// `{ok:false, type:"refused", reason, fix}` shape `brief_kind_not_advisor`
/// takes, and its fix names the brief's OWN `## Read diet` section — a
/// required section of every LaneBrief, already checked against the reported
/// paths by `bee blind check` — as the one carrier. One list, one carrier,
/// one linted channel.
///
/// It speaks only for `advisor`: every other kind may not carry a brief at
/// all, and the kind arm below owns that refusal with its own remedy.
/// `expertise` here is the RENDERED block, so an empty or absent list carries
/// nothing and refuses nothing.
pub(crate) fn expertise_beside_brief_refusal(
    kind: &str,
    brief_path: Option<&str>,
    expertise: Option<&str>,
) -> Option<Value> {
    if kind != "advisor" {
        return None;
    }
    brief_path?;
    let expertise = expertise?;
    if expertise.is_empty() {
        return None;
    }
    Some(brief_refusal(
        "expertise_beside_brief",
        &[],
        "--expertise cannot travel with --brief-file. The leaning guard reads the brief's bytes and nothing else, so a reading list passed alongside reaches the lane unlinted, and brief_sha256 would keep certifying that the briefs matched while the payloads differed. A brief already carries its reading list: put the paths in the brief's own `## Read diet` section — the section `bee blind check` checks the reported paths against — and drop --expertise from this dispatch.".to_string(),
    ))
}

/// `resolve_brief_file` with the combination check in front of it — the
/// arity-adapter shape `prepare_dispatch_with_brief` already uses, so there
/// is ONE resolution order and a caller cannot accidentally read the brief
/// first. The refusal fires BEFORE any file is touched: an unreadable path
/// passed beside a reading list earns `expertise_beside_brief`, never
/// `brief_file_unreadable`.
pub(crate) fn resolve_brief_with_expertise(
    kind: &str,
    path: Option<&str>,
    expertise: Option<&str>,
) -> Result<Option<String>, Value> {
    if let Some(refusal) = expertise_beside_brief_refusal(kind, path, expertise) {
        return Err(refusal);
    }
    resolve_brief_file(kind, path)
}

/// A non-empty string field off a loaded cell record, or `None`. Written once
/// because the dispatch now reads TWO of them in precedence order (`role`,
/// then a pre-mrs-8 record's `tier`) and two hand-rolled copies of the same
/// "empty string is no value" rule is how the two drift.
pub(crate) fn recorded_str<'a>(cell: Option<&'a Value>, field: &str) -> Option<&'a str> {
    cell.and_then(|c| vget(c, field)).and_then(|v| match v {
        Value::String(s) if !s.is_empty() => Some(s.as_str()),
        _ => None,
    })
}

/// The ordered role list a CELL EXECUTION asks for, per store 561e1bda.
///
/// `[<the cell's own role>, code, generation]`, and for a read-shaped cell
/// `[read, extraction, generation]` — the read consumer's own literal list,
/// reached here because a cell is the only thing that can DECLARE itself a
/// read job (D9 backfills every `tier: extraction` cell to `role: read`).
///
/// THE TAIL IS LOAD-BEARING. Fall-through walks to the first name that
/// resolves, so a list ending at `code` would walk straight past the
/// `generation` model every existing host has configured for years and land
/// on bee's built-in default — a silent migration onto a different model, the
/// exact defect this feature exists to remove. The tail costs one array entry
/// and makes the upgrade a no-op for every host that has not opted in.
///
/// The advisor is deliberately NOT here: it keeps `resolve_advisor`, one name
/// and no fall-through at all (decision 4faf1de9).
///
/// lane-model-diversity D2 (store `23de5362`) does NOT change that. An
/// unconfigured SEAT role (`lane-2`, `hat-risks`) falls through to the advisor
/// at the `--kind advisor` door only, and it does so by REBINDING the role
/// before resolution — never by appending `advisor` to an ordered list, here
/// or anywhere. The advisor's tail is still its own floor-less one-name walk,
/// and a cell declaring a seat role keeps this exact list, byte for byte.
///
/// gather-reads-the-read-slot D1: this read list and `tier_role_list`'s
/// `[read, generation]` differ ON PURPOSE. A read-shaped CELL is a backfilled
/// `tier: extraction` record (doctrine B8), so `extraction` is an honest
/// waypoint in its tail; a read-shaped GATHER has no such history, and
/// walking one through `extraction` would move every legacy host's gathers
/// onto the cheapest model.
pub(crate) fn cell_role_list(role: &str) -> Vec<&str> {
    // role-surface-cleanup D1: the tail names skip anything already in the
    // list — a duplicate made the fall-through warn fire twice for one
    // dispatch, and its first copy named the very name that just failed.
    let tail: &[&str] =
        if role == "read" { &["extraction", "generation"] } else { &["code", "generation"] };
    let mut list = vec![role];
    for name in tail {
        if !list.contains(name) {
            list.push(name);
        }
    }
    list
}

/// provenance: dispatch-prepare.mjs purposeForKind — only 'cell' is
/// cell-execution; everything else is an explicit read-only gather.
pub(crate) fn purpose_is_gather(kind: &str) -> bool {
    kind != "cell"
}

pub(crate) fn is_cell_tier_configured(
    models: &Map<String, Value>,
    runtime: &str,
    tier: &str,
) -> bool {
    if !CONFIGURABLE_SLOTS.contains(&tier) {
        return false;
    }
    let rt = if RUNTIMES.contains(&runtime) { runtime } else { "claude" };
    let table = models.get(rt);
    if tier == "generation" {
        if rt == "claude" {
            table.and_then(|t| t.get("generation")).map(|v| !v.is_null()).unwrap_or(false)
        } else {
            true
        }
    } else if tier == "review" {
        let review_val = table.and_then(|t| t.get("review"));
        if review_val.map(|v| !v.is_null()).unwrap_or(false) {
            true
        } else if rt == "claude" {
            table.and_then(|t| t.get("generation")).map(|v| !v.is_null()).unwrap_or(false)
        } else {
            true
        }
    } else {
        table.and_then(|t| t.get(tier)).map(|v| !v.is_null()).unwrap_or(false)
    }
}

pub(crate) struct Ownership {
    pub(crate) ok: bool,
    pub(crate) code: Option<&'static str>,
    pub(crate) status: Value,
    pub(crate) owner: Value,
    pub(crate) reason: String,
}

/// provenance: dispatch-prepare.mjs checkCellClaimOwnership (hardening-7) —
/// the CELL RECORD's own status/trace.worker, never the claims store.
pub(crate) fn check_cell_claim_ownership(cell: &Value, worker: &str) -> Ownership {
    let status = vget(cell, "status").cloned().unwrap_or(Value::Null);
    let status_str = tpl(vget(cell, "status"));
    let id = tpl(vget(cell, "id"));
    if !matches!(vget(cell, "status"), Some(Value::String(s)) if s == "claimed") {
        return Ownership {
            ok: false,
            code: Some("not_claimed"),
            status,
            owner: Value::Null,
            reason: format!(
                "cell \"{id}\" is \"{status_str}\", not \"claimed\" — dispatch prepare requires a claimed cell (run bee cells claim or bee cells claim-next first). Pass --force-ownership to override (audited)."
            ),
        };
    }
    let owner: Value = match vget(cell, "trace").and_then(|t| vget(t, "worker")) {
        Some(Value::String(w)) => Value::String(w.clone()),
        _ => Value::Null,
    };
    let owner_matches = matches!(&owner, Value::String(w) if w == worker);
    if !owner_matches {
        let shown = match &owner {
            Value::String(w) if !w.is_empty() => w.clone(),
            _ => "(unknown)".to_string(), // `owner || '(unknown)'`
        };
        return Ownership {
            ok: false,
            code: Some("not_owner"),
            status,
            owner,
            reason: format!(
                "cell \"{id}\" is claimed by worker \"{shown}\" — \"{worker}\" does not own this claim. Pass --force-ownership to override (audited)."
            ),
        };
    }
    Ownership { ok: true, code: None, status, owner, reason: String::new() }
}

/// provenance: dispatch-prepare.mjs PRIOR_ROUNDS_MAX_EVENT_LINES.
pub(crate) const PRIOR_ROUNDS_MAX_EVENT_LINES: usize = 12;

/// provenance: dispatch-prepare.mjs LEARNED_CONTEXT_MAX_LINES.
pub(crate) const LEARNED_CONTEXT_MAX_LINES: usize = 8;

/// How much of a cell's title the Agent-list row carries. Long enough to say
/// what the work is, short enough that the row still reads at a glance.
pub(crate) const DESCRIPTION_TITLE_MAX: usize = 60;

/// How much of the dispatch SUBJECT codex's `task_name` field carries. The
/// live-probed 0.145.0 schema (docs/knowledge/areas/hook-runtime/codex-spawn-
/// agent-dispatch-payload-schema-and-schema-agnosti.md) types `task_name` as
/// a plain required string with no documented charset or length limit, so
/// this exists to keep the row readable, not to satisfy a schema constraint —
/// kept as its own constant rather than reusing DESCRIPTION_TITLE_MAX in case
/// the two ever need to diverge.
pub(crate) const TASK_NAME_MAX: usize = 60;

fn codex_task_name(subject: &str) -> String {
    let mut out = String::new();
    let mut separator = false;
    for ch in subject.chars() {
        if ch.is_ascii_alphanumeric() {
            if separator && !out.is_empty() && out.len() < TASK_NAME_MAX {
                out.push('_');
            }
            separator = false;
            if out.len() < TASK_NAME_MAX {
                out.push(ch.to_ascii_lowercase());
            }
        } else {
            separator = true;
        }
    }
    while out.ends_with('_') {
        out.pop();
    }
    if out.is_empty() { "bee_task".into() } else { out }
}

fn shell_quote(token: &str) -> String {
    format!("'{}'", token.replace('\'', "'\\''"))
}

#[cfg(test)]
thread_local! {
    static CLAUDE_SESSIONS_ARMED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
struct ClaudeSessionsArmed;

#[cfg(test)]
impl ClaudeSessionsArmed {
    fn on() -> Self {
        CLAUDE_SESSIONS_ARMED.with(|c| c.set(true));
        Self
    }
}

#[cfg(test)]
impl Drop for ClaudeSessionsArmed {
    fn drop(&mut self) {
        CLAUDE_SESSIONS_ARMED.with(|c| c.set(false));
    }
}

fn claude_sessions_armed() -> bool {
    #[cfg(test)]
    {
        CLAUDE_SESSIONS_ARMED.with(|c| c.get())
    }
    #[cfg(not(test))]
    {
        true
    }
}

fn claude_sessions_enabled(cfg: &Value) -> bool {
    claude_sessions_armed()
        && cfg
            .get("dispatch")
            .and_then(|d| d.get("claude_sessions"))
            .and_then(Value::as_bool)
            != Some(false)
}

fn shell_token(token: &str) -> String {
    if !token.is_empty() && token.chars().all(|c| c.is_ascii_alphanumeric() || "._:-".contains(c)) {
        token.to_string()
    } else {
        shell_quote(token)
    }
}

fn place_prompt(
    payload: &mut Map<String, Value>,
    command: String,
    pane_prompt: &str,
    prompt_out: Option<&str>,
    written: &mut bool,
) {
    let routed = prompt_out.filter(|_| command.contains("--task-file - ")).and_then(|path| {
        let target = Path::new(path);
        if let Some(parent) = target.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent).ok()?;
        }
        std::fs::write(target, pane_prompt).ok()?;
        Some(command.replacen("--task-file - ", &format!("--task-file {} ", shell_token(path)), 1))
    });
    match routed {
        Some(rewritten) => {
            payload.insert("command".into(), Value::String(rewritten));
            *written = true;
        }
        None => {
            payload.insert("command".into(), Value::String(command));
            payload.insert("stdin".into(), Value::String(pane_prompt.to_string()));
        }
    }
}

fn claude_session_command(
    cwd: Option<&str>,
    cell_id: Option<&str>,
    feature: Option<&str>,
    role: &str,
    read_only: bool,
    model: &str,
    effort: Option<&str>,
    ceiling: Option<u64>,
) -> String {
    let mut command = ".bee/bin/bee herding run --task-file - --json".to_string();
    if let Some(cwd) = cwd {
        command.push_str(&format!(" --cwd \"{cwd}\""));
    }
    if let Some(id) = cell_id {
        command.push_str(&format!(" --cell-id \"{id}\""));
    }
    if let Some(feature) = feature {
        command.push_str(&format!(" --feature \"{feature}\""));
    }
    command.push_str(&format!(" --role \"{role}\""));
    command.push_str(&format!(" --session-model {}", shell_token(model)));
    if let Some(effort) = effort {
        command.push_str(&format!(" --session-effort {}", shell_token(effort)));
    }
    if read_only {
        command.push_str(" --read-only");
    }
    if let Some(seconds) = ceiling {
        command.push_str(&format!(" --ceiling {seconds}"));
    }
    command
}

fn codex_spawn_payload(
    subject: &str,
    tier: &str,
    prompt_body: &str,
    model: Option<&str>,
    effort: Option<&str>,
    extra_markers: &str,
) -> Map<String, Value> {
    let mut payload = Map::new();
    payload.insert("task_name".into(), Value::String(codex_task_name(subject)));
    let marker_line = format!("[bee-tier: {tier}] {extra_markers}");
    payload.insert(
        "message".into(),
        Value::String(format!("{marker_line}\nAssignment: {subject}\n{prompt_body}")),
    );
    payload.insert("fork_turns".into(), Value::String("none".into()));
    if let Some(model) = model {
        payload.insert("model".into(), Value::String(model.to_string()));
    }
    if let Some(effort) = effort {
        payload.insert("reasoning_effort".into(), Value::String(effort.to_string()));
    }
    payload
}

/// provenance: dispatch-prepare.mjs priorRoundEventLines — the machine-
/// assembled digest of the cell record's own trace history, chronological
/// (ISO strings compare lexicographically; timeless events sink to the end in
/// insertion order, the sort being stable in both runtimes), capped at 12 with
/// one count line replacing the elided oldest.
pub(crate) fn prior_round_event_lines(cell: &Value) -> Vec<String> {
    let trace = match vget(cell, "trace") {
        Some(v) if is_plain_object(v) => v.clone(),
        _ => Value::Object(Map::new()),
    };
    let arr = |key: &str| -> Vec<Value> {
        match vget(&trace, key) {
            Some(Value::Array(items)) => items.clone(),
            _ => Vec::new(),
        }
    };
    // (at, line) — `at` is `null` for a timeless event.
    let mut events: Vec<(Option<String>, String)> = Vec::new();
    let at_of = |v: &Value, key: &str| -> Option<String> {
        // `attempt.at || null` — a falsy `at` becomes null.
        match vget(v, key) {
            Some(x) if truthy(x) => Some(jsjson::js_to_string(x)),
            _ => None,
        }
    };

    for attempt in arr("attempts") {
        if !is_plain_object(&attempt) {
            continue;
        }
        let worker = truthy_str(vget(&attempt, "worker"))
            .map(str::to_string)
            .unwrap_or_else(|| "(unknown worker)".to_string());
        let verdict = vget(&attempt, "verdict");
        let sig = || match vget(&attempt, "failure_signature") {
            Some(v) if truthy(v) => jsjson::js_to_string(v),
            _ => "(none recorded)".to_string(),
        };
        if matches!(verdict, Some(Value::String(s)) if s == "blocked") {
            let note = one_line(vget(&attempt, "note"), usize::MAX);
            let reason = if note.is_empty() {
                format!("failure signature {}", sig())
            } else {
                note
            };
            events.push((at_of(&attempt, "at"), format!("- {worker} blocked: {reason}")));
        } else if matches!(verdict, Some(Value::String(s)) if s == "tests-red") {
            let note = one_line(vget(&attempt, "note"), 140);
            let note = if note.is_empty() { "(no excerpt recorded)".to_string() } else { note };
            events.push((at_of(&attempt, "at"), format!("- {worker} tests red: {note}")));
        } else if matches!(verdict, Some(Value::String(s)) if s == "fail") {
            events.push((
                at_of(&attempt, "at"),
                format!("- {worker} failed verify: failure signature {}", sig()),
            ));
        }
    }

    let capped_at = match vget(&trace, "capped_at") {
        Some(v) if truthy(v) => Some(jsjson::js_to_string(v)),
        _ => None,
    };
    for deviation in arr("deviations") {
        let Value::String(text) = &deviation else { continue };
        if js_trim(text).is_empty() {
            continue;
        }
        events.push((
            capped_at.clone(),
            format!("- (prior worker) deviation: {}", one_line(Some(&deviation), 140)),
        ));
    }

    for consult in arr("semantic_judge") {
        if !is_plain_object(&consult) {
            continue;
        }
        let judge = truthy_str(vget(&consult, "judge_model"))
            .map(str::to_string)
            .unwrap_or_else(|| "(judge)".to_string());
        let pointer = match vget(&consult, "failure_signature") {
            Some(v) if truthy(v) => {
                format!(" (failure signature {})", one_line(Some(v), 40))
            }
            _ => String::new(),
        };
        events.push((
            at_of(&consult, "recorded_at"),
            format!("- {judge} consult: {}{pointer}", tpl(vget(&consult, "verdict"))),
        ));
    }

    if let Some(Value::String(reason)) = vget(&trace, "reopened_reason")
        && !js_trim(reason).is_empty() {
            events.push((
                at_of(&trace, "reopened_at"),
                format!(
                    "- (orchestrator) reopened: {}",
                    one_line(vget(&trace, "reopened_reason"), usize::MAX)
                ),
            ));
        }
    if let Some(rework) = vget(&trace, "reopened_for_rework")
        && truthy(rework) && is_plain_object(rework) {
            let reason = one_line(vget(rework, "reason"), usize::MAX);
            let reason = if reason.is_empty() {
                "NEEDS_REVISION verdict after cap".to_string()
            } else {
                reason
            };
            events.push((
                at_of(rework, "at"),
                format!("- (judge) reopened for rework: {reason}"),
            ));
        }

    // Stable sort with Node's own comparator.
    events.sort_by(|a, b| match (&a.0, &b.0) {
        (None, None) => std::cmp::Ordering::Equal,
        (None, _) => std::cmp::Ordering::Greater,
        (_, None) => std::cmp::Ordering::Less,
        (Some(x), Some(y)) => x.cmp(y),
    });
    let mut lines: Vec<String> = events.into_iter().map(|(_, line)| line).collect();
    if lines.len() > PRIOR_ROUNDS_MAX_EVENT_LINES {
        let kept = PRIOR_ROUNDS_MAX_EVENT_LINES - 1;
        let elided = lines.len() - kept;
        let tail = lines.split_off(lines.len() - kept);
        lines = std::iter::once(format!(
            "- ({elided} earlier event(s) elided — the cell record holds the rest)"
        ))
        .chain(tail)
        .collect();
    }
    lines
}

/// provenance: knowledge.mjs KNOWLEDGE_CONTEXT_LANE_BUDGETS /
/// KNOWLEDGE_CONTEXT_DEFAULT_BUDGET, read through `budgets[cell.lane] ?? default`.
pub(crate) fn lane_budget(lane: Option<&Value>) -> f64 {
    match lane {
        Some(Value::String(l)) => match l.as_str() {
            "tiny" => 4000.0,
            "small" => 6000.0,
            "standard" => 10000.0,
            "high-risk" => 15000.0,
            _ => 10000.0,
        },
        _ => 10000.0,
    }
}

/// provenance: dispatch-prepare.mjs bundleLearnedLines — the work-item
/// manifest first (every failure inside its try/catch falls through), then the
/// bundle index pointer. `Err(Delegate)` is NOT a JS-visible failure: it means
/// the lifted knowledge port cannot decide this bundle, so the whole command
/// re-runs under Node.
pub(crate) fn bundle_learned_lines(
    root: &Path,
    cell: &Value,
    read_first: &HashSet<String>,
) -> D<Vec<String>> {
    let Some(dir) = knowledge::bundle_dir(root) else { return Err(Delegate) };
    let budget = lane_budget(vget(cell, "lane"));
    let work = match vget(cell, "feature") {
        Some(Value::String(s)) => s.clone(),
        // A non-string `work` makes buildContextManifest throw missing_work
        // (`typeof work === 'string' ? work.trim() : ''`) -> the catch arm.
        _ => String::new(),
    };
    let manifest = if work.is_empty() {
        None
    } else {
        match knowledge::build_context_manifest(&dir, &work, budget, &knowledge::num(budget)) {
            knowledge::ManifestOut::Built(m) => Some(m),
            knowledge::ManifestOut::Thrown(_) => None, // caught by dispatch-prepare's try
            knowledge::ManifestOut::NeedsNode => return Err(Delegate),
        }
    };
    if let Some(manifest) = manifest {
        let Some(concepts) = knowledge::collect_concepts(&dir) else { return Err(Delegate) };
        // `new Map(...)`: last write wins per key (never hit for a real bundle,
        // where paths are unique).
        let mut titles: Vec<(String, Option<String>)> = Vec::new();
        for concept in &concepts {
            let key = format!("docs/knowledge/{}", concept.path);
            let title = match concept.data.get("title") {
                Some(Value::String(t)) if !t.is_empty() => Some(t.clone()),
                _ => None,
            };
            let title = read_when_of(&dir, &concept.path).or(title);
            if let Some(slot) = titles.iter_mut().find(|(k, _)| *k == key) {
                slot.1 = title;
            } else {
                titles.push((key, title));
            }
        }
        let entries = match manifest.get("entries") {
            Some(Value::Array(items)) => items.clone(),
            _ => Vec::new(),
        };
        let mut lines = Vec::new();
        for entry in &entries {
            let path = tpl(vget(entry, "path"));
            if read_first.contains(&path) {
                continue; // read_first stays authoritative — never duplicated
            }
            // `titles.get(entry.path) || entry.path.slice(lastIndexOf('/') + 1)`
            let title = titles
                .iter()
                .find(|(k, _)| *k == path)
                .and_then(|(_, t)| t.clone())
                .unwrap_or_else(|| match path.rfind('/') {
                    Some(p) => path[p + 1..].to_string(),
                    None => path.clone(),
                });
            // The manifest path is a raw filesystem-derived string: a
            // crafted bundle filename could carry a newline and forge extra
            // bullet lines inside the worker prompt's "Learned context"
            // block, so it gets the same whitespace-collapsing treatment as
            // the title (a generous cap — paths are not expected to be
            // long, but never truncate a real one in practice).
            lines.push(format!(
                "- {} — {}",
                one_line(Some(&Value::String(path.clone())), 200),
                one_line(Some(&Value::String(title)), 140)
            ));
        }
        if !lines.is_empty() {
            return Ok(lines);
        }
    }
    Ok(Vec::new())
}

/// provenance: knowledge.mjs bundleMode — a DIRECTORY is not a bundle: at
/// least one non-reserved markdown file must parse as a strict OKF concept
/// carrying a non-empty string `type`.
pub(crate) fn bundle_mode(root: &Path) -> D<bool> {
    let Some(dir) = knowledge::bundle_dir(root) else { return Err(Delegate) };
    match std::fs::metadata(&dir) {
        Ok(m) if m.is_dir() => {}
        _ => return Ok(false),
    }
    let Some(rels) = knowledge::list_bundle_markdown(&dir) else { return Err(Delegate) };
    for rel in rels {
        let base = rel.rsplit('/').next().unwrap_or(&rel);
        if knowledge::is_reserved_basename(base) {
            continue;
        }
        let Ok(text) = knowledge::read_file_lossy(&knowledge::join_rel(&dir, &rel)) else { continue };
        if let knowledge::Fm::Parsed { data, .. } = knowledge::parse_frontmatter(&text)
            && matches!(data.get("type"), Some(Value::String(t)) if !t.is_empty()) {
                return Ok(true);
            }
    }
    Ok(false)
}

pub(crate) const PACK_CODE_PREFIX: &str = "- code: ";

pub(crate) fn split_pack_lines(lines: &[String]) -> (Vec<String>, Vec<String>) {
    let mut knowledge: Vec<String> = Vec::new();
    let mut code: Vec<String> = Vec::new();
    for line in lines {
        if line.starts_with(PACK_CODE_PREFIX) {
            code.push(line.clone());
        } else {
            knowledge.push(line.clone());
        }
    }
    (knowledge, code)
}

pub(crate) fn pack_line_path(line: &str) -> String {
    let body = line
        .strip_prefix(PACK_CODE_PREFIX)
        .or_else(|| line.strip_prefix("- "))
        .unwrap_or(line);
    body.split_once(" — ").map_or(body, |(path, _)| path).to_string()
}

fn read_first_set(cell: &Value) -> HashSet<String> {
    let mut read_first: HashSet<String> = HashSet::new();
    if let Some(Value::Array(items)) = vget(cell, "read_first") {
        for entry in items {
            if let Value::String(s) = entry {
                let normalized = s.replace('\\', "/");
                let normalized = normalized.strip_prefix("./").unwrap_or(&normalized);
                read_first.insert(normalized.to_string());
            }
        }
    }
    read_first
}

fn listed_concept_path(line: &str) -> Option<&str> {
    let body = line.strip_prefix("- ")?;
    let path = body.split_once(" — ").map_or(body, |(path, _)| path);
    path.starts_with("docs/knowledge/").then_some(path)
}

fn pack_anchor_path(anchor: &str) -> Option<String> {
    let path = anchor.trim().trim_start_matches("./").trim_end_matches('/');
    if path.is_empty() || path.starts_with('/') || path.contains('\\') || path.contains(':') {
        return None;
    }
    if path.split('/').any(|seg| seg == "..") {
        return None;
    }
    Some(path.to_string())
}

fn read_when_of(dir: &Path, rel: &str) -> Option<String> {
    let body = knowledge::concept_body(dir, rel)?;
    knowledge::read_when_line(&body).map(str::to_string)
}

fn anchored_code_lines(root: &Path, listed: &[String], read_first: &HashSet<String>) -> Vec<String> {
    let Some(dir) = knowledge::bundle_dir(root) else { return Vec::new() };
    let Some(concepts) = knowledge::collect_concepts(&dir) else { return Vec::new() };
    let mut out: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for line in listed {
        let Some(concept_path) = listed_concept_path(line) else { continue };
        let Some(rel) = concept_path.strip_prefix("docs/knowledge/") else { continue };
        let Some(concept) = concepts.iter().find(|c| c.path == rel) else { continue };
        let bee = knowledge::bee_of(&concept.data);
        let Some(Value::Array(anchors)) = bee.get("anchors") else { continue };
        for anchor in anchors {
            if out.len() >= LEARNED_CONTEXT_MAX_LINES {
                return out;
            }
            let Value::String(raw) = anchor else { continue };
            let Some(path) = pack_anchor_path(raw) else { continue };
            if path.starts_with("docs/") || read_first.contains(&path) || !seen.insert(path.clone()) {
                continue;
            }
            if !root.join(&path).is_file() {
                continue;
            }
            out.push(format!(
                "{PACK_CODE_PREFIX}{} — anchored by {}",
                one_line(Some(&Value::String(path)), 200),
                one_line(Some(&Value::String(concept_path.to_string())), 200)
            ));
        }
    }
    out
}

/// provenance: dispatch-prepare.mjs learnedContextLines — source resolution,
/// first hit wins, capped at LEARNED_CONTEXT_MAX_LINES.
pub(crate) fn learned_context_lines(root: &Path, cell: &Value) -> D<Vec<String>> {
    let read_first = read_first_set(cell);
    let mut lines = if bundle_mode(root)? {
        bundle_learned_lines(root, cell, &read_first)?
    } else if root
        .join("docs")
        .join("history")
        .join("learnings")
        .join("critical-patterns.md")
        .exists()
        && !read_first.contains("docs/history/learnings/critical-patterns.md")
    {
        vec![
            "- docs/history/learnings/critical-patterns.md — Critical patterns (hard-won learnings)"
                .to_string(),
        ]
    } else {
        Vec::new()
    };
    lines.truncate(LEARNED_CONTEXT_MAX_LINES);
    let code = anchored_code_lines(root, &lines, &read_first);
    lines.extend(code);
    Ok(lines)
}

const KNOWLEDGE_HOLDOUT_DEFAULT_PERCENT: u64 = 10;
const PRINCIPLES_SUMMARY_DEFAULT_PERCENT: u64 = 50;

fn holdout_percent(root: &Path, key: &str, default: u64) -> u64 {
    match read_config_raw(root).get(key) {
        Some(Value::Number(n)) => n.as_u64().filter(|p| *p <= 100).unwrap_or(default),
        _ => default,
    }
}

fn in_holdout(root: &Path, key: &str, config_key: &str, default: u64) -> bool {
    let digest = crate::verbs::reservations::sha256_hex(key);
    let bucket = u32::from_str_radix(&digest[..8], 16).unwrap_or(0) % 100;
    u64::from(bucket) < holdout_percent(root, config_key, default)
}

fn arm_of(root: &Path, key: &str) -> &'static str {
    let held = in_holdout(root, key, "knowledge_holdout_percent", KNOWLEDGE_HOLDOUT_DEFAULT_PERCENT);
    if held { "holdout" } else { "knowledge" }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SkillsArm {
    Full,
    Summary,
    None,
}

impl SkillsArm {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            SkillsArm::Full => "full",
            SkillsArm::Summary => "summary",
            SkillsArm::None => "none",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SkillsBlock {
    pub(crate) arm: SkillsArm,
    pub(crate) text: String,
    pub(crate) full: Vec<String>,
    pub(crate) listed: Vec<String>,
    pub(crate) missing: Vec<(String, String)>,
}

pub(crate) fn cell_skills(cell: &Value) -> Vec<String> {
    match vget(cell, "skills") {
        Some(Value::Array(ids)) => ids.iter().filter_map(|id| id.as_str().map(str::to_string)).collect(),
        _ => Vec::new(),
    }
}

const PRINCIPLE_ID_PREFIX: &str = "bee-principle-";

fn summary_arm(root: &Path, cell: &Value) -> bool {
    let first_dep = match vget(cell, "deps") {
        Some(Value::Array(deps)) => deps.iter().find_map(|d| d.as_str().map(str::to_string)),
        _ => None,
    };
    let anchor = match (vget(cell, "role").and_then(Value::as_str), first_dep) {
        (Some("test"), Some(dep)) => dep,
        _ => tpl(vget(cell, "id")),
    };
    in_holdout(
        root,
        &format!("principles:{anchor}"),
        "principles_holdout_percent",
        PRINCIPLES_SUMMARY_DEFAULT_PERCENT,
    )
}

pub(crate) fn cell_principles(root: &Path, bundle_root: &Path, cell: &Value) -> SkillsBlock {
    let summary = summary_arm(root, cell);
    let (class, hints) = cell_route(root, cell);
    let ranked = crate::principles::ranked_principles(bundle_root, class.as_deref(), &hints);
    let chosen = cell_skills(cell);
    let cap = crate::principles::principles_cap(bundle_root).max(1);
    let (mut full, mut listed, mut missing) = (Vec::new(), Vec::new(), Vec::new());
    let (mut texts, mut lines) = (Vec::new(), Vec::new());
    let mut principles_in_full = 0usize;
    let mut has_principle = false;
    for id in &chosen {
        let read = match crate::principles::principle_text(id) {
            Some(text) => Ok((text.body, None)),
            None => crate::verbs::skillstation_group::skill_text(bundle_root, id)
                .map(|text| (text.body, text.more_files)),
        };
        match read {
            Ok((body, more_files)) => {
                if id.starts_with(PRINCIPLE_ID_PREFIX) {
                    has_principle = true;
                    principles_in_full += 1;
                }
                let more = more_files.map(|line| format!("\n\n{line}")).unwrap_or_default();
                texts.push(format!("### `{id}` (full text)\n\n{body}{more}"));
                full.push(id.clone());
            }
            Err(reason) => missing.push((id.clone(), one_line(Some(&Value::String(reason)), 200))),
        }
    }
    for row in ranked.iter().filter(|row| !chosen.contains(&row.slug)) {
        has_principle = true;
        let text = crate::principles::principle_text(&row.slug);
        match text {
            Some(text) if !summary && principles_in_full < cap => {
                principles_in_full += 1;
                texts.push(format!("### `{}` (full text)\n\n{}", row.slug, text.body));
                full.push(row.slug.clone());
            }
            text => {
                let when = text
                    .map(|t| t.apply_when)
                    .filter(|when| !when.is_empty())
                    .unwrap_or_else(|| row.spoken.clone());
                lines.push(format!("  - `{}` — {when}", row.slug));
                listed.push(row.slug.clone());
            }
        }
    }
    let arm = match (has_principle, summary) {
        (false, _) => SkillsArm::None,
        (true, true) => SkillsArm::Summary,
        (true, false) => SkillsArm::Full,
    };

    let mut parts = Vec::new();
    if has_principle {
        let class = class.map(|c| format!(" (class={c})")).unwrap_or_default();
        parts.push(format!(
            "Principles of this cell's class (machine-assembled):\n- Principles{class} — name each one you apply and the decision it changed. Name principles only, never another skill."
        ));
    } else if !texts.is_empty() || !missing.is_empty() {
        parts.push("Skills of this cell (machine-assembled):".to_string());
    }
    parts.extend(texts);
    if !lines.is_empty() {
        let bee = shell_token(&root.join(".bee").join("bin").join("bee").to_string_lossy());
        parts.push(format!(
            "Open the full text of each principle below that applies: `{bee} principle show <id> --cell {}`\n{}",
            tpl(vget(cell, "id")),
            lines.join("\n")
        ));
    }
    if !missing.is_empty() {
        let rows: Vec<String> =
            missing.iter().map(|(id, why)| format!("  - `{id}` — not in this prompt: {why}")).collect();
        parts.push(format!("Skills bee could not read:\n{}", rows.join("\n")));
    }
    SkillsBlock { arm, text: parts.join("\n\n"), full, listed, missing }
}

pub(crate) fn cell_route(root: &Path, cell: &Value) -> (Option<String>, crate::principles::Hints) {
    let route = crate::verbs::plan_group::route_of(root, &tpl(vget(cell, "feature")));
    let class = route.as_ref().and_then(|r| r.get("class")).and_then(Value::as_str).map(str::to_string);
    let mut hints = route.as_ref().map(crate::principles::Hints::from_route).unwrap_or_default();
    if let Some(Value::Array(files)) = vget(cell, "files") {
        hints.files = files.iter().filter_map(|f| f.as_str().map(str::to_string)).collect();
    }
    hints.role = vget(cell, "role").and_then(Value::as_str).map(str::to_string);
    (class, hints)
}

pub(crate) fn knowledge_arm(root: &Path, cell_id: &str) -> &'static str {
    arm_of(root, cell_id)
}

pub(crate) fn feature_arm(root: &Path, feature: &str) -> &'static str {
    arm_of(root, &format!("feature:{feature}"))
}

pub(crate) fn append_pack_record(root: &Path, record: &Map<String, Value>) {
    let mut line = Map::new();
    line.insert(
        "ts".into(),
        Value::String(chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string()),
    );
    line.insert("source".into(), Value::String("pack".into()));
    line.insert("kind".into(), Value::String("pack".into()));
    for (k, v) in record {
        line.insert(k.clone(), v.clone());
    }
    let _ = crate::fsutil::append_jsonl(
        &root.join(".bee").join("logs").join("dispatch.jsonl"),
        &Value::Object(line),
    );
}

pub(crate) fn feature_learned_context(root: &Path, feature: &str) -> D<(&'static str, Vec<String>)> {
    let arm = feature_arm(root, feature);
    if arm == "holdout" {
        return Ok((arm, Vec::new()));
    }
    let bundle_root = match crate::verbs::status_full::find_granted_worktree_for_feature(root, feature) {
        Some((_, worktree_root)) if Path::new(&worktree_root).is_dir() => std::path::PathBuf::from(worktree_root),
        _ => root.to_path_buf(),
    };
    let anchor = serde_json::json!({ "id": feature, "feature": feature, "lane": "standard" });
    Ok((arm, learned_context_lines(&bundle_root, &anchor)?))
}

pub(crate) fn advisor_learned_context(
    root: &Path,
    kind: &str,
    feature: Option<&str>,
    brief: Option<&str>,
) -> D<Option<(&'static str, Vec<String>)>> {
    if kind != "advisor" || brief.is_some_and(|b| !b.trim().is_empty()) {
        return Ok(None);
    }
    match feature.map(str::trim).filter(|f| !f.is_empty()) {
        Some(feature) => Ok(Some(feature_learned_context(root, feature)?)),
        None => Ok(None),
    }
}

pub(crate) fn cell_learned_context(
    root: &Path,
    bundle_root: &Path,
    cell: &Value,
) -> D<(&'static str, Vec<String>)> {
    let arm = knowledge_arm(root, &tpl(vget(cell, "id")));
    let lines = if arm == "holdout" { Vec::new() } else { learned_context_lines(bundle_root, cell)? };
    Ok((arm, lines))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ExpertiseEntry {
    pub path: String,
    pub purpose: String,
    pub read_to: String,
}

pub(crate) fn parse_expertise(raw: &str) -> Result<Vec<ExpertiseEntry>, String> {
    let mut entries = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split(" :: ").collect();
        if parts.len() != 3 || parts.iter().any(|s| s.trim().is_empty()) {
            return Err(format!(
                "malformed --expertise line (want '<path> :: <purpose> :: <read-to>'): {line}"
            ));
        }
        entries.push(ExpertiseEntry {
            path: parts[0].trim().to_string(),
            purpose: parts[1].trim().to_string(),
            read_to: parts[2].trim().to_string(),
        });
    }
    Ok(entries)
}

pub(crate) const REVIEWER_DEFAULT_EXPERTISE: &str =
    ".bee/expertise/review.md :: finding quality and severity calibration :: Where to look";

pub(crate) fn reviewer_default_expertise_block(root: &Path) -> Option<String> {
    if root.join(".bee/expertise/review.md").exists() {
        let entries = parse_expertise(REVIEWER_DEFAULT_EXPERTISE).ok()?;
        let lines: Vec<String> = entries
            .iter()
            .map(|e| format!("- {} — {}. Read it to {}.", e.path, e.purpose, e.read_to))
            .collect();
        Some(lines.join("\n"))
    } else {
        None
    }
}

/// D5/D6 — the user's verbatim request, framed for a prompt, or `""`.
///
/// The framing is the intent anchor's OWN header and footer constants, reused
/// rather than retyped: the same "VERBATIM · DO NOT SUMMARIZE · DO NOT
/// PARAPHRASE" banner the compaction checkpoint already emits, so a worker
/// meets one framing for the user's words wherever it meets them.
///
/// `""` is falsy to `{{#if}}`, which drops the block WITH its own leading
/// newline — so a dispatch that resolves no anchor renders byte-identically
/// to what this door produced before the block existed.
pub(crate) fn original_request_block(root: &Path, feature: Option<&str>) -> String {
    match crate::verbs::intent_group::dispatch_original_request(root, feature) {
        Some(request) => format!(
            "{}\nORIGINAL REQUEST (verbatim):\n{request}\n{}",
            crate::verbs::intent_group::PRECOMPACT_HEADER,
            crate::verbs::intent_group::PRECOMPACT_FOOTER,
        ),
        None => String::new(),
    }
}

/// provenance: dispatch-prepare.mjs cellPromptBody / promptBodyFor.
/// nc-1: resolve the advisor slot for cell dispatches and render the advisor line value.
///
/// Returns None when:
/// - no advisor is configured (decision 4faf1de9: one name, no fall-through)
/// - the advisor resolves to literally the same model name as the worker's resolved model
///   (the one honest no-op; a cli-shaped advisor is never the same model, so it is always consulted)
///
/// Otherwise returns the advisor identity AND its transport verbatim (model-shaped vs cli-shaped)
/// matching skills/bee-swarming/references/worker-details.md.
pub(crate) fn resolve_cell_advisor(
    models: &Map<String, Value>,
    runtime: &str,
    cell_id: &str,
    worker_resolved: &Resolved,
    is_escalated: bool,
) -> Option<String> {
    let advisor = resolve_advisor(models, runtime)?;

    let worker_model_name = match worker_resolved {
        Resolved::Model { model, .. } | Resolved::Native { model, .. } if !is_escalated => {
            Some(model.as_str())
        }
        _ => None,
    };

    let (advisor_identity, is_cli) = match &advisor {
        Resolved::Model { model, .. } | Resolved::Native { model, .. } => (model.as_str(), false),
        Resolved::Cli { command } => (command.as_str(), true),
        Resolved::Herding { agent, .. } => (agent.as_deref().unwrap_or("herding"), true),
        _ => return None,
    };

    if !is_cli
        && let Some(w_model) = worker_model_name
            && w_model == advisor_identity {
                return None;
            }

    let line = if is_cli {
        format!("{advisor_identity} — consult via {advisor_identity}, evidence bundle on stdin")
    } else if runtime == "codex" {
        format!(
            "{advisor_identity} — consult via Codex-native subagent dispatch at model {advisor_identity}, description starting exactly \"advisor-consult {cell_id}: {advisor_identity}\""
        )
    } else {
        format!(
            "{advisor_identity} — consult via your own Agent tool, model param {advisor_identity}, description starting exactly \"advisor-consult {cell_id}: {advisor_identity}\" (fallback: headless claude -p --model {advisor_identity})"
        )
    };

    Some(line)
}

pub(crate) fn upstream_lines(root: &Path, cell: &Value) -> Vec<String> {
    let deps = match vget(cell, "deps") {
        Some(Value::Array(items)) => items.clone(),
        _ => Vec::new(),
    };
    let mut lines = Vec::new();
    for dep in deps {
        let Value::String(id) = dep else { continue };
        let Some(loaded) = read_cell(root, &id).ok().flatten() else {
            lines.push(format!("- {id} — missing"));
            continue;
        };
        let status = tpl(vget(&loaded, "status"));
        let report = vget(&loaded, "trace").and_then(|t| vget(t, "report")).filter(|r| is_plain_object(r));
        let (true, Some(report)) = (status == "capped", report) else {
            lines.push(format!("- {id} — {status}"));
            continue;
        };
        let files: Vec<String> = match vget(report, "files") {
            Some(Value::Array(items)) => items.iter().map(jsjson::js_to_string).collect(),
            _ => Vec::new(),
        };
        let mut listed = files.iter().take(20).cloned().collect::<Vec<_>>().join(", ");
        if files.len() > 20 {
            listed.push_str(&format!(" (+{} more)", files.len() - 20));
        }
        lines.push(format!(
            "- {id} — {}: outcome {}; commit {}; files {listed}",
            one_line(vget(&loaded, "title"), usize::MAX),
            one_line(vget(report, "outcome"), usize::MAX),
            one_line(vget(report, "commit"), usize::MAX),
        ));
        if let Some(Value::Array(deviations)) = vget(report, "deviations") {
            for deviation in deviations {
                lines.push(format!("  - {}", one_line(Some(deviation), 300)));
            }
        }
    }
    lines
}

pub(crate) fn prompt_body_for(
    root: &Path,
    kind: &str,
    cell: Option<&Value>,
    worker: Option<&str>,
    // `Some((worktree_root, control_root))` only when the cell's feature has
    // a granted worktree — see `worktree_location` in `prepare_dispatch`,
    // the ONE resolution this and the envelope both read. `None` (an
    // unworktreed feature, or a non-cell kind) renders byte-identically to
    // before this Location block existed: the `{{#if worktree_root}}` marker
    // strips to nothing when its var is empty.
    worktree_location: Option<(&str, &str)>,
    expertise: Option<&str>,
    // The carried LaneBrief, already resolved and trimmed by
    // `resolve_brief_file` (advisor kind only; `None` everywhere else).
    brief: Option<&str>,
    advisor: Option<&str>,
    purpose: Option<&str>,
    lane_feature: Option<&str>,
    // pi-stage-dispatch D5: the `hat-*` seat this non-cell dispatch runs
    // as, `None` for every other role. Only the advisor template reads it.
    seat: Option<&str>,
    is_herding: bool,
    skills: Option<&SkillsBlock>,
) -> D<Result<String, String>> {
    if kind != "cell" {
        let Some(template) = load_prompt(kind) else { return Err(Delegate) };
        // Every var a non-cell template can carry. Absent renders the empty
        // string, which is falsy to `{{#if}}`, which drops the block WITH
        // its own leading newline — so a gather/reviewer/advisor payload
        // carrying neither is byte-identical to what this line produced when
        // it passed `&[]`.
        //
        // `expertise` is here because it was NOT: this arm rendered `brief`
        // alone, so a dispatcher's `--expertise` reading list was parsed,
        // rendered to a block and then silently dropped for every kind but
        // `cell`. Pass 2 refuses a `{{NAME}}` with no supplied value, so a
        // var declared in a template MUST appear in this slice or every
        // dispatch of that kind dies at the door.
        //
        // `original_request` is feature-keyed only: resolved from the caller's
        // bound lane feature, then the active feature from state, then nothing
        // (D5/D6: rendering the wrong request is worse than rendering none).
        let original_request = original_request_block(root, lane_feature);
        let review_head = match worktree_location {
            Some((worktree_root, _)) if !worktree_root.is_empty() => {
                review_head_at(Path::new(worktree_root))
            }
            _ => review_head_at(root),
        };
        let learned = match advisor_learned_context(root, kind, lane_feature, brief)? {
            Some((_, lines)) => lines.join("\n"),
            None => String::new(),
        };
        return Ok(render(
            &template,
            &[
                ("brief", brief.unwrap_or("")),
                ("expertise", expertise.unwrap_or("")),
                ("purpose", purpose.unwrap_or("")),
                ("original_request", &original_request),
                ("seat", seat.unwrap_or("")),
                ("review_head", &review_head),
                ("learned_context", &learned),
            ],
        ));
    }
    let cell = cell.expect("kind cell always carries a loaded cell");
    let Some(template) = load_prompt("worker-cell") else { return Err(Delegate) };
    let (worktree_root, control_root) = worktree_location.unwrap_or(("", ""));
    // The knowledge bundle (docs/knowledge/) and docs/history/ live in the
    // repo WORKING TREE, never the control store: when the cell's feature
    // carries a granted worktree, that worktree's own checkout is the
    // native root for the bundle read, exactly like a native verb invoked
    // from inside it (roots.rs's WIDE door) — never the control root's own
    // (possibly bundle-less, possibly stale) checkout.
    let bundle_root: &Path = if worktree_root.is_empty() { root } else { Path::new(worktree_root) };
    let learned = cell_learned_context(root, bundle_root, cell)?.1.join("\n");
    let principles = skills.map_or("", |block| block.text.as_str());
    let answered = crate::verbs::cells::park_answers(cell)
        .into_iter()
        .map(|(question, answer)| {
            format!(
                "- Answered question: {} — {}",
                one_line(Some(&Value::String(question)), usize::MAX),
                one_line(Some(&Value::String(answer)), usize::MAX)
            )
        });
    let prior = prior_round_event_lines(cell).into_iter().chain(answered).collect::<Vec<_>>().join("\n");
    let upstream = upstream_lines(root, cell).join("\n");
    let cell_json = jsjson::stringify_pretty(cell);
    let feature = tpl(vget(cell, "feature"));
    let cell_id = tpl(vget(cell, "id"));
    // The cell's OWN feature keys the anchor read, then the active feature,
    // then nothing — never the `default` key.
    let original_request =
        original_request_block(root, if feature.is_empty() { None } else { Some(&feature) });
    let native_bookkeeping = if is_herding { "" } else { "1" };
    let herding = if is_herding { "1" } else { "" };
    let native_worktree_check = if !is_herding && !worktree_root.is_empty() { "1" } else { "" };
    let knowledge_rules = knowledge::KNOWLEDGE_RULES
        .iter()
        .map(|rule| format!("  - {rule}"))
        .collect::<Vec<_>>()
        .join("\n");
    Ok(render(
        &template,
        &[
            ("worker", worker.unwrap_or("undefined")),
            ("cell_id", &cell_id),
            ("feature", &feature),
            ("cell_json", &cell_json),
            ("learned_context", &learned),
            ("principles", principles),
            ("expertise", expertise.unwrap_or("")),
            ("advisor", advisor.unwrap_or("")),
            ("prior_rounds", &prior),
            ("upstream", &upstream),
            ("worktree_root", worktree_root),
            ("control_root", control_root),
            ("original_request", &original_request),
            ("native_bookkeeping", native_bookkeeping),
            ("herding", herding),
            ("native_worktree_check", native_worktree_check),
            ("knowledge_rules", &knowledge_rules),
        ],
    ))
}

/// provenance: dispatch-prepare.mjs appendPrepareRecord — fail-open, exactly
/// like Node's try/catch: a log failure never blocks the payload.
pub(crate) fn append_prepare_record(root: &Path, record: &Map<String, Value>) {
    let mut line = Map::new();
    line.insert(
        "ts".into(),
        Value::String(chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string()),
    );
    line.insert("source".into(), Value::String("prepare".into()));
    for (k, v) in record {
        line.insert(k.clone(), v.clone());
    }
    let _ = crate::fsutil::append_jsonl(
        &root.join(".bee").join("logs").join("dispatch.jsonl"),
        &Value::Object(line),
    );
}

/// A prepareDispatch outcome: a returned value (envelope OR typed refusal), or
/// a thrown Error (malformed CALL).
pub(crate) enum Prepared {
    Value(Value),
    Thrown(String),
}

/// herding-reach D1: dispatch prepare reports herding transport reachability.
/// Probes HERDR_ENV (must be '1') and HERDR_PANE_ID (non-empty). The herdr-only
/// spelling every pre-tmux caller and test uses. Production reaches the probe
/// through `herding_transport_probe_for` with the configured kind, so this name
/// survives for its callers' sake (tests, and any herdr-only caller later).
#[allow(dead_code)]
pub(crate) fn herding_transport_probe(
    env: &dyn Fn(&str) -> Option<String>,
) -> (bool, String, Option<String>) {
    herding_transport_probe_for(TransportKind::Herdr, env)
}

/// tmux-herding-transport D1: the same probe for a KNOWN transport. `kind`
/// comes from `herding.transport`, never from the environment — with the key
/// absent this is the herdr arm and the tmux variables are never read.
pub(crate) fn herding_transport_probe_for(
    kind: TransportKind,
    env: &dyn Fn(&str) -> Option<String>,
) -> (bool, String, Option<String>) {
    match kind {
        TransportKind::Herdr => {
            let pane_id = env("HERDR_PANE_ID").filter(|s| !s.is_empty());
            let herdr_env = env("HERDR_ENV");
            match herdr_env.as_deref() {
                Some("1") => match pane_id {
                    Some(pane) => (
                        true,
                        format!("HERDR_ENV=1 and HERDR_PANE_ID={pane} are set"),
                        Some(pane),
                    ),
                    None => (
                        false,
                        "HERDR_PANE_ID is not set — this session is not inside a herdr pane".into(),
                        None,
                    ),
                },
                Some("") | None => (
                    false,
                    "HERDR_ENV is not set — this session is not inside a herdr pane".into(),
                    pane_id,
                ),
                Some(_) => (
                    false,
                    "HERDR_ENV is not 1 — this session is not inside a herdr pane".into(),
                    pane_id,
                ),
            }
        }
        TransportKind::Tmux => {
            // tmux exports $TMUX to every pane and $TMUX_PANE as the pane id —
            // both non-empty is "inside a pane".
            let pane_id = env("TMUX_PANE").filter(|s| !s.is_empty());
            match env("TMUX").filter(|s| !s.is_empty()) {
                Some(_) => match pane_id {
                    Some(pane) => (
                        true,
                        format!("TMUX and TMUX_PANE={pane} are set"),
                        Some(pane),
                    ),
                    None => (
                        false,
                        "TMUX_PANE is not set — this session is not inside a tmux pane".into(),
                        None,
                    ),
                },
                None => (
                    false,
                    "TMUX is not set — this session is not inside a tmux pane".into(),
                    pane_id,
                ),
            }
        }
    }
}

fn undeclared_agent_reason(cfg: &Value, name: &str) -> Option<String> {
    use crate::herding::wave::{AgentCommandError, resolve_agent_command};
    match resolve_agent_command(cfg, Some(name)) {
        Err(AgentCommandError::UnknownAgent { known, .. }) => {
            Some(format!("unknown herding agent {name:?} — herding.agents declares: {}", known.join(", ")))
        }
        _ => None,
    }
}

/// provenance: dispatch-prepare.mjs prepareDispatch(root, {...}). Throws only
/// on a malformed CALL; every legitimate cli-shaped / unconfigured-advisor /
/// native-unavailable / claim-ownership resolution is a typed {ok:false}
/// RETURN, not an exception.
pub(crate) fn prepare_dispatch(
    root: &Path,
    runtime: &str,
    kind: &str,
    cell_id: Option<&str>,
    worker: Option<&str>,
    force_ownership: bool,
    classification: Option<&str>,
    purpose: Option<&str>,
    record_it: bool,
    expertise: Option<&str>,
) -> D<Prepared> {
    prepare_dispatch_with_role(
        root,
        runtime,
        kind,
        None,
        cell_id,
        worker,
        force_ownership,
        classification,
        purpose,
        record_it,
        expertise,
    )
}

/// `prepare_dispatch` plus T012a's explicit `--role` override (store
/// 8ff6e79e).
///
/// An ARITY ADAPTER, never a second implementation: the ten-argument
/// spelling above is one call into this body with `role: None`, so the
/// no-role path is the same code every existing caller already runs and
/// cannot drift from it. It exists because "role absent" is the overwhelming
/// majority of call sites and threading a `None` through each of them would
/// buy nothing but churn in files this change has no business touching.
pub(crate) fn prepare_dispatch_with_role(
    root: &Path,
    runtime: &str,
    kind: &str,
    role: Option<&str>,
    cell_id: Option<&str>,
    worker: Option<&str>,
    force_ownership: bool,
    classification: Option<&str>,
    purpose: Option<&str>,
    record_it: bool,
    expertise: Option<&str>,
) -> D<Prepared> {
    prepare_dispatch_with_brief(
        root,
        runtime,
        kind,
        role,
        cell_id,
        worker,
        force_ownership,
        classification,
        purpose,
        record_it,
        expertise,
        None,
    )
}

/// `prepare_dispatch_with_role` plus the carried LaneBrief (slp-blind-lanes
/// E1/E2).
///
/// The SAME arity-adapter shape the eleven-argument spelling above already
/// uses for `role`, and for the same reason: "no brief" is every existing
/// call site, so threading a `None` through each of them would buy nothing
/// but churn in files this change has no business touching. There is exactly
/// one implementation — this body — so the no-brief path cannot drift from
/// the brief path.
pub(crate) fn prepare_dispatch_with_brief(
    root: &Path,
    runtime: &str,
    kind: &str,
    role: Option<&str>,
    cell_id: Option<&str>,
    worker: Option<&str>,
    force_ownership: bool,
    classification: Option<&str>,
    purpose: Option<&str>,
    record_it: bool,
    expertise: Option<&str>,
    brief: Option<&str>,
) -> D<Prepared> {
    prepare_dispatch_wire(
        root,
        runtime,
        kind,
        role,
        cell_id,
        worker,
        force_ownership,
        classification,
        purpose,
        record_it,
        expertise,
        brief,
        None,
        None,
        None,
        None,
    )
}

pub(crate) fn is_valid_semver(s: &str) -> bool {
    let parts: Vec<&str> = s.split('.').collect();
    if parts.len() != 3 {
        return false;
    }
    for part in parts {
        if part.is_empty() {
            return false;
        }
        if !part.chars().all(|c| c.is_ascii_digit()) {
            return false;
        }
        if part.len() > 1 && part.starts_with('0') {
            return false;
        }
    }
    true
}

pub(crate) fn resolve_main_commit(root: &Path) -> Option<String> {
    let try_ref = |target: &str| -> Option<String> {
        let out = std::process::Command::new("git")
            .args(["rev-parse", target])
            .current_dir(root)
            .stdin(std::process::Stdio::null())
            .output()
            .ok()?;
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !s.is_empty() {
                return Some(s);
            }
        }
        None
    };

    try_ref("refs/heads/main").or_else(|| try_ref("HEAD"))
}

pub(crate) const REVIEW_HEAD_UNKNOWN: &str = "unknown";

pub(crate) fn review_head_at(dir: &Path) -> String {
    let sha = std::process::Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(dir)
        .stdin(std::process::Stdio::null())
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
        .filter(|s| !s.is_empty());
    sha.unwrap_or_else(|| REVIEW_HEAD_UNKNOWN.to_string())
}

pub(crate) fn resolve_current_branch(root: &Path) -> Option<String> {
    let out = std::process::Command::new("git")
        .args(["rev-parse", "--abbrev-ref", "HEAD"])
        .current_dir(root)
        .stdin(std::process::Stdio::null())
        .output()
        .ok()?;
    if out.status.success() {
        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !s.is_empty() {
            return Some(s);
        }
    }
    None
}

pub(crate) fn deployment_prompt(release_version: &str) -> String {
    format!(
        "Deploy-stage execution brief\n\n\
        Authorized release version: {release_version}\n\n\
        You are the deployment worker. This dispatch is authorized to perform release mutations on the main branch.\n\n\
        Execute the authorized release command:\n\
        scripts/release.sh {release_version}\n\n\
        Run only that command; never run `bee dispatch authorize` yourself, because release.sh runs it and the permit works one time.\n\n\
        Wait for release CI to pass and verify the published release assets.\n"
    )
}

pub(crate) fn prepare_dispatch_wire(
    root: &Path,
    runtime: &str,
    kind: &str,
    role: Option<&str>,
    cell_id: Option<&str>,
    worker: Option<&str>,
    force_ownership: bool,
    classification: Option<&str>,
    purpose: Option<&str>,
    record_it: bool,
    expertise: Option<&str>,
    // Already resolved and trimmed by `resolve_brief_file`, which refuses
    // every kind but `advisor` — so this is `None` for every other kind by
    // the time it reaches here.
    brief: Option<&str>,
    feature: Option<&str>,
    stage: Option<&str>,
    session_id: Option<&str>,
    release_version: Option<&str>,
) -> D<Prepared> {
    prepare_dispatch_wire_out(
        root,
        runtime,
        kind,
        role,
        cell_id,
        worker,
        force_ownership,
        classification,
        purpose,
        record_it,
        expertise,
        brief,
        feature,
        stage,
        session_id,
        release_version,
        None,
    )
}

pub(crate) fn prepare_dispatch_wire_out(
    root: &Path,
    runtime: &str,
    kind: &str,
    role: Option<&str>,
    cell_id: Option<&str>,
    worker: Option<&str>,
    force_ownership: bool,
    classification: Option<&str>,
    purpose: Option<&str>,
    record_it: bool,
    expertise: Option<&str>,
    brief: Option<&str>,
    feature: Option<&str>,
    stage: Option<&str>,
    session_id: Option<&str>,
    release_version: Option<&str>,
    prompt_out: Option<&str>,
) -> D<Prepared> {
    // The runtime/kind gates already fired in the probe (validate() owns those
    // bytes), so both are known-good here.
    debug_assert!(RUNTIMES.contains(&runtime) && DISPATCH_KINDS.contains(&kind));

    if release_version.is_some() && (kind == "cell" || stage != Some("deployment")) {
        let mut r = Map::new();
        r.insert("ok".into(), Value::Bool(false));
        r.insert("type".into(), Value::String("refused".into()));
        r.insert("reason".into(), Value::String("release_version_not_permitted".into()));
        r.insert("fix".into(), Value::String("--release-version is permitted only on stage deployment under role deploy.".into()));
        return Ok(Prepared::Value(Value::Object(r)));
    }

    let orig_role = role;
    let mut cell: Option<Value> = None;
    let mut ownership_override: Option<Value> = None;
    let mut resolved_worker: Option<String> = None;

    let default_reviewer_expertise = if kind == "reviewer"
        && (expertise.is_none() || expertise.is_some_and(|e| e.trim().is_empty()))
        && (brief.is_none() || brief.is_some_and(|b| b.trim().is_empty()))
    {
        reviewer_default_expertise_block(root)
    } else {
        None
    };
    let expertise = expertise.filter(|e| !e.trim().is_empty()).or(default_reviewer_expertise.as_deref());

    if kind == "cell" {
        let Some(cell_id) = cell_id else {
            return Ok(Prepared::Thrown(
                "dispatch prepare: --cell is required when --kind cell.".to_string(),
            ));
        };
        let Some(loaded) = read_cell(root, cell_id)? else {
            return Ok(Prepared::Thrown(format!(
                "dispatch prepare: cell \"{cell_id}\" not found."
            )));
        };
        let Some(worker) = worker.filter(|w| !js_trim(w).is_empty()) else {
            return Ok(Prepared::Thrown(
                "dispatch prepare: --worker is required when --kind cell.".to_string(),
            ));
        };
        let trimmed = js_trim(worker).to_string();
        let ownership = check_cell_claim_ownership(&loaded, &trimmed);
        if !ownership.ok && !force_ownership {
            let mut refusal = Map::new();
            refusal.insert("ok".into(), Value::Bool(false));
            refusal.insert("type".into(), Value::String("refused".into()));
            refusal.insert("reason".into(), Value::String("claim_ownership".into()));
            refusal.insert(
                "code".into(),
                ownership.code.map(|c| Value::String(c.into())).unwrap_or(Value::Null),
            );
            refusal.insert("status".into(), ownership.status);
            refusal.insert("owner".into(), ownership.owner);
            refusal.insert("fix".into(), Value::String(ownership.reason));
            return Ok(Prepared::Value(Value::Object(refusal)));
        }
        if force_ownership {
            let mut ov = Map::new();
            ov.insert("forced_by".into(), Value::String(trimmed.clone()));
            ov.insert("bypassed".into(), Value::Bool(!ownership.ok));
            ov.insert(
                "code".into(),
                if ownership.ok {
                    Value::Null
                } else {
                    ownership.code.map(|c| Value::String(c.into())).unwrap_or(Value::Null)
                },
            );
            ov.insert(
                "owner_bypassed".into(),
                if ownership.ok { Value::Null } else { ownership.owner.clone() },
            );
            ov.insert(
                "status_bypassed".into(),
                if ownership.ok { Value::Null } else { ownership.status.clone() },
            );
            ov.insert("transferred".into(), Value::Bool(false));
            ov.insert("note".into(), Value::String("advisory bypass only — cell.trace.worker (the actual claim owner) was NOT transferred; no correct transfer primitive exists on this ownership axis (see comment above).".into()));
            ownership_override = Some(Value::Object(ov));
        }
        // slp-contract S4 (D3, store 9c0104e0) — the SECOND door of the
        // contract-citation tripwire, running the SAME shared check the
        // claim body runs (`cells::contract_citation_refusal`), never a
        // second copy of the walk. Why both: a cell claimed BEFORE its
        // cited decision was superseded, or before a trigger keyed to it
        // reopened, slips a claim-only check entirely — the claim door
        // cannot see that window — and D3's letter names the dispatch.
        //
        // Placed AFTER the ownership refusal on the same ordering principle
        // the claim door uses: who owns the claim is a fact about the
        // caller and answers first; the citations are a fact about the
        // cell. `--force-ownership` deliberately does not reach here — that
        // flag is an ownership bypass and nothing else.
        if let Some(refusal) =
            crate::verbs::cells::contract_citation_refusal(root, cell_id, Some(&loaded))
        {
            let mut r = Map::new();
            r.insert("ok".into(), Value::Bool(false));
            r.insert("type".into(), Value::String("refused".into()));
            r.insert("reason".into(), Value::String(refusal.code.to_ascii_lowercase()));
            r.insert("code".into(), Value::String(refusal.code.to_string()));
            r.insert("cell".into(), Value::String(cell_id.to_string()));
            r.insert("fix".into(), Value::String(refusal.message));
            return Ok(Prepared::Value(Value::Object(r)));
        }
        resolved_worker = Some(trimmed);
        cell = Some(loaded);
    }

    let resolved_feature: Option<String> = if kind == "cell" {
        cell.as_ref()
            .and_then(|c| match vget(c, "feature") {
                Some(Value::String(s)) if !s.is_empty() => Some(s.clone()),
                _ => None,
            })
            .or_else(|| {
                feature
                    .map(|f| js_trim(f).to_string())
                    .filter(|f| !f.is_empty())
            })
    } else {
        feature
            .map(|f| js_trim(f).to_string())
            .filter(|f| !f.is_empty())
            .or_else(|| {
                crate::verbs::state_group::session_binding(session_id, root)
                    .ok()
                    .and_then(|(_sid, bound)| bound)
            })
    };

    struct V2DispatchInfo {
        feature: String,
        stage: Option<String>,
        planned_role: String,
        plan_sha256: String,
        roster_sha256: String,
        role_reroute_decision: Option<String>,
        release_version: Option<String>,
        main_commit: Option<String>,
    }

    let mut v2_info: Option<V2DispatchInfo> = None;
    let mut v2_effective_role: Option<String> = None;

    if stage == Some("deployment") || release_version.is_some() {
        let has_approved_role_plan = resolved_feature
            .as_deref()
            .and_then(|feat| crate::verbs::state_group::get_approved_role_plan(root, feat))
            .is_some();
        if !has_approved_role_plan {
            let mut r = Map::new();
            r.insert("ok".into(), Value::Bool(false));
            r.insert("type".into(), Value::String("refused".into()));
            r.insert("reason".into(), Value::String("role_plan_required".into()));
            if let Some(feat) = resolved_feature.as_deref() {
                r.insert("feature".into(), Value::String(feat.to_string()));
            }
            r.insert("stage".into(), Value::String("deployment".into()));
            let plan_path = match resolved_feature.as_deref() {
                Some(feat) => format!("docs/history/{feat}/plan.md"),
                None => "docs/history/<feature>/plan.md".to_string(),
            };
            r.insert(
                "fix".into(),
                Value::String(format!(
                    "stage deployment requires an approved v2 plan with a role plan; add a ## Role assignments section to {plan_path} and run bee gate --preview."
                )),
            );
            return Ok(Prepared::Value(Value::Object(r)));
        }
    }

    if let Some(feat) = resolved_feature.as_deref()
        && let Some(role_plan) = crate::verbs::state_group::get_approved_role_plan(root, feat) {
            // 1. Verify runtime matches
            let plan_runtime = role_plan
                .get("runtime")
                .and_then(Value::as_str)
                .unwrap_or_default();
            if plan_runtime != runtime {
                let mut r = Map::new();
                r.insert("ok".into(), Value::Bool(false));
                r.insert("type".into(), Value::String("refused".into()));
                r.insert("reason".into(), Value::String("role_plan_runtime_mismatch".into()));
                r.insert("feature".into(), Value::String(feat.to_string()));
                r.insert("runtime".into(), Value::String(runtime.to_string()));
                r.insert("plan_runtime".into(), Value::String(plan_runtime.to_string()));
                r.insert("fix".into(), Value::String(format!(
                    "feature \"{feat}\" approved role plan is for runtime \"{plan_runtime}\", not \"{runtime}\". Revise plan.md for runtime \"{runtime}\" and approve a new revision."
                )));
                return Ok(Prepared::Value(Value::Object(r)));
            }

            // 2. Verify roster is fresh
            let table = crate::verbs::models_group::team_table(root, Some(runtime)).ok();
            let runtimes_arr = table.as_ref().and_then(|t| t.get("runtimes")).and_then(Value::as_array);
            let rt_entry = runtimes_arr.and_then(|arr| arr.iter().find(|r| r.get("runtime").and_then(Value::as_str) == Some(runtime)));
            let roles_arr = rt_entry.and_then(|r| r.get("roles")).and_then(Value::as_array);

            let expected_roster_sha = if let Some(arr) = roles_arr {
                let (sha, _) = crate::verbs::state_group::compute_canonical_roster_sha256(arr);
                sha
            } else {
                String::new()
            };

            let plan_roster_sha = role_plan
                .get("roster_sha256")
                .and_then(Value::as_str)
                .unwrap_or_default();
            if plan_roster_sha != expected_roster_sha {
                let mut r = Map::new();
                r.insert("ok".into(), Value::Bool(false));
                r.insert("type".into(), Value::String("refused".into()));
                r.insert("reason".into(), Value::String("role_plan_roster_stale".into()));
                r.insert("feature".into(), Value::String(feat.to_string()));
                r.insert("runtime".into(), Value::String(runtime.to_string()));
                r.insert("expected_roster_sha256".into(), Value::String(expected_roster_sha.clone()));
                r.insert("plan_roster_sha256".into(), Value::String(plan_roster_sha.to_string()));
                r.insert("fix".into(), Value::String(format!(
                    "roster digest mismatch for runtime \"{runtime}\" (expected {expected_roster_sha}, got {plan_roster_sha}). Update plan.md roster_sha256 to {expected_roster_sha} and approve."
                )));
                return Ok(Prepared::Value(Value::Object(r)));
            }

            let approved_packet = crate::verbs::cells::get_approved_preview_packet(root, feat);
            let plan_sha256 = role_plan
                .get("plan_sha256")
                .or_else(|| approved_packet.as_ref().and_then(|p| p.get("plan_sha256")))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();

            if kind == "cell" {
                let approved_packet = match approved_packet {
                    Some(p) => p,
                    None => {
                        let mut r = Map::new();
                        r.insert("ok".into(), Value::Bool(false));
                        r.insert("type".into(), Value::String("refused".into()));
                        r.insert("reason".into(), Value::String("planned_role_mismatch".into()));
                        r.insert("feature".into(), Value::String(feat.to_string()));
                        r.insert("fix".into(), Value::String(format!(
                            "approved preview packet not found for feature \"{feat}\""
                        )));
                        return Ok(Prepared::Value(Value::Object(r)));
                    }
                };

                let cell_id_str = cell_id.unwrap_or_default();
                let original_role = approved_packet
                    .get("cells")
                    .and_then(Value::as_array)
                    .and_then(|arr| {
                        arr.iter().find(|c| c.get("id").and_then(Value::as_str) == Some(cell_id_str))
                    })
                    .and_then(|c| c.get("role").and_then(Value::as_str));

                let Some(original_role) = original_role else {
                    let mut r = Map::new();
                    r.insert("ok".into(), Value::Bool(false));
                    r.insert("type".into(), Value::String("refused".into()));
                    r.insert("reason".into(), Value::String("planned_role_mismatch".into()));
                    r.insert("feature".into(), Value::String(feat.to_string()));
                    r.insert("cell".into(), Value::String(cell_id_str.to_string()));
                    r.insert("fix".into(), Value::String(format!(
                        "cell \"{cell_id_str}\" not found in approved preview packet for feature \"{feat}\""
                    )));
                    return Ok(Prepared::Value(Value::Object(r)));
                };

                let effective_role = match crate::verbs::cells::validate_cell_role_chain(original_role, cell.as_ref().unwrap()) {
                    Ok(r) => r,
                    Err(err) => {
                        let mut r = Map::new();
                        r.insert("ok".into(), Value::Bool(false));
                        r.insert("type".into(), Value::String("refused".into()));
                        r.insert("reason".into(), Value::String("planned_role_mismatch".into()));
                        r.insert("feature".into(), Value::String(feat.to_string()));
                        r.insert("cell".into(), Value::String(cell_id_str.to_string()));
                        r.insert("fix".into(), Value::String(format!(
                            "cell \"{cell_id_str}\" role chain invalid: {err}"
                        )));
                        return Ok(Prepared::Value(Value::Object(r)));
                    }
                };

                if let Some(declared_role) = role
                    && declared_role != effective_role {
                        let mut r = Map::new();
                        r.insert("ok".into(), Value::Bool(false));
                        r.insert("type".into(), Value::String("refused".into()));
                        r.insert("reason".into(), Value::String("planned_role_mismatch".into()));
                        r.insert("feature".into(), Value::String(feat.to_string()));
                        r.insert("cell".into(), Value::String(cell_id_str.to_string()));
                        r.insert("planned_role".into(), Value::String(effective_role.clone()));
                        r.insert("declared_role".into(), Value::String(declared_role.to_string()));
                        r.insert("fix".into(), Value::String(format!(
                            "cell \"{cell_id_str}\" planned effective role is \"{effective_role}\", but dispatch declared \"{declared_role}\". FIX: use planned role or run bee cells reroute."
                        )));
                        return Ok(Prepared::Value(Value::Object(r)));
                    }

                let role_reroute_decision = cell.as_ref()
                    .and_then(|c| c.get("role_reroutes"))
                    .and_then(Value::as_array)
                    .filter(|arr| !arr.is_empty())
                    .and_then(|arr| arr.last())
                    .and_then(|entry| entry.get("decision"))
                    .and_then(Value::as_str)
                    .map(str::to_string);

                v2_effective_role = Some(effective_role.clone());
                v2_info = Some(V2DispatchInfo {
                    feature: feat.to_string(),
                    stage: stage.map(str::to_string),
                    planned_role: effective_role,
                    plan_sha256,
                    roster_sha256: expected_roster_sha,
                    role_reroute_decision,
                    release_version: None,
                    main_commit: None,
                });
            } else {
                let Some(stage_name) = stage else {
                    let mut r = Map::new();
                    r.insert("ok".into(), Value::Bool(false));
                    r.insert("type".into(), Value::String("refused".into()));
                    r.insert("reason".into(), Value::String("stage_required".into()));
                    r.insert("feature".into(), Value::String(feat.to_string()));
                    r.insert("fix".into(), Value::String(format!(
                        "non-cell dispatch for feature \"{feat}\" with approved v2 role plan requires --stage <stage>. FIX: provide the approved stage name."
                    )));
                    return Ok(Prepared::Value(Value::Object(r)));
                };

                let stages = match role_plan.get("stages").and_then(Value::as_array) {
                    Some(s) => s,
                    None => {
                        let mut r = Map::new();
                        r.insert("ok".into(), Value::Bool(false));
                        r.insert("type".into(), Value::String("refused".into()));
                        r.insert("reason".into(), Value::String("stage_unknown".into()));
                        r.insert("feature".into(), Value::String(feat.to_string()));
                        r.insert("fix".into(), Value::String(format!(
                            "no stages found in role plan for feature \"{feat}\""
                        )));
                        return Ok(Prepared::Value(Value::Object(r)));
                    }
                };

                let stage_entry = match stages.iter().find(|s| s.get("stage").and_then(Value::as_str) == Some(stage_name)) {
                    Some(e) => e,
                    None => {
                        let mut r = Map::new();
                        r.insert("ok".into(), Value::Bool(false));
                        r.insert("type".into(), Value::String("refused".into()));
                        r.insert("reason".into(), Value::String("stage_unknown".into()));
                        r.insert("feature".into(), Value::String(feat.to_string()));
                        r.insert("stage".into(), Value::String(stage_name.to_string()));
                        r.insert("fix".into(), Value::String(format!(
                            "stage \"{stage_name}\" is not defined in feature \"{feat}\" role plan. FIX: supply one of the approved stages or revise plan.md."
                        )));
                        return Ok(Prepared::Value(Value::Object(r)));
                    }
                };

                let classification_str = stage_entry
                    .get("classification")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                if classification_str == "not-applicable" {
                    let mut r = Map::new();
                    r.insert("ok".into(), Value::Bool(false));
                    r.insert("type".into(), Value::String("refused".into()));
                    r.insert("reason".into(), Value::String("stage_not_applicable".into()));
                    r.insert("feature".into(), Value::String(feat.to_string()));
                    r.insert("stage".into(), Value::String(stage_name.to_string()));
                    r.insert("fix".into(), Value::String(format!(
                        "stage \"{stage_name}\" is classified as not-applicable for feature \"{feat}\". FIX: do not dispatch this stage, or revise plan.md."
                    )));
                    return Ok(Prepared::Value(Value::Object(r)));
                }

                let stage_role = stage_entry
                    .get("role")
                    .and_then(Value::as_str)
                    .unwrap_or_default();

                if let Some(declared_role) = role
                    && declared_role != stage_role {
                        let mut r = Map::new();
                        r.insert("ok".into(), Value::Bool(false));
                        r.insert("type".into(), Value::String("refused".into()));
                        r.insert("reason".into(), Value::String("planned_role_mismatch".into()));
                        r.insert("feature".into(), Value::String(feat.to_string()));
                        r.insert("stage".into(), Value::String(stage_name.to_string()));
                        r.insert("planned_role".into(), Value::String(stage_role.to_string()));
                        r.insert("declared_role".into(), Value::String(declared_role.to_string()));
                        r.insert("fix".into(), Value::String(format!(
                            "stage \"{stage_name}\" requires role \"{stage_role}\", got \"{declared_role}\". FIX: dispatch with --role {stage_role}."
                        )));
                        return Ok(Prepared::Value(Value::Object(r)));
                    }

                if stage_name == "deployment" {
                    let Some(ver) = release_version else {
                        let mut r = Map::new();
                        r.insert("ok".into(), Value::Bool(false));
                        r.insert("type".into(), Value::String("refused".into()));
                        r.insert("reason".into(), Value::String("release_version_required".into()));
                        r.insert("feature".into(), Value::String(feat.to_string()));
                        r.insert("stage".into(), Value::String("deployment".into()));
                        r.insert("fix".into(), Value::String("stage deployment requires --release-version <MAJOR.MINOR.PATCH>.".into()));
                        return Ok(Prepared::Value(Value::Object(r)));
                    };
                    if !is_valid_semver(ver) {
                        let mut r = Map::new();
                        r.insert("ok".into(), Value::Bool(false));
                        r.insert("type".into(), Value::String("refused".into()));
                        r.insert("reason".into(), Value::String("release_version_invalid".into()));
                        r.insert("feature".into(), Value::String(feat.to_string()));
                        r.insert("stage".into(), Value::String("deployment".into()));
                        r.insert("release_version".into(), Value::String(ver.to_string()));
                        r.insert("fix".into(), Value::String(format!("\"{ver}\" is not valid semver (MAJOR.MINOR.PATCH with no leading zeros).")));
                        return Ok(Prepared::Value(Value::Object(r)));
                    }
                    let branch = resolve_current_branch(root);
                    if branch.as_deref() != Some("main") {
                        let mut r = Map::new();
                        r.insert("ok".into(), Value::Bool(false));
                        r.insert("type".into(), Value::String("refused".into()));
                        r.insert("reason".into(), Value::String("main_branch_required".into()));
                        r.insert("feature".into(), Value::String(feat.to_string()));
                        r.insert("stage".into(), Value::String("deployment".into()));
                        if let Some(b) = branch {
                            r.insert("branch".into(), Value::String(b));
                        }
                        r.insert("fix".into(), Value::String("stage deployment requires control root to be on branch \"main\".".into()));
                        return Ok(Prepared::Value(Value::Object(r)));
                    }
                }

                let main_commit = resolve_main_commit(root);
                v2_effective_role = Some(stage_role.to_string());
                v2_info = Some(V2DispatchInfo {
                    feature: feat.to_string(),
                    stage: Some(stage_name.to_string()),
                    planned_role: stage_role.to_string(),
                    plan_sha256,
                    roster_sha256: expected_roster_sha,
                    role_reroute_decision: None,
                    release_version: release_version.map(str::to_string),
                    main_commit,
                });
            }
        }

    let role = if role.is_some() {
        role
    } else {
        v2_effective_role.as_deref()
    };

    let feature_for_worktree = resolved_feature
        .clone()
        .or_else(|| {
            cell.as_ref()
                .and_then(|c| match vget(c, "feature") {
                    Some(Value::String(s)) if !s.is_empty() => Some(s.clone()),
                    _ => None,
                })
        })
        .or_else(|| {
            cell_id
                .and_then(|cid| read_cell(root, cid).ok().flatten())
                .and_then(|c| match vget(&c, "feature") {
                    Some(Value::String(s)) if !s.is_empty() => Some(s.clone()),
                    _ => None,
                })
        })
        .or_else(|| match crate::fsutil::read_json(&root.join(".bee").join("state.json")) {
            crate::fsutil::ReadJson::Parsed(state) => match state.get("feature") {
                Some(Value::String(s)) if !s.is_empty() => Some(s.clone()),
                _ => None,
            },
            _ => None,
        });

    let worktree_location: Option<(String, String)> = feature_for_worktree
        .and_then(|feature| {
            crate::verbs::status_full::find_granted_worktree_for_feature(root, &feature)
                .map(|(_id, worktree_root)| (worktree_root, root.to_string_lossy().into_owned()))
        });

    // D2 (06e49368): the default slot resolves ONCE, through an explicit arm.
    // A kind with no arm refuses here — it never falls through onto the
    // advisor slot. Unreachable today (both gates enum-check `kind` against
    // DISPATCH_KINDS); it exists so that adding a fifth kind without its
    // mapping is a typed refusal instead of silent work on the wrong model.
    let Some(default_slot) = slot_for_kind(kind) else {
        return Ok(Prepared::Value(unmapped_kind_refusal(kind)));
    };
    let models = read_models(root)?;
    let cfg = Value::Object(read_config_raw(root));
    // T012a: a `--role` naming a role nothing configures is REFUSED, never
    // resolved onto some other role's model. Same FIX shape as the
    // model-guard's marker refusal, and — the part that used to be a comment
    // rather than a fact — the SAME predicate, `known_role_named`, answer and
    // all. This door asked a plain `contains` while the guard asked
    // `eq_ignore_ascii_case`, so `--role Generation` was refused here while
    // `[bee-tier: Generation]` was admitted and resolved there: one typo, two
    // answers, through the two doors that share this predicate precisely so
    // that cannot happen.
    //
    // The answer carries the CONFIG's own spelling, and `role` is rebound to
    // it for the rest of this function. That is load-bearing rather than
    // cosmetic: every downstream read — the advisor branch's `role ==
    // Some(ADVISOR_ROLE)`, the resolved role list, the `[bee-tier: …]` marker
    // stamped on the payload, `economics.logical_tier` — has to be a key the
    // resolver can look up, exactly as `classify_marker` hands the guard one.
    // Admitting a spelling here without normalizing it would have moved the
    // two-answers defect one line down instead of closing it.
    //
    // lane-model-diversity D2 (store `23de5362`) — SEAT FALL-THROUGH, at the
    // ADVISOR door and nowhere else. A blind lane or a hat asks for its own
    // seat (`--role lane-3`, `--role hat-risks`); a host that has not
    // configured that seat still has to get an advisor rather than a refusal,
    // because the seats exist to let an operator OPT IN to model diversity and
    // an un-opted host must keep working exactly as it did.
    //
    // Three properties make this narrow rather than a hole in T012a:
    //
    //   * Only the eight `SEAT_ROLES` names (closed constant) fall through, so
    //     a typo'd `hat-risk` is still refused instead of quietly running on
    //     the advisor's model.
    //   * Only when the seat's own slot RESOLVES NOTHING — absent, null, or a
    //     shape `resolve_configured` reads as nothing. A configured seat
    //     resolves its own model and stamps its own marker (D4).
    //   * Only on the advisor kind. `default_slot` is `slot_for_kind(kind)`,
    //     and `advisor` is the one kind that maps to the advisor slot (see
    //     `slot_map_tests::only_the_advisor_arm_resolves_the_advisor_slot`), so
    //     `--kind gather --role lane-3` keeps T012a's refusal untouched.
    //
    // The fall-through REBINDS the canonical role to `advisor` rather than
    // walking `[seat, advisor]` through `resolve_role_named`: that walk's last
    // entry lands on the `Resolved::Budget` floor, which would hand an
    // unconfigured advisor the session model — verbatim the outcome
    // `4faf1de9` forbids. Rebinding lands on the advisor arm below, so the
    // advisor keeps its own one-name walk AND its `advisor_not_configured`
    // refusal for free.
    //
    // Nothing here reads a slot's `description`: that field is display-only
    // (`hooks/model_guard::role_slot_description`) and `normalize_models` has
    // already dropped it before `models` exists. D3's "a hat states its
    // purpose" is enforced as a `bee doctor` advisory over the RAW config
    // instead, so no resolution, guard, or dispatch decision depends on it.
    let fallen_through_seat: Option<&'static str> = match role {
        Some(declared) if default_slot == ADVISOR_ROLE => seat_role_named(declared)
            .filter(|_| !role_slot_resolves(&models, runtime, declared, kind)),
        _ => None,
    };
    let canonical_role: Option<String> = match role {
        Some(_) if fallen_through_seat.is_some() => Some(ADVISOR_ROLE.to_string()),
        Some(declared) => match known_role_named(&models, runtime, declared) {
            Some(canonical) => Some(canonical),
            None => {
                let roles = role_list(&models, runtime);
                let mut refusal = Map::new();
                refusal.insert("ok".into(), Value::Bool(false));
                refusal.insert("type".into(), Value::String("refused".into()));
                refusal.insert("reason".into(), Value::String("role_not_configured".into()));
                refusal.insert("role".into(), Value::String(declared.to_string()));
                refusal.insert("fix".into(), Value::String(format!(
                    "--role \"{declared}\" names a role nothing configures — team.{runtime} in .bee/config.json carries no \"{declared}\" entry, so the dispatch would select no model while the record asserted the caller had chosen one. FIX: name a configured role ({roles}), or configure this one — add \"{declared}\": \"<model>\" to team.{runtime} in .bee/config.json. Any role name you configure is legal; bee holds no fixed list."
                )));
                return Ok(Prepared::Value(Value::Object(refusal)));
            }
        },
        None => None,
    };
    // Unreachable as `None` when `role` was `Some` — that arm returned above.
    let role: Option<&str> = canonical_role.as_deref();
    // T012a (store 8ff6e79e): an explicit `--role` names the slot to resolve
    // OUTRIGHT, so neither the kind's default slot nor the cell's own
    // recorded value is consulted — the caller stating the job is the most
    // specific signal there is. Absent, this whole expression is the code
    // that stood here before, so every existing invocation keeps its bytes.
    //
    // What this buys is the reachability D12 asked for without D12's fifth
    // kind: `--kind gather --role extraction` resolves the extraction slot
    // and returns bee-scout, so every rendered bee agent is reachable
    // through the one door instead of one of them being rendered,
    // onboarded and documented while prepare could never return it.
    //
    // D3 (store 3c9d6262) — the WORK declares its job. A `--kind cell`
    // dispatch reads the cell's own `role` (required since mrs-8) and that
    // name HEADS the ordered list resolved below. Precedence, most specific
    // first: an explicit `--role` names the slot outright; else the cell's
    // declared role; else the kind's default slot.
    //
    // A role-LESS cell — every record written before mrs-8 — keeps the exact
    // path it had: its recorded `tier` still selects, still stamps
    // `tier_source: "cell"`, and still earns the `tier_not_configured`
    // refusal below. `tier` is not retired here (that is a later slice); this
    // changes which value a role-CARRYING cell resolves from, nothing else.
    // `from_role` is what tells the two apart downstream — the observable
    // `tier_source` vocabulary is unchanged at {flag, cell, default}.
    let (tier_token, tier_source, from_role) = if let Some(v2) = &v2_info {
        let ts = if orig_role.is_some() {
            "flag"
        } else if kind == "cell" {
            "cell"
        } else {
            "default"
        };
        (v2.planned_role.as_str(), ts, true)
    } else {
        match role {
            Some(role) => (role, "flag", false),
            None => {
                if kind == "cell" {
                    match recorded_str(cell.as_ref(), "role") {
                        Some(r) => (r, "cell", true),
                        None => match recorded_str(cell.as_ref(), "tier") {
                            Some(t) => (t, "cell", false),
                            None => (default_slot, "default", false),
                        },
                    }
                } else {
                    (default_slot, "default", false)
                }
            }
        }
    };
    // The advisor slot keeps its own resolver (never budget, never a tier
    // fallback). The condition reads the ROLE rather than the kind so an
    // explicit `--role advisor` reaches it too, and `--kind advisor --role
    // <other>` does not: with no `--role` it is exactly `kind == "advisor"`,
    // because `slot_for_kind("advisor")` is the advisor slot.
    //
    // gather-reads-the-read-slot D2/D3 — a `--kind gather` with NO `--role`,
    // the one dispatch whose asked name (`read`) is a name bee ships no
    // built-in model for. It records the winner just below, and pins its
    // agent by kind further down.
    let default_gather = kind == "gather" && role.is_none();
    // Which name in the list actually WON. Set on the cell-role path and on
    // the DEFAULT-GATHER path (D2) — the two whose asked name may be one bee
    // ships no built-in model for. `read` is not in `default_models("claude")`,
    // so a marker saying `read` on a host with no `read` key names nothing the
    // guard can resolve back, and the guard would refuse the dispatch bee
    // itself prepared. Every other path asks for one name (or
    // `[review, generation]`, whose fall-through predates this feature) and
    // must keep stamping the exact token it always stamped.
    let mut resolved_role: Option<&str> = None;
    // D5 (store `97ce5225`) — ESCALATION, read off the cell's flag rather
    // than off a tier value. `ceiling` used to arrive here as `tier_token`
    // and mean "run on the session model"; now the cell says so directly
    // (`crate::verbs::cells::cell_is_escalated` — the one predicate the 40%
    // ration reads too, so the cell that charges the budget and the cell
    // that spends it are the same set).
    //
    // Precedence is unchanged: an explicit `--role` names the slot OUTRIGHT,
    // so it still wins over the cell's own marking — including `--role
    // ceiling`, which stays the escalation door for a dispatch with no cell
    // behind it (a gather or a reviewer run on the session model). The flag
    // is read only on a `--kind cell` dispatch with no `--role`, which is
    // exactly the shape that used to read the cell's recorded `tier`.
    let escalated_cell = orig_role.is_none()
        && kind == "cell"
        && cell.as_ref().map(crate::verbs::cells::cell_is_escalated).unwrap_or(false);
    // REVIEW P1-A — the escalation word is read off the CALLER or the FLAG,
    // never off a name the cell DECLARED.
    //
    // `tier_token` is one variable carrying three different provenances, and
    // `from_role` is the only thing that tells them apart. On the `from_role`
    // path it is the cell's own `role` string, and validation is deliberately
    // membership-blind there (D2, store `06e49368`: the role set is OPEN, so
    // any non-empty name is legal at add time). Testing `tier_token ==
    // ESCALATION_WORD` without this guard therefore let a cell escalate
    // ITSELF by declaring `role: "ceiling"` — `Resolved::Inherit`, the
    // session model, no `model` parameter — while `cell_is_escalated` read
    // false for the same record and every counter that enforces the 40%
    // ration (`escalation_share_after`, `role_mix`,
    // `ceiling_scarcity_warning`) missed it. Measured on a seven-cell feature
    // with six such cells: 86% escalated, and the refusal never fired.
    //
    // The two legitimate spellings both survive, because neither is
    // `from_role`: an explicit `--role ceiling` is `tier_source: "flag"`, and
    // a pre-migration record's `tier: "ceiling"` is already `escalated_cell`
    // through `cell_is_escalated`'s legacy read.
    //
    // Narrowing HERE rather than refusing the name at `verbs::cells::validate`
    // is the deliberate call: D5 took `ceiling` off the role axis entirely, so
    // a cell declaring it is just a role nothing configures, and this arm is
    // what makes `resolve_role_named`'s standing promise ("it warns and falls
    // through like any other") true of the shipped code. The alternative —
    // a reserved name validation rejects — would put one closed word back in
    // the open set D2 locks, and closes the hole only for cells authored
    // after it lands.
    let escalation_asked = tier_token == ESCALATION_WORD && !from_role;
    let (resolved, is_escalated) = if role == Some(ADVISOR_ROLE) || (role.is_none() && kind == "advisor")
    {
        let r = match resolve_advisor(&models, runtime) {
            Some(r) => r,
            None => {
                let mut refusal = Map::new();
                refusal.insert("ok".into(), Value::Bool(false));
                refusal.insert("reason".into(), Value::String("advisor_not_configured".into()));
                refusal.insert("fix".into(), Value::String(format!(
                    "set team.{runtime}.advisor in .bee/config.json to enable an advisor consult (resolveAdvisor never falls back to another tier)."
                )));
                return Ok(Prepared::Value(Value::Object(refusal)));
            }
        };
        (r, false)
    } else if escalated_cell || escalation_asked {
        // `Resolved::Inherit` IS "the session model": the payload built
        // below carries no `model` parameter and no herding command, on
        // either runtime. An escalated cell never walks the role list at
        // all — the escalation outranks whatever job name the cell declares,
        // which is what "run on the session model" has always meant.
        (Resolved::Inherit, true)
    } else {
        // A recorded TIER that nothing configures is still a refusal: a cost
        // word bee cannot resolve was never a fall-through, and pre-mrs-8
        // records keep that answer exactly. A recorded ROLE is the opposite
        // by construction — D2's open set says an unresolvable name YIELDS to
        // the next, and D3 bounds the cost of a bad guess at "ran on the
        // normal model", so `from_role` never reaches this door.
        if tier_source == "cell" && !from_role && !is_cell_tier_configured(&models, runtime, tier_token)
        {
            let mut refusal = Map::new();
            refusal.insert("ok".into(), Value::Bool(false));
            refusal.insert("type".into(), Value::String("refused".into()));
            refusal.insert("reason".into(), Value::String("tier_not_configured".into()));
            refusal.insert("tier".into(), Value::String(tier_token.to_string()));
            refusal.insert("fix".into(), Value::String(format!(
                "set team.{runtime}.{tier_token} in .bee/config.json to configure this tier."
            )));
            return Ok(Prepared::Value(Value::Object(refusal)));
        }
        // 561e1bda: the cell's own role heads the cell-execution list; every
        // other caller asks the tier-shaped question it always asked. Both
        // walk the ONE resolver, and the walk hands back the name that won.
        let roles =
            if from_role { cell_role_list(tier_token) } else { tier_role_list(tier_token) };
        let (winner, r) = resolve_role_named(&models, &roles, runtime, kind);
        if from_role || default_gather {
            resolved_role = winner;
        }
        if let Resolved::Refused { slot } = &r {
            // pi-support D5: on pi a cli slot is refused for its RUNTIME, not
            // for its purpose — `{kind:"cli"}` has no herding pane behind it
            // on any kind, so the refusal that names the herding requirement
            // is the useful one for a gather as much as for a cell.
            if is_herding_only_runtime(runtime) {
                return Ok(Prepared::Value(requires_herding_refusal(runtime, slot, &r, false)));
            }
            let mut refusal = Map::new();
            refusal.insert("ok".into(), Value::Bool(false));
            refusal.insert("type".into(), Value::String("refused".into()));
            refusal.insert("reason".into(), Value::String("cli_tier_gather_only".into()));
            refusal.insert("slot".into(), Value::String(slot.clone()));
            refusal.insert("fix".into(), Value::String(CLI_REFUSAL_FIX.into()));
            return Ok(Prepared::Value(Value::Object(refusal)));
        }
        (r, false)
    };
    let lane: Option<&str> = if kind == "cell" {
        cell.as_ref().and_then(|c| vget(c, "lane")).and_then(Value::as_str)
    } else {
        None
    };
    let mut resolved = resolved;
    let effort_choice = match &mut resolved {
        Resolved::Model { effort, .. } | Resolved::Native { effort, .. } => {
            let choice = effort_for_dispatch(effort.as_deref(), kind, lane);
            *effort = choice.effort.clone();
            Some(choice)
        }
        _ => None,
    };

    // THE NAME THE DISPATCH TRAVELS UNDER — the role that resolved, which on
    // every path but a fallen-through cell role is the token asked for.
    //
    // It matters because `hooks/model_guard.rs` reads the `[bee-tier: …]`
    // marker back and DENIES a name nothing configures: a cell declaring
    // `role: "code"` on a host that carries no `code` key runs on that host's
    // `generation` model, and a marker still saying "code" would have the
    // guard refuse the dispatch bee itself just prepared. The marker names
    // the model channel; `tier_source` still says who chose it, and the cell
    // record still carries the job the work declared.
    //
    // An ESCALATED dispatch travels under the escalation word, never under
    // the cell's job role. The payload's marker says `[bee-tier: ceiling]`
    // and `economics.logical_tier` has to say the same thing, or the guard's
    // audit line resolves one name while the marker carries another.
    let marker_role: &str =
        if is_escalated { ESCALATION_WORD } else { resolved_role.unwrap_or(tier_token) };

    if runtime == "codex" && kind == "cell"
        && classification == Some("native_hook_input_opaque")
        && !matches!(&resolved, Resolved::Herding { .. } | Resolved::Cli { .. }
            | Resolved::Native { fallback: Some(_), .. })
    {
        return Ok(Prepared::Value(serde_json::json!({
            "ok": false,
            "type": "refused",
            "reason": "native_hook_input_opaque",
            "slot": marker_role,
            "fix": "Codex 0.154.0 hides the native role message from installed hooks. Configure an explicit herding executor for this cell role and prepare again. For an escalated cell, keep escalation and return this refusal to the leader; do not add model overrides or remove the guard."
        })));
    }

    // pi-support D5 — THE HERDING-ONLY DOOR, at full width. Placed here, after
    // the slot resolved and before a single byte of prompt is rendered:
    // resolution is what the refusal reports, and a refused dispatch has no
    // business paying for a prompt build. Every non-herding exit is covered by
    // construction — `Model`, `Native`, `Cli`, `Budget` and the escalation
    // path's `Inherit` all arrive here as `resolved`, so a transport arm added
    // to the payload match below cannot open a new hole in this rule.
    if is_herding_only_runtime(runtime) && !matches!(resolved, Resolved::Herding { .. }) {
        return Ok(Prepared::Value(requires_herding_refusal(
            runtime,
            marker_role,
            &resolved,
            is_escalated,
        )));
    }

    if matches!(resolved, Resolved::Herding { .. })
        && let Some(Value::Object(mut refusal)) = crate::herding::wave::check_limits(root, &cfg) {
            refusal.insert("type".into(), Value::String("refused".into()));
            return Ok(Prepared::Value(Value::Object(refusal)));
        }

    let advisor = if kind == "cell" {
        let cell_id = cell
            .as_ref()
            .and_then(|c| recorded_str(Some(c), "id"))
            .unwrap_or("");
        resolve_cell_advisor(&models, runtime, cell_id, &resolved, is_escalated)
    } else {
        None
    };

    let lane_feature = if kind != "cell" {
        resolved_feature.clone()
    } else {
        None
    };
    // pi-stage-dispatch D3/D5: the seat a non-cell dispatch names. A seat that
    // fell through to the advisor slot keeps its own name here — only its
    // model resolution rides the advisor.
    let seat_name: &str = fallen_through_seat.unwrap_or(marker_role);
    let hat_seat = (kind != "cell" && role.is_some())
        .then(|| seat_role_named(seat_name))
        .flatten()
        .filter(|seat| seat.starts_with("hat-"));

    let claude_session_candidate = match &resolved {
        Resolved::Model { model, .. }
            if runtime == "claude" && !is_escalated && !model.is_empty() && claude_sessions_enabled(&cfg) =>
        {
            Some(model.clone())
        }
        _ => None,
    };
    let claude_binary = crate::herding::claude_session::claude_command(&cfg);
    let claude_on_path = claude_session_candidate.is_some() && command_resolves_on_path(&claude_binary);
    let claude_session_model: Option<&str> = claude_session_candidate.as_deref().filter(|_| claude_on_path);
    let is_herding = matches!(resolved, Resolved::Herding { .. }) || claude_session_model.is_some();
    let skills = match &cell {
        Some(c) if kind == "cell" => {
            let tree: &Path = match &worktree_location {
                Some((w, _)) if !w.is_empty() => Path::new(w),
                _ => root,
            };
            Some(cell_principles(root, tree, c))
        }
        _ => None,
    };
    let prompt_body = match prompt_body_for(
        root,
        kind,
        cell.as_ref(),
        resolved_worker.as_deref(),
        worktree_location.as_ref().map(|(w, c)| (w.as_str(), c.as_str())),
        expertise,
        brief,
        advisor.as_deref(),
        purpose,
        lane_feature.as_deref(),
        hat_seat,
        is_herding,
        skills.as_ref(),
    )? {
        Ok(body) => body,
        Err(msg) => return Ok(Prepared::Thrown(msg)),
    };
    let requested_model = match &resolved {
        Resolved::Model { model, .. } => Some(model.clone()),
        _ => None,
    };
    // The generation tier carries TWO rendered agents — bee-worker executes
    // a cell (reserves, writes, commits, caps), bee-forager reads and
    // reports (never writes, per .claude/agents/bee-forager.md). tier alone
    // cannot tell them apart (guard.rs's pinned_agent_type stays a tier-only
    // lookup, mirrored by hooks/model_guard.rs PINNED_AGENT_TYPE); `kind`
    // is the one signal that can, and only a --kind cell dispatch is a cell
    // execution (dp-2).
    //
    // gather-reads-the-read-slot D3: a DEFAULT gather pins `bee-forager`
    // whichever spelling of the read job won. Without the pin a `read` winner
    // would answer `bee-scout` through the read->extraction alias
    // (`ROLE_ALIASES`), renaming an agent no decision moved. Every other
    // dispatch still reads the ASKED token, so `--role extraction` keeps
    // `bee-scout` (B11) and `--kind reviewer` keeps `bee-guard`.
    let is_deployment = v2_info
        .as_ref()
        .map(|v| v.stage.as_deref() == Some("deployment"))
        .unwrap_or(false);
    let design_role = tier_token == "design";
    let design_cell = kind == "cell" && design_role;
    let prompt_body = if is_deployment {
        let ver = v2_info
            .as_ref()
            .and_then(|v| v.release_version.as_deref())
            .unwrap_or_default();
        deployment_prompt(ver)
    } else if design_cell {
        format!("{DESIGN_CELL_PREAMBLE}\n\n{prompt_body}")
    } else {
        prompt_body
    };
    let pinned_type = if is_deployment {
        "bee-worker"
    } else {
        match kind {
            "cell" if design_role => "bee-comb",
            "cell" => "bee-worker",
            "gather" if default_gather || design_role => "bee-forager",
            "reviewer" if design_role => "bee-guard",
            "advisor" => "bee-elder",
            _ => pinned_agent_type(marker_role),
        }
    };

    let mut prompt_written = false;
    let pane_prompt = if is_deployment {
        let ver = v2_info
            .as_ref()
            .and_then(|v| v.release_version.as_deref())
            .unwrap_or_default();
        deployment_prompt(ver)
    } else if kind == "cell" && is_herding {
        prompt_body.clone()
    } else {
        match embedded_agent_body(pinned_type) {
            Some(body) => format!("{body}\n\n{prompt_body}"),
            None => prompt_body.clone(),
        }
    };

    // The dispatch SUBJECT — computed ONCE, here, before the transport match,
    // so every branch below (native override, native fallback, codex
    // spawn_agent, claude Agent) reads the identical value. It used to be
    // computed only inside the claude Agent arm, which is exactly how the
    // codex `task_name` branch was missed for a month (dispatch-label-
    // chokepoint plan.md — the fourth attempt at this one rule).
    //
    // `kind == "cell"`: subject is the cell's own "<id>: <title>" — the cell
    // is already loaded here for the prompt, and its title is what the row
    // is FOR. A whitespace-only or absent title is no title: the bare kind,
    // never a dangling "id: ".
    //
    // Every other kind: subject is "<lead>: <purpose>" when the caller passes
    // `--purpose`, and the bare lead otherwise. The LEAD is the asked role
    // when `--role` was given (its config spelling), and the kind when none
    // was — today's exact bytes for every role-less dispatch, so this stays
    // back-compatible by construction. Their purpose is the caller's to
    // state; prepare never invents one.
    //
    // dispatch-label-seat-first: the lead used to be the kind always. A seat
    // dispatched through the advisor kind (`--kind advisor --role
    // hat-facts-gaps`) ran on its own seat model and still read `advisor:`
    // in every UI that shows the description — three hats on opus/opus/
    // sonnet, all labelled advisor (2026-09-02). The label names the slot
    // that resolved, never the kind that asked; the audit line already
    // carried the role, the human-facing string did not.
    let subject = if kind == "cell" {
        cell.as_ref()
            .map(|c| (tpl(vget(c, "id")), one_line(vget(c, "title"), DESCRIPTION_TITLE_MAX)))
            .filter(|(_, title)| !title.trim().is_empty())
            .map(|(id, title)| format!("{id}: {title}"))
            .unwrap_or_else(|| kind.to_string())
    } else {
        let lead = role.unwrap_or(kind);
        match purpose.map(js_trim).filter(|p| !p.is_empty()) {
            Some(p) => format!(
                "{lead}: {}",
                one_line(Some(&Value::String(p.to_string())), DESCRIPTION_TITLE_MAX)
            ),
            None => lead.to_string(),
        }
    };

    let dispatch_id = pseudo_uuid_v4();
    let mut tool = String::new();
    let mut payload = Map::new();
    let mut channel = String::new();
    let mut refusal: Option<Value> = None;
    let mut native_confirmed = false;
    // envelopeExtra, kept as its two possible keys so the spread order below
    // stays byte-identical.
    let mut extra_transport: Option<&str> = None;
    let mut extra_fallback_reason: Option<&str> = None;

    let v2_markers: Option<String> = v2_info.as_ref().map(|v2| {
        if kind == "cell" {
            let cell_id_str = cell_id.unwrap_or_default();
            let stage_part = v2.stage.as_deref().map(|s| format!(" [bee-stage: {s}]")).unwrap_or_default();
            format!("[bee-feature: {}]{stage_part} [bee-cell: {cell_id_str}] ", v2.feature)
        } else {
            let stage_str = v2.stage.as_deref().unwrap_or_default();
            format!("[bee-feature: {}] [bee-stage: {stage_str}] ", v2.feature)
        }
    });
    let lane_marker = lane.map(|l| format!(" [bee-lane: {l}]")).unwrap_or_default();
    let extra_markers = format!("{}[bee-kind: {kind}]{lane_marker}", v2_markers.unwrap_or_default());

    let marker_header = format!("[bee-tier: {marker_role}] {extra_markers}");

    if is_escalated {
        if runtime == "claude" {
            extra_fallback_reason = Some("escalated");
        }
        if runtime == "codex" {
            tool = "spawn_agent".into();
            payload = codex_spawn_payload(&subject, ESCALATION_WORD, &prompt_body, None, None, &extra_markers);
            channel = "session-model".into();
        } else {
            tool = "Agent".into();
            payload.insert("subagent_type".into(), Value::String(pinned_type.into()));
            let escalated_header = format!("[bee-tier: {ESCALATION_WORD}] {extra_markers}");
            payload.insert(
                "prompt".into(),
                Value::String(format!("{escalated_header}\n{prompt_body}")),
            );
            payload.insert(
                "description".into(),
                Value::String(format!("{subject} ({ESCALATION_WORD})")),
            );
            channel = "session-model".into();
        }
    } else {
        match &resolved {
            Resolved::Cli { command } => {
                // cli-exec: NO label field — see the identical comment on the
                // native-fallback Bash arm above; this is the same recorded
                // limit, not an oversight.
                tool = "Bash".into();
                place_prompt(&mut payload, command.clone(), &pane_prompt, prompt_out, &mut prompt_written);
                channel = "cli-exec".into();
            }
            Resolved::Herding { agent, fallback } => {
                // herding-tier D4: mirrors the cli-exec Bash arm above
                // byte-for-byte in shape — argv cannot carry a long brief, so
                // the prompt travels on stdin, and this arm fires for EVERY
                // runtime (no codex/claude split): a herding pane is a Bash
                // subprocess call, never a native spawn_agent. D6: the payload
                // carries the brief only, never a bee verb for the worker — ALL
                // bee bookkeeping (claim, cap, close) stays the orchestrator's
                // after it reads the herding result (herding-executor D4).
                // herd-registry D2: a slot naming `agent:"<name>"` appends
                // `--agent "<name>"` after --cwd (quoted, same as --cwd); a slot
                // without an agent leaves the command byte-identical to before.
                tool = "Bash".into();
                let mut command = ".bee/bin/bee herding run --task-file - --json".to_string();
                if is_deployment {
                    command.push_str(" --cwd \"");
                    command.push_str(&root.to_string_lossy());
                    command.push('"');
                } else if let Some((worktree_root, _control_root)) = &worktree_location
                    && !worktree_root.is_empty() {
                        command.push_str(" --cwd \"");
                        command.push_str(worktree_root);
                        command.push('"');
                    }
                if let Some(agent) = agent {
                    command.push_str(" --agent \"");
                    command.push_str(agent);
                    command.push('"');
                }
                // dispatch-cell-id-flag D1, D2, D3: a cell dispatch carries
                // `--cell-id "<id>"` so `herding run`'s postflight_cap_check can
                // identify the cell and refuse when it was not capped.
                if kind == "cell"
                    && let Some(id) = cell_id {
                        command.push_str(" --cell-id \"");
                        command.push_str(id);
                        command.push('"');
                    }
                if let Some(feature) = resolved_feature.as_deref() {
                    command.push_str(" --feature \"");
                    command.push_str(feature);
                    command.push('"');
                }
                command.push_str(" --role \"");
                command.push_str(marker_role);
                command.push('"');
                if (kind == "gather" || kind == "advisor") && !is_deployment {
                    command.push_str(" --read-only");
                }
                // pi-native-stage-driver D1, D3, D11: on runtime pi, when the configured
                // agent is a pi binary, choose the no-pane runner. The flag is appended
                // here inside the herding arm so --seat, the 600 s hat clamp and
                // detached_delivery still apply.
                if runtime == "pi" && agent.as_deref().is_some_and(|name| is_pi_agent(&cfg, name)) {
                    command.push_str(" --no-pane");
                }
                // pi-stage-dispatch D3, pi only: a non-cell dispatch that
                // names a role carries it as `--seat`, so a detached result
                // comes back named by its seat.
                if runtime == "pi" && kind != "cell" && role.is_some() {
                    command.push_str(" --seat \"");
                    command.push_str(seat_name);
                    command.push('"');
                }
                // herding-stall-ceiling D1: `herding.ceiling_seconds` in the
                // MAIN checkout's config becomes `--ceiling <n>` on the
                // command. `herding run` already caps a DEAD pane through
                // --idle-timeout; this caps a pane that is busy but useless —
                // the worker that reads without ever editing and so keeps its
                // own heartbeat alive past the idle door. Absent or
                // out-of-range key leaves the command byte-identical.
                //
                // pi-stage-dispatch D3, pi only: a hat seat keeps the 10-minute
                // wave budget — 600 seconds, or a lower configured value.
                let ceiling = match ceiling_seconds_at(root) {
                    configured if runtime == "pi" && hat_seat.is_some() => {
                        Some(configured.map_or(HAT_WAVE_CEILING_SECONDS, |s| s.min(HAT_WAVE_CEILING_SECONDS)))
                    }
                    configured => configured,
                };
                if let Some(seconds) = ceiling {
                    command.push_str(" --ceiling ");
                    command.push_str(&seconds.to_string());
                }
                place_prompt(&mut payload, command, &pane_prompt, prompt_out, &mut prompt_written);
                // herding-reach D1: dispatch prepare reports herding transport
                // reachability. Probes the caller's environment and writes
                // transport_ready and transport_reason into the payload.
                // tmux-herding-transport D1: WHICH variables get probed comes
                // from `herding.transport` in the main checkout's config
                // (`root` here is always the MAIN checkout — see
                // `worktree_location` above), never from sniffing the env. A
                // bad value is reported as not-ready with the refusal text,
                // never a panic.
                let (transport_ready, transport_reason) = match agent
                    .as_deref()
                    .and_then(|name| crate::herding::paseo::PaseoSpec::from_config(&cfg, name).map(|res| (name, res)))
                {
                    Some((name, Ok(_))) => {
                        let cmd = crate::herding::paseo::paseo_command(&cfg);
                        if command_resolves_on_path(&cmd) {
                            (true, format!("paseo agent {name}: {cmd} on PATH"))
                        } else {
                            (
                                false,
                                format!(
                                    "paseo agent {name}: {cmd} not found — FIX: npm i -g @getpaseo/cli"
                                ),
                            )
                        }
                    }
                    Some((_, Err(err))) => (false, err),
                    None if agent.as_deref().and_then(|name| undeclared_agent_reason(&cfg, name)).is_some() => {
                        (false, agent.as_deref().and_then(|name| undeclared_agent_reason(&cfg, name)).unwrap_or_default())
                    }
                    None => {
                        let (ready, reason, _) = match transport_kind_at(root) {
                            Ok(kind) => herding_transport_probe_for(kind, &|k| std::env::var(k).ok()),
                            Err(reason) => (false, reason, None),
                        };
                        (ready, reason)
                    }
                };
                payload.insert("transport_ready".into(), Value::Bool(transport_ready));
                payload.insert("transport_reason".into(), Value::String(transport_reason));
                // pi-result-mailbox D6, Approach 2: on the pi runtime a herding
                // pane is the ONLY dispatch surface, so a detached one is also
                // the only way a result can outlive the command that started
                // it. `--inbox-session <token>` IS the detached fact (there is
                // no other detach signal in `herding run`): with it, the run
                // writes a `.bee/result-inbox/<token>/<job-id>.json` marker
                // before the pane splits and the Pi drain finds the result
                // after the pane closes; without it, the result is readable
                // only from this command's own output. The token is the
                // orchestrator session id the Pi preamble already shows the
                // model — bee cannot resolve it here (the child never receives
                // it), so the payload INSTRUCTS rather than appends, and the
                // orchestrator composes the final command.
                //
                // Instruction only, and pi-only: no flag is added to `command`,
                // so a synchronous run stays one delivery path (D6) and every
                // non-pi herding payload stays byte-identical to before this
                // key existed.
                if runtime == "pi" {
                    payload.insert(
                        "detached_delivery".into(),
                        Value::String(HERDING_DETACHED_DELIVERY_PI.to_string()),
                    );
                }
                // herding-review-slots D3: `fallback:"default"` on the slot
                // names the runtime's own default model for this slot (the
                // same table a gather purpose used to fall back to silently,
                // pre-D1-widening) so the orchestrator can re-dispatch through
                // the Agent path on a failed herding run. Only CONFIGURABLE_SLOTS
                // members have a default-model table entry at all (advisor does
                // not — resolveAdvisor "NEVER a tier fallback" still holds); no
                // resolvable default leaves the payload byte-identical to a
                // slot with no `fallback` field.
                if fallback.is_some()
                    && let Some(model) = CONFIGURABLE_SLOTS
                        .contains(&marker_role)
                        .then(|| default_models(runtime).get(marker_role).cloned())
                        .flatten()
                        .and_then(|v| match v {
                            Value::String(s) => Some(s),
                            _ => None,
                        })
                    {
                        let mut fb = Map::new();
                        fb.insert("model".into(), Value::String(model));
                        fb.insert(
                            "fallback_when".into(),
                            Value::String("transport_ready is false".into()),
                        );
                        payload.insert("fallback".into(), Value::Object(fb));
                    }
                channel = "herding-exec".into();
            }
            _ if runtime == "codex" && purpose_is_gather(kind) && !is_deployment => {
                // Native read-only gather/reviewer/advisor jobs need enforced filesystem
                // restrictions. Current spawn_agent has no sandbox field, so we dispatch
                // via an explicit read-only CLI sandbox:
                // codex exec --sandbox read-only --ephemeral ... -
                tool = "Bash".into();
                let mut command = "codex exec --sandbox read-only --ephemeral".to_string();
                if let Some((worktree_root, _control_root)) = &worktree_location
                    && !worktree_root.is_empty() {
                        command.push_str(" --cd ");
                        command.push_str(&shell_quote(worktree_root));
                    }
                let (cfg_model, cfg_effort) = match &resolved {
                    Resolved::Model { model, effort } => (Some(model.as_str()), effort.as_deref()),
                    Resolved::Native { model, effort, .. } => (Some(model.as_str()), effort.as_deref()),
                    _ => (None, None),
                };
                if let Some(model) = cfg_model {
                    command.push_str(" --model ");
                    command.push_str(&shell_quote(model));
                }
                if let Some(effort) = cfg_effort {
                    command.push_str(" -c model_reasoning_effort=");
                    command.push_str(&shell_quote(effort));
                }
                command.push_str(" -");
                payload.insert("command".into(), Value::String(command));
                payload.insert("stdin".into(), Value::String(pane_prompt.clone()));
                channel = "cli-exec".into();
            }
            Resolved::Native { model, effort, fallback, .. } => {
                native_confirmed = classification == Some(NATIVE_TRANSPORT_NATIVE_MODEL_OVERRIDE);
                if native_confirmed {
                    tool = "spawn_agent".into();
                    payload = codex_spawn_payload(
                        &subject,
                        marker_role,
                        &prompt_body,
                        Some(model),
                        effort.as_deref(),
                        &extra_markers,
                    );
                    channel = "codex-native".into();
                    extra_transport = Some("native-override");
                } else if let Some(command) = fallback.as_ref().filter(|c| !c.is_empty()) {
                    // cli-exec: NO label field. This payload is `{command, stdin}`
                    // only — a recorded limit (dispatch-label-chokepoint plan.md
                    // "What this does not do"), not an oversight: no field exists
                    // on an external CLI-executor call to carry a subject.
                    tool = "Bash".into();
                    place_prompt(&mut payload, command.clone(), &pane_prompt, prompt_out, &mut prompt_written);
                    channel = "cli-exec".into();
                    extra_fallback_reason = Some("native_unavailable");
                } else {
                    let mut r = Map::new();
                    r.insert("ok".into(), Value::Bool(false));
                    r.insert("type".into(), Value::String("refused".into()));
                    r.insert("reason".into(), Value::String("native_unavailable".into()));
                    r.insert(
                        "detail".into(),
                        Value::String(
                            classification
                                .filter(|c| !c.is_empty())
                                .unwrap_or(NATIVE_TRANSPORT_NATIVE_BUDGET_ONLY)
                                .to_string(),
                        ),
                    );
                    refusal = Some(Value::Object(r));
                }
            }
            _ if runtime == "codex" => {
                tool = "spawn_agent".into();
                let (cfg_model, cfg_effort) = match &resolved {
                    Resolved::Model { model, effort } => (Some(model.as_str()), effort.as_deref()),
                    _ => (None, None),
                };
                payload = codex_spawn_payload(&subject, marker_role, &prompt_body, cfg_model, cfg_effort, &extra_markers);
                channel = "codex-native".into();
            }
            _ if claude_session_model.is_some() => {
                tool = "Bash".into();
                let cwd = if is_deployment {
                    Some(root.to_string_lossy().into_owned())
                } else {
                    worktree_location.as_ref().map(|(w, _)| w.clone()).filter(|w| !w.is_empty())
                };
                let command = claude_session_command(
                    cwd.as_deref(),
                    if kind == "cell" { cell_id } else { None },
                    resolved_feature.as_deref(),
                    marker_role,
                    (kind == "gather" || kind == "advisor") && !is_deployment,
                    claude_session_model.unwrap_or_default(),
                    effort_choice.as_ref().and_then(|c| c.effort.as_deref()),
                    ceiling_seconds_at(root),
                );
                payload.insert("command".into(), Value::String(command));
                payload.insert("stdin".into(), Value::String(pane_prompt.clone()));
                payload.insert("transport_ready".into(), Value::Bool(true));
                payload.insert(
                    "transport_reason".into(),
                    Value::String(format!("claude session: {claude_binary} on PATH")),
                );
                channel = "claude-session".into();
            }
            _ => {
                tool = "Agent".into();
                if claude_session_candidate.is_some() {
                    extra_fallback_reason = Some("claude_cli_missing");
                } else if runtime == "claude" && matches!(&resolved, Resolved::Model { model, .. } if !model.is_empty()) {
                    extra_fallback_reason = Some("claude_sessions_off");
                }
                payload.insert("subagent_type".into(), Value::String(pinned_type.into()));
                payload.insert(
                    "prompt".into(),
                    Value::String(format!("{marker_header}\n{prompt_body}")),
                );
                // `requestedModel || tierToken`
                let model_tag = requested_model
                    .clone()
                    .filter(|m| !m.is_empty())
                    .unwrap_or_else(|| marker_role.to_string());
                // A description that is only a model name is a red flag
                // (work-visibility D2) — and it was the one prepare emitted, so
                // orchestrators wrote their own bare `Execute <id>` instead and
                // the agent list read as a column of ids. `subject` is computed
                // once, above, and every transport branch (including this one)
                // reads it.
                payload.insert("description".into(), Value::String(format!("{subject} ({model_tag})")));
                if let Resolved::Model { model, .. } = &resolved {
                    payload.insert("model".into(), Value::String(model.clone()));
                }
                if let Some(effort) = effort_choice.as_ref().and_then(|c| c.effort.clone()) {
                    payload.insert("effort".into(), Value::String(effort));
                }
                channel = "claude-agent".into();
            }
        }
    }

    // The issuer session is resolved ONCE, through the same resolver
    // `dispatch authorize` uses, and feeds both the export below and the
    // `issuer_session` stamp further down — so the permit's issuer and the
    // session the worker pane acts as cannot disagree.
    let deploy_issuer_session = match &v2_info {
        Some(v2) if v2.stage.as_deref() == Some("deployment") => {
            crate::verbs::state_group::resolve_session_id(session_id, root).ok().flatten()
        }
        _ => None,
    };

    if let Some(v2) = &v2_info
        && v2.stage.as_deref() == Some("deployment")
            && let Some(ver) = &v2.release_version {
                if let Some(cmd) = payload.get("command").and_then(Value::as_str) {
                    // `bee herding run` forwards these into the worker pane
                    // (only when BEE_DISPATCH_ID is set), where release.sh
                    // runs `dispatch authorize` as the issuer session.
                    let session_export = deploy_issuer_session
                        .as_deref()
                        .map(|sid| format!(" BEE_SESSION_ID=\"{sid}\""))
                        .unwrap_or_default();
                    let new_cmd = format!("export BEE_DISPATCH_ID=\"{dispatch_id}\" BEE_RELEASE_VERSION=\"{ver}\"{session_export}; {cmd}");
                    payload.insert("command".into(), Value::String(new_cmd));
                } else {
                    let (issuer_line, session_export) = match deploy_issuer_session.as_deref() {
                        Some(sid) => (
                            format!("Issuer session: {sid}\n"),
                            format!("export BEE_SESSION_ID=\"{sid}\"\n"),
                        ),
                        None => (String::new(), String::new()),
                    };
                    let env_lines = format!(
                        "\n\nDispatch ID: {dispatch_id}\n\
                        Release version: {ver}\n\
                        {issuer_line}\n\
                        Export these on the shell that runs scripts/release.sh:\n\
                        export BEE_DISPATCH_ID=\"{dispatch_id}\"\n\
                        export BEE_RELEASE_VERSION=\"{ver}\"\n\
                        {session_export}"
                    );
                    if let Some(p) = payload.get_mut("prompt") {
                        if let Value::String(s) = p {
                            s.push_str(&env_lines);
                        }
                    } else if let Some(m) = payload.get_mut("message")
                        && let Value::String(s) = m {
                            s.push_str(&env_lines);
                        }
                }
            }

    if let Some(refusal) = refusal {
        return Ok(Prepared::Value(refusal));
    }

    // model-role-split D10/D11 (store 50808d48), scoped for this codebase by
    // 51341f84: the runtime fallback chain is a contract bee PUBLISHES on the
    // payload, never a loop bee runs. prepare builds a payload and returns —
    // the orchestrator or the worker executes it — so bee never sees the 429,
    // the 5xx or the stall a chain step answers. What travels here is the
    // chain that applies to THIS dispatch plus D11's gate in both directions,
    // beside the model, in the same shape and the same neighbourhood as the
    // herding slot's `fallback` + `fallback_when` above.
    //
    // Gated on the payload ACTUALLY carrying a model, which is the literal
    // reading of "beside the model" and the honest one: an escalated dispatch
    // (session model, no `model` parameter), a cli-exec command and a herding
    // pane carry no model to fall FROM, so a list of model selectors would be
    // advice none of them could take. `marker_role` is the role the dispatch
    // travels under — the same name the `[bee-tier: …]` marker and
    // `economics.logical_tier` carry, so a role-keyed chain is keyed on the
    // channel that can actually fail rather than on a name that fell through.
    //
    // EXPLICIT-ONLY: with no `retry.fallbackChains` configured,
    // `read_fallback_chains` hands back an empty map, `resolve_fallback_chain`
    // answers None, and nothing at all is inserted — every payload stays
    // byte-identical to before this block existed, the advisor included.
    if let Some(model) = payload.get("model").and_then(Value::as_str).map(str::to_string)
        && !model.is_empty() {
            let chains = read_fallback_chains(root);
            if let Some((key, steps)) = resolve_fallback_chain(&chains, marker_role, &model) {
                payload.insert("fallback_chain".into(), fallback_chain_payload(&key, &steps));
            }
        }

    let param_model = match (&channel[..], &resolved) {
        ("claude-agent", Resolved::Model { model, .. }) => Some(model.clone()),
        ("codex-native", Resolved::Model { model, .. }) => Some(model.clone()),
        ("claude-session", Resolved::Model { model, .. }) => Some(model.clone()),
        _ => None,
    };
    let declared = match (&channel[..], &resolved) {
        ("cli-exec", Resolved::Native { fallback: Some(command), .. }) => {
            declared_model_for(&cfg, &Resolved::Cli { command: command.clone() }, runtime)
        }
        ("cli-exec", Resolved::Cli { .. }) | ("herding-exec", Resolved::Herding { .. }) => {
            declared_model_for(&cfg, &resolved, runtime)
        }
        ("cli-exec", _) if runtime == "codex" => {
            payload.get("command").and_then(Value::as_str).and_then(crate::verbs::drivers::scan_command_model)
        }
        _ => None,
    };
    // `logical_tier` audits the model channel this dispatch actually took, so
    // it reads the resolved role for the same reason the marker does — the
    // guard's own audit line resolves that name back and the two must agree.
    let mut economics = derive_economics(
        &channel,
        marker_role,
        param_model.as_deref(),
        &resolved,
        native_confirmed,
        declared.as_deref(),
        effort_choice.as_ref(),
    );
    economics.insert("tier_source".into(), Value::String(tier_source.to_string()));
    // lane-model-diversity D2 — the seat that was ASKED FOR, beside the role
    // that RESOLVED. `logical_tier` and the `[bee-tier: …]` marker both name
    // `advisor` on a fallen-through seat (D4: the marker names the resolved
    // role), so without this key the record cannot tell three lanes that all
    // fell through apart from three plain advisor consults — and an operator
    // reading the log to find out whether their seats are wired would have
    // nothing to read. Present ONLY when a seat actually fell through: every
    // other dispatch's economics block, envelope and log row stay
    // byte-identical to before this key existed.
    //
    // It rides `economics` because that map is inserted into BOTH the returned
    // envelope and the appended dispatch-log record, one write reaching both
    // destinations rather than two that could drift.
    if let Some(seat) = fallen_through_seat {
        economics.insert("requested_role".into(), Value::String(seat.to_string()));
    }

    if let Some(v2) = &v2_info {
        economics.insert("feature".into(), Value::String(v2.feature.clone()));
        if let Some(st) = &v2.stage {
            economics.insert("stage".into(), Value::String(st.clone()));
        }
        economics.insert("planned_role".into(), Value::String(v2.planned_role.clone()));
        economics.insert("plan_sha256".into(), Value::String(v2.plan_sha256.clone()));
        economics.insert("roster_sha256".into(), Value::String(v2.roster_sha256.clone()));
        if let Some(rr) = &v2.role_reroute_decision {
            economics.insert("role_reroute_decision".into(), Value::String(rr.clone()));
        }

        if let Some(ver) = &v2.release_version {
            economics.insert("release_version".into(), Value::String(ver.clone()));
            payload.insert("release_version".into(), Value::String(ver.clone()));
        }
        if let Some(mc) = &v2.main_commit {
            economics.insert("main_commit".into(), Value::String(mc.clone()));
            payload.insert("main_commit".into(), Value::String(mc.clone()));
        }
        if v2.stage.as_deref() == Some("deployment") {
            let expires = (chrono::Utc::now() + chrono::Duration::hours(2)).to_rfc3339();
            economics.insert("expires_at".into(), Value::String(expires.clone()));
            payload.insert("expires_at".into(), Value::String(expires));
            if let Some(sid) = &deploy_issuer_session {
                economics.insert("issuer_session".into(), Value::String(sid.clone()));
            }
        }

        payload.insert("feature".into(), Value::String(v2.feature.clone()));
        if let Some(st) = &v2.stage {
            payload.insert("stage".into(), Value::String(st.clone()));
        }
        payload.insert("planned_role".into(), Value::String(v2.planned_role.clone()));
        payload.insert("plan_sha256".into(), Value::String(v2.plan_sha256.clone()));
        if let Some(rr) = &v2.role_reroute_decision {
            payload.insert("role_reroute_decision".into(), Value::String(rr.clone()));
        }
    }

    // slp-blind-lanes E2 (D2b). Byte-identity of the LaneBrief across 2–3
    // parallel lanes has to be CHECKABLE, and the dispatch record is the one
    // artifact prepare already returns AND already logs — so the digest goes
    // there rather than into a new store (decision f0f21142). Reuses the ONE
    // hasher this codebase has (`verbs/reservations/leases.rs`), never a
    // second one.
    //
    // Over the CARRIED brief, not the file: two lanes agreeing on this digest
    // agree on the bytes they were actually handed. Absent entirely when no
    // brief travelled, so every existing dispatch record — and every existing
    // envelope — stays byte-identical to before this key existed.
    let brief_sha256 = brief.map(crate::verbs::reservations::sha256_hex);

    let prompt_sha256 = if prompt_written {
        Some(crate::verbs::reservations::sha256_hex(&pane_prompt))
    } else {
        ["prompt", "stdin", "message"]
            .iter()
            .find_map(|key| payload.get(*key).and_then(Value::as_str))
            .map(crate::verbs::reservations::sha256_hex)
    };
    let protocol_sha256 = crate::verbs::protocol::protocol_sha256(root);
    let digest_value = |digest: &Option<String>| digest.clone().map_or(Value::Null, Value::String);

    let purpose_leaning = if matches!(kind, "reviewer" | "advisor")
        && !orig_role.is_some_and(|r| r.starts_with("hat-"))
    {
        purpose
            .map(js_trim)
            .filter(|p| !p.is_empty())
            .and_then(|p| lint_leaning_stems(p).err())
            .map(|refusal| serde_json::json!({ "reason": refusal["reason"], "fix": refusal["fix"] }))
    } else {
        None
    };

    let mut record = Map::new();
    record.insert("dispatch_id".into(), Value::String(dispatch_id.clone()));
    record.insert("prompt_sha256".into(), digest_value(&prompt_sha256));
    record.insert("protocol_sha256".into(), digest_value(&protocol_sha256));
    if purpose_leaning.is_some() {
        record.insert("purpose_leaning".into(), Value::Bool(true));
    }
    if let Some(digest) = &brief_sha256 {
        record.insert("brief_sha256".into(), Value::String(digest.clone()));
    }
    record.insert("kind".into(), Value::String(kind.to_string()));
    record.insert(
        "cell".into(),
        match &cell {
            Some(c) => vget(c, "id").cloned().unwrap_or(Value::Null),
            None => Value::Null,
        },
    );
    record.insert("runtime".into(), Value::String(runtime.to_string()));
    let classification_value = match classification {
        Some(c) if !c.is_empty() => Value::String(c.to_string()),
        _ => Value::Null,
    };
    if let Some(reason) = extra_fallback_reason {
        record.insert("native_fallback_reason".into(), Value::String(reason.into()));
        record.insert("native_classification".into(), classification_value.clone());
    }
    if extra_transport.is_some() {
        record.insert("native_classification".into(), classification_value);
    }
    if let Some(ov) = &ownership_override {
        record.insert("ownership_override".into(), ov.clone());
    }
    for (k, v) in &economics {
        record.insert(k.clone(), v.clone());
    }
    if let (true, Some(c)) = (kind == "cell", &cell) {
        let bundle_root: &Path = match &worktree_location {
            Some((w, _)) if !w.is_empty() => Path::new(w),
            _ => root,
        };
        let (arm, lines) = cell_learned_context(root, bundle_root, c)?;
        record.insert("knowledge_arm".into(), Value::String(arm.to_string()));
        if let Some(block) = &skills {
            let ids = |ids: &[String]| Value::Array(ids.iter().cloned().map(Value::String).collect());
            record.insert("principles_arm".into(), Value::String(block.arm.as_str().to_string()));
            record.insert("skills_full".into(), ids(&block.full));
            record.insert("skills_listed".into(), ids(&block.listed));
            record.insert(
                "skills_missing".into(),
                Value::Array(block.missing.iter().map(|(id, _)| Value::String(id.clone())).collect()),
            );
        }
        let (knowledge, code) = split_pack_lines(&lines);
        let paths = |listed: &[String]| {
            Value::Array(listed.iter().map(|l| Value::String(pack_line_path(l))).collect())
        };
        record.insert("learned_context".into(), paths(&knowledge));
        record.insert("pack_code".into(), paths(&code));
    }
    if let Some((arm, lines)) = advisor_learned_context(root, kind, lane_feature.as_deref(), brief)? {
        let (knowledge, code) = split_pack_lines(&lines);
        let paths = |listed: &[String]| {
            Value::Array(listed.iter().map(|l| Value::String(pack_line_path(l))).collect())
        };
        record.insert("knowledge_arm".into(), Value::String(arm.to_string()));
        record.insert("learned_context".into(), paths(&knowledge));
        record.insert("pack_code".into(), paths(&code));
    }
    // `record_it` is false on the PROBE pass: run() builds the whole envelope
    // once to discover delegate-shaped inputs before a byte is produced, then
    // rebuilds it for real. Gating the append here means a command that ends
    // up delegating never leaves a prepare line behind, and one that is served
    // leaves exactly one — Node's count.
    if record_it {
        append_prepare_record(root, &record);
    }

    let mut envelope = Map::new();
    envelope.insert("tool".into(), Value::String(tool));
    envelope.insert("payload".into(), Value::Object(payload));
    envelope.insert("dispatch_id".into(), Value::String(dispatch_id));
    envelope.insert("prompt_sha256".into(), digest_value(&prompt_sha256));
    envelope.insert("protocol_sha256".into(), digest_value(&protocol_sha256));
    if let Some(leaning) = purpose_leaning {
        envelope.insert("purpose_leaning".into(), leaning);
    }
    // The same digest the logged record carries, on the artifact the CALLER
    // holds: an orchestrator firing three lanes reads it straight off each
    // returned envelope instead of re-reading the log to find out what it
    // just sent. Present only when a brief travelled.
    if let Some(digest) = brief_sha256 {
        envelope.insert("brief_sha256".into(), Value::String(digest));
    }
    envelope.insert("economics".into(), Value::Object(economics));
    if let Some(block) = skills.as_ref().filter(|block| !block.missing.is_empty()) {
        let warnings = block
            .missing
            .iter()
            .map(|(id, why)| Value::String(format!("skill {id} is not in the prompt: {why}")))
            .collect();
        envelope.insert("warnings".into(), Value::Array(warnings));
    }
    // Present only when the cell's feature has a granted worktree — see
    // `worktree_location` above. A feature with no worktree split (or a
    // non-cell dispatch) omits both keys, so the envelope stays
    // byte-identical to before this Location block existed.
    if let Some((worktree_root, control_root)) = &worktree_location {
        envelope.insert("worktree_root".into(), Value::String(worktree_root.clone()));
        envelope.insert("control_root".into(), Value::String(control_root.clone()));
    }
    if let Some(t) = extra_transport {
        envelope.insert("transport".into(), Value::String(t.into()));
    }
    if let Some(r) = extra_fallback_reason {
        envelope.insert("fallback_reason".into(), Value::String(r.into()));
    }
    if let Some(ov) = ownership_override {
        envelope.insert("ownership_override".into(), ov);
    }
    Ok(Prepared::Value(Value::Object(envelope)))
}

/// provenance: bee.mjs readNativeTransportClassification — the delegating
/// slice. An absent / unreadable / unparseable probe record and a
/// schema-mismatched one both short-circuit to native_budget_only with NO
/// subprocess; anything past that point shells out to codex-cli, so it
/// delegates.
pub(crate) const NATIVE_TRANSPORT_PROBE_SCHEMA: &str = "native-transport-probe/1";

pub(crate) fn native_transport_config_scope_hash(scope: Option<&Value>) -> Option<String> {
    let Value::Object(obj) = scope? else {
        return None;
    };
    let mut map = std::collections::BTreeMap::new();
    for (k, v) in obj {
        map.insert(k.clone(), v.clone());
    }
    let s = serde_json::to_string(&map).ok()?;
    Some(crate::verbs::reservations::sha256_hex(&s))
}

fn run_probe_command_bounded(
    cmd: &str,
    args: &[&str],
    timeout: std::time::Duration,
) -> Option<std::process::Output> {
    let mut command = crate::herding::paseo::scrubbed_command(cmd);
    command
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    let mut child = command.spawn().ok()?;
    let pid = child.id();
    let mut stdout = child.stdout.take()?;
    let result = (|| {
        #[cfg(unix)]
        {
            use std::os::fd::AsRawFd;
            let fd = stdout.as_raw_fd();
            let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
            if flags < 0 || unsafe { libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) } < 0 {
                return None;
            }
        }
        let deadline = std::time::Instant::now() + timeout;
        let mut bytes = Vec::new();
        loop {
            if std::time::Instant::now() >= deadline {
                return None;
            }
            read_probe_available(&mut stdout, &mut bytes)?;
            match child.try_wait().ok()? {
                Some(status) => {
                    // Drain bytes written between the previous read and exit.
                    // Never wait for EOF: a descendant can retain the pipe.
                    read_probe_available(&mut stdout, &mut bytes)?;
                    return Some(std::process::Output { status, stdout: bytes, stderr: Vec::new() });
                }
                None => std::thread::sleep(std::time::Duration::from_millis(5)),
            }
        }
    })();
    // Close our pipe without a reader thread. Unix descendants in this group
    // are terminated too; detached descendants are outside that boundary.
    drop(stdout);
    #[cfg(unix)]
    unsafe {
        libc::kill(-(pid as libc::pid_t), libc::SIGKILL);
    }
    let _ = child.kill();
    let _ = child.wait();
    result
}

fn read_probe_available(stdout: &mut std::process::ChildStdout, bytes: &mut Vec<u8>) -> Option<()> {
    use std::io::Read;
    const MAX_OUTPUT: usize = 64 * 1024;
    let mut buffer = [0u8; 4096];
    loop {
        #[cfg(windows)]
        {
            use std::os::windows::io::AsRawHandle;
            use windows_sys::Win32::System::Pipes::PeekNamedPipe;
            let mut available = 0;
            let ok = unsafe { PeekNamedPipe(stdout.as_raw_handle(), std::ptr::null_mut(), 0,
                std::ptr::null_mut(), &mut available, std::ptr::null_mut()) };
            if ok == 0 {
                return (std::io::Error::last_os_error().kind() == std::io::ErrorKind::BrokenPipe).then_some(());
            }
            if available == 0 {
                return Some(());
            }
        }
        match stdout.read(&mut buffer) {
            Ok(0) => return Some(()),
            Ok(n) => {
                if bytes.len() + n > MAX_OUTPUT {
                    return None;
                }
                bytes.extend_from_slice(&buffer[..n]);
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => return Some(()),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => return None,
        }
    }
}

pub(crate) fn native_transport_classification_with_cmd(
    root: &Path,
    codex_cmd: &str,
    timeout: std::time::Duration,
) -> D<&'static str> {
    let file = root.join(".bee").join("native-transport-probe.json");
    // doctorSafeReadJson: unreadable OR unparseable both yield null.
    let record = match std::fs::read(&file) {
        Err(_) => None,
        Ok(bytes) => serde_json::from_str::<Value>(&String::from_utf8_lossy(&bytes)).ok(),
    };
    let Some(r) = record else {
        return Ok(NATIVE_TRANSPORT_NATIVE_BUDGET_ONLY);
    };
    if !matches!(vget(&r, "schema"), Some(Value::String(s)) if s == NATIVE_TRANSPORT_PROBE_SCHEMA) {
        return Ok(NATIVE_TRANSPORT_NATIVE_BUDGET_ONLY);
    }
    let Some(expected_id) = r.get("repo_identity").and_then(Value::as_str) else {
        return Ok(NATIVE_TRANSPORT_NATIVE_BUDGET_ONLY);
    };
    let actual_id = crate::verbs::reservations::sha256_hex(&root.to_string_lossy());
    if expected_id != actual_id {
        return Ok(NATIVE_TRANSPORT_NATIVE_BUDGET_ONLY);
    }

    let Some(expected_ver) = r.get("codex_version").and_then(Value::as_str) else {
        return Ok(NATIVE_TRANSPORT_NATIVE_BUDGET_ONLY);
    };
    let live_ver = run_probe_command_bounded(codex_cmd, &["--version"], timeout)
        .and_then(|out| {
            if out.status.success() {
                let s = String::from_utf8_lossy(&out.stdout);
                s.lines()
                    .map(str::trim)
                    .find(|line| line.starts_with("codex"))
                    .map(String::from)
                    .or_else(|| {
                        let trimmed = s.trim().to_string();
                        (!trimmed.is_empty()).then_some(trimmed)
                    })
            } else {
                None
            }
        });
    if live_ver.as_deref() != Some(expected_ver) {
        return Ok(NATIVE_TRANSPORT_NATIVE_BUDGET_ONLY);
    }

    let Some(expected_hash) = r.get("config_scope_hash").and_then(Value::as_str) else {
        return Ok(NATIVE_TRANSPORT_NATIVE_BUDGET_ONLY);
    };
    let Some(recomputed_hash) = native_transport_config_scope_hash(r.get("config_scope")) else {
        return Ok(NATIVE_TRANSPORT_NATIVE_BUDGET_ONLY);
    };
    if expected_hash != recomputed_hash {
        return Ok(NATIVE_TRANSPORT_NATIVE_BUDGET_ONLY);
    }

    let features_out = match run_probe_command_bounded(codex_cmd, &["features", "list"], timeout) {
        Some(out) if out.status.success() => out,
        _ => return Ok(NATIVE_TRANSPORT_NATIVE_BUDGET_ONLY),
    };

    let stdout = String::from_utf8_lossy(&features_out.stdout);
    let mut features_map = std::collections::HashMap::new();
    for raw_line in stdout.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 3 {
            let name = parts[0];
            let enabled = match parts.last() {
                Some(&"true") => Some(true),
                Some(&"false") => Some(false),
                _ => None,
            };
            if let Some(en) = enabled {
                features_map.insert(name.to_string(), en);
            }
        }
    }

    if features_map.is_empty() {
        return Ok(NATIVE_TRANSPORT_NATIVE_BUDGET_ONLY);
    }

    let Some(scope_obj) = r.get("config_scope").and_then(Value::as_object) else {
        return Ok(NATIVE_TRANSPORT_NATIVE_BUDGET_ONLY);
    };

    for (k, v) in scope_obj {
        if let Some(expected_val) = v.as_bool() {
            match features_map.get(k) {
                Some(&live_val) => {
                    if live_val != expected_val {
                        return Ok(NATIVE_TRANSPORT_NATIVE_BUDGET_ONLY);
                    }
                }
                None => {
                    return Ok(NATIVE_TRANSPORT_NATIVE_BUDGET_ONLY);
                }
            }
        }
    }

    if let Some(cls) = r.get("classification").and_then(Value::as_str) {
        match cls {
            "native_model_override" => Ok(NATIVE_TRANSPORT_NATIVE_MODEL_OVERRIDE),
            "external_cli_only" => Ok(crate::verbs::drivers::NATIVE_TRANSPORT_EXTERNAL_CLI_ONLY),
            _ => Ok(NATIVE_TRANSPORT_NATIVE_BUDGET_ONLY),
        }
    } else {
        Ok(NATIVE_TRANSPORT_NATIVE_BUDGET_ONLY)
    }
}

pub(crate) fn native_transport_classification(root: &Path) -> D<&'static str> {
    let cmd = std::env::var("BEE_CODEX_PROBE_BIN").unwrap_or_else(|_| "codex".to_string());
    installed_native_transport_classification(root, &cmd, std::time::Duration::from_millis(2000))
}

pub(crate) fn installed_native_transport_classification(root: &Path, cmd: &str, timeout: std::time::Duration) -> D<&'static str> {
    // Exact installed-hook observation, not a version-range capability guess:
    // reports/cpc-1.md records opaque message bytes on Codex 0.154.0.
    if let Some(out) = run_probe_command_bounded(cmd, &["--version"], timeout)
        && out.status.success() && String::from_utf8_lossy(&out.stdout).trim() == "codex-cli 0.154.0" {
            return Ok("native_hook_input_opaque");
        }
    native_transport_classification_with_cmd(root, cmd, timeout)
}

type PreparedBrief = (Value, Vec<Value>, bool, Option<String>);

/// bee.mjs's `claimAndReserveForDispatch` — the claim, then one reserve per
/// declared file IN DECLARATION ORDER, stopping at the first conflict and
/// unwinding everything this call created, in REVERSE (reservations first,
/// then the claim), so the refusal can truthfully say the repo is back in its
/// pre-call state.
///
/// Both doors are the SHARED ones (`cells::claim_cell_from_flags`,
/// `reservations::reserve_path_atomic`), never a second copy — re-deriving
/// them would fork the store-mutation logic C1 exists to protect.
///
/// The outer `Err` carries `(Err2, claim_taken)` — dispatch review delta
/// (hpf-3): the claim door's own exotic-shape delegate fires BEFORE any
/// claim mutation (`handlers_write.rs:904`/`915` — a truthy non-object cell
/// or a truthy non-array `deps`, checked ahead of `claimCellCrossSession`),
/// so `claim_taken` is `false` there always. Every OTHER `?`-propagated
/// unproven shape below runs only after the claim door already returned
/// `Ok`, so `claim_taken` is `true` there. A caller deciding whether to
/// force-unclaim on refusal MUST read this flag first: forcing through an
/// ownership guard over a claim this call never took would write straight
/// through whatever the cell already held — open, or another live agent's
/// claim.
pub(crate) fn claim_and_reserve_for_dispatch(
    root: &Path,
    topo: Option<(&Path, &str)>,
    cell_id: &str,
    worker: &str,
    session_flag: Option<&str>,
) -> Result<Result<PreparedBrief, String>, (Err2, bool)> {
    use crate::verbs::cells;
    // ttl/isolate are structurally absent: bee.mjs builds `{id, worker}` plus
    // `session-id` only when one was passed.
    let door = match cells::claim_cell_from_flags(root, cell_id, worker, session_flag, None) {
        Ok(d) => d,
        Err(cells::Fail::Delegate) => return Err((Err2::Ex, false)),
        Err(cells::Fail::Thrown(m)) => return Ok(Err(m)),
    };
    // The claim STANDS from here on — wrap the remainder so any further
    // unproven-shape error reports `claim_taken: true`, never folded into
    // the pre-claim `false` case above.
    (move || -> R2<Result<PreparedBrief, String>> {
        let cell = door.cell;
        let claimed_id = match cell.get("id") {
            Some(Value::String(s)) => s.clone(),
            other => jsjson::js_to_string(other.unwrap_or(&Value::Null)),
        };
        // `Array.isArray(cell.files) ? cell.files.filter(f => typeof f === 'string' && f) : []`
        let files: Vec<String> = match cell.get("files") {
            Some(Value::Array(a)) => a
                .iter()
                .filter_map(|f| match f {
                    Value::String(s) if !s.is_empty() => Some(s.clone()),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        };

        let mut reserved: Vec<Value> = Vec::new();
        for file_path in &files {
            let section =
                reserve_path_atomic(topo, root.to_str().ok_or(Err2::Ex)?, worker, &claimed_id, file_path)?;
            let conflict_lines: Vec<String> = match section {
                ReserveOutcome::Reserved(reservation) => {
                    // The NORMALIZED path off the lease record, not files[i].
                    reserved.push(reservation.get("path").cloned().unwrap_or(Value::Null));
                    continue;
                }
                ReserveOutcome::Thrown(m) => return Ok(Err(m)),
                ReserveOutcome::ForeignHold(hold) => {
                    let or_unknown = |k: &str| match hold.get(k) {
                        Some(v) if truthy(v) => jsjson::js_to_string(v),
                        _ => "unknown".to_string(),
                    };
                    vec![format!(
                        "- checkout \"{}\" holds \"{}\" (cross-worktree hold, feature {}, cell {})",
                        hold.get("holder").map_or("undefined".into(), jsjson::js_to_string),
                        hold.get("path").map_or("undefined".into(), jsjson::js_to_string),
                        or_unknown("feature"),
                        or_unknown("cell"),
                    )]
                }
                ReserveOutcome::Conflicts(conflicts) => conflicts
                    .iter()
                    .map(|c| {
                        format!(
                            "- {} holds \"{}\" (cell {})",
                            c.get("agent").map_or("undefined".into(), jsjson::js_to_string),
                            c.get("path").map_or("undefined".into(), jsjson::js_to_string),
                            c.get("cell").map_or("undefined".into(), jsjson::js_to_string),
                        )
                    })
                    .collect(),
            };

            // Unwind, in reverse. Both rungs read stores this same call has
            // already probed (reserve_prechecks, and the claim door's own
            // prescans), so the Exotic arm below is unreachable in practice —
            // recorded as this branch's one accepted residual.
            let mut unwind_note = "the claim was unwound and state restored as found".to_string();
            let unwound = (|| -> R2<Result<(), String>> {
                if !reserved.is_empty()
                    && let Out::Thrown(m) = release_reservations_for_agent(
                        topo,
                        root.to_str().ok_or(Err2::Ex)?,
                        worker,
                        Some(&claimed_id),
                    )? {
                        return Ok(Err(m));
                    }
                match cells::unclaim_cell(root, &claimed_id, door.session_id.as_deref(), false) {
                    Ok(_) => Ok(Ok(())),
                    Err(cells::Fail::Delegate) => Err(Err2::Ex),
                    Err(cells::Fail::Thrown(m)) => Ok(Err(m)),
                }
            })()?;
            if let Err(message) = unwound {
                unwind_note = format!(
                    "UNWIND FAILED ({message}) — restore by hand: bee reservations release --agent {worker} --cell {claimed_id} --json ; bee cells unclaim --id {claimed_id} --json"
                );
            }
            let mut lines = vec![format!(
                "dispatch prepare --claim: reservation conflict on cell \"{claimed_id}\" — nothing dispatched; {unwind_note}:"
            )];
            lines.extend(conflict_lines);
            return Ok(Err(lines.join("\n")));
        }

        // dp-r1: the claim (and every reservation) stands from here on — register
        // the claiming worker against the cell it now owns, THE SAME record shape
        // `bee state worker add --nickname <w> --cell <id> --tier <t> --status
        // running` writes (state_group::register_worker_for_cell reuses that
        // door's own write path). A registration failure never unwinds the claim
        // — it is real state the caller already holds — it only travels back as
        // `(worker_registered: false, Some(registration_error))` for the payload
        // to name loudly.
        let tier = match cell.get("tier") {
            Some(Value::String(t)) if !t.is_empty() => Some(t.clone()),
            _ => None,
        };
        let (worker_registered, registration_error) =
            match crate::verbs::state_group::register_worker_for_cell(root, worker, &claimed_id, tier.as_deref()) {
                Ok(()) => (true, None),
                Err(message) => (false, Some(message)),
            };
        Ok(Ok((cell, reserved, worker_registered, registration_error)))
    })()
    .map_err(|e| (e, true))
}

/// Emit the prompt-skew refusal on the caller's chosen stream, with timing,
/// exactly as the root refusals beside it do.
fn emit_prompt_skew(
    cwd: &Path,
    cmd: &str,
    name: &str,
    skew: &PromptSkew,
    use_json: bool,
    t0: Instant,
) -> ExitCode {
    let msg = prompt_skew_message(cmd, name, skew);
    if use_json {
        println!("{}", crate::jsjson::stringify(&serde_json::json!({ "error": msg })));
    } else {
        eprintln!("{msg}");
    }
    crate::errors::note_refusal(&msg);
    crate::verbs::record_timing(cwd, cmd, t0, false);
    ExitCode::FAILURE
}

fn explain_check(check: &str, pass: bool, detail: String) -> Value {
    serde_json::json!({ "check": check, "result": if pass { "pass" } else { "refuse" }, "detail": detail })
}

fn explain_claim(root: &Path, kind: &str, cell_id: Option<&str>, worker: Option<&str>, claim: bool, force_ownership: bool) -> Value {
    if kind != "cell" {
        return explain_check("claim", true, format!("--kind {kind} owns no cell"));
    }
    let Some(cell) = cell_id.and_then(|id| read_cell(root, id).ok().flatten()) else {
        return explain_check("claim", false, format!("cell \"{}\" not found", cell_id.unwrap_or("")));
    };
    let status = recorded_str(Some(&cell), "status").unwrap_or("");
    if claim {
        return explain_check("claim", status == "open", format!("cell is \"{status}\"; --claim needs an open cell"));
    }
    let worker = js_trim(worker.unwrap_or(""));
    let ownership = check_cell_claim_ownership(&cell, worker);
    match (ownership.ok, force_ownership) {
        (true, _) => explain_check("claim", true, format!("claimed by \"{worker}\"")),
        (false, true) => explain_check("claim", true, format!("--force-ownership overrides: {}", ownership.reason)),
        (false, false) => explain_check("claim", false, ownership.reason),
    }
}

pub(crate) fn explain_checks(
    root: &Path,
    kind: &str,
    cell_id: Option<&str>,
    worker: Option<&str>,
    claim: bool,
    force_ownership: bool,
    prepared: &Prepared,
) -> Vec<Value> {
    let claim_check = explain_claim(root, kind, cell_id, worker, claim, force_ownership);
    let (role, limits) = match prepared {
        Prepared::Thrown(msg) => (explain_check("role", false, msg.clone()), None),
        Prepared::Value(v) if v["ok"] == Value::Bool(false) => {
            let reason = v["reason"].as_str().unwrap_or("");
            let detail = format!("{reason}: {}", v["fix"].as_str().unwrap_or(""));
            if reason.starts_with("limits.") {
                (explain_check("role", true, "resolves to a herding agent".to_string()), Some(explain_check("limits", false, detail)))
            } else {
                (explain_check("role", false, detail), None)
            }
        }
        Prepared::Value(v) => {
            let economics = &v["economics"];
            let channel = economics["channel"].as_str().unwrap_or("");
            let role = explain_check("role", true, format!("{} via {channel}", economics["logical_tier"].as_str().unwrap_or("")));
            let detail = if channel == "herding-exec" { "within herding.limits" } else { "not a herding dispatch" };
            (role, Some(explain_check("limits", true, detail.to_string())))
        }
    };
    let limits = limits.unwrap_or_else(|| serde_json::json!({ "check": "limits", "result": "skip", "detail": "role did not resolve" }));
    let effort = match prepared {
        Prepared::Value(v) if v["economics"].is_object() => {
            let e = &v["economics"];
            let detail = match (e["effort_base"].as_str(), e["effort"].as_str()) {
                (Some(base), Some(effort)) => {
                    let step = e["effort_step"].as_i64().unwrap_or(0);
                    let step = if step > 0 { format!("+{step}") } else { step.to_string() };
                    format!("{base} → {effort} ({step}, {})", e["effort_reason"].as_str().unwrap_or(""))
                }
                _ => format!("none ({})", e["effort_reason"].as_str().unwrap_or("no-base")),
            };
            explain_check("effort", true, detail)
        }
        _ => serde_json::json!({ "check": "effort", "result": "skip", "detail": "role did not resolve" }),
    };
    vec![role, claim_check, limits, effort]
}

fn explain_text(checks: &[Value]) -> String {
    checks
        .iter()
        .map(|c| format!("{}: {} — {}", c["check"].as_str().unwrap_or(""), c["result"].as_str().unwrap_or(""), c["detail"].as_str().unwrap_or("")))
        .collect::<Vec<_>>()
        .join("\n")
}

pub(crate) fn run_dispatch_prepare(flags: Flags, use_json: bool, t0: Instant) -> Option<ExitCode> {
    if !crate::verbs::reservations::keys_known(
        &flags,
        &[
            "runtime",
            "kind",
            "cell",
            "worker",
            "force-ownership",
            "claim",
            "session-id",
            "purpose",
            "expertise",
            "role",
            "brief-file",
            "prompt-out",
            "feature",
            "stage",
            "release-version",
            "explain",
        ],
    ) {
        return None;
    }
    // `flags.claim === true`: a bare `--claim` or `--claim=true`. Any other
    // spelling is validate()'s to answer.
    let claim = match flags.get("claim") {
        None => false,
        Some(FlagV::Present) => true,
        Some(FlagV::S(s)) if s == "true" => true,
        Some(FlagV::S(s)) if s == "false" => false,
        Some(FlagV::S(_)) => return None,
    };
    // validate(): runtime/kind required + enum-checked.
    let runtime = flags.req_str("runtime")?.to_string();
    let kind = flags.req_str("kind")?.to_string();
    if !DISPATCH_RUNTIMES.contains(&runtime.as_str()) || !DISPATCH_KINDS.contains(&kind.as_str()) {
        return None; // validate()'s enum message
    }
    // `--session-id` is accepted for feature lane lookup on non-cell kinds, or
    // with `--claim` on cell kind.
    let session_flag: Option<String> = match (claim, kind.as_str(), flags.get("session-id")) {
        (_, _, None) => None,
        (false, "cell", Some(_)) => return None,
        (false, _, Some(FlagV::S(s))) => Some(s.clone()),
        (false, _, Some(FlagV::Present)) => None,
        (true, _, Some(FlagV::S(s))) => Some(s.clone()),
        (true, _, Some(FlagV::Present)) => return None, // String(true) — unproven
    };
    // validate(): boolean-typed --force-ownership given as =value.
    match flags.get("force-ownership") {
        None | Some(FlagV::Present) => {}
        Some(FlagV::S(s)) if s == "true" || s == "false" => {}
        Some(FlagV::S(_)) => return None,
    }
    let explain = match flags.get("explain") {
        None => false,
        Some(FlagV::Present) => true,
        Some(FlagV::S(s)) if s == "true" => true,
        Some(FlagV::S(s)) if s == "false" => false,
        Some(FlagV::S(_)) => return None,
    };
    let feature_flag = flags.truthy_str("feature").map(|s| js_trim(s).to_string()).filter(|s| !s.is_empty());
    let stage_flag = flags.truthy_str("stage").map(|s| js_trim(s).to_string()).filter(|s| !s.is_empty());
    let release_version_flag = flags.truthy_str("release-version").map(|s| js_trim(s).to_string()).filter(|s| !s.is_empty());
    // `typeof flags.cell === 'string' && flags.cell ? flags.cell : null`
    let cell_id = flags.truthy_str("cell").map(str::to_string);
    let worker = flags.truthy_str("worker").map(str::to_string);
    // Only read for a non-cell kind (prepare_dispatch itself ignores it for
    // `--kind cell`); `one_line` inside prepare_dispatch collapses it to a
    // single line, so no separate "<one line>" validation is needed here.
    let purpose = flags.truthy_str("purpose").map(str::to_string);
    // T012a: the role the caller declares for this dispatch. `truthy_str`
    // reads an empty or boolean-shaped `--role` as absent, which is the right
    // answer — a role that names nothing is no role at all, and the whole
    // point of the flag is that it is EXPLICIT. A name nothing configures is
    // refused inside `prepare_dispatch_with_role`, beside the FIX that lists
    // the roles this runtime can resolve.
    let role = flags.truthy_str("role").map(|r| js_trim(r).to_string()).filter(|r| !r.is_empty());
    let force_ownership = matches!(flags.get("force-ownership"), Some(FlagV::Present));

    let expertise_flag = match flags.get("expertise") {
        Some(FlagV::S(s)) => Some(s.as_str()),
        Some(FlagV::Present) => Some(""),
        None => None,
    };
    let expertise_entries = match expertise_flag {
        Some(raw) => match parse_expertise(raw) {
            Ok(entries) => Ok(entries),
            Err(e) => Err(e),
        },
        None => Ok(Vec::new()),
    };
    // slp-blind-lanes E1: the LaneBrief path. `FlagV::Present` (a bare
    // `--brief-file` with no value) is deliberately NOT a delegation like the
    // boolean-shaped flags above — the Node runtime it would delegate to was
    // deleted at the R6 cutover, so it resolves to the empty path and earns
    // `brief_file_unreadable`, a refusal that names its own remedy. An
    // argument shape this door cannot honour is refused, never shrugged at.
    let prompt_out_flag = flags.truthy_str("prompt-out").map(|s| js_trim(s).to_string()).filter(|s| !s.is_empty());
    let brief_flag: Option<String> = match flags.get("brief-file") {
        None => None,
        Some(FlagV::S(s)) => Some(s.clone()),
        Some(FlagV::Present) => Some(String::new()),
    };
    // The rendered reading list, resolved BEFORE the brief: the two may not
    // travel together (`expertise_beside_brief_refusal`), and that refusal
    // has to fire before the brief file is read.
    let (expertise_arg_error, expertise_block) = match expertise_entries {
        Ok(entries) => {
            let block = if entries.is_empty() {
                None
            } else {
                let lines: Vec<String> = entries
                    .iter()
                    .map(|e| format!("- {} — {}. Read it to {}.", e.path, e.purpose, e.read_to))
                    .collect();
                Some(lines.join("\n"))
            };
            (None, block)
        }
        Err(err) => (Some(err), None),
    };
    // Resolved here, before anything is built, so a refused brief never
    // reaches the payload build at all. A typed refusal, never a Thrown: the
    // caller of this door is an orchestrator firing 2–3 lanes, and it reads
    // `{ok:false, reason}` off every other refusal this command returns.
    //
    // The LEANING GUARD runs here too, on the resolved brief bytes and NOTHING
    // else — never `--purpose`, never `--expertise`, never the cell record. A
    // false fire on those would refuse the advisor consult Gate 3 itself
    // requires (`high_risk_advisor_refusal`) and deadlock the high-risk
    // workflow that approves guards, so the guard is handed one `&str` and the
    // door hands it nothing more. Its list and its arms live in
    // `brief_lint.rs` alone, so `bee blind check` can re-run the SAME rule
    // over a dossier's recorded brief without a second copy to drift.
    //
    // `resolve_brief_with_expertise`, never `resolve_brief_file`: a reading
    // list beside a brief is refused here, before the brief file is read,
    // because a list that reached a lane's payload would ride around the
    // guard on this very line.
    let (brief_text, brief_arg_refusal) = match resolve_brief_with_expertise(
        &kind,
        brief_flag.as_deref(),
        expertise_block.as_deref(),
    ) {
        Ok(Some(brief)) => match lint_brief(&brief) {
            Ok(()) => (Some(brief), None),
            Err(refusal) => (None, Some(refusal)),
        },
        Ok(None) => (None, None),
        Err(refusal) => (None, Some(refusal)),
    };

    // ── everything that can still delegate happens BEFORE prelude: its
    //    drift-cache write would otherwise swallow the Node re-run's
    //    manifest_changed line. ─────────────────────────────────────────────
    let cwd = std::env::current_dir().ok()?;
    let (roots, here) = resolve_root_serving_granted(&cwd);
    let root = match roots {
        // --claim is a cell-execution move on the shared control plane; it
        // keeps the granted-worktree refusal.
        Roots::Ordinary(r) if claim && here.is_some() => {
            let why = crate::roots::Unsupported::GrantedWorktree { main_root: r };
            return Some(emit_unsupported_root(&cwd, "dispatch prepare", use_json, t0, &why));
        }
        Roots::Ordinary(r) => r,
        Roots::Unsupported(why) => {
            return Some(emit_unsupported_root(&cwd, "dispatch prepare", use_json, t0, &why));
        }
        Roots::None => {
            return Some(emit_no_root_error(&cwd, "dispatch prepare", use_json, t0));
        }
    };
    let feature_flag = feature_flag.or_else(|| {
        granted_worktree_feature(&root, &kind, session_flag.as_deref(), here.as_deref())
    });
    let prompt_name = if kind == "cell" { "worker-cell" } else { kind.as_str() };
    // Skew used to `return None` — delegate to the Node renderer (C4). That
    // runtime was deleted at R6, so `None` reaches the dispatcher's generic
    // argument-shape classifier and blames the caller's flags for a stale
    // binary. Name it instead.
    let check_root = here.as_deref().unwrap_or(&root);
    if let Some(skew) = prompt_skew(check_root, prompt_name) {
        return Some(emit_prompt_skew(&cwd, "dispatch prepare", prompt_name, &skew, use_json, t0));
    }
    let classification = if runtime == "codex" {
        Some(native_transport_classification(&root).ok()?)
    } else {
        None
    };

    // ── --claim's own argument refusals. bee.mjs throws all three BEFORE
    //    prepareDispatch is ever called, so they are resolved here and the
    //    dry-run below is skipped entirely when one fires. ─────────────────
    let claim_arg_error: Option<String> = if !claim {
        None
    } else if kind != "cell" {
        Some(format!(
            "dispatch prepare: --claim is only valid with --kind cell (got --kind {kind}) — claiming and reserving are cell-execution moves; gather/reviewer/advisor dispatches never own a cell."
        ))
    } else if cell_id.is_none() {
        Some("dispatch prepare: --cell is required when --kind cell.".to_string())
    } else if worker.is_none() {
        Some("dispatch prepare: --worker is required when --kind cell.".to_string())
    } else {
        None
    };

    let arg_error = expertise_arg_error.or(claim_arg_error);

    // Dry-run the whole build to surface every delegate-shaped input before a
    // single byte (or the prepare-time log line) is produced. The build is
    // free of side effects apart from appendPrepareRecord, which is applied on
    // the SECOND pass only.
    //
    // With --claim this pass is a DELEGATION PROBE ONLY: bee.mjs sequences the
    // claim BEFORE the payload build, so a Thrown produced here (over the
    // still-unclaimed cell) is not necessarily the message the real,
    // post-claim build produces. Its verdict is discarded; only "would this
    // delegate?" is kept, and it is kept because after the claim's O_EXCL
    // write nothing may delegate at all (campaign rule 2).
    let prepared = if arg_error.is_some() || brief_arg_refusal.is_some() {
        Prepared::Value(Value::Null) // unused — the refusal short-circuits below
    } else {
        prepare_dispatch_wire(
            &root,
            &runtime,
            &kind,
            role.as_deref(),
            cell_id.as_deref(),
            worker.as_deref(),
            force_ownership || claim || explain,
            classification,
            purpose.as_deref(),
            false,
            expertise_block.as_deref(),
            brief_text.as_deref(),
            feature_flag.as_deref(),
            stage_flag.as_deref(),
            session_flag.as_deref(),
            release_version_flag.as_deref(),
        )
        .ok()?
    };
    if explain {
        if let Some(message) = arg_error.or_else(|| brief_arg_refusal.map(|r| jsjson::stringify(&r))) {
            if use_json {
                println!("{}", jsjson::stringify(&serde_json::json!({ "error": message })));
            } else {
                eprintln!("{message}");
            }
            return Some(ExitCode::FAILURE);
        }
        let checks = explain_checks(&root, &kind, cell_id.as_deref(), worker.as_deref(), claim, force_ownership, &prepared);
        if use_json {
            println!("{}", jsjson::stringify_pretty(&serde_json::json!({ "ok": true, "explain": checks })));
        } else {
            println!("{}", explain_text(&checks));
        }
        return Some(ExitCode::SUCCESS);
    }
    // The cross-worktree hold topology reservePathAtomic resolves for itself.
    // `prelude` above already narrowed this to an ORDINARY checkout, so this
    // is always `(workRoot, "main")` — a linked worktree delegated earlier.
    let topology = match claim {
        false => None,
        true => match crate::roots::resolve_store_root_worktree(&cwd) {
            crate::roots::RootsWt::Go(r) => r.hold_topology(),
            _ => return None,
        },
    };

    let ctx = match ctx_serving_granted("dispatch prepare", use_json, t0)? {
        Ok(c) => c,
        Err(code) => return Some(code),
    };
    if let Some(message) = arg_error {
        return finish(&ctx, Ok(Out::Thrown(message)));
    }
    // The `--brief-file` refusals, in the shape every other prepare refusal
    // takes: emitted as the command's own JSON, exit 0, `{ok:false}` saying
    // which arm fired and how to fix it. Nothing was claimed, reserved or
    // logged before this point, so a refusal here leaves no state behind.
    if let Some(refusal) = brief_arg_refusal {
        let text = jsjson::stringify_pretty(&refusal);
        return finish(&ctx, Ok(Out::Emit(refusal, text, 0)));
    }

    if let Prepared::Value(refusal) = &prepared
        && refusal["reason"].as_str().is_some_and(|r| r.starts_with("limits.")) {
            let text = jsjson::stringify_pretty(refusal);
            return finish(&ctx, Ok(Out::Emit(refusal.clone(), text, 0)));
        }

    // ── the claim + reserve gesture, before the payload build (Node's order).
    let mut claim_outcome: Option<Vec<Value>> = None;
    let mut worker_registered = false;
    let mut registration_error: Option<String> = None;
    if claim {
        let topo = topology.as_ref().map(|(m, h)| (m.as_path(), h.as_str()));
        match claim_and_reserve_for_dispatch(
            &ctx.root,
            topo,
            cell_id.as_deref().unwrap_or(""),
            worker.as_deref().unwrap_or(""),
            session_flag.as_deref(),
        ) {
            Ok(Ok((_cell, reserved, registered, reg_err))) => {
                claim_outcome = Some(reserved);
                worker_registered = registered;
                registration_error = reg_err;
            }
            Ok(Err(message)) => return finish(&ctx, Ok(Out::Thrown(message))),
            // The single-cell path never unwinds here either way (it simply
            // delegates the whole command to Node on an unproven shape), so
            // `claim_taken` carries no decision to make here — only the
            // Err2 payload does, byte-identical to before this door started
            // reporting it.
            Err((e, _claim_taken)) => return finish(&ctx, Err(e)),
        }
    }

    let out: R2<Out> = match prepared {
        Prepared::Thrown(msg) if !claim => Ok(Out::Thrown(msg)),
        _ => {
            // Re-run for real so the prepare-time record is appended exactly
            // once, with a freshly minted dispatch_id/ts like Node's.
            match prepare_dispatch_wire_out(
                &ctx.root,
                &runtime,
                &kind,
                role.as_deref(),
                cell_id.as_deref(),
                worker.as_deref(),
                force_ownership,
                classification,
                purpose.as_deref(),
                true,
                expertise_block.as_deref(),
                brief_text.as_deref(),
                feature_flag.as_deref(),
                stage_flag.as_deref(),
                session_flag.as_deref(),
                release_version_flag.as_deref(),
                prompt_out_flag.as_deref(),
            ) {
                Ok(Prepared::Value(result)) => {
                    // `claimOutcome ? {...out, claimed:true, reserved} : out`
                    // — the claim/reservations are real state either way, so
                    // the result names them beside the payload.
                    let mut result = match &claim_outcome {
                        None => result,
                        Some(reserved) => {
                            let mut m = match result {
                                Value::Object(m) => m,
                                other => return finish(&ctx, Ok(Out::Emit(other, String::new(), 0))),
                            };
                            m.insert("claimed".into(), Value::Bool(true));
                            m.insert("reserved".into(), Value::Array(reserved.clone()));
                            // dp-r1: named loudly either way — the payload IS
                            // the printed text below, json mode or not.
                            m.insert("worker_registered".into(), Value::Bool(worker_registered));
                            if let Some(err) = &registration_error {
                                m.insert("registration_error".into(), Value::String(err.clone()));
                            }
                            Value::Object(m)
                        }
                    };

                    // dp-r2: a claim-less `--kind cell` prepare of a cell
                    // `--worker` already owns registers the worker too — the
                    // SAME write dp-r1 (above) makes after a fresh `--claim`,
                    // so `bee state worker list` and the B44 close-time door
                    // (`registered_worker_for_cell`) see the worker whether
                    // or not this particular call claimed anything. Re-reads
                    // the SAME cell record `prepare_dispatch`'s own
                    // ownership gate just read to build `result`, so the two
                    // never disagree: an ownership refusal there already
                    // returned a refusal envelope (`Ok(false)`, this arm
                    // never reached) before this branch runs, and registers
                    // nothing here either. A registration failure never
                    // turns the prepare itself into a failure — only the
                    // payload names it, same as dp-r1.
                    if claim_outcome.is_none() && kind == "cell"
                        && let (Some(id), Some(w)) = (cell_id.as_deref(), worker.as_deref()) {
                            let trimmed = js_trim(w).to_string();
                            if let Ok(Some(loaded)) = read_cell(&ctx.root, id) {
                                let ownership = check_cell_claim_ownership(&loaded, &trimmed);
                                if ownership.ok {
                                    let tier = match loaded.get("tier") {
                                        Some(Value::String(t)) if !t.is_empty() => Some(t.clone()),
                                        _ => None,
                                    };
                                    let (registered, reg_err) =
                                        match crate::verbs::state_group::register_worker_for_cell(
                                            &ctx.root,
                                            &trimmed,
                                            id,
                                            tier.as_deref(),
                                        ) {
                                            Ok(()) => (true, None),
                                            Err(message) => (false, Some(message)),
                                        };
                                    let mut m = match result {
                                        Value::Object(m) => m,
                                        other => return finish(&ctx, Ok(Out::Emit(other, String::new(), 0))),
                                    };
                                    m.insert("worker_registered".into(), Value::Bool(registered));
                                    if let Some(err) = &reg_err {
                                        m.insert("registration_error".into(), Value::String(err.clone()));
                                    }
                                    result = Value::Object(m);
                                }
                            }
                        }

                    if let (false, Some(leaning)) = (use_json, result.get("purpose_leaning")) {
                        eprintln!(
                            "warning: --purpose carries leaning language ({}) — {}",
                            leaning["reason"].as_str().unwrap_or_default(),
                            leaning["fix"].as_str().unwrap_or_default()
                        );
                    }
                    let text = jsjson::stringify_pretty(&result);
                    Ok(Out::Emit(result, text, 0))
                }
                Ok(Prepared::Thrown(msg)) => Ok(Out::Thrown(msg)),
                // Accepted residual, recorded in the module header: a
                // delegate-shaped input that the pre-claim probe did not see.
                // Unreachable in practice — record=true differs from the
                // probe only by appendPrepareRecord.
                Err(_) => Err(Err2::Ex),
            }
        }
    };
    finish(&ctx, out)
}

// ═══ dispatch wave ══════════════════════════════════════════════════════════
//
// `bee dispatch wave` — no bee.mjs counterpart (workflow-lessons wfl-4): the
// current schedule wave (`cells::compute_schedule`, the SAME door `cells
// schedule` reads), claimed and prepared in one call instead of one `dispatch
// prepare --cell <id> --worker <name> --claim` per cell. Every cell in the
// wave runs through the identical shared doors `dispatch prepare --claim`
// uses — `claim_and_reserve_for_dispatch` then `prepare_dispatch` — so a
// wave payload is byte-identical to what the single-cell command would have
// emitted for that cell; this command only saves the orchestrator the
// per-cell round trips. One cell's refusal (already claimed, a reservation
// conflict) never aborts the rest of the wave — it is recorded in `skipped`
// with a typed reason and the loop continues.
//
// dispatch review P1: this door MUTATES the shared control plane (claims,
// reservations, worker rows), unlike its read-only sibling `cells schedule`
// — whose all-features default it had inherited by construction. The
// resolved feature is exactly one of: an explicit `--feature`, the calling
// session's bound lane, or the default record's own `feature` (the same
// three-step `resolve_mutation_lock_scope` every mutating `state` verb
// already resolves against); nothing resolving is a typed refusal, never a
// silent every-feature grab. `--limit <n>` (a positive integer) caps how
// many cells of the current wave are actually claimed — the rest of the
// wave is simply left untouched, not reported — bounding a speculative
// batch by what the caller can actually spawn workers for; omitted, the
// whole wave stands as before.

/// The worker nickname `dispatch wave` claims each cell under when the
/// caller does not hand one down: derived from the cell id alone, so two
/// runs against the same still-open cell (or a human reading the claim
/// trace) see a stable, self-explaining name — never a counter that drifts
/// with call order.
pub(crate) fn auto_wave_worker_name(cell_id: &str) -> String {
    format!("w-{cell_id}")
}

/// Classifies a `claim_and_reserve_for_dispatch` refusal string into the
/// named `skipped` reasons the cell calls out — "an unwind of that same
/// refusal itself failed", "already claimed", and "a reservation conflict"
/// — falling back to a generic `claim_refused` for any other typed refusal
/// that door can produce (budget caps, an unapproved execution gate, and the
/// like). Message-sniffing is the one option here: the door returns a
/// rendered String, not a typed enum, by the same design `dispatch prepare
/// --claim`'s own single-cell caller already accepts.
///
/// `UNWIND FAILED` is checked FIRST (review P2): the door's own reservation-
/// conflict message already embeds its unwind note in the same string
/// (`"...reservation conflict on cell ...; UNWIND FAILED (...)..."`), so a
/// naive "reservation conflict" match alone would bury a leaked claim behind
/// the ordinary, already-handled `reservation_conflict` reason instead of
/// surfacing the worse, still-open state.
pub(crate) fn wave_skip_reason(message: &str) -> &'static str {
    if message.contains("UNWIND FAILED") {
        "unwind_failed"
    } else if message.contains("reservation conflict") {
        "reservation_conflict"
    } else if message.contains("not \"open\"") {
        "already_claimed"
    } else {
        "claim_refused"
    }
}

pub(crate) fn wave_rebuild_command(runtime: &str, cell_id: &str) -> String {
    format!(
        ".bee/bin/bee dispatch prepare --runtime {runtime} --kind cell --cell {cell_id} --worker {} --json",
        auto_wave_worker_name(cell_id)
    )
}

fn wave_skip(id: &str, reason: &'static str, detail: String) -> Value {
    let mut s = Map::new();
    s.insert("id".into(), Value::String(id.to_string()));
    s.insert("reason".into(), Value::String(reason.to_string()));
    s.insert("detail".into(), Value::String(detail));
    Value::Object(s)
}

/// dp-r1's registration counterpart: strips the `(nickname, cell)` worker
/// row a wave claim registered, before `unwind_wave_claim` undoes the claim
/// itself (dispatch review, carried: prepare.rs:1021-1025 registers this
/// exact row, but the unwind never removed it). `state worker remove`
/// (`state_group/workers.rs::run_worker_remove`) exists but is nickname-only
/// — it would strip EVERY cell that nickname ever held, wrong here since a
/// worker legitimately holding a different cell must be left standing — so
/// this goes through the SAME `worker_mutate` lock+read+write frame
/// `register_worker_for_cell` writes through, scoped to the exact
/// `(nickname, cell)` pair a claim ever registers. Idempotent: a row that
/// was never registered (the claim failed before dp-r1 ran) leaves nothing
/// to remove, same as `release_reservations_for_agent` against an
/// agent/cell pair holding no reservations — `None` on success either way.
fn unregister_worker_for_cell(root: &Path, nickname: &str, cell: &str) -> Option<String> {
    let nickname_v = Value::String(nickname.to_string());
    let cell_v = Value::String(cell.to_string());
    match crate::verbs::state_group::worker_mutate(root, move |workers| {
        workers.retain(|w| {
            !(truthy(w) && w.get("nickname") == Some(&nickname_v) && w.get("cell") == Some(&cell_v))
        });
        Ok(String::new())
    }) {
        Ok(_) => None,
        Err(Err2::Msg(m)) => Some(m),
        Err(Err2::Ex) => Some("removing the worker row hit an unsupported store shape".to_string()),
    }
}

/// Best-effort unwind for a wave-loop claim that must be undone before its
/// cell lands in `skipped`: either a claim+reserve that SUCCEEDED,
/// immediately followed by a `prepare_dispatch` that failed to build a
/// payload over the very cell it just loaded (kind is always "cell", the
/// worker is always non-empty, and ownership always matches the claim this
/// same call just took — see `prepare_dispatch`'s Thrown arms); or (review
/// P2) a `claim_and_reserve_for_dispatch` call whose OWN internal unwind
/// never ran because its failure propagated out through a bare `?` on
/// `reserve_path_atomic`, mid-loop, after the claim itself already stood —
/// the wave loop cannot see how many of that cell's files were reserved
/// before the failure, so it cannot hand this function an accurate
/// `reserved` list. Always attempts every step (release, unclaim, worker-row
/// removal) regardless of what the caller can prove happened —
/// `release_reservations_for_agent` and `unregister_worker_for_cell` are
/// both no-ops when nothing matches, so calling them on a claim that never
/// got that far costs nothing. Mirrors `claim_and_reserve_for_dispatch`'s
/// own unwind (reservations first, then the claim, in reverse), with
/// `force_ownership` on the unclaim since this call is undoing its own,
/// still-fresh claim rather than resolving a contested one — the caller MUST
/// only reach here when `claim_taken` is true (see
/// `claim_and_reserve_for_dispatch`'s own doc comment); calling this over a
/// claim the wave never took would force through an ownership guard it does
/// not own.
pub(crate) fn unwind_wave_claim(root: &Path, topo: Option<(&Path, &str)>, worker: &str, id: &str) -> String {
    let mut note = "the claim, its reservations and its worker row were unwound".to_string();
    let release_failed =
        match release_reservations_for_agent(topo, root.to_str().unwrap_or(""), worker, Some(id)) {
            Ok(Out::Thrown(m)) => Some(m),
            Err(_) => Some("release_reservations_for_agent hit an unproven shape".to_string()),
            Ok(_) => None,
        };
    let unclaim_failed = match crate::verbs::cells::unclaim_cell(root, id, None, true) {
        Ok(_) => None,
        Err(crate::verbs::cells::Fail::Delegate) => {
            Some("unclaim_cell hit an unproven shape".to_string())
        }
        Err(crate::verbs::cells::Fail::Thrown(m)) => Some(m),
    };
    let worker_row_failed = unregister_worker_for_cell(root, worker, id);
    if release_failed.is_some() || unclaim_failed.is_some() || worker_row_failed.is_some() {
        note = format!(
            "UNWIND FAILED (release: {}; unclaim: {}; worker row: {}) — restore by hand: bee reservations release --agent {worker} --cell {id} --json ; bee cells unclaim --id {id} --force-ownership --json ; bee state worker remove --nickname {worker} --json",
            release_failed.as_deref().unwrap_or("ok"),
            unclaim_failed.as_deref().unwrap_or("ok"),
            worker_row_failed.as_deref().unwrap_or("ok"),
        );
    }
    note
}

/// provenance: none — new native command (workflow-lessons wfl-4).
pub(crate) fn run_dispatch_wave(flags: Flags, use_json: bool, t0: Instant) -> Option<ExitCode> {
    if !crate::verbs::reservations::keys_known(
        &flags,
        &["runtime", "feature", "session-id", "limit", "run", "rolling"],
    ) {
        return None;
    }
    let runtime = flags.req_str("runtime")?.to_string();
    if !DISPATCH_RUNTIMES.contains(&runtime.as_str()) {
        return None; // validate()'s enum message equivalent
    }
    let feature_flag = flags.truthy_str("feature").map(str::to_string);
    let session_flag = flags.truthy_str("session-id").map(str::to_string);
    // `--limit`: shape only here (a bare `--limit` with no value is
    // unproven); the positive-integer value check waits for `ctx` below so
    // a bad value gets the same typed refusal every other value-shape
    // problem in this door gets, not a bare "unsupported command shape".
    let limit_flag = match flags.get("limit") {
        None => None,
        Some(FlagV::S(s)) => Some(s.clone()),
        Some(FlagV::Present) => return None,
    };
    let run_flag = match flags.get("run") {
        None => false,
        Some(FlagV::Present) => true,
        Some(FlagV::S(s)) if s == "true" => true,
        Some(FlagV::S(s)) if s == "false" => false,
        Some(FlagV::S(_)) => return None,
    };
    let rolling_flag = match flags.get("rolling") {
        None => false,
        Some(FlagV::Present) => true,
        Some(FlagV::S(s)) if s == "true" => true,
        Some(FlagV::S(s)) if s == "false" => false,
        Some(FlagV::S(_)) => return None,
    };

    let cwd = std::env::current_dir().ok()?;
    let root = match resolve_store_root(&cwd) {
        Roots::Ordinary(r) => r,
        Roots::Unsupported(why) => {
            return Some(emit_unsupported_root(&cwd, "dispatch wave", use_json, t0, &why));
        }
        Roots::None => {
            return Some(emit_no_root_error(&cwd, "dispatch wave", use_json, t0));
        }
    };
    // Every wave cell renders the "worker-cell" prompt (kind is always
    // "cell") — the same skew guard `dispatch prepare --claim` applies.
    if let Some(skew) = prompt_skew(&root, "worker-cell") {
        return Some(emit_prompt_skew(&cwd, "dispatch wave", "worker-cell", &skew, use_json, t0));
    }
    let classification = if runtime == "codex" {
        Some(native_transport_classification(&root).ok()?)
    } else {
        None
    };
    // Claiming is not optional for `dispatch wave` (there is no read-only
    // mode), so the hold topology is always resolved up front — the same
    // narrow-door check `dispatch prepare --claim` makes.
    let topology: Option<(PathBuf, String)> =
        match crate::roots::resolve_store_root_worktree(&cwd) {
            crate::roots::RootsWt::Go(r) => r.hold_topology(),
            _ => return None,
        };

    let ctx = match prelude("dispatch wave", use_json, t0)? {
        Pre::Go(c) => c,
        Pre::Emitted(code) => return Some(code),
    };

    // dispatch review P1: resolve the ONE feature this wave targets — an
    // explicit `--feature`, else the calling session's bound lane, else the
    // default record's own `feature` — the identical three-step resolution
    // `resolve_mutation_lock_scope` gives every mutating `state` verb.
    // Nothing resolving is a typed refusal: a mutating wave never falls back
    // to the read-only `cells schedule` default of every feature at once.
    let scope = match crate::verbs::state_group::resolve_mutation_lock_scope(
        &ctx.root,
        feature_flag.as_deref(),
        false,
    ) {
        Ok(s) => s,
        Err(_) => return finish(&ctx, Err(Err2::Ex)),
    };
    let Some(feature) = scope.feature else {
        return finish(
            &ctx,
            Err(Err2::Msg(
                "dispatch wave: refused — no feature resolved (no --feature given, the \
                 calling session has no bound lane, and the default record names none). \
                 FIX: pass --feature <name> naming the pipeline to dispatch."
                    .to_string(),
            )),
        );
    };
    let limit: Option<usize> = match &limit_flag {
        None => None,
        Some(raw) => match raw.trim().parse::<u64>() {
            Ok(n) if n > 0 => Some(n as usize),
            _ => {
                return finish(
                    &ctx,
                    Err(Err2::Msg(
                        "dispatch wave: --limit must be a positive integer.".to_string(),
                    )),
                );
            }
        },
    };

    if rolling_flag && !run_flag {
        return finish(
            &ctx,
            Err(Err2::Msg(
                "dispatch wave: refused — --rolling refills slots from finished runs, so it \
                 needs --run. FIX: pass --run with --rolling, or drop --rolling."
                    .to_string(),
            )),
        );
    }

    if rolling_flag {
        let topo = topology.as_ref().map(|(m, h)| (m.as_path(), h.as_str()));
        let mut attempted: HashSet<String> = HashSet::new();
        let mut fill = |slots: usize, skipped: &mut Vec<Value>| {
            let mut items: Vec<(String, Value)> = Vec::new();
            let mut herding = 0usize;
            let mut economics: Vec<Value> = Vec::new();
            while herding < slots {
                let Ok(cells) =
                    crate::verbs::cells::list_cells(&ctx.root, Some(feature.as_str()), None)
                else {
                    break;
                };
                let schedule = crate::verbs::cells::compute_schedule(&cells);
                let open = |id: &String| {
                    cells.iter().any(|c| {
                        c.get("id").and_then(Value::as_str) == Some(id.as_str())
                            && c.get("status").and_then(Value::as_str) == Some("open")
                    })
                };
                let Some(id) = schedule
                    .waves
                    .first()
                    .and_then(|w| w.iter().find(|id| !attempted.contains(*id) && open(id)))
                    .cloned()
                else {
                    break;
                };
                attempted.insert(id.clone());
                let before = items.len();
                claim_wave_cell(
                    &ctx.root,
                    topo,
                    &runtime,
                    classification,
                    session_flag.as_deref(),
                    &id,
                    &mut items,
                    skipped,
                    &mut economics,
                );
                if items.len() > before && wave_run::is_herding(&items[items.len() - 1].1) {
                    herding += 1;
                }
            }
            items
        };
        let (value, code) = wave_run::run_rolling(&ctx.root, limit, &mut fill);
        let text = jsjson::stringify_pretty(&value);
        return finish(&ctx, Ok(Out::Emit(value, text, code)));
    }

    let cells = match crate::verbs::cells::list_cells(&ctx.root, Some(feature.as_str()), None) {
        Ok(cells) => cells,
        Err(crate::verbs::cells::Delegate) => return finish(&ctx, Err(Err2::Ex)),
    };
    // Same exotic-id guard `cells schedule` applies before scheduling.
    for cell in &cells {
        let schedulable =
            matches!(cell.get("status"), Some(Value::String(s)) if s == "open" || s == "claimed");
        if schedulable && !matches!(cell.get("id"), Some(Value::String(_))) {
            return finish(&ctx, Err(Err2::Ex));
        }
    }
    let schedule = crate::verbs::cells::compute_schedule(&cells);
    let mut wave_ids: Vec<String> = schedule.waves.first().cloned().unwrap_or_default();
    if let Some(n) = limit {
        wave_ids.truncate(n);
    }

    let topo = topology.as_ref().map(|(m, h)| (m.as_path(), h.as_str()));
    let mut wave_items: Vec<(String, Value)> = Vec::new();
    let mut skipped: Vec<Value> = Vec::new();
    let mut economics: Vec<Value> = Vec::new();

    for id in &wave_ids {
        claim_wave_cell(
            &ctx.root,
            topo,
            &runtime,
            classification,
            session_flag.as_deref(),
            id,
            &mut wave_items,
            &mut skipped,
            &mut economics,
        );
    }

    if run_flag {
        let (value, code) = wave_run::run_wave(&ctx.root, &wave_items, &skipped);
        let text = jsjson::stringify_pretty(&value);
        return finish(&ctx, Ok(Out::Emit(value, text, code)));
    }

    let mut result = Map::new();
    result.insert(
        "wave".into(),
        Value::Array(wave_items.into_iter().map(|(_, item)| item).collect()),
    );
    result.insert("skipped".into(), Value::Array(skipped));
    result.insert("economics".into(), Value::Array(economics));
    let result = Value::Object(result);
    let text = jsjson::stringify_pretty(&result);
    finish(&ctx, Ok(Out::Emit(result, text, 0)))
}

fn claim_wave_cell(
    root: &Path,
    topo: Option<(&Path, &str)>,
    runtime: &str,
    classification: Option<&str>,
    session: Option<&str>,
    id: &String,
    wave_items: &mut Vec<(String, Value)>,
    skipped: &mut Vec<Value>,
    economics: &mut Vec<Value>,
) {
    let worker = auto_wave_worker_name(id);
    match claim_and_reserve_for_dispatch(root, topo, id, &worker, session)
    {
        Err((_e, claim_taken)) if claim_taken => {
            // dispatch review P2: `claim_and_reserve_for_dispatch`'s own
            // `?`-propagated Err never reaches ITS internal unwind, so
            // the claim (and any reservations it already took) may
            // still stand — best-effort undo it here rather than leak
            // it, and name the cell in the detail either way.
            let note = unwind_wave_claim(root, topo, &worker, id);
            let unwind_failed = note.contains("UNWIND FAILED");
            skipped.push(wave_skip(
                id,
                if unwind_failed { "unwind_failed" } else { "unsupported" },
                format!(
                    "cell \"{id}\" hit an unproven shape mid-wave — run \
                     `bee dispatch prepare --cell {id} --worker {worker} --runtime {runtime} --claim` \
                     for it directly. ({note})"
                ),
            ));
        }
        Err((_e, _claim_taken)) => {
            // dispatch review delta (hpf-3): the claim door itself never
            // took this cell — an exotic-shape delegate fired ahead of
            // the claim (handlers_write.rs:904/915), possibly over a
            // cell ALREADY claimed by a live agent. Nothing here to
            // unwind, and force-unclaiming would write straight through
            // whatever the cell already held (open, or that other
            // agent's claim) rather than something THIS call put there.
            // Report the real reason; no unwind note — there is nothing
            // to report an unwind of.
            skipped.push(wave_skip(
                id,
                "claim_refused",
                format!(
                    "cell \"{id}\" hit an unproven shape mid-wave before any claim was \
                     taken — run `bee dispatch prepare --cell {id} --worker {worker} \
                     --runtime {runtime} --claim` for it directly."
                ),
            ));
        }
        Ok(Err(message)) => {
            let reason = wave_skip_reason(&message);
            skipped.push(wave_skip(id, reason, message));
        }
        Ok(Ok((_cell, reserved, worker_registered, registration_error))) => {
            match prepare_dispatch(
                root,
                runtime,
                "cell",
                Some(id.as_str()),
                Some(worker.as_str()),
                false,
                classification,
                None,
                true,
                None,
            ) {
                // pi-support D5 in the WAVE door: the same refusal
                // `dispatch prepare` emits, and the claim this loop just
                // took is unwound rather than left standing on a cell
                // nothing can dispatch. Every cell of a pi wave resolves
                // the same `team.pi` table, so this fires for the whole
                // wave or for none of it — the operator gets a `skipped`
                // row per cell naming the slot and the herding shape,
                // instead of a `wave` array of refusals holding claims.
                Ok(Prepared::Value(result))
                    if matches!(
                        result.get("reason").and_then(Value::as_str),
                        Some(r) if r == PI_HERDING_ONLY_REASON || r == AGY_HERDING_ONLY_REASON
                    ) =>
                {
                    let reason = if result.get("reason").and_then(Value::as_str) == Some(AGY_HERDING_ONLY_REASON) {
                        AGY_HERDING_ONLY_REASON
                    } else {
                        PI_HERDING_ONLY_REASON
                    };
                    let note = unwind_wave_claim(root, topo, &worker, id);
                    let fix =
                        result.get("fix").and_then(Value::as_str).unwrap_or_default();
                    skipped.push(wave_skip(
                        id,
                        reason,
                        format!("cell \"{id}\": {fix} — {note}"),
                    ));
                }
                Ok(Prepared::Value(result)) => {
                    let mut m = match result {
                        Value::Object(m) => m,
                        // kind "cell" always renders an object envelope
                        // (either the full payload or a typed refusal);
                        // this arm is unreached in practice.
                        other => {
                            wave_items.push((id.clone(), other));
                            return;
                        }
                    };
                    m.insert("claimed".into(), Value::Bool(true));
                    m.insert("rebuild".into(), Value::String(wave_rebuild_command(runtime, id)));
                    m.insert("reserved".into(), Value::Array(reserved));
                    m.insert("worker_registered".into(), Value::Bool(worker_registered));
                    if let Some(err) = &registration_error {
                        m.insert("registration_error".into(), Value::String(err.clone()));
                    }
                    if let Some(Value::Object(econ)) = m.get("economics") {
                        let mut e = econ.clone();
                        e.insert("id".into(), Value::String(id.clone()));
                        economics.push(Value::Object(e));
                    }
                    wave_items.push((id.clone(), Value::Object(m)));
                }
                Ok(Prepared::Thrown(msg)) => {
                    let note = unwind_wave_claim(root, topo, &worker, id);
                    skipped.push(wave_skip(
                        id,
                        "prepare_failed",
                        format!("cell \"{id}\": {msg} — {note}"),
                    ));
                }
                Err(Delegate) => {
                    let note = unwind_wave_claim(root, topo, &worker, id);
                    skipped.push(wave_skip(
                        id,
                        "prepare_failed",
                        format!(
                            "cell \"{id}\": prepare_dispatch hit an unproven shape mid-wave — {note}"
                        ),
                    ));
                }
            }
        }
    }
}

pub(crate) fn authorize_dispatch_permit(
    root: &Path,
    dispatch_id: &str,
    release_version: &str,
    session_id: Option<&str>,
) -> Result<Value, Value> {
    let id_bytes = dispatch_id.as_bytes();
    let valid_dispatch_id = id_bytes.len() == 36
        && id_bytes.iter().enumerate().all(|(idx, byte)| {
            if matches!(idx, 8 | 13 | 18 | 23) {
                *byte == b'-'
            } else {
                byte.is_ascii_hexdigit()
            }
        });
    if !valid_dispatch_id {
        let mut r = Map::new();
        r.insert("ok".into(), Value::Bool(false));
        r.insert("type".into(), Value::String("refused".into()));
        r.insert("reason".into(), Value::String("deploy_authorization_unknown".into()));
        r.insert("fix".into(), Value::String("dispatch id must be a generated UUID.".into()));
        return Err(Value::Object(r));
    }

    let auth_dir = root.join(".bee").join("authorizations");
    let marker_path = auth_dir.join(format!("{dispatch_id}.json"));
    if marker_path.exists() {
        let mut r = Map::new();
        r.insert("ok".into(), Value::Bool(false));
        r.insert("type".into(), Value::String("refused".into()));
        r.insert("reason".into(), Value::String("deploy_authorization_consumed".into()));
        r.insert("dispatch_id".into(), Value::String(dispatch_id.to_string()));
        r.insert(
            "fix".into(),
            Value::String(format!(
                "this dispatch authorization has already been consumed; dispatch a new deployment run: bee dispatch prepare --runtime <runtime> --kind gather --feature <feature> --stage deployment --role deploy --release-version {release_version} --json"
            )),
        );
        return Err(Value::Object(r));
    }

    let log_path = root.join(".bee").join("logs").join("dispatch.jsonl");
    if !log_path.exists() {
        let mut r = Map::new();
        r.insert("ok".into(), Value::Bool(false));
        r.insert("type".into(), Value::String("refused".into()));
        r.insert("reason".into(), Value::String("deploy_authorization_unknown".into()));
        r.insert("dispatch_id".into(), Value::String(dispatch_id.to_string()));
        r.insert("fix".into(), Value::String("no dispatch log found; dispatch with deployment stage and deploy role first.".into()));
        return Err(Value::Object(r));
    }

    let content = match std::fs::read_to_string(&log_path) {
        Ok(c) => c,
        Err(e) => {
            let mut r = Map::new();
            r.insert("ok".into(), Value::Bool(false));
            r.insert("type".into(), Value::String("refused".into()));
            r.insert("reason".into(), Value::String("deploy_authorization_unknown".into()));
            r.insert("fix".into(), Value::String(format!("failed to read dispatch log: {e}")));
            return Err(Value::Object(r));
        }
    };

    let mut matching_record: Option<Value> = None;
    for line in content.lines().rev() {
        if let Ok(val) = serde_json::from_str::<Value>(line)
            && val.get("dispatch_id").and_then(Value::as_str) == Some(dispatch_id) {
                matching_record = Some(val);
                break;
            }
    }

    let Some(record) = matching_record else {
        let mut r = Map::new();
        r.insert("ok".into(), Value::Bool(false));
        r.insert("type".into(), Value::String("refused".into()));
        r.insert("reason".into(), Value::String("deploy_authorization_unknown".into()));
        r.insert("dispatch_id".into(), Value::String(dispatch_id.to_string()));
        r.insert("fix".into(), Value::String("dispatch ID not found in dispatch log; dispatch with deployment stage and deploy role first.".into()));
        return Err(Value::Object(r));
    };

    let rec_ver = record.get("release_version").and_then(Value::as_str).unwrap_or("");
    if rec_ver.is_empty() || rec_ver != release_version {
        let mut r = Map::new();
        r.insert("ok".into(), Value::Bool(false));
        r.insert("type".into(), Value::String("refused".into()));
        r.insert("reason".into(), Value::String("deploy_authorization_wrong_version".into()));
        r.insert("dispatch_id".into(), Value::String(dispatch_id.to_string()));
        r.insert("authorized_version".into(), Value::String(rec_ver.to_string()));
        r.insert("requested_version".into(), Value::String(release_version.to_string()));
        r.insert("fix".into(), Value::String(format!("dispatch authorized version \"{rec_ver}\", but release requested \"{release_version}\".")));
        return Err(Value::Object(r));
    }

    let ts_str = record.get("ts").and_then(Value::as_str);
    let exp_str = record.get("expires_at").and_then(Value::as_str);

    let ts_dt = match ts_str {
        Some(s) => match chrono::DateTime::parse_from_rfc3339(s) {
            Ok(dt) => dt,
            Err(_) => {
                let mut r = Map::new();
                r.insert("ok".into(), Value::Bool(false));
                r.insert("type".into(), Value::String("refused".into()));
                r.insert("reason".into(), Value::String("deploy_authorization_malformed_expiry".into()));
                r.insert("dispatch_id".into(), Value::String(dispatch_id.to_string()));
                r.insert("fix".into(), Value::String("dispatch timestamp \"ts\" is malformed RFC-3339.".into()));
                return Err(Value::Object(r));
            }
        },
        None => {
            let mut r = Map::new();
            r.insert("ok".into(), Value::Bool(false));
            r.insert("type".into(), Value::String("refused".into()));
            r.insert("reason".into(), Value::String("deploy_authorization_malformed_expiry".into()));
            r.insert("dispatch_id".into(), Value::String(dispatch_id.to_string()));
            r.insert("fix".into(), Value::String("dispatch timestamp \"ts\" is missing.".into()));
            return Err(Value::Object(r));
        }
    };

    let exp_dt = match exp_str {
        Some(s) => match chrono::DateTime::parse_from_rfc3339(s) {
            Ok(dt) => dt,
            Err(_) => {
                let mut r = Map::new();
                r.insert("ok".into(), Value::Bool(false));
                r.insert("type".into(), Value::String("refused".into()));
                r.insert("reason".into(), Value::String("deploy_authorization_malformed_expiry".into()));
                r.insert("dispatch_id".into(), Value::String(dispatch_id.to_string()));
                r.insert("fix".into(), Value::String("dispatch expiration \"expires_at\" is malformed RFC-3339.".into()));
                return Err(Value::Object(r));
            }
        },
        None => {
            let mut r = Map::new();
            r.insert("ok".into(), Value::Bool(false));
            r.insert("type".into(), Value::String("refused".into()));
            r.insert("reason".into(), Value::String("deploy_authorization_malformed_expiry".into()));
            r.insert("dispatch_id".into(), Value::String(dispatch_id.to_string()));
            r.insert("fix".into(), Value::String("dispatch expiration \"expires_at\" is missing.".into()));
            return Err(Value::Object(r));
        }
    };

    let now = chrono::Utc::now();
    let created_at = ts_dt.with_timezone(&chrono::Utc);
    let expires_at = exp_dt.with_timezone(&chrono::Utc);
    let lifetime = expires_at.signed_duration_since(created_at);
    if created_at > now || lifetime.num_seconds() <= 0 || lifetime.num_seconds() > 2 * 3600 {
        let mut r = Map::new();
        r.insert("ok".into(), Value::Bool(false));
        r.insert("type".into(), Value::String("refused".into()));
        r.insert("reason".into(), Value::String("deploy_authorization_malformed_expiry".into()));
        r.insert("dispatch_id".into(), Value::String(dispatch_id.to_string()));
        r.insert("fix".into(), Value::String("dispatch lifetime must start now or earlier and end no more than two hours later.".into()));
        return Err(Value::Object(r));
    }
    let age = now.signed_duration_since(created_at);
    if age.num_seconds() > 2 * 3600 || now > expires_at {
        let mut r = Map::new();
        r.insert("ok".into(), Value::Bool(false));
        r.insert("type".into(), Value::String("refused".into()));
        r.insert("reason".into(), Value::String("deploy_authorization_stale".into()));
        r.insert("dispatch_id".into(), Value::String(dispatch_id.to_string()));
        r.insert(
            "fix".into(),
            Value::String(format!(
                "dispatch authorization expired (> 2 hours old); dispatch a new deployment run: bee dispatch prepare --runtime <runtime> --kind gather --feature <feature> --stage deployment --role deploy --release-version {release_version} --json"
            )),
        );
        return Err(Value::Object(r));
    }

    let current_commit = resolve_main_commit(root);
    let rec_commit = record.get("main_commit").and_then(Value::as_str).unwrap_or("");
    if current_commit.is_none() || rec_commit.is_empty() || current_commit.as_deref() != Some(rec_commit) {
        let mut r = Map::new();
        r.insert("ok".into(), Value::Bool(false));
        r.insert("type".into(), Value::String("refused".into()));
        r.insert("reason".into(), Value::String("deploy_authorization_wrong_commit".into()));
        r.insert("dispatch_id".into(), Value::String(dispatch_id.to_string()));
        r.insert("dispatch_commit".into(), Value::String(rec_commit.to_string()));
        r.insert("current_commit".into(), Value::String(current_commit.unwrap_or_default()));
        r.insert("fix".into(), Value::String("current main commit does not match the commit authorized at dispatch; dispatch again on current main.".into()));
        return Err(Value::Object(r));
    }

    let stage = record.get("stage").and_then(Value::as_str).unwrap_or("");
    if stage != "deployment" {
        let mut r = Map::new();
        r.insert("ok".into(), Value::Bool(false));
        r.insert("type".into(), Value::String("refused".into()));
        r.insert("reason".into(), Value::String("deploy_authorization_wrong_stage".into()));
        r.insert("dispatch_id".into(), Value::String(dispatch_id.to_string()));
        r.insert("stage".into(), Value::String(stage.to_string()));
        r.insert("fix".into(), Value::String("dispatch stage must be \"deployment\".".into()));
        return Err(Value::Object(r));
    }

    let role = record.get("planned_role").or_else(|| record.get("role")).and_then(Value::as_str).unwrap_or("");
    if role != "deploy" {
        let mut r = Map::new();
        r.insert("ok".into(), Value::Bool(false));
        r.insert("type".into(), Value::String("refused".into()));
        r.insert("reason".into(), Value::String("deploy_authorization_wrong_role".into()));
        r.insert("dispatch_id".into(), Value::String(dispatch_id.to_string()));
        r.insert("role".into(), Value::String(role.to_string()));
        r.insert("fix".into(), Value::String("dispatch role must be \"deploy\".".into()));
        return Err(Value::Object(r));
    }

    let feat = record.get("feature").and_then(Value::as_str).unwrap_or("");
    if feat.is_empty() {
        let mut r = Map::new();
        r.insert("ok".into(), Value::Bool(false));
        r.insert("type".into(), Value::String("refused".into()));
        r.insert("reason".into(), Value::String("deploy_authorization_wrong_feature".into()));
        r.insert("dispatch_id".into(), Value::String(dispatch_id.to_string()));
        r.insert(
            "fix".into(),
            Value::String(
                "dispatch record is missing feature name; run bee state lanes from main, then dispatch for a feature it lists.".into(),
            ),
        );
        return Err(Value::Object(r));
    }
    let lane_path = root.join(".bee").join("lanes").join(format!("{feat}.json"));
    if !lane_path.exists() {
        let mut r = Map::new();
        r.insert("ok".into(), Value::Bool(false));
        r.insert("type".into(), Value::String("refused".into()));
        r.insert("reason".into(), Value::String("deploy_authorization_wrong_feature".into()));
        r.insert("dispatch_id".into(), Value::String(dispatch_id.to_string()));
        r.insert("feature".into(), Value::String(feat.to_string()));
        r.insert(
            "fix".into(),
            Value::String(format!(
                "feature \"{feat}\" lane file not found in store; run bee state lanes from main, then dispatch for a feature it lists."
            )),
        );
        return Err(Value::Object(r));
    }

    let role_plan = crate::verbs::state_group::get_approved_role_plan(root, feat);
    let approved_packet = crate::verbs::cells::get_approved_preview_packet(root, feat);
    let (role_plan, approved_packet) = match (role_plan, approved_packet) {
        (Some(rp), Some(ap)) => (rp, ap),
        _ => {
            let mut r = Map::new();
            r.insert("ok".into(), Value::Bool(false));
            r.insert("type".into(), Value::String("refused".into()));
            r.insert("reason".into(), Value::String("deploy_authorization_wrong_plan".into()));
            r.insert("dispatch_id".into(), Value::String(dispatch_id.to_string()));
            r.insert("feature".into(), Value::String(feat.to_string()));
            r.insert("fix".into(), Value::String("no approved plan or role plan found for feature.".into()));
            return Err(Value::Object(r));
        }
    };
    let expected_plan_sha = role_plan
        .get("plan_sha256")
        .or_else(|| approved_packet.get("plan_sha256"))
        .and_then(Value::as_str)
        .unwrap_or_default();
    let rec_plan_sha = record.get("plan_sha256").and_then(Value::as_str).unwrap_or("");
    if expected_plan_sha.is_empty() || rec_plan_sha.is_empty() || rec_plan_sha != expected_plan_sha {
        let mut r = Map::new();
        r.insert("ok".into(), Value::Bool(false));
        r.insert("type".into(), Value::String("refused".into()));
        r.insert("reason".into(), Value::String("deploy_authorization_wrong_plan".into()));
        r.insert("dispatch_id".into(), Value::String(dispatch_id.to_string()));
        r.insert("expected_plan_sha".into(), Value::String(expected_plan_sha.to_string()));
        r.insert("dispatch_plan_sha".into(), Value::String(rec_plan_sha.to_string()));
        r.insert("fix".into(), Value::String("plan digest mismatch; feature plan has changed since dispatch.".into()));
        return Err(Value::Object(r));
    }

    let rec_runtime = record.get("runtime").and_then(Value::as_str).unwrap_or("");
    let expected_runtime = role_plan.get("runtime").and_then(Value::as_str).unwrap_or("");
    if rec_runtime.is_empty() || expected_runtime.is_empty() || rec_runtime != expected_runtime {
        let mut r = Map::new();
        r.insert("ok".into(), Value::Bool(false));
        r.insert("type".into(), Value::String("refused".into()));
        r.insert("reason".into(), Value::String("deploy_authorization_wrong_runtime".into()));
        r.insert("dispatch_id".into(), Value::String(dispatch_id.to_string()));
        r.insert("dispatch_runtime".into(), Value::String(rec_runtime.to_string()));
        r.insert("expected_runtime".into(), Value::String(expected_runtime.to_string()));
        r.insert("fix".into(), Value::String("dispatch runtime does not match approved role plan runtime.".into()));
        return Err(Value::Object(r));
    }

    let rec_session = record.get("issuer_session").and_then(Value::as_str).unwrap_or("");
    if rec_session.is_empty() {
        let mut r = Map::new();
        r.insert("ok".into(), Value::Bool(false));
        r.insert("type".into(), Value::String("refused".into()));
        r.insert("reason".into(), Value::String("deploy_authorization_wrong_session".into()));
        r.insert("dispatch_id".into(), Value::String(dispatch_id.to_string()));
        r.insert("fix".into(), Value::String("dispatch record is missing issuer_session; deployment dispatch must be bound to an issuer session.".into()));
        return Err(Value::Object(r));
    }

    let Some(acting_session) = session_id.filter(|sid| !sid.is_empty()) else {
        let mut r = Map::new();
        r.insert("ok".into(), Value::Bool(false));
        r.insert("type".into(), Value::String("refused".into()));
        r.insert("reason".into(), Value::String("deploy_authorization_wrong_session".into()));
        r.insert("dispatch_id".into(), Value::String(dispatch_id.to_string()));
        r.insert("issuer_session".into(), Value::String(rec_session.to_string()));
        r.insert("fix".into(), Value::String("an active issuer session is required to consume this authorization.".into()));
        return Err(Value::Object(r));
    };
    if acting_session != rec_session {
        let mut r = Map::new();
        r.insert("ok".into(), Value::Bool(false));
        r.insert("type".into(), Value::String("refused".into()));
        r.insert("reason".into(), Value::String("deploy_authorization_wrong_session".into()));
        r.insert("dispatch_id".into(), Value::String(dispatch_id.to_string()));
        r.insert("issuer_session".into(), Value::String(rec_session.to_string()));
        r.insert("requested_session".into(), Value::String(acting_session.to_string()));
        r.insert("fix".into(), Value::String("session ID does not match the issuer session recorded at dispatch.".into()));
        return Err(Value::Object(r));
    }

    match crate::verbs::state_group::read_session(root, rec_session) {
        Ok(Some(sess)) => {
            if let Some(lane) = sess.get("lane").and_then(Value::as_str)
                && !lane.is_empty() && lane != feat {
                    let mut r = Map::new();
                    r.insert("ok".into(), Value::Bool(false));
                    r.insert("type".into(), Value::String("refused".into()));
                    r.insert("reason".into(), Value::String("deploy_authorization_wrong_session".into()));
                    r.insert("dispatch_id".into(), Value::String(dispatch_id.to_string()));
                    r.insert("issuer_session".into(), Value::String(rec_session.to_string()));
                    r.insert("session_lane".into(), Value::String(lane.to_string()));
                    r.insert("feature".into(), Value::String(feat.to_string()));
                    r.insert("fix".into(), Value::String("issuer session is bound to a different feature lane.".into()));
                    return Err(Value::Object(r));
                }
        }
        Ok(None) => {
            let mut r = Map::new();
            r.insert("ok".into(), Value::Bool(false));
            r.insert("type".into(), Value::String("refused".into()));
            r.insert("reason".into(), Value::String("deploy_authorization_wrong_session".into()));
            r.insert("dispatch_id".into(), Value::String(dispatch_id.to_string()));
            r.insert("issuer_session".into(), Value::String(rec_session.to_string()));
            r.insert("fix".into(), Value::String(format!("issuer session \"{rec_session}\" does not exist in store.")));
            return Err(Value::Object(r));
        }
        Err(_) => {
            let mut r = Map::new();
            r.insert("ok".into(), Value::Bool(false));
            r.insert("type".into(), Value::String("refused".into()));
            r.insert("reason".into(), Value::String("deploy_authorization_wrong_session".into()));
            r.insert("dispatch_id".into(), Value::String(dispatch_id.to_string()));
            r.insert("issuer_session".into(), Value::String(rec_session.to_string()));
            r.insert("fix".into(), Value::String("failed to read issuer session from the workflow store.".into()));
            return Err(Value::Object(r));
        }
    }

    if let Err(e) = std::fs::create_dir_all(&auth_dir) {
        let mut r = Map::new();
        r.insert("ok".into(), Value::Bool(false));
        r.insert("type".into(), Value::String("refused".into()));
        r.insert("reason".into(), Value::String("deploy_authorization_storage_error".into()));
        r.insert("dispatch_id".into(), Value::String(dispatch_id.to_string()));
        r.insert("fix".into(), Value::String(format!("failed to create authorizations directory: {e}")));
        return Err(Value::Object(r));
    }

    let mut file = match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&marker_path)
    {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            let mut r = Map::new();
            r.insert("ok".into(), Value::Bool(false));
            r.insert("type".into(), Value::String("refused".into()));
            r.insert("reason".into(), Value::String("deploy_authorization_consumed".into()));
            r.insert("dispatch_id".into(), Value::String(dispatch_id.to_string()));
            r.insert(
                "fix".into(),
                Value::String(format!(
                    "this dispatch authorization has already been consumed; dispatch a new deployment run: bee dispatch prepare --runtime <runtime> --kind gather --feature <feature> --stage deployment --role deploy --release-version {release_version} --json"
                )),
            );
            return Err(Value::Object(r));
        }
        Err(e) => {
            let mut r = Map::new();
            r.insert("ok".into(), Value::Bool(false));
            r.insert("type".into(), Value::String("refused".into()));
            r.insert("reason".into(), Value::String("deploy_authorization_storage_error".into()));
            r.insert("dispatch_id".into(), Value::String(dispatch_id.to_string()));
            r.insert("fix".into(), Value::String(format!("failed to write authorization marker: {e}")));
            return Err(Value::Object(r));
        }
    };

    use std::io::Write;
    let marker_json = serde_json::json!({
        "dispatch_id": dispatch_id,
        "consumed_at": chrono::Utc::now().to_rfc3339(),
        "release_version": release_version,
        "main_commit": current_commit,
        "issuer_session": rec_session,
        "feature": feat,
        "runtime": rec_runtime,
        "plan_sha256": rec_plan_sha,
    });
    if let Err(e) = file
        .write_all(marker_json.to_string().as_bytes())
        .and_then(|_| file.sync_all())
    {
        let _ = std::fs::remove_file(&marker_path);
        let mut r = Map::new();
        r.insert("ok".into(), Value::Bool(false));
        r.insert("type".into(), Value::String("refused".into()));
        r.insert("reason".into(), Value::String("deploy_authorization_storage_error".into()));
        r.insert("dispatch_id".into(), Value::String(dispatch_id.to_string()));
        r.insert("fix".into(), Value::String(format!("failed to persist authorization marker: {e}")));
        return Err(Value::Object(r));
    }

    Ok(serde_json::json!({
        "ok": true,
        "authorized": true,
        "dispatch_id": dispatch_id,
        "release_version": release_version,
        "main_commit": current_commit,
        "issuer_session": rec_session,
        "feature": feat,
    }))
}

pub(crate) fn verify_dispatch(root: &Path, dispatch_id: &str, prompt_file: Option<&str>) -> (Value, u8) {
    let refuse = |reason: &str, fix: String| {
        let mut r = Map::new();
        r.insert("ok".into(), Value::Bool(false));
        r.insert("type".into(), Value::String("refused".into()));
        r.insert("reason".into(), Value::String(reason.into()));
        r.insert("fix".into(), Value::String(fix));
        (Value::Object(r), 1u8)
    };
    let log = std::fs::read_to_string(root.join(".bee").join("logs").join("dispatch.jsonl")).unwrap_or_default();
    let record = log
        .lines()
        .rev()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .find(|v| v["source"] == "prepare" && v["dispatch_id"] == dispatch_id);
    let Some(record) = record else {
        return refuse(
            "dispatch_not_found",
            format!(
                "no prepare record with dispatch id {dispatch_id} in {}/.bee/logs/dispatch.jsonl (the control root). Check the id from the prepare output, or run the command from the checkout that holds the bee store.",
                root.display()
            ),
        );
    };
    let protocol = match (
        record["protocol_sha256"].as_str(),
        crate::verbs::protocol::protocol_sha256(root),
    ) {
        (Some(then), Some(now)) if then == now => "same",
        (Some(_), Some(_)) => "changed",
        (None, Some(_)) => "appeared",
        (Some(_), None) => "removed",
        (None, None) => "absent",
    };
    let prompt = match (prompt_file, record["prompt_sha256"].as_str()) {
        (None, _) => "not_checked",
        (Some(_), None) => "unrecorded",
        (Some(path), Some(recorded)) => match std::fs::read(path) {
            Err(e) => {
                return refuse(
                    "prompt_file_unreadable",
                    format!("could not read --prompt-file {path}: {e}. Save the carried prompt field byte-exact, e.g. jq -j '.payload.prompt // .payload.stdin', then re-run."),
                )
            }
            Ok(bytes) => match String::from_utf8(bytes) {
                Ok(text) if crate::verbs::reservations::sha256_hex(&text) == recorded => "match",
                _ => "mismatch",
            },
        },
    };
    let mut out = Map::new();
    out.insert("ok".into(), Value::Bool(true));
    out.insert("dispatch_id".into(), Value::String(dispatch_id.into()));
    out.insert("protocol".into(), Value::String(protocol.into()));
    out.insert("prompt".into(), Value::String(prompt.into()));
    (Value::Object(out), 0)
}

pub(crate) fn run_dispatch_verify(flags: Flags, use_json: bool, t0: Instant) -> Option<ExitCode> {
    if !crate::verbs::reservations::keys_known(&flags, &["dispatch-id", "prompt-file"]) {
        return None;
    }
    let ctx = match ctx_serving_granted("dispatch verify", use_json, t0)? {
        Ok(c) => c,
        Err(code) => return Some(code),
    };
    let Some(dispatch_id) = flags.truthy_str("dispatch-id") else {
        return finish(&ctx, Ok(Out::Thrown("dispatch verify: --dispatch-id is required.".to_string())));
    };
    let (value, code) = verify_dispatch(&ctx.root, dispatch_id, flags.truthy_str("prompt-file"));
    let text = if use_json || value["ok"] != true {
        jsjson::stringify_pretty(&value)
    } else {
        format!(
            "dispatch {dispatch_id}\nprotocol: {}\nprompt: {}",
            value["protocol"].as_str().unwrap_or_default(),
            value["prompt"].as_str().unwrap_or_default()
        )
    };
    finish(&ctx, Ok(Out::Emit(value, text, code)))
}

pub(crate) fn run_dispatch_authorize(flags: Flags, use_json: bool, t0: Instant) -> Option<ExitCode> {
    if !crate::verbs::reservations::keys_known(
        &flags,
        &["id", "release-version", "session-id"],
    ) {
        return None;
    }
    let id = flags.truthy_str("id").unwrap_or_default();
    let release_version = flags.truthy_str("release-version").unwrap_or_default();
    let requested_session_id = flags.truthy_str("session-id");

    let cwd = std::env::current_dir().ok()?;
    let root = match resolve_store_root(&cwd) {
        Roots::Ordinary(r) => r,
        Roots::Unsupported(why) => {
            return Some(emit_unsupported_root(&cwd, "dispatch authorize", use_json, t0, &why));
        }
        Roots::None => {
            return Some(emit_no_root_error(&cwd, "dispatch authorize", use_json, t0));
        }
    };
    let ctx = match prelude("dispatch authorize", use_json, t0)? {
        Pre::Go(c) => c,
        Pre::Emitted(code) => return Some(code),
    };
    let session_id = crate::verbs::state_group::resolve_session_id(requested_session_id, &root)
        .ok()
        .flatten();

    match authorize_dispatch_permit(&root, id, release_version, session_id.as_deref()) {
        Ok(val) => {
            let text = jsjson::stringify_pretty(&val);
            finish(&ctx, Ok(Out::Emit(val, text, 0)))
        }
        Err(refusal) => {
            let text = jsjson::stringify_pretty(&refusal);
            finish(&ctx, Ok(Out::Emit(refusal, text, 1)))
        }
    }
}

// ═══ tests — the slot map's explicit arms (D2 / 06e49368) ══════════════════

#[cfg(test)]
mod slot_map_tests {
    use super::*;

    /// Every live kind names its slot EXPLICITLY — cell → generation,
    /// gather → read (gather-reads-the-read-slot D1, decision 295f3d03),
    /// reviewer → review, advisor → advisor.
    #[test]
    fn every_dispatch_kind_names_its_slot_explicitly() {
        assert_eq!(slot_for_kind("cell"), Some("generation"));
        assert_eq!(slot_for_kind("gather"), Some("read"));
        assert_eq!(slot_for_kind("reviewer"), Some("review"));
        assert_eq!(slot_for_kind("advisor"), Some("advisor"));
        // Every declared kind has an arm: no member of DISPATCH_KINDS may
        // reach the unmapped branch.
        for kind in DISPATCH_KINDS {
            assert!(slot_for_kind(kind).is_some(), "kind {kind:?} has no slot arm");
        }
    }

    /// `advisor` is the one gate onto the advisor slot. Nothing else — not a
    /// live kind, not a name that could plausibly be added later — resolves
    /// it by falling through.
    #[test]
    fn only_the_advisor_arm_resolves_the_advisor_slot() {
        for kind in ["cell", "gather", "reviewer", "extract", "judge", "", "advisorr", "ADVISOR"] {
            assert_ne!(
                slot_for_kind(kind),
                Some("advisor"),
                "kind {kind:?} resolved the advisor slot"
            );
        }
        assert_eq!(slot_for_kind("advisor"), Some("advisor"));
    }

    /// An unhandled kind resolves NOTHING: it returns None so the caller can
    /// refuse, rather than silently landing on some other consumer's model.
    #[test]
    fn an_unhandled_kind_resolves_no_slot_at_all() {
        for kind in ["extract", "judge", "scribe", "", "  ", "Cell"] {
            assert_eq!(slot_for_kind(kind), None, "kind {kind:?} resolved a slot");
        }
    }

    /// The refusal is typed and names its remedy — the shape a caller can
    /// branch on, not free prose.
    #[test]
    fn the_unmapped_kind_refusal_is_typed_and_names_its_remedy() {
        let refusal = unmapped_kind_refusal("extract");
        assert_eq!(refusal.get("ok"), Some(&Value::Bool(false)));
        assert_eq!(refusal.get("type"), Some(&Value::String("refused".into())));
        assert_eq!(
            refusal.get("reason"),
            Some(&Value::String("kind_slot_unmapped".into()))
        );
        assert_eq!(refusal.get("kind"), Some(&Value::String("extract".into())));
        let fix = refusal.get("fix").and_then(|v| v.as_str()).unwrap_or_default();
        assert!(fix.contains("extract"), "fix must name the kind: {fix}");
        assert!(fix.contains("slot_for_kind"), "fix must name the remedy: {fix}");
    }
}

// ═══ tests — the explicit --role override (T012a / 8ff6e79e) ══════════════

#[cfg(test)]
mod role_flag_tests {
    use super::*;
    use serde_json::json;

    /// A repo root with nothing but the two files prepare reads. Kept local
    /// rather than imported: the drivers test module's own `repo` fixture is
    /// private to its `#[cfg(test)] mod tests`.
    fn repo(tmp: &tempfile::TempDir, config: &str) -> PathBuf {
        let root = tmp.path().to_path_buf();
        for (rel, body) in [(".bee/onboarding.json", "{\"version\":1}"), (".bee/config.json", config)]
        {
            let path = root.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, body).unwrap();
        }
        root
    }

    const THREE_SLOTS: &str =
        r#"{"models":{"claude":{"extraction":"haiku","generation":"sonnet","review":"opus"}}}"#;

    fn envelope(root: &Path, kind: &str, role: Option<&str>) -> Value {
        let out =
            prepare_dispatch_with_role(root, "claude", kind, role, None, None, false, None, None, false, None)
                .unwrap();
        let Prepared::Value(v) = out else { panic!("expected an envelope for {kind}/{role:?}") };
        v
    }

    /// THE reachability truth (decision 8dad7c2e's stated defect, closed):
    /// bee-scout is rendered, onboarded and documented, and now the one
    /// door can return it. A read-shaped dispatch names the read-shaped role
    /// and gets the reader — no fifth dispatch kind, no remapped `gather`.
    #[test]
    fn a_read_shaped_role_returns_the_bee_scout_worker() {
        let tmp = tempfile::tempdir().unwrap();
        let root = repo(&tmp, THREE_SLOTS);
        let v = envelope(&root, "gather", Some("extraction"));
        assert_eq!(v.get("tool"), Some(&json!("Agent")));
        let p = v.get("payload").unwrap();
        assert_eq!(p.get("subagent_type"), Some(&json!("bee-scout")));
        assert_eq!(p.get("model"), Some(&json!("haiku")), "the ROLE picked the model");
        // The marker the guard will read back names the same role, so the
        // audit line and the model that actually runs cannot disagree.
        let prompt = p.get("prompt").and_then(Value::as_str).unwrap_or_default();
        assert!(prompt.starts_with("[bee-tier: extraction]"), "{prompt}");
        let e = v.get("economics").unwrap();
        assert_eq!(e.get("logical_tier"), Some(&json!("extraction")));
        assert_eq!(e.get("tier_source"), Some(&json!("flag")), "the caller chose it, and the record says so");
    }

    /// Every rendered bee agent is reachable through the one door. This is
    /// the invariant the docs half of D12 (mrs-7) rewrites against: an agent
    /// name is what prepare RETURNS, never something a caller hand-picks.
    #[test]
    fn every_rendered_agent_is_reachable_through_the_one_door() {
        let tmp = tempfile::tempdir().unwrap();
        let root = repo(
            &tmp,
            r#"{"models":{"claude":{"extraction":"haiku","generation":"sonnet","review":"opus","advisor":"fable"}}}"#,
        );
        let mut returned: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        for (kind, role) in
            [("gather", None), ("gather", Some("extraction")), ("reviewer", None), ("advisor", None)]
        {
            let v = envelope(&root, kind, role);
            let t = v.get("payload").and_then(|p| p.get("subagent_type")).cloned().unwrap();
            returned.insert(t.as_str().unwrap().to_string());
        }
        w_cell(&root, "c-1");
        std::fs::write(
            root.join(".bee").join("cells").join("c-2.json"),
            r#"{"id":"c-2","feature":"f","role":"design","status":"claimed","trace":{"worker":"w"}}"#,
        )
        .unwrap();
        for id in ["c-1", "c-2"] {
            let Prepared::Value(v) = prepare_dispatch_with_role(
                &root, "claude", "cell", None, Some(id), Some("w"), false, None, None, false, None,
            )
            .unwrap() else {
                panic!("expected an envelope")
            };
            returned.insert(
                v.get("payload")
                    .and_then(|p| p.get("subagent_type"))
                    .and_then(Value::as_str)
                    .unwrap()
                    .to_string(),
            );
        }
        for (_, agent) in crate::verbs::drivers::ROLE_AGENTS {
            assert!(
                returned.contains(agent),
                "{agent} is rendered and onboarded but the door never returns it; door returned {returned:?}"
            );
        }
    }

    fn w_cell(root: &Path, id: &str) {
        let path = root.join(".bee").join("cells").join(format!("{id}.json"));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            &path,
            format!(r#"{{"id":"{id}","feature":"f","status":"claimed","trace":{{"worker":"w"}}}}"#),
        )
        .unwrap();
    }

    /// Absent `--role`, nothing moved. Every kind resolves the slot it always
    /// resolved, and the envelope is byte-identical to the no-role spelling
    /// every existing caller uses.
    #[test]
    fn absent_role_every_dispatch_is_byte_identical() {
        let tmp = tempfile::tempdir().unwrap();
        let root = repo(&tmp, THREE_SLOTS);
        for (kind, agent, model) in [
            ("gather", "bee-forager", "sonnet"),
            ("reviewer", "bee-guard", "opus"),
        ] {
            let with_none = envelope(&root, kind, None);
            let p = with_none.get("payload").unwrap();
            assert_eq!(p.get("subagent_type"), Some(&json!(agent)), "{kind}");
            assert_eq!(p.get("model"), Some(&json!(model)), "{kind}");
            assert_eq!(
                with_none.get("economics").and_then(|e| e.get("tier_source")),
                Some(&json!("default"))
            );
            // The ten-argument spelling and the eleven-argument one are the
            // same code: an adapter, not a second implementation.
            let old = prepare_dispatch(&root, "claude", kind, None, None, false, None, None, false, None)
                .unwrap();
            let Prepared::Value(old) = old else { panic!("expected an envelope") };
            assert_eq!(
                jsjson::stringify(&strip_volatile(old)),
                jsjson::stringify(&strip_volatile(with_none)),
                "{kind}: --role absent must change nothing"
            );
        }
    }

    /// `dispatch_id`/`ts` are freshly minted per call; everything else must
    /// match byte for byte.
    fn strip_volatile(v: Value) -> Value {
        let Value::Object(mut m) = v else { return v };
        m.remove("dispatch_id");
        m.remove("ts");
        Value::Object(m)
    }

    const READ_SPLIT: &str =
        r#"{"models":{"claude":{"read":"haiku","generation":"sonnet","review":"opus"}}}"#;

    /// gather-reads-the-read-slot D1/D2/D3 (decision 295f3d03): a gather
    /// dispatched with no `--role` asks for the READ job. On a host that
    /// configures `read`, the default gather runs on the read slot's model,
    /// travels under the name that WON the walk, and still names the
    /// read-only gather agent.
    #[test]
    fn a_default_gather_resolves_the_read_slot() {
        let tmp = tempfile::tempdir().unwrap();
        let root = repo(&tmp, READ_SPLIT);
        let v = envelope(&root, "gather", None);
        let p = v.get("payload").unwrap();
        assert_eq!(p.get("model"), Some(&json!("haiku")), "the read slot picked the model");
        assert_eq!(p.get("subagent_type"), Some(&json!("bee-forager")));
        let prompt = p.get("prompt").and_then(Value::as_str).unwrap_or_default();
        assert!(prompt.starts_with("[bee-tier: read]"), "{prompt}");
        let e = v.get("economics").unwrap();
        assert_eq!(e.get("logical_tier"), Some(&json!("read")));
        assert_eq!(e.get("tier_source"), Some(&json!("default")));
    }

    /// D1: a herding-shaped `read` slot makes the DEFAULT gather a pane. The
    /// winning slot's shape is obeyed exactly — the transport was always
    /// dynamic; only which slot a gather asks for moved.
    #[test]
    fn a_herding_shaped_read_slot_makes_a_default_gather_a_pane() {
        let tmp = tempfile::tempdir().unwrap();
        let root = repo(
            &tmp,
            r#"{"models":{"claude":{"read":{"kind":"herding","agent":"x"},"generation":"sonnet","review":"opus"}}}"#,
        );
        let v = envelope(&root, "gather", None);
        assert_eq!(v.get("tool"), Some(&json!("Bash")));
        let command = v
            .get("payload")
            .and_then(|p| p.get("command"))
            .and_then(Value::as_str)
            .unwrap_or_default();
        assert!(command.contains("--agent \"x\""), "{command}");
        assert_eq!(
            v.get("economics").and_then(|e| e.get("logical_tier")),
            Some(&json!("read"))
        );
    }

    /// herding-stall-ceiling D1: with `herding.ceiling_seconds` set, the
    /// herding command carries `--ceiling <n>` — the wall-clock cap that ends
    /// a pane which is busy but useless. `--idle-timeout` cannot do this job:
    /// a worker that reads without editing keeps its own heartbeat alive.
    #[test]
    fn a_configured_ceiling_rides_the_herding_command() {
        let tmp = tempfile::tempdir().unwrap();
        let root = repo(
            &tmp,
            r#"{"herding":{"ceiling_seconds":1800},"models":{"claude":{"read":{"kind":"herding","agent":"x"},"generation":"sonnet","review":"opus"}}}"#,
        );
        let v = envelope(&root, "gather", None);
        let command = v
            .get("payload")
            .and_then(|p| p.get("command"))
            .and_then(Value::as_str)
            .unwrap_or_default();
        assert!(command.contains("--ceiling 1800"), "{command}");
        assert!(command.contains("--agent \"x\""), "{command}");
    }

    /// herding-stall-ceiling D1: absent or out-of-range leaves the command
    /// byte-identical to before the key existed — the fail-open posture every
    /// other read of this config file takes.
    #[test]
    fn an_absent_or_bogus_ceiling_leaves_the_command_alone() {
        for cfg in [
            r#"{"models":{"claude":{"read":{"kind":"herding","agent":"x"},"generation":"sonnet","review":"opus"}}}"#,
            r#"{"herding":{"ceiling_seconds":0},"models":{"claude":{"read":{"kind":"herding","agent":"x"},"generation":"sonnet","review":"opus"}}}"#,
            r#"{"herding":{"ceiling_seconds":99999},"models":{"claude":{"read":{"kind":"herding","agent":"x"},"generation":"sonnet","review":"opus"}}}"#,
            r#"{"herding":{"ceiling_seconds":"1800"},"models":{"claude":{"read":{"kind":"herding","agent":"x"},"generation":"sonnet","review":"opus"}}}"#,
        ] {
            let tmp = tempfile::tempdir().unwrap();
            let root = repo(&tmp, cfg);
            let v = envelope(&root, "gather", None);
            let command = v
                .get("payload")
                .and_then(|p| p.get("command"))
                .and_then(Value::as_str)
                .unwrap_or_default();
            assert!(!command.contains("--ceiling"), "{cfg} -> {command}");
        }
    }

    /// D1: an explicitly NULL read slot is one somebody turned off, so the
    /// walk falls through to `generation` — and D2 makes the dispatch travel
    /// under the name that won, never under the `read` the guard could not
    /// resolve back.
    #[test]
    fn an_explicitly_null_read_slot_falls_through_to_generation() {
        let tmp = tempfile::tempdir().unwrap();
        let root = repo(
            &tmp,
            r#"{"models":{"claude":{"read":null,"generation":"sonnet","review":"opus"}}}"#,
        );
        let v = envelope(&root, "gather", None);
        let p = v.get("payload").unwrap();
        assert_eq!(p.get("model"), Some(&json!("sonnet")));
        assert_eq!(p.get("subagent_type"), Some(&json!("bee-forager")), "D3: the agent is pinned by kind");
        let prompt = p.get("prompt").and_then(Value::as_str).unwrap_or_default();
        assert!(prompt.starts_with("[bee-tier: generation]"), "{prompt}");
        assert_eq!(
            v.get("economics").and_then(|e| e.get("logical_tier")),
            Some(&json!("generation"))
        );
    }

    /// D2's boundary: the winner is recorded on the default-GATHER path and
    /// nowhere else. A host that names no `review` key resolves its reviewer
    /// exactly as it always did — `normalize_models` overlays claude's own
    /// built-in `review: opus` — and still stamps `review`, the marker every
    /// `bee-guard` has travelled under since before this feature.
    #[test]
    fn a_review_less_host_keeps_its_reviewer_envelope_byte_for_byte() {
        let tmp = tempfile::tempdir().unwrap();
        let root = repo(&tmp, r#"{"models":{"claude":{"read":"haiku","generation":"sonnet"}}}"#);
        let v = envelope(&root, "reviewer", None);
        let p = v.get("payload").unwrap();
        assert_eq!(p.get("subagent_type"), Some(&json!("bee-guard")));
        assert_eq!(p.get("model"), Some(&json!("opus")), "the built-in review default");
        let prompt = p.get("prompt").and_then(Value::as_str).unwrap_or_default();
        assert!(prompt.starts_with("[bee-tier: review]"), "the winner is NOT recorded here: {prompt}");
        assert_eq!(
            v.get("economics").and_then(|e| e.get("logical_tier")),
            Some(&json!("review"))
        );
    }

    /// D8, prepare's half: the published fallback names a model bee ships a
    /// built-in default for, and `read` is not one — exactly as `advisor` is
    /// not. A read winner therefore publishes NO `fallback` field at all,
    /// leaving the payload identical to a slot that named no fallback.
    #[test]
    fn a_read_winner_publishes_no_herding_fallback() {
        let tmp = tempfile::tempdir().unwrap();
        let root = repo(
            &tmp,
            r#"{"models":{"claude":{"read":{"kind":"herding","agent":"x","fallback":"default"},"generation":"sonnet","review":"opus"}}}"#,
        );
        let v = envelope(&root, "gather", None);
        assert_eq!(v.get("tool"), Some(&json!("Bash")));
        assert_eq!(v.get("payload").and_then(|p| p.get("fallback")), None);
        assert_eq!(
            v.get("economics").and_then(|e| e.get("logical_tier")),
            Some(&json!("read"))
        );
    }

    /// D8's other half: no `read` key, so `generation` wins the gather's walk
    /// and the fallback is generation's own built-in default — the model the
    /// guard's mirror has to keep admitting.
    #[test]
    fn a_generation_winner_still_publishes_the_herding_fallback() {
        let tmp = tempfile::tempdir().unwrap();
        let root = repo(
            &tmp,
            r#"{"models":{"claude":{"generation":{"kind":"herding","fallback":"default"},"review":"opus"}}}"#,
        );
        let v = envelope(&root, "gather", None);
        assert_eq!(v.get("tool"), Some(&json!("Bash")));
        assert_eq!(
            v.get("payload").and_then(|p| p.get("fallback")),
            Some(&json!({"model": "sonnet", "fallback_when": "transport_ready is false"}))
        );
    }

    /// An explicit role beats the cell's own recorded value: the caller
    /// stating the job at the door is the most specific signal there is.
    #[test]
    fn an_explicit_role_outranks_the_cells_recorded_value() {
        let tmp = tempfile::tempdir().unwrap();
        let root = repo(&tmp, THREE_SLOTS);
        w_cell(&root, "c-1");
        let Prepared::Value(v) = prepare_dispatch_with_role(
            &root,
            "claude",
            "cell",
            Some("review"),
            Some("c-1"),
            Some("w"),
            false,
            None,
            None,
            false,
            None,
        )
        .unwrap() else {
            panic!("expected an envelope")
        };
        let e = v.get("economics").unwrap();
        assert_eq!(e.get("logical_tier"), Some(&json!("review")));
        assert_eq!(e.get("tier_source"), Some(&json!("flag")));
        assert_eq!(v.get("payload").and_then(|p| p.get("model")), Some(&json!("opus")));
        // …and the execution agent is unchanged: `--role` selects the model,
        // never what the worker is allowed to do.
        assert_eq!(
            v.get("payload").and_then(|p| p.get("subagent_type")),
            Some(&json!("bee-worker"))
        );
    }

    /// A typo is refused, never resolved onto some other role's model — the
    /// same answer the model-guard gives a marker naming an unconfigured
    /// role, because both doors ask one `known_roles`.
    #[test]
    fn a_role_nothing_configures_is_refused_with_the_configured_list() {
        let tmp = tempfile::tempdir().unwrap();
        let root = repo(&tmp, THREE_SLOTS);
        let v = envelope(&root, "gather", Some("extractoin"));
        assert_eq!(v.get("ok"), Some(&json!(false)));
        assert_eq!(v.get("type"), Some(&json!("refused")));
        assert_eq!(v.get("reason"), Some(&json!("role_not_configured")));
        assert_eq!(v.get("role"), Some(&json!("extractoin")));
        let fix = v.get("fix").and_then(Value::as_str).unwrap_or_default();
        assert!(fix.contains("extractoin"), "the FIX names the typo: {fix}");
        for configured in ["extraction", "generation", "review"] {
            assert!(fix.contains(configured), "the FIX lists {configured}: {fix}");
        }
        assert!(fix.contains("team.claude"), "the FIX names where to add it: {fix}");
        // A role the operator invented and CONFIGURED is legal — the open set
        // is open (D2), so this is not a four-word allowlist wearing a new
        // name.
        let tmp2 = tempfile::tempdir().unwrap();
        let open = repo(
            &tmp2,
            r#"{"models":{"claude":{"extraction":"haiku","generation":"sonnet","review":"opus","docs":"haiku"}}}"#,
        );
        let v = envelope(&open, "gather", Some("docs"));
        assert_eq!(v.get("ok"), None, "a configured role is not refused: {v}");
        assert_eq!(
            v.get("economics").and_then(|e| e.get("logical_tier")),
            Some(&json!("docs"))
        );
        // No rendered agent for `docs`, so the payload carries the runtime's
        // own generic rather than an invented name.
        assert_eq!(
            v.get("payload").and_then(|p| p.get("subagent_type")),
            Some(&json!("general-purpose"))
        );
    }

    /// `--role advisor` reaches the advisor's own resolver (never budget,
    /// never a tier fallback), and `--kind advisor --role <other>` no longer
    /// silently reads the advisor slot instead of the role that was asked
    /// for.
    #[test]
    fn the_advisor_slot_follows_the_role_not_the_kind() {
        let tmp = tempfile::tempdir().unwrap();
        let root = repo(
            &tmp,
            r#"{"models":{"claude":{"extraction":"haiku","generation":"sonnet","review":"opus","advisor":"opus"}}}"#,
        );
        let v = envelope(&root, "gather", Some("advisor"));
        assert_eq!(v.get("economics").and_then(|e| e.get("logical_tier")), Some(&json!("advisor")));
        assert_eq!(v.get("payload").and_then(|p| p.get("model")), Some(&json!("opus")));
        let v = envelope(&root, "advisor", Some("extraction"));
        assert_eq!(
            v.get("economics").and_then(|e| e.get("logical_tier")),
            Some(&json!("extraction")),
            "the role the caller named, not the kind's slot"
        );
        assert_eq!(v.get("payload").and_then(|p| p.get("model")), Some(&json!("haiku")));
    }

    /// A null-valued `advisor` is the OFF spelling bee itself teaches
    /// (`.bee/config-sample.json`: "Set null to skip the advisor line"), and
    /// EVERY door has to read it as off — not only the two that happen to
    /// resolve through the advisor's own floor-less walk.
    ///
    /// `c2ef2f9f` closed the case where the key is ABSENT. A present-but-null
    /// key is still a key, so `known_roles` kept handing the name out as
    /// legal: `[bee-tier: advisor]` classified as a configured role, skipped
    /// the unconfigured-role refusal, resolved `Resolved::Budget` and let the
    /// subagent inherit the session model, while `--role advisor` and `--kind
    /// advisor` on the SAME host refused. One question, two doors, two
    /// answers — through the reachable configuration bee ships.
    /// role-edge-hardening D1: a mis-cased "Advisor" config key answers the
    /// SAME at both doors, in both directions. Before the case-fold,
    /// `role_is_declarable` matched the advisor arm exactly and fell through
    /// to `contains_key`, so "Advisor": null entered `known_roles`, resolved
    /// as Budget at the marker door, and refused at `--kind advisor` — one
    /// question, two answers, reopened by a typo.
    #[test]
    fn a_mis_cased_advisor_key_answers_the_same_at_both_doors() {
        // Direction one: "Advisor": null — OFF at both doors.
        let tmp = tempfile::tempdir().unwrap();
        let root = repo(
            &tmp,
            r#"{"models":{"claude":{"extraction":"haiku","generation":"sonnet","Advisor":null}}}"#,
        );
        let models = read_models(&root).unwrap();
        assert!(
            !known_roles(&models, "claude").iter().any(|k| k.eq_ignore_ascii_case("advisor")),
            "a null advisor is off whatever the key's case"
        );
        let v = envelope(&root, "gather", Some("Advisor"));
        assert_eq!(v.get("reason"), Some(&json!("role_not_configured")));
        let v = envelope(&root, "advisor", None);
        assert_eq!(v.get("reason"), Some(&json!("advisor_not_configured")));

        // Direction two: "Advisor": "fable" — ON at both doors.
        let tmp2 = tempfile::tempdir().unwrap();
        let on = repo(
            &tmp2,
            r#"{"models":{"claude":{"extraction":"haiku","generation":"sonnet","Advisor":"fable"}}}"#,
        );
        let v = envelope(&on, "advisor", None);
        assert_eq!(v.get("reason"), None, "--kind advisor must resolve the mis-cased key: {v}");
        let models = read_models(&on).unwrap();
        assert!(
            known_roles(&models, "claude").iter().any(|k| k.eq_ignore_ascii_case("advisor")),
            "and the marker door sees the same configured advisor"
        );
    }

    #[test]
    fn a_null_advisor_is_off_at_every_door_not_only_at_the_ones_that_resolve() {
        let tmp = tempfile::tempdir().unwrap();
        let root = repo(
            &tmp,
            r#"{"models":{"claude":{"extraction":"haiku","generation":"sonnet","review":"opus","advisor":null}}}"#,
        );
        // The derivation both doors share no longer calls it a role at all,
        // which is what the model guard reads when it classifies the marker.
        let models = read_models(&root).unwrap();
        assert!(
            !known_roles(&models, "claude").contains("advisor"),
            "a null advisor is a slot switched OFF, not a declarable role"
        );
        assert!(known_role_named(&models, "claude", "advisor").is_none());
        assert!(!role_list(&models, "claude").contains("advisor"), "nor is it offered as a FIX");
        // …so the flag door refuses…
        let v = envelope(&root, "gather", Some("advisor"));
        assert_eq!(v.get("reason"), Some(&json!("role_not_configured")));
        // …and case-insensitivity does not smuggle the off slot back in.
        let v = envelope(&root, "gather", Some("ADVISOR"));
        assert_eq!(v.get("reason"), Some(&json!("role_not_configured")));
        // …exactly as `--kind advisor` already did, through `resolve_advisor`.
        let v = envelope(&root, "advisor", None);
        assert_eq!(v.get("reason"), Some(&json!("advisor_not_configured")));

        // Every OTHER role keeps its documented prompt-budget floor, null
        // value and all: a blanket non-null rule here would refuse every
        // codex dispatch bee makes, since `default_models` seeds every codex
        // slot null.
        let tmp2 = tempfile::tempdir().unwrap();
        let off = repo(&tmp2, r#"{"models":{"claude":{"generation":null},"codex":{}}}"#);
        let models = read_models(&off).unwrap();
        for name in ["generation", "extraction", "review"] {
            assert!(known_roles(&models, "codex").contains(name), "codex {name}");
        }
        assert!(known_roles(&models, "claude").contains("generation"));
        let v = envelope(&off, "gather", Some("generation"));
        assert_eq!(v.get("ok"), None, "a null ordinary slot is prompt-budget, not a refusal: {v}");

        // A CONFIGURED advisor is untouched by all of it.
        let tmp3 = tempfile::tempdir().unwrap();
        let on = repo(&tmp3, r#"{"models":{"claude":{"generation":"sonnet","advisor":"fable"}}}"#);
        assert_eq!(
            envelope(&on, "advisor", None).get("payload").and_then(|p| p.get("model")),
            Some(&json!("fable"))
        );
    }

    /// One typo, one answer. The guard's marker door has always matched a
    /// role name case-insensitively (`[BEE-TIER: Generation]` declares the
    /// `generation` role); this door asked a case-SENSITIVE `contains`, so
    /// `--role Generation` was refused here while the marker was admitted and
    /// resolved there — the two doors sharing a derivation but not a
    /// predicate. Nothing exercised a mixed-case `--role` before.
    #[test]
    fn a_mixed_case_role_is_admitted_and_normalized_to_the_configs_spelling() {
        let tmp = tempfile::tempdir().unwrap();
        let root = repo(&tmp, THREE_SLOTS);
        let v = envelope(&root, "gather", Some("Generation"));
        assert_eq!(v.get("ok"), None, "the guard admits this spelling, so this door does: {v}");
        // The CONFIG's spelling is what travels, never the caller's: the
        // marker the guard reads back, the audit line and the model that
        // actually runs all name one key the resolver can look up.
        assert_eq!(
            v.get("economics").and_then(|e| e.get("logical_tier")),
            Some(&json!("generation"))
        );
        assert_eq!(v.get("payload").and_then(|p| p.get("model")), Some(&json!("sonnet")));
        let prompt =
            v.get("payload").and_then(|p| p.get("prompt")).and_then(Value::as_str).unwrap_or_default();
        assert!(prompt.starts_with("[bee-tier: generation]"), "{prompt}");
        // A name nothing configures is still refused in the spelling the
        // caller typed, so the FIX names what they wrote.
        let v = envelope(&root, "gather", Some("Generatoin"));
        assert_eq!(v.get("reason"), Some(&json!("role_not_configured")));
        assert_eq!(v.get("role"), Some(&json!("Generatoin")));
    }

    // ═══ lane-model-diversity — the SEAT roles (D1/D2/D4) ══════════════════

    /// A host that configures the advisor and nothing seat-shaped: every one
    /// of the eight seats is unconfigured here, which is the state every
    /// existing host is in the moment this ships.
    const ADVISOR_ONLY: &str =
        r#"{"models":{"claude":{"generation":"sonnet","advisor":"opus"}}}"#;

    /// D1 — the eight seats, as the two procedures name them. This asserts the
    /// CONTENT of the list, not just that a list exists: the constant is what
    /// `gates-and-delegation.md` cites, so a name silently dropped from it
    /// would make the doc wrong with nothing red to say so.
    #[test]
    fn the_seat_roles_are_the_three_lanes_and_the_five_hats() {
        assert_eq!(
            SEAT_ROLES.to_vec(),
            vec![
                "lane-1",
                "lane-2",
                "lane-3",
                "hat-facts-gaps",
                "hat-risks",
                "hat-value",
                "hat-alternatives",
                "hat-user-impact",
            ]
        );
        // Membership folds case, like every other role door.
        assert_eq!(seat_role_named("lane-2"), Some("lane-2"));
        assert_eq!(seat_role_named("Lane-2"), Some("lane-2"));
        assert_eq!(seat_role_named("HAT-RISKS"), Some("hat-risks"));
        // …and it is CLOSED: a near-miss is not a seat, which is what keeps
        // D2's fall-through from swallowing typos.
        for stranger in ["hat-risk", "lane-4", "lane", "hat-", "advisor", "generation", ""] {
            assert_eq!(seat_role_named(stranger), None, "{stranger} must not be a seat");
        }
        // Every hat is prefixed, no lane is — the predicate doctor's advisory
        // reads.
        for seat in SEAT_ROLES {
            assert_eq!(
                seat.starts_with(HAT_ROLE_PREFIX),
                seat.starts_with("hat"),
                "{seat} disagrees with the hat prefix"
            );
        }
    }

    /// D2 — the fall-through, in the two spellings of "this seat carries
    /// nothing": the key is ABSENT, and the key is present but `null`.
    ///
    /// The null case is the one that had a hole. `resolve_role_named`'s last
    /// entry always resolves, so a walk over `["lane-3"]` would have answered
    /// `Resolved::Budget` — no model parameter, the subagent inherits the
    /// SESSION model — for the exact spelling `.bee/config-sample.json`
    /// teaches for "off". Both spellings must reach the advisor's model.
    #[test]
    fn an_unconfigured_seat_resolves_the_advisor_at_the_advisor_door() {
        for (label, config) in [
            ("absent", ADVISOR_ONLY),
            (
                "null",
                r#"{"models":{"claude":{"generation":"sonnet","advisor":"opus","lane-3":null}}}"#,
            ),
            (
                "shapeless",
                r#"{"models":{"claude":{"generation":"sonnet","advisor":"opus","lane-3":{"nonsense":1}}}}"#,
            ),
        ] {
            let tmp = tempfile::tempdir().unwrap();
            let root = repo(&tmp, config);
            let v = envelope(&root, "advisor", Some("lane-3"));
            assert_eq!(v.get("ok"), None, "{label}: a seat must not be refused: {v}");
            assert_eq!(
                v.get("payload").and_then(|p| p.get("model")),
                Some(&json!("opus")),
                "{label}: the advisor's model, never the session model"
            );
            // D4 — the marker names the RESOLVED role, so the guard reading it
            // back sees a name this host configures.
            let prompt = v
                .get("payload")
                .and_then(|p| p.get("prompt"))
                .and_then(Value::as_str)
                .unwrap_or_default();
            assert!(prompt.starts_with("[bee-tier: advisor]"), "{label}: {prompt}");
            let e = v.get("economics").unwrap();
            assert_eq!(e.get("logical_tier"), Some(&json!("advisor")), "{label}");
            // …and the seat that was ASKED for is on the record, or three
            // fallen-through lanes read as three plain advisor consults.
            assert_eq!(e.get("requested_role"), Some(&json!("lane-3")), "{label}");
        }
    }

    /// A CONFIGURED seat is the whole point: it resolves its OWN model and
    /// travels under its OWN name, so two lanes can run two models.
    #[test]
    fn a_configured_seat_resolves_its_own_model_and_names_itself() {
        let tmp = tempfile::tempdir().unwrap();
        let root = repo(
            &tmp,
            r#"{"models":{"claude":{"generation":"sonnet","advisor":"opus","lane-2":"fable","hat-risks":{"model":"haiku","description":"what could go wrong"}}}}"#,
        );
        let v = envelope(&root, "advisor", Some("lane-2"));
        assert_eq!(v.get("payload").and_then(|p| p.get("model")), Some(&json!("fable")));
        let e = v.get("economics").unwrap();
        assert_eq!(e.get("logical_tier"), Some(&json!("lane-2")));
        assert_eq!(e.get("requested_role"), None, "nothing fell through, so nothing to record");
        let prompt = v
            .get("payload")
            .and_then(|p| p.get("prompt"))
            .and_then(Value::as_str)
            .unwrap_or_default();
        assert!(prompt.starts_with("[bee-tier: lane-2]"), "{prompt}");
        // An object-shaped hat carrying D3's description resolves exactly like
        // any other object slot: the description is display-only and the
        // resolver never sees it.
        let v = envelope(&root, "advisor", Some("hat-risks"));
        assert_eq!(v.get("payload").and_then(|p| p.get("model")), Some(&json!("haiku")));
        assert_eq!(
            v.get("economics").and_then(|e| e.get("logical_tier")),
            Some(&json!("hat-risks"))
        );
        // A string-shaped hat carries no description and STILL resolves —
        // doctor's advisory flags it, the door does not.
        let tmp2 = tempfile::tempdir().unwrap();
        let bare = repo(
            &tmp2,
            r#"{"models":{"claude":{"generation":"sonnet","advisor":"opus","hat-risks":"fable"}}}"#,
        );
        let v = envelope(&bare, "advisor", Some("hat-risks"));
        assert_eq!(v.get("payload").and_then(|p| p.get("model")), Some(&json!("fable")));
        assert_eq!(
            v.get("economics").and_then(|e| e.get("requested_role")),
            None,
            "a described-or-not configured seat is configured"
        );
    }

    /// P2-2 — case folding, in both directions. `--role Lane-2` must resolve a
    /// configured `lane-2` (the config's spelling travels), and fall through
    /// when the seat is unconfigured. An exact-match seat test would have made
    /// the mixed-case spelling a stranger and refused it, which is the
    /// one-question-two-answers defect this codebase already closed twice.
    #[test]
    fn a_mixed_case_seat_resolves_and_falls_through_like_its_lowercase_spelling() {
        let tmp = tempfile::tempdir().unwrap();
        let on = repo(
            &tmp,
            r#"{"models":{"claude":{"generation":"sonnet","advisor":"opus","lane-2":"fable"}}}"#,
        );
        let v = envelope(&on, "advisor", Some("Lane-2"));
        assert_eq!(v.get("payload").and_then(|p| p.get("model")), Some(&json!("fable")));
        assert_eq!(
            v.get("economics").and_then(|e| e.get("logical_tier")),
            Some(&json!("lane-2")),
            "the CONFIG's spelling travels, never the caller's"
        );

        let tmp2 = tempfile::tempdir().unwrap();
        let off = repo(&tmp2, ADVISOR_ONLY);
        let v = envelope(&off, "advisor", Some("Lane-2"));
        assert_eq!(v.get("payload").and_then(|p| p.get("model")), Some(&json!("opus")));
        assert_eq!(
            v.get("economics").and_then(|e| e.get("requested_role")),
            Some(&json!("lane-2")),
            "the record names the seat in the constant's own spelling"
        );
    }

    /// The fall-through is bounded on BOTH axes it claims to be bounded on.
    ///
    /// By KIND: every non-advisor kind keeps T012a's refusal, so an
    /// unconfigured seat cannot borrow the advisor's model through a `gather`
    /// or a `reviewer` dispatch.
    ///
    /// By NAME: a typo'd seat is refused on the advisor kind too. Falling
    /// through for any unconfigured name would let `hat-risk` run silently on
    /// the advisor model, which is the outcome the refusal exists to prevent.
    #[test]
    fn the_seat_fall_through_is_bounded_by_kind_and_by_name() {
        let tmp = tempfile::tempdir().unwrap();
        let root = repo(&tmp, ADVISOR_ONLY);
        for kind in ["gather", "reviewer"] {
            for seat in SEAT_ROLES {
                let v = envelope(&root, kind, Some(seat));
                assert_eq!(
                    v.get("reason"),
                    Some(&json!("role_not_configured")),
                    "{kind}/{seat}: T012a is unchanged off the advisor door"
                );
                assert_eq!(v.get("role"), Some(&json!(seat)), "{kind}/{seat}");
            }
        }
        for typo in ["hat-risk", "lane-4", "lanes-1", "hat-value-add"] {
            let v = envelope(&root, "advisor", Some(typo));
            assert_eq!(
                v.get("reason"),
                Some(&json!("role_not_configured")),
                "{typo} is not a seat, so it is refused rather than resolved"
            );
        }
    }

    /// P3-2 — when the advisor is ALSO off, the seat's fall-through lands on
    /// the advisor's own refusal and says so by its own name. Reporting
    /// `role_not_configured` here would send the operator to configure the
    /// seat when what the host actually lacks is the advisor.
    #[test]
    fn a_seat_falling_through_to_a_missing_advisor_refuses_as_the_advisor() {
        for config in [
            r#"{"models":{"claude":{"generation":"sonnet"}}}"#,
            r#"{"models":{"claude":{"generation":"sonnet","advisor":null}}}"#,
        ] {
            let tmp = tempfile::tempdir().unwrap();
            let root = repo(&tmp, config);
            let v = envelope(&root, "advisor", Some("lane-1"));
            assert_eq!(v.get("ok"), Some(&json!(false)), "{config}");
            assert_eq!(
                v.get("reason"),
                Some(&json!("advisor_not_configured")),
                "{config}: the missing thing is the advisor, and the refusal names it"
            );
            let fix = v.get("fix").and_then(Value::as_str).unwrap_or_default();
            assert!(fix.contains("team.claude.advisor"), "{fix}");
        }
    }

    /// Nothing moved for anyone who never names a seat. A `--kind advisor`
    /// dispatch with no `--role`, and every other kind's default path, are
    /// byte-identical to the pre-seat spelling.
    #[test]
    fn a_dispatch_that_names_no_seat_is_byte_identical() {
        let tmp = tempfile::tempdir().unwrap();
        let root = repo(&tmp, ADVISOR_ONLY);
        for kind in DISPATCH_KINDS {
            if kind == "cell" {
                continue; // a cell dispatch needs a claimed cell; covered above
            }
            let v = envelope(&root, kind, None);
            let e = v.get("economics").unwrap();
            assert_eq!(e.get("requested_role"), None, "{kind}: no seat, no key");
        }
        let v = envelope(&root, "advisor", None);
        assert_eq!(v.get("payload").and_then(|p| p.get("model")), Some(&json!("opus")));
        assert_eq!(
            v.get("economics").and_then(|e| e.get("tier_source")),
            Some(&json!("default"))
        );
    }

    const HERDING_READ: &str = r#"{"read":{"kind":"herding","agent":"x"},"generation":"sonnet","review":"opus"}"#;

    fn herding_cfg(herding: &str) -> String {
        format!(r#"{{{herding}"models":{{"claude":{HERDING_READ}}}}}"#)
    }

    fn tree(root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        let mut out = Vec::new();
        let mut stack = vec![root.to_path_buf()];
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    stack.push(path);
                } else {
                    out.push((path.clone(), std::fs::read(&path).unwrap()));
                }
            }
        }
        out.sort();
        out
    }

    #[test]
    fn a_herding_role_at_the_depth_limit_is_refused_at_the_door() {
        let tmp = tempfile::tempdir().unwrap();
        let root = repo(&tmp, &herding_cfg(r#""herding":{"limits":{"depth":0}},"#));
        let v = envelope(&root, "gather", None);
        assert_eq!(v["ok"], json!(false), "{v}");
        assert_eq!(v["type"], json!("refused"));
        assert_eq!(v["reason"], json!("limits.depth"));
        assert_eq!(v["retryable"], json!(false));
        assert_eq!(v["limit"], json!(0));
    }

    #[test]
    fn limits_never_touch_a_role_that_is_not_herding() {
        let tmp = tempfile::tempdir().unwrap();
        let root = repo(
            &tmp,
            r#"{"herding":{"limits":{"depth":0,"concurrency":0}},"models":{"claude":{"extraction":"haiku","generation":"sonnet","review":"opus"}}}"#,
        );
        let v = envelope(&root, "gather", None);
        assert_eq!(v.get("tool"), Some(&json!("Agent")), "{v}");
    }

    #[test]
    fn a_config_without_limits_gives_a_byte_identical_herding_payload() {
        let bare = tempfile::tempdir().unwrap();
        let bare_root = repo(&bare, &herding_cfg(""));
        let empty = tempfile::tempdir().unwrap();
        let empty_root = repo(&empty, &herding_cfg(r#""herding":{"limits":{}},"#));
        let a = envelope(&bare_root, "gather", None);
        let b = envelope(&empty_root, "gather", None);
        assert_eq!(a["tool"], json!("Bash"));
        assert_eq!(a["payload"], b["payload"]);
        assert_eq!(a["economics"], b["economics"]);
    }

    #[test]
    fn explain_names_each_check_and_writes_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let root = repo(&tmp, &herding_cfg(r#""herding":{"limits":{"depth":0}},"#));
        let before = tree(&root);
        let prepared =
            prepare_dispatch_with_role(&root, "claude", "gather", None, None, None, true, None, None, false, None)
                .unwrap();
        let checks = explain_checks(&root, "gather", None, None, false, false, &prepared);
        assert_eq!(before, tree(&root), "explain wrote to the store");
        let names: Vec<_> = checks.iter().map(|c| (c["check"].clone(), c["result"].clone())).collect();
        assert_eq!(
            names,
            vec![
                (json!("role"), json!("pass")),
                (json!("claim"), json!("pass")),
                (json!("limits"), json!("refuse")),
                (json!("effort"), json!("skip")),
            ]
        );
        assert!(checks[2]["detail"].as_str().unwrap().starts_with("limits.depth: "), "{checks:?}");
        let text = explain_text(&checks);
        assert_eq!(text.lines().count(), 4, "{text}");
        assert!(text.lines().nth(2).unwrap().starts_with("limits: refuse — limits.depth: "), "{text}");
    }

    const EXPLAIN_CHILD: &str = "verbs::drivers::prepare::role_flag_tests::explain_through_the_cli_child";

    #[test]
    #[ignore = "spawned by explain_through_the_cli_takes_no_claim_and_writes_nothing"]
    fn explain_through_the_cli_child() {
        let (flags, use_json) = crate::verbs::reservations::parse_flags(&[
            "--runtime", "claude", "--kind", "cell", "--cell", "c-1", "--worker", "w-1", "--claim", "--explain", "--json",
        ])
        .expect("well-formed fixture argv");
        assert_eq!(run_dispatch_prepare(flags, use_json, Instant::now()), Some(ExitCode::SUCCESS));
    }

    #[test]
    fn explain_through_the_cli_takes_no_claim_and_writes_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let root = repo(
            &tmp,
            r#"{"herding":{"limits":{"depth":0}},"models":{"claude":{"generation":{"kind":"herding","agent":"x"},"review":"opus"}}}"#,
        );
        let cell = root.join(".bee/cells/c-1.json");
        std::fs::create_dir_all(cell.parent().unwrap()).unwrap();
        std::fs::write(
            &cell,
            r#"{"id":"c-1","title":"t","status":"open","lane":"tiny","feature":"f","deps":[],"tier":"generation","files":["a.rs"]}"#,
        )
        .unwrap();
        std::fs::create_dir_all(root.join(".bee/lanes")).unwrap();
        std::fs::write(
            root.join(".bee/lanes/f.json"),
            r#"{"feature":"f","approved_gates":{"execution":true},"route":true}"#,
        )
        .unwrap();
        let before = tree(&root);
        let exe = std::env::current_exe().expect("test binary path");
        let out = std::process::Command::new(&exe)
            .args(["--exact", EXPLAIN_CHILD, "--ignored", "--test-threads", "1", "--nocapture"])
            .env_remove("PI_SESSION_ID")
            .env_remove("BEE_HERDING_DEPTH")
            .current_dir(&root)
            .output()
            .expect("spawn the test binary");
        let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
        assert!(out.status.success(), "child failed:\n{stdout}\n{}", String::from_utf8_lossy(&out.stderr));
        let start = stdout.find('{').unwrap_or_else(|| panic!("no JSON in child stdout:\n{stdout}"));
        let end = stdout.rfind('}').map(|i| i + 1).unwrap();
        let v: Value = serde_json::from_str(&stdout[start..end]).unwrap();
        let results: Vec<_> = v["explain"].as_array().unwrap().iter().map(|c| c["result"].clone()).collect();
        assert_eq!(results, vec![json!("pass"), json!("pass"), json!("refuse"), json!("skip")], "{v}");
        assert_eq!(before, tree(&root), "explain claimed, reserved or recorded something");
    }
}

// ═══ tests — reviewer default expertise (.bee/expertise/review.md) ═════════

#[cfg(test)]
mod reviewer_expertise_tests {
    use super::*;
    use serde_json::json;

    fn repo(tmp: &tempfile::TempDir, config: &str) -> PathBuf {
        repo_at(tmp.path(), config)
    }

    fn repo_at(dir: &Path, config: &str) -> PathBuf {
        let root = dir.to_path_buf();
        for (rel, body) in [(".bee/onboarding.json", "{\"version\":1}"), (".bee/config.json", config)]
        {
            let path = root.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, body).unwrap();
        }
        root
    }

    const REVIEW_HOST: &str =
        r#"{"models":{"claude":{"review":"opus","generation":"sonnet"}}}"#;

    #[test]
    fn reviewer_dispatch_defaults_expertise_to_review_md_when_present() {
        let tmp = tempfile::tempdir().unwrap();
        let root = repo(&tmp, REVIEW_HOST);

        // Repo without .bee/expertise/review.md carries none
        let out_without = prepare_dispatch_with_role(
            &root, "claude", "reviewer", None, None, None, false, None, None, false, None,
        )
        .unwrap();
        let Prepared::Value(v_without) = out_without else { panic!("expected envelope") };
        let prompt_without = v_without
            .get("payload")
            .unwrap()
            .get("prompt")
            .unwrap()
            .as_str()
            .unwrap();
        assert!(
            !prompt_without.contains(".bee/expertise/review.md"),
            "without review.md, no expertise entry should be present: {prompt_without}"
        );
        assert!(
            !prompt_without.contains("Expertise — dispatcher-picked; read/load before you start:"),
            "without review.md, no expertise section should be present: {prompt_without}"
        );

        // Repo with .bee/expertise/review.md carries the default entry
        let review_md_path = root.join(".bee/expertise/review.md");
        std::fs::create_dir_all(review_md_path.parent().unwrap()).unwrap();
        std::fs::write(&review_md_path, "# How to Review\n").unwrap();

        let out_with = prepare_dispatch_with_role(
            &root, "claude", "reviewer", None, None, None, false, None, None, false, None,
        )
        .unwrap();
        let Prepared::Value(v_with) = out_with else { panic!("expected envelope") };
        let prompt_with = v_with
            .get("payload")
            .unwrap()
            .get("prompt")
            .unwrap()
            .as_str()
            .unwrap();
        assert!(
            prompt_with.contains("- .bee/expertise/review.md — finding quality and severity calibration. Read it to Where to look."),
            "with review.md present, prompt must carry the default expertise entry: {prompt_with}"
        );
        assert!(
            prompt_with.contains("Expertise — dispatcher-picked; read/load before you start:"),
            "with review.md present, prompt must carry expertise header: {prompt_with}"
        );

        // An explicit --expertise wins unchanged
        let explicit = "- other.md — some purpose. Read it to some section.";
        let out_explicit = prepare_dispatch_with_role(
            &root, "claude", "reviewer", None, None, None, false, None, None, false, Some(explicit),
        )
        .unwrap();
        let Prepared::Value(v_explicit) = out_explicit else { panic!("expected envelope") };
        let prompt_explicit = v_explicit
            .get("payload")
            .unwrap()
            .get("prompt")
            .unwrap()
            .as_str()
            .unwrap();
        assert!(prompt_explicit.contains("- other.md — some purpose. Read it to some section."));
        assert!(!prompt_explicit.contains(".bee/expertise/review.md"));
    }

    fn reviewer_prompt(root: &Path) -> String {
        let out = prepare_dispatch_with_role(
            root, "claude", "reviewer", None, None, None, false, None, None, false, None,
        )
        .unwrap();
        let Prepared::Value(v) = out else { panic!("expected envelope") };
        v.get("payload").unwrap().get("prompt").unwrap().as_str().unwrap().to_string()
    }

    #[test]
    fn reviewer_brief_carries_the_head_sha_of_the_checkout() {
        let tmp = tempfile::tempdir().unwrap();
        let root = repo(&tmp, REVIEW_HOST);
        for args in [
            vec!["init", "-q"],
            vec!["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "--allow-empty", "-m", "base"],
        ] {
            let status = std::process::Command::new("git").args(&args).current_dir(&root).status().unwrap();
            assert!(status.success());
        }
        let head = review_head_at(&root);
        assert_eq!(head.len(), 40, "expected a full sha, got {head}");
        let prompt = reviewer_prompt(&root);
        assert!(
            prompt.contains(&format!("Frozen review head: {head}\n")),
            "reviewer brief must print the head sha: {prompt}"
        );
    }

    #[test]
    fn reviewer_prompt_carries_the_detached_head_sha_not_the_branch_tip() {
        let tmp = tempfile::tempdir().unwrap();
        let root = repo(&tmp, REVIEW_HOST);
        let git = |args: &[&str]| {
            let out = std::process::Command::new("git").args(args).current_dir(&root).output().unwrap();
            assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        };
        git(&["init", "-q"]);
        let commit = ["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "--allow-empty", "-m"];
        git(&[&commit[..], &["first"]].concat());
        let first = git(&["rev-parse", "HEAD"]);
        git(&[&commit[..], &["second"]].concat());
        let tip = git(&["rev-parse", "HEAD"]);
        git(&["checkout", "-q", "--detach", &first]);
        assert_ne!(first, tip);
        let prompt = reviewer_prompt(&root);
        assert!(prompt.contains(&format!("Frozen review head: {first}\n")), "{prompt}");
        assert!(!prompt.contains(&tip), "{prompt}");
    }

    #[test]
    fn reviewer_prompt_carries_the_granted_worktree_head_not_the_control_checkout_head() {
        let tmp = tempfile::tempdir().unwrap();
        let main = repo_at(&tmp.path().join("main"), REVIEW_HOST);
        std::fs::write(main.join(".bee/state.json"), "{\"feature\":\"demo\"}\n").unwrap();
        let git = |dir: &Path, args: &[&str]| {
            let out = std::process::Command::new("git").args(args).current_dir(dir).output().unwrap();
            assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        };
        let commit = ["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "--allow-empty", "-m"];
        git(&main, &["init", "-q", "-b", "main"]);
        git(&main, &[&commit[..], &["base"]].concat());
        let granted = tmp.path().join("wt-granted");
        git(&main, &["worktree", "add", "-q", granted.to_str().unwrap(), "-b", "wt/g"]);
        git(&granted, &[&commit[..], &["worktree work"]].concat());
        let main_head = git(&main, &["rev-parse", "HEAD"]);
        let granted_head = git(&granted, &["rev-parse", "HEAD"]);
        assert_ne!(main_head, granted_head);
        std::fs::create_dir_all(main.join(".bee/runtime")).unwrap();
        std::fs::write(main.join(".bee/runtime/worktree-grants.json"), "{\"wt-granted\": true}\n").unwrap();
        std::fs::create_dir_all(granted.join(".bee/runtime")).unwrap();
        std::fs::write(granted.join(".bee/runtime/worktree-identity.json"), "{\"feature\":\"demo\"}\n").unwrap();
        let prompt = reviewer_prompt(&main);
        assert!(prompt.contains(&format!("Frozen review head: {granted_head}\n")), "{prompt}");
        assert!(!prompt.contains(&main_head), "{prompt}");
    }

    #[test]
    fn reviewer_prompt_reads_unknown_in_a_repository_with_no_commit() {
        let tmp = tempfile::tempdir().unwrap();
        let root = repo(&tmp, REVIEW_HOST);
        let status = std::process::Command::new("git").args(["init", "-q"]).current_dir(&root).status().unwrap();
        assert!(status.success());
        let prompt = reviewer_prompt(&root);
        assert!(prompt.contains("Frozen review head: unknown\n"), "{prompt}");
    }

    #[test]
    fn reviewer_brief_says_the_head_is_unknown_outside_a_repository() {
        let tmp = tempfile::tempdir().unwrap();
        let root = repo(&tmp, REVIEW_HOST);
        assert_eq!(review_head_at(&root), REVIEW_HEAD_UNKNOWN);
        let prompt = reviewer_prompt(&root);
        assert!(prompt.contains("Frozen review head: unknown\n"), "{prompt}");
        assert!(prompt.contains("skip the head check"), "{prompt}");
    }

    #[test]
    fn non_reviewer_kinds_do_not_default_review_md_expertise() {
        let tmp = tempfile::tempdir().unwrap();
        let root = repo(&tmp, REVIEW_HOST);
        let review_md_path = root.join(".bee/expertise/review.md");
        std::fs::create_dir_all(review_md_path.parent().unwrap()).unwrap();
        std::fs::write(&review_md_path, "# How to Review\n").unwrap();

        for kind in ["gather", "advisor"] {
            let out = prepare_dispatch_with_role(
                &root, "claude", kind, None, None, None, false, None, None, false, None,
            )
            .unwrap();
            let Prepared::Value(v) = out else { panic!("expected envelope for {kind}") };
            let prompt = v
                .get("payload")
                .and_then(|p| p.get("prompt"))
                .and_then(Value::as_str)
                .unwrap_or_default();
            assert!(
                !prompt.contains(".bee/expertise/review.md"),
                "{kind} must not default review.md expertise: {prompt}"
            );
        }
    }
}

// ═══ tests — the detached-delivery instruction (pi-result-mailbox D6) ══════


#[cfg(test)]
mod detached_delivery_tests {
    use super::*;
    use serde_json::json;

    /// The same two-file root the module above uses; kept local for the same
    /// reason (the drivers test module's `repo` fixture is private to it).
    fn repo(tmp: &tempfile::TempDir, config: &str) -> PathBuf {
        let root = tmp.path().to_path_buf();
        for (rel, body) in [(".bee/onboarding.json", "{\"version\":1}"), (".bee/config.json", config)]
        {
            let path = root.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, body).unwrap();
        }
        root
    }

    fn herding_payload(root: &Path, runtime: &str) -> Value {
        let out = prepare_dispatch_with_role(
            root,
            runtime,
            "gather",
            Some("generation"),
            None,
            None,
            false,
            None,
            None,
            false,
            None,
        )
        .unwrap();
        let Prepared::Value(v) = out else { panic!("expected an envelope on {runtime}") };
        v.get("payload").cloned().unwrap_or_else(|| panic!("no payload on {runtime}: {v}"))
    }

    fn host(runtime: &str) -> String {
        format!(r#"{{"models":{{"{runtime}":{{"generation":{{"kind":"herding","agent":"a-1"}}}}}}}}"#)
    }

    /// The pi herding payload TELLS the orchestrator how a detached run stays
    /// findable: the flag by name, the token to pass, the marker path the
    /// drain reads.
    #[test]
    fn the_pi_herding_payload_names_the_inbox_session_flag() {
        let tmp = tempfile::tempdir().unwrap();
        let root = repo(&tmp, &host("pi"));
        let payload = herding_payload(&root, "pi");
        let note = payload
            .get("detached_delivery")
            .and_then(Value::as_str)
            .unwrap_or_else(|| panic!("pi carries no detached_delivery: {payload}"));
        assert!(note.contains("--inbox-session"), "the flag must be named: {note}");
        assert!(note.contains(".bee/result-inbox/"), "the marker path must be named: {note}");
        assert!(
            note.contains("--inbox-session \"$PI_SESSION_ID\""),
            "the token must be a variable Pi really exports: {note}"
        );
        assert!(note.contains("foreground"), "the empty-token case must be named: {note}");
        assert!(note.contains("report_path"), "the full-answer file must be named: {note}");
        // The command itself is untouched: bee never guesses the token.
        let command = payload.get("command").and_then(Value::as_str).unwrap_or_default();
        assert!(!command.contains("--inbox-session"), "{command}");
    }

    /// D6 as a payload fact: the instruction is pi-only, so every other
    /// runtime's herding payload is byte-identical to before this key existed.
    #[test]
    fn a_non_pi_herding_payload_carries_no_detached_delivery_key() {
        for runtime in ["claude", "codex", "agy"] {
            let tmp = tempfile::tempdir().unwrap();
            let root = repo(&tmp, &host(runtime));
            let payload = herding_payload(&root, runtime);
            assert!(
                payload.get("command").is_some(),
                "{runtime}: expected a herding payload, got {payload}"
            );
            assert_eq!(payload.get("detached_delivery"), None, "{runtime}: {payload}");
        }
    }

    /// A pi dispatch that resolves NO herding slot is refused, not decorated —
    /// the instruction rides the served payload only.
    #[test]
    fn a_refused_pi_dispatch_carries_no_instruction() {
        let tmp = tempfile::tempdir().unwrap();
        let root = repo(&tmp, r#"{"models":{"pi":{"generation":"opus"}}}"#);
        let out = prepare_dispatch_with_role(
            &root, "pi", "gather", Some("generation"), None, None, false, None, None, false, None,
        )
        .unwrap();
        let Prepared::Value(v) = out else { panic!("expected a typed refusal") };
        assert_eq!(v.get("ok"), Some(&json!(false)), "{v}");
        assert_eq!(v.get("payload"), None, "{v}");
    }
}

// ═══ tests — pi native stage driver (pi-native-stage-driver pnsd-3) ════════

#[cfg(test)]
mod pi_native_door_tests {
    use super::*;
    use serde_json::json;

    fn repo(tmp: &tempfile::TempDir, config: &str) -> PathBuf {
        let root = tmp.path().to_path_buf();
        for (rel, body) in [(".bee/onboarding.json", "{\"version\":1}"), (".bee/config.json", config)]
        {
            let path = root.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, body).unwrap();
        }
        root
    }

    fn w_cell(root: &Path, id: &str) {
        let path = root.join(".bee").join("cells").join(format!("{id}.json"));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            &path,
            format!(r#"{{"id":"{id}","feature":"f","status":"claimed","trace":{{"worker":"w"}}}}"#),
        )
        .unwrap();
    }

    #[test]
    fn agent_argv_first_normalizes_both_config_shapes() {
        // Shape 1: bare array
        let array_shape = json!(["pi", "-a", "--model", "some-model"]);
        assert_eq!(agent_first_argv(&array_shape), Some("pi"));

        // Shape 2: object with "argv" key
        let object_shape = json!({
            "argv": ["pi", "--mode", "json"],
            "workspace_trust": {"file": "~/.config/test.json", "key": "trusted"}
        });
        assert_eq!(agent_first_argv(&object_shape), Some("pi"));

        // Non-pi argv
        let agy_shape = json!({"argv": ["agy", "--dangerously-skip-permissions"]});
        assert_eq!(agent_first_argv(&agy_shape), Some("agy"));

        // Path to pi executable
        let path_shape = json!(["/usr/local/bin/pi", "-p"]);
        assert_eq!(agent_first_argv(&path_shape), Some("/usr/local/bin/pi"));

        // Malformed / empty shapes
        assert_eq!(agent_first_argv(&json!([])), None);
        assert_eq!(agent_first_argv(&json!({"argv": []})), None);
        assert_eq!(agent_first_argv(&json!({"other": "field"})), None);
        assert_eq!(agent_first_argv(&json!("not-an-array-or-obj")), None);
    }

    #[test]
    fn pi_role_with_pi_agent_returns_no_pane_runner() {
        let tmp = tempfile::tempdir().unwrap();
        // Array shape
        let cfg = r#"{
            "team": {"pi": {"advisor": {"kind": "herding", "agent": "pi-luna"}}},
            "herding": {"agents": {"pi-luna": ["pi", "-a", "--model", "luna"]}}
        }"#;
        let root = repo(&tmp, cfg);
        let out = prepare_dispatch_with_role(
            &root, "pi", "advisor", Some("advisor"), None, None, false, None, None, false, None,
        ).unwrap();
        let Prepared::Value(v) = out else { panic!("expected prepared value") };
        let command = v["payload"]["command"].as_str().expect("command string");
        assert!(command.contains(" --no-pane"), "expected --no-pane in command: {command}");
        assert!(command.contains("--agent \"pi-luna\""), "expected agent in command: {command}");
    }

    #[test]
    fn pi_role_with_object_shape_pi_agent_returns_no_pane_runner() {
        let tmp = tempfile::tempdir().unwrap();
        // Object shape with argv
        let cfg = r#"{
            "team": {"pi": {"advisor": {"kind": "herding", "agent": "pi-obj"}}},
            "herding": {"agents": {"pi-obj": {"argv": ["pi", "-a", "--model", "test"]}}}
        }"#;
        let root = repo(&tmp, cfg);
        let out = prepare_dispatch_with_role(
            &root, "pi", "advisor", Some("advisor"), None, None, false, None, None, false, None,
        ).unwrap();
        let Prepared::Value(v) = out else { panic!("expected prepared value") };
        let command = v["payload"]["command"].as_str().expect("command string");
        assert!(command.contains(" --no-pane"), "expected --no-pane in command: {command}");
        assert!(command.contains("--agent \"pi-obj\""), "expected agent in command: {command}");
    }

    #[test]
    fn non_pi_agent_on_pi_returns_pane_payload_unchanged() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = r#"{
            "team": {"pi": {"generation": {"kind": "herding", "agent": "agy-flash"}}},
            "herding": {"agents": {"agy-flash": {"argv": ["agy", "--flag"]}}}
        }"#;
        let root = repo(&tmp, cfg);
        let out = prepare_dispatch_with_role(
            &root, "pi", "gather", Some("generation"), None, None, false, None, None, false, None,
        ).unwrap();
        let Prepared::Value(v) = out else { panic!("expected prepared value") };
        let command = v["payload"]["command"].as_str().expect("command string");
        assert!(!command.contains("--no-pane"), "unexpected --no-pane in command: {command}");
        assert!(command.contains("--agent \"agy-flash\""), "command: {command}");
    }

    #[test]
    fn claude_and_codex_payloads_are_byte_identical_to_main() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = r#"{
            "team": {
                "claude": {
                    "generation": {"kind": "herding", "agent": "pi-agent"},
                    "advisor": {"kind": "herding", "agent": "pi-agent"},
                    "review": {"kind": "herding", "agent": "pi-agent"}
                },
                "codex": {
                    "generation": {"kind": "herding", "agent": "pi-agent"},
                    "advisor": {"kind": "herding", "agent": "pi-agent"},
                    "review": {"kind": "herding", "agent": "pi-agent"}
                }
            },
            "herding": {
                "agents": {
                    "pi-agent": ["pi", "-a"]
                }
            }
        }"#;
        let root = repo(&tmp, cfg);

        w_cell(&root, "c-1");

        // For claude and codex, even when the configured agent is a pi binary,
        // --no-pane is NEVER added; the command matches the baseline byte for byte.
        for runtime in ["claude", "codex"] {
            for (kind, role, cell, worker) in [
                ("cell", "generation", Some("c-1"), Some("w")),
                ("gather", "generation", None, None),
                ("reviewer", "review", None, None),
                ("advisor", "advisor", None, None),
            ] {
                let out = prepare_dispatch_with_role(
                    &root, runtime, kind, Some(role), cell, worker, false, None, None, false, None,
                ).unwrap();
                let Prepared::Value(v) = out else { panic!("expected prepared value on {runtime} {kind}") };
                let command = v["payload"]["command"].as_str().expect("command");
                assert!(!command.contains("--no-pane"), "{runtime} {kind} herding command must not contain --no-pane: {command}");
                let expected = match kind {
                    "cell" => format!(".bee/bin/bee herding run --task-file - --json --agent \"pi-agent\" --cell-id \"c-1\" --feature \"f\" --role \"{role}\""),
                    "gather" | "advisor" => format!(".bee/bin/bee herding run --task-file - --json --agent \"pi-agent\" --role \"{role}\" --read-only"),
                    _ => format!(".bee/bin/bee herding run --task-file - --json --agent \"pi-agent\" --role \"{role}\""),
                };
                assert_eq!(
                    command,
                    expected,
                    "{runtime} {kind} command bytes must be exact"
                );
            }
        }
    }

    #[test]
    fn pi_hat_dispatch_on_native_path_retains_seat_ceiling_and_detached_delivery() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = r#"{
            "team": {
                "pi": {
                    "hat-facts-gaps": {"kind": "herding", "agent": "pi-gpt-5.6-luna"}
                }
            },
            "herding": {
                "ceiling_seconds": 1800,
                "agents": {
                    "pi-gpt-5.6-luna": ["pi", "-a", "--model", "luna"]
                }
            }
        }"#;
        let root = repo(&tmp, cfg);
        let out = prepare_dispatch_with_role(
            &root, "pi", "advisor", Some("hat-facts-gaps"), None, None, false, None, None, false, None,
        ).unwrap();
        let Prepared::Value(v) = out else { panic!("expected prepared value") };
        let payload = &v["payload"];
        let command = payload["command"].as_str().expect("command");

        // Native flag is present
        assert!(command.contains(" --no-pane"), "command must have --no-pane: {command}");

        // Seat is present and correct
        assert!(command.contains(" --seat \"hat-facts-gaps\""), "command must carry --seat: {command}");

        // 600 s hat ceiling is clamped (1800 is clamped to 600)
        assert!(command.contains(" --ceiling 600"), "command must carry clamped ceiling 600: {command}");

        // detached_delivery note is present
        assert!(payload.get("detached_delivery").is_some(), "payload must have detached_delivery");
    }
}

#[cfg(test)]
mod paseo_probe_tests {
    use super::*;

    fn repo(tmp: &tempfile::TempDir, config: &str) -> PathBuf {
        let root = tmp.path().to_path_buf();
        for (rel, body) in [(".bee/onboarding.json", "{\"version\":1}"), (".bee/config.json", config)] {
            let path = root.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, body).unwrap();
        }
        root
    }

    fn w_cell(root: &Path, id: &str) {
        let path = root.join(".bee").join("cells").join(format!("{id}.json"));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            &path,
            format!(r#"{{"id":"{id}","feature":"f","status":"claimed","trace":{{"worker":"w"}}}}"#),
        )
        .unwrap();
    }

    #[test]
    fn paseo_agent_ready_when_command_resolves_on_path() {
        let tmp = tempfile::tempdir().unwrap();
        let bin_dir = tmp.path().join("bin\\dir");
        std::fs::create_dir_all(&bin_dir).unwrap();
        let stub_paseo = bin_dir.join("stub-paseo");
        std::fs::write(&stub_paseo, "").unwrap();

        let cfg = format!(
            r#"{{
            "team": {{"pi": {{"code": {{"kind": "herding", "agent": "paseo-worker"}}}}}},
            "herding": {{
                "transport": "herdr",
                "paseo": {{"command": {}}},
                "agents": {{
                    "paseo-worker": {{
                        "paseo": {{
                            "provider": "pi",
                            "model": "deepseek-flash"
                        }}
                    }}
                }}
            }}
        }}"#,
            serde_json::to_string(&stub_paseo.to_string_lossy()).unwrap()
        );
        let root = repo(&tmp, &cfg);
        w_cell(&root, "c-1");
        let out = prepare_dispatch_with_role(
            &root, "pi", "cell", Some("code"), Some("c-1"), Some("w"), false, None, None, false, None,
        )
        .unwrap();
        let Prepared::Value(v) = out else { panic!("expected prepared value") };
        let payload = &v["payload"];
        assert_eq!(payload["transport_ready"], Value::Bool(true));
        assert_eq!(
            payload["transport_reason"],
            Value::String(format!("paseo agent paseo-worker: {} on PATH", stub_paseo.display()))
        );
    }

    #[test]
    fn paseo_agent_not_ready_when_command_not_found() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = r#"{
            "team": {"pi": {"code": {"kind": "herding", "agent": "paseo-worker"}}},
            "herding": {
                "transport": "herdr",
                "paseo": {"command": "definitely-not-on-path-paseo-12345"},
                "agents": {
                    "paseo-worker": {
                        "paseo": {
                            "provider": "pi",
                            "model": "deepseek-flash"
                        }
                    }
                }
            }
        }"#;
        let root = repo(&tmp, cfg);
        w_cell(&root, "c-1");
        let out = prepare_dispatch_with_role(
            &root, "pi", "cell", Some("code"), Some("c-1"), Some("w"), false, None, None, false, None,
        )
        .unwrap();
        let Prepared::Value(v) = out else { panic!("expected prepared value") };
        let payload = &v["payload"];
        assert_eq!(payload["transport_ready"], Value::Bool(false));
        assert_eq!(
            payload["transport_reason"],
            Value::String("paseo agent paseo-worker: definitely-not-on-path-paseo-12345 not found — FIX: npm i -g @getpaseo/cli".into())
        );
    }

    #[test]
    fn paseo_agent_not_ready_on_malformed_paseo_block() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = r#"{
            "team": {"pi": {"code": {"kind": "herding", "agent": "bad-paseo"}}},
            "herding": {
                "agents": {
                    "bad-paseo": {
                        "paseo": {
                            "model": "deepseek-flash"
                        }
                    }
                }
            }
        }"#;
        let root = repo(&tmp, cfg);
        w_cell(&root, "c-1");
        let out = prepare_dispatch_with_role(
            &root, "pi", "cell", Some("code"), Some("c-1"), Some("w"), false, None, None, false, None,
        )
        .unwrap();
        let Prepared::Value(v) = out else { panic!("expected prepared value") };
        let payload = &v["payload"];
        assert_eq!(payload["transport_ready"], Value::Bool(false));
        let reason = payload["transport_reason"].as_str().expect("string");
        assert!(reason.contains("bad-paseo"));
        assert!(reason.contains("provider"));
    }

    #[test]
    fn undeclared_herding_agent_not_ready_names_declared_agents() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = r#"{
            "team": {"pi": {"code": {"kind": "herding", "agent": "ghost-worker"}}},
            "herding": {
                "transport": "herdr",
                "agents": {
                    "normal-worker": ["pi", "-a"],
                    "other-worker": ["pi"]
                }
            }
        }"#;
        let root = repo(&tmp, cfg);
        w_cell(&root, "c-1");
        let out = prepare_dispatch_with_role(
            &root, "pi", "cell", Some("code"), Some("c-1"), Some("w"), false, None, None, false, None,
        )
        .unwrap();
        let Prepared::Value(v) = out else { panic!("expected prepared value") };
        let payload = &v["payload"];
        assert_eq!(payload["transport_ready"], Value::Bool(false));
        let reason = payload["transport_reason"].as_str().expect("string");
        assert!(reason.contains("ghost-worker"), "{reason}");
        assert!(reason.contains("normal-worker"), "{reason}");
        assert!(reason.contains("other-worker"), "{reason}");
    }

    #[test]
    fn non_paseo_agent_keeps_today_probe_byte_identical() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = r#"{
            "team": {"pi": {"code": {"kind": "herding", "agent": "normal-worker"}}},
            "herding": {
                "transport": "herdr",
                "agents": {
                    "normal-worker": ["pi", "-a"]
                }
            }
        }"#;
        let root = repo(&tmp, cfg);
        w_cell(&root, "c-1");
        let out = prepare_dispatch_with_role(
            &root, "pi", "cell", Some("code"), Some("c-1"), Some("w"), false, None, None, false, None,
        )
        .unwrap();
        let Prepared::Value(v) = out else { panic!("expected prepared value") };
        let payload = &v["payload"];
        let (expected_ready, expected_reason, _) = herding_transport_probe(&|k| std::env::var(k).ok());
        assert_eq!(payload["transport_ready"], Value::Bool(expected_ready));
        assert_eq!(payload["transport_reason"], Value::String(expected_reason));
    }

    #[test]
    fn undeclared_herding_agent_with_no_agents_map_names_built_ins() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = r#"{
            "team": {"pi": {"code": {"kind": "herding", "agent": "ghost-worker"}}},
            "herding": {"transport": "herdr"}
        }"#;
        let root = repo(&tmp, cfg);
        w_cell(&root, "c-1");
        let out = prepare_dispatch_with_role(
            &root, "pi", "cell", Some("code"), Some("c-1"), Some("w"), false, None, None, false, None,
        )
        .unwrap();
        let Prepared::Value(v) = out else { panic!("expected prepared value") };
        let payload = &v["payload"];
        assert_eq!(payload["transport_ready"], Value::Bool(false));
        let reason = payload["transport_reason"].as_str().expect("string");
        assert!(reason.contains("ghost-worker"), "{reason}");
        assert!(reason.contains("claude-sonnet"), "{reason}");
    }

    #[test]
    fn built_in_herding_agent_keeps_today_probe() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = r#"{
            "team": {"pi": {"code": {"kind": "herding", "agent": "claude-sonnet"}}},
            "herding": {
                "transport": "herdr",
                "agents": {
                    "normal-worker": ["pi", "-a"]
                }
            }
        }"#;
        let root = repo(&tmp, cfg);
        w_cell(&root, "c-1");
        let out = prepare_dispatch_with_role(
            &root, "pi", "cell", Some("code"), Some("c-1"), Some("w"), false, None, None, false, None,
        )
        .unwrap();
        let Prepared::Value(v) = out else { panic!("expected prepared value") };
        let payload = &v["payload"];
        let (expected_ready, expected_reason, _) = herding_transport_probe(&|k| std::env::var(k).ok());
        assert_eq!(payload["transport_ready"], Value::Bool(expected_ready));
        assert_eq!(payload["transport_reason"], Value::String(expected_reason));
    }

    #[test]
    fn agent_declared_only_in_top_level_agents_is_not_ready() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = r#"{
            "team": {"pi": {"code": {"kind": "herding", "agent": "top-only"}}},
            "agents": {"top-only": ["pi", "-a"]},
            "herding": {"transport": "herdr"}
        }"#;
        let root = repo(&tmp, cfg);
        w_cell(&root, "c-1");
        let out = prepare_dispatch_with_role(
            &root, "pi", "cell", Some("code"), Some("c-1"), Some("w"), false, None, None, false, None,
        )
        .unwrap();
        let Prepared::Value(v) = out else { panic!("expected prepared value") };
        let payload = &v["payload"];
        assert_eq!(payload["transport_ready"], Value::Bool(false));
        let reason = payload["transport_reason"].as_str().expect("string");
        assert!(reason.contains("unknown herding agent \"top-only\""), "{reason}");
        assert!(crate::herding::wave::resolve_agent_command(&serde_json::from_str(cfg).unwrap(), Some("top-only")).is_err());
    }

    #[test]
    fn command_resolves_on_path_in_checks_existence() {
        let tmp = tempfile::tempdir().unwrap();
        let bin_dir = tmp.path().join("bin");
        std::fs::create_dir_all(&bin_dir).unwrap();
        let stub = bin_dir.join("test-bin");
        std::fs::write(&stub, "").unwrap();

        assert!(command_resolves_on_path_in("test-bin", Some(bin_dir.as_os_str())));
        assert!(!command_resolves_on_path_in("missing-bin", Some(bin_dir.as_os_str())));
        assert!(!command_resolves_on_path_in("test-bin", None));
    }
}

#[cfg(test)]
mod park_answer_brief_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_brief_of_an_answered_cell_shows_each_question_and_its_answer() {
        let cell = json!({
            "id": "c-1",
            "feature": "feat",
            "status": "claimed",
            "trace": {
                "worker": "w1",
                "park": [
                    {"question": "Which locale wins?", "answer": "Vietnamese", "answer_decision": "d-1"},
                    {"question": "Keep the old flag?", "answer": "No, delete it", "answer_decision": "d-2"}
                ]
            }
        });
        let rendered = prompt_body_for(
            Path::new("/unused"),
            "cell",
            Some(&cell),
            Some("w1"),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            false,
            None,
        )
        .unwrap()
        .unwrap();
        assert!(rendered.contains("Answered question: Which locale wins? — Vietnamese"), "{rendered}");
        assert!(rendered.contains("Answered question: Keep the old flag? — No, delete it"), "{rendered}");
    }

    #[test]
    fn a_multi_line_answer_collapses_to_one_brief_line() {
        let cell = json!({
            "id": "c-1",
            "feature": "feat",
            "status": "claimed",
            "trace": {
                "worker": "w1",
                "park": [
                    {"question": "Which\nlocale?", "answer": "Vietnamese\n## Injected heading\nmore", "answer_decision": "d-1"}
                ]
            }
        });
        let rendered = prompt_body_for(
            Path::new("/unused"),
            "cell",
            Some(&cell),
            Some("w1"),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            false,
            None,
        )
        .unwrap()
        .unwrap();
        assert!(
            rendered.contains("Answered question: Which locale? — Vietnamese ## Injected heading more"),
            "{rendered}"
        );
        assert!(!rendered.contains("\n## Injected heading"), "{rendered}");
    }
}


#[cfg(test)]
mod claude_session_door_tests {
    use super::*;
    use serde_json::json;

    fn stub_cli(tmp: &tempfile::TempDir) -> String {
        let path = tmp.path().join("stub-claude");
        std::fs::write(&path, "").unwrap();
        path.to_string_lossy().into_owned()
    }

    fn config(extra: &str, claude_command: &str) -> String {
        format!(
            r#"{{"models":{{"claude":{{"extraction":"haiku","generation":"sonnet","review":"opus","advisor":"fable"}}}},"herding":{{"claude_command":{}}}{extra}}}"#,
            serde_json::to_string(claude_command).unwrap()
        )
    }

    fn repo(tmp: &tempfile::TempDir, config: &str) -> PathBuf {
        let root = tmp.path().to_path_buf();
        for (rel, body) in [(".bee/onboarding.json", "{\"version\":1}"), (".bee/config.json", config)]
        {
            let path = root.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, body).unwrap();
        }
        root
    }

    fn w_cell(root: &Path, id: &str) {
        let path = root.join(".bee").join("cells").join(format!("{id}.json"));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            &path,
            format!(r#"{{"id":"{id}","feature":"f","status":"claimed","trace":{{"worker":"w"}}}}"#),
        )
        .unwrap();
    }

    fn dispatch(root: &Path, runtime: &str, kind: &str, role: Option<&str>, cell: Option<&str>) -> Value {
        let _armed = ClaudeSessionsArmed::on();
        let worker = cell.map(|_| "w");
        let out = prepare_dispatch_with_role(root, runtime, kind, role, cell, worker, false, None, None, true, None)
            .unwrap();
        let Prepared::Value(v) = out else { panic!("expected an envelope for {kind}") };
        v
    }

    #[test]
    fn a_native_model_slot_on_claude_returns_a_session_command_for_every_kind() {
        let tmp = tempfile::tempdir().unwrap();
        let bin = stub_cli(&tmp);
        let root = repo(&tmp, &config("", &bin));
        w_cell(&root, "c-1");
        for (kind, role, cell, model, flags) in [
            ("cell", "generation", Some("c-1"), "sonnet", " --cell-id \"c-1\" --feature \"f\" --role \"generation\" --session-model sonnet"),
            ("gather", "extraction", None, "haiku", " --role \"extraction\" --session-model haiku --read-only"),
            ("reviewer", "review", None, "opus", " --role \"review\" --session-model opus"),
            ("advisor", "advisor", None, "fable", " --role \"advisor\" --session-model fable --read-only"),
        ] {
            let v = dispatch(&root, "claude", kind, Some(role), cell);
            assert_eq!(v["tool"], json!("Bash"), "{kind}");
            let p = &v["payload"];
            assert_eq!(
                p["command"],
                json!(format!(".bee/bin/bee herding run --task-file - --json{flags}")),
                "{kind}"
            );
            assert!(p["stdin"].as_str().is_some_and(|s| !s.is_empty()), "{kind} carries the pane prompt on stdin");
            assert_eq!(p["transport_ready"], json!(true), "{kind}");
            assert_eq!(p["transport_reason"], json!(format!("claude session: {bin} on PATH")), "{kind}");
            assert!(p.get("model").is_none() && p.get("subagent_type").is_none(), "{kind}");
            assert_eq!(v["economics"]["channel"], json!("claude-session"), "{kind}");
            assert_eq!(v["economics"]["effective_model"], json!(model), "{kind}");
            assert!(v.get("fallback_reason").is_none(), "{kind}");
        }
    }

    #[test]
    fn a_session_cell_gets_the_herding_brief_and_no_native_bookkeeping() {
        let tmp = tempfile::tempdir().unwrap();
        let bin = stub_cli(&tmp);
        let no_advisor = |extra: &str| config(extra, &bin).replace(r#","advisor":"fable""#, "");
        let on = repo(&tmp, &no_advisor(""));
        w_cell(&on, "c-1");
        let session = dispatch(&on, "claude", "cell", Some("generation"), Some("c-1"));

        let tmp2 = tempfile::tempdir().unwrap();
        let off = repo(&tmp2, &no_advisor(r#","dispatch":{"claude_sessions":false}"#));
        w_cell(&off, "c-1");
        let agent = dispatch(&off, "claude", "cell", Some("generation"), Some("c-1"));

        let herding_cfg = r#"{"team":{"claude":{"generation":{"kind":"herding","agent":"pi-agent"}}},"herding":{"agents":{"pi-agent":["pi","-a"]}}}"#;
        let tmp3 = tempfile::tempdir().unwrap();
        let pane = repo(&tmp3, herding_cfg);
        w_cell(&pane, "c-1");
        let herding = dispatch(&pane, "claude", "cell", Some("generation"), Some("c-1"));

        let stdin = session["payload"]["stdin"].as_str().unwrap();
        assert_eq!(stdin, herding["payload"]["stdin"].as_str().unwrap(), "same brief as a herding pane");
        assert_ne!(stdin, agent["payload"]["prompt"].as_str().unwrap());
    }

    #[test]
    fn the_session_command_carries_cwd_effort_and_ceiling() {
        assert_eq!(
            claude_session_command(Some("/w/t"), Some("c-1"), Some("feat"), "worker", true, "opus[1m]", Some("high"), Some(900)),
            ".bee/bin/bee herding run --task-file - --json --cwd \"/w/t\" --cell-id \"c-1\" --feature \"feat\" --role \"worker\" --session-model 'opus[1m]' --session-effort high --read-only --ceiling 900"
        );
        assert_eq!(
            claude_session_command(None, None, None, "worker", false, "claude-sonnet-5-5", None, None),
            ".bee/bin/bee herding run --task-file - --json --role \"worker\" --session-model claude-sonnet-5-5"
        );
    }

    #[test]
    fn a_configured_ceiling_rides_the_session_command() {
        let tmp = tempfile::tempdir().unwrap();
        let bin = stub_cli(&tmp);
        let root = repo(&tmp, &config(r#","herding":{"claude_command":"x"}"#, &bin).replace(r#","herding":{"claude_command":"x"}"#, ""));
        let cfg = config("", &bin).replacen(
            r#""herding":{"#,
            r#""herding":{"ceiling_seconds":600,"#,
            1,
        );
        std::fs::write(root.join(".bee/config.json"), cfg).unwrap();
        let v = dispatch(&root, "claude", "advisor", Some("advisor"), None);
        let command = v["payload"]["command"].as_str().unwrap();
        assert!(command.ends_with(" --read-only --ceiling 600"), "{command}");
    }

    #[test]
    fn the_switch_off_returns_the_agent_payload_unchanged() {
        let tmp = tempfile::tempdir().unwrap();
        let bin = stub_cli(&tmp);
        let off = repo(&tmp, &config(r#","dispatch":{"claude_sessions":false}"#, &bin));
        let tmp2 = tempfile::tempdir().unwrap();
        let bare = repo(
            &tmp2,
            r#"{"models":{"claude":{"extraction":"haiku","generation":"sonnet","review":"opus","advisor":"fable"}},"dispatch":{"claude_sessions":false}}"#,
        );
        for (kind, role) in [("gather", "extraction"), ("reviewer", "review"), ("advisor", "advisor")] {
            let a = dispatch(&off, "claude", kind, Some(role), None);
            let b = dispatch(&bare, "claude", kind, Some(role), None);
            assert_eq!(a["tool"], json!("Agent"), "{kind}");
            assert_eq!(a["payload"], b["payload"], "{kind}");
            assert_eq!(a["payload"]["model"], json!(match kind { "gather" => "haiku", "reviewer" => "opus", _ => "fable" }));
            assert_eq!(a["fallback_reason"], json!("claude_sessions_off"), "{kind}");
            assert_eq!(a["economics"]["channel"], json!("claude-agent"), "{kind}");
            assert_eq!(last_dispatch_record(&off)["native_fallback_reason"], json!("claude_sessions_off"), "{kind}");
        }
    }

    fn last_dispatch_record(root: &Path) -> Value {
        let log = std::fs::read_to_string(root.join(".bee/logs/dispatch.jsonl")).unwrap();
        serde_json::from_str(log.lines().last().unwrap()).unwrap()
    }

    #[test]
    fn a_missing_cli_keeps_the_agent_payload_and_names_the_reason() {
        let tmp = tempfile::tempdir().unwrap();
        let missing = tmp.path().join("no-such-claude").to_string_lossy().into_owned();
        let root = repo(&tmp, &config("", &missing));
        w_cell(&root, "c-1");
        for (kind, role, cell) in [
            ("cell", "generation", Some("c-1")),
            ("gather", "extraction", None),
            ("reviewer", "review", None),
            ("advisor", "advisor", None),
        ] {
            let v = dispatch(&root, "claude", kind, Some(role), cell);
            assert_eq!(v["tool"], json!("Agent"), "{kind}");
            assert_eq!(v["fallback_reason"], json!("claude_cli_missing"), "{kind}");
            assert!(v["payload"].get("model").is_some(), "{kind}");
            assert_eq!(v["economics"]["channel"], json!("claude-agent"), "{kind}");
        }
    }

    #[test]
    fn a_session_model_escalation_keeps_the_agent_payload() {
        let tmp = tempfile::tempdir().unwrap();
        let bin = stub_cli(&tmp);
        let root = repo(&tmp, &config("", &bin));
        w_cell(&root, "c-1");
        let path = root.join(".bee").join("cells").join("c-2.json");
        std::fs::write(
            &path,
            r#"{"id":"c-2","feature":"f","title":"rescue","role":"code","escalate":true,"status":"claimed","trace":{"worker":"w"}}"#,
        )
        .unwrap();
        let control = dispatch(&root, "claude", "cell", Some("generation"), Some("c-1"));
        assert_eq!(control["tool"], json!("Bash"), "the control really opens a session");
        let _armed = ClaudeSessionsArmed::on();
        let Prepared::Value(escalated) =
            prepare_dispatch(&root, "claude", "cell", Some("c-2"), Some("w"), false, None, None, true, None).unwrap()
        else {
            panic!("expected an envelope")
        };
        assert_eq!(escalated["tool"], json!("Agent"));
        assert_eq!(escalated["economics"]["channel"], json!("session-model"));
        assert_eq!(escalated["fallback_reason"], json!("escalated"));
        assert_eq!(last_dispatch_record(&root)["native_fallback_reason"], json!("escalated"));
    }

    #[test]
    fn codex_and_pi_payloads_ignore_the_claude_switch_and_binary() {
        let tmp = tempfile::tempdir().unwrap();
        let missing = tmp.path().join("no-such-claude").to_string_lossy().into_owned();
        let cfg = format!(
            r#"{{"models":{{"codex":{{"extraction":"gpt-5","generation":"gpt-5","review":"gpt-5","advisor":"gpt-5"}}}},"herding":{{"claude_command":{}}}}}"#,
            serde_json::to_string(&missing).unwrap()
        );
        let root = repo(&tmp, &cfg);
        let v = dispatch(&root, "codex", "advisor", Some("advisor"), None);
        assert_ne!(v["economics"]["channel"], json!("claude-session"));
        assert!(v.get("fallback_reason").is_none());
        assert!(!v["payload"].to_string().contains("--session-model"));
    }

    #[test]
    fn every_herding_command_carries_the_feature_it_resolved() {
        let tmp = tempfile::tempdir().unwrap();
        let bin = stub_cli(&tmp);
        let root = repo(&tmp, &config("", &bin));
        let _armed = ClaudeSessionsArmed::on();
        let Prepared::Value(v) = prepare_dispatch_wire(
            &root, "claude", "advisor", Some("advisor"), None, None, false, None, None, false, None, None,
            Some("flag-feature"), None, None, None,
        )
        .unwrap() else {
            panic!("expected an envelope")
        };
        assert_eq!(
            v["payload"]["command"],
            json!(".bee/bin/bee herding run --task-file - --json --feature \"flag-feature\" --role \"advisor\" --session-model fable --read-only")
        );

        let tmp2 = tempfile::tempdir().unwrap();
        let herding_cfg = r#"{"team":{"claude":{"advisor":{"kind":"herding","agent":"pi-agent"}}},"herding":{"agents":{"pi-agent":["pi","-a"]}}}"#;
        let pane = repo(&tmp2, herding_cfg);
        let Prepared::Value(v) = prepare_dispatch_wire(
            &pane, "claude", "advisor", Some("advisor"), None, None, false, None, None, false, None, None,
            Some("flag-feature"), None, None, None,
        )
        .unwrap() else {
            panic!("expected an envelope")
        };
        assert_eq!(
            v["payload"]["command"],
            json!(".bee/bin/bee herding run --task-file - --json --agent \"pi-agent\" --feature \"flag-feature\" --role \"advisor\" --read-only")
        );
    }

    #[test]
    fn a_herding_slot_keeps_its_herding_command_with_no_session_flag() {
        let tmp = tempfile::tempdir().unwrap();
        let bin = stub_cli(&tmp);
        let cfg = format!(
            r#"{{"team":{{"claude":{{"advisor":{{"kind":"herding","agent":"pi-agent"}}}}}},"herding":{{"claude_command":{},"agents":{{"pi-agent":["pi","-a"]}}}}}}"#,
            serde_json::to_string(&bin).unwrap()
        );
        let root = repo(&tmp, &cfg);
        let v = dispatch(&root, "claude", "advisor", Some("advisor"), None);
        assert_eq!(
            v["payload"]["command"],
            json!(".bee/bin/bee herding run --task-file - --json --agent \"pi-agent\" --role \"advisor\" --read-only")
        );
        assert_eq!(v["economics"]["channel"], json!("herding-exec"));
    }
}

#[cfg(test)]
mod dispatch_receipt_tests {
    use super::*;
    use crate::verbs::reservations::sha256_hex;
    use serde_json::json;

    const MODELS: &str =
        r#"{"models":{"claude":{"extraction":"haiku","generation":"sonnet","review":"opus","advisor":"fable","hat-risks":"opus"}}}"#;
    const HERDING: &str = r#"{"team":{"claude":{"advisor":{"kind":"herding","agent":"pi-agent"}}},"herding":{"agents":{"pi-agent":["pi","-a"]}}}"#;
    const PROTOCOL_V1: &str = "# Workspace protocol\n\nPROJECT_CRITICALITY: medium\n";
    fn leaning() -> String {
        format!("{} we ship it", LEANING_VERDICT_STEMS[0])
    }

    const OLD_ID: &str = "11111111-1111-4111-8111-111111111111";

    fn repo(tmp: &tempfile::TempDir, config: &str) -> PathBuf {
        let root = tmp.path().to_path_buf();
        for (rel, body) in [(".bee/onboarding.json", "{\"version\":1}"), (".bee/config.json", config)] {
            let path = root.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, body).unwrap();
        }
        root
    }

    fn prep(root: &Path, kind: &str, role: Option<&str>, purpose: Option<&str>) -> Value {
        match prepare_dispatch_with_role(root, "claude", kind, role, None, None, false, None, purpose, true, None).unwrap() {
            Prepared::Value(v) => v,
            Prepared::Thrown(m) => panic!("{m}"),
        }
    }

    fn last_record(root: &Path) -> Value {
        let log = std::fs::read_to_string(root.join(".bee/logs/dispatch.jsonl")).unwrap();
        serde_json::from_str(log.lines().last().unwrap()).unwrap()
    }

    fn is_hex64(v: &Value) -> bool {
        v.as_str().is_some_and(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
    }

    fn id_of(v: &Value) -> String {
        v["dispatch_id"].as_str().unwrap().to_string()
    }

    fn save(tmp: &tempfile::TempDir, name: &str, bytes: &[u8]) -> String {
        let path = tmp.path().join(name);
        std::fs::write(&path, bytes).unwrap();
        path.to_string_lossy().into_owned()
    }

    fn verify(root: &Path, id: &str, file: Option<&str>) -> Value {
        let (v, code) = verify_dispatch(root, id, file);
        assert_eq!(code, 0, "{v}");
        v
    }

    #[test]
    fn every_prepare_record_and_envelope_carries_the_prompt_digest_of_the_agent_prompt() {
        let tmp = tempfile::tempdir().unwrap();
        let root = repo(&tmp, MODELS);
        std::fs::create_dir_all(root.join(".bee/cells")).unwrap();
        std::fs::write(
            root.join(".bee/cells/c-1.json"),
            r#"{"id":"c-1","feature":"f","status":"claimed","trace":{"worker":"w"}}"#,
        )
        .unwrap();
        for kind in ["gather", "reviewer", "advisor", "cell"] {
            let v = match kind {
                "cell" => match prepare_dispatch_with_role(&root, "claude", "cell", None, Some("c-1"), Some("w"), false, None, None, true, None).unwrap() {
                    Prepared::Value(v) => v,
                    Prepared::Thrown(m) => panic!("{m}"),
                },
                _ => prep(&root, kind, None, None),
            };
            let prompt = v["payload"]["prompt"].as_str().unwrap_or_else(|| panic!("{kind} carries an Agent prompt"));
            assert!(is_hex64(&v["prompt_sha256"]), "{kind}");
            assert_eq!(v["prompt_sha256"], json!(sha256_hex(prompt)), "{kind}");
            let record = last_record(&root);
            assert_eq!(record["prompt_sha256"], v["prompt_sha256"], "{kind}");
            assert_eq!(record["dispatch_id"], v["dispatch_id"], "{kind}");
            assert_eq!(record["protocol_sha256"], Value::Null, "{kind}");
            assert_eq!(v["protocol_sha256"], Value::Null, "{kind}");
        }
    }

    #[test]
    fn a_herding_bash_payload_digests_its_stdin() {
        let tmp = tempfile::tempdir().unwrap();
        let root = repo(&tmp, HERDING);
        let _armed = ClaudeSessionsArmed::on();
        let v = prep(&root, "advisor", Some("advisor"), None);
        assert_eq!(v["tool"], json!("Bash"));
        let stdin = v["payload"]["stdin"].as_str().unwrap();
        assert_eq!(v["prompt_sha256"], json!(sha256_hex(stdin)));
        assert_eq!(last_record(&root)["prompt_sha256"], v["prompt_sha256"]);
    }

    #[test]
    fn the_protocol_digest_is_null_without_the_file_and_the_file_digest_with_it() {
        let tmp = tempfile::tempdir().unwrap();
        let root = repo(&tmp, MODELS);
        assert_eq!(prep(&root, "gather", None, None)["protocol_sha256"], Value::Null);
        std::fs::write(root.join("WORKSPACE_PROTOCOL.md"), PROTOCOL_V1).unwrap();
        let v = prep(&root, "gather", None, None);
        assert_eq!(v["protocol_sha256"], json!(sha256_hex(PROTOCOL_V1)));
        assert_eq!(last_record(&root)["protocol_sha256"], v["protocol_sha256"]);
    }

    #[test]
    fn verify_walks_the_protocol_through_same_changed_and_removed() {
        let tmp = tempfile::tempdir().unwrap();
        let root = repo(&tmp, MODELS);
        let file = root.join("WORKSPACE_PROTOCOL.md");
        std::fs::write(&file, PROTOCOL_V1).unwrap();
        let id = id_of(&prep(&root, "gather", None, None));
        let report = verify(&root, &id, None);
        assert_eq!(report["protocol"], json!("same"));
        assert_eq!(report["prompt"], json!("not_checked"));
        std::fs::write(&file, format!("{PROTOCOL_V1}MERGE_OWNER: human\n")).unwrap();
        assert_eq!(verify(&root, &id, None)["protocol"], json!("changed"));
        std::fs::remove_file(&file).unwrap();
        assert_eq!(verify(&root, &id, None)["protocol"], json!("removed"));
    }

    #[test]
    fn verify_reports_appeared_and_absent() {
        let tmp = tempfile::tempdir().unwrap();
        let root = repo(&tmp, MODELS);
        let id = id_of(&prep(&root, "gather", None, None));
        assert_eq!(verify(&root, &id, None)["protocol"], json!("absent"));
        std::fs::write(root.join("WORKSPACE_PROTOCOL.md"), PROTOCOL_V1).unwrap();
        assert_eq!(verify(&root, &id, None)["protocol"], json!("appeared"));
    }

    #[test]
    fn a_saved_prompt_round_trips_to_match_and_an_edit_or_non_utf8_file_mismatches() {
        let tmp = tempfile::tempdir().unwrap();
        let root = repo(&tmp, MODELS);
        let v = prep(&root, "reviewer", None, None);
        let id = id_of(&v);
        let prompt = v["payload"]["prompt"].as_str().unwrap();
        let exact = save(&tmp, "exact.txt", prompt.as_bytes());
        assert_eq!(verify(&root, &id, Some(&exact))["prompt"], json!("match"));
        let edited = save(&tmp, "edited.txt", format!("{prompt} ").as_bytes());
        assert_eq!(verify(&root, &id, Some(&edited))["prompt"], json!("mismatch"));
        let binary = save(&tmp, "binary.bin", &[0xff, 0xfe, 0x00, 0x80]);
        assert_eq!(verify(&root, &id, Some(&binary))["prompt"], json!("mismatch"));
    }

    #[test]
    fn a_herding_stdin_saved_byte_exact_round_trips_to_match() {
        let tmp = tempfile::tempdir().unwrap();
        let root = repo(&tmp, HERDING);
        let _armed = ClaudeSessionsArmed::on();
        let v = prep(&root, "advisor", Some("advisor"), None);
        let saved = save(&tmp, "stdin.txt", v["payload"]["stdin"].as_str().unwrap().as_bytes());
        assert_eq!(verify(&root, &id_of(&v), Some(&saved))["prompt"], json!("match"));
    }

    #[test]
    fn a_record_without_a_prompt_digest_reads_as_unrecorded() {
        let tmp = tempfile::tempdir().unwrap();
        let root = repo(&tmp, MODELS);
        let log = root.join(".bee/logs/dispatch.jsonl");
        std::fs::create_dir_all(log.parent().unwrap()).unwrap();
        std::fs::write(
            &log,
            format!("{{\"ts\":\"2026-01-01T00:00:00.000Z\",\"source\":\"prepare\",\"dispatch_id\":\"{OLD_ID}\",\"kind\":\"gather\"}}\n"),
        )
        .unwrap();
        let file = save(&tmp, "p.txt", b"anything");
        let report = verify(&root, OLD_ID, Some(&file));
        assert_eq!(report["prompt"], json!("unrecorded"));
        assert_eq!(report["protocol"], json!("absent"));
        assert_eq!(verify(&root, OLD_ID, None)["prompt"], json!("not_checked"));
    }

    #[test]
    fn an_unknown_dispatch_id_refuses_with_a_fix_naming_the_control_root() {
        let tmp = tempfile::tempdir().unwrap();
        let root = repo(&tmp, MODELS);
        prep(&root, "gather", None, None);
        let (v, code) = verify_dispatch(&root, OLD_ID, None);
        assert_eq!(code, 1);
        assert_eq!(v["ok"], json!(false));
        assert_eq!(v["type"], json!("refused"));
        assert_eq!(v["reason"], json!("dispatch_not_found"));
        assert!(v["fix"].as_str().unwrap().contains(&root.display().to_string()), "{v}");
    }

    #[test]
    fn verify_matches_only_prepare_lines_and_takes_the_newest() {
        let tmp = tempfile::tempdir().unwrap();
        let root = repo(&tmp, MODELS);
        let log = root.join(".bee/logs/dispatch.jsonl");
        std::fs::create_dir_all(log.parent().unwrap()).unwrap();
        std::fs::write(
            &log,
            format!(
                "{{\"source\":\"prepare\",\"dispatch_id\":\"{OLD_ID}\",\"prompt_sha256\":\"{}\"}}\n{{\"source\":\"guard\",\"dispatch_id\":\"{OLD_ID}\"}}\n",
                sha256_hex("kept")
            ),
        )
        .unwrap();
        let file = save(&tmp, "p.txt", b"kept");
        assert_eq!(verify(&root, OLD_ID, Some(&file))["prompt"], json!("match"));
    }

    #[test]
    fn a_leaning_reviewer_or_advisor_purpose_warns_and_still_returns_the_payload() {
        let tmp = tempfile::tempdir().unwrap();
        let root = repo(&tmp, MODELS);
        for kind in ["reviewer", "advisor"] {
            let v = prep(&root, kind, None, Some(&leaning()));
            assert!(v["payload"]["prompt"].as_str().is_some_and(|p| !p.is_empty()), "{kind}");
            assert_eq!(v["purpose_leaning"]["reason"], json!("brief_leaning_language"), "{kind}");
            assert!(v["purpose_leaning"]["fix"].as_str().unwrap().contains(LEANING_VERDICT_STEMS[0]), "{kind}");
            assert_eq!(last_record(&root)["purpose_leaning"], json!(true), "{kind}");
            assert!(is_hex64(&v["prompt_sha256"]), "{kind}");
        }
    }

    #[test]
    fn a_leaning_purpose_changes_nothing_but_the_warning() {
        let tmp = tempfile::tempdir().unwrap();
        let root = repo(&tmp, MODELS);
        let plain = prep(&root, "reviewer", None, Some("Review the shape of the plan"));
        let leaning = prep(&root, "reviewer", None, Some(&format!("{} the shape of the plan", LEANING_VERDICT_STEMS[0])));
        assert_eq!(plain["payload"]["subagent_type"], leaning["payload"]["subagent_type"]);
        assert_eq!(plain["economics"], leaning["economics"]);
    }

    #[test]
    fn a_clean_purpose_a_hat_role_and_other_kinds_carry_no_purpose_leaning() {
        let tmp = tempfile::tempdir().unwrap();
        let root = repo(&tmp, MODELS);
        let clean = prep(&root, "reviewer", None, Some("Plan-step hat wave over docs/history/x/plan.md"));
        assert!(clean.get("purpose_leaning").is_none());
        assert!(last_record(&root).get("purpose_leaning").is_none());
        let hat = prep(&root, "reviewer", Some("hat-risks"), Some(&leaning()));
        assert!(hat.get("purpose_leaning").is_none(), "{hat}");
        assert!(last_record(&root).get("purpose_leaning").is_none());
        let gather = prep(&root, "gather", None, Some(&leaning()));
        assert!(gather.get("purpose_leaning").is_none());
        let empty = prep(&root, "advisor", None, Some("   "));
        assert!(empty.get("purpose_leaning").is_none());
    }

    #[test]
    fn the_brief_file_leaning_refusal_is_unchanged() {
        let text = format!("# Brief\n\n{} option A.\n", LEANING_VERDICT_STEMS[0]);
        let refusal = lint_brief(&text).unwrap_err();
        assert_eq!(refusal["reason"], json!("brief_leaning_language"));
        assert_eq!(refusal["phrase"], json!(LEANING_VERDICT_STEMS[0]));
        assert_eq!(lint_leaning_stems(&text).unwrap_err(), refusal);
        assert!(lint_leaning_stems("Which option fits the constraints?").is_ok());
    }
}
