// Routing: which argv shapes are served natively.
//
// Native verbs register a `try_native(args, t0) -> Option<ExitCode>` probe:
// returning None (for any reason — an unrecognized flag shape, an argv the
// port never proved) means NO output has been produced and no verb claimed the
// command. `bee rs-info` is a diagnostic outside the porcelain namespace, so
// it can never collide with a porcelain command.
//
// None ends at `emit_unsupported_shape` below — a named refusal on stderr
// with a non-zero exit. Silence is the one outcome forbidden here: a
// dispatcher that neither serves nor complains is indistinguishable from a
// command that succeeded and did nothing.
//
// "Corrupt JSON input" used to be on the list of decline reasons. It no longer
// is — a corrupt store file warns natively (fsutil::warn_corrupt_json) and
// takes the fallback Node's readJson would have returned, so no probe declines
// a command over one.

use crate::verbs;
use std::ffi::OsString;
use std::process::ExitCode;
use std::time::Instant;

/// Human-readable list for `bee rs-info` — keep in sync with the probes below.
pub const PORTED: &[&str] = &[
    "status --brief",
    "hook tools-logger",
    "hook activity",
    "hook codex-subagent-audit",
    "hook chain-nudge",
    "hook state-sync",
    "hook prompt-context",
    "hook session-init",
    "hook model-guard",
    "hook session-close",
    "hook write-guard",
    "cells list",
    "cells ready",
    "cells show",
    "status",
    "orient",
    "reservations list",
    "reservations reserve",
    "reservations release",
    "reservations sweep",
    "decisions active",
    "decisions search",
    "decisions log",
    "decisions tag",
    "decisions redact",
    "decisions archive",
    "audit log|list",
    "capture count",
    "capture list",
    "capture add",
    "capture flush",
    "backlog counts",
    "backlog findings",
    "backlog add",
    "backlog propose",
    "backlog pbi add",
    "backlog pbi status",
    "backlog pbi amend",
    "backlog pbi list",
    "backlog briefs",
    "backlog fix-at close --layer <l> --title <t> --guard <g> --guard-cmd <c> --red-proof <r> [--commit <sha>] [--kept <reason>]",
    "backlog fix-at verify",
    "backlog fix-at next",
    "backlog fix-at promote",
    "feedback count",
    "report usage --transcript <path>|--session <id> [--corr <t-hex>] [--since/--until] [--task] [--json]",
    "report outcomes [--feature <slug>] [--json]",
    "report cap-proof [--json] [--root <store>]",
    "policy report [--json]",
    "policy apply --tighten|--loosen <glob> --owner-said <words> [--json]",
    "report context [--since <iso>] [--projects-dir <path>] [--json]",
    // R3 wave 2
    "--help (all forms, incl. group-scoped)",
    "test",
    // model-role-split D4 — `cells tier` retired with the selector it wrote;
    // `cells escalate` is the escalation half of it, under its own name.
    "cells add|update|claim|unclaim|cap|finish|block|drop|reopen|escalate",
    // slp-dissent-stop-and-ask — a worker's recorded disagreement with the
    // cell it was handed, and the orchestrator's obligated answer to it.
    // `escalate` above keeps its model-tier meaning; the verdict's own
    // `escalate` means escalate A RUNG and never touches the tier.
    "cells dissent|dissent-verdict",
    "cells judge|judge-record|reset-budget|schedule|archive|unarchive",
    // model-role-split D9 — the one-time role backfill over the stored cells.
    "cells backfill-roles [--dry-run]",
    "state worker add|update|remove|clear|prune",
    "state lanes",
    "state session list|bind|unbind|release",
    "state set|gate|scribing-run|compounding-run|plan-rev bump|handoff (no-lane/no-workflow repos)",
    "intent set|show|advance|clear",
    "work show|set",
    // models-show-verb D1 — the raw team role table, descriptions intact
    "team show [--runtime claude|codex]",
    "reviews create|list|show|record|candidate add|candidates|status (--file shapes)",
    "knowledge check|index|list|context",
    "tmp sweep",
    "storage status [--physical] [--json]",
    "storage clean [--run <id>] [--apply] [--json]",
    "storage clean --new-baseline [--apply] [--json]",
    "storage audit [--json]",
    "storage run --feature <f> [--keep <path>]... [--json] -- <command>",
    "storage cache put --key <k> --from <folder> [--json]",
    "storage cache put --key <k> [--json] -- <command>",
    "storage cache path --key <k> [--copy <name>] [--json]",
    "storage cache release --key <k> [--json]",
    "storage cache list [--json]",
    "upkeep due [--kind knowledge|verify|fix-at|curator|eval|ci|deep] [--root <path>] [--json]",
    "upkeep record --kind verify --outcome <clean|changed|blocked> [--scope <a,b>] [--note <text>] [--json]",
    "deep-verify start|range|record|void|check",
    "plan check [--feature <slug>] [--json]",
    "verify impact [--stage quick|affected|full] [--base <ref>] [--files <a,b>] [--json]",
    "verify quick [--base <ref>] [--files <a,b>] [--check <feature>/<check> --reason <text>] [--json]",
    "verify affected --base <ref> [--request-id <id>] [--with-full-tests <reason>] [--accept-map-change <reason> --approved-by <name>] [--fresh] [--json]",
    "verify full [--base <ref>] [--fresh] [--json]",
    "verify upkeep [--base <ref>] [--json]",
    "nav capabilities [--file <f>] [--json]",
    "nav overview --file <f> [--cursor <c>] [--json]",
    "nav definition --file <f> --symbol <s> [--line <n> --column <n>] [--cursor <c>] [--json]",
    "nav references --file <f> --symbol <s> [--line <n> --column <n>] [--cursor <c>] [--save] [--json]",
    "nav annotate [--json]  (reads path:line lines or JSON on stdin)",
    "nav report [--since <iso>] [--json]",
    "nav status [--json]",
    "nav stop [--all] [--json]",
    "design gate [--write] [--json]",
    // R3 wave 3
    "close (incl. --dry-run; lane and non-lane features alike)",
    "dispatch prepare (all kinds; --claim still delegated)",
    "dispatch wave --runtime <claude|codex> [--feature F] [--limit N] [--session-id S] \
     (the current schedule wave, claimed + reserved + prepared in one call, scoped to \
     one resolved feature; --limit bounds how many cells are claimed)",
    "worktree list|register|unregister",
    "feature start|finish",
    // R4 dev surface
    "onboard [--repo-root R] [--apply] [--json] [--repo-hooks] [--plugin-source] \
     [--runtime R] [--claude-md|--no-claude-md] [--global-skills] [--skillstation] \
     [--force-downgrade] \
     [--no-statusline] [--no-claude-settings] [--design-packs <list|none>] [--verify-only]",
    "dev render-skill-trees",
    "dev render-prompt <name> [--var K=V]",
    "dev statusline",
    "dev release-manifest --write|--check|--selftest",
    "dev regen (render-skill-trees -> onboard --repo-root . --apply -> \
     release-manifest --write, stops on the first red)",
    // R6a — the bee-herding cockpit's executable helpers, ported off Node
    "herding classify-lane <PBI-ID>",
    "herding interlock [--main-root PATH]",
    "herding command-template <key> [--main-root PATH]",
    "herding herdr-result <dotted.path> [--context NAME]",
    "herding herdr-pane-id --label <label>",
    // tmux-herding-cockpit D2 — the transport-neutral cockpit vocabulary
    "herding pane current|list|split|run|send-text|read|rename|close|layout|\
     tab-create|tab-list|tab-focus [--main-root PATH]",
    "herding agent-start <job_id> --kind <kind> --pane <pane_id> -- <args…>",
    "herding pane-id --label <label>",
    "herding result <dotted.path>",
    // R3 wave 4 — the last per-group debts
    "state set|gate|scribing-run|compounding-run|plan-rev bump|handoff (ALL repo shapes)",
    "state workflows list|close",
    "decisions supersede|render",
    "backlog rank|badges|render",
    "feedback digest|collect|rank",
    "knowledge promote",
    // R6 — the last debts blocking Node deletion
    "state rebuild-projections",
    "cells claim-next",
    "state route --show",
    "state route --set (repos with no granted worktree)",
    // Linked-worktree coverage. These serve from INSIDE a linked worktree —
    // granted or ungranted — not just the main checkout; every other verb
    // still delegates there. A BROKEN link delegates for everyone. The
    // authoritative flipped/delegated split lives in roots.rs's header.
    "status|status --lanes-full|orient (inside linked worktrees)",
    "reservations list|reserve|release|sweep (inside linked worktrees)",
    // wayfinding-flow — the discovery map registry (D2, D4, D6.3)
    "discovery list [--json]",
    "discovery stub --effort <slug> --from <text> [--json]",
    // slp-blind-lanes — the convergence door over a blind-lane dossier
    "blind check --dossier <path> [--json]",
    // version-verb — release identity, rootless, in the spelling every CLI
    // teaches. `--version`/`-V` are argv aliases of the one verb, not
    // registry entries of their own.
    "version | --version | -V [--json]",
];

