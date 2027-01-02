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

fn claude_sessions_armed() -> bool {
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
            format!("- (prior worker) deviation: {}", one_line(Some(&deviation), usize::MAX)),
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
        let verdict = tpl(vget(&consult, "verdict"));
        let checks = match vget(&consult, "checks") {
            Some(checks) if verdict == "NEEDS_REVISION" && truthy(checks) => {
                format!("; checks {checks}")
            }
            _ => String::new(),
        };
        events.push((
            at_of(&consult, "recorded_at"),
            format!("- {judge} consult: {verdict}{pointer}{checks}"),
        ));
    }

    for dissent in arr("dissent") {
        let said = |key: &str| one_line(vget(&dissent, key), usize::MAX);
        let mut line = format!("- dissent: {} — alternative: {}", said("claim"), said("alternative"));
        if !said("verdict").is_empty() {
            line.push_str(&format!(
                " — Leader answered {}: {}",
                said("verdict"),
                said("verdict_reason")
            ));
        }
        events.push((at_of(&dissent, "recorded_at"), line));
    }

    if let Some(report) = vget(&trace, "report").filter(|report| is_plain_object(report)) {
        events.push((at_of(&trace, "capped_at"), format!("- (prior worker) report: {report}")));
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
        let plan = format!("docs/history/{work}/plan.md");
        for entry in &entries {
            let path = tpl(vget(entry, "path"));
            let path = path.split(" + ").filter(|part| *part != plan).collect::<Vec<_>>().join(" + ");
            if path.is_empty() || read_first.contains(&path) {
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
            "Principles of this cell's class (machine-assembled):\n- Principles{class}"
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

pub(crate) fn reviewer_default_expertise_block(root: &Path, worktree_root: &str) -> Option<String> {
    let guide = review_guide_path(root, worktree_root)?;
    let entries = parse_expertise(REVIEWER_DEFAULT_EXPERTISE).ok()?;
    let lines: Vec<String> = entries
        .iter()
        .map(|e| format!("- {guide} — {}. Read it to {}.", e.purpose, e.read_to))
        .collect();
    Some(lines.join("\n"))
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
            "{}\nORIGINAL REQUEST (verbatim):\n{}\n{}",
            crate::verbs::intent_group::PRECOMPACT_HEADER,
            super::owner_request::redact(&request),
            crate::verbs::intent_group::PRECOMPACT_FOOTER,
        ),
        None => String::new(),
    }
}

/// provenance: dispatch-prepare.mjs cellPromptBody / promptBodyFor.
const UPSTREAM_ITEM_LIMIT: usize = 300;
const UPSTREAM_UNNAMED_LIMIT: usize = 6;
const UPSTREAM_LEAD: &str = "A record at the commit of each source, no order: check a named red one time before you act, repair it only inside your files, else report it.";
const CONSULT_WORDS: [&str; 2] = ["advisor consult", "advisor-consult"];
const HAND_WORDS: [&str; 3] = ["for", "to", "by"];
const BETWEEN_WORDS: [&str; 4] = ["a", "an", "the", "cell"];
const OWNER_VERBS: [&str; 8] = ["runs", "owns", "renders", "repairs", "fixes", "handles", "owes", "does"];
const HARD_WORDS: [&str; 26] = [
    "red", "fail", "fails", "failed", "failing", "failure", "failures", "broken", "block", "blocks",
    "blocked", "blocking", "blocker", "blockers", "gate", "gates", "gated", "unsafe", "safety",
    "security", "secret", "secrets", "error", "errors", "danger", "dangerous",
];

enum Receiver {
    ThisCell,
    Nobody,
    Leader,
    OtherCell,
}

fn stored_cell_ids(root: &Path) -> HashSet<String> {
    let mut dirs = vec![cells_dir(root)];
    if let Ok(entries) = std::fs::read_dir(cells_dir(root).join(ARCHIVE_DIR_NAME)) {
        dirs.extend(entries.flatten().map(|entry| entry.path()));
    }
    dirs.iter()
        .filter_map(|dir| std::fs::read_dir(dir).ok())
        .flat_map(|entries| entries.flatten())
        .filter_map(|entry| {
            entry.file_name().to_str()?.strip_suffix(".json").map(str::to_string)
        })
        .collect()
}

fn named_words<'a>(text: &'a str, joiners: &'a str) -> impl Iterator<Item = &'a str> {
    text.split(move |c: char| !(c.is_ascii_alphanumeric() || joiners.contains(c)))
        .map(|word| word.trim_end_matches(['.', '-']))
        .filter(|word| !word.is_empty())
}

fn receiver_of(text: &str, cell: &Value, source: &str, known: &HashSet<String>) -> Receiver {
    let this = tpl(vget(cell, "id"));
    let files: Vec<&str> = match vget(cell, "files") {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(Value::as_str)
            .filter(|file| !file.contains(['*', '?', '[', '{']))
            .collect(),
        _ => Vec::new(),
    };
    if named_words(text, "._-").any(|word| word == this)
        || named_words(text, "._-/").any(|word| files.contains(&word))
    {
        return Receiver::ThisCell;
    }
    handed_to(text, source, known)
}

fn one_of(word: &str, list: &[&str]) -> bool {
    list.iter().any(|entry| word.eq_ignore_ascii_case(entry))
}

fn handed_to(text: &str, source: &str, known: &HashSet<String>) -> Receiver {
    let words: Vec<&str> = named_words(text, "._-").collect();
    for (at, word) in words.iter().enumerate() {
        let leader = word.eq_ignore_ascii_case("leader");
        if !leader && !(*word != source && word.contains('-') && known.contains(*word)) {
            continue;
        }
        let mut before = at;
        let mut after_cell = false;
        while before > 0 && one_of(words[before - 1], &BETWEEN_WORDS) {
            after_cell |= words[before - 1].eq_ignore_ascii_case("cell");
            before -= 1;
        }
        let after_hand_word = before > 0 && one_of(words[before - 1], &HAND_WORDS);
        let before_verb = words.get(at + 1).is_some_and(|next| one_of(next, &OWNER_VERBS))
            && !words.get(at + 2).is_some_and(|next| next.eq_ignore_ascii_case("not"));
        if after_cell || after_hand_word || before_verb {
            return if leader { Receiver::Leader } else { Receiver::OtherCell };
        }
    }
    Receiver::Nobody
}

fn hard_fact(text: &str) -> bool {
    named_words(text, "_-")
        .filter(|word| !word.eq_ignore_ascii_case("red-first"))
        .flat_map(|word| word.split('-'))
        .any(|part| one_of(part, &HARD_WORDS))
}

fn report_texts(report: &Value, key: &str) -> Vec<String> {
    let items = match vget(report, key) {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(items)) => items.clone(),
        Some(other) => vec![other.clone()],
    };
    items
        .iter()
        .map(|item| match item {
            Value::String(_) => one_line(Some(item), usize::MAX),
            other => other.to_string(),
        })
        .filter(|text| !text.is_empty())
        .collect()
}

