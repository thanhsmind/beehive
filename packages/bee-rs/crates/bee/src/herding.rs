// herding — the bee-herding cockpit's EXECUTABLE helpers, ported off Node
// (R6a of plans/rust-port.md), plus the D17 wave/occupancy verbs below.
//
//   bee herding classify-lane <PBI-ID>   <- skills/bee-herding/scripts/classify-lane.mjs
//   bee herding interlock [--main-root P] <- skills/bee-herding/scripts/dispatch-interlock.mjs
//   bee herding command-template <key>   <- control-loop.sh's `node -e` config reader
//   bee herding herdr-result <path>      <- bootstrap-cockpit.sh's json_result
//   bee herding herdr-pane-id --label L  <- bootstrap-cockpit.sh's find_dispatch_pane
//
// Two more verbs (herding-orchestration D17) live beside these, in wave.rs:
//
//   bee herding wave      <- the bee-side entry point: turns herding.agent_command
//                             (D14 split) into a running fleet::Wave through a real
//                             HerdrBackend, then appends one row to the wave ledger.
//   bee herding occupancy <- the CLI bridge to the wave ledger's read side (D10),
//                             reachable from a markdown role for the first time.
//   bee herding record-worker <- (herding-orchestration D18) the recording verb
//                             role-dispatch.md §8 calls right after a successful
//                             spawn, so the row occupancy reads next iteration
//                             actually exists. See wave.rs.
//
//   bee herding control-loop <- (herding-orchestration D8) the Rust replacement
//                             for skills/bee-herding/scripts/control-loop.sh.
//                             See control_loop.rs — control-loop.sh was deleted
//                             by ho-14, which rewired bootstrap-cockpit.sh onto
//                             this verb; ho-15 moved the references it left.
//
//   bee herding run       <- (herding-executor D1/D2/D5/D6/D9) start one
//                             bee-ignorant external agent in a pane, wait on
//                             a file mailbox with native health-check
//                             liveness, return one structured result. See
//                             run.rs.
//
// The next three (herdr-result, herdr-pane-id, command-template) are the cockpit
// shell scripts' inline `node -e` snippets. They
// are not bee state at all — they parse a config file and herdr's own JSON
// envelopes — but they were the only remaining reason `control-loop.sh` and
// `bootstrap-cockpit.sh` needed a Node runtime on PATH, so they move with the
// rest rather than silently breaking when the engine is deleted.
//
// These are HOST-REPO tools (the control loop runs them in whatever repo it is
// herding), so they cannot live under `bee dev …`: that namespace gates on
// `bee_source_root()` and refuses outside a bee source checkout. They are not
// bee.mjs porcelain verbs either — no Node command has ever spelled
// `bee herding …` — so, like `onboard` and `dev`, this namespace probes before
// the verb tree and can never collide with a delegated Node verb.
//
// CONTRACTS PRESERVED FROM THE .mjs (both are safety interlocks; their output
// shape and exit codes are what role-dispatch.md and control-loop.sh read):
//   classify-lane → one JSON object {pbi, lane, hard_gate_flags, lane_safe,
//     reason} on stdout, always exit 0. Fail-CLOSED: anything unclassifiable
//     (no id, unreachable fold, empty title+cos, out-of-enum status) comes back
//     lane "high-risk" / lane_safe:false with a reason naming why.
//   interlock → one JSON object {enabled, marker, main_root, reason};
//     exit 0 enabled · 3 disabled · 1 cannot-decide.
//
// The one deliberate behavioral change: classify-lane reads the PBI fold
// IN-PROCESS (verbs::backlog::fold_pbi_records) instead of spawning
// `bee backlog pbi list --json`. Same event-sourced fold over
// .bee/backlog.jsonl, one process instead of two, and the `--bee-cmd` escape
// hatch is no longer meaningful — it is accepted and ignored so any caller
// still passing it keeps working.

use serde_json::{Map, Value};
use std::collections::HashSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use run::PaneTransport;

// The append-only wave ledger (D10): one row per wave, read side (occupancy)
// and write side (append_wave). `wave` below is the CLI verb that drives a
// real wave and appends to it; `occupancy` is the CLI verb that reads it.
pub(crate) mod wave_ledger;
pub(crate) mod rounds;

// `bee herding wave` (D17) and `bee herding occupancy` — the caller that
// turns `herding.agent_command` into a running wave, and the CLI bridge to
// the ledger's read side. See `wave.rs` for both.
pub(crate) mod wave;

// `bee herding control-loop` (D8) — the Rust replacement for
// control-loop.sh. See control_loop.rs.
mod control_loop;

// The file mailbox worker-completion contract (herding-executor feature:
// mailbox layout and the self-contained-brief requirement, both locked in
// .bee/decisions.jsonl feature=herding-executor). See mailbox.rs.
pub(crate) mod mailbox;
pub(crate) mod status_digest;

// `bee herding run` (herding-executor D1/D2/D5/D6/D9) — the scope-A verb:
// spawn one bee-ignorant external agent into a pane, wait on the mailbox
// above with native health-check liveness, return one structured result.
// See run.rs.
pub(crate) mod run;

// The tmux implementation of run.rs's `PaneTransport` seam
// (tmux-herding-transport D2/D3/D4/D5): the same 13 operations, reached
// through `tmux` verbs instead of `herdr` ones, with pane status read from a
// bounded `capture-pane` and classified against marker lists held as config
// data. Selected by `herding.transport` (D1), never by env sniffing.
// See tmux.rs.
pub(crate) mod tmux;

// `bee herding pane …` / `agent-start` / `pane-id` / `result`
// (tmux-herding-cockpit D2) — the transport-neutral cockpit vocabulary a
// role document and bootstrap-cockpit.sh act through, over a
// `CockpitTransport` trait implemented for both `RealHerdr` and
// `RealTmux`. See pane_verbs.rs.
pub(crate) mod pane_verbs;

// The cross-PROCESS pane-split lock (herding-split-serialize): concurrent
// `bee herding run` processes serialize their pane split through an advisory
// lock file, because each spawn is its own OS process. See split_lock.rs.
mod split_lock;

// The interrupt and cancel verbs (herding-cockpit-completeness D1, D4):
// interrupt sends Escape and keeps the pane; cancel captures foreground pid,
// closes the pane, and confirms exit within 5 s. See job_verbs.rs.
pub(crate) mod job_verbs;
pub(crate) mod fork;
pub(crate) mod notify;
pub(crate) mod broker;
pub(crate) mod paseo;
pub(crate) mod claude_session;
pub(crate) mod paseo_state;
pub(crate) mod pi_agent_dir;

const ENABLE_BASENAME: &str = "bee-herding.enable";

pub fn try_native(args: &[OsString]) -> Option<ExitCode> {
    let strs: Vec<&str> = args.iter().map(|a| a.to_str()).collect::<Option<Vec<_>>>()?;
    if strs.first().copied() != Some("herding") {
        return None;
    }
    let (name, rest) = strs[1..].split_first()?;
    match *name {
        "classify-lane" => Some(classify_lane(rest)),
        "interlock" => Some(interlock(rest)),
        "status" => Some(status(rest)),
        "command-template" => Some(command_template(rest)),
        "herdr-result" => Some(herdr_result(rest)),
        "herdr-pane-id" => Some(herdr_pane_id(rest)),
        "pane" => Some(pane_verbs::pane(rest)),
        "agent-start" => Some(pane_verbs::agent_start(rest)),
        "pane-id" => Some(pane_verbs::pane_id(rest)),
        "result" => Some(pane_verbs::result(rest)),
        "wave" => Some(wave::wave(rest)),
        "occupancy" => Some(wave::occupancy(rest)),
        "record-worker" => Some(wave::record_worker(rest)),
        "run" => Some(run::run(rest)),
        "control-loop" => Some(control_loop::control_loop(rest)),
        "interrupt" => Some(job_verbs::interrupt(rest)),
        "cancel" => Some(job_verbs::cancel(rest)),
        "steer" => Some(job_verbs::steer(rest)),
        "fork" => Some(fork::fork(rest)),
        "notify" => Some(notify::notify(rest)),
        "permit" => Some(job_verbs::permit(rest)),
        "broker" => broker::route_broker(rest),
        "answer" => Some(broker::answer(rest)),
        _ => None,
    }
}

fn emit(obj: Map<String, Value>) {
    println!("{}", serde_json::to_string(&Value::Object(obj)).unwrap());
}

// ═══════════════════════════════════════════════════════════════════════════
// classify-lane
// ═══════════════════════════════════════════════════════════════════════════

/// One mode-gate risk flag, from bee-planning SKILL.md's "Mode Gate" section.
/// `hard_gate` marks D6's decisive subset (any single one classifies
/// high-risk); four or more of ANY flag does the same.
struct FlagRule {
    label: &'static str,
    hard_gate: bool,
    matcher: fn(&str) -> bool,
}

/// Case-insensitive substring alternation, over an already-lowercased haystack.
fn has_any(text: &str, needles: &[&str]) -> bool {
    needles.iter().any(|n| text.contains(n))
}

/// JS `\b<word>\b` — ASCII word boundaries ([A-Za-z0-9_]) on both sides, which
/// is what the .mjs's `/…/i` patterns meant. Non-ASCII letters (Vietnamese
/// diacritics) are NOT \w in JS either, so they count as boundaries here too.
fn has_word(text: &str, word: &str) -> bool {
    let is_w = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let bytes = text.as_bytes();
    let wlen = word.len();
    let mut from = 0usize;
    while let Some(off) = text[from..].find(word) {
        let start = from + off;
        let end = start + wlen;
        let before_ok = start == 0 || !is_w(prev_char(text, start));
        let after_ok = end == bytes.len() || !is_w(text[end..].chars().next().unwrap());
        if before_ok && after_ok {
            return true;
        }
        from = start + 1;
        if from >= text.len() {
            break;
        }
    }
    false
}