// ── the front door's two namespaces ────────────────────────────────────────
//
// Before this, `bee --help` filtered 124 top-level verbs down to 17 and called
// the result a porcelain surface. Nothing had actually moved: the flow the
// lifecycle talks about — route the work, shape it, approve the gate, finish
// the cell — was spelled in terms of the STORE it happens to live in
// (`state route`, `intent set`, `state gate`, `cells finish`), so the skills
// had to carry the translation. Prose was sequencing the machine.
//
// Two changes, both here so the whole split is readable in one place:
//
//   * FLOW_VERBS gives each lifecycle step its own one-token spelling. They
//     are ALIASES, not new behaviour: argv is rewritten and the proven verb
//     runs, so there is exactly one implementation and one set of tests per
//     operation. The target keeps working and keeps its own registry entry;
//     it just leaves the flow surface, since two porcelain spellings of one
//     command would grow the list the flow surface exists to keep short.
//
//   * `bee internal …` is the plumbing namespace. It dispatches identically
//     after the prefix is stripped, and REFUSES a flow verb — so the boundary
//     is real in both directions rather than being a help filter. The bare
//     top-level spellings still work; retiring them is a breaking change with
//     its own migration, and a namespace nobody can call yet would be worse
//     than the filter it replaces.
pub const FLOW_VERBS: &[(&str, &[&str])] = &[
    ("route", &["state", "route"]),
    ("shape", &["intent", "set"]),
    ("gate", &["state", "gate"]),
    ("finish", &["cells", "finish"]),
    ("models", &["team"]),
];

