// herding::control_loop — the Rust replacement for control-loop.sh
// (herding-orchestration D8, docs/history/herding-orchestration/CONTEXT.md).
//
// WHAT SURVIVES FROM THE BASH SCRIPT (it is the specification;
// `skills/bee-herding/scripts/control-loop.sh` was deleted by ho-14, which
// rewired bootstrap-cockpit.sh onto this verb — read the script in git
// history, not on disk):
//   - parse a required `--role dispatch|merge` plus the optional
//     `--main-root`, `--interval`, `--timeout`, `--max-iterations`,
//     `--max-consecutive-failures`, `--turn-ceiling` and `--once`;
//   - read the role's opening prompt from the installed bee-herding skill
//     tree (`skills/bee-herding/references` in this source repo, or the
//     runtime-prefixed copy every host project installs instead — see
//     `SKILL_ROOT_PREFIXES` and `read_prompt_file` below);
//   - build the control agent's argv (D13 — see `build_control_argv` below);
//   - check the stop file (`<main-root>/.bee/tmp/bee-herding.stop`) BOTH
//     before and after every iteration;
//   - run one iteration under a wall-clock ceiling;
//   - count consecutive failures and back off, capped, on failure;
//   - stop at the iteration ceiling (default 10_000 — never unbounded);
//   - exit clean on a normal stop, non-zero when the failure ceiling is hit.
//
// WHAT DOES NOT SURVIVE, DELIBERATELY. The bash script's `--command CMD`
// flag was "test-only: evaluated as a shell string via `bash -c`" — exactly
// the shell dependency this rewrite exists to drop (D8: GNU coreutils
// `timeout` and a bash-4.3 nameref were the two Windows blockers; a bare
// `bash -c` would just be a THIRD one, reintroduced). Tests here drive the
// loop through the `ArgvProvider`/`IterationSpawner` seams instead (see
// `tests` below) — no claude binary, no herdr, and no shell anywhere on the
// path a real iteration spawns through.
//
// D13, THE PART THAT HOLDS THE LANE AT STANDARD. With no
// `herding.control_command` key in `<main-root>/.bee/config.json`, the argv
// this loop spawns must be byte-identical to the bash default (the
// `--allowedTools` surface it built and the `--permission-mode
// bypassPermissions` tail on the WORKING agent this loop is not the one
// that sets — see `skills/bee-herding/references/operational-invariants.md`,
// "Permission posture"). `build_control_argv` is the ONE function that
// builds it, called by both the real spawn path (`resolve_iteration_argv`)
// and the `tests::default_argv_is_byte_identical_to_the_bash_default` test
// — a named function, not a closure literal only one of the two could reach
// (the lesson this feature has paid for eight times: CONTEXT.md, and the
// cell that built this file).

use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitCode, ExitStatus};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use super::TransportKind;
use serde_json::Value;

// ═══════════════════════════════════════════════════════════════════════════
// role, options, CLI parsing
// ═══════════════════════════════════════════════════════════════════════════

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Role {
    Dispatch,
    Merge,
    /// slp-supervisor-heartbeat D 322695d6 — the OBSERVER. It reads bee's
    /// existing state surfaces on a cold tick and writes exactly one
    /// observation record. It is NOT a router: it never dispatches, never
    /// merges, never approves, and (see `allowed_tools_for`) carries no
    /// write-scope tool at all.
    Supervisor,
    /// herding-route-role D1 (a685d557) — the ROUTER. It reads one finished
    /// worktree per iteration, starts a reviewer on a different agent, routes
    /// a CHANGES verdict to the coder's open pane, and stops cold on anything
    /// it cannot classify.
    Route,
    Broker,
}

impl Role {
    fn parse(s: &str) -> Option<Role> {
        match s {
            "dispatch" => Some(Role::Dispatch),
            "merge" => Some(Role::Merge),
            "supervisor" => Some(Role::Supervisor),
            "route" => Some(Role::Route),
            "broker" => Some(Role::Broker),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Role::Dispatch => "dispatch",
            Role::Merge => "merge",
            Role::Supervisor => "supervisor",
            Role::Route => "route",
            Role::Broker => "broker",
        }
    }

    /// The tick spacing this role gets when the operator names no
    /// `--interval`. The observer wakes every 15 minutes (322695d6's
    /// `--interval 900`); the two cockpit roles keep the 60s the bash script
    /// shipped with, untouched. Route defaults to 300s.
    fn default_interval(self) -> u64 {
        match self {
            Role::Dispatch | Role::Merge => DEFAULT_INTERVAL,
            Role::Supervisor => SUPERVISOR_DEFAULT_INTERVAL,
            // herding-route-role (plan.md OQ5): 300s is a STARTING GUESS,
            // not a measurement. Nobody has measured how long a review takes
            // in this repo; dispatch/merge run at 60s and supervisor at 900s.
            Role::Route => ROUTE_DEFAULT_INTERVAL,
            Role::Broker => BROKER_DEFAULT_INTERVAL,
        }
    }
}

