// hooks — `bee hook <name>` subcommands. Each hook's stdin/stdout/exit
// contract is fixed by hooks.json wiring.
//
// stdin is read ONCE here and handed to the hook impl. A hook that meets an
// edge it cannot decide returns `Outcome::Delegate`, which means UNDECIDABLE:
// `emit_undecidable` below resolves it the only way a hook may — fail OPEN
// (exit 0, the tool call proceeds) with a VISIBLE diagnostic on stderr.
// Failing closed on infrastructure would let a hook bug block every tool call
// in a session; failing open silently would let a guard stop guarding
// without anyone noticing. Loud and open is the only safe pair.

pub mod activity;
pub mod adapter;
pub mod agy_belt;
pub mod chain_nudge;
pub mod cli_shape;
pub mod codex_subagent_audit;
pub mod combined;
pub mod compaction;
pub mod model_guard;
pub mod prompt_context;
pub mod session_close;
pub mod session_init;
pub mod session_preamble;
pub(crate) mod session_role;
pub mod state_sync;
pub mod tools_logger;
pub mod stage_tools;
pub mod supply_chain;
pub mod worker_guard;
pub mod write_guard;

use std::ffi::OsString;
use std::process::ExitCode;

pub enum Outcome {
    Done(ExitCode),
    /// This hook cannot decide the payload it was given. Native code must have
    /// produced NO output before returning this; `emit_undecidable` then fails
    /// open, loudly. (Named `Delegate` for its whole history — kept so the
    /// hundreds of sites that return it keep reading the same, and because
    /// "delegate" still describes what happens: the decision is handed back to
    /// the host, which is now the only place left to hand it.)
    Delegate,
}

fn read_stdin_once() -> Vec<u8> {
    use std::io::Read;
    let mut buf = Vec::new();
    let _ = std::io::stdin().read_to_end(&mut buf);
    buf
}

/// A hook that cannot decide fails OPEN and SAYS SO.
///
/// The two possible choices are both worse if taken silently: a non-zero
/// exit on a PreToolUse hook BLOCKS the tool call (a guard bug would freeze a
/// whole session), and a silent exit 0 lets a guard stop guarding with
/// nothing in the transcript to show for it. So: exit 0, with one line on
/// stderr naming the hook and the payload shape it could not decide. Same
/// posture the rendered hook commands take when the binary is missing
/// (`bee: hook binary missing`) — visible fail-open, spec R2.
///
/// `BEE_HOOK_NO_DELEGATE` stays: it is the test tripwire that proves a hook ran
/// NATIVE, and it turns this arm into a loud exit 42 that no fixture can
/// mistake for success.
fn emit_undecidable(name: &str) -> Reply {
    let (stderr, code) = if std::env::var_os("BEE_HOOK_NO_DELEGATE").is_some() {
        (format!("bee(rs): hook {name} UNDECIDABLE (BEE_HOOK_NO_DELEGATE tripwire)\n"), 42)
    } else {
        (
            format!("bee: hook {name} could not decide this payload — allowing the operation (fail-open).          The guard did NOT run on it.\n"),
            0,
        )
    };
    Reply { stdout: String::new(), stderr, code }
}

#[derive(Default)]
pub(crate) struct Reply {
    pub(crate) stdout: String,
    pub(crate) stderr: String,
    pub(crate) code: u8,
}

fn print_reply(reply: &Reply) -> ExitCode {
    use std::io::Write;
    let _ = std::io::stdout().write_all(reply.stdout.as_bytes());
    let _ = std::io::stderr().write_all(reply.stderr.as_bytes());
    ExitCode::from(reply.code)
}

pub(crate) fn deliver(reply: Result<Reply, ()>) -> Outcome {
    match reply {
        Ok(reply) => Outcome::Done(print_reply(&reply)),
        Err(()) => Outcome::Delegate,
    }
}