pub const INTERNAL: &str = "internal";

fn flow_expansion(head: &str) -> Option<&'static [&'static str]> {
    FLOW_VERBS.iter().find(|(name, _)| *name == head).map(|(_, to)| *to)
}

/// argv as the verb tree should see it: a flow verb expanded to its target,
/// or one `internal` prefix stripped. None when neither applies.
fn rewrite_front_door(args: &[OsString]) -> Option<Vec<OsString>> {
    let head = args.first()?.to_str()?;
    if head == INTERNAL {
        let rest = &args[1..];
        // A second `internal` is a caller who thinks the namespace nests.
        if rest.first().and_then(|a| a.to_str()) == Some(INTERNAL) {
            return None;
        }
        return Some(rest.to_vec());
    }
    let expansion = flow_expansion(head)?;
    let mut out: Vec<OsString> = expansion.iter().map(OsString::from).collect();
    out.extend_from_slice(&args[1..]);
    Some(out)
}

pub fn try_native(args: &[OsString], t0: Instant) -> Option<ExitCode> {
    if args.first().and_then(|a| a.to_str()) == Some(INTERNAL)
        && let Some(code) = internal_namespace(args, t0) {
            return Some(code);
        }
    // Help probes the argv AS TYPED, before any rewrite. Help renders from
    // the registry, and a flow verb has its own registry entry — so
    // `bee route --help` must describe `bee route`. Rewriting first would
    // answer with `bee state route`, i.e. document a spelling the caller did
    // not use and send them back to the group structure the flow verb exists
    // to hide. (The probe is a no-op for every non-help argv.)
    if let Some(code) = crate::verbs::help::try_native(args, t0) {
        return Some(code);
    }
    let is_models_alias = args.first().and_then(|a| a.to_str()) == Some("models");
    match rewrite_front_door(args) {
        Some(rewritten) => {
            if is_models_alias {
                eprintln!(
                    "bee models show is now bee team show — the config block is team.<runtime>.<role>; models is a read alias."
                );
            }
            dispatch(&rewritten, t0)
        }
        None => dispatch(args, t0),
    }
}