fn prev_char(text: &str, idx: usize) -> char {
    text[..idx].chars().next_back().unwrap_or(' ')
}

fn has_any_word(text: &str, words: &[&str]) -> bool {
    words.iter().any(|w| has_word(text, w))
}

/// JS `<a>[^\n]{0,40}<b>` — `a`, then at most 40 non-newline chars, then `b`.
fn has_near(text: &str, a: &str, b: &str) -> bool {
    let mut from = 0usize;
    while let Some(off) = text[from..].find(a) {
        let start = from + off + a.len();
        let tail = &text[start..];
        let window: String = tail.chars().take_while(|c| *c != '\n').take(40 + b.len()).collect();
        if let Some(pos) = window.find(b)
            && window[..pos].chars().count() <= 40 && !window[..pos].contains('\n') {
                return true;
            }
        from = from + off + 1;
        if from >= text.len() {
            break;
        }
    }
    false
}

const FLAG_RULES: &[FlagRule] = &[
    FlagRule {
        label: "auth",
        hard_gate: true,
        // \bauthentication\b | \bauth\b(?!ori) | đăng nhập | xác thực
        // (the (?!ori) is redundant: \bauth\b already excludes "authoriz…")
        matcher: |t| has_any_word(t, &["authentication", "auth"]) || has_any(t, &["đăng nhập", "xác thực"]),
    },
    FlagRule {
        label: "authorization",
        hard_gate: true,
        matcher: |t| {
            has_any_word(t, &["authorize", "authorization", "authorized", "authorizing", "authz"])
                || has_any(t, &["phân quyền", "ủy quyền", "uỷ quyền", "quyền truy cập"])
        },
    },
    FlagRule {
        label: "data model / data loss",
        hard_gate: true,
        matcher: |t| {
            has_any_word(t, &["data loss", "data model"])
                || has_any(
                    t,
                    &[
                        "drop table",
                        "xóa dữ liệu",
                        "xoá dữ liệu",
                        "mất dữ liệu",
                        "schema change",
                        "schema migration",
                        "mô hình dữ liệu",
                    ],
                )
        },
    },
    FlagRule {
        label: "audit/security",
        hard_gate: true,
        matcher: |t| {
            has_any_word(t, &["audit", "security"])
                || has_any(t, &["bảo mật", "an ninh", "lỗ hổng", "vulnerab"])
        },
    },
    FlagRule {
        label: "external systems / external provider",
        hard_gate: true,
        matcher: |t| {
            has_any(
                t,
                &[
                    "external provider",
                    "external system",
                    "external service",
                    "external api",
                    "third-party",
                    "third party",
                    "bên ngoài",
                    "nhà cung cấp",
                    "dịch vụ ngoài",
                ],
            )
        },
    },
    FlagRule {
        label: "public contracts",
        hard_gate: false,
        matcher: |t| {
            has_any(t, &["public contract", "breaking change", "api contract", "hợp đồng công khai"])
        },
    },
    FlagRule {
        label: "cross-platform",
        hard_gate: false,
        matcher: |t| {
            has_any(t, &["cross-platform", "đa nền tảng"])
                || has_near(t, "windows", "macos")
                || has_near(t, "windows", "linux")
                || has_near(t, "macos", "windows")
                || has_near(t, "macos", "linux")
        },
    },
    FlagRule {
        label: "changes behavior an existing test asserts",
        hard_gate: false,
        matcher: |t| {
            has_any(t, &["existing test", "covered contract", "kiểm thử hiện có", "test hiện có"])
        },
    },
    FlagRule {
        label: "weakening/deleting/replacing existing proof (validation removal)",
        hard_gate: true,
        matcher: |t| {
            has_any_word(t, &["weaken", "weakening"])
                || has_any(
                    t,
                    &[
                        "remove validation",
                        "skip validation",
                        "bỏ qua kiểm tra",
                        "gỡ bỏ kiểm tra",
                        "gỡ bỏ validation",
                        "xoá test",
                        "xóa test",
                        "xoá proof",
                        "xóa proof",
                    ],
                )
        },
    },
    FlagRule {
        label: "multi-domain",
        hard_gate: false,
        matcher: |t| has_any(t, &["multi-domain", "multiple domains", "nhiều domain", "đa lĩnh vực"]),
    },
];

const PBI_STATUSES: [&str; 5] = ["proposed", "in-flight", "parked", "done", "declined"];

fn result_object(
    pbi: &str,
    lane: &str,
    hard_gate_flags: Vec<String>,
    lane_safe: bool,
    reason: String,
) -> Map<String, Value> {
    let mut m = Map::new();
    m.insert("pbi".into(), Value::String(pbi.to_string()));
    m.insert("lane".into(), Value::String(lane.to_string()));
    m.insert(
        "hard_gate_flags".into(),
        Value::Array(hard_gate_flags.into_iter().map(Value::String).collect()),
    );
    m.insert("lane_safe".into(), Value::Bool(lane_safe));
    m.insert("reason".into(), Value::String(reason));
    m
}

fn unclassifiable(pbi: &str, reason: String) -> ExitCode {
    emit(result_object(pbi, "high-risk", Vec::new(), false, reason));
    ExitCode::SUCCESS
}

fn classify_lane(flags: &[&str]) -> ExitCode {
    let mut pbi: Option<&str> = None;
    let mut i = 0usize;
    while i < flags.len() {
        // `--bee-cmd X` is accepted and ignored: the fold is read in-process
        // now, so there is no child `bee` to point anywhere.
        if flags[i] == "--bee-cmd" {
            i += 2;
            continue;
        }
        if pbi.is_none() {
            pbi = Some(flags[i]);
        }
        i += 1;
    }
    let Some(pbi) = pbi else {
        return unclassifiable("", "no PBI id provided on the command line".to_string());
    };

    let cwd = match std::env::current_dir() {
        Ok(d) => d,
        Err(e) => {
            return unclassifiable(pbi, format!("cannot read the PBI fold: cwd unreadable: {e}"));
        }
    };
    let root = match crate::roots::resolve_store_root_worktree(&cwd) {
        crate::roots::RootsWt::Go(r) => r.root,
        _ => {
            return unclassifiable(
                pbi,
                "cannot read the PBI fold: no bee repo root found (no .bee/onboarding.json or .git up the tree), or the worktree link is broken".to_string(),
            );
        }
    };
    let Some(records) = crate::verbs::backlog::fold_pbi_records(&root) else {
        return unclassifiable(
            pbi,
            "cannot read the PBI fold: .bee/backlog.jsonl has a line that could not be parsed as JSON".to_string(),
        );
    };

    let Some(record) = records.iter().find(|r| r.get("id").and_then(Value::as_str) == Some(pbi))
    else {
        return unclassifiable(pbi, format!("no matching PBI found for {pbi} in the fold"));
    };

    let title = record.get("title").and_then(Value::as_str).unwrap_or("");
    let cos = record.get("cos").and_then(Value::as_str).unwrap_or("");
    let text = [title, cos]
        .iter()
        .filter(|p| !p.is_empty())
        .cloned()
        .collect::<Vec<_>>()
        .join(" ");
    let text = text.trim();
    if text.is_empty() {
        return unclassifiable(
            pbi,
            format!("record for {pbi} has empty or unparseable text (no title or cos found)"),
        );
    }
    match record.get("status") {
        None | Some(Value::Null) => {}
        Some(Value::String(s)) if PBI_STATUSES.contains(&s.as_str()) => {}
        Some(other) => {
            let shown = match other {
                Value::String(s) => s.clone(),
                v => v.to_string(),
            };
            return unclassifiable(
                pbi,
                format!("record for {pbi} has out-of-enum status \"{shown}\""),
            );
        }
    }

    let lowered = text.to_lowercase();
    let matched: Vec<&FlagRule> = FLAG_RULES.iter().filter(|r| (r.matcher)(&lowered)).collect();
    let hard: Vec<&&FlagRule> = matched.iter().filter(|r| r.hard_gate).collect();

    if !hard.is_empty() {
        let labels: Vec<String> = hard.iter().map(|r| r.label.to_string()).collect();
        let joined = labels.join(", ");
        emit(result_object(
            pbi,
            "high-risk",
            labels,
            false,
            format!("hard-gate flag matched: {joined}"),
        ));
        return ExitCode::SUCCESS;
    }

    if matched.len() >= 4 {
        let joined = matched.iter().map(|r| r.label).collect::<Vec<_>>().join(", ");
        emit(result_object(
            pbi,
            "high-risk",
            Vec::new(),
            false,
            format!(
                "{} mode-gate risk flags matched (4+ classifies high-risk): {joined}",
                matched.len()
            ),
        ));
        return ExitCode::SUCCESS;
    }

    // 0-1 flags -> tiny/small; 2-3 -> standard (bee-planning Mode Gate). The
    // tiny/small split further depends on a product-file count this command
    // cannot see from backlog text alone, so 0-1 flags reports the safer
    // (larger) of the two, "small".
    let lane = if matched.len() >= 2 { "standard" } else { "small" };
    let reason = if matched.is_empty() {
        "no mode-gate risk flags matched in title/cos text".to_string()
    } else {
        let joined = matched.iter().map(|r| r.label).collect::<Vec<_>>().join(", ");
        format!(
            "{} mode-gate risk flag(s) matched, below the high-risk threshold: {joined}",
            matched.len()
        )
    };
    emit(result_object(pbi, lane, Vec::new(), true, reason));
    ExitCode::SUCCESS
}

// ═══════════════════════════════════════════════════════════════════════════
// interlock
// ═══════════════════════════════════════════════════════════════════════════

