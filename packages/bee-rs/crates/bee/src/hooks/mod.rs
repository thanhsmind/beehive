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
fn emit_undecidable(name: &str) -> ExitCode {
    if std::env::var_os("BEE_HOOK_NO_DELEGATE").is_some() {
        eprintln!("bee(rs): hook {name} UNDECIDABLE (BEE_HOOK_NO_DELEGATE tripwire)");
        return ExitCode::from(42);
    }
    eprintln!(
        "bee: hook {name} could not decide this payload — allowing the operation (fail-open).          The guard did NOT run on it."
    );
    ExitCode::SUCCESS
}

/// The hook names `bee hook <name>` dispatches to. Kept as one list so the
/// usage line and the dispatch match arm can never drift apart silently —
/// add a hook to both, or the usage line lies.
const HOOK_NAMES: [&str; 14] = [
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
    std::env::var("BEE_HERDING_WORKER").is_ok_and(|v| !v.is_empty())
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

/// `BEE_HERDING_WORKER` and `BEE_HERDING_JOB_ID` are PROCESS environment,
/// and cargo runs this crate's tests on parallel threads of ONE process.
/// Every test that reads or writes them takes THIS lock — here and in
/// `hooks::activity`'s tests — because two module-local mutexes would not
/// serialize against each other. Same shape as
/// `verbs/status_full/tests.rs`'s `session_env_lock`.
#[cfg(test)]
pub(crate) fn herding_env_lock() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::OnceLock<std::sync::Mutex<()>> = std::sync::OnceLock::new();
    LOCK.get_or_init(|| std::sync::Mutex::new(()))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(test)]