/// The `internal` prefix's own two answers, before anything is dispatched:
/// its help surface, and the refusal that keeps a flow verb out of it.
fn internal_namespace(args: &[OsString], t0: Instant) -> Option<ExitCode> {
    let rest: Vec<&str> = args[1..].iter().filter_map(|a| a.to_str()).collect();
    let wants_help = rest.is_empty() || rest.contains(&"--help");
    if wants_help && rest.iter().all(|t| *t == "--help" || *t == "--json") {
        return crate::verbs::help::internal_surface(rest.contains(&"--json"), t0);
    }
    let head = rest.first()?;
    if flow_expansion(head).is_some() {
        eprintln!(
            "bee: `bee {head}` is a flow command, not plumbing — call it as `bee {head}`, without \
             `internal`. `bee internal --help` lists what the namespace holds."
        );
        return Some(ExitCode::FAILURE);
    }
    None
}

fn dispatch(args: &[OsString], t0: Instant) -> Option<ExitCode> {
    if args.first().and_then(|a| a.to_str()) == Some("rs-info") {
        return Some(rs_info());
    }
    if let Some(code) = try_version(args) {
        return Some(code);
    }
    if let Some(code) = crate::hooks::try_native(args) {
        return Some(code);
    }
    // onboard is a maintenance surface, not a porcelain verb, so it probes
    // BEFORE the verb tree: nothing in `verbs` can claim the word.
    if let Some(code) = crate::onboard::try_native(args) {
        return Some(code);
    }
    // `bee dev …` is the R4 dev-surface namespace (render-skill-trees,
    // render-prompt, statusline, release-manifest). Like onboard it is not a
    // porcelain verb, so it probes before the verb tree; a `dev` shape it
    // does not serve returns None with no output and the unknown-command
    // refusal below reports it.
    if let Some(code) = crate::devtools::try_native(args) {
        return Some(code);
    }
    // `bee herding …` is the R6a home of the bee-herding cockpit's two
    // executable helpers (classify-lane, interlock). No porcelain verb ever
    // spelled `herding`, so like onboard and dev it probes ahead of the verb
    // tree and cannot shadow a served verb.
    // `bee doctor` is the runtime health verdict. Like onboard and dev it is
    // not a porcelain verb, so it probes ahead of the verb tree.
    if let Some(code) = crate::doctor::try_native(args) {
        return Some(code);
    }
    if let Some(code) = crate::herding::try_native(args) {
        return Some(code);
    }
    verbs::try_native(args, t0)
}