fn interlock_object(
    enabled: bool,
    marker: Option<&str>,
    main_root: Option<&str>,
    reason: String,
) -> Map<String, Value> {
    let mut m = Map::new();
    m.insert("enabled".into(), Value::Bool(enabled));
    m.insert(
        "marker".into(),
        marker.map(|p| Value::String(p.to_string())).unwrap_or(Value::Null),
    );
    m.insert(
        "main_root".into(),
        main_root.map(|p| Value::String(p.to_string())).unwrap_or(Value::Null),
    );
    m.insert("reason".into(), Value::String(reason));
    m
}

/// Resolve the MAIN checkout root the same way bootstrap's §1 does: the shared
/// .git common dir, correct whether invoked from main or a linked worktree.
/// An explicit --main-root always wins.
pub(crate) fn resolve_main_root(explicit: Option<&str>) -> Option<PathBuf> {
    if let Some(p) = explicit {
        return Some(PathBuf::from(p));
    }
    let out = Command::new("git")
        .args(["rev-parse", "--path-format=absolute", "--git-common-dir"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if s.is_empty() {
        return None;
    }
    // strip the trailing "/.git" (or ".git") to get the worktree root
    Path::new(&s).parent().map(Path::to_path_buf)
}

pub(crate) fn enable_marker_state(explicit: Option<&str>) -> Map<String, Value> {
    let Some(main_root) = resolve_main_root(explicit) else {
        return interlock_object(
            false,
            None,
            None,
            "could not resolve the MAIN checkout root (no --main-root given and `git rev-parse --git-common-dir` failed) — refusing to enable dispatch".to_string(),
        );
    };

    let marker = main_root.join(".bee").join("tmp").join(ENABLE_BASENAME);
    // Node's path.join normalizes the WHOLE result to the platform separator,
    // including the forward slashes `git rev-parse --path-format=absolute`
    // hands back on win32. Rust's PathBuf::join only appends, so normalize the
    // rendered string to keep the marker path byte-identical to the .mjs's.
    let marker_str = if cfg!(windows) {
        marker.display().to_string().replace('/', "\\")
    } else {
        marker.display().to_string()
    };

    let main_root_str = main_root.display().to_string();

    if marker.exists() {
        interlock_object(
            true,
            Some(&marker_str),
            Some(&main_root_str),
            format!("owner enable marker present ({marker_str}) — dispatch may build a dispatchable set this iteration"),
        )
    } else {
        interlock_object(
            false,
            Some(&marker_str),
            Some(&main_root_str),
            format!("no owner enable marker at {marker_str} — dispatch MUST NOT build a dispatchable set (D10). The owner enables the loop with: touch {marker_str}"),
        )
    }
}

fn interlock(flags: &[&str]) -> ExitCode {
    let mut explicit: Option<&str> = None;
    let mut i = 0usize;
    while i < flags.len() {
        if flags[i] == "--main-root" {
            explicit = flags.get(i + 1).copied();
            i += 2;
            continue;
        }
        i += 1;
    }

    let obj = enable_marker_state(explicit);
    let enabled = obj.get("enabled").and_then(Value::as_bool) == Some(true);
    let main_root_missing = obj.get("main_root").map(Value::is_null).unwrap_or(true);
    emit(obj);

    if main_root_missing {
        ExitCode::from(1)
    } else if enabled {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(3)
    }
}

/// tmux-herding-transport D1: which terminal multiplexer bee reaches a worker
/// pane through. Selected by ONE config key (`herding.transport`) and never by
/// sniffing the environment — a session nested in both tools must not pick by
/// accident.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TransportKind {
    Herdr,
    Tmux,
}

impl TransportKind {
    pub(crate) fn as_str(&self) -> &'static str {
        match self {
            TransportKind::Herdr => "herdr",
            TransportKind::Tmux => "tmux",
        }
    }
}

/// tmux-herding-transport D1: read `herding.transport` out of an already-parsed
/// `.bee/config.json`. Absent is herdr — the byte-identical default. Anything
/// that is not one of the two legal spellings is a typed refusal naming both,
/// never a silent fallback: a typo'd transport must not quietly run the other
/// one.
pub(crate) fn transport_kind(cfg: &Value) -> Result<TransportKind, String> {
    match cfg.get("herding").and_then(|h| h.get("transport")) {
        None => Ok(TransportKind::Herdr),
        Some(Value::String(s)) if s == "herdr" => Ok(TransportKind::Herdr),
        Some(Value::String(s)) if s == "tmux" => Ok(TransportKind::Tmux),
        Some(other) => Err(format!(
            "herding.transport is {other} — the only legal values are \"herdr\" and \"tmux\""
        )),
    }
}

/// `transport_kind` over `<main_root>/.bee/config.json`. A missing or
/// unparseable file reads as herdr — the same fail-open posture
/// `read_command_template_tokens` below takes for the same file, so a repo with
/// no config at all keeps the pre-tmux behavior exactly.
pub(crate) fn transport_kind_at(main_root: &Path) -> Result<TransportKind, String> {
    transport_kind(&crate::state::read_config_value(main_root))
}

/// herding-stall-ceiling D1: the optional `herding.ceiling_seconds` knob.
/// `bee herding run --ceiling` defaults to 6 hours and `--idle-timeout` only
/// counts a DEAD heartbeat, so a worker that reads file after file without
/// ever editing keeps its heartbeat alive and is never stopped (cell sbd-4:
/// "read for ~50 minutes without a single edit"). This key is the wall-clock
/// cap `dispatch prepare` writes onto the herding command so the leader gets
/// its pane back on a schedule it chose.
///
/// Fail-open like every other read of this file: a missing key, an
/// unparseable file, a non-integer, or a value outside 1..=21600 reads as
/// None and the command stays byte-identical to before this key existed.
pub(crate) fn ceiling_seconds(cfg: &Value) -> Option<u64> {
    cfg.get("herding")
        .and_then(|h| h.get("ceiling_seconds"))
        .and_then(|v| v.as_u64())
        .filter(|n| (1..=21_600).contains(n))
}

/// `ceiling_seconds` over `<main_root>/.bee/config.json`.
pub(crate) fn ceiling_seconds_at(main_root: &Path) -> Option<u64> {
    ceiling_seconds(&crate::state::read_config_value(main_root))
}

pub(crate) fn stall_after_secs(cfg: &Value) -> u64 {
    cfg.get("herding")
        .and_then(|h| h.get("stall_after_secs"))
        .and_then(Value::as_u64)
        .filter(|n| *n >= 1)
        .unwrap_or(900)
}

fn stall_after_secs_at(main_root: &Path) -> u64 {
    stall_after_secs(&crate::state::read_config_value(main_root))
}

fn worktree_fingerprint(cwd: &str) -> Option<String> {
    use sha2::{Digest, Sha256};
    let git = |args: &[&str]| -> Option<Vec<u8>> {
        let out = Command::new("git").arg("-C").arg(cwd).args(args).output().ok()?;
        out.status.success().then_some(out.stdout)
    };
    let head = git(&["rev-parse", "HEAD"])?;
    let diff = git(&["diff", "HEAD"])?;
    Some(format!("{}:{:x}", String::from_utf8_lossy(&head).trim(), Sha256::digest(&diff)))
}

fn update_job_record(bee_dir: &Path, job_id: &str, fields: Vec<(&str, Value)>) {
    let path = mailbox::job_path(bee_dir, job_id);
    if let crate::fsutil::ReadJson::Parsed(Value::Object(mut obj)) = crate::fsutil::read_json(&path) {
        for (key, value) in fields {
            obj.insert(key.into(), value);
        }
        let _ = crate::fsutil::write_json_atomic(&path, &Value::Object(obj));
    }
}

fn ms_to_utc(ms: i64) -> chrono::DateTime<chrono::Utc> {
    chrono::DateTime::from_timestamp_millis(ms).unwrap_or_else(chrono::Utc::now)
}

fn diff_frozen_secs(bee_dir: &Path, job_id: &str, job_obj: &Map<String, Value>, now_ms: i64) -> Option<u64> {
    if job_obj.get("read_only").and_then(Value::as_bool) == Some(true) {
        return None;
    }
    let fingerprint = worktree_fingerprint(job_obj.get("cwd")?.as_str()?)?;
    let since_ms = job_obj
        .get("diff_fingerprint_since")
        .and_then(Value::as_str)
        .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
        .map(|dt| dt.timestamp_millis());
    match since_ms {
        Some(since) if job_obj.get("diff_fingerprint").and_then(Value::as_str) == Some(fingerprint.as_str()) => {
            Some((now_ms.saturating_sub(since).max(0) / 1000) as u64)
        }
        _ => {
            let since = ms_to_utc(now_ms).to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
            update_job_record(
                bee_dir,
                job_id,
                vec![("diff_fingerprint", Value::String(fingerprint)), ("diff_fingerprint_since", Value::String(since))],
            );
            Some(0)
        }
    }
}

fn stall_word(
    bee_dir: &Path,
    job_id: &str,
    job_obj: &Map<String, Value>,
    activity_stale: bool,
    working: bool,
    now_ms: i64,
) -> Option<&'static str> {
    let main_root = bee_dir.parent().unwrap_or(bee_dir);
    let reason = if activity_stale {
        Some(("activity", 0))
    } else if working {
        diff_frozen_secs(bee_dir, job_id, job_obj, now_ms)
            .filter(|secs| *secs > stall_after_secs_at(main_root))
            .map(|secs| ("no_diff_progress", secs))
    } else {
        None
    };
    let last_status = job_obj.get("last_status").and_then(Value::as_str);
    let Some((reason, secs)) = reason else {
        if last_status != Some("stalled") {
            return None;
        }
        mailbox::transition_status(bee_dir, job_id, "recovered");
        return Some("recovered");
    };
    let new_stretch = last_status != Some("stalled") || job_obj.get("stall_reason").and_then(Value::as_str) != Some(reason);
    update_job_record(bee_dir, job_id, vec![("stall_reason", Value::String(reason.into()))]);
    mailbox::transition_status(bee_dir, job_id, "stalled");
    if new_stretch && reason == "no_diff_progress" {
        let text = format!(
            "bee: stalled — no_diff_progress for {secs}s; observe only, nothing was stopped; check with bee herding status"
        );
        let _ = notify::append_message(main_root, Some(job_id), "progress", &text, None, ms_to_utc(now_ms));
    }
    Some("stalled")
}