thread_local! {
    static SCRATCH_HOME_DEPTH: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
pub(crate) struct ScratchHome {
    _lock: std::sync::MutexGuard<'static, ()>,
    prior: Option<OsString>,
    prior_profile: Option<OsString>,
    dir: tempfile::TempDir,
}

#[cfg(test)]
impl ScratchHome {
    pub(crate) fn new() -> Self {
        let lock = herding_env_lock();
        let dir = tempfile::tempdir().unwrap();
        let prior = std::env::var_os("HOME");
        let prior_profile = std::env::var_os("USERPROFILE");
        // SAFETY: the guard holds `herding_env_lock` for its life.
        unsafe {
            std::env::set_var("HOME", dir.path());
            std::env::set_var("USERPROFILE", dir.path());
        }
        SCRATCH_HOME_DEPTH.with(|d| d.set(d.get() + 1));
        Self { _lock: lock, prior, prior_profile, dir }
    }

    pub(crate) fn ensure() -> Option<Self> {
        if Self::held() {
            None
        } else {
            Some(Self::new())
        }
    }

    pub(crate) fn held() -> bool {
        SCRATCH_HOME_DEPTH.with(std::cell::Cell::get) > 0
    }

    pub(crate) fn path(&self) -> &std::path::Path {
        self.dir.path()
    }

    pub(crate) fn projects(&self) -> std::path::PathBuf {
        self.dir.path().join(".claude").join("projects")
    }

    pub(crate) fn note(&self, name: &str, text: &str) -> std::path::PathBuf {
        let notes = self.projects().join(own_key()).join("memory");
        std::fs::create_dir_all(&notes).unwrap();
        let path = notes.join(name);
        std::fs::write(&path, text).unwrap();
        path
    }
}

#[cfg(test)]
thread_local! {
    static OWN_ROOT: std::cell::RefCell<Option<tempfile::TempDir>> = const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
pub(crate) fn own_root() -> std::path::PathBuf {
    OWN_ROOT.with(|slot| {
        let mut slot = slot.borrow_mut();
        let dir = slot.get_or_insert_with(|| tempfile::tempdir().unwrap());
        dunce::canonicalize(dir.path()).unwrap()
    })
}

#[cfg(test)]
pub(crate) fn adopt_root(root: &std::path::Path) {
    OWN_ROOT.with(|slot| *slot.borrow_mut() = None);
    OWN_KEY_OVERRIDE.with(|k| *k.borrow_mut() = Some(root.to_path_buf()));
}

#[cfg(test)]
thread_local! {
    static OWN_KEY_OVERRIDE: std::cell::RefCell<Option<std::path::PathBuf>> = const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
pub(crate) fn own_key() -> String {
    let root = OWN_KEY_OVERRIDE.with(|k| k.borrow().clone()).unwrap_or_else(own_root);
    crate::hooks::session_close::encode_project_dir(&root.to_string_lossy())
}

#[cfg(test)]
thread_local! {
    static EXTRA_SCOPE: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(test)]
pub(crate) fn scope_also(keys: &[&str]) {
    EXTRA_SCOPE.with(|extra| extra.borrow_mut().extend(keys.iter().map(|k| (*k).to_string())));
}

#[cfg(test)]
pub(crate) fn extra_scope_keys() -> Vec<String> {
    EXTRA_SCOPE.with(|extra| extra.borrow().clone())
}

#[cfg(test)]
pub(crate) fn every_project_key(home: &std::path::Path) -> Vec<String> {
    std::fs::read_dir(home.join(".claude").join("projects"))
        .map(|dir| dir.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect())
        .unwrap_or_default()
}

#[cfg(test)]
impl Drop for ScratchHome {
    fn drop(&mut self) {
        SCRATCH_HOME_DEPTH.with(|d| d.set(d.get() - 1));
        // SAFETY: see `new`.
        match &self.prior {
            Some(v) => unsafe { std::env::set_var("HOME", v) },
            None => unsafe { std::env::remove_var("HOME") },
        }
        match &self.prior_profile {
            Some(v) => unsafe { std::env::set_var("USERPROFILE", v) },
            None => unsafe { std::env::remove_var("USERPROFILE") },
        }
    }
}

#[cfg(test)]
pub(crate) struct UnherdedEnv {
    _lock: std::sync::MutexGuard<'static, ()>,
    prior: Vec<(&'static str, Option<OsString>)>,
}

#[cfg(test)]
impl UnherdedEnv {
    pub(crate) fn new() -> Self {
        let lock = herding_env_lock();
        let thin = crate::herding::run::THIN_PEER_CLAUDE_ENV.iter().map(|(k, _)| *k);
        let prior = ["BEE_HERDING_WORKER", "BEE_HERDING_JOB_ID"]
            .into_iter()
            .chain(thin)
            .map(|key| {
                let before = std::env::var_os(key);
                // SAFETY: the guard holds `herding_env_lock` for its life.
                unsafe { std::env::remove_var(key) };
                (key, before)
            })
            .collect();
        Self { _lock: lock, prior }
    }
}

#[cfg(test)]
impl Drop for UnherdedEnv {
    fn drop(&mut self) {
        for (key, before) in self.prior.drain(..) {
            // SAFETY: see `new`.
            match before {
                Some(v) => unsafe { std::env::set_var(key, v) },
                None => unsafe { std::env::remove_var(key) },
            }
        }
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
    // An unknown hook name is decided by argv alone, so it is refused
    // BEFORE the blocking stdin read below — `read_stdin_once` waits for
    // EOF, and a caller holding stdin open but silent (an in-process test
    // under a live pane socket, a miswired hook entry) would otherwise
    // hang forever on a name this build cannot serve anyway.
    if !HOOK_NAMES.contains(&name.as_str()) {
        eprintln!("bee hook: unknown hook \"{name}\"");
        return Some(ExitCode::FAILURE);
    }
    let rest: Vec<String> = args
        .get(2..)
        .unwrap_or(&[])
        .iter()
        .filter_map(|a| a.to_str().map(str::to_string))
        .collect();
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
        // Every name that reaches here passed the HOOK_NAMES membership
        // check above, and the arms cover exactly that list.
        _ => unreachable!("unknown hook names are refused before the stdin read"),
    };
    Some(match outcome {
        Outcome::Done(code) => code,
        Outcome::Delegate => emit_undecidable(&name),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bare `bee hook` (no name argument) must not panic — it must print
    /// usage and exit cleanly, nonzero because no hook name was given.
    #[test]
    fn bare_hook_prints_usage_and_does_not_panic() {
        let args = vec![OsString::from("hook")];
        let code = try_native(&args).expect("bee hook is a hook invocation");
        assert_eq!(format!("{code:?}"), format!("{:?}", ExitCode::FAILURE));
    }

    /// `bee hook --help` must print usage and exit 0 — the user asked for
    /// help, that is not an error.
    #[test]
    fn hook_help_prints_usage_and_exits_zero() {
        let args = vec![OsString::from("hook"), OsString::from("--help")];
        let code = try_native(&args).expect("bee hook --help is a hook invocation");
        assert_eq!(format!("{code:?}"), format!("{:?}", ExitCode::SUCCESS));
    }

    #[test]
    fn hook_short_help_flag_also_exits_zero() {
        let args = vec![OsString::from("hook"), OsString::from("-h")];
        let code = try_native(&args).expect("bee hook -h is a hook invocation");
        assert_eq!(format!("{code:?}"), format!("{:?}", ExitCode::SUCCESS));
    }

    /// The ONE process-wide lock for the herding env vars — shared with
    /// `hooks::activity`'s tests, which set the same variables.
    fn herding_worker_env_lock() -> std::sync::MutexGuard<'static, ()> {
        super::herding_env_lock()
    }

    pub(crate) struct MarkerEnv(Option<std::ffi::OsString>);

    impl MarkerEnv {
        pub(crate) fn set(value: Option<&str>) -> Self {
            let prior = std::env::var_os("BEE_HERDING_WORKER");
            // SAFETY: callers hold `herding_env_lock` for the guard's life.
            match value {
                Some(v) => unsafe { std::env::set_var("BEE_HERDING_WORKER", v) },
                None => unsafe { std::env::remove_var("BEE_HERDING_WORKER") },
            }
            Self(prior)
        }
    }

    impl Drop for MarkerEnv {
        fn drop(&mut self) {
            // SAFETY: see `set`.
            match self.0.take() {
                Some(v) => unsafe { std::env::set_var("BEE_HERDING_WORKER", v) },
                None => unsafe { std::env::remove_var("BEE_HERDING_WORKER") },
            }
        }
    }

    pub(crate) fn thin_repo(dir: &std::path::Path, switch: Option<bool>) {
        std::fs::create_dir_all(dir.join(".bee")).unwrap();
        std::fs::create_dir_all(dir.join(".git")).unwrap();
        std::fs::write(dir.join(".bee").join("onboarding.json"), "{}\n").unwrap();
        if let Some(on) = switch {
            std::fs::write(
                dir.join(".bee").join("config.json"),
                serde_json::json!({"dispatch": {"thin_peer_boot": on}}).to_string(),
            )
            .unwrap();
        }
    }

    pub(crate) struct LinkedRepo {
        _dirs: (tempfile::TempDir, tempfile::TempDir),
        pub(crate) main: std::path::PathBuf,
        pub(crate) work: std::path::PathBuf,
    }

    pub(crate) fn linked_repo() -> LinkedRepo {
        let dirs = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let main = dunce::canonicalize(dirs.0.path()).unwrap();
        let work = dunce::canonicalize(dirs.1.path()).unwrap();
        let gitdir = main.join(".git").join("worktrees").join("fixture");
        std::fs::create_dir_all(&gitdir).unwrap();
        std::fs::write(work.join(".git"), format!("gitdir: {}\n", gitdir.to_string_lossy())).unwrap();
        std::fs::write(gitdir.join("gitdir"), format!("{}\n", work.join(".git").to_string_lossy())).unwrap();
        for root in [&main, &work] {
            std::fs::create_dir_all(root.join(".bee")).unwrap();
            std::fs::write(root.join(".bee").join("onboarding.json"), "{}\n").unwrap();
        }
        LinkedRepo { _dirs: dirs, main, work }
    }

    #[test]
    fn an_explicit_false_in_the_main_config_turns_the_hook_off_for_a_linked_worktree() {
        let _env = UnherdedEnv::new();
        let _marker = MarkerEnv::set(Some("1"));
        let repo = linked_repo();
        assert!(thin_peer_boot(&repo.work), "absent everywhere is on");
        std::fs::write(
            repo.main.join(".bee").join("config.local.json"),
            r#"{"dispatch":{"thin_peer_boot":false}}"#,
        )
        .unwrap();
        assert!(!thin_peer_boot(&repo.work), "false only in the main config.local.json is off");
        std::fs::write(
            repo.main.join(".bee").join("config.json"),
            r#"{"dispatch":{"thin_peer_boot":true}}"#,
        )
        .unwrap();
        assert!(!thin_peer_boot(&repo.work), "the local overlay wins over a tracked true");
    }

    #[test]
    fn peer_boot_is_short_and_carries_no_dynamic_value() {
        assert!(PEER_BOOT.len() < 1500, "{} bytes", PEER_BOOT.len());
        assert!(!PEER_BOOT.chars().any(|c| c.is_ascii_digit()), "no date, id or count");
        assert!(PEER_BOOT.contains("finish command"));
    }

    #[test]
    fn thin_peer_boot_needs_the_marker_and_is_on_unless_the_switch_is_false() {
        let _guard = herding_worker_env_lock();
        let on = tempfile::tempdir().unwrap();
        thin_repo(on.path(), Some(true));
        let off = tempfile::tempdir().unwrap();
        thin_repo(off.path(), Some(false));
        let absent = tempfile::tempdir().unwrap();
        thin_repo(absent.path(), None);
        {
            let _env = MarkerEnv::set(Some("1"));
            assert!(thin_peer_boot(on.path()));
            assert!(!thin_peer_boot(off.path()));
            assert!(thin_peer_boot(absent.path()), "an absent switch is on");
        }
        let _env = MarkerEnv::set(None);
        assert!(!thin_peer_boot(on.path()), "no marker, no thin boot");
        assert!(!thin_peer_boot(absent.path()), "no marker, no thin boot");
    }

    #[test]
    fn thin_peer_switch_is_off_only_for_an_explicit_false() {
        assert!(thin_peer_switch_on(&serde_json::json!({})));
        assert!(thin_peer_switch_on(&serde_json::json!({"dispatch": {}})));
        assert!(thin_peer_switch_on(&serde_json::json!({"dispatch": {"thin_peer_boot": true}})));
        assert!(thin_peer_switch_on(&serde_json::json!({"dispatch": {"thin_peer_boot": "no"}})));
        assert!(thin_peer_switch_on(&serde_json::json!({"dispatch": {"thin_peer_boot": null}})));
        assert!(!thin_peer_switch_on(&serde_json::json!({"dispatch": {"thin_peer_boot": false}})));
    }

    #[test]
    fn only_session_init_can_open_the_gate() {
        let _guard = herding_worker_env_lock();
        let _env = MarkerEnv::set(Some("1"));
        for hook_name in HOOK_NAMES {
            if hook_name == "session-init" {
                continue;
            }
            assert!(!thin_peer_hook_open(hook_name), "{hook_name}");
        }
    }

    /// herding-worker-standalone D3: under the marker, a hook invocation
    /// exits 0 silently — no dispatch, no output. An unknown hook name
    /// would otherwise dispatch to `ExitCode::FAILURE` (see the
    /// `_ =>` arm), so a SUCCESS here proves the marker short-circuited
    /// before dispatch.
    #[test]
    fn under_the_marker_a_hook_invocation_exits_zero_silently() {
        let _guard = herding_worker_env_lock();
        let prior = std::env::var_os("BEE_HERDING_WORKER");
        // SAFETY: `herding_worker_env_lock` serializes every test in this
        // module that touches this var.
        unsafe { std::env::set_var("BEE_HERDING_WORKER", "1") };

        let args = vec![OsString::from("hook"), OsString::from("some-unknown-hook")];
        let code = try_native(&args).expect("bee hook <name> is a hook invocation");
        assert_eq!(format!("{code:?}"), format!("{:?}", ExitCode::SUCCESS));

        // SAFETY: see above.
        match prior {
            Some(v) => unsafe { std::env::set_var("BEE_HERDING_WORKER", v) },
            None => unsafe { std::env::remove_var("BEE_HERDING_WORKER") },
        }
    }

    #[test]
    fn under_the_marker_activity_and_worker_guard_reach_handlers_and_write_guard_runs_its_tree_check() {
        assert!(!marker_short_circuits("activity"));
        assert!(!marker_short_circuits("worker-guard"));
        assert!(!marker_short_circuits("write-guard"));
        assert!(!marker_short_circuits("agy-belt"));
        assert!(!marker_short_circuits("supply-chain"));
        for hook_name in HOOK_NAMES {
            if hook_name == "activity"
                || hook_name == "worker-guard"
                || hook_name == "write-guard"
                || hook_name == "agy-belt"
                || hook_name == "supply-chain"
            {
                continue;
            }
            assert!(marker_short_circuits(hook_name));
        }
        assert!(marker_short_circuits("some-unknown-hook"));
    }

    #[test]
    fn under_the_marker_agy_belt_reaches_dispatch_and_reads_stdin() {
        let _guard = herding_worker_env_lock();
        let _env = MarkerEnv::set(Some("1"));
        let mut stdin_read = false;
        let args = vec![OsString::from("hook"), OsString::from("agy-belt")];
        let code = try_native_with(&args, &mut || {
            stdin_read = true;
            br#"{"hookEventName":"PreToolUse","conversationId":"c1","toolCall":{"id":"1","name":"list_dir","args":{}}}"#.to_vec()
        })
        .expect("bee hook agy-belt is a hook invocation");
        assert!(stdin_read);
        assert_eq!(format!("{code:?}"), format!("{:?}", ExitCode::SUCCESS));
    }

    /// The guard hooks stay silent through the real entry point too:
    /// `tools-logger` under the marker returns SUCCESS from the early exit,
    /// which is the only path in `try_native` that produces no output at
    /// all — dispatch is never reached, so no hook prints and no stdin is
    /// read.
    #[test]
    fn under_the_marker_a_guard_hook_exits_zero_without_dispatch() {
        let _guard = herding_worker_env_lock();
        let prior = std::env::var_os("BEE_HERDING_WORKER");
        // SAFETY: `herding_worker_env_lock` serializes every test that
        // touches this var.
        unsafe { std::env::set_var("BEE_HERDING_WORKER", "1") };

        for hook_name in ["tools-logger", "model-guard"] {
            let args = vec![OsString::from("hook"), OsString::from(hook_name)];
            let code = try_native(&args).expect("bee hook <name> is a hook invocation");
            assert_eq!(
                format!("{code:?}"),
                format!("{:?}", ExitCode::SUCCESS),
                "{hook_name} must exit 0 silently under the marker"
            );
        }

        // SAFETY: see above.
        match prior {
            Some(v) => unsafe { std::env::set_var("BEE_HERDING_WORKER", v) },
            None => unsafe { std::env::remove_var("BEE_HERDING_WORKER") },
        }
    }

    /// herding-worker-standalone D3: without the marker, the same
    /// invocation reaches dispatch — an unknown hook name hits the `_ =>`
    /// arm and exits `FAILURE`, proving dispatch ran rather than the
    /// marker's early return.
    #[test]
    fn without_the_marker_the_same_invocation_reaches_dispatch() {
        let _guard = herding_worker_env_lock();
        let prior = std::env::var_os("BEE_HERDING_WORKER");
        // SAFETY: see `under_the_marker_a_hook_invocation_exits_zero_silently`.
        unsafe { std::env::remove_var("BEE_HERDING_WORKER") };

        let args = vec![OsString::from("hook"), OsString::from("some-unknown-hook")];
        let code = try_native(&args).expect("bee hook <name> is a hook invocation");
        assert_eq!(format!("{code:?}"), format!("{:?}", ExitCode::FAILURE));

        // SAFETY: see above.
        match prior {
            Some(v) => unsafe { std::env::set_var("BEE_HERDING_WORKER", v) },
            None => unsafe { std::env::remove_var("BEE_HERDING_WORKER") },
        }
    }
}