/// The end of the line: no probe claimed the argv and no probe emitted
/// anything.
///
/// It used to answer every such argv with one sentence — "unsupported command
/// shape", followed by the group's sub-verb list. For `bee knowledge context`
/// that reads as *this command does not exist*, and then lists `context` among
/// the valid ones. The real answer was "add --work and --budget". An agent
/// that believes a verb is gone goes looking for a detour; an agent told which
/// flag is missing adds the flag. So the refusal now separates the three
/// situations it was collapsing (see crate::catalog):
///
///   * UNKNOWN      — nothing in the registry spells this. Suggest the
///     nearest spellings, or list the group's verbs when the
///     first token IS a group.
///   * UNAVAILABLE  — the registry declares it and this build has no
///     implementation. Name the gap instead of implying a typo.
///   * BAD ARGS     — a real, built command declined this argv. Name the
///     missing required flags, and quote the command's own
///     example.
///
/// Every branch still ends in a non-zero exit with output on exactly one
/// stream, and `--json` still yields `{"error": …}` on stdout so a script that
/// asked for JSON never has to parse an empty document. The JSON form also
/// carries `{kind, command}` — a caller can now BRANCH on the refusal instead
/// of regex-matching prose.
pub fn emit_unsupported_shape(args: &[OsString]) -> ExitCode {
    let shown: Vec<String> = args.iter().map(|a| a.to_string_lossy().into_owned()).collect();
    let (kind, command, msg) = classify(&shown);

    let json = shown.iter().any(|a| a == "--json" || a.starts_with("--json="));
    if json {
        println!(
            "{}",
            crate::jsjson::stringify(&serde_json::json!({
                "error": msg,
                "kind": kind,
                "command": command,
            }))
        );
    } else {
        eprintln!("{msg}");
    }
    ExitCode::FAILURE
}

const HELP_FIX: &str =
    "FIX: `bee --help` for the flow surface, `bee --help --all` for every command.";