fn insert_stall_reason(job_map: &mut Map<String, Value>, bee_dir: &Path, job_id: &str, status: &str) -> String {
    if status != "stalled" {
        return String::new();
    }
    let crate::fsutil::ReadJson::Parsed(job) = crate::fsutil::read_json(&mailbox::job_path(bee_dir, job_id)) else {
        return String::new();
    };
    let Some(reason) = job.get("stall_reason").and_then(Value::as_str) else {
        return String::new();
    };
    job_map.insert("stall_reason".into(), Value::String(reason.into()));
    format!(" stall_reason={reason}")
}

/// The herdr-only spelling every pre-tmux caller and test uses: unchanged
/// behavior, now one delegation deep. Production reaches the probe through
/// `transport_state_for` with the configured kind, so this name survives for
/// its callers' sake (tests, and any herdr-only caller added later).
#[allow(dead_code)]
pub(crate) fn transport_state_with(lookup: impl Fn(&str) -> Option<String>) -> Map<String, Value> {
    transport_state_for(TransportKind::Herdr, lookup)
}

/// tmux-herding-transport D1: the transport-reachability probe for a KNOWN
/// transport. `kind` comes from the config key, never from the env — with the
/// key absent this is the herdr arm and the tmux variables are never read.
pub(crate) fn transport_state_for(
    kind: TransportKind,
    lookup: impl Fn(&str) -> Option<String>,
) -> Map<String, Value> {
    let (ready, reason, pane_val) = match kind {
        TransportKind::Herdr => {
            let herdr_env = lookup("HERDR_ENV");
            let pane_id = lookup("HERDR_PANE_ID").filter(|s| !s.trim().is_empty());

            match (herdr_env.as_deref(), pane_id) {
                (Some("1"), Some(pid)) => (
                    true,
                    format!("HERDR_ENV=1 and HERDR_PANE_ID={pid} are set"),
                    Value::String(pid),
                ),
                (Some("1"), None) => (
                    false,
                    "HERDR_ENV=1 is set but HERDR_PANE_ID is empty or not set".to_string(),
                    Value::Null,
                ),
                (Some(other), pid) => (
                    false,
                    format!("HERDR_ENV is {other:?} (expected '1')"),
                    pid.map(Value::String).unwrap_or(Value::Null),
                ),
                (None, pid) => (
                    false,
                    "HERDR_ENV is not set — this session is not inside a herdr pane".to_string(),
                    pid.map(Value::String).unwrap_or(Value::Null),
                ),
            }
        }
        TransportKind::Tmux => {
            // tmux exports $TMUX (socket,pid,session) to every pane and
            // $TMUX_PANE (the pane id) — both non-empty is "inside a pane".
            let tmux = lookup("TMUX").filter(|s| !s.trim().is_empty());
            let pane_id = lookup("TMUX_PANE").filter(|s| !s.trim().is_empty());

            match (tmux, pane_id) {
                (Some(_), Some(pane)) => (
                    true,
                    format!("TMUX and TMUX_PANE={pane} are set"),
                    Value::String(pane),
                ),
                (Some(_), None) => (
                    false,
                    "TMUX is set but TMUX_PANE is empty or not set".to_string(),
                    Value::Null,
                ),
                (None, pane) => (
                    false,
                    "TMUX is not set — this session is not inside a tmux pane".to_string(),
                    pane.map(Value::String).unwrap_or(Value::Null),
                ),
            }
        }
    };

    let mut m = Map::new();
    m.insert("ready".into(), Value::Bool(ready));
    m.insert("reason".into(), Value::String(reason));
    m.insert("pane_id".into(), pane_val);
    // Additive: `bee herding status --json` gains transport.kind; every key
    // above keeps its pre-tmux value.
    m.insert("kind".into(), Value::String(kind.as_str().to_string()));
    m
}

/// The probe `bee herding status` runs. The main root resolves exactly the way
/// the surrounding `status` does (`--main-root`, else the git common dir); an
/// unresolvable root falls open to herdr, and a bad `herding.transport` value
/// is reported as not-ready with the refusal text as the reason — never a
/// panic.
fn transport_state(explicit: Option<&str>) -> Map<String, Value> {
    let kind = match resolve_main_root(explicit) {
        Some(main_root) => transport_kind_at(&main_root),
        None => Ok(TransportKind::Herdr),
    };
    match kind {
        Ok(kind) => transport_state_for(kind, |k| std::env::var(k).ok()),
        Err(reason) => {
            let mut m = Map::new();
            m.insert("ready".into(), Value::Bool(false));
            m.insert("reason".into(), Value::String(reason));
            m.insert("pane_id".into(), Value::Null);
            m.insert("kind".into(), Value::Null);
            m
        }
    }
}

fn parse_brief_filename(name: &str) -> Option<u32> {
    let digits = name.strip_prefix("brief-")?.strip_suffix(".txt")?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse::<u32>().ok()
}

fn compute_job_status(
    bee_dir: &Path,
    job_id: &str,
    job_obj: &Map<String, Value>,
    result_round: Option<u32>,
    pane_id: Option<&str>,
    round: u32,
    now_ms: i64,
    transport: Option<&dyn PaneTransport>,
) -> String {
    // 1. A job with a result file shows its result status
    if let Some(res_round) = result_round {
        let path = mailbox::result_path(bee_dir, job_id, res_round);
        if let crate::fsutil::ReadJson::Parsed(Value::Object(map)) = crate::fsutil::read_json(&path)
            && let Some(status) = map.get("status").and_then(Value::as_str) {
                return status.to_string();
            }
        return "done".to_string();
    }

    // 2. D2 word: stale activity + Alive -> stalled
    let is_stale_activity = match std::fs::read_to_string(mailbox::activity_path(bee_dir, job_id)) {
        Ok(text) => match serde_json::from_str::<Value>(&text) {
            Ok(v) => {
                let round_matches = v
                    .get("round")
                    .and_then(Value::as_u64)
                    .map(|r| r as u32)
                    .is_none_or(|r| r >= round);
                let at_ms = v
                    .get("at")
                    .and_then(Value::as_str)
                    .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
                    .map(|dt| dt.timestamp_millis());
                round_matches
                    && at_ms.is_some_and(|at| {
                        now_ms.saturating_sub(at)
                            > mailbox::ACTIVITY_FRESHNESS_SECS.saturating_mul(1000)
                    })
            }
            Err(_) => false,
        },
        Err(_) => false,
    };

    let is_alive = match (transport, pane_id) {
        (Some(t), Some(p)) => matches!(t.process_info(p), run::Liveness::Alive { .. }),
        _ => false,
    };

    let existing_word = match std::fs::read_to_string(mailbox::activity_path(bee_dir, job_id))
        .ok()
        .and_then(|t| mailbox::parse_activity_text(&t, round, now_ms))
    {
        Some(mailbox::ActivityState::Working) => "working".to_string(),
        Some(mailbox::ActivityState::Blocked) | Some(mailbox::ActivityState::WaitingInput) => {
            "blocked".to_string()
        }
        Some(mailbox::ActivityState::Idle) => "idle".to_string(),
        Some(mailbox::ActivityState::Exited) => "exited".to_string(),
        None => {
            if let Some(t) = transport {
                t.agent_status(job_id).unwrap_or_else(|| "working".to_string())
            } else {
                "working".to_string()
            }
        }
    };
    if let Some(word) = stall_word(
        bee_dir,
        job_id,
        job_obj,
        is_stale_activity && is_alive,
        existing_word == "working",
        now_ms,
    ) {
        return word.to_string();
    }
    mailbox::transition_status(bee_dir, job_id, &existing_word);
    existing_word
}

fn job_usage(bee_dir: &Path, job_id: &str) -> Option<(u64, u64)> {
    let text = std::fs::read_to_string(mailbox::activity_path(bee_dir, job_id)).ok()?;
    let record: Value = serde_json::from_str(&text).ok()?;
    let path = record.get("transcript_path")?.as_str()?;
    crate::devtools::statusline::context_and_turns(path)
}

fn fmt_ctx(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1e6)
    } else if n >= 1_000 {
        format!("{:.1}k", n as f64 / 1e3)
    } else {
        n.to_string()
    }
}

fn insert_steer(job_map: &mut Map<String, Value>, job_obj: &Map<String, Value>) -> String {
    let mut disp = String::new();
    for key in ["session_id", "steer_to"] {
        if let Some(v) = job_obj.get(key).and_then(Value::as_str).map(str::trim).filter(|v| !v.is_empty()) {
            job_map.insert(key.into(), Value::String(v.to_string()));
            disp.push_str(&format!(" {key}={v}"));
        }
    }
    disp
}

fn insert_read_only(job_map: &mut Map<String, Value>, job_obj: &Map<String, Value>, is_paseo: bool) -> String {
    if job_obj.get("read_only").and_then(Value::as_bool) != Some(true) {
        return String::new();
    }
    let state = if is_paseo { "enforced" } else { "not-enforced" };
    job_map.insert("read_only".into(), Value::String(state.into()));
    format!(" read_only={state}")
}