const DEFAULT_INTERVAL: u64 = 60;
const SUPERVISOR_DEFAULT_INTERVAL: u64 = 900;
/// herding-route-role (plan.md OQ5): 300s is a STARTING GUESS, not a
/// measurement: dispatch/merge run at 60s and supervisor at 900s, and nobody
/// has measured how long a review takes in this repo.
const ROUTE_DEFAULT_INTERVAL: u64 = 300;
const BROKER_DEFAULT_INTERVAL: u64 = 30;
const DEFAULT_TIMEOUT: u64 = 900;
const DEFAULT_MAX_CONSECUTIVE_FAILURES: u64 = 20;
const DEFAULT_TURN_CEILING: u64 = 50;
// A loop with no explicit --max-iterations is still bounded (D4/D12 in
// CONTEXT.md): this cap keeps a cold, unattended process from running
// literally forever if every other guard somehow lets it.
const DEFAULT_MAX_ITERATIONS: u64 = 10_000;
// Backoff on consecutive failures is capped so it never grows unbounded.
const BACKOFF_CAP: u64 = 600;
// The grace window between "asked nicely" (SIGTERM / the one Windows
// TerminateProcess call) and "asked with SIGKILL" — control-loop.sh's
// `timeout -k 30s`.
const KILL_GRACE: Duration = Duration::from_secs(30);
const DEFAULT_MODEL: &str = "sonnet";
/// The model-role NAME the supervisor tick asks the open role set for
/// (322695d6: "model = configured `supervisor` role (open fall-through
/// set)"). It is a config key, never a model id.
const SUPERVISOR_MODEL_ROLE: &str = "supervisor";

#[derive(Debug)]
pub(crate) struct Options {
    role: Role,
    main_root: Option<String>,
    interval: u64,
    timeout: u64,
    max_iterations: u64,
    max_consecutive_failures: u64,
    turn_ceiling: u64,
    once: bool,
}

impl Options {
    fn parse(flags: &[&str]) -> Result<Options, String> {
        let mut role: Option<Role> = None;
        let mut main_root: Option<String> = None;
        // Left as `None` until the role is known: the default tick spacing is
        // per-role (`Role::default_interval`), and an explicit `--interval`
        // always wins over it.
        let mut interval: Option<u64> = None;
        let mut timeout = DEFAULT_TIMEOUT;
        let mut max_iterations: Option<u64> = None;
        let mut max_consecutive_failures = DEFAULT_MAX_CONSECUTIVE_FAILURES;
        let mut turn_ceiling = DEFAULT_TURN_CEILING;
        let mut once = false;

        let mut i = 0usize;
        while i < flags.len() {
            let flag = flags[i];
            match flag {
                "--role" => {
                    let v = need_value(flag, flags, i)?;
                    role = Some(Role::parse(v).ok_or_else(|| {
                        format!("unknown role '{v}' (expected dispatch, merge, supervisor, route or broker)")
                    })?);
                    i += 2;
                }
                "--main-root" => {
                    let v = need_value(flag, flags, i)?;
                    main_root = Some(v.to_string());
                    i += 2;
                }
                "--interval" => {
                    let v = need_value(flag, flags, i)?;
                    interval = Some(positive_int(flag, v)?);
                    i += 2;
                }
                "--timeout" => {
                    let v = need_value(flag, flags, i)?;
                    timeout = positive_int(flag, v)?;
                    i += 2;
                }
                "--max-iterations" => {
                    let v = need_value(flag, flags, i)?;
                    max_iterations = Some(positive_int(flag, v)?);
                    i += 2;
                }
                "--max-consecutive-failures" => {
                    let v = need_value(flag, flags, i)?;
                    max_consecutive_failures = positive_int(flag, v)?;
                    i += 2;
                }
                "--turn-ceiling" => {
                    let v = need_value(flag, flags, i)?;
                    turn_ceiling = positive_int(flag, v)?;
                    i += 2;
                }
                "--once" => {
                    once = true;
                    i += 1;
                }
                other => return Err(format!("unknown argument: {other}")),
            }
        }

        let role = role.ok_or_else(|| "--role dispatch|merge|supervisor|route|broker is required".to_string())?;
        Ok(Options {
            role,
            main_root,
            interval: interval.unwrap_or_else(|| role.default_interval()),
            timeout,
            max_iterations: max_iterations.unwrap_or(DEFAULT_MAX_ITERATIONS),
            max_consecutive_failures,
            turn_ceiling,
            once,
        })
    }
}

/// Refuses a value-taking flag with no value left on the line — the fix for
/// the trailing-flag spin control-loop.sh itself carries a comment about.
fn need_value<'a>(flag: &str, flags: &[&'a str], i: usize) -> Result<&'a str, String> {
    flags.get(i + 1).copied().ok_or_else(|| format!("{flag} requires a value"))
}

/// Rejects empty, non-numeric, and zero — a zero interval is a hot loop.
fn positive_int(flag: &str, raw: &str) -> Result<u64, String> {
    raw.parse::<u64>()
        .ok()
        .filter(|n| *n >= 1)
        .ok_or_else(|| format!("{flag} must be a positive integer (got: '{raw}')"))
}

fn print_usage() {
    eprintln!(
        "Usage: bee herding control-loop --role dispatch|merge|supervisor|route|broker [--main-root PATH] \
         [--interval N] [--timeout N] [--max-iterations N] \
         [--max-consecutive-failures N] [--turn-ceiling N] [--once]"
    );
}

// ═══════════════════════════════════════════════════════════════════════════
// D13 — the control agent's argv (the crossing that holds the lane)
// ═══════════════════════════════════════════════════════════════════════════

/// One control-pane invocation's argv, ready for
/// `Command::new(argv[0]).args(&argv[1..])` — never a shell.
pub(crate) type Argv = Vec<String>;