/// (kind, resolved command name or null, message).
fn classify(shown: &[String]) -> (&'static str, serde_json::Value, String) {
    if shown.is_empty() {
        return (
            "unknown_command",
            serde_json::Value::Null,
            format!("bee: unknown command (no command given). {HELP_FIX}"),
        );
    }
    let mut leading: Vec<&str> = shown
        .iter()
        .take_while(|t| !t.starts_with("--"))
        .map(String::as_str)
        .collect();
    let attempted = shown.join(" ");
    // Resolve against the argv the verb tree saw, not the one that was typed:
    // `bee internal state shwo` must be answered about `state shwo`, and
    // `bee gate --name x` about `state gate`. The message still quotes what
    // was typed.
    if leading.first() == Some(&INTERNAL) {
        leading.remove(0);
        if leading.is_empty() {
            return (
                "unknown_command",
                serde_json::Value::Null,
                format!("bee: unknown command `bee {attempted}` — `bee internal` is the plumbing namespace, not a command. FIX: `bee internal --help` for what it holds."),
            );
        }
    }
    // A flow verb has its own registry entry, so it resolves as typed — and
    // must, or `bee shape` would report its missing flags against `bee intent
    // set`, naming a command the caller never typed. The expansion is only a
    // fallback for a spelling the registry has not caught up with.
    let expanded: Vec<&str>;
    if crate::catalog::resolve(&leading).is_none()
        && let Some(to) = leading.first().and_then(|h| flow_expansion(h)) {
            expanded = to.iter().copied().chain(leading[1..].iter().copied()).collect();
            leading = expanded;
        }

    let Some((entry, extra)) = crate::catalog::resolve(&leading) else {
        return ("unknown_command", serde_json::Value::Null, unknown_message(&leading, &attempted));
    };

    if let Some(gap) = &entry.unavailable {
        // The honest answer to `bee doctor` after the Node deletion. Saying
        // "unsupported shape" here would send the caller hunting for the right
        // flags for a command that has no code at all.
        return (
            "command_unavailable",
            serde_json::Value::String(entry.name.clone()),
            format!(
                "bee: not built into this binary: `{}` is declared in the command registry, {}. \
                 Nothing ran and nothing changed. FIX: {}",
                entry.invoke, gap.reason, gap.fix
            ),
        );
    }

    if !extra.is_empty() {
        // A real command with a stray positional: `bee status foo`.
        return (
            "unexpected_argument",
            serde_json::Value::String(entry.name.clone()),
            format!(
                "bee: unexpected positional argument `{}` after `{}`. FIX: `{} --help` for the flags it accepts.",
                extra.join(" "),
                entry.invoke,
                entry.invoke
            ),
        );
    }

    let missing = crate::catalog::missing_required(entry, shown);
    if !missing.is_empty() {
        let flags = missing
            .iter()
            .map(|m| format!("--{m} <{}>", entry.type_of(m)))
            .collect::<Vec<_>>()
            .join(" ");
        let named =
            missing.iter().map(|m| format!("--{m}")).collect::<Vec<_>>().join(", ");
        let example = entry
            .examples
            .first()
            .map(|e| format!(" EXAMPLE: {e}"))
            .unwrap_or_default();
        return (
            "missing_required_argument",
            serde_json::Value::String(entry.name.clone()),
            format!(
                "bee: missing required argument(s) for `{}`: {named}. USAGE: {} {flags}.{example}{}",
                entry.invoke,
                entry.invoke,
                flag_card(&entry.name)
            ),
        );
    }

    // Named, built, required flags all present. Two situations look the same
    // from here: a `--flag` the schema does not declare at all (the caller
    // can fix it by spelling one of the accepted flags), or a declared flag
    // refused for its VALUE — an out-of-enum string, a target that does not
    // exist. Only the first has a flag name to offer, so name every unknown
    // flag when there is one; the out-of-enum case keeps today's wording,
    // which is accurate exactly there. Honors cli-ergonomics D1 (8ef2bae6):
    // every problem named in one message.
    let unknown = unknown_flags(entry, shown);
    if !unknown.is_empty() {
        let named = unknown
            .iter()
            .map(|f| match nearest_flag(entry, f) {
                Some(sug) => format!("--{f} (did you mean --{sug}?)"),
                None => format!("--{f}"),
            })
            .collect::<Vec<_>>()
            .join(", ");
        let word = if unknown.len() == 1 { "flag" } else { "flags" };
        return (
            "unsupported_argument_shape",
            serde_json::Value::String(entry.name.clone()),
            format!(
                "bee: unsupported argument shape for `{}`: `bee {attempted}` names unknown {word} \
                 {named}. FIX: `{} --help --brief` for every accepted flag and its type.{}",
                entry.invoke,
                entry.invoke,
                flag_card(&entry.name)
            ),
        );
    }

    // No unknown flag name — the verb declined the argv for a reason of its
    // own (an out-of-enum value, a target that does not exist).
    (
        "unsupported_argument_shape",
        serde_json::Value::String(entry.name.clone()),
        format!(
            "bee: unsupported argument shape for `{}`: `bee {attempted}`. Its required arguments \
             are all present, so what it refused is an optional flag, a flag value, or a target \
             that does not exist. FIX: `{} --help --brief` for every accepted flag and its type.{}",
            entry.invoke,
            entry.invoke,
            flag_card(&entry.name)
        ),
    )
}

fn flag_card(name: &str) -> String {
    let card = crate::verbs::help::brief_card_text(name);
    if card.is_empty() {
        String::new()
    } else {
        format!("\nflags:\n{card}")
    }
}

/// The `--flag` names actually typed, in order, values stripped: `--lane
/// standard` and `--lane=standard` both yield `"lane"`. A bare `--` or an
/// empty flag name (never produced by a real shell, but cheap to guard) is
/// dropped rather than reported as an unknown flag with no name to show.
fn argv_flags(argv: &[String]) -> Vec<&str> {
    argv.iter()
        .filter(|a| a.starts_with("--"))
        .map(|a| a.trim_start_matches('-').split('=').next().unwrap_or(""))
        .filter(|f| !f.is_empty())
        .collect()
}