fn left_open_lines(
    report: &Value,
    cell: &Value,
    source: &str,
    known: &HashSet<String>,
    deviations: &[String],
) -> (Vec<String>, bool) {
    let mut seen = HashSet::new();
    let (mut stopped, mut mine) = (Vec::new(), Vec::new());
    let (mut hard, mut unnamed) = (Vec::new(), Vec::new());
    let mut elsewhere = 0;
    let mut in_deviations = false;
    for (key, kind) in [("stopped", "stopped"), ("skipped", "skipped"), ("unknowns", "unknown")] {
        for text in report_texts(report, key) {
            if !seen.insert(text.clone()) {
                continue;
            }
            if deviations.iter().any(|deviation| deviation.contains(&text)) {
                in_deviations = true;
                continue;
            }
            let is_hard = hard_fact(&text);
            let receiver = receiver_of(&text, cell, source, known);
            if key == "skipped"
                && !is_hard
                && matches!(receiver, Receiver::Nobody)
                && text.split_once(" — ").is_some_and(|(head, _)| one_of(head, &CONSULT_WORDS))
            {
                continue;
            }
            let label = match receiver {
                Receiver::ThisCell => ", for this cell",
                Receiver::Leader if is_hard || key == "stopped" => ", for the leader",
                Receiver::OtherCell if is_hard || key == "stopped" => ", for another cell",
                _ => "",
            };
            let limit = if is_hard { usize::MAX } else { UPSTREAM_ITEM_LIMIT };
            let line = format!("  - {kind}{label}: {}", one_line(Some(&Value::String(text)), limit));
            if key == "stopped" {
                stopped.push(line);
            } else if matches!(receiver, Receiver::ThisCell) {
                mine.push(line);
            } else if is_hard {
                hard.push(line);
            } else if matches!(receiver, Receiver::Nobody) {
                unnamed.push(line);
            } else {
                elsewhere += 1;
            }
        }
    }
    let full_report = format!("bee cells show --id {source}");
    let more = unnamed.len().saturating_sub(UPSTREAM_UNNAMED_LIMIT);
    unnamed.truncate(UPSTREAM_UNNAMED_LIMIT);
    let mut lines = stopped;
    lines.append(&mut mine);
    lines.append(&mut hard);
    lines.append(&mut unnamed);
    let shown = !lines.is_empty() || in_deviations;
    if more > 0 {
        lines.push(format!("  - +{more} more with no receiver named: {full_report}"));
    }
    if elsewhere > 0 {
        lines.push(format!(
            "  - {elsewhere} item(s) for the leader or another cell not shown: {full_report}"
        ));
    }
    (lines, shown)
}