/// The ENUMERATED control-pane command surface (D7-FINAL in CONTEXT.md).
/// The `Herdr` arms are byte-identical to control-loop.sh's
/// `allowed_tools_for` — this is part of the D13 crossing, so they are copied
/// character for character, not paraphrased.
///
/// The `Tmux` arms (tmux-herding-cockpit D1) are those same strings with the
/// ONE multiplexer entry swapped — `Bash(herdr:*)` becomes `Bash(tmux:*)` —
/// and nothing else touched. The surface stays enumerated and stays the same
/// width: a control pane driving tmux needs the tmux client for exactly the
/// pane work it used herdr for, and gains no other tool.
///
/// The `Supervisor` arm (slp-supervisor-heartbeat D 322695d6, R4) is the same
/// idea taken to its end: an ENUMERATED READ-ONLY surface. It differs from
/// the two cockpit arms in three deliberate ways, and each one is a rule, not
/// a taste:
///
///   1. No `Write`, no `Edit`, no `Bash(git …)`, no dispatch tool. The
///      observer reads and asks questions; it never writes product code,
///      never dispatches work, never merges, never approves (787a9eb0 / R4).
///   2. No `Bash(.bee/bin/bee:*)`. That wildcard is the whole bee CLI —
///      gates, caps, merges included. The observer names the QUERY verbs one
///      by one instead, so widening the surface takes an edit here rather
///      than a new bee subcommand landing somewhere else.
///   3. No raw multiplexer entry, on EITHER transport. Pane reading goes
///      through the transport-neutral `bee herding pane list|read` verbs
///      (tmux-herding-cockpit D2), which is why both arms are the same
///      string — a supervisor never needs `herdr` or `tmux` directly, and a
///      raw multiplexer client is a write surface (`send-text`, `kill-pane`)
///      wearing a read name.
///
/// The one verb here that writes anything is `bee supervisor record` — the
/// observer's own observation record, the thing a tick MUST end with (it
/// lands with the `bee supervisor` verb). It writes into the observer's own
/// store and nowhere else.
fn allowed_tools_for(role: Role, kind: TransportKind) -> &'static str {
    match (role, kind) {
        // The observer's surface does not vary by transport: it touches no
        // multiplexer client at all (see 3. above).
        (Role::Supervisor, TransportKind::Herdr | TransportKind::Tmux) => SUPERVISOR_ALLOWED_TOOLS,
        // The router's surface also does not vary by transport: like the
        // supervisor, it reaches panes only through the transport-neutral
        // `bee herding pane` verbs.
        (Role::Route, TransportKind::Herdr | TransportKind::Tmux) => ROUTE_ALLOWED_TOOLS,
        (Role::Dispatch, TransportKind::Herdr) => {
            "Bash(herdr:*),Bash(.bee/bin/bee:*),Bash(git rev-parse:*),Bash(git status:*),Bash(git -C:*),Read"
        }
        (Role::Merge, TransportKind::Herdr) => {
            "Bash(herdr:*),Bash(.bee/bin/bee:*),Bash(git:*),Bash(ls:*),Bash(mkdir:*),Bash(touch:*),Read"
        }
        (Role::Dispatch, TransportKind::Tmux) => {
            "Bash(tmux:*),Bash(.bee/bin/bee:*),Bash(git rev-parse:*),Bash(git status:*),Bash(git -C:*),Read"
        }
        (Role::Merge, TransportKind::Tmux) => {
            "Bash(tmux:*),Bash(.bee/bin/bee:*),Bash(git:*),Bash(ls:*),Bash(mkdir:*),Bash(touch:*),Read"
        }
        (Role::Broker, _) => unreachable!("Role::Broker has no allowed tools"),
    }
}

/// The observer's whole tool surface, in one place, enumerated verb by verb.
///
/// Every entry is a QUERY except the last, which is the observer's own
/// record write (the tick's required outcome). Read the arm doc on
/// `allowed_tools_for` for why the `Bash(.bee/bin/bee:*)` wildcard the
/// cockpit roles carry is deliberately absent here.
const SUPERVISOR_ALLOWED_TOOLS: &str = "Bash(.bee/bin/bee status:*),\
Bash(.bee/bin/bee state session list:*),\
Bash(.bee/bin/bee cells list:*),\
Bash(.bee/bin/bee herding status:*),\
Bash(.bee/bin/bee herding occupancy:*),\
Bash(.bee/bin/bee herding pane list:*),\
Bash(.bee/bin/bee herding pane read:*),\
Bash(.bee/bin/bee detector events:*),\
Bash(.bee/bin/bee supervisor list:*),\
Bash(.bee/bin/bee supervisor record:*),\
Read";