fn insert_usage(job_map: &mut Map<String, Value>, usage: Option<(u64, u64)>, job_obj: &Map<String, Value>) -> String {
    job_map.insert("ctx_tokens".into(), usage.map_or(Value::Null, |(c, _)| c.into()));
    job_map.insert("turns".into(), usage.map_or(Value::Null, |(_, t)| t.into()));
    let mut disp = usage.map_or(String::new(), |(c, t)| format!(" ctx={} turns={t}", fmt_ctx(c)));
    if let Some(mode) = job_obj.get("paseo_mode_observed") {
        job_map.insert("paseo_mode_observed".into(), mode.clone());
    }
    if let Some(Value::Object(u)) = job_obj.get("usage") {
        let tokens = u.get("total_tokens").cloned().unwrap_or(Value::Null);
        let cost = u.get("cost_usd").cloned().unwrap_or(Value::Null);
        if let Some(t) = tokens.as_u64() {
            disp.push_str(&format!(" tokens={}", fmt_ctx(t)));
        }
        if let Some(c) = cost.as_f64() {
            disp.push_str(&format!(" cost=${c:.4}"));
        }
        job_map.insert("tokens".into(), tokens);
        job_map.insert("cost_usd".into(), cost);
    }
    disp
}

fn insert_events(job_map: &mut Map<String, Value>, bee_dir: &Path, job_id: &str) -> String {
    let control = bee_dir.parent().map(crate::verbs::supervisor::control_root_path).unwrap_or_else(|| bee_dir.to_path_buf());
    let events = crate::verbs::detector::events_for_job(&control, job_id);
    let mut counts: std::collections::BTreeMap<String, u64> = std::collections::BTreeMap::new();
    for event in &events {
        *counts.entry(event.signal.clone()).or_insert(0) += 1;
    }
    let judged = crate::verbs::detector::judged_event_ids(&control);
    let unjudged = events.iter().filter(|e| !judged.contains(&e.id)).count();
    let mut obj = Map::new();
    for (signal, count) in &counts {
        obj.insert(signal.clone(), Value::Number((*count).into()));
    }
    job_map.insert("events".into(), Value::Object(obj));
    job_map.insert("unjudged".into(), Value::Number(unjudged.into()));
    if counts.is_empty() {
        return String::new();
    }
    let parts: Vec<String> = counts.iter().map(|(signal, count)| format!("{signal}:{count}")).collect();
    format!(" events={} unjudged={unjudged}", parts.join(","))
}

fn parked_reason(job_id: &str, mode: Option<&str>, permissions: &[(String, String)]) -> String {
    let tools: Vec<&str> = permissions
        .iter()
        .map(|(id, tool)| if tool.is_empty() { id.as_str() } else { tool.as_str() })
        .collect();
    let tool = if tools.is_empty() { "unknown".to_string() } else { tools.join(",") };
    format!(
        "waiting on permission for {tool} in mode {} — unblock: bee herding permit {job_id} allow|deny",
        mode.unwrap_or("unknown")
    )
}

fn collect_jobs(
    bee_dir: &Path,
    _main_root: &Path,
    transport: Option<&dyn PaneTransport>,
    paseo_cli: Option<&dyn paseo::PaseoCli>,
) -> (Vec<Value>, Vec<String>) {
    let mailbox_base = bee_dir.join("mailbox");
    let rd = match std::fs::read_dir(&mailbox_base) {
        Ok(rd) => rd,
        Err(_) => return (Vec::new(), Vec::new()),
    };

    let mut job_dirs: Vec<PathBuf> = rd
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_dir())
        .collect();
    job_dirs.sort();

    let now_ms = chrono::Utc::now().timestamp_millis();
    let mut jobs_json = Vec::new();
    let mut plain_lines = Vec::new();

    for job_dir in job_dirs {
        let job_id = match job_dir.file_name().and_then(|n| n.to_str()) {
            Some(id) => id.to_string(),
            None => continue,
        };

        let jp = mailbox::job_path(bee_dir, &job_id);
        let job_obj = match crate::fsutil::read_json(&jp) {
            crate::fsutil::ReadJson::Parsed(Value::Object(m)) => m,
            _ => continue,
        };

        let is_paseo = job_obj.get("transport").and_then(Value::as_str) == Some("paseo");
        if is_paseo {
            let paseo_agent_id = job_obj
                .get("paseo_agent_id")
                .and_then(Value::as_str)
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());

            let entries: Vec<String> = match std::fs::read_dir(&job_dir) {
                Ok(entries) => entries
                    .filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().into_owned()))
                    .collect(),
                Err(_) => Vec::new(),
            };

            let brief_round = entries.iter().filter_map(|n| parse_brief_filename(n)).max();
            let result_round = mailbox::latest_result_round(&entries);
            let job_round = job_obj.get("round").and_then(Value::as_u64).map(|r| r as u32);
            let round = brief_round.or(result_round).or(job_round).unwrap_or(1);

            let (mark_str, mark_reason_str) = match mailbox::read_mark(bee_dir, &job_id) {
                Some((m, r)) => (Some(m.as_str().to_string()), r),
                None => (None, None),
            };

            let mut permissions = Vec::new();
            let mut inspect_opt = None;
            let finished = mark_str.is_some() || result_round.is_some_and(|r| r >= round);
            let paseo_state = if finished {
                "finished".to_string()
            } else if let (Some(cli), Some(agent_id)) = (paseo_cli, paseo_agent_id.as_deref()) {
                match cli.call(&paseo::inspect_argv(agent_id)) {
                    Ok(ref out) => {
                        let parsed = paseo::parse_inspect_full(out);
                        let state = match parsed.as_ref().and_then(|i| i.state) {
                            Some(paseo::PaseoState::Working) => "working".to_string(),
                            Some(paseo::PaseoState::Idle) => "idle".to_string(),
                            Some(paseo::PaseoState::Blocked) => {
                                permissions = paseo::parse_pending_permissions(out);
                                "blocked".to_string()
                            }
                            Some(paseo::PaseoState::Dead) => "dead".to_string(),
                            None => "unknown".to_string(),
                        };
                        inspect_opt = parsed;
                        state
                    }
                    Err(_) => "unknown".to_string(),
                }
            } else {
                "unknown".to_string()
            };

            let status = if let Some(res_round) = result_round {
                let path = mailbox::result_path(bee_dir, &job_id, res_round);
                if let crate::fsutil::ReadJson::Parsed(Value::Object(map)) = crate::fsutil::read_json(&path) {
                    if let Some(s) = map.get("status").and_then(Value::as_str) {
                        s.to_string()
                    } else {
                        "done".to_string()
                    }
                } else {
                    "done".to_string()
                }
            } else if paseo_state == "working" {
                let is_stale = inspect_opt
                    .as_ref()
                    .and_then(|i| i.updated_at.as_deref())
                    .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
                    .map(|dt| dt.timestamp_millis())
                    .is_some_and(|at| {
                        now_ms.saturating_sub(at)
                            > mailbox::ACTIVITY_FRESHNESS_SECS.saturating_mul(1000)
                    });

                stall_word(bee_dir, &job_id, &job_obj, is_stale, true, now_ms)
                    .unwrap_or_else(|| {
                        mailbox::transition_status(bee_dir, &job_id, "working");
                        "working"
                    })
                    .to_string()
            } else {
                paseo_state.clone()
            };

            let mut job_map = Map::new();
            job_map.insert("job_id".into(), Value::String(job_id.clone()));
            job_map.insert("transport".into(), Value::String("paseo".into()));
            job_map.insert(
                "paseo_agent_id".into(),
                paseo_agent_id
                    .as_ref()
                    .map(|p| Value::String(p.clone()))
                    .unwrap_or(Value::Null),
            );
            job_map.insert("pane_id".into(), Value::Null);
            job_map.insert("round".into(), Value::Number(round.into()));
            job_map.insert(
                "mark".into(),
                mark_str
                    .as_ref()
                    .map(|m| Value::String(m.clone()))
                    .unwrap_or(Value::Null),
            );
            job_map.insert(
                "mark_reason".into(),
                mark_reason_str
                    .as_ref()
                    .map(|r| Value::String(r.clone()))
                    .unwrap_or(Value::Null),
            );
            job_map.insert("status".into(), Value::String(status.clone()));
            job_map.insert("paseo_state".into(), Value::String(paseo_state.clone()));
            if paseo_state == "blocked" {
                let perms_val: Vec<Value> = permissions
                    .iter()
                    .map(|(req_id, tool)| {
                        serde_json::json!({
                            "id": req_id,
                            "request_id": req_id,
                            "tool": tool,
                        })
                    })
                    .collect();
                job_map.insert("permissions".into(), Value::Array(perms_val));
            }
            let parked = paseo_state == "blocked"
                && inspect_opt
                    .as_ref()
                    .and_then(|i| i.updated_at.as_deref())
                    .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
                    .is_some_and(|dt| {
                        now_ms.saturating_sub(dt.timestamp_millis())
                            > mailbox::ACTIVITY_FRESHNESS_SECS.saturating_mul(1000)
                    });
            let parked_disp = if parked {
                let mode = inspect_opt
                    .as_ref()
                    .and_then(|i| i.mode.as_deref())
                    .or_else(|| job_obj.get("paseo_mode_observed").and_then(Value::as_str));
                let reason = parked_reason(&job_id, mode, &permissions);
                job_map.insert("parked".into(), Value::Bool(true));
                job_map.insert("parked_reason".into(), Value::String(reason.clone()));
                format!(" parked=true parked_reason=\"{reason}\"")
            } else {
                String::new()
            };

            let model_mismatch = job_obj
                .get("paseo_model_mismatch")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            job_map.insert("model_mismatch".into(), Value::Bool(model_mismatch));

            let paseo_model_observed = match job_obj.get("paseo_model_observed") {
                Some(Value::String(s)) => Value::String(s.clone()),
                _ => Value::Null,
            };
            job_map.insert("paseo_model_observed".into(), paseo_model_observed);
            let usage_disp = insert_steer(&mut job_map, &job_obj)
                + &insert_stall_reason(&mut job_map, bee_dir, &job_id, &status)
                + &insert_read_only(&mut job_map, &job_obj, true)
                + &insert_usage(&mut job_map, job_usage(bee_dir, &job_id), &job_obj)
                + &insert_events(&mut job_map, bee_dir, &job_id)
                + &notify::insert_messages(&mut job_map, &job_dir);

            jobs_json.push(Value::Object(job_map));

            let mark_disp = mark_str.as_deref().unwrap_or("null");
            let reason_disp = mark_reason_str.as_deref().unwrap_or("null");
            let agent_disp = paseo_agent_id.as_deref().unwrap_or("null");
            let perm_disp = if paseo_state == "blocked" && !permissions.is_empty() {
                let parts: Vec<String> = permissions
                    .iter()
                    .map(|(id, tool)| format!("{id}:{tool}"))
                    .collect();
                format!(" permissions={}", parts.join(","))
            } else {
                String::new()
            };
            let mismatch_disp = if model_mismatch {
                " model_mismatch=true"
            } else {
                ""
            };
            plain_lines.push(format!(
                "{job_id}: transport=paseo paseo_agent_id={agent_disp} round={round} mark={mark_disp} mark_reason={reason_disp} status={status} paseo_state={paseo_state}{perm_disp}{parked_disp}{mismatch_disp}{usage_disp}"
            ));
            continue;
        }

        let pane_id = job_obj
            .get("pane_id")
            .and_then(Value::as_str)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        let entries: Vec<String> = match std::fs::read_dir(&job_dir) {
            Ok(entries) => entries
                .filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().into_owned()))
                .collect(),
            Err(_) => Vec::new(),
        };

        let brief_round = entries.iter().filter_map(|n| parse_brief_filename(n)).max();
        let result_round = mailbox::latest_result_round(&entries);
        let job_round = job_obj.get("round").and_then(Value::as_u64).map(|r| r as u32);
        let round = brief_round.or(result_round).or(job_round).unwrap_or(1);

        let (mark_str, mark_reason_str) = match mailbox::read_mark(bee_dir, &job_id) {
            Some((m, r)) => (Some(m.as_str().to_string()), r),
            None => (None, None),
        };

        let status = compute_job_status(
            bee_dir,
            &job_id,
            &job_obj,
            result_round,
            pane_id.as_deref(),
            round,
            now_ms,
            transport,
        );

        let mut job_map = Map::new();
        job_map.insert("job_id".into(), Value::String(job_id.clone()));
        job_map.insert(
            "pane_id".into(),
            pane_id
                .as_ref()
                .map(|p| Value::String(p.clone()))
                .unwrap_or(Value::Null),
        );
        job_map.insert("round".into(), Value::Number(round.into()));
        job_map.insert(
            "mark".into(),
            mark_str
                .as_ref()
                .map(|m| Value::String(m.clone()))
                .unwrap_or(Value::Null),
        );
        job_map.insert(
            "mark_reason".into(),
            mark_reason_str
                .as_ref()
                .map(|r| Value::String(r.clone()))
                .unwrap_or(Value::Null),
        );
        job_map.insert("status".into(), Value::String(status.clone()));
        let usage_disp = insert_steer(&mut job_map, &job_obj)
            + &insert_stall_reason(&mut job_map, bee_dir, &job_id, &status)
            + &insert_read_only(&mut job_map, &job_obj, false)
            + &insert_usage(&mut job_map, job_usage(bee_dir, &job_id), &job_obj)
            + &insert_events(&mut job_map, bee_dir, &job_id)
            + &notify::insert_messages(&mut job_map, &job_dir);

        jobs_json.push(Value::Object(job_map));

        let pane_disp = pane_id.as_deref().unwrap_or("null");
        let mark_disp = mark_str.as_deref().unwrap_or("null");
        let reason_disp = mark_reason_str.as_deref().unwrap_or("null");
        plain_lines.push(format!(
            "{job_id}: pane_id={pane_disp} round={round} mark={mark_disp} mark_reason={reason_disp} status={status}{usage_disp}"
        ));
    }

    (jobs_json, plain_lines)
}