/// Typed flags the entry's own schema does not declare — the `unsupported_
/// argument_shape` branch's one actionable fact. `--json` is never special-
/// cased: it is a real declared property on almost every entry, so an entry
/// that lacks it is answered honestly rather than silently excused.
fn unknown_flags<'a>(entry: &crate::catalog::Entry, argv: &'a [String]) -> Vec<&'a str> {
    argv_flags(argv).into_iter().filter(|f| !entry.properties.contains_key(*f)).collect()
}

/// The entry's own nearest declared flag spelling, when one is close enough
/// to be worth printing. Same cutoff shape as `catalog::nearest` — allow
/// roughly half the typed length in edits — but computed against this one
/// entry's flags rather than the whole registry.
fn nearest_flag(entry: &crate::catalog::Entry, flag: &str) -> Option<String> {
    let cutoff = 1 + flag.chars().count() / 2;
    entry
        .properties
        .keys()
        .map(|k| (crate::catalog::distance(flag, k), k))
        .filter(|(d, _)| *d <= cutoff)
        .min_by_key(|(d, k)| (*d, (*k).clone()))
        .map(|(_, k)| k.clone())
}

/// Nothing in the registry spells the leading tokens. Two useful answers: when
/// the first token IS a group, list what that group takes (this is what turned
/// `bee state show` and `bee backlog list` — the two shapes the cutover found
/// in live use — into usable output); otherwise suggest nearest spellings.
fn unknown_message(leading: &[&str], attempted: &str) -> String {
    if let Some(group) = leading.first().filter(|g| !g.starts_with('-')) {
        let subs = crate::catalog::group_subverbs(group);
        if !subs.is_empty() {
            let typed = leading[1..].join(" ");
            let got = if typed.is_empty() {
                format!("`bee {group}` is a command group, not a command")
            } else {
                format!("`bee {group}` has no `{typed}` verb")
            };
            return format!(
                "bee: unknown command `bee {attempted}` — {got}. `bee {group}` takes: {}. \
                 FIX: `bee {group} --help` for each verb's flags.",
                subs.join(", ")
            );
        }
    }
    let near = crate::catalog::nearest(leading, 3);
    let hint = if near.is_empty() {
        String::new()
    } else {
        format!(" Closest spellings: {}.", near.join(", "))
    };
    format!("bee: unknown command `bee {attempted}`.{hint} {HELP_FIX}")
}

/// `bee version` — the release identity, in the spelling every CLI teaches
/// (`--version` and `-V` are aliases of the same probe). Rootless like
/// `rs-info`: the answer is compiled in, so it must work in an empty
/// directory, before onboarding, on a broken store. Prints
/// `crate::version::BEE_VERSION` — the plugin-manifest release version, the
/// number `scripts/release.sh` bumps — with the crate version beside it only
/// in `--json`, where `rs-info` already taught callers that the two differ.
///
/// The probe claims exactly `version|--version|-V` plus an optional `--json`.
/// Anything else returns None untouched, so a stray positional still gets the
/// dispatcher's named refusal against the `version` registry entry.
fn try_version(args: &[OsString]) -> Option<ExitCode> {
    let head = args.first()?.to_str()?;
    if !matches!(head, "version" | "--version" | "-V") {
        return None;
    }
    let mut json = false;
    for arg in &args[1..] {
        match arg.to_str() {
            Some("--json") => json = true,
            _ => return None,
        }
    }
    if json {
        println!(
            "{}",
            serde_json::json!({
                "version": crate::version::BEE_VERSION,
                "binary": env!("CARGO_PKG_VERSION"),
            })
        );
    } else {
        println!("bee {}", crate::version::BEE_VERSION);
    }
    Some(ExitCode::SUCCESS)
}

fn rs_info() -> ExitCode {
    let info = serde_json::json!({
        "runtime": "rust",
        "version": env!("CARGO_PKG_VERSION"),
        "bee_version": crate::version::BEE_VERSION,
        "ported": PORTED,
        "fallback": null,
    });
    println!("{}", serde_json::to_string_pretty(&info).unwrap());
    ExitCode::SUCCESS
}