/// The router's whole tool surface for Slice 2, in one place, enumerated verb
/// by verb.
///
/// Modelled on `SUPERVISOR_ALLOWED_TOOLS`: enumerated verb by verb, never the
/// `Bash(.bee/bin/bee:*)` wildcard. Route reaches panes only through the
/// transport-neutral `bee herding pane` verbs, so both transports get the
/// identical string.
///
/// Slice 1 verbs (read-and-announce):
/// - `Bash(.bee/bin/bee status:*)`: inspect bee state
/// - `Bash(.bee/bin/bee orient:*)`: read phase, blockers, and orientation
/// - `Bash(.bee/bin/bee worktree list:*)`: find granted and active worktrees
/// - `Bash(.bee/bin/bee cells list:*)`: check whether worktree has open or claimed cells
/// - `Bash(.bee/bin/bee herding occupancy:*)`: check cockpit slot occupancy against the 4-slot cap
/// - `Bash(.bee/bin/bee herding pane list:*)`: list live multiplexer panes
/// - `Bash(.bee/bin/bee herding pane read:*)`: read scrollback for announce-once dedup
/// - `Bash(.bee/bin/bee herding pane send-text:*)`: announce status to the control pane
/// - `Bash(git -C:*)`: verify HEAD branch and tree cleanliness
/// - `Bash(ls:*)`: inspect marker presence
/// - `Read`: read files without shell execution
///
/// Slice 2 verbs (reviewer dispatch and verdict routing):
/// 1. Start a reviewer:
///    - `Bash(.bee/bin/bee dispatch prepare:*)`: dispatch through the one door
///    - `Bash(.bee/bin/bee herding run:*)`: run the reviewer worker
/// 2. Record a verdict:
///    - `Bash(.bee/bin/bee reviews:*)`: review store verbs (create, record, status, candidate)
/// 3. Write the CHANGES cell:
///    - `Bash(.bee/bin/bee cells add:*)`: write the CHANGES follow-up cell into the feature's lane
/// 4. Markers:
///    - `Bash(mkdir:*)` and `Bash(touch:*)`: create marker directory and touch `.bee/tmp/bee-herding.{review,blocked}.<slug>`
///    - `Bash(rm:*)`: clear own `.bee/tmp/bee-herding.review.<slug>` marker when a verdict lands
/// 5. Waiting-on mark:
///    - `Bash(.bee/bin/bee state waiting-on:*)`: set waiting-on mark when routing stops cold on BLOCKED
const ROUTE_ALLOWED_TOOLS: &str = "Bash(.bee/bin/bee status:*),\
Bash(.bee/bin/bee orient:*),\
Bash(.bee/bin/bee worktree list:*),\
Bash(.bee/bin/bee cells list:*),\
Bash(.bee/bin/bee cells add:*),\
Bash(.bee/bin/bee dispatch prepare:*),\
Bash(.bee/bin/bee herding occupancy:*),\
Bash(.bee/bin/bee herding pane list:*),\
Bash(.bee/bin/bee herding pane read:*),\
Bash(.bee/bin/bee herding pane send-text:*),\
Bash(.bee/bin/bee herding run:*),\
Bash(.bee/bin/bee reviews:*),\
Bash(.bee/bin/bee state waiting-on:*),\
Bash(git -C:*),\
Bash(ls:*),\
Bash(mkdir:*),\
Bash(rm:*),\
Bash(touch:*),\
Read";

/// The model one control-pane invocation runs on.
///
/// The two cockpit roles keep `DEFAULT_MODEL` exactly as the bash script had
/// it — the D13 byte-identical crossing depends on that and nothing here
/// touches it. The supervisor instead asks the OPEN model-role set for the
/// name `supervisor` (322695d6; the resolver is model-role-split D2, store
/// `06e49368`), so the operator picks the observer's model in
/// `.bee/config.json` under `team.claude.supervisor` with zero resolver
/// changes.
///
/// It can never fail the tick. `read_models` bowing out (the dogfood-repos
/// delegate), a role nothing configures, and a slot configured into a shape
/// this loop cannot spawn (`Cli`, `Herding`, `Inherit`, `Refused`, `Budget` —
/// all of them mean "no plain model id for a `claude -p` argv") each fall
/// through to `DEFAULT_MODEL`. The unconfigured case is not silent: the
/// resolver itself prints the `model role "supervisor" is not configured…`
/// warning to stderr on its way through (`models::warn_unknown_role`, gated
/// on the public `models::role_is_unknown` predicate the test below asserts).
fn model_for(main_root: &Path, role: Role) -> String {
    match role {
        Role::Dispatch | Role::Merge | Role::Route => DEFAULT_MODEL.to_string(),
        Role::Supervisor => supervisor_model(main_root),
        Role::Broker => unreachable!("Role::Broker has no model"),
    }
}

fn supervisor_model(main_root: &Path) -> String {
    use crate::verbs::drivers::{read_models, resolve_role, Resolved};

    let Ok(models) = read_models(main_root) else {
        return DEFAULT_MODEL.to_string();
    };
    // Runtime is `claude` by construction: this loop's default argv spawns
    // `claude -p` (D13), so the table it must read is `team.claude`.
    match resolve_role(&models, &[SUPERVISOR_MODEL_ROLE], "claude", "cell") {
        Resolved::Model { model, .. } | Resolved::Native { model, .. } => model,
        _ => DEFAULT_MODEL.to_string(),
    }
}

/// Per-token placeholder substitution — never a join-then-split, never
/// `eval`. A `{PROMPT}` value carrying spaces, quotes or shell
/// metacharacters lands as the literal content of exactly this one argv
/// element and can never spill into another.
fn substitute_token(tok: &str, prompt: &str, model: &str, max_turns: u64, allowed_tools: &str) -> String {
    tok.replace("{PROMPT}", prompt)
        .replace("{MODEL}", model)
        .replace("{MAX_TURNS}", &max_turns.to_string())
        .replace("{ALLOWED_TOOLS}", allowed_tools)
}

/// Builds the control pane's real invocation (D13). `template: None` (no
/// `herding.control_command` config, or a malformed one — the caller already
/// folded that into `None`) returns the exact pre-D4 hardcoded default,
/// BYTE-IDENTICAL to control-loop.sh's `run_iteration` fallback:
/// `claude -p "$PROMPT" --model sonnet --max-turns "$TURN_CEILING"
/// --allowedTools "$ALLOWED_TOOLS"`. `template: Some(tokens)` substitutes
/// every token in place and returns that instead. This is the ONE function
/// both the real spawn path and the D13 test call.
pub(crate) fn build_control_argv(
    template: Option<&[String]>,
    prompt: &str,
    model: &str,
    max_turns: u64,
    allowed_tools: &str,
) -> Argv {
    match template {
        Some(tokens) if !tokens.is_empty() => tokens
            .iter()
            .map(|t| substitute_token(t, prompt, model, max_turns, allowed_tools))
            .collect(),
        _ => vec![
            "claude".to_string(),
            "-p".to_string(),
            prompt.to_string(),
            "--model".to_string(),
            model.to_string(),
            "--max-turns".to_string(),
            max_turns.to_string(),
            "--allowedTools".to_string(),
            allowed_tools.to_string(),
        ],
    }
}

