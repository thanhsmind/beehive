// bee hook stage-tools — advisory tool gating based on current stage policy (D4, D12)

use crate::hooks::adapter::{read_hook_context, HookContext};
use crate::hooks::write_guard::{
    is_gated_phase, is_known_phase, read_state, resolve_write_record, Emit, RecordResolution,
};
use crate::hooks::Outcome;
use crate::state::hook_enabled;
use serde_json::{json, Value};
use std::io::Write;
use std::process::ExitCode;

pub const HOOK_NAME: &str = "stage-tools";

pub(crate) const READ_ONLY_TOOLS: [&str; 2] = ["read", "bash"];
pub(crate) const BASE_TOOL_SET: [&str; 10] = [
    "read", "bash", "edit", "write", "find", "grep", "ls", "powershell", "codemode", "tool_search",
];
pub(crate) const FULL_TOOL_SET: [&str; 14] = [
    "read", "bash", "edit", "write", "find", "grep", "ls", "powershell", "codemode", "tool_search",
    "bee_dispatch", "bee_advisor", "bee_steer", "verdict",
];
pub(crate) const LEADER_TOOL_SET: [&str; 11] = [
    "read", "bash", "find", "grep", "ls", "powershell", "codemode", "tool_search", "bee_dispatch",
    "bee_advisor", "bee_steer",
];
pub(crate) const GATED_TOOL_SET: [&str; 3] = ["read", "bash", "bee_advisor"];

pub fn run(argv: &[String], stdin: &str) -> Outcome {
    let argv = argv.to_vec();
    let stdin = stdin.to_string();
    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let ctx = read_hook_context(HOOK_NAME, &argv, &stdin);
        run_inner(&ctx)
    }));
    match res {
        Ok(code) => Outcome::Done(code),
        Err(_) => Outcome::Done(ExitCode::SUCCESS), // advisory hooks fail open cleanly
    }
}

/// The whole phase-to-tools rule, in one place.
///
/// The tool gate keeps no phase list of its own. It asks the write guard, which
/// is the authority on when a write is allowed, and the guard sorts phases into
/// four groups (`write_guard/checks.rs`):
///
/// - `exploring` and `planning` — gated: source writes are refused until the
///   execution gate is approved (`is_gated_phase`). Narrow.
/// - `idle` and `compounding-complete` — terminal: writes are refused OUTSIDE
///   `.bee/`, `docs/`, `plans/` and `AGENTS.md` while `guards.idle_gate` is on
///   (`is_terminal_phase`, `GATE_ALLOWED_PREFIXES_INTAKE`). PARTIAL, and the
///   tool list cannot say "only under these paths". We keep the write tools, so
///   the docs-lane edit the guard allows here still works; a source write gets
///   the guard's own named intake refusal, which carries its remedy. The
///   opposite choice — narrowing — would block a write the guard permits.
/// - any phase the guard does not recognize — every write is refused outright
///   (`is_known_phase`). Narrow: a typo or a phase from a newer bee must not
///   hand the model tools whose every call the guard will deny.
/// - everything else (`swarming`, `reviewing`, `scribing`, `compounding`,
///   `grooming`) — open.
///
/// A second hand-kept list here once named only the four open phases and
/// drifted from the guard, which cost `grooming` its write tools.
pub(crate) fn allowed_tools_for(
    phase: &str,
    gate_approved: bool,
    lane: Option<&str>,
    worker: bool,
    harness_workflow: bool,
) -> &'static [&'static str] {
    let full: &'static [&'static str] = if harness_workflow { &FULL_TOOL_SET } else { &BASE_TOOL_SET };
    if harness_workflow && worker {
        return full;
    }
    if !gate_approved {
        let phase = Value::String(phase.to_string());
        if is_gated_phase(&phase) {
            return if harness_workflow { &GATED_TOOL_SET } else { &READ_ONLY_TOOLS };
        }
        if !is_known_phase(&phase) {
            return &READ_ONLY_TOOLS;
        }
        return full;
    }
    if harness_workflow
        && phase == "swarming"
        && matches!(lane, Some("small" | "standard" | "high-risk"))
    {
        return &LEADER_TOOL_SET;
    }
    full
}