pub(crate) fn upstream_lines(root: &Path, cell: &Value) -> Vec<String> {
    let deps = match vget(cell, "deps") {
        Some(Value::Array(items)) => items.clone(),
        _ => Vec::new(),
    };
    let mut lines = Vec::new();
    let mut any_left_open = false;
    let stored = std::cell::LazyCell::new(|| stored_cell_ids(root));
    for dep in deps {
        let Value::String(id) = dep else { continue };
        let loaded = read_cell(root, &id).ok().flatten().filter(is_plain_object);
        let Some(loaded) = loaded else {
            lines.push(if stored.contains(&id) {
                format!("- {id} — unreadable: its cell file cannot be read, so nothing is known")
            } else {
                format!("- {id} — absent: no cell file has this id")
            });
            continue;
        };
        let status = tpl(vget(&loaded, "status"));
        if status != "capped" {
            lines.push(format!("- {id} — not capped (status {status}): nothing is handed over yet"));
            continue;
        }
        let report = vget(&loaded, "trace").and_then(|t| vget(t, "report")).filter(|r| is_plain_object(r));
        let Some(report) = report else {
            lines.push(format!(
                "- {id} — capped with no stored report: nothing is known, which is not a pass"
            ));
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
        let unanswered = ["skipped", "unknowns"]
            .iter()
            .all(|key| matches!(vget(report, key), None | Some(Value::Null)));
        let no_answer = if unanswered { "; open items: no answer" } else { "" };
        let from_branch = vget(&loaded, "trace")
            .and_then(|t| vget(t, "files_source"))
            .and_then(|record| vget(record, "source"))
            .and_then(Value::as_str)
            .is_some_and(|origin| origin.starts_with("branch diff"));
        let not_sure = if from_branch { " (branch diff, not sure)" } else { "" };
        lines.push(format!(
            "- {id} — {}: outcome {}; commit {}; files {listed}{not_sure}{no_answer}",
            one_line(vget(&loaded, "title"), usize::MAX),
            one_line(vget(report, "outcome"), usize::MAX),
            one_line(vget(report, "commit"), usize::MAX),
        ));
        let mut deviations = Vec::new();
        if let Some(Value::Array(items)) = vget(report, "deviations") {
            for item in items {
                let text = one_line(Some(item), UPSTREAM_ITEM_LIMIT);
                if !text.trim_end_matches('.').eq_ignore_ascii_case("followed the plan") {
                    lines.push(format!("  - deviation: {text}"));
                    deviations.push(text);
                }
            }
        }
        let (left_open, shown) = left_open_lines(report, cell, &id, &stored, &deviations);
        any_left_open |= shown;
        lines.extend(left_open);
    }
    if any_left_open {
        lines.insert(0, UPSTREAM_LEAD.to_string());
    }
    lines
}

fn execute_contract(root: &Path, worktree_root: &str, control_root: &str, runtime: &str) -> String {
    const SKILL: &str = "bee-swarming";
    const FILE: &str = "references/execute.md";
    let (own, other) = if matches!(runtime, "codex" | "pi" | "agy") {
        (".agents/skills", ".claude/skills")
    } else {
        (".claude/skills", ".agents/skills")
    };
    let skill_roots = ["skills", own, other];
    let find = |tree: &Path| crate::verbs::status_full::skill_file_ref(tree, SKILL, FILE, &skill_roots);
    let tree = if worktree_root.is_empty() { root } else { Path::new(worktree_root) };
    if let Some(rel) = find(tree) {
        return rel;
    }
    if !worktree_root.is_empty() {
        let control = if control_root.is_empty() { root } else { Path::new(control_root) };
        if let Some(rel) = find(control) {
            return control.join(rel).display().to_string();
        }
    }
    format!("skill {SKILL}: {FILE} — load {SKILL} with skill_get and open this file under its local.path; when that does not open it, go on from this prompt")
}

fn review_guide_path(root: &Path, worktree_root: &str) -> Option<&'static str> {
    const SOURCE: &str = "expertise/review.md";
    const INSTALLED: &str = ".bee/expertise/review.md";
    let tree = if worktree_root.is_empty() { root } else { Path::new(worktree_root) };
    if tree.join("packages/bee/AGENTS.block.md").is_file() && tree.join(SOURCE).is_file() {
        return Some(SOURCE);
    }
    (tree.join(INSTALLED).is_file() || root.join(INSTALLED).is_file()).then_some(INSTALLED)
}