pub(crate) fn installed_hook_names(repo_root: &std::path::Path) -> Vec<String> {
    let bin = repo_root.join(".bee").join("bin");
    ["bee", "bee.exe"]
        .iter()
        .find_map(|name| {
            std::process::Command::new(bin.join(name))
                .args(["hook", "--help"])
                .stdin(std::process::Stdio::null())
                .output()
                .ok()
        })
        .map(|out| {
            String::from_utf8_lossy(&out.stdout).lines().map(|line| line.trim().to_string()).collect()
        })
        .unwrap_or_default()
}

/// The hook names `bee hook <name>` dispatches to. Kept as one list so the
/// usage line and the dispatch match arm can never drift apart silently —
/// add a hook to both, or the usage line lies.
const HOOK_NAMES: [&str; 16] = [
    "pre-tool",
    "post-tool",
    "tools-logger",
    "activity",
    "agy-belt",
    "codex-subagent-audit",
    "chain-nudge",
    "state-sync",
    "prompt-context",
    "session-init",
    "session-close",
    "model-guard",
    "write-guard",
    "stage-tools",
    "worker-guard",
    "supply-chain",
];

/// The herded-worker marker (herding/run.rs D2): set and non-empty means
/// this process runs inside a pane `bee herding run` opened.
pub(crate) fn herding_worker_marker_set() -> bool {
    std::env::var(MARKER_VAR).is_ok_and(|v| !v.is_empty())
}

pub(crate) const MARKER_VAR: &str = "BEE_HERDING_WORKER";
pub(crate) const HELD_MARKER_VAR: &str = "BEE_HERDING_WORKER_HELD";

fn take_back_held_marker() {
    if !std::env::var_os(MARKER_VAR).is_some_and(|marker| marker.is_empty()) {
        return;
    }
    let Some(held) = std::env::var_os(HELD_MARKER_VAR).filter(|held| !held.is_empty()) else {
        return;
    };
    // SAFETY: a `bee hook pre-tool` or `post-tool` process has one thread here; the part threads start later, in combined::run.
    unsafe {
        std::env::set_var(MARKER_VAR, held);
        std::env::remove_var(HELD_MARKER_VAR);
    }
}

/// herding-activity-hook D1, as one testable predicate: under the marker,
/// which hook names still exit 0 before stdin is read? Every one of them
/// except `activity` — including names this build does not know, because an
/// unknown name in a herded pane is still a hook invocation the pane must
/// not answer.
pub(crate) const PEER_BOOT: &str = include_str!("../../../../../bee/prompts/peer-boot.md");

pub(crate) fn thin_peer_switch_on(cfg: &serde_json::Value) -> bool {
    cfg.pointer("/dispatch/thin_peer_boot").and_then(serde_json::Value::as_bool) != Some(false)
}

pub(crate) fn thin_peer_boot(root: &std::path::Path) -> bool {
    herding_worker_marker_set()
        && thin_peer_switch_on(&serde_json::Value::Object(crate::state::read_config_raw(
            &session_init::control_root_for(root),
        )))
}

fn thin_peer_hook_open(name: &str) -> bool {
    name == "session-init"
        && std::env::current_dir()
            .ok()
            .and_then(|cwd| adapter::resolve_roots(&cwd).work_root)
            .is_some_and(|root| thin_peer_boot(&root))
}

fn marker_short_circuits(name: &str) -> bool {
    name != "activity"
        && name != "worker-guard"
        && name != "write-guard"
        && name != "agy-belt"
        && name != "supply-chain"
}

fn print_hook_usage() {
    println!("usage: bee hook <name> [args...]");
    println!();
    println!("hooks:");
    for hook_name in HOOK_NAMES {
        println!("  {hook_name}");
    }
}

/// Dispatch `bee hook <name> [args...]`. Returns None when argv is not a
/// hook invocation at all.
pub fn try_native(args: &[OsString]) -> Option<ExitCode> {
    try_native_with(args, &mut read_stdin_once)
}

