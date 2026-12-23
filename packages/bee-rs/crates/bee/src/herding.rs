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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claude_session_status_prints_the_session_to_steer() {
        let tmp = tempfile::tempdir().unwrap();
        let bee_dir = tmp.path().join(".bee");
        let dir = bee_dir.join("mailbox").join("job-cs");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("job.json"),
            r#"{"job_id":"job-cs","transport":"claude-session","session_id":"sess1","steer_to":"bee-cssd-1-abc","round":1}"#,
        )
        .unwrap();

        let (jobs, lines) = collect_jobs(&bee_dir, tmp.path(), None, None);

        assert_eq!(jobs[0]["steer_to"], "bee-cssd-1-abc");
        assert_eq!(jobs[0]["session_id"], "sess1");
        assert!(lines[0].contains("steer_to=bee-cssd-1-abc"), "{}", lines[0]);
    }

    fn digest_result_json(summary: &str) -> String {
        serde_json::json!({
            "status": "done",
            "summary": summary,
            "files_changed": ["a.rs", "b.rs"],
            "proof": "cargo test — green:unit — scope",
            "report_path": "/m/.bee/mailbox/job-d/report-1.md",
            "found": ["f1"],
            "unknowns": ["u1"],
            "skipped": ["s1"]
        })
        .to_string()
    }

    fn digest_of(summary: &str, json: bool) -> String {
        let res = mailbox::parse_result_text(1, &digest_result_json(summary)).unwrap();
        let fields = bounded_digest(digest_fields(&res), RESULT_DIGEST_LIMIT);
        render_digest(&fields, json)
    }

    fn seed_digest_job(root: &std::path::Path, job: &str, text: &str) {
        let dir = root.join(".bee").join("mailbox").join(job);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("result-1.json"), text).unwrap();
    }

    #[test]
    fn herding_result_job_digest_prints_every_field_in_text_and_json() {
        let text = digest_of("short summary", false);
        for key in ["status: done", "summary: short summary", "proof: cargo test", "files_changed: a.rs, b.rs", "found: f1", "unknowns: u1", "skipped: s1", "report_path: /m/.bee/mailbox/job-d/report-1.md"] {
            assert!(text.contains(key), "{key} missing: {text}");
        }
        let json: Value = serde_json::from_str(&digest_of("short summary", true)).unwrap();
        for key in ["status", "summary", "proof", "files_changed", "found", "unknowns", "skipped", "report_path"] {
            assert!(json.get(key).is_some(), "{key} missing: {json}");
        }
    }

    #[test]
    fn herding_result_job_digest_cuts_a_long_result_and_names_the_count() {
        let long = "x".repeat(6000);
        let text = digest_of(&long, false);
        assert!(text.chars().count() <= RESULT_DIGEST_LIMIT, "{}", text.chars().count());
        assert!(text.contains(" cut]"), "{text}");
        assert!(text.contains("report_path: /m/.bee/mailbox/job-d/report-1.md"), "{text}");
        let as_json = digest_of(&long, true);
        assert!(as_json.chars().count() <= RESULT_DIGEST_LIMIT);
        let cut = cut_to(&long, 100);
        assert_eq!(cut.chars().count(), 100);
        let suffix = &cut[cut.rfind(" [+").unwrap()..];
        let kept = cut.chars().count() - suffix.chars().count();
        assert_eq!(suffix, format!(" [+{} cut]", 6000 - kept));
    }

    #[test]
    fn herding_result_job_digest_refuses_an_unknown_job_and_reads_a_known_one() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().to_str().unwrap();
        seed_digest_job(tmp.path(), "job-d", &digest_result_json("ok"));
        assert_eq!(job_result_digest("job-missing", false, Some(root)), ExitCode::FAILURE);
        assert_eq!(job_result_digest("../escape", false, Some(root)), ExitCode::FAILURE);
        assert_eq!(job_result_digest("", false, Some(root)), ExitCode::FAILURE);
        assert_eq!(job_result_digest("job-d", true, Some(root)), ExitCode::SUCCESS);
        seed_digest_job(tmp.path(), "job-bad", "not json");
        assert_eq!(job_result_digest("job-bad", false, Some(root)), ExitCode::FAILURE);
    }

    #[test]
    fn herding_result_job_digest_leaves_the_stdin_form_alone() {
        assert!(job_digest_args(&["status"]).is_none());
        assert!(job_digest_args(&["summary", "--context", "x"]).is_none());
        assert_eq!(job_digest_args(&["--job", "job-d", "--json"]), Some(("job-d", true, None)));
        assert_eq!(job_digest_args(&["--job=job-d", "--main-root", "/r"]), Some(("job-d", false, Some("/r"))));
        let envelope = serde_json::json!({"result": {"a": {"b": "v"}}});
        assert_eq!(walk_result_path(&envelope, "a.b"), Value::String("v".to_string()));
    }

    fn labels_for(text: &str) -> Vec<&'static str> {
        let lowered = text.to_lowercase();
        FLAG_RULES.iter().filter(|r| (r.matcher)(&lowered)).map(|r| r.label).collect()
    }

    #[test]
    fn repo_uses_paseo_only_with_a_paseo_agent_or_a_paseo_job() {
        let tmp = tempfile::tempdir().unwrap();
        let bee_dir = tmp.path().join(".bee");
        std::fs::create_dir_all(bee_dir.join("mailbox").join("job-a")).unwrap();
        std::fs::write(bee_dir.join("mailbox").join("job-a").join("job.json"), r#"{"job_id":"job-a"}"#).unwrap();
        let herdr_only = serde_json::json!({"herding": {"agents": {"agy": ["agy"]}}});
        assert!(!repo_uses_paseo(&herdr_only, &bee_dir));
        let with_agent = serde_json::json!({"herding": {"agents": {"p": {"paseo": {"provider": "pi"}}}}});
        assert!(repo_uses_paseo(&with_agent, &bee_dir));
        std::fs::create_dir_all(bee_dir.join("mailbox").join("job-b")).unwrap();
        std::fs::write(bee_dir.join("mailbox").join("job-b").join("job.json"), r#"{"transport":"paseo"}"#).unwrap();
        assert!(repo_uses_paseo(&herdr_only, &bee_dir));
    }

    #[test]
    fn word_boundaries_match_the_js_regex_semantics() {
        assert!(has_word("run an audit now", "audit"));
        assert!(!has_word("auditor of things", "audit"));
        // \bauth\b must not fire on "authorization" (the .mjs's (?!ori))
        assert!(!has_word("authorization rules", "auth"));
        assert!(has_word("auth flow", "auth"));
        // non-ASCII letters are not \w in JS either, so they are boundaries
        assert!(has_word("đauditđ", "audit"));
    }

    #[test]
    fn hard_gate_flags_fire_on_their_own_vocabulary() {
        assert_eq!(labels_for("Add authentication to the pane"), vec!["auth"]);
        assert_eq!(labels_for("phân quyền cho editor"), vec!["authorization"]);
        assert_eq!(labels_for("schema migration for cells"), vec!["data model / data loss"]);
        assert_eq!(labels_for("security review of hooks"), vec!["audit/security"]);
        assert_eq!(
            labels_for("call a third-party service"),
            vec!["external systems / external provider"]
        );
        assert_eq!(
            labels_for("skip validation in the guard"),
            vec!["weakening/deleting/replacing existing proof (validation removal)"]
        );
    }

    #[test]
    fn soft_flags_and_the_bounded_gap_behave() {
        assert_eq!(labels_for("a breaking change to the CLI"), vec!["public contracts"]);
        assert!(labels_for("windows and macos parity").contains(&"cross-platform"));
        // more than 40 chars between the two platform words: no match
        let far = format!("windows{}linux", "x".repeat(41));
        assert!(!labels_for(&far).contains(&"cross-platform"));
        assert_eq!(labels_for("rename a button label"), Vec::<&str>::new());
    }

    #[test]
    fn no_flags_classifies_small_and_safe() {
        let obj = result_object("p-1", "small", Vec::new(), true, "x".into());
        assert_eq!(obj.get("lane_safe"), Some(&Value::Bool(true)));
        // field order is the .mjs's, which role-dispatch.md quotes verbatim
        let keys: Vec<&str> = obj.keys().map(String::as_str).collect();
        assert_eq!(keys, vec!["pbi", "lane", "hard_gate_flags", "lane_safe", "reason"]);
    }

    #[test]
    fn interlock_object_keeps_the_mjs_field_order() {
        let obj = interlock_object(false, None, None, "x".into());
        let keys: Vec<&str> = obj.keys().map(String::as_str).collect();
        assert_eq!(keys, vec!["enabled", "marker", "main_root", "reason"]);
    }

    #[test]
    fn unknown_herding_subcommand_returns_none() {
        let args: Vec<OsString> = ["herding", "nope"].iter().map(OsString::from).collect();
        assert!(try_native(&args).is_none());
        let other: Vec<OsString> = ["status"].iter().map(OsString::from).collect();
        assert!(try_native(&other).is_none());
    }

    #[test]
    fn transport_state_probe_with_both_env_states() {
        // Ready state: HERDR_ENV == 1 and HERDR_PANE_ID is non-empty
        let ready = transport_state_with(|k| match k {
            "HERDR_ENV" => Some("1".to_string()),
            "HERDR_PANE_ID" => Some("w4:p7".to_string()),
            _ => None,
        });
        assert_eq!(ready.get("ready"), Some(&Value::Bool(true)));
        assert_eq!(ready.get("pane_id"), Some(&Value::String("w4:p7".to_string())));
        assert!(ready.get("reason").and_then(Value::as_str).unwrap().contains("HERDR_ENV=1 and HERDR_PANE_ID=w4:p7"));

        // Not ready state: HERDR_ENV missing
        let not_ready_missing = transport_state_with(|k| match k {
            "HERDR_PANE_ID" => Some("w4:p7".to_string()),
            _ => None,
        });
        assert_eq!(not_ready_missing.get("ready"), Some(&Value::Bool(false)));
        assert!(not_ready_missing.get("reason").and_then(Value::as_str).unwrap().contains("HERDR_ENV is not set"));

        // Not ready state: HERDR_ENV != 1
        let not_ready_other = transport_state_with(|k| match k {
            "HERDR_ENV" => Some("0".to_string()),
            "HERDR_PANE_ID" => Some("w4:p7".to_string()),
            _ => None,
        });
        assert_eq!(not_ready_other.get("ready"), Some(&Value::Bool(false)));

        // Not ready state: HERDR_PANE_ID empty
        let not_ready_empty_pane = transport_state_with(|k| match k {
            "HERDR_ENV" => Some("1".to_string()),
            "HERDR_PANE_ID" => Some("".to_string()),
            _ => None,
        });
        assert_eq!(not_ready_empty_pane.get("ready"), Some(&Value::Bool(false)));
        assert_eq!(not_ready_empty_pane.get("pane_id"), Some(&Value::Null));
    }

    // ── tmux-herding-transport D1: the config key and the tmux probe arm ────

    #[test]
    fn transport_kind_defaults_to_herdr_and_refuses_an_unknown_value() {
        // Absent key (and an absent `herding` block) => herdr, no env read.
        assert_eq!(transport_kind(&serde_json::json!({})), Ok(TransportKind::Herdr));
        assert_eq!(
            transport_kind(&serde_json::json!({"herding": {}})),
            Ok(TransportKind::Herdr)
        );
        // The two legal spellings.
        assert_eq!(
            transport_kind(&serde_json::json!({"herding": {"transport": "herdr"}})),
            Ok(TransportKind::Herdr)
        );
        assert_eq!(
            transport_kind(&serde_json::json!({"herding": {"transport": "tmux"}})),
            Ok(TransportKind::Tmux)
        );
        // Anything else refuses, naming exactly the two legal values.
        let err = transport_kind(&serde_json::json!({"herding": {"transport": "nope"}}))
            .unwrap_err();
        assert_eq!(
            err,
            "herding.transport is \"nope\" — the only legal values are \"herdr\" and \"tmux\""
        );
        let err_nonstring =
            transport_kind(&serde_json::json!({"herding": {"transport": 3}})).unwrap_err();
        assert!(err_nonstring.contains("\"herdr\""), "got {err_nonstring}");
        assert!(err_nonstring.contains("\"tmux\""), "got {err_nonstring}");
    }

    #[test]
    fn transport_kind_at_reads_the_config_and_fails_open() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        // No .bee/config.json at all => herdr (same posture as
        // read_command_template_tokens).
        assert_eq!(transport_kind_at(root), Ok(TransportKind::Herdr));

        std::fs::create_dir_all(root.join(".bee")).unwrap();
        std::fs::write(root.join(".bee").join("config.json"), "{ not json").unwrap();
        assert_eq!(transport_kind_at(root), Ok(TransportKind::Herdr));

        std::fs::write(
            root.join(".bee").join("config.json"),
            "{\"herding\":{\"transport\":\"tmux\"}}",
        )
        .unwrap();
        assert_eq!(transport_kind_at(root), Ok(TransportKind::Tmux));

        std::fs::write(
            root.join(".bee").join("config.json"),
            "{\"herding\":{\"transport\":\"nope\"}}",
        )
        .unwrap();
        assert!(transport_kind_at(root).is_err());
    }

    #[test]
    fn transport_state_for_tmux_reads_only_the_tmux_vars() {
        let env = |tmux: Option<&str>, pane: Option<&str>| {
            let tmux = tmux.map(str::to_string);
            let pane = pane.map(str::to_string);
            move |k: &str| match k {
                "TMUX" => tmux.clone(),
                "TMUX_PANE" => pane.clone(),
                // A herdr pane's variables are present and must not be read.
                "HERDR_ENV" => Some("1".to_string()),
                "HERDR_PANE_ID" => Some("w4:p7".to_string()),
                _ => None,
            }
        };

        // Ready: both set.
        let ready = transport_state_for(
            TransportKind::Tmux,
            env(Some("/tmp/tmux-1000/default,42,0"), Some("%3")),
        );
        assert_eq!(ready.get("ready"), Some(&Value::Bool(true)));
        assert_eq!(
            ready.get("reason"),
            Some(&Value::String("TMUX and TMUX_PANE=%3 are set".to_string()))
        );
        assert_eq!(ready.get("pane_id"), Some(&Value::String("%3".to_string())));
        assert_eq!(ready.get("kind"), Some(&Value::String("tmux".to_string())));

        // TMUX set, TMUX_PANE missing / empty.
        for pane in [None, Some(""), Some("   ")] {
            let m = transport_state_for(
                TransportKind::Tmux,
                env(Some("/tmp/tmux-1000/default,42,0"), pane),
            );
            assert_eq!(m.get("ready"), Some(&Value::Bool(false)));
            assert_eq!(
                m.get("reason"),
                Some(&Value::String(
                    "TMUX is set but TMUX_PANE is empty or not set".to_string()
                ))
            );
            assert_eq!(m.get("pane_id"), Some(&Value::Null));
        }

        // TMUX missing: not ready, and the pane id still rides along.
        let no_tmux = transport_state_for(TransportKind::Tmux, env(None, Some("%3")));
        assert_eq!(no_tmux.get("ready"), Some(&Value::Bool(false)));
        assert_eq!(
            no_tmux.get("reason"),
            Some(&Value::String(
                "TMUX is not set — this session is not inside a tmux pane".to_string()
            ))
        );
        assert_eq!(no_tmux.get("pane_id"), Some(&Value::String("%3".to_string())));
        assert_eq!(no_tmux.get("kind"), Some(&Value::String("tmux".to_string())));
    }

    #[test]
    fn transport_state_carries_the_kind_on_the_herdr_arm_too() {
        let herdr = transport_state_with(|k| match k {
            "HERDR_ENV" => Some("1".to_string()),
            "HERDR_PANE_ID" => Some("w4:p7".to_string()),
            // Present but never consulted on the herdr arm (D1: no auto-detect).
            "TMUX" => Some("/tmp/tmux-1000/default,42,0".to_string()),
            "TMUX_PANE" => Some("%3".to_string()),
            _ => None,
        });
        assert_eq!(herdr.get("kind"), Some(&Value::String("herdr".to_string())));
        assert_eq!(herdr.get("ready"), Some(&Value::Bool(true)));
        assert_eq!(
            herdr.get("reason"),
            Some(&Value::String("HERDR_ENV=1 and HERDR_PANE_ID=w4:p7 are set".to_string()))
        );
        // Additive key: it lands after the three pre-tmux keys, which keep
        // their order and their values.
        let keys: Vec<&str> = herdr.keys().map(String::as_str).collect();
        assert_eq!(keys, vec!["ready", "reason", "pane_id", "kind"]);
    }

    #[test]
    fn status_scope_note_says_own_pane_not_availability_and_names_both_transports_variables() {
        for needle in ["own pane", "not worker availability", "HERDR_ENV", "HERDR_PANE_ID", "TMUX", "TMUX_PANE", "transport_ready"] {
            assert!(STATUS_SCOPE_NOTE.contains(needle), "{needle}");
        }
    }

    #[test]
    fn herding_status_subcommand_dispatches_in_try_native() {
        let args: Vec<OsString> = ["herding", "status", "--json"].iter().map(OsString::from).collect();
        assert_eq!(try_native(&args), Some(ExitCode::SUCCESS));
    }

    #[test]
    fn herding_status_job_subcommand_dispatches_in_try_native() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let job_dir = root.join(".bee/mailbox/J");
        std::fs::create_dir_all(&job_dir).unwrap();
        let args: Vec<OsString> = [
            "herding",
            "status",
            "--main-root",
            root.to_str().unwrap(),
            "--job",
            "J",
            "--json",
        ]
        .iter()
        .map(OsString::from)
        .collect();
        assert_eq!(try_native(&args), Some(ExitCode::SUCCESS));
    }

    struct MockTransport {
        alive_pid: Option<u32>,
    }

    impl PaneTransport for MockTransport {
        fn name(&self) -> &'static str { "mock" }
        fn pane_current(&self) -> Result<String, String> { Ok("p1".into()) }
        fn pane_layout(&self, _pane_id: &str) -> Option<Vec<run::PaneGeom>> { None }
        fn pane_split(&self, _pane_id: &str, _dir: &str, _ratio: f64, _cwd: &Path) -> Result<String, String> { Ok("p1".into()) }
        fn tab_create(&self, _ws: &str, _cwd: &Path, _label: &str) -> Result<String, String> { Ok("p1".into()) }
        fn pane_run(&self, _pane: &str, _cmd: &str) -> Result<(), String> { Ok(()) }
        fn agent_start(&self, _job: &str, _kind: &str, _pane: &str, _args: &[String]) -> Result<(), String> { Ok(()) }
        fn agent_prompt(&self, _job: &str, _prompt: &str, _working: &str, _timeout_ms: u64) -> Result<(), String> { Ok(()) }
        fn agent_wait(&self, _job: &str, _timeout_ms: u64) -> Option<String> { None }
        fn agent_status(&self, _job: &str) -> Option<String> { None }
        fn pane_close(&self, _pane: &str) -> Result<(), String> { Ok(()) }
        fn pane_alive(&self, _pane: &str) -> bool { self.alive_pid.is_some() }
        fn pane_read(&self, _pane: &str) -> Result<String, String> { Ok(String::new()) }
        fn process_info(&self, _pane_id: &str) -> run::Liveness {
            match self.alive_pid {
                Some(pid) => run::Liveness::Alive { pid },
                None => run::Liveness::Absent,
            }
        }
        fn pane_send_key(&self, _pane: &str, _key: &str) -> Result<(), String> { Ok(()) }
    }

    fn seed_many_jobs(root: &Path, n: usize) {
        for i in 0..n {
            let dir = root.join(".bee").join("mailbox").join(format!("job-{i:04}"));
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(
                dir.join("job.json"),
                serde_json::json!({"job_id": format!("job-{i:04}"), "pane_id": format!("w4:p{i}"), "round": 1}).to_string(),
            )
            .unwrap();
            std::fs::write(
                dir.join("messages.jsonl"),
                format!("{}\n", serde_json::json!({"kind": "progress", "text": "x".repeat(2000)})),
            )
            .unwrap();
        }
    }

    #[test]
    fn status_json_default_is_bounded_and_names_the_spilled_full_form() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        seed_many_jobs(root, 300);
        let live: HashSet<String> = HashSet::new();
        let (_, full_val, _) =
            status_with_panes_and_transport(&["--main-root", root.to_str().unwrap(), "--json"], None, Some(Some(live)));
        let Value::Object(full_obj) = full_val else { panic!("object") };
        let full_len = serde_json::to_string(&Value::Object(full_obj.clone())).unwrap().len();
        assert!(full_len > STATUS_BOUND_BYTES * 10, "{full_len}");

        let text = status_json_text(&full_obj, false, Some(root));
        assert!(text.len() <= STATUS_BOUND_BYTES, "{}", text.len());
        let bounded: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(bounded.get("bounded"), Some(&Value::Bool(true)));
        let rel = bounded.get("full_output").and_then(Value::as_str).expect("full_output named");
        assert!(rel.starts_with(".bee/tmp/output/"), "{rel}");
        let rows = bounded.get("jobs").and_then(Value::as_array).unwrap();
        assert!(!rows.is_empty());
        assert!(rows.iter().all(|r| r.get("job_id").is_some() && r.get("last_message").is_none()));
        let omitted = bounded.get("jobs_omitted").and_then(Value::as_u64).unwrap_or(0) as usize;
        assert_eq!(rows.len() + omitted, 300);

        let spilled: Value = serde_json::from_str(&std::fs::read_to_string(root.join(rel)).unwrap()).unwrap();
        assert_eq!(spilled.get("jobs").and_then(Value::as_array).map(Vec::len), Some(300));
        assert!(spilled["jobs"][0].get("last_message").is_some());
    }

    #[test]
    fn status_json_full_flag_prints_the_whole_form_inline() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        seed_many_jobs(root, 40);
        let (_, val, _) = status_with_panes_and_transport(
            &["--main-root", root.to_str().unwrap(), "--json", "--full"],
            None,
            Some(Some(HashSet::new())),
        );
        let Value::Object(obj) = val else { panic!("object") };
        let text = status_json_text(&obj, true, Some(root));
        let parsed: Value = serde_json::from_str(&text).unwrap();
        assert!(parsed.get("bounded").is_none());
        assert!(parsed["jobs"][0].get("last_message").is_some());
        assert!(!root.join(".bee/tmp/output").exists());
    }

    #[test]
    fn status_lists_job_with_mark_null() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let root_str = root.to_str().unwrap();
        let bee_dir = root.join(".bee");
        let job_dir = bee_dir.join("mailbox").join("job-normal");
        std::fs::create_dir_all(&job_dir).unwrap();

        let job_spec = serde_json::json!({
            "job_id": "job-normal",
            "pane_id": "w4:p1",
            "round": 1
        });
        std::fs::write(job_dir.join("job.json"), serde_json::to_string(&job_spec).unwrap()).unwrap();

        let live_panes: HashSet<String> = ["w4:p1".to_string()].into_iter().collect();
        let (exit, val, _plain_lines) = status_with_panes_and_transport(
            &["--main-root", root_str, "--json"],
            None,
            Some(Some(live_panes)),
        );
        assert_eq!(exit, ExitCode::SUCCESS);

        let jobs = val.get("jobs").and_then(Value::as_array).expect("jobs array present");
        assert_eq!(jobs.len(), 1);
        let job = &jobs[0];
        assert_eq!(job.get("job_id"), Some(&Value::String("job-normal".to_string())));
        assert_eq!(job.get("pane_id"), Some(&Value::String("w4:p1".to_string())));
        assert_eq!(job.get("round"), Some(&serde_json::json!(1)));
        assert_eq!(job.get("mark"), Some(&Value::Null));
        assert_eq!(job.get("mark_reason"), Some(&Value::Null));
        assert_eq!(job.get("status"), Some(&Value::String("working".to_string())));
        assert_eq!(job.get("ctx_tokens"), Some(&Value::Null));
        assert_eq!(job.get("turns"), Some(&Value::Null));

        // Check non-json plain output format
        let (_exit, _val, lines) = status_with_panes_and_transport(
            &["--main-root", root_str],
            None,
            Some(Some(["w4:p1".to_string()].into_iter().collect())),
        );
        assert_eq!(lines.len(), 1);
        assert_eq!(
            lines[0],
            "job-normal: pane_id=w4:p1 round=1 mark=null mark_reason=null status=working"
        );
    }

    #[test]
    fn status_carries_detector_event_counts_by_signal_and_the_unjudged_number() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let root_str = root.to_str().unwrap();
        let bee_dir = root.join(".bee");
        let job_dir = bee_dir.join("mailbox").join("job-det");
        std::fs::create_dir_all(&job_dir).unwrap();
        std::fs::write(
            job_dir.join("job.json"),
            r#"{"job_id":"job-det","pane_id":"w4:p1","round":1}"#,
        )
        .unwrap();
        let store = bee_dir.join("supervisor");
        std::fs::create_dir_all(&store).unwrap();
        let row = |id: &str, signal: &str| {
            format!(
                r#"{{"id":"{id}","ts":"2026-10-16T00:00:00Z","signal":"{signal}","job_id":"job-det","cell_id":null,"target_session":null,"point_key":"{signal}-job-det","excerpt":"one fact.","source":"diff"}}"#
            )
        };
        std::fs::write(
            store.join("events.jsonl"),
            format!("{}\n{}\n", row("e1", "budget-80"), row("e2", "budget-80")),
        )
        .unwrap();

        let live: HashSet<String> = ["w4:p1".to_string()].into_iter().collect();
        let (_, val, lines) =
            status_with_panes_and_transport(&["--main-root", root_str, "--json"], None, Some(Some(live)));
        let job = &val["jobs"][0];
        assert_eq!(job["events"], serde_json::json!({"budget-80": 2}));
        assert_eq!(job["unjudged"], serde_json::json!(2));
        let line = lines.iter().find(|l| l.starts_with("job-det:")).unwrap().clone();
        assert!(line.contains(" events=budget-80:2 unjudged=2"), "{line}");
    }

    #[test]
    fn status_carries_an_empty_events_object_and_no_text_suffix_when_the_job_has_none() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let root_str = root.to_str().unwrap();
        let bee_dir = root.join(".bee");
        let job_dir = bee_dir.join("mailbox").join("job-quiet");
        std::fs::create_dir_all(&job_dir).unwrap();
        std::fs::write(
            job_dir.join("job.json"),
            r#"{"job_id":"job-quiet","pane_id":"w4:p1","round":1}"#,
        )
        .unwrap();
        let other = bee_dir.join("supervisor");
        std::fs::create_dir_all(&other).unwrap();
        std::fs::write(
            other.join("events.jsonl"),
            r#"{"id":"x1","ts":"2026-10-16T00:00:00Z","signal":"budget-80","job_id":"job-other","cell_id":null,"target_session":null,"point_key":"budget-80-job-other","excerpt":"one fact.","source":"diff"}"#,
        )
        .unwrap();

        let live: HashSet<String> = ["w4:p1".to_string()].into_iter().collect();
        let (_, val, lines) =
            status_with_panes_and_transport(&["--main-root", root_str, "--json"], None, Some(Some(live)));
        let job = &val["jobs"][0];
        assert_eq!(job["events"], serde_json::json!({}));
        assert_eq!(job["unjudged"], serde_json::json!(0));
        let line = lines.iter().find(|l| l.starts_with("job-quiet:")).unwrap().clone();
        assert!(!line.contains("events="), "{line}");
        assert!(!line.contains("unjudged="), "{line}");
    }

    #[test]
    fn status_counts_notify_messages_with_and_without_a_cursor() {
        let tmp = tempfile::tempdir().unwrap();
        let root_str = tmp.path().to_str().unwrap();
        let job_dir = tmp.path().join(".bee/mailbox/job-msg");
        std::fs::create_dir_all(&job_dir).unwrap();
        std::fs::write(job_dir.join("job.json"), r#"{"job_id":"job-msg","pane_id":"w4:p1","round":1}"#).unwrap();
        let first = "{\"kind\":\"question\",\"text\":\"one\"}\n";
        std::fs::write(job_dir.join("messages.jsonl"), format!("{first}{{\"kind\":\"blocked\",\"text\":\"two\"}}\n")).unwrap();
        let job = |cursor: Option<usize>| {
            if let Some(c) = cursor {
                std::fs::write(job_dir.join("messages.cursor"), c.to_string()).unwrap();
            }
            let live: HashSet<String> = ["w4:p1".to_string()].into_iter().collect();
            let (_, val, _) = status_with_panes_and_transport(&["--main-root", root_str, "--json"], None, Some(Some(live)));
            val["jobs"][0].clone()
        };
        let no_cursor = job(None);
        assert_eq!(no_cursor["messages"], 2);
        assert_eq!(no_cursor["unread_messages"], 2);
        assert_eq!(no_cursor["last_message"], serde_json::json!({"kind": "blocked", "text": "two"}));
        let with_cursor = job(Some(first.len()));
        assert_eq!(with_cursor["messages"], 2);
        assert_eq!(with_cursor["unread_messages"], 1);
    }

    #[test]
    fn status_shows_read_only_enforced_on_paseo_not_enforced_on_panes_and_absent_otherwise() {
        let tmp = tempfile::tempdir().unwrap();
        let root_str = tmp.path().to_str().unwrap();
        let mailbox = tmp.path().join(".bee/mailbox");
        let jobs = [
            ("job-a", serde_json::json!({"job_id": "job-a", "transport": "paseo", "read_only": true})),
            ("job-b", serde_json::json!({"job_id": "job-b", "pane_id": "w4:p1", "round": 1, "read_only": true})),
            ("job-c", serde_json::json!({"job_id": "job-c", "pane_id": "w4:p2", "round": 1})),
        ];
        for (id, job) in &jobs {
            std::fs::create_dir_all(mailbox.join(id)).unwrap();
            std::fs::write(mailbox.join(id).join("job.json"), job.to_string()).unwrap();
        }
        let live: HashSet<String> = ["w4:p1".to_string(), "w4:p2".to_string()].into_iter().collect();
        let (_, val, lines) = status_with_panes_and_transport(&["--main-root", root_str, "--json"], None, Some(Some(live)));
        assert_eq!(val["jobs"][0]["read_only"], "enforced");
        assert_eq!(val["jobs"][1]["read_only"], "not-enforced");
        assert!(val["jobs"][2].get("read_only").is_none(), "{}", val["jobs"][2]);
        let line = |id: &str| lines.iter().find(|l| l.starts_with(&format!("{id}:"))).unwrap().clone();
        assert!(line("job-a").contains(" read_only=enforced"), "{}", line("job-a"));
        assert!(line("job-b").contains(" read_only=not-enforced"), "{}", line("job-b"));
        assert!(!line("job-c").contains("read_only"), "{}", line("job-c"));
    }

    #[test]
    fn status_reports_context_and_turns_from_the_recorded_transcript() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let root_str = root.to_str().unwrap();
        let bee_dir = root.join(".bee");
        let job_dir = bee_dir.join("mailbox").join("job-ctx");
        std::fs::create_dir_all(&job_dir).unwrap();
        std::fs::write(
            job_dir.join("job.json"),
            serde_json::json!({"job_id": "job-ctx", "pane_id": "w4:p1", "round": 1}).to_string(),
        )
        .unwrap();
        let transcript = root.join("t.jsonl");
        let rows = [
            serde_json::json!({"message": {"id": "a", "model": "claude-opus-4-7", "usage": {"input_tokens": 9}}}),
            serde_json::json!({"message": {"id": "b", "model": "claude-opus-4-7", "usage": {"input_tokens": 3, "cache_read_input_tokens": 12000, "cache_creation_input_tokens": 297}}}),
        ];
        std::fs::write(&transcript, rows.iter().map(Value::to_string).collect::<Vec<_>>().join("\n")).unwrap();
        let write_activity = |path: &str| {
            std::fs::write(
                job_dir.join("activity.json"),
                serde_json::json!({"state": "working", "round": 1, "at": "2020-01-01T00:00:00Z", "transcript_path": path}).to_string(),
            )
            .unwrap();
        };
        write_activity(transcript.to_str().unwrap());

        let panes = || Some(Some(["w4:p1".to_string()].into_iter().collect::<HashSet<String>>()));
        let (_exit, val, lines) = status_with_panes_and_transport(&["--main-root", root_str, "--json"], None, panes());
        let job = &val["jobs"][0];
        assert_eq!(job["ctx_tokens"], serde_json::json!(12300));
        assert_eq!(job["turns"], serde_json::json!(2));
        assert!(lines[0].ends_with(" ctx=12.3k turns=2"), "{}", lines[0]);

        write_activity(root.join("gone.jsonl").to_str().unwrap());
        let (_exit, val, lines) = status_with_panes_and_transport(&["--main-root", root_str, "--json"], None, panes());
        assert_eq!(val["jobs"][0]["ctx_tokens"], Value::Null);
        assert_eq!(val["jobs"][0]["turns"], Value::Null);
        assert!(!lines[0].contains("ctx="), "{}", lines[0]);
    }

    #[test]
    fn fmt_ctx_uses_k_and_m_with_one_decimal() {
        assert_eq!(fmt_ctx(950), "950");
        assert_eq!(fmt_ctx(12_300), "12.3k");
        assert_eq!(fmt_ctx(1_200_000), "1.2M");
    }

    #[test]
    fn status_marks_orphan_job_and_lists_it() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let root_str = root.to_str().unwrap();
        let bee_dir = root.join(".bee");
        let job_dir = bee_dir.join("mailbox").join("job-orphan");
        std::fs::create_dir_all(&job_dir).unwrap();

        let job_spec = serde_json::json!({
            "job_id": "job-orphan",
            "pane_id": "w4:dead",
            "round": 1
        });
        std::fs::write(job_dir.join("job.json"), serde_json::to_string(&job_spec).unwrap()).unwrap();

        // live_panes is empty, so w4:dead is missing
        let (exit, val, _lines) = status_with_panes_and_transport(
            &["--main-root", root_str, "--json"],
            None,
            Some(Some(HashSet::new())),
        );
        assert_eq!(exit, ExitCode::SUCCESS);

        let jobs = val.get("jobs").and_then(Value::as_array).expect("jobs array present");
        assert_eq!(jobs.len(), 1);
        let job = &jobs[0];
        assert_eq!(job.get("job_id"), Some(&Value::String("job-orphan".to_string())));
        assert_eq!(job.get("mark"), Some(&Value::String("interrupted".to_string())));
        assert_eq!(job.get("mark_reason"), Some(&Value::String("process_restarted".to_string())));

        let (mark, reason) = mailbox::read_mark(&bee_dir, "job-orphan").expect("mark exists on disk");
        assert_eq!(mark, mailbox::Mark::Interrupted);
        assert_eq!(reason, Some("process_restarted".to_string()));
    }

    #[test]
    fn status_skips_orphan_sweep_when_transport_cannot_list_panes() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let root_str = root.to_str().unwrap();
        let bee_dir = root.join(".bee");
        let job_dir = bee_dir.join("mailbox").join("job-orphan-skipped");
        std::fs::create_dir_all(&job_dir).unwrap();

        let job_spec = serde_json::json!({
            "job_id": "job-orphan-skipped",
            "pane_id": "w4:dead",
            "round": 1
        });
        std::fs::write(job_dir.join("job.json"), serde_json::to_string(&job_spec).unwrap()).unwrap();

        // live_panes_override = Some(None) represents transport cannot list panes
        let (exit, val, _lines) = status_with_panes_and_transport(
            &["--main-root", root_str, "--json"],
            None,
            Some(None),
        );
        assert_eq!(exit, ExitCode::SUCCESS);

        // Job was NOT marked on disk
        assert_eq!(mailbox::read_mark(&bee_dir, "job-orphan-skipped"), None);

        let jobs = val.get("jobs").and_then(Value::as_array).unwrap();
        assert_eq!(jobs[0].get("mark"), Some(&Value::Null));
    }

    #[test]
    fn status_computes_stalled_and_recovered_transitions() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let root_str = root.to_str().unwrap();
        let bee_dir = root.join(".bee");
        let job_dir = bee_dir.join("mailbox").join("job-stall-rec");
        std::fs::create_dir_all(&job_dir).unwrap();

        let job_spec = serde_json::json!({
            "job_id": "job-stall-rec",
            "pane_id": "w4:alive",
            "round": 1
        });
        std::fs::write(job_dir.join("job.json"), serde_json::to_string(&job_spec).unwrap()).unwrap();

        let mock_transport = MockTransport { alive_pid: Some(4242) };
        let live_panes: HashSet<String> = ["w4:alive".to_string()].into_iter().collect();

        // 1. Stale activity (>120s ago) + alive process -> stalled
        let stale_time = chrono::Utc::now() - chrono::Duration::seconds(mailbox::ACTIVITY_FRESHNESS_SECS + 30);
        let stale_act = serde_json::json!({
            "round": 1,
            "at": stale_time.to_rfc3339(),
            "state": "working"
        });
        std::fs::write(job_dir.join("activity.json"), serde_json::to_string(&stale_act).unwrap()).unwrap();

        let (_exit, val1, _lines) = status_with_panes_and_transport(
            &["--main-root", root_str, "--json"],
            Some(&mock_transport),
            Some(Some(live_panes.clone())),
        );
        let jobs1 = val1.get("jobs").and_then(Value::as_array).unwrap();
        assert_eq!(jobs1[0].get("status"), Some(&Value::String("stalled".to_string())));

        // 2. Activity resumes (fresh) -> recovered once
        let fresh_time = chrono::Utc::now();
        let fresh_act = serde_json::json!({
            "round": 1,
            "at": fresh_time.to_rfc3339(),
            "state": "working"
        });
        std::fs::write(job_dir.join("activity.json"), serde_json::to_string(&fresh_act).unwrap()).unwrap();

        let (_exit, val2, _lines) = status_with_panes_and_transport(
            &["--main-root", root_str, "--json"],
            Some(&mock_transport),
            Some(Some(live_panes.clone())),
        );
        let jobs2 = val2.get("jobs").and_then(Value::as_array).unwrap();
        assert_eq!(jobs2[0].get("status"), Some(&Value::String("recovered".to_string())));

        // 3. Next read -> working
        let (_exit, val3, _lines) = status_with_panes_and_transport(
            &["--main-root", root_str, "--json"],
            Some(&mock_transport),
            Some(Some(live_panes)),
        );
        let jobs3 = val3.get("jobs").and_then(Value::as_array).unwrap();
        assert_eq!(jobs3[0].get("status"), Some(&Value::String("working".to_string())));
    }

    #[test]
    fn status_shows_result_file_status() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let root_str = root.to_str().unwrap();
        let bee_dir = root.join(".bee");

        let job_done_dir = bee_dir.join("mailbox").join("job-done");
        std::fs::create_dir_all(&job_done_dir).unwrap();
        let job_spec = serde_json::json!({
            "job_id": "job-done",
            "pane_id": "w4:p1",
            "round": 1
        });
        std::fs::write(job_done_dir.join("job.json"), serde_json::to_string(&job_spec).unwrap()).unwrap();
        let result_done = serde_json::json!({
            "status": "done",
            "summary": "finished cleanly",
            "files_changed": [],
            "proof": "cargo test"
        });
        std::fs::write(job_done_dir.join("result-1.json"), serde_json::to_string(&result_done).unwrap()).unwrap();

        let (_exit, val, _lines) = status_with_panes_and_transport(
            &["--main-root", root_str, "--json"],
            None,
            Some(Some(HashSet::new())),
        );
        let jobs = val.get("jobs").and_then(Value::as_array).unwrap();
        assert_eq!(jobs[0].get("status"), Some(&Value::String("done".to_string())));
    }

    struct FakeHerdingPaseoCli {
        ls_out: Result<String, String>,
        inspect_map: std::collections::HashMap<String, Result<String, String>>,
    }

    impl paseo::PaseoCli for FakeHerdingPaseoCli {
        fn call(&self, args: &[String]) -> Result<String, String> {
            if args.first().map(|s| s.as_str()) == Some("ls") {
                self.ls_out.clone()
            } else if args.first().map(|s| s.as_str()) == Some("inspect") {
                let id = args.last().cloned().unwrap_or_default();
                self.inspect_map
                    .get(&id)
                    .cloned()
                    .unwrap_or(Err("inspect failed".to_string()))
            } else {
                Ok(String::new())
            }
        }
    }

    pub(super) struct Paseo0224Cli {
        pub(super) agents: Value,
    }

    impl paseo::PaseoCli for Paseo0224Cli {
        fn call(&self, args: &[String]) -> Result<String, String> {
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            if let Some(at) = args.iter().position(|a| *a == "--label") {
                let label = args.get(at + 1).copied().unwrap_or_default();
                if !label.contains('=') {
                    return Err(serde_json::json!({"error": {
                        "code": "INVALID_LABEL",
                        "message": format!("Invalid label format: {label}"),
                        "details": "Labels must include a non-empty key in key=value format"
                    }})
                    .to_string());
                }
            }
            match args.as_slice() {
                ["ls", "-a", "--global", "--json"] => Ok(self.agents.to_string()),
                ["inspect", "--json", id] => self
                    .agents
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|row| row["id"] == *id && row["archivedAt"].is_null())
                    .map(|row| serde_json::json!({"Id": id, "Status": row["status"]}).to_string())
                    .ok_or_else(|| format!("AGENT_NOT_FOUND: {id}")),
                other => Err(format!("unexpected paseo call: {other:?}")),
            }
        }
    }

    #[test]
    fn status_lists_untracked_agents_from_the_paseo_0_22_4_list() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let tracked = root.join(".bee").join("mailbox").join("job-tracked");
        std::fs::create_dir_all(&tracked).unwrap();
        std::fs::write(tracked.join("job.json"), r#"{"transport":"paseo","paseo_agent_id":"agent-tracked","round":1}"#).unwrap();
        let fake = Paseo0224Cli {
            agents: serde_json::json!([
                {"id": "agent-tracked", "status": "running", "archivedAt": null, "labels": {"bee_job": "job-tracked"}},
                {"id": "agent-untracked", "status": "idle", "archivedAt": null, "labels": {"bee_job": "job-gone"}},
                {"id": "agent-archived", "status": "closed", "archivedAt": "2026-12-23T05:15:49.332Z", "labels": {"bee_job": "job-gone"}},
                {"id": "agent-user", "status": "idle", "archivedAt": null, "labels": {}}
            ]),
        };

        let (_exit, val, _lines) = status_with_panes_and_transport_and_paseo(
            &["--main-root", root.to_str().unwrap(), "--json"],
            None,
            Some(None),
            Some(&fake),
        );

        assert_eq!(val["untracked_paseo_agents"], serde_json::json!(["agent-untracked"]));
    }

    #[test]
    fn status_shows_paseo_worker_states_and_blocked_permissions() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let root_str = root.to_str().unwrap();
        let bee_dir = root.join(".bee");

        let job_blk_dir = bee_dir.join("mailbox").join("job-p-block");
        std::fs::create_dir_all(&job_blk_dir).unwrap();
        let spec_blk = serde_json::json!({
            "job_id": "job-p-block",
            "transport": "paseo",
            "paseo_agent_id": "agent-blocked",
            "round": 1
        });
        std::fs::write(job_blk_dir.join("job.json"), serde_json::to_string(&spec_blk).unwrap()).unwrap();

        let job_work_dir = bee_dir.join("mailbox").join("job-p-work");
        std::fs::create_dir_all(&job_work_dir).unwrap();
        let spec_work = serde_json::json!({
            "job_id": "job-p-work",
            "transport": "paseo",
            "paseo_agent_id": "agent-work",
            "round": 1
        });
        std::fs::write(job_work_dir.join("job.json"), serde_json::to_string(&spec_work).unwrap()).unwrap();

        let job_err_dir = bee_dir.join("mailbox").join("job-p-err");
        std::fs::create_dir_all(&job_err_dir).unwrap();
        let spec_err = serde_json::json!({
            "job_id": "job-p-err",
            "transport": "paseo",
            "paseo_agent_id": "agent-err",
            "round": 1
        });
        std::fs::write(job_err_dir.join("job.json"), serde_json::to_string(&spec_err).unwrap()).unwrap();

        let mut inspect_map = std::collections::HashMap::new();
        inspect_map.insert(
            "agent-blocked".to_string(),
            Ok(serde_json::json!({
                "Status": "running",
                "PendingPermissions": [
                    { "id": "req-1", "tool": "terminal.exec" }
                ]
            })
            .to_string()),
        );
        inspect_map.insert(
            "agent-work".to_string(),
            Ok(serde_json::json!({
                "Status": "running",
                "PendingPermissions": []
            })
            .to_string()),
        );
        inspect_map.insert("agent-err".to_string(), Err("timeout".to_string()));

        let fake = FakeHerdingPaseoCli {
            ls_out: Ok(serde_json::json!([
                {"id": "agent-blocked", "labels": {"bee_job": "job-p-block"}, "archived": false},
                {"id": "agent-work", "labels": {"bee_job": "job-p-work"}, "archived": false},
                {"id": "agent-err", "labels": {"bee_job": "job-p-err"}, "archived": false}
            ])
            .to_string()),
            inspect_map,
        };

        let (exit, val, _lines) = status_with_panes_and_transport_and_paseo(
            &["--main-root", root_str, "--json"],
            None,
            Some(Some(HashSet::new())),
            Some(&fake),
        );
        assert_eq!(exit, ExitCode::SUCCESS);

        let jobs = val.get("jobs").and_then(Value::as_array).unwrap();
        assert_eq!(jobs.len(), 3);

        let blk = jobs.iter().find(|j| j.get("job_id").and_then(Value::as_str) == Some("job-p-block")).unwrap();
        assert_eq!(blk.get("transport"), Some(&Value::String("paseo".to_string())));
        assert_eq!(blk.get("paseo_agent_id"), Some(&Value::String("agent-blocked".to_string())));
        assert_eq!(blk.get("paseo_state"), Some(&Value::String("blocked".to_string())));
        assert_eq!(blk.get("status"), Some(&Value::String("blocked".to_string())));
        let perms = blk.get("permissions").and_then(Value::as_array).unwrap();
        assert_eq!(perms.len(), 1);
        assert_eq!(perms[0].get("id"), Some(&Value::String("req-1".to_string())));
        assert_eq!(perms[0].get("tool"), Some(&Value::String("terminal.exec".to_string())));

        let work = jobs.iter().find(|j| j.get("job_id").and_then(Value::as_str) == Some("job-p-work")).unwrap();
        assert_eq!(work.get("transport"), Some(&Value::String("paseo".to_string())));
        assert_eq!(work.get("paseo_agent_id"), Some(&Value::String("agent-work".to_string())));
        assert_eq!(work.get("paseo_state"), Some(&Value::String("working".to_string())));
        assert_eq!(work.get("status"), Some(&Value::String("working".to_string())));
        assert!(work.get("permissions").is_none());

        let err = jobs.iter().find(|j| j.get("job_id").and_then(Value::as_str) == Some("job-p-err")).unwrap();
        assert_eq!(err.get("transport"), Some(&Value::String("paseo".to_string())));
        assert_eq!(err.get("paseo_agent_id"), Some(&Value::String("agent-err".to_string())));
        assert_eq!(err.get("paseo_state"), Some(&Value::String("unknown".to_string())));
        assert_eq!(err.get("status"), Some(&Value::String("unknown".to_string())));

        let (_exit, _val, plain_lines) = status_with_panes_and_transport_and_paseo(
            &["--main-root", root_str],
            None,
            Some(Some(HashSet::new())),
            Some(&fake),
        );
        let blk_line = plain_lines.iter().find(|l| l.starts_with("job-p-block:")).unwrap();
        assert!(blk_line.contains("transport=paseo"));
        assert!(blk_line.contains("paseo_agent_id=agent-blocked"));
        assert!(blk_line.contains("paseo_state=blocked"));
        assert!(blk_line.contains("permissions=req-1:terminal.exec"));
    }

    #[test]
    fn status_parks_a_long_blocked_paseo_job_and_carries_usage_and_mode() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let root_str = root.to_str().unwrap();
        let bee_dir = root.join(".bee");
        let now = chrono::Utc::now();
        let mut inspect_map = std::collections::HashMap::new();
        for (job, agent, age) in [("job-park-old", "agent-old", 121), ("job-park-new", "agent-new", 119)] {
            let dir = bee_dir.join("mailbox").join(job);
            std::fs::create_dir_all(&dir).unwrap();
            let spec = serde_json::json!({
                "job_id": job,
                "transport": "paseo",
                "paseo_agent_id": agent,
                "round": 1,
                "paseo_mode_observed": "default",
                "usage": {"input": 100, "output": 20, "cache_read": null, "cache_write": null, "total_tokens": 1500, "cost_usd": 0.125, "source": "pi-session"}
            });
            std::fs::write(dir.join("job.json"), spec.to_string()).unwrap();
            let updated = (now - chrono::Duration::seconds(age)).to_rfc3339();
            inspect_map.insert(
                agent.to_string(),
                Ok(serde_json::json!({
                    "Status": "running",
                    "UpdatedAt": updated,
                    "Mode": "ask",
                    "PendingPermissions": [{ "id": "req-9", "tool": "terminal.exec" }]
                })
                .to_string()),
            );
        }
        let ls = serde_json::json!([
            {"id": "agent-old", "labels": {"bee_job": "job-park-old"}, "archived": false},
            {"id": "agent-new", "labels": {"bee_job": "job-park-new"}, "archived": false}
        ]);
        let fake = FakeHerdingPaseoCli { ls_out: Ok(ls.to_string()), inspect_map };

        let (exit, val, _) = status_with_panes_and_transport_and_paseo(
            &["--main-root", root_str, "--json"],
            None,
            Some(Some(HashSet::new())),
            Some(&fake),
        );
        assert_eq!(exit, ExitCode::SUCCESS);
        let jobs = val.get("jobs").and_then(Value::as_array).unwrap();
        let job = |id: &str| jobs.iter().find(|j| j["job_id"] == id).unwrap().clone();

        let old = job("job-park-old");
        assert_eq!(old["parked"], Value::Bool(true), "{old}");
        let reason = old["parked_reason"].as_str().unwrap();
        assert!(reason.contains("terminal.exec"), "{reason}");
        assert!(reason.contains("mode ask"), "{reason}");
        assert!(reason.contains("bee herding permit job-park-old allow|deny"), "{reason}");
        assert_eq!(old["paseo_mode_observed"], "default");
        assert_eq!(old["tokens"], 1500);
        assert_eq!(old["cost_usd"], 0.125);

        let fresh = job("job-park-new");
        assert_eq!(fresh["paseo_state"], "blocked");
        assert!(fresh.get("parked").is_none(), "{fresh}");
        assert!(fresh.get("parked_reason").is_none(), "{fresh}");

        let (_, _, lines) = status_with_panes_and_transport_and_paseo(
            &["--main-root", root_str],
            None,
            Some(Some(HashSet::new())),
            Some(&fake),
        );
        let line = lines.iter().find(|l| l.starts_with("job-park-old:")).unwrap();
        assert!(line.contains("parked=true") && line.contains("tokens=1.5k") && line.contains("cost=$0.1250"), "{line}");
    }

    #[test]
    fn status_finds_untracked_agents_by_job_agent_id_when_ls_has_no_labels() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let root_str = root.to_str().unwrap();
        let bee_dir = root.join(".bee");
        let done = bee_dir.join("mailbox").join("job-real-done");
        std::fs::create_dir_all(&done).unwrap();
        std::fs::write(done.join("job.json"), r#"{"transport":"paseo","paseo_agent_id":"agent-real","round":1}"#).unwrap();
        std::fs::write(done.join("result-1.json"), r#"{"status":"done"}"#).unwrap();
        let live = bee_dir.join("mailbox").join("job-real-live");
        std::fs::create_dir_all(&live).unwrap();
        std::fs::write(live.join("job.json"), r#"{"transport":"paseo","paseo_agent_id":"agent-live","round":1}"#).unwrap();
        let ls_json = serde_json::json!([
            {"id": "agent-real", "status": "idle"},
            {"id": "agent-live", "status": "running"},
            {"id": "agent-user", "status": "idle"}
        ])
        .to_string();
        let mut inspect_map = std::collections::HashMap::new();
        inspect_map.insert("agent-live".to_string(), Ok(serde_json::json!({"Status": "running"}).to_string()));
        let fake = FakeHerdingPaseoCli { ls_out: Ok(ls_json), inspect_map };
        let (_exit, val, _lines) = status_with_panes_and_transport_and_paseo(
            &["--main-root", root_str, "--json"],
            None,
            Some(Some(HashSet::new())),
            Some(&fake),
        );
        let untracked: Vec<&str> = val
            .get("untracked_paseo_agents")
            .and_then(Value::as_array)
            .unwrap()
            .iter()
            .filter_map(Value::as_str)
            .collect();
        assert_eq!(untracked, vec!["agent-real"]);
    }

    #[test]
    fn status_untracked_reads_paseo_state_from_disk_before_paseo_ls() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("repo");
        let root_str = root.to_str().unwrap();
        let bee_dir = root.join(".bee");
        let done = bee_dir.join("mailbox").join("job-done");
        std::fs::create_dir_all(&done).unwrap();
        std::fs::write(done.join("result-1.json"), "{}").unwrap();
        let home = tmp.path().join("paseo-home");
        let proj = home.join("agents").join("proj");
        std::fs::create_dir_all(&proj).unwrap();
        std::fs::write(proj.join("agent-disk.json"), r#"{"id":"agent-disk","labels":{"bee_job":"job-done"},"archivedAt":null}"#).unwrap();
        std::fs::write(proj.join("agent-gone.json"), r#"{"id":"agent-gone","labels":{"bee_job":"job-done"},"archivedAt":"2026-10-12T00:00:00Z"}"#).unwrap();
        let ls_json = serde_json::json!([{"id": "agent-cli", "labels": {"bee_job": "job-done"}}]).to_string();
        let fake = FakeHerdingPaseoCli { ls_out: Ok(ls_json), inspect_map: std::collections::HashMap::new() };
        let untracked = |val: &Value| -> Vec<String> {
            val.get("untracked_paseo_agents")
                .and_then(Value::as_array)
                .unwrap()
                .iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        };

        paseo_state::TEST_PASEO_HOME.with(|h| *h.borrow_mut() = Some(home.clone()));
        let (_e, disk_val, _l) = status_with_panes_and_transport_and_paseo(
            &["--main-root", root_str, "--json"],
            None,
            Some(Some(HashSet::new())),
            Some(&fake),
        );
        paseo_state::TEST_PASEO_HOME.with(|h| *h.borrow_mut() = Some(tmp.path().join("no-home")));
        let (_e, cli_val, _l) = status_with_panes_and_transport_and_paseo(
            &["--main-root", root_str, "--json"],
            None,
            Some(Some(HashSet::new())),
            Some(&fake),
        );
        paseo_state::TEST_PASEO_HOME.with(|h| *h.borrow_mut() = None);

        assert_eq!(untracked(&disk_val), vec!["agent-disk"]);
        assert_eq!(untracked(&cli_val), vec!["agent-cli"]);
    }

    #[test]
    fn status_lists_untracked_paseo_agents_and_archives_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let root_str = root.to_str().unwrap();
        let bee_dir = root.join(".bee");

        let mbox_done = bee_dir.join("mailbox").join("job-done");
        std::fs::create_dir_all(&mbox_done).unwrap();
        std::fs::write(mbox_done.join("result-1.json"), "{}").unwrap();

        let mbox_mark = bee_dir.join("mailbox").join("job-marked");
        std::fs::create_dir_all(&mbox_mark).unwrap();
        mailbox::write_mark(&bee_dir, "job-marked", mailbox::Mark::Cancelled, "test").unwrap();

        let mbox_act = bee_dir.join("mailbox").join("job-active");
        std::fs::create_dir_all(&mbox_act).unwrap();
        std::fs::write(mbox_act.join("job.json"), "{}").unwrap();

        let ls_json = serde_json::json!([
            {
                "id": "agent-no-mbox",
                "labels": { "bee_job": "job-non-existent" },
                "archived": false
            },
            {
                "id": "agent-with-done",
                "labels": { "bee_job": "job-done" },
                "archived": false
            },
            {
                "id": "agent-with-mark",
                "labels": { "bee_job": "job-marked" },
                "archived": false
            },
            {
                "id": "agent-active",
                "labels": { "bee_job": "job-active" },
                "archived": false
            },
            {
                "id": "agent-archived",
                "labels": { "bee_job": "job-archived" },
                "archived": true
            }
        ])
        .to_string();

        let fake = FakeHerdingPaseoCli {
            ls_out: Ok(ls_json),
            inspect_map: std::collections::HashMap::new(),
        };

        let (_exit, val, _lines) = status_with_panes_and_transport_and_paseo(
            &["--main-root", root_str, "--json"],
            None,
            Some(Some(HashSet::new())),
            Some(&fake),
        );

        let untracked = val.get("untracked_paseo_agents").and_then(Value::as_array).unwrap();
        let untracked_ids: Vec<&str> = untracked.iter().filter_map(Value::as_str).collect();
        assert_eq!(
            untracked_ids,
            vec!["agent-no-mbox", "agent-with-done", "agent-with-mark"]
        );
    }

    #[test]
    fn status_paseo_stalled_for_old_updated_at_working_for_fresh_or_missing() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let root_str = root.to_str().unwrap();
        let bee_dir = root.join(".bee");

        let job_stale_dir = bee_dir.join("mailbox").join("job-stale");
        std::fs::create_dir_all(&job_stale_dir).unwrap();
        let spec_stale = serde_json::json!({
            "job_id": "job-stale",
            "transport": "paseo",
            "paseo_agent_id": "agent-stale",
            "round": 1
        });
        std::fs::write(job_stale_dir.join("job.json"), serde_json::to_string(&spec_stale).unwrap()).unwrap();

        let job_fresh_dir = bee_dir.join("mailbox").join("job-fresh");
        std::fs::create_dir_all(&job_fresh_dir).unwrap();
        let spec_fresh = serde_json::json!({
            "job_id": "job-fresh",
            "transport": "paseo",
            "paseo_agent_id": "agent-fresh",
            "round": 1
        });
        std::fs::write(job_fresh_dir.join("job.json"), serde_json::to_string(&spec_fresh).unwrap()).unwrap();

        let job_missing_dir = bee_dir.join("mailbox").join("job-missing");
        std::fs::create_dir_all(&job_missing_dir).unwrap();
        let spec_missing = serde_json::json!({
            "job_id": "job-missing",
            "transport": "paseo",
            "paseo_agent_id": "agent-missing",
            "round": 1
        });
        std::fs::write(job_missing_dir.join("job.json"), serde_json::to_string(&spec_missing).unwrap()).unwrap();

        let job_unparseable_dir = bee_dir.join("mailbox").join("job-unparseable");
        std::fs::create_dir_all(&job_unparseable_dir).unwrap();
        let spec_unparseable = serde_json::json!({
            "job_id": "job-unparseable",
            "transport": "paseo",
            "paseo_agent_id": "agent-unparseable",
            "round": 1
        });
        std::fs::write(job_unparseable_dir.join("job.json"), serde_json::to_string(&spec_unparseable).unwrap()).unwrap();

        let old_time = chrono::Utc::now() - chrono::Duration::seconds(mailbox::ACTIVITY_FRESHNESS_SECS + 30);
        let fresh_time = chrono::Utc::now() - chrono::Duration::seconds(10);

        let mut inspect_map = std::collections::HashMap::new();
        inspect_map.insert(
            "agent-stale".to_string(),
            Ok(serde_json::json!({
                "Status": "running",
                "UpdatedAt": old_time.to_rfc3339()
            }).to_string()),
        );
        inspect_map.insert(
            "agent-fresh".to_string(),
            Ok(serde_json::json!({
                "Status": "running",
                "UpdatedAt": fresh_time.to_rfc3339()
            }).to_string()),
        );
        inspect_map.insert(
            "agent-missing".to_string(),
            Ok(serde_json::json!({
                "Status": "running"
            }).to_string()),
        );
        inspect_map.insert(
            "agent-unparseable".to_string(),
            Ok(serde_json::json!({
                "Status": "running",
                "UpdatedAt": "not-a-valid-timestamp"
            }).to_string()),
        );

        let fake = FakeHerdingPaseoCli {
            ls_out: Ok(serde_json::json!([
                {"id": "agent-stale", "labels": {"bee_job": "job-stale"}, "archived": false},
                {"id": "agent-fresh", "labels": {"bee_job": "job-fresh"}, "archived": false},
                {"id": "agent-missing", "labels": {"bee_job": "job-missing"}, "archived": false},
                {"id": "agent-unparseable", "labels": {"bee_job": "job-unparseable"}, "archived": false}
            ]).to_string()),
            inspect_map,
        };

        let (exit, val, _lines) = status_with_panes_and_transport_and_paseo(
            &["--main-root", root_str, "--json"],
            None,
            Some(Some(HashSet::new())),
            Some(&fake),
        );
        assert_eq!(exit, ExitCode::SUCCESS);

        let jobs = val.get("jobs").and_then(Value::as_array).unwrap();
        let stale = jobs.iter().find(|j| j.get("job_id").and_then(Value::as_str) == Some("job-stale")).unwrap();
        assert_eq!(stale.get("status"), Some(&Value::String("stalled".to_string())));
        assert_eq!(stale.get("paseo_state"), Some(&Value::String("working".to_string())));

        let fresh = jobs.iter().find(|j| j.get("job_id").and_then(Value::as_str) == Some("job-fresh")).unwrap();
        assert_eq!(fresh.get("status"), Some(&Value::String("working".to_string())));
        assert_eq!(fresh.get("paseo_state"), Some(&Value::String("working".to_string())));

        let missing = jobs.iter().find(|j| j.get("job_id").and_then(Value::as_str) == Some("job-missing")).unwrap();
        assert_eq!(missing.get("status"), Some(&Value::String("working".to_string())));
        assert_eq!(missing.get("paseo_state"), Some(&Value::String("working".to_string())));

        let unparseable = jobs.iter().find(|j| j.get("job_id").and_then(Value::as_str) == Some("job-unparseable")).unwrap();
        assert_eq!(unparseable.get("status"), Some(&Value::String("working".to_string())));
        assert_eq!(unparseable.get("paseo_state"), Some(&Value::String("working".to_string())));
    }

    #[test]
    fn status_paseo_recovered_after_stalled_when_updated_at_moves() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let root_str = root.to_str().unwrap();
        let bee_dir = root.join(".bee");

        let job_dir = bee_dir.join("mailbox").join("job-paseo-rec");
        std::fs::create_dir_all(&job_dir).unwrap();
        let spec = serde_json::json!({
            "job_id": "job-paseo-rec",
            "transport": "paseo",
            "paseo_agent_id": "agent-rec",
            "round": 1
        });
        std::fs::write(job_dir.join("job.json"), serde_json::to_string(&spec).unwrap()).unwrap();

        let old_time = chrono::Utc::now() - chrono::Duration::seconds(mailbox::ACTIVITY_FRESHNESS_SECS + 30);
        let mut inspect_map1 = std::collections::HashMap::new();
        inspect_map1.insert(
            "agent-rec".to_string(),
            Ok(serde_json::json!({
                "Status": "running",
                "UpdatedAt": old_time.to_rfc3339()
            }).to_string()),
        );
        let rec_ls_out = serde_json::json!([
            {"id": "agent-rec", "labels": {"bee_job": "job-paseo-rec"}, "archived": false}
        ]).to_string();
        let fake1 = FakeHerdingPaseoCli {
            ls_out: Ok(rec_ls_out.clone()),
            inspect_map: inspect_map1,
        };

        let (_exit, val1, _lines) = status_with_panes_and_transport_and_paseo(
            &["--main-root", root_str, "--json"],
            None,
            Some(Some(HashSet::new())),
            Some(&fake1),
        );
        let jobs1 = val1.get("jobs").and_then(Value::as_array).unwrap();
        assert_eq!(jobs1[0].get("status"), Some(&Value::String("stalled".to_string())));

        let moved_time = chrono::Utc::now() - chrono::Duration::seconds(5);
        let mut inspect_map2 = std::collections::HashMap::new();
        inspect_map2.insert(
            "agent-rec".to_string(),
            Ok(serde_json::json!({
                "Status": "running",
                "UpdatedAt": moved_time.to_rfc3339()
            }).to_string()),
        );
        let fake2 = FakeHerdingPaseoCli {
            ls_out: Ok(rec_ls_out.clone()),
            inspect_map: inspect_map2,
        };

        let (_exit, val2, _lines) = status_with_panes_and_transport_and_paseo(
            &["--main-root", root_str, "--json"],
            None,
            Some(Some(HashSet::new())),
            Some(&fake2),
        );
        let jobs2 = val2.get("jobs").and_then(Value::as_array).unwrap();
        assert_eq!(jobs2[0].get("status"), Some(&Value::String("recovered".to_string())));

        let moved_time_3 = chrono::Utc::now() - chrono::Duration::seconds(2);
        let mut inspect_map3 = std::collections::HashMap::new();
        inspect_map3.insert(
            "agent-rec".to_string(),
            Ok(serde_json::json!({
                "Status": "running",
                "UpdatedAt": moved_time_3.to_rfc3339()
            }).to_string()),
        );
        let fake3 = FakeHerdingPaseoCli {
            ls_out: Ok(rec_ls_out),
            inspect_map: inspect_map3,
        };

        let (_exit, val3, _lines) = status_with_panes_and_transport_and_paseo(
            &["--main-root", root_str, "--json"],
            None,
            Some(Some(HashSet::new())),
            Some(&fake3),
        );
        let jobs3 = val3.get("jobs").and_then(Value::as_array).unwrap();
        assert_eq!(jobs3[0].get("status"), Some(&Value::String("working".to_string())));
    }

    #[test]
    fn status_paseo_model_mismatch_and_observed_rows() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let root_str = root.to_str().unwrap();
        let bee_dir = root.join(".bee");

        let job_mismatch_dir = bee_dir.join("mailbox").join("job-mismatch");
        std::fs::create_dir_all(&job_mismatch_dir).unwrap();
        let spec_mismatch = serde_json::json!({
            "job_id": "job-mismatch",
            "transport": "paseo",
            "paseo_agent_id": "agent-mismatch",
            "round": 1,
            "paseo_model_mismatch": true,
            "paseo_model_observed": "claude-3-5-sonnet"
        });
        std::fs::write(job_mismatch_dir.join("job.json"), serde_json::to_string(&spec_mismatch).unwrap()).unwrap();

        let job_match_dir = bee_dir.join("mailbox").join("job-match");
        std::fs::create_dir_all(&job_match_dir).unwrap();
        let spec_match = serde_json::json!({
            "job_id": "job-match",
            "transport": "paseo",
            "paseo_agent_id": "agent-match",
            "round": 1,
            "paseo_model_observed": "gpt-4o"
        });
        std::fs::write(job_match_dir.join("job.json"), serde_json::to_string(&spec_match).unwrap()).unwrap();

        let job_none_dir = bee_dir.join("mailbox").join("job-none");
        std::fs::create_dir_all(&job_none_dir).unwrap();
        let spec_none = serde_json::json!({
            "job_id": "job-none",
            "transport": "paseo",
            "paseo_agent_id": "agent-none",
            "round": 1
        });
        std::fs::write(job_none_dir.join("job.json"), serde_json::to_string(&spec_none).unwrap()).unwrap();

        let mut inspect_map = std::collections::HashMap::new();
        inspect_map.insert(
            "agent-mismatch".to_string(),
            Ok(serde_json::json!({"Status": "running"}).to_string()),
        );
        inspect_map.insert(
            "agent-match".to_string(),
            Ok(serde_json::json!({"Status": "running"}).to_string()),
        );
        inspect_map.insert(
            "agent-none".to_string(),
            Ok(serde_json::json!({"Status": "running"}).to_string()),
        );

        let fake = FakeHerdingPaseoCli {
            ls_out: Ok(serde_json::json!([
                {"id": "agent-mismatch", "labels": {"bee_job": "job-mismatch"}, "archived": false},
                {"id": "agent-match", "labels": {"bee_job": "job-match"}, "archived": false},
                {"id": "agent-none", "labels": {"bee_job": "job-none"}, "archived": false}
            ]).to_string()),
            inspect_map,
        };

        let (_exit, val, _lines) = status_with_panes_and_transport_and_paseo(
            &["--main-root", root_str, "--json"],
            None,
            Some(Some(HashSet::new())),
            Some(&fake),
        );

        let jobs = val.get("jobs").and_then(Value::as_array).unwrap();

        let row_mismatch = jobs.iter().find(|j| j.get("job_id").and_then(Value::as_str) == Some("job-mismatch")).unwrap();
        assert_eq!(row_mismatch.get("model_mismatch"), Some(&Value::Bool(true)));
        assert_eq!(row_mismatch.get("paseo_model_observed"), Some(&Value::String("claude-3-5-sonnet".to_string())));

        let row_match = jobs.iter().find(|j| j.get("job_id").and_then(Value::as_str) == Some("job-match")).unwrap();
        assert_eq!(row_match.get("model_mismatch"), Some(&Value::Bool(false)));
        assert_eq!(row_match.get("paseo_model_observed"), Some(&Value::String("gpt-4o".to_string())));

        let row_none = jobs.iter().find(|j| j.get("job_id").and_then(Value::as_str) == Some("job-none")).unwrap();
        assert_eq!(row_none.get("model_mismatch"), Some(&Value::Bool(false)));
        assert_eq!(row_none.get("paseo_model_observed"), Some(&Value::Null));

        let (_exit, _val, plain_lines) = status_with_panes_and_transport_and_paseo(
            &["--main-root", root_str],
            None,
            Some(Some(HashSet::new())),
            Some(&fake),
        );

        let line_mismatch = plain_lines.iter().find(|l| l.starts_with("job-mismatch:")).unwrap();
        assert!(line_mismatch.contains("model_mismatch=true"));

        let line_match = plain_lines.iter().find(|l| l.starts_with("job-match:")).unwrap();
        assert!(!line_match.contains("model_mismatch"));

        let line_none = plain_lines.iter().find(|l| l.starts_with("job-none:")).unwrap();
        assert!(!line_none.contains("model_mismatch"));
    }

    fn git_worktree(root: &Path) -> PathBuf {
        let wt = root.join("wt");
        std::fs::create_dir_all(&wt).unwrap();
        std::fs::write(wt.join("a.txt"), "one\n").unwrap();
        for args in [
            vec!["init", "-q"],
            vec!["add", "a.txt"],
            vec!["-c", "user.email=t@t", "-c", "user.name=t", "-c", "commit.gpgsign=false", "commit", "-q", "-m", "init"],
        ] {
            assert!(Command::new("git").arg("-C").arg(&wt).args(&args).status().unwrap().success());
        }
        wt
    }

    fn fingerprint_job(root: &Path, job_id: &str, extra: Value) -> PathBuf {
        let wt = git_worktree(root);
        let job_dir = root.join(".bee/mailbox").join(job_id);
        std::fs::create_dir_all(&job_dir).unwrap();
        let mut spec = serde_json::json!({"job_id": job_id, "pane_id": "w4:alive", "round": 1, "cwd": wt.to_str().unwrap()});
        for (k, v) in extra.as_object().unwrap() {
            spec[k] = v.clone();
        }
        std::fs::write(job_dir.join("job.json"), spec.to_string()).unwrap();
        job_dir
    }

    fn backdate_fingerprint(job_dir: &Path, secs: i64) {
        let path = job_dir.join("job.json");
        let mut job: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        job["diff_fingerprint_since"] = Value::String((chrono::Utc::now() - chrono::Duration::seconds(secs)).to_rfc3339());
        std::fs::write(&path, job.to_string()).unwrap();
    }

    fn read_pane_job(root: &Path) -> Value {
        let live: HashSet<String> = ["w4:alive".to_string()].into_iter().collect();
        let (_, val, _) = status_with_panes_and_transport(
            &["--main-root", root.to_str().unwrap(), "--json"],
            Some(&MockTransport { alive_pid: Some(4242) }),
            Some(Some(live)),
        );
        val["jobs"][0].clone()
    }

    fn message_lines(job_dir: &Path) -> Vec<Value> {
        std::fs::read_to_string(job_dir.join("messages.jsonl"))
            .unwrap_or_default()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    #[test]
    fn stall_after_secs_reads_the_knob_and_defaults_to_900() {
        assert_eq!(stall_after_secs(&serde_json::json!({"herding": {"stall_after_secs": 60}})), 60);
        assert_eq!(stall_after_secs(&serde_json::json!({"herding": {"stall_after_secs": 0}})), 900);
        assert_eq!(stall_after_secs(&serde_json::json!({})), 900);
    }

    #[test]
    fn frozen_write_job_stalls_once_with_no_diff_progress_then_recovers() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let job_dir = fingerprint_job(root, "job-frozen", serde_json::json!({}));

        assert_eq!(read_pane_job(root)["status"], "working");
        let job: Value = serde_json::from_str(&std::fs::read_to_string(job_dir.join("job.json")).unwrap()).unwrap();
        assert!(job["diff_fingerprint"].is_string() && job["diff_fingerprint_since"].is_string(), "{job}");

        backdate_fingerprint(&job_dir, 1000);
        let stalled = read_pane_job(root);
        assert_eq!(stalled["status"], "stalled");
        assert_eq!(stalled["stall_reason"], "no_diff_progress");
        assert_eq!(stalled["unread_messages"], 1);
        let msgs = message_lines(&job_dir);
        assert_eq!(msgs.len(), 1);
        assert_eq!(msgs[0]["kind"], "progress");
        let text = msgs[0]["text"].as_str().unwrap();
        assert!(text.starts_with("bee: stalled — no_diff_progress for 100"), "{text}");
        assert!(text.ends_with("s; observe only, nothing was stopped; check with bee herding status"), "{text}");

        assert_eq!(read_pane_job(root)["status"], "stalled");
        assert_eq!(message_lines(&job_dir).len(), 1);

        std::fs::write(root.join("wt/a.txt"), "two\n").unwrap();
        assert_eq!(read_pane_job(root)["status"], "recovered");
        assert_eq!(read_pane_job(root)["status"], "working");
        assert_eq!(message_lines(&job_dir).len(), 1);
    }

    #[test]
    fn moving_fingerprint_never_stalls() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let job_dir = fingerprint_job(root, "job-moving", serde_json::json!({}));
        for n in 0..3 {
            assert_eq!(read_pane_job(root)["status"], "working");
            backdate_fingerprint(&job_dir, 1000);
            std::fs::write(root.join("wt/a.txt"), format!("edit {n}\n")).unwrap();
        }
        assert_eq!(read_pane_job(root)["status"], "working");
        assert!(message_lines(&job_dir).is_empty());
    }

    #[test]
    fn read_only_job_and_non_git_cwd_never_stall_by_fingerprint() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let job_dir = fingerprint_job(root, "job-ro", serde_json::json!({"read_only": true}));
        backdate_fingerprint(&job_dir, 1000);
        assert_eq!(read_pane_job(root)["status"], "working");
        assert_eq!(read_pane_job(root)["status"], "working");
        assert!(message_lines(&job_dir).is_empty());

        let other = tempfile::tempdir().unwrap();
        let job_dir = fingerprint_job(other.path(), "job-nogit", serde_json::json!({"cwd": other.path().join("missing").to_str().unwrap()}));
        backdate_fingerprint(&job_dir, 1000);
        assert_eq!(read_pane_job(other.path())["status"], "working");
        let job: Value = serde_json::from_str(&std::fs::read_to_string(job_dir.join("job.json")).unwrap()).unwrap();
        assert!(job.get("diff_fingerprint").is_none(), "{job}");
    }

    #[test]
    fn paseo_working_job_with_frozen_worktree_stalls_with_no_diff_progress() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let job_dir = fingerprint_job(
            root,
            "job-paseo-frozen",
            serde_json::json!({"transport": "paseo", "paseo_agent_id": "agent-frozen", "pane_id": null}),
        );
        let read = || {
            let mut inspect_map = std::collections::HashMap::new();
            inspect_map.insert(
                "agent-frozen".to_string(),
                Ok(serde_json::json!({"Status": "running", "UpdatedAt": chrono::Utc::now().to_rfc3339()}).to_string()),
            );
            let fake = FakeHerdingPaseoCli {
                ls_out: Ok(serde_json::json!([{"id": "agent-frozen", "labels": {"bee_job": "job-paseo-frozen"}, "archived": false}]).to_string()),
                inspect_map,
            };
            let (_, val, _) = status_with_panes_and_transport_and_paseo(
                &["--main-root", root.to_str().unwrap(), "--json"],
                None,
                Some(Some(HashSet::new())),
                Some(&fake),
            );
            val["jobs"][0].clone()
        };
        assert_eq!(read()["status"], "working");
        backdate_fingerprint(&job_dir, 1000);
        let stalled = read();
        assert_eq!(stalled["status"], "stalled");
        assert_eq!(stalled["stall_reason"], "no_diff_progress");
        assert_eq!(read()["status"], "stalled");
        assert_eq!(message_lines(&job_dir).len(), 1);
    }
}