/// Where a bee-herding skill tree can sit under `main_root`, in search
/// order. `skills` is the bee SOURCE repo's layout — the tree as committed
/// here. Every other entry is a runtime's installed skill root: a host
/// project never has a bare `skills/`, it has `.claude/skills` (or the
/// agents/codex spelling), the same set
/// `devtools::plugin_distribution` sweeps for repo-local skill copies.
///
/// `skills` leads DELIBERATELY. This repo builds bee with bee, so the source
/// tree must keep resolving to its own committed prompt files byte-for-byte,
/// and a checkout carrying both layouts must keep answering with the one it
/// answered with before this search existed.
const SKILL_ROOT_PREFIXES: [&str; 4] =
    ["skills", ".claude/skills", ".agents/skills", ".codex/skills"];

/// `<main-root>/<skill-root>/bee-herding/references/<role>-prompt.md`, where
/// `<skill-root>` is the FIRST entry of `SKILL_ROOT_PREFIXES` that yields a
/// readable file. With `skills` leading, that is the same file
/// control-loop.sh's `$SCRIPT_DIR/../references/${ROLE}-prompt.md` resolved
/// to when `$SCRIPT_DIR` was (as it always was) `skills/bee-herding/scripts`
/// under that same repo root: `scripts/../references` collapses to
/// `references` under `skills/bee-herding`, exactly this path anchored at
/// main-root instead. A compiled binary has no "the directory this script
/// lives in" to resolve against, so this anchors at `main_root` — the same
/// anchor the stop file already uses — rather than reinventing one.
///
/// The single join this replaced named ONLY the source-repo layout, so
/// dispatch, merge and supervisor all died with "prompt file not found" in
/// any host project — the one place herding is actually meant to run. When
/// no candidate reads, the error names EVERY path tried, so a cold operator
/// sees where bee looked instead of guessing at one path that never existed.
fn read_prompt_file(main_root: &Path, role: Role) -> Result<String, String> {
    let leaf = format!("{}-prompt.md", role.as_str());
    let mut tried: Vec<String> = Vec::with_capacity(SKILL_ROOT_PREFIXES.len());
    for prefix in SKILL_ROOT_PREFIXES {
        let path = main_root.join(prefix).join("bee-herding").join("references").join(&leaf);
        match std::fs::read_to_string(&path) {
            Ok(body) => return Ok(body),
            Err(_) => tried.push(path.display().to_string()),
        }
    }
    Err(format!("prompt file not found: tried {}", tried.join(", ")))
}

/// The ONE function that computes what a real iteration spawns: reads the
/// prompt file, builds the allowedTools surface, reads any config template,
/// and calls `build_control_argv`. Both the real CLI path
/// (`RealArgvProvider`) and the D13 tests call this exact function — never a
/// second, drifted copy.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SpawnSpec {
    pub env: Vec<(String, String)>,
    pub cwd: Option<PathBuf>,
}