pub(crate) fn try_native_with(
    args: &[OsString],
    read_stdin: &mut dyn FnMut() -> Vec<u8>,
) -> Option<ExitCode> {
    if args.first()?.to_str()? != "hook" {
        return None;
    }
    let name = args.get(1).and_then(|a| a.to_str()).unwrap_or("").to_string();
    if name.is_empty() {
        // Bare `bee hook`: no name given. Print usage and exit deliberately —
        // nonzero (this is a missing-argument error) but never a panic.
        print_hook_usage();
        return Some(ExitCode::FAILURE);
    }
    if name == "--help" || name == "-h" {
        // `bee hook --help`: print usage and exit 0 — the user asked, not erred.
        print_hook_usage();
        return Some(ExitCode::SUCCESS);
    }
    // herding-worker-standalone D3: a herded worker pane carries
    // BEE_HERDING_WORKER=1 (herding/run.rs D2). Every hook invocation in
    // that pane exits 0 silently, before stdin is read or any hook runs —
    // the worker's posture is already fully-open (herding-adopt D7), so it
    // gets zero bee preamble, zero guards, zero nudges.
    //
    // herding-activity-hook D1 cuts ONE hole in that: `activity` passes
    // through to its handler. It is the only hook that can never deny,
    // never prints, and always exits 0 — so the guard silence D3 buys is
    // untouched, and the pane gains the one thing the orchestrator needs
    // back: its own state, written into the job mailbox (D2).
    if let Some(phase) = combined::Phase::of_hook(&name) {
        take_back_held_marker();
        let rest = text_args(args);
        let stdin = read_stdin();
        return Some(print_reply(&combined::run(phase, &rest, &String::from_utf8_lossy(&stdin))));
    }
    if herding_worker_marker_set() {
        if name == "write-guard" {
            let stdin = read_stdin();
            let stdin_str = String::from_utf8_lossy(&stdin).into_owned();
            return Some(match write_guard::run_herded(&[], &stdin_str) {
                Outcome::Done(code) => code,
                Outcome::Delegate => ExitCode::SUCCESS,
            });
        }
        if marker_short_circuits(&name) && !thin_peer_hook_open(&name) {
            return Some(ExitCode::SUCCESS);
        }
    }
    if name == "nav-annotate" {
        return Some(ExitCode::SUCCESS);
    }
    // An unknown hook name is decided by argv alone, so it is refused
    // BEFORE the blocking stdin read below — `read_stdin_once` waits for
    // EOF, and a caller holding stdin open but silent (an in-process test
    // under a live pane socket, a miswired hook entry) would otherwise
    // hang forever on a name this build cannot serve anyway.
    if !HOOK_NAMES.contains(&name.as_str()) {
        eprintln!("bee hook: unknown hook \"{name}\"");
        return Some(ExitCode::FAILURE);
    }
    let rest = text_args(args);
    let stdin = read_stdin();
    let stdin_str = String::from_utf8_lossy(&stdin).into_owned();
    let outcome = match name.as_str() {
        "tools-logger" => tools_logger::run(&rest, &stdin_str),
        "activity" => activity::run(&rest, &stdin_str),
        "agy-belt" => agy_belt::run(&rest, &stdin_str),
        "codex-subagent-audit" => codex_subagent_audit::run(&rest, &stdin_str),
        "chain-nudge" => chain_nudge::run(&rest, &stdin_str),
        "state-sync" => state_sync::run(&rest, &stdin_str),
        "prompt-context" => prompt_context::run(&rest, &stdin_str),
        "session-init" => session_init::run(&rest, &stdin_str),
        "session-close" => session_close::run(&rest, &stdin_str),
        "model-guard" => model_guard::run(&rest, &stdin_str),
        "write-guard" => write_guard::run(&rest, &stdin_str),
        "stage-tools" => stage_tools::run(&rest, &stdin_str),
        "worker-guard" => worker_guard::run(&rest, &stdin_str),
        "supply-chain" => supply_chain::run(&rest, &stdin_str),
        // Every name that reaches here passed the HOOK_NAMES membership check above.
        _ => unreachable!("unknown hook names are refused before the stdin read"),
    };
    Some(match outcome {
        Outcome::Done(code) => code,
        Outcome::Delegate => print_reply(&emit_undecidable(&name)),
    })
}

fn text_args(args: &[OsString]) -> Vec<String> {
    args.get(2..).unwrap_or(&[]).iter().filter_map(|a| a.to_str().map(str::to_string)).collect()
}