pub(crate) fn status_with_panes_and_transport(
    flags: &[&str],
    transport_override: Option<&dyn PaneTransport>,
    live_panes_override: Option<Option<HashSet<String>>>,
) -> (ExitCode, Value, Vec<String>) {
    status_with_panes_and_transport_and_paseo(flags, transport_override, live_panes_override, None)
}

pub(crate) fn repo_uses_paseo(cfg: &Value, bee_dir: &Path) -> bool {
    let configured = cfg
        .get("herding")
        .and_then(|h| h.get("agents"))
        .and_then(Value::as_object)
        .is_some_and(|agents| agents.values().any(|entry| entry.get("paseo").is_some_and(|p| p.is_object())));
    if configured {
        return true;
    }
    let Ok(entries) = std::fs::read_dir(bee_dir.join("mailbox")) else {
        return false;
    };
    entries.flatten().any(|entry| {
        std::fs::read_to_string(entry.path().join("job.json"))
            .ok()
            .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
            .is_some_and(|job| job.get("transport").and_then(Value::as_str) == Some("paseo"))
    })
}

pub(crate) fn status_with_panes_and_transport_and_paseo(
    flags: &[&str],
    transport_override: Option<&dyn PaneTransport>,
    live_panes_override: Option<Option<HashSet<String>>>,
    paseo_override: Option<&dyn paseo::PaseoCli>,
) -> (ExitCode, Value, Vec<String>) {
    let mut explicit: Option<&str> = None;
    let mut json = false;
    let mut full = false;
    let mut i = 0usize;
    while i < flags.len() {
        if flags[i] == "--main-root" {
            explicit = flags.get(i + 1).copied();
            i += 2;
            continue;
        }
        if flags[i].starts_with("--main-root=") {
            explicit = Some(&flags[i]["--main-root=".len()..]);
            i += 1;
            continue;
        }
        if flags[i] == "--json" {
            json = true;
            i += 1;
            continue;
        }
        if flags[i] == "--full" {
            full = true;
            i += 1;
            continue;
        }
        i += 1;
    }

    let main_root = resolve_main_root(explicit);

    let paseo_box: Option<Box<dyn paseo::PaseoCli>> = if paseo_override.is_none() {
        main_root.as_ref().and_then(|root| {
            let cfg = crate::state::read_config_value(root);
            if !repo_uses_paseo(&cfg, &root.join(".bee")) || !paseo::daemon_reachable() {
                return None;
            }
            let cmd = paseo::paseo_command(&cfg);
            let real = paseo::RealPaseoCli::new(cmd).with_timeout(std::time::Duration::from_secs(5));
            Some(Box::new(paseo::FailFastPaseoCli::new(Box::new(real))) as Box<dyn paseo::PaseoCli>)
        })
    } else {
        None
    };
    let p_ref = paseo_override.or(paseo_box.as_deref());

    let mut sweep_lines = Vec::new();
    if let Some(ref root) = main_root {
        let bee_dir = root.join(".bee");
        let live_panes_opt = match live_panes_override {
            Some(ref lp) => lp.clone(),
            None => wave::live_pane_ids(root),
        };
        match live_panes_opt {
            Some(ref live_panes) => {
                for marked_id in mailbox::mark_orphans_with_paseo(&bee_dir, live_panes, p_ref) {
                    let msg = format!("herding: marked job {marked_id} interrupted (process_restarted)");
                    println!("{msg}");
                    sweep_lines.push(msg);
                }
            }
            None => {
                let msg = "herding: transport cannot list panes; skipping orphan sweep".to_string();
                println!("{msg}");
                sweep_lines.push(msg);
            }
        }
    }

    let mut obj = enable_marker_state(explicit);
    let transport = transport_state(explicit);
    let enabled = obj.get("enabled").and_then(Value::as_bool).unwrap_or(false);
    let transport_ready = transport.get("ready").and_then(Value::as_bool).unwrap_or(false);
    let transport_ready_str = if transport_ready { "ready" } else { "not ready" };
    let transport_reason = transport
        .get("reason")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();

    obj.insert("transport".into(), Value::Object(transport));

    let mut jobs_val = Vec::new();
    let mut job_plain_lines = Vec::new();

    if let Some(ref root) = main_root {
        let bee_dir = root.join(".bee");
        let transport_box = if transport_override.is_none() {
            job_verbs::transport_for_run(root).ok()
        } else {
            None
        };
        let t_ref = transport_override.or(transport_box.as_deref());
        let (j_val, j_lines) = collect_jobs(&bee_dir, root, t_ref, p_ref);
        jobs_val = j_val;
        job_plain_lines = j_lines;
    }

    let mut untracked_paseo_agents = Vec::new();
    if let (Some(cli), Some(root)) = (p_ref, main_root.as_ref()) {
        let bee_dir = root.join(".bee");
        let mut job_by_agent: std::collections::HashMap<String, String> = std::collections::HashMap::new();
        if let Ok(dirs) = std::fs::read_dir(bee_dir.join("mailbox")) {
            for dir in dirs.flatten() {
                let Some(job_name) = dir.file_name().to_str().map(str::to_string) else { continue };
                if let crate::fsutil::ReadJson::Parsed(job) = crate::fsutil::read_json(&dir.path().join("job.json"))
                    && job.get("transport").and_then(Value::as_str) == Some("paseo")
                        && let Some(agent) = job.get("paseo_agent_id").and_then(Value::as_str) {
                            job_by_agent.insert(agent.trim().to_string(), job_name);
                        }
            }
        }
        let cfg = crate::state::read_config_value(root);
        let listed = paseo_state::resolve_home(&paseo::paseo_command(&cfg))
            .map(|home| {
                paseo_state::list_labeled(&home, "bee_job")
                    .into_iter()
                    .map(|r| {
                        let job = r.labels.get("bee_job").cloned().unwrap_or_default();
                        (r.id, job, r.archived_at.is_some())
                    })
                    .collect()
            })
            .or_else(|| {
                cli.call(&paseo::ls_all_argv())
                    .ok()
                    .and_then(|out| paseo::parse_ls_agents_checked(&out))
            });
        if let Some(agents) = listed {
            for (agent_id, labelled_job, archived) in agents {
                if archived {
                    continue;
                }
                let bee_job = if labelled_job.trim().is_empty() {
                    match job_by_agent.get(agent_id.trim()) {
                        Some(job) => job.clone(),
                        None => continue,
                    }
                } else {
                    labelled_job
                };
                let mailbox_dir = bee_dir.join("mailbox").join(&bee_job);
                if !mailbox_dir.is_dir() {
                    untracked_paseo_agents.push(agent_id);
                    continue;
                }
                let has_final_result = match std::fs::read_dir(&mailbox_dir) {
                    Ok(entries) => {
                        let names: Vec<String> = entries
                            .filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().into_owned()))
                            .collect();
                        mailbox::latest_result_round(&names).is_some()
                    }
                    Err(_) => false,
                };
                let has_mark = mailbox::read_mark(&bee_dir, &bee_job).is_some();
                if has_final_result || has_mark {
                    untracked_paseo_agents.push(agent_id);
                }
            }
        }
    }
    untracked_paseo_agents.sort();

    obj.insert("jobs".into(), Value::Array(jobs_val));
    obj.insert(
        "untracked_paseo_agents".into(),
        Value::Array(untracked_paseo_agents.into_iter().map(Value::String).collect()),
    );

    if json {
        println!("{}", status_json_text(&obj, full, main_root.as_deref()));
    } else {
        println!("herding: enabled={enabled} transport={transport_ready_str} ({transport_reason})");
        println!("{STATUS_SCOPE_NOTE}");
        for line in &job_plain_lines {
            println!("{line}");
        }
    }

    (ExitCode::SUCCESS, Value::Object(obj), job_plain_lines)
}