pub(crate) fn resolve_iteration(main_root: &Path, role: Role, turn_ceiling: u64) -> Result<(Argv, SpawnSpec), String> {
    if role == Role::Broker {
        let exe = std::env::current_exe()
            .map_err(|e| format!("could not resolve the bee executable: {e}"))?;
        return Ok((
            vec![
                exe.to_string_lossy().to_string(),
                "herding".to_string(),
                "broker".to_string(),
                "tick".to_string(),
                "--json".to_string(),
            ],
            SpawnSpec::default(),
        ));
    }

    let cfg_val: Option<Value> = Some(crate::state::read_config_value(main_root));

    if role == Role::Supervisor {
        let supervisor_runtime_val = cfg_val
            .as_ref()
            .and_then(|c| c.get("herding"))
            .and_then(|h| h.get("supervisor_runtime"));

        match supervisor_runtime_val {
            None | Some(Value::Null) => {}
            Some(Value::String(s)) if s == "claude" => {}
            Some(Value::String(s)) if s == "pi" => {
                let ext_dir = main_root.join(".pi").join("extensions").join("bee-guard");
                if !ext_dir.exists() {
                    return Err(format!(
                        "herding supervisor: extension directory \"{}\" does not exist. FIX: ensure .pi/extensions/bee-guard exists in the main root.",
                        ext_dir.display()
                    ));
                }

                let models = crate::verbs::drivers::read_models(main_root).map_err(|_| {
                    "could not read models. FIX: set team.pi.supervisor to a pi-provider agent.".to_string()
                })?;

                let resolved = crate::verbs::drivers::resolve_role(&models, &[SUPERVISOR_MODEL_ROLE], "pi", "cell");
                let (model, thinking) = match resolved {
                    crate::verbs::drivers::Resolved::Herding { agent: Some(ref agent_name), .. } => {
                        let spec = cfg_val
                            .as_ref()
                            .and_then(|c| crate::herding::paseo::PaseoSpec::from_config(c, agent_name))
                            .and_then(Result::ok);
                        match spec {
                            Some(s) if s.provider == "pi" && s.model.as_ref().is_some_and(|m| !m.trim().is_empty()) => {
                                (s.model.unwrap(), s.thinking)
                            }
                            _ => {
                                return Err("herding supervisor: team.pi.supervisor must resolve to a pi-provider agent with a usable model. FIX: set team.pi.supervisor to a pi-provider agent.".to_string());
                            }
                        }
                    }
                    crate::verbs::drivers::Resolved::Model { model, .. } | crate::verbs::drivers::Resolved::Native { model, .. } => {
                        if model.trim().is_empty() {
                            return Err("herding supervisor: team.pi.supervisor has no usable model. FIX: set team.pi.supervisor to a pi-provider agent.".to_string());
                        }
                        (model, None)
                    }
                    _ => {
                        return Err("herding supervisor: team.pi.supervisor must resolve to a pi-provider agent or a plain model. FIX: set team.pi.supervisor to a pi-provider agent.".to_string());
                    }
                };

                let prompt = read_prompt_file(main_root, role)?;
                let allowed_tools = allowed_tools_for(role, super::transport_kind_at(main_root)?);
                let template = super::read_command_template_tokens(main_root, "control_command");

                let argv = match template {
                    Some(tokens) if !tokens.is_empty() => {
                        build_control_argv(Some(&tokens), &prompt, &model, turn_ceiling, allowed_tools)
                    }
                    _ => {
                        let mut pi_argv = vec![
                            "pi".to_string(),
                            "--print".to_string(),
                            prompt,
                            "--model".to_string(),
                            model,
                        ];
                        if let Some(level) = thinking.as_deref().filter(|s| !s.trim().is_empty()) {
                            pi_argv.push("--thinking".to_string());
                            pi_argv.push(level.to_string());
                        }
                        pi_argv.extend([
                            "--no-session".to_string(),
                            "--no-extensions".to_string(),
                            "-e".to_string(),
                            ext_dir.to_string_lossy().to_string(),
                            "--tools".to_string(),
                            "read,grep,find,ls,bash".to_string(),
                        ]);
                        pi_argv
                    }
                };

                let spec = SpawnSpec {
                    env: vec![("BEE_SUPERVISOR_ALLOWED".to_string(), SUPERVISOR_ALLOWED_TOOLS.to_string())],
                    cwd: Some(main_root.to_path_buf()),
                };

                return Ok((argv, spec));
            }
            Some(other) => {
                let name = match other {
                    Value::String(s) => s.clone(),
                    _ => other.to_string(),
                };
                return Err(format!(
                    "herding supervisor: unknown supervisor_runtime \"{name}\". FIX: set herding.supervisor_runtime to \"claude\" or \"pi\" in .bee/config.json."
                ));
            }
        }
    }

    let prompt = read_prompt_file(main_root, role)?;
    let allowed_tools = allowed_tools_for(role, super::transport_kind_at(main_root)?);
    let template = super::read_command_template_tokens(main_root, "control_command");
    let model = model_for(main_root, role);
    let argv = build_control_argv(template.as_deref(), &prompt, &model, turn_ceiling, allowed_tools);
    Ok((argv, SpawnSpec::default()))
}

pub(crate) fn resolve_iteration_argv(main_root: &Path, role: Role, turn_ceiling: u64) -> Result<Argv, String> {
    resolve_iteration(main_root, role, turn_ceiling).map(|(argv, _)| argv)
}

// ═══════════════════════════════════════════════════════════════════════════
// the wall-clock ceiling (the hard technical part)
// ═══════════════════════════════════════════════════════════════════════════

#[derive(Debug)]
pub(crate) enum IterationOutcome {
    Success,
    Failed(i32),
    /// The ceiling was reached; the child was signalled to die (see
    /// `run_iteration_with_ceiling`'s doc comment for exactly how far that
    /// signal reaches).
    TimedOut,
    /// Could not even be run: argv resolution failed, or the spawn itself
    /// failed (e.g. the program named in argv[0] does not exist).
    Errored(String),
}

pub(crate) struct IterationResult {
    #[allow(dead_code)] // read by tests; production only inspects `.outcome`
    pub(crate) pid: Option<u32>,
    pub(crate) outcome: IterationOutcome,
}

/// The spawn seam tests inject through instead of a real control agent —
/// production never needs a fake here, only `RealSpawner`.
pub(crate) trait IterationSpawner {
    fn spawn(&self, argv: &Argv, spec: &SpawnSpec) -> std::io::Result<Child>;
}

pub(crate) struct RealSpawner;

impl IterationSpawner for RealSpawner {
    fn spawn(&self, argv: &Argv, spec: &SpawnSpec) -> std::io::Result<Child> {
        let (prog, rest) = argv.split_first().expect("argv is never empty (build_control_argv always returns >=1 token)");
        let mut cmd = Command::new(prog);
        cmd.args(rest);
        if let Some(cwd) = &spec.cwd {
            cmd.current_dir(cwd);
        }
        for (k, v) in &spec.env {
            cmd.env(k, v);
        }
        cmd.spawn()
    }
}

fn status_to_outcome(status: ExitStatus) -> IterationOutcome {
    if status.success() {
        IterationOutcome::Success
    } else {
        IterationOutcome::Failed(status.code().unwrap_or(-1))
    }
}