fn run_inner(ctx: &HookContext) -> ExitCode {
    let Some(verdict) = build_verdict(ctx) else {
        return ExitCode::SUCCESS;
    };
    let stdout = verdict.to_string();
    let _ = std::io::stdout().write_all(stdout.as_bytes());
    ExitCode::SUCCESS
}

/// `None` means "stay silent and fail open" — the hook is advisory, so every
/// missing precondition ends the run without a verdict and without an error.
fn build_verdict(ctx: &HookContext) -> Option<Value> {
    let root_pb = ctx.root.as_ref()?;
    if !crate::hooks::adapter::bee_installed(root_pb) {
        return None;
    }
    if !hook_enabled(root_pb, HOOK_NAME) {
        return None;
    }

    let store_root_pb = ctx.store_root.clone().unwrap_or_else(|| root_pb.clone());
    let control_root_pb = ctx.control_root.clone().unwrap_or_else(|| store_root_pb.clone());
    let control_root = control_root_pb.to_string_lossy().into_owned();

    let state = read_state(&store_root_pb).ok()?;

    let session_id = ctx.payload.get("session_id").and_then(Value::as_str);
    let mut emit = Emit::default();

    let record = match resolve_write_record(&control_root, &state, session_id, &mut emit) {
        Ok(RecordResolution::Ok { record, .. }) => record,
        _ => state,
    };

    let phase = match record.get("phase") {
        Some(Value::String(s)) if !s.trim().is_empty() => s.trim(),
        _ => "idle",
    };

    let gate_approved = matches!(
        record.get("approved_gates").and_then(|g| g.get("execution")),
        Some(Value::Bool(true))
    );
    let lane = record
        .get("route")
        .and_then(|r| r.get("lane"))
        .and_then(Value::as_str);
    let harness_workflow = crate::state::read_config_raw(&store_root_pb).get("pi_harness_workflow")
        != Some(&Value::Bool(false));
    let worker = crate::hooks::herding_worker_marker_set();
    let allowed = allowed_tools_for(phase, gate_approved, lane, worker, harness_workflow);
    let leads = allowed == LEADER_TOOL_SET;
    let full: &'static [&'static str] = if harness_workflow { &FULL_TOOL_SET } else { &BASE_TOOL_SET };
    let execution_is_open = allowed == full;
    let allowed_tools: Vec<String> = allowed.iter().map(|s| s.to_string()).collect();

    let stage_name = phase;
    let user_sentence = if execution_is_open {
        format!("bee stage gate: full tool set active for stage \"{stage_name}\".")
    } else if leads {
        format!(
            "bee stage gate: leader tools for stage \"{stage_name}\": edit and write removed, start workers with bee_dispatch. Use /bee-tools-reopen to restore all tools."
        )
    } else {
        format!(
            "bee stage gate: active tools narrowed for stage \"{stage_name}\" (allowed: {}). Use /bee-tools-reopen to restore all tools.",
            allowed_tools.join(", ")
        )
    };

    let model_sentence = if execution_is_open {
        format!("Notice: Full tool set is available for bee stage \"{stage_name}\".")
    } else if leads {
        format!(
            "Notice: You lead bee stage \"{stage_name}\": edit and write are removed. Dispatch each cell to a worker with bee_dispatch; do not write source inline or fall back to bash redirection. If you require these tools, ask the user to run /bee-tools-reopen."
        )
    } else {
        format!(
            "Notice: Tools narrowed by bee stage policy for stage \"{stage_name}\": off-stage tools removed. Do not attempt to use them or fall back to bash redirection. If you require these tools, ask the user to run /bee-tools-reopen."
        )
    };

    Some(json!({
        "stage": stage_name,
        "stage_name": stage_name,
        "allowed_tools": allowed_tools,
        "user_message": user_sentence,
        "user_notice": user_sentence,
        "model_message": model_sentence,
        "model_notice": model_sentence,
    }))
}