const STATUS_BOUND_BYTES: usize = 16_000;
const STATUS_ROW_KEYS: [&str; 9] =
    ["job_id", "status", "round", "mark", "mark_reason", "pane_id", "paseo_agent_id", "parked", "unread_messages"];

fn bounded_status(obj: &Map<String, Value>, rel: &str) -> Map<String, Value> {
    let mut out = Map::new();
    for (key, value) in obj {
        match key.as_str() {
            "jobs" => {}
            "untracked_paseo_agents" => {
                out.insert("untracked_paseo_agents_count".into(), value.as_array().map_or(0, Vec::len).into());
            }
            _ => {
                out.insert(key.clone(), value.clone());
            }
        }
    }
    out.insert("bounded".into(), Value::Bool(true));
    out.insert("full_output".into(), Value::String(rel.to_string()));
    let mut rows: Vec<Value> = obj
        .get("jobs")
        .and_then(Value::as_array)
        .map(|jobs| {
            jobs.iter()
                .filter_map(Value::as_object)
                .map(|job| {
                    Value::Object(
                        STATUS_ROW_KEYS
                            .iter()
                            .filter_map(|k| job.get(*k).map(|v| ((*k).to_string(), v.clone())))
                            .collect(),
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    let total = rows.len();
    out.insert("jobs".into(), Value::Array(Vec::new()));
    let base = serde_json::to_string(&out).map_or(0, |t| t.len());
    let mut used = base;
    let mut keep = 0usize;
    for row in &rows {
        used += serde_json::to_string(row).map_or(0, |t| t.len()) + 1;
        if used > STATUS_BOUND_BYTES - 40 {
            break;
        }
        keep += 1;
    }
    rows.truncate(keep);
    out.insert("jobs".into(), Value::Array(rows));
    if keep < total {
        out.insert("jobs_omitted".into(), (total - keep).into());
    }
    out
}

fn status_json_text(obj: &Map<String, Value>, full: bool, main_root: Option<&Path>) -> String {
    let inline = || serde_json::to_string(&Value::Object(obj.clone())).unwrap();
    let Some(root) = main_root.filter(|_| !full) else {
        return inline();
    };
    let name = format!("herding-status-{}.json", chrono::Utc::now().format("%Y%m%dT%H%M%S%3fZ"));
    let dir = root.join(".bee").join("tmp").join("output");
    let written = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(dir.join(&name), inline()));
    if written.is_err() {
        return inline();
    }
    serde_json::to_string(&Value::Object(bounded_status(obj, &format!(".bee/tmp/output/{name}")))).unwrap()
}

const STATUS_SCOPE_NOTE: &str = "herding: this line reports the calling session's own pane, not worker availability — herdr reads HERDR_ENV and HERDR_PANE_ID, tmux reads TMUX and TMUX_PANE; a dispatch carries its own transport_ready and transport_reason";

fn status(flags: &[&str]) -> ExitCode {
    let mut job_id: Option<&str> = None;
    let mut json = false;
    let mut explicit: Option<&str> = None;
    let mut i = 0usize;
    while i < flags.len() {
        let arg = flags[i];
        if arg == "--job" {
            job_id = flags.get(i + 1).copied();
            i += 2;
            continue;
        }
        if let Some(rest) = arg.strip_prefix("--job=") {
            job_id = Some(rest);
            i += 1;
            continue;
        }
        if arg == "--main-root" {
            explicit = flags.get(i + 1).copied();
            i += 2;
            continue;
        }
        if let Some(rest) = arg.strip_prefix("--main-root=") {
            explicit = Some(rest);
            i += 1;
            continue;
        }
        if arg == "--json" {
            json = true;
            i += 1;
            continue;
        }
        i += 1;
    }

    if let Some(job) = job_id {
        let main_root = resolve_main_root(explicit)
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
        return status_digest::status_job(&main_root, job, json);
    }

    status_with_panes_and_transport(flags, None, None).0
}

// ═══════════════════════════════════════════════════════════════════════════
// the cockpit shell scripts' inline JSON readers
// ═══════════════════════════════════════════════════════════════════════════

/// Shared by the `command_template` CLI verb below (the shell scripts'
/// external reader) and `control_loop::resolve_iteration_argv` (the same
/// read done in-process, no child `bee` call): `herding.<key>` from
/// `<main_root>/.bee/config.json` as a JSON array of argv-token strings.
/// `None` covers every "fall back to the hardcoded default" case
/// control-loop.sh's `read_command_template` covered by printing nothing: a
/// missing file, a missing key, a non-array value, an empty array, a
/// non-string element, or an element containing a newline (the line-per-token
/// protocol `command_template` still prints over cannot carry one, so the
/// same rejection is kept here even though nothing crosses a line in the
/// in-process caller).
pub(crate) fn read_command_template_tokens(main_root: &Path, key: &str) -> Option<Vec<String>> {
    let cfg = crate::state::read_config_value(main_root);
    let Value::Array(tmpl) = cfg.get("herding")?.get(key)? else { return None };
    if tmpl.is_empty() {
        return None;
    }
    let mut out = Vec::with_capacity(tmpl.len());
    for t in tmpl {
        match t.as_str() {
            Some(s) if !s.contains('\n') => out.push(s.to_string()),
            _ => return None,
        }
    }
    Some(out)
}

/// control-loop.sh `read_command_template KEY`: print `herding.<KEY>` from
/// `<main-root>/.bee/config.json`, one argv token per line. A missing file, a
/// missing key, a non-array value, an empty array, a non-string element, or an
/// element containing a newline ALL print nothing and exit 0 — the caller then
/// falls back to its hardcoded default (D4: no config keys => byte-equivalent
/// command). Refusing newline-bearing tokens is load-bearing: the line-per-token
/// protocol cannot carry one.
fn command_template(flags: &[&str]) -> ExitCode {
    let mut key: Option<&str> = None;
    let mut explicit: Option<&str> = None;
    let mut i = 0usize;
    while i < flags.len() {
        if flags[i] == "--main-root" {
            explicit = flags.get(i + 1).copied();
            i += 2;
            continue;
        }
        if key.is_none() {
            key = Some(flags[i]);
        }
        i += 1;
    }
    let Some(key) = key else { return ExitCode::SUCCESS };
    let Some(main_root) = resolve_main_root(explicit) else { return ExitCode::SUCCESS };
    if let Some(tokens) = read_command_template_tokens(&main_root, key) {
        for s in tokens {
            println!("{s}");
        }
    }
    ExitCode::SUCCESS
}

pub(crate) fn read_stdin() -> String {
    use std::io::Read;
    let mut s = String::new();
    let _ = std::io::stdin().read_to_string(&mut s);
    s
}

/// bootstrap-cockpit.sh `json_result <dotted.path.under.result>`: read one herdr
/// JSON response on stdin and print the value at `result.<path>`, or fail loudly
/// (surfacing herdr's own `.error.message`). `--context NAME` supplies the
/// message prefix the shell script used to hardcode.
fn herdr_result(flags: &[&str]) -> ExitCode {
    result_reader(flags, "bee herding herdr-result", "herdr-result", "herdr")
}

/// `bee herding result <dotted.path>` (tmux-herding-cockpit D2) — the
/// transport-neutral twin of `herdr-result`. It reads the pane verbs' OWN
/// envelope (`{"ok":…,"transport":…,"result":{…}}`), whose `result` and
/// `error.message` keys are the same two the herdr reader already walks, so
/// both verbs share one reader rather than two that can drift.
pub(crate) fn envelope_result(flags: &[&str]) -> ExitCode {
    if let Some(args) = job_digest_args(flags) {
        return job_result_digest(args.0, args.1, args.2);
    }
    result_reader(flags, "bee herding result", "result", "transport")
}

const RESULT_DIGEST_LIMIT: usize = 1500;
const RESULT_DIGEST_REPORT_RESERVE: usize = 300;
const RESULT_DIGEST_FIELD_LIMIT: usize = 500;

fn job_digest_args<'a>(flags: &[&'a str]) -> Option<(&'a str, bool, Option<&'a str>)> {
    let mut job = None;
    let mut json = false;
    let mut explicit = None;
    let mut i = 0usize;
    while i < flags.len() {
        match flags[i] {
            "--job" => {
                job = flags.get(i + 1).copied();
                i += 1;
            }
            "--json" => json = true,
            "--main-root" => {
                explicit = flags.get(i + 1).copied();
                i += 1;
            }
            other => {
                if let Some(rest) = other.strip_prefix("--job=") {
                    job = Some(rest);
                } else if let Some(rest) = other.strip_prefix("--main-root=") {
                    explicit = Some(rest);
                }
            }
        }
        i += 1;
    }
    job.map(|j| (j, json, explicit))
}

fn cut_to(text: &str, room: usize) -> String {
    let total = text.chars().count();
    if total <= room {
        return text.to_string();
    }
    let mut keep = room;
    loop {
        let suffix = format!(" [+{} cut]", total - keep);
        if keep == 0 || keep + suffix.chars().count() <= room {
            let head: String = text.chars().take(keep).collect();
            return format!("{head}{suffix}");
        }
        keep -= 1;
    }
}

fn digest_fields(res: &mailbox::MailboxResult) -> Vec<(&'static str, String)> {
    let status = match res.status {
        mailbox::MailboxStatus::Done => "done",
        mailbox::MailboxStatus::Blocked => "blocked",
        mailbox::MailboxStatus::Question => "question",
    };
    let mut fields = vec![
        ("status", status.to_string()),
        ("summary", res.summary.clone()),
        ("proof", res.proof.clone()),
        ("files_changed", res.files_changed.join(", ")),
    ];
    for (key, value) in [("reaction", &res.handback.reaction), ("stopped", &res.handback.stopped)] {
        if let Some(value) = value {
            fields.push((key, value.clone()));
        }
    }
    let handback = [
        ("found", &res.handback.found),
        ("unknowns", &res.handback.unknowns),
        ("skipped", &res.handback.skipped),
    ];
    for (key, items) in handback {
        if !items.is_empty() {
            fields.push((key, items.join(" | ")));
        }
    }
    if let Some(path) = &res.report_path {
        fields.push(("report_path", path.clone()));
    }
    fields
}

fn bounded_digest(fields: Vec<(&'static str, String)>, limit: usize) -> Vec<(&'static str, String)> {
    let reserve = fields
        .iter()
        .find(|(k, _)| *k == "report_path")
        .map(|(k, v)| (k.len() + 3 + v.chars().count()).min(RESULT_DIGEST_REPORT_RESERVE))
        .unwrap_or(0);
    let mut room = limit.saturating_sub(reserve);
    let mut out = Vec::with_capacity(fields.len());
    for (key, value) in fields {
        if key == "report_path" {
            room += reserve;
        }
        let overhead = key.len() + 3;
        let value = cut_to(&value, room.saturating_sub(overhead).min(RESULT_DIGEST_FIELD_LIMIT));
        room = room.saturating_sub(overhead + value.chars().count());
        out.push((key, value));
    }
    out
}

fn render_digest(fields: &[(&'static str, String)], json: bool) -> String {
    if json {
        let obj: Map<String, Value> =
            fields.iter().map(|(k, v)| (k.to_string(), Value::String(v.clone()))).collect();
        return Value::Object(obj).to_string();
    }
    fields.iter().map(|(k, v)| format!("{k}: {v}")).collect::<Vec<_>>().join("\n")
}

fn job_result_digest(job: &str, json: bool, explicit: Option<&str>) -> ExitCode {
    let refuse = |why: String| {
        eprintln!("bee herding result: {why}");
        ExitCode::FAILURE
    };
    if job.is_empty() || job.contains('/') || job.contains("..") {
        return refuse(format!("unknown job id {job:?}"));
    }
    let Some(root) = resolve_main_root(explicit) else {
        return refuse("no bee repo root found".to_string());
    };
    let bee_dir = crate::verbs::supervisor::control_root_path(&root).join(".bee");
    let job_dir = mailbox::mailbox_dir(&bee_dir, job);
    let Ok(rd) = std::fs::read_dir(&job_dir) else {
        return refuse(format!("unknown job id {job:?}: no mailbox at {}", job_dir.display()));
    };
    let names: Vec<String> = rd.flatten().filter_map(|e| e.file_name().into_string().ok()).collect();
    let round = match mailbox::select_latest_round(&names) {
        Ok(round) => round,
        Err(e) => return refuse(format!("job {job:?}: {e}")),
    };
    let text = match std::fs::read_to_string(mailbox::result_path(&bee_dir, job, round)) {
        Ok(text) => text,
        Err(e) => return refuse(format!("job {job:?}: cannot read result-{round}.json: {e}")),
    };
    let res = match mailbox::parse_result_text(round, &text) {
        Ok(res) => res,
        Err(e) => return refuse(format!("job {job:?}: {e}")),
    };
    let fields = digest_fields(&res);
    let mut limit = RESULT_DIGEST_LIMIT;
    let out = loop {
        let out = render_digest(&bounded_digest(fields.clone(), limit), json);
        let len = out.chars().count();
        if len <= RESULT_DIGEST_LIMIT || limit == 0 {
            break out;
        }
        limit = limit.saturating_sub(len - RESULT_DIGEST_LIMIT);
    };
    println!("{out}");
    ExitCode::SUCCESS
}

/// The dotted-path walk both readers share: descend `result.<a>.<b>…`,
/// stopping at `Null` on the first hop that is missing rather than
/// distinguishing "absent" from "null" — the shell callers cannot tell the
/// two apart anyway.
pub(crate) fn walk_result_path(root: &Value, path: &str) -> Value {
    let mut v = root.get("result").cloned().unwrap_or(Value::Null);
    for key in path.split('.') {
        v = if v.is_null() { Value::Null } else { v.get(key).cloned().unwrap_or(Value::Null) };
    }
    v
}

/// The body of both readers. `usage_noun` and `subject` are the only things
/// that differ between them, so `herdr-result`'s messages stay byte-for-byte
/// what bootstrap-cockpit.sh has always printed.
fn result_reader(
    flags: &[&str],
    default_context: &str,
    usage_noun: &str,
    subject: &str,
) -> ExitCode {
    let mut path: Option<&str> = None;
    let mut context = default_context;
    let mut i = 0usize;
    while i < flags.len() {
        if flags[i] == "--context" {
            if let Some(c) = flags.get(i + 1) {
                context = c;
            }
            i += 2;
            continue;
        }
        if path.is_none() {
            path = Some(flags[i]);
        }
        i += 1;
    }
    let Some(path) = path else {
        eprintln!("{context}: {usage_noun} needs a dotted path under .result");
        return ExitCode::FAILURE;
    };
    let s = read_stdin();
    let Ok(r) = serde_json::from_str::<Value>(&s) else {
        eprintln!("{context}: unparseable {subject} output: {s}");
        return ExitCode::FAILURE;
    };
    if let Some(err) = r.get("error").filter(|v| !v.is_null()) {
        let msg = err
            .get("message")
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| serde_json::to_string(err).unwrap_or_default());
        eprintln!("{context}: {subject} error: {msg}");
        return ExitCode::FAILURE;
    }
    let v = walk_result_path(&r, path);
    let printed = match &v {
        Value::Null => None,
        Value::String(s) => Some(s.clone()),
        other => Some(other.to_string()),
    };
    match printed {
        Some(text) => {
            println!("{text}");
            ExitCode::SUCCESS
        }
        None => {
            eprintln!("{context}: {subject} response missing result.{path}: {s}");
            ExitCode::FAILURE
        }
    }
}

/// bootstrap-cockpit.sh `find_dispatch_pane`: read a `herdr pane list` response
/// on stdin and print the pane_id of the first pane carrying `--label`, or
/// nothing. SILENT on every parse trouble (always exit 0) — the idempotency
/// check is a refuse-if-sure check, never a reason to block a bootstrap over a
/// herdr response shape mismatch.
fn herdr_pane_id(flags: &[&str]) -> ExitCode {
    let mut label: Option<&str> = None;
    let mut i = 0usize;
    while i < flags.len() {
        if flags[i] == "--label" {
            label = flags.get(i + 1).copied();
            i += 2;
            continue;
        }
        i += 1;
    }
    let Some(label) = label else { return ExitCode::SUCCESS };
    let Ok(r) = serde_json::from_str::<Value>(&read_stdin()) else { return ExitCode::SUCCESS };
    if r.get("error").is_some_and(|v| !v.is_null()) {
        return ExitCode::SUCCESS;
    }
    let result = r.get("result").cloned().unwrap_or(Value::Null);
    let panes = match &result {
        Value::Array(a) => a.clone(),
        Value::Object(o) => match o.get("panes") {
            Some(Value::Array(a)) => a.clone(),
            _ => return ExitCode::SUCCESS,
        },
        _ => return ExitCode::SUCCESS,
    };
    if let Some(hit) = panes.iter().find(|p| p.get("label").and_then(Value::as_str) == Some(label))
    {
        println!("{}", hit.get("pane_id").and_then(Value::as_str).unwrap_or(""));
    }
    ExitCode::SUCCESS
}