/// Reproduces the wall-clock ceiling `timeout -k 30s "${TIMEOUT}s"` gave the
/// bash loop — without GNU `timeout`, without a shell, on both platforms
/// (CONTEXT.md D13's "Deferred To Planning" item, now due). `std` has no
/// timed wait on a child, so the shape is: hand the spawned `Child` to a
/// thread that does the (blocking) `wait()`, and bound how long THIS
/// function waits for that thread's answer with `recv_timeout`. Killing
/// never goes through the `Child` handle (which is moved into the waiter
/// thread) — it goes by raw pid instead, which needs no ownership of
/// `Child` at all, so the two never contend for it.
///
/// TERMINATE, THEN KILL. On Unix: SIGTERM, then — if the waiter thread has
/// not reported the child dead within `KILL_GRACE` — SIGKILL. On Windows
/// there is no signal distinct from a hard kill: `TerminateProcess` IS the
/// terminate step, so `send_terminate` and `send_kill` are the IDENTICAL
/// call there. The grace period that follows on Unix therefore does not
/// "escalate" on Windows, it just repeats the same call — documented here
/// rather than implied as a two-step signal the way SIGTERM/SIGKILL are.
/// Once SIGKILL (or the Windows call) has been sent, the final `rx.recv()`
/// is unbounded rather than a further timeout: neither signal can be
/// blocked or ignored by the child, so the waiter thread's `wait()` is
/// guaranteed to return — it is just a question of when the OS gets to it.
///
/// SCOPE — DESCENDANTS ARE NOT REACHED. This kills only the immediate child
/// by pid. A control agent spawns processes of its own (it IS one), and
/// neither platform's kill here reaches them: no process group is created
/// for the child on Unix, and no Job Object is created for it on Windows, so
/// a grandchild the agent started keeps running as an orphan after this
/// call returns. This matches `std::process::Child::kill()`'s own scope.
/// Reaching descendants would need that extra grouping; it is not built.
pub(crate) fn run_iteration_with_ceiling(
    argv: &Argv,
    spec: &SpawnSpec,
    timeout: Duration,
    spawner: &dyn IterationSpawner,
) -> IterationResult {
    let mut child = match spawner.spawn(argv, spec) {
        Ok(c) => c,
        Err(e) => return IterationResult { pid: None, outcome: IterationOutcome::Errored(e.to_string()) },
    };
    let pid = child.id();

    let outcome = thread::scope(|scope| {
        let (tx, rx) = mpsc::channel();
        scope.spawn(move || {
            let result = child.wait();
            let _ = tx.send(result);
        });

        match rx.recv_timeout(timeout) {
            Ok(Ok(status)) => status_to_outcome(status),
            Ok(Err(e)) => IterationOutcome::Errored(format!("wait failed: {e}")),
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                IterationOutcome::Errored("waiter thread ended without a result".to_string())
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                send_terminate(pid);
                if rx.recv_timeout(KILL_GRACE).is_err() {
                    send_kill(pid);
                    // SIGKILL/TerminateProcess cannot be blocked or ignored:
                    // this always eventually completes (see doc comment).
                    let _ = rx.recv();
                }
                IterationOutcome::TimedOut
            }
        }
    });

    IterationResult { pid: Some(pid), outcome }
}

#[cfg(unix)]
fn send_terminate(pid: u32) {
    unsafe {
        libc::kill(pid as libc::pid_t, libc::SIGTERM);
    }
}

#[cfg(unix)]
fn send_kill(pid: u32) {
    unsafe {
        libc::kill(pid as libc::pid_t, libc::SIGKILL);
    }
}

#[cfg(windows)]
fn send_terminate(pid: u32) {
    terminate_by_pid(pid);
}

#[cfg(windows)]
fn send_kill(pid: u32) {
    terminate_by_pid(pid);
}

#[cfg(windows)]
fn terminate_by_pid(pid: u32) {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};
    unsafe {
        let handle = OpenProcess(PROCESS_TERMINATE, 0, pid);
        if !handle.is_null() {
            TerminateProcess(handle, 1);
            CloseHandle(handle);
        }
    }
}

// ═══════════════════════════════════════════════════════════════════════════
// the loop itself: stop file, ceilings, backoff
// ═══════════════════════════════════════════════════════════════════════════

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LoopOutcome {
    /// A stop file, an iteration ceiling, or `--once` — every exit that is
    /// not "gave up after too many consecutive failures". Matches
    /// control-loop.sh's `exit 0`.
    NormalStop,
    /// `max_consecutive_failures` reached. Matches control-loop.sh's `exit 1`.
    FailureCeiling,
}

/// What one iteration spawns, injected so tests need neither a real `claude`
/// binary nor a running herdr (per-cell requirement).
pub(crate) trait ArgvProvider {
    fn argv_for(&self, iteration: u64) -> Result<Argv, String>;
    fn spec_for(&self, iteration: u64) -> Result<(Argv, SpawnSpec), String> {
        self.argv_for(iteration).map(|argv| (argv, SpawnSpec::default()))
    }
}

/// The real wiring `control_loop()` (the CLI entry point) uses — a named
/// type, not a closure literal, so this crossing is exactly as reachable by
/// a test as the real spawn path is.
pub(crate) struct RealArgvProvider {
    main_root: PathBuf,
    role: Role,
    turn_ceiling: u64,
}

impl ArgvProvider for RealArgvProvider {
    fn argv_for(&self, _iteration: u64) -> Result<Argv, String> {
        resolve_iteration_argv(&self.main_root, self.role, self.turn_ceiling)
    }

    fn spec_for(&self, _iteration: u64) -> Result<(Argv, SpawnSpec), String> {
        if self.role == Role::Supervisor {
            let fired = crate::verbs::detector::tick_quiet(&self.main_root);
            if fired > 0 {
                eprintln!("supervisor: detector fired {fired} event(s) this tick");
            }
        }
        resolve_iteration(&self.main_root, self.role, self.turn_ceiling)
    }
}

pub(crate) trait Sleeper {
    fn sleep(&self, d: Duration);
}