fn chosen_quotes(cell: &Value) -> Vec<String> {
    match vget(cell, "must_haves").and_then(|must| vget(must, "owner_words")) {
        Some(Value::Array(items)) => items.iter().filter_map(Value::as_str).map(str::to_string).collect(),
        _ => Vec::new(),
    }
}

fn prompt_cell(cell: &Value) -> Value {
    let mut cell = cell.clone();
    if let Value::Object(map) = &mut cell {
        for key in ["trace", "status", "tester_rule", "check_rule", "created_at", "updated_at"] {
            map.shift_remove(key);
        }
        if let Some(Value::Object(must)) = map.get_mut("must_haves") {
            must.shift_remove("owner_words");
        }
    }
    drop_empty(&mut cell);
    cell
}

fn drop_empty(value: &mut Value) {
    let empty = |item: &Value| match item {
        Value::Null => true,
        Value::String(text) => text.is_empty(),
        Value::Array(items) => items.is_empty(),
        Value::Object(map) => map.is_empty(),
        _ => false,
    };
    match value {
        Value::Array(items) => items.iter_mut().for_each(drop_empty),
        Value::Object(map) => {
            map.values_mut().for_each(drop_empty);
            map.retain(|_, item| !empty(item));
        }
        _ => {}
    }
}

pub(crate) fn prompt_body_for(
    root: &Path,
    runtime: &str,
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
        let worktree_root = worktree_location.map_or("", |(worktree_root, _)| worktree_root);
        let review_guide = review_guide_path(root, worktree_root).unwrap_or(
            ".bee/expertise/review.md (not found here; use the lens and the brief)",
        );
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
                ("review_guide", review_guide),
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
    let execute_contract = execute_contract(root, worktree_root, control_root, runtime);
    let owner_words = crate::verbs::session_learning::owner_words(root, &tpl(vget(cell, "feature")))
        .map_or_else(String::new, |(block, _)| block);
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
    let feature_page = super::feature_page::page_for(bundle_root, cell).unwrap_or_default();
    let cell_json = jsjson::stringify_pretty(&prompt_cell(cell));
    let feature = tpl(vget(cell, "feature"));
    let cell_id = tpl(vget(cell, "id"));
    // The cell's OWN feature keys the anchor read, then the active feature,
    // then nothing — never the `default` key.
    let anchor = crate::verbs::intent_group::dispatch_anchor(
        root,
        if feature.is_empty() { None } else { Some(&feature) },
    );
    let original_request = super::owner_request::block(
        anchor.as_ref().map(|(anchor, path)| (anchor, path.as_path())),
        &chosen_quotes(cell),
    );
    let native_bookkeeping = if is_herding { "" } else { "1" };
    let herding = if is_herding { "1" } else { "" };
    let native_worktree_check = if !is_herding && !worktree_root.is_empty() { "1" } else { "" };
    let test_cell = vget(cell, "role")
        .and_then(Value::as_str)
        .is_some_and(|role| role.trim().eq_ignore_ascii_case("test"));
    let (role_build, role_test) = if test_cell { ("", "1") } else { ("1", "") };
    let (upstream, upstream_after_risks) =
        if test_cell { ("", upstream.as_str()) } else { (upstream.as_str(), "") };
    let knowledge_rules = if is_herding {
        knowledge::KNOWLEDGE_RULES
            .iter()
            .map(|rule| format!("  - {rule}"))
            .collect::<Vec<_>>()
            .join("\n")
    } else {
        String::new()
    };
    Ok(render(
        &template,
        &[
            ("worker", worker.unwrap_or("undefined")),
            ("cell_id", &cell_id),
            ("feature", &feature),
            ("cell_json", &cell_json),
            ("owner_words", &owner_words),
            ("learned_context", &learned),
            ("principles", principles),
            ("expertise", expertise.unwrap_or("")),
            ("prior_rounds", &prior),
            ("upstream", upstream),
            ("upstream_after_risks", upstream_after_risks),
            ("feature_page", &feature_page),
            ("worktree_root", worktree_root),
            ("control_root", control_root),
            ("original_request", &original_request),
            ("native_bookkeeping", native_bookkeeping),
            ("herding", herding),
            ("native_worktree_check", native_worktree_check),
            ("knowledge_rules", &knowledge_rules),
            ("role_build", role_build),
            ("role_test", role_test),
            ("execute_contract", &execute_contract),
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

fn plan_changed_of_cell(root: &Path, cell: &Value) -> Option<String> {
    let feature = cell.get("feature").and_then(Value::as_str)?;
    crate::verbs::state_group::plan_changed_refusal(root, feature)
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
        if let Some(why) = plan_changed_of_cell(root, &loaded) {
            let mut r = Map::new();
            r.insert("ok".into(), Value::Bool(false));
            r.insert("type".into(), Value::String("refused".into()));
            r.insert("reason".into(), Value::String("plan_changed_after_approval".into()));
            r.insert("code".into(), Value::String("PLAN_CHANGED_AFTER_APPROVAL".into()));
            r.insert("cell".into(), Value::String(cell_id.to_string()));
            r.insert("fix".into(), Value::String(why));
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

    let default_reviewer_expertise = if kind == "reviewer"
        && (expertise.is_none() || expertise.is_some_and(|e| e.trim().is_empty()))
        && (brief.is_none() || brief.is_some_and(|b| b.trim().is_empty()))
    {
        let worktree_root = worktree_location.as_ref().map_or("", |(w, _)| w.as_str());
        reviewer_default_expertise_block(root, worktree_root)
    } else {
        None
    };
    let expertise = expertise.filter(|e| !e.trim().is_empty()).or(default_reviewer_expertise.as_deref());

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
        runtime,
        kind,
        cell.as_ref(),
        resolved_worker.as_deref(),
        worktree_location.as_ref().map(|(w, c)| (w.as_str(), c.as_str())),
        expertise,
        brief,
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
    if let Some(why) = read_cell(root, cell_id).ok().flatten().and_then(|c| plan_changed_of_cell(root, &c)) {
        return Ok(Err(why));
    }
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

// ═══ tests — the explicit --role override (T012a / 8ff6e79e) ══════════════

// ═══ tests — reviewer default expertise (.bee/expertise/review.md) ═════════

// ═══ tests — the detached-delivery instruction (pi-result-mailbox D6) ══════


// ═══ tests — pi native stage driver (pi-native-stage-driver pnsd-3) ════════

#[cfg(test)]
mod worker_prompt_tests {
    use super::*;
    use serde_json::json;

    fn rendered(role: &str) -> String {
        let dir = tempfile::tempdir().unwrap();
        let cells = dir.path().join(".bee").join("cells");
        std::fs::create_dir_all(&cells).unwrap();
        let dep = json!({
            "id": "up-1",
            "feature": "demo",
            "title": "Upstream work",
            "status": "capped",
            "trace": {"report": {"outcome": "built", "commit": "abc", "files": []}}
        });
        std::fs::write(cells.join("up-1.json"), dep.to_string()).unwrap();
        let cell = json!({"id": "demo-2", "feature": "demo", "role": role, "deps": ["up-1"]});
        prompt_body_for(
            dir.path(), "claude", "cell", Some(&cell), Some("w"), None, None, None, None, None,
            None, false, None,
        )
        .ok()
        .unwrap()
        .unwrap()
    }

    #[test]
    fn feature_page_implementer_prompt_holds_the_small_scope_rule_and_the_cell_run() {
        let prompt = rendered("code");
        assert!(prompt.contains("smallest scope that keeps the condition that causes the fault"));
        assert!(prompt.contains("bee test --cell demo-2"));
        assert!(prompt.find("Upstream cells").unwrap() < prompt.find("Implementer:").unwrap());
    }

    #[test]
    fn worker_prompt_keeps_the_prior_round_and_drops_the_trace_and_the_advisor() {
        let dir = tempfile::tempdir().unwrap();
        let cell = json!({
            "id": "demo-3", "feature": "demo", "status": "claimed", "deps": [],
            "must_haves": {"owner_words": ["not stored"]},
            "trace": {
                "claimed_at": "2027-01-01T00:00:00Z",
                "dissent": [{"claim": "wrong seam", "alternative": "other seam", "verdict": "reject", "verdict_reason": "keep it"}]
            }
        });
        let prompt = prompt_body_for(
            dir.path(), "claude", "cell", Some(&cell), Some("w"), None, None, None, None, None,
            None, false, None,
        )
        .ok()
        .unwrap()
        .unwrap();
        assert!(prompt.contains("none is stored for this feature"));
        assert!(prompt.contains("wrong seam — alternative: other seam — Leader answered reject: keep it"));
        for gone in ["claimed_at", "not stored", "Advisor", "advisor"] {
            assert!(!prompt.contains(gone), "{gone}");
        }
    }

    #[test]
    fn feature_page_tester_prompt_puts_the_risk_list_before_the_upstream_reports() {
        let prompt = rendered("test");
        let risks = prompt.find("risk list").unwrap();
        assert!(risks < prompt.find("Upstream cells").unwrap());
        assert_eq!(prompt.matches("Upstream cells").count(), 1);
    }
}