pub(crate) struct RealSleeper;

impl Sleeper for RealSleeper {
    fn sleep(&self, d: Duration) {
        thread::sleep(d);
    }
}

/// Backoff sleep after a failed iteration: grows with the consecutive-
/// failure count, capped at `BACKOFF_CAP`.
fn backoff_duration(interval: u64, consecutive: u64) -> Duration {
    Duration::from_secs(interval.saturating_mul(consecutive).min(BACKOFF_CAP))
}

/// The loop mechanics: stop-file checks before AND after every iteration,
/// the iteration ceiling, consecutive-failure counting with capped backoff,
/// the failure ceiling, and `--once`. Generic over `ArgvProvider` /
/// `IterationSpawner` / `Sleeper` so tests drive it with fast fakes instead
/// of real time and a real control agent.
pub(crate) fn run_loop(
    opts: &Options,
    stop_file: &Path,
    argv_provider: &dyn ArgvProvider,
    spawner: &dyn IterationSpawner,
    sleeper: &dyn Sleeper,
) -> LoopOutcome {
    let mut count: u64 = 0;
    let mut consecutive_failures: u64 = 0;

    loop {
        // Stop check BEFORE the iteration: a stop created between cycles
        // ends the loop before any further work.
        if stop_file.exists() {
            eprintln!("control-loop: stop file found at {}; exiting", stop_file.display());
            return LoopOutcome::NormalStop;
        }

        if count >= opts.max_iterations {
            eprintln!("control-loop: reached max-iterations ({}); exiting", opts.max_iterations);
            return LoopOutcome::NormalStop;
        }

        let outcome = match argv_provider.spec_for(count) {
            Ok((argv, spec)) => run_iteration_with_ceiling(&argv, &spec, Duration::from_secs(opts.timeout), spawner).outcome,
            Err(e) => IterationOutcome::Errored(e),
        };

        match &outcome {
            IterationOutcome::Success => consecutive_failures = 0,
            IterationOutcome::TimedOut => {
                consecutive_failures += 1;
                eprintln!(
                    "control-loop: iteration timed out after {}s; failed iteration {consecutive_failures}/{}",
                    opts.timeout, opts.max_consecutive_failures
                );
            }
            IterationOutcome::Failed(rc) => {
                consecutive_failures += 1;
                eprintln!(
                    "control-loop: iteration failed with exit code {rc}; failed iteration {consecutive_failures}/{}",
                    opts.max_consecutive_failures
                );
            }
            IterationOutcome::Errored(msg) => {
                consecutive_failures += 1;
                eprintln!(
                    "control-loop: iteration errored ({msg}); failed iteration {consecutive_failures}/{}",
                    opts.max_consecutive_failures
                );
            }
        }

        count += 1;

        // Stop check AFTER the iteration: a stop created DURING the
        // iteration takes effect now, not a full interval later.
        if stop_file.exists() {
            eprintln!("control-loop: stop file found at {}; exiting", stop_file.display());
            return LoopOutcome::NormalStop;
        }

        // Consecutive-failure ceiling: give up rather than retry a broken
        // world forever. Checked before the sleep so the exit is prompt.
        if consecutive_failures >= opts.max_consecutive_failures {
            eprintln!(
                "control-loop: {consecutive_failures} consecutive failed iterations (ceiling {}); giving up",
                opts.max_consecutive_failures
            );
            return LoopOutcome::FailureCeiling;
        }

        if opts.once {
            return LoopOutcome::NormalStop;
        }

        if count >= opts.max_iterations {
            eprintln!("control-loop: reached max-iterations ({}); exiting", opts.max_iterations);
            return LoopOutcome::NormalStop;
        }

        if consecutive_failures > 0 {
            sleeper.sleep(backoff_duration(opts.interval, consecutive_failures));
        } else {
            sleeper.sleep(Duration::from_secs(opts.interval));
        }
    }
}

// ═══════════════════════════════════════════════════════════════════════════
// CLI entry point
// ═══════════════════════════════════════════════════════════════════════════

pub(crate) fn control_loop(flags: &[&str]) -> ExitCode {
    if flags.iter().any(|f| *f == "-h" || *f == "--help") {
        print_usage();
        return ExitCode::SUCCESS;
    }

    let opts = match Options::parse(flags) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("control-loop: {e}");
            print_usage();
            return ExitCode::FAILURE;
        }
    };

    let Some(main_root) = super::resolve_main_root(opts.main_root.as_deref()) else {
        eprintln!(
            "control-loop: could not resolve the MAIN checkout root (no --main-root given and \
             `git rev-parse --git-common-dir` failed) — refusing to start"
        );
        return ExitCode::FAILURE;
    };

    let stop_file = main_root.join(".bee").join("tmp").join("bee-herding.stop");

    eprintln!(
        "control-loop: role={} interval={}s timeout={}s max-iterations={} max-consecutive-failures={} turn-ceiling={}",
        opts.role.as_str(),
        opts.interval,
        opts.timeout,
        opts.max_iterations,
        opts.max_consecutive_failures,
        opts.turn_ceiling,
    );

    let provider = RealArgvProvider { main_root, role: opts.role, turn_ceiling: opts.turn_ceiling };

    match run_loop(&opts, &stop_file, &provider, &RealSpawner, &RealSleeper) {
        LoopOutcome::NormalStop => ExitCode::SUCCESS,
        LoopOutcome::FailureCeiling => ExitCode::FAILURE,
    }
}

// ═══════════════════════════════════════════════════════════════════════════
// tests
// ═══════════════════════════════════════════════════════════════════════════
