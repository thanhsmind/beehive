// bee help surfaces — top-level `--help`, and group/command-scoped help
// (`bee <group> [verb] --help` [--json], GH #23).
//
// Registry data: crate::registry::REGISTRY_PAYLOAD is the
// `{schema_version, commands}` JSON string compiled into the binary — parsed
// ONCE here (serde_json preserve_order keeps registry order) and rendered.
//
// Semantics:
//   - Top-level `--help` fires on `argv[0] === '--help'` ONLY, BEFORE root
//     resolution and BEFORE the drift-cache write (no manifest_changed line,
//     no .bee/cache/manifest-hash.json touch). The isDirectRun wrapper still
//     times the call: splitCommandTokens on a flag-only argv yields no
//     leading tokens, resolveCommand returns null, so the timing record and
//     the stderr line carry cmd 'unknown' ("[bee] unknown Nms"), appended to
//     <findRepoRoot(cwd) || cwd>/.bee/logs/timings.jsonl.
//   - Group/command-scoped help (`bee <group> [verb] --help` [--json]) also
//     fires BEFORE root resolution / drift; it times under the RESOLVED
//     command name with dots as spaces ("[bee] cells ready Nms").
//   - Field selection: toManifestEntries picks exactly {name, invoke,
//     description, parameters, examples, deprecated} in that literal order —
//     registry entries carry MORE keys (surface); a key absent on the source
//     entry destructures to undefined and JSON.stringify drops it, so
//     present-keys-only are copied here. --all appends surface LAST
//     (`entry.surface === 'porcelain' ? 'porcelain' : 'plumbing'`).
//   - JSON manifests are `JSON.stringify(manifest, null, 2) + "\n"`:
//     top-level {schema_version, surface, total_commands, commands} (surface
//     'porcelain'|'all'; total_commands is ALWAYS the full registry length),
//     group-scoped {schema_version, commands}.
//
// Routing: only proven shapes are served —
//   - `--help` with every following token in {--json, --all};
//   - `<leading...> --help` where every flag token is in {--help, --json},
//     the leading tokens resolve (longest registry prefix, or the legacy
//     fallback shape) with NO extra tokens, and the resolved name matches at
//     least one registry entry (itself or a "<name>." prefix).
// Anything else — junk flags, `--json=x` forms, unresolved groups (the
// nearest-match machinery owns those bytes), stray positionals, non-unicode
// argv, linked-worktree roots — returns None before ANY output, and the
// unknown-command refusal reports it.

use crate::jsjson;
use crate::roots::{resolve_store_root_any as resolve_store_root, Roots};
use crate::verbs::{emit_unsupported_root, record_timing};
use serde_json::{Map, Value};
use std::collections::HashSet;
use std::ffi::OsString;
use std::process::ExitCode;
use std::sync::OnceLock;
use std::time::Instant;

pub fn try_native(args: &[OsString], t0: Instant) -> Option<ExitCode> {
    let strs: Vec<&str> = args
        .iter()
        .map(|a| a.to_str())
        .collect::<Option<Vec<_>>>()?;
    if strs.first() == Some(&"--help") {
        // handleHelp reads json/all via argv.includes(...) — any OTHER token
        // is ignored by Node; those unproven shapes delegate instead.
        if !strs[1..]
            .iter()
            .all(|t| *t == "--json" || *t == "--all" || *t == "--names")
        {
            return None;
        }
        return top_level(
            strs.contains(&"--json"),
            strs.contains(&"--all"),
            strs.contains(&"--names"),
            t0,
        );
    }
    group_scoped(&strs, t0)
}

// ── embedded registry, parsed once ─────────────────────────────────────────

struct ParsedRegistry {
    schema_version: Value,
    commands: Vec<Map<String, Value>>,
}

fn parse_registry() -> Option<ParsedRegistry> {
    let payload: Value = serde_json::from_str(crate::registry::REGISTRY_PAYLOAD).ok()?;
    let obj = payload.as_object()?;
    let schema_version = obj.get("schema_version")?.clone();
    let commands = obj
        .get("commands")?
        .as_array()?
        .iter()
        .map(|e| e.as_object().cloned())
        .collect::<Option<Vec<_>>>()?;
    Some(ParsedRegistry {
        schema_version,
        commands,
    })
}

fn registry() -> Option<&'static ParsedRegistry> {
    static CELL: OnceLock<Option<ParsedRegistry>> = OnceLock::new();
    CELL.get_or_init(parse_registry).as_ref()
}

// ── top-level --help (handleHelp) ──────────────────────────────────────────

fn top_level(json: bool, all: bool, names: bool, t0: Instant) -> Option<ExitCode> {
    let reg = registry()?;
    // Timing root: the resolved repo root, falling back to cwd. Help reads
    // NOTHING but the embedded registry, so the WIDE door serves both grant
    // states; only a broken link is left to emit.
    let cwd = std::env::current_dir().ok()?;
    let root = match resolve_store_root(&cwd) {
        Roots::Ordinary(r) => r,
        Roots::None => cwd.clone(),
        Roots::Unsupported(why) => {
            return Some(emit_unsupported_root(&cwd, "unknown", json, t0, &why))
        }
    };

    let total = reg.commands.len();
    if names {
        let rows: Vec<&Map<String, Value>> = if all {
            reg.commands.iter().collect()
        } else {
            reg.commands.iter().filter(|e| is_porcelain(e) && !is_unavailable(e)).collect()
        };
        let surface = if all { "all" } else { "porcelain" };
        if json {
            let mut manifest = Map::new();
            manifest.insert("schema_version".into(), reg.schema_version.clone());
            manifest.insert("surface".into(), Value::from(surface));
            manifest.insert("view".into(), Value::from("names"));
            manifest.insert("total_commands".into(), Value::from(total as u64));
            manifest.insert(
                "commands".into(),
                Value::Array(rows.iter().map(|e| Value::Object(names_entry(e))).collect()),
            );
            println!("{}", jsjson::stringify_pretty(&Value::Object(manifest)));
        } else {
            for entry in &rows {
                let invoke = entry.get("invoke").and_then(Value::as_str).unwrap_or("");
                let mark = if is_unavailable(entry) { " [not built]" } else { "" };
                println!("{invoke}{mark} — {}", first_sentence(entry));
            }
            println!(
                "{} command(s){}. Full text for one: `bee <command> --help`; everything at once: \
                 `bee --help --all`.",
                rows.len(),
                if all { String::new() } else { format!(" of {total}") }
            );
        }
        record_timing(&root, "unknown", t0, true);
        return Some(ExitCode::SUCCESS);
    }
    if all {
        let commands: Vec<Value> = reg
            .commands
            .iter()
            .map(|e| Value::Object(surfaced_manifest_entry(e)))
            .collect();
        if json {
            let mut manifest = Map::new();
            manifest.insert("schema_version".into(), reg.schema_version.clone());
            manifest.insert("surface".into(), Value::from("all"));
            manifest.insert("total_commands".into(), Value::from(total as u64));
            manifest.insert("commands".into(), Value::Array(commands));
            println!("{}", jsjson::stringify_pretty(&Value::Object(manifest)));
        } else {
            print!("{}", render_help_text(&commands, &[], &reg.schema_version));
        }
    } else {
        // The flow surface lists only what this binary can actually run. An
        // unavailable porcelain verb (`doctor`, after the Node deletion) used
        // to sit here looking like any other command; the whole point of the
        // porcelain list is that an agent can call everything on it.
        let porcelain: Vec<&Map<String, Value>> = reg
            .commands
            .iter()
            .filter(|e| is_porcelain(e) && !is_unavailable(e))
            .collect();
        let commands: Vec<Value> = porcelain
            .iter()
            .map(|e| Value::Object(manifest_entry(e)))
            .collect();
        if json {
            let mut manifest = Map::new();
            manifest.insert("schema_version".into(), reg.schema_version.clone());
            manifest.insert("surface".into(), Value::from("porcelain"));
            manifest.insert("total_commands".into(), Value::from(total as u64));
            manifest.insert("commands".into(), Value::Array(commands));
            println!("{}", jsjson::stringify_pretty(&Value::Object(manifest)));
        } else {
            let unavailable = reg.commands.iter().filter(|e| is_unavailable(e)).count();
            let footer = help_footer_lines(total, porcelain.len(), unavailable);
            print!("{}", render_help_text(&commands, &footer, &reg.schema_version));
        }
    }
    record_timing(&root, "unknown", t0, true);
    Some(ExitCode::SUCCESS)
}

// ── `bee internal --help` — the plumbing namespace's own surface ───────────

/// Everything that is NOT on the flow surface, rendered under the `bee
/// internal …` spelling. The list is the same registry rows `--help --all`
/// shows minus the flow verbs; what this adds is the NAME for them, so a
/// reader learns the namespace exists from the tool rather than from prose.
pub fn internal_surface(json: bool, t0: Instant) -> Option<ExitCode> {
    let reg = registry()?;
    let cwd = std::env::current_dir().ok()?;
    let root = match resolve_store_root(&cwd) {
        Roots::Ordinary(r) => r,
        Roots::None => cwd.clone(),
        Roots::Unsupported(why) => {
            return Some(emit_unsupported_root(&cwd, "internal", json, t0, &why))
        }
    };
    let plumbing: Vec<&Map<String, Value>> = reg
        .commands
        .iter()
        .filter(|e| !is_porcelain(e) && !is_unavailable(e))
        .collect();
    let entries: Vec<Value> = plumbing
        .iter()
        .map(|e| {
            let mut m = manifest_entry(e);
            // Spelled the way the namespace is called, not the way the
            // legacy top-level spelling reads.
            if let Some(Value::String(invoke)) = m.get_mut("invoke") {
                *invoke = format!("bee internal {}", invoke.trim_start_matches("bee "));
            }
            Value::Object(m)
        })
        .collect();
    if json {
        let mut manifest = Map::new();
        manifest.insert("schema_version".into(), reg.schema_version.clone());
        manifest.insert("surface".into(), Value::from("internal"));
        manifest.insert("total_commands".into(), Value::from(reg.commands.len() as u64));
        manifest.insert("commands".into(), Value::Array(entries));
        println!("{}", jsjson::stringify_pretty(&Value::Object(manifest)));
    } else {
        let footer = vec![format!(
            "{} plumbing command(s). Each also answers to its bare top-level spelling (`bee state gate` == `bee internal state gate`); `bee internal` is the one that says which surface it belongs to. Run \"bee --help\" for the flow surface.",
            plumbing.len()
        )];
        print!("{}", render_help_text(&entries, &footer, &reg.schema_version));
    }
    record_timing(&root, "internal", t0, true);
    Some(ExitCode::SUCCESS)
}

// ── group/command-scoped help (main() ~8409) ───────────────────────────────

fn group_scoped(argv: &[&str], t0: Instant) -> Option<ExitCode> {
    let (leading, rest) = split_command_tokens(argv);
    if leading.is_empty() || !rest.contains(&"--help") {
        return None;
    }
    // Proven-shape gate: Node ignores extra rest tokens in this branch, but
    // only the documented flag pair is served natively.
    if !rest
        .iter()
        .all(|t| *t == "--help" || *t == "--json" || *t == "--brief")
    {
        return None;
    }

    let reg = registry()?;
    let names: HashSet<&str> = reg
        .commands
        .iter()
        .filter_map(|e| e.get("name").and_then(Value::as_str))
        .collect();
    let (command_name, extra) = resolve_command(&leading, &names);
    if !extra.is_empty() {
        // Node still shows group help for e.g. `bee status foo --help`;
        // stray-positional shapes stay with Node regardless.
        return None;
    }
    let prefix = format!("{command_name}.");
    let filtered: Vec<&Map<String, Value>> = reg
        .commands
        .iter()
        .filter(|e| {
            e.get("name")
                .and_then(Value::as_str)
                .is_some_and(|n| n == command_name || n.starts_with(&prefix))
        })
        .collect();
    if filtered.is_empty() {
        // Unresolved group/verb: Node's fallback machinery owns those bytes.
        return None;
    }

    let cwd = std::env::current_dir().ok()?;
    let root = match resolve_store_root(&cwd) {
        Roots::Ordinary(r) => r,
        Roots::None => cwd.clone(),
        Roots::Unsupported(why) => {
            let cmd = command_name.replace('.', " ");
            let j = rest.contains(&"--json");
            return Some(emit_unsupported_root(&cwd, &cmd, j, t0, &why));
        }
    };

    // jsonRequested: rest.some(t === '--json' || t.startsWith('--json=')) —
    // the '=' forms never reach here (proven-shape gate above delegates them).
    let json_requested = rest.contains(&"--json");
    let entries: Vec<Value> = filtered
        .iter()
        .map(|e| Value::Object(manifest_entry(e)))
        .collect();
    if json_requested {
        let mut manifest = Map::new();
        manifest.insert("schema_version".into(), reg.schema_version.clone());
        manifest.insert("commands".into(), Value::Array(entries));
        println!("{}", jsjson::stringify_pretty(&Value::Object(manifest)));
    } else if rest.contains(&"--brief") {
        let cards: Vec<String> = entries.iter().map(|e| brief_card(e).join("\n")).collect();
        println!("{}", cards.join("\n\n"));
    } else {
        print!("{}", render_help_text(&entries, &[], &reg.schema_version));
    }
    record_timing(&root, &command_name.replace('.', " "), t0, true);
    Some(ExitCode::SUCCESS)
}

// ── split_command_tokens / resolve_command ──────────────────────────────────

fn split_command_tokens<'a>(argv: &[&'a str]) -> (Vec<&'a str>, Vec<&'a str>) {
    let mut i = 0;
    while i < argv.len() && !argv[i].starts_with("--") {
        i += 1;
    }
    (argv[..i].to_vec(), argv[i..].to_vec())
}

/// Longest-prefix match over registry names, with the legacy fallback shapes
/// (bare token for length 1, "<group>.<verb>" for length ≥ 2). Only called
/// with non-empty `leading`.
fn resolve_command(leading: &[&str], names: &HashSet<&str>) -> (String, Vec<String>) {
    for n in (1..=leading.len()).rev() {
        let candidate = leading[..n].join(".");
        if names.contains(candidate.as_str()) {
            return (candidate, leading[n..].iter().map(|s| s.to_string()).collect());
        }
    }
    if leading.len() == 1 {
        return (leading[0].to_string(), Vec::new());
    }
    (
        format!("{}.{}", leading[0], leading[1]),
        leading[2..].iter().map(|s| s.to_string()).collect(),
    )
}

// ── manifest entry shaping (toManifestEntries / toSurfacedManifestEntries) ─

/// toManifestEntries' object-literal key order. A key absent on the source
/// entry destructures to undefined in JS and JSON.stringify drops it — so
/// only present keys are copied; extra source keys (surface, ...) never leak.
/// `unavailable` is the seventh key and the one addition to Node's list: it is
/// present ONLY on entries this binary declares but does not implement, so
/// every other entry's manifest is byte-identical to what it was. Without it
/// `--help --json` — the surface agents read to decide what to call — would go
/// on advertising 23 commands the dispatcher refuses.
const MANIFEST_KEYS: [&str; 7] = [
    "name",
    "invoke",
    "description",
    "parameters",
    "examples",
    "deprecated",
    "unavailable",
];

fn manifest_entry(entry: &Map<String, Value>) -> Map<String, Value> {
    let mut out = Map::new();
    for key in MANIFEST_KEYS {
        if let Some(v) = entry.get(key) {
            out.insert(key.to_string(), v.clone());
        }
    }
    out
}

// ── `--names`: the index view ──────────────────────────────────────────────
//
// `bee --help --all --json` is the map an agent is told to read, and it is
// 212 KB — roughly 53k tokens, most of a small context window, to answer
// "what may I call". Every byte of it is real (each entry's description is
// the contract for that verb), so the fix is not to shorten the descriptions
// but to offer an INDEX: the invocation, whether it is built, and one
// sentence. ~7 KB for the whole registry. An agent reads the index, then
// spends the tokens on `bee <command> --help` for the one verb it is about
// to call.
//
// The `unavailable` marker rides along even here: an index that lists a verb
// this binary cannot run would recreate exactly the drift the registry laws
// exist to catch.

/// The first sentence of a description — up to the first ". ", em-dash clause
/// break, or 160 chars, whichever comes first.
fn first_sentence(entry: &Map<String, Value>) -> String {
    let desc = entry.get("description").and_then(Value::as_str).unwrap_or("");
    split_description(desc).0
}

fn split_description(desc: &str) -> (String, String) {
    let cut = desc
        .find(". ")
        .map(|i| i + 1)
        .or_else(|| desc.find(" — ").or_else(|| desc.find(" - ")))
        .unwrap_or(desc.len());
    let cut = cut.min(desc.len());
    let mut s = desc[..cut].trim().to_string();
    let mut rest = desc[cut..].trim().trim_start_matches(['—', '-']).trim().to_string();
    if s.chars().count() > 160 {
        let end = s.char_indices().nth(157).map(|(i, _)| i).unwrap_or(s.len());
        s.truncate(end);
        s.push('…');
        rest = desc.trim().to_string();
    }
    (s, rest)
}

fn names_entry(entry: &Map<String, Value>) -> Map<String, Value> {
    let mut out = Map::new();
    for key in ["name", "invoke"] {
        if let Some(v) = entry.get(key) {
            out.insert(key.to_string(), v.clone());
        }
    }
    out.insert(
        "surface".into(),
        Value::from(if is_porcelain(entry) { "porcelain" } else { "plumbing" }),
    );
    out.insert("summary".into(), Value::from(first_sentence(entry)));
    if is_unavailable(entry) {
        out.insert("unavailable".into(), Value::Bool(true));
    }
    out
}

fn is_porcelain(entry: &Map<String, Value>) -> bool {
    // `e.surface === 'porcelain'` — strict string equality.
    entry.get("surface").and_then(Value::as_str) == Some("porcelain")
}

/// Declared in the registry, not built into this binary. See crate::catalog.
fn is_unavailable(entry: &Map<String, Value>) -> bool {
    entry.get("unavailable").and_then(Value::as_object).is_some()
}

fn surfaced_manifest_entry(entry: &Map<String, Value>) -> Map<String, Value> {
    let mut out = manifest_entry(entry);
    let surface = if is_porcelain(entry) { "porcelain" } else { "plumbing" };
    out.insert("surface".to_string(), Value::from(surface));
    out
}

fn help_footer_lines(total: usize, porcelain: usize, unavailable: usize) -> Vec<String> {
    let mut lines = vec![format!(
        "{} more command(s) are plumbing — run \"bee internal --help\" for that namespace, or \"bee --help --all\" for every command at once.",
        total - porcelain - unavailable
    )];
    if unavailable > 0 {
        // Counted separately and said out loud. Folding them into "plumbing"
        // would keep the old lie in a new place: they are not hidden because
        // they are low-level, they are hidden because they do not run.
        lines.push(format!(
            "{unavailable} command(s) are declared in the registry but NOT built into this binary; \
             \"bee --help --all\" marks each one with its reason."
        ));
    }
    // Named here because a reader who has not seen this line will reach for
    // `--all` — which is the full contract text for 139 commands, and by far
    // the most expensive thing this CLI can print into a context window.
    lines.push(
        "For an index instead of full text — one line per command — add \"--names\" to either \
         form."
            .to_string(),
    );
    lines
}

// ── render_help_text ─────────────────────────────────────────────────────

/// JS template-literal interpolation for a manifest field: missing key →
/// "undefined", null → "null", strings raw.
fn js_display(v: Option<&Value>) -> String {
    match v {
        None => "undefined".to_string(),
        Some(v) => jsjson::js_to_string(v),
    }
}

fn js_truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().map(|f| f != 0.0 && !f.is_nan()).unwrap_or(true),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

/// ECMA WhiteSpace ∪ LineTerminator — String.prototype.trimEnd's char set.
fn is_js_whitespace(c: char) -> bool {
    matches!(
        c,
        '\u{0009}' | '\u{000A}' | '\u{000B}' | '\u{000C}' | '\u{000D}' | '\u{0020}'
            | '\u{00A0}' | '\u{1680}' | '\u{2000}'..='\u{200A}' | '\u{2028}' | '\u{2029}'
            | '\u{202F}' | '\u{205F}' | '\u{3000}' | '\u{FEFF}'
    )
}

/// First three characters of a JSON-schema type name (`"string"` → `"str"`),
/// the same abbreviation `command_surface_lines` (session_preamble/budget.rs)
/// renders with — kept as its own copy here since this module reads
/// registry-shaped `Value` maps, never the parsed `catalog::Entry` that
/// section works from.
fn type_abbrev(schema_type: &str) -> String {
    schema_type.chars().take(3).collect()
}

/// The full declared flag surface for one manifest entry, in the compact
/// shape the session preamble's `### Command surface` section uses:
/// `--flag*:type ...`, `*` marking a required flag, `--json` always dropped
/// (its omission is stated once, in the render's own header note, never
/// repeated per line). `None` when the entry declares no properties at all
/// (or only `json`) — the fka-4 required-only line's "only a non-empty
/// list prints" behavior, folded to cover optional flags too.
fn flags_line(entry: &Value) -> Option<String> {
    let properties = entry
        .as_object()?
        .get("parameters")?
        .get("properties")?
        .as_object()?;
    let required: HashSet<&str> = entry
        .as_object()
        .and_then(|m| m.get("parameters"))
        .and_then(|p| p.get("required"))
        .and_then(Value::as_array)
        .map(|r| r.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let flags: Vec<String> = properties
        .iter()
        .filter(|(k, _)| k.as_str() != "json")
        .map(|(k, v)| {
            let star = if required.contains(k.as_str()) { "*" } else { "" };
            let t = v.get("type").and_then(Value::as_str).unwrap_or("value");
            format!("--{k}{star}:{}", type_abbrev(t))
        })
        .collect();
    if flags.is_empty() {
        None
    } else {
        Some(flags.join(" "))
    }
}

/// Detailed per-flag breakdown for a single-entry render (`bee <verb> --help`).
/// One indented line per flag: `--name`, `*` when required, the type
/// abbreviation in parens, an em-dash, and the registry description. A flag
/// with no description falls back to `--name*:typ`. `--json` is omitted.
/// `None` when the entry declares no properties at all (or only `json`).
fn flags_detail_lines(entry: &Value) -> Option<Vec<String>> {
    let properties = entry
        .as_object()?
        .get("parameters")?
        .get("properties")?
        .as_object()?;
    let required: HashSet<&str> = entry
        .as_object()
        .and_then(|m| m.get("parameters"))
        .and_then(|p| p.get("required"))
        .and_then(Value::as_array)
        .map(|r| r.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let flags: Vec<String> = properties
        .iter()
        .filter(|(k, _)| k.as_str() != "json")
        .map(|(k, v)| {
            let star = if required.contains(k.as_str()) { "*" } else { "" };
            let t = v.get("type").and_then(Value::as_str).unwrap_or("value");
            let abbrev = type_abbrev(t);
            match v.get("description").and_then(Value::as_str) {
                Some(desc) if !desc.trim().is_empty() => {
                    format!("--{k}{star} ({abbrev}) — {desc}")
                }
                _ => format!("--{k}{star}:{abbrev}"),
            }
        })
        .collect();
    if flags.is_empty() {
        None
    } else {
        Some(flags)
    }
}

const BRIEF_DESC_MAX: usize = 80;

pub(crate) fn brief_card(entry: &Value) -> Vec<String> {
    let get = |k: &str| entry.as_object().and_then(|m| m.get(k));
    let (sentence, _) = split_description(&js_display(get("description")));
    let summary = sentence.split(" — ").next().unwrap_or(&sentence).to_string();
    let mut lines = vec![js_display(get("invoke")), format!("    {summary}")];
    let properties = entry
        .get("parameters")
        .and_then(|p| p.get("properties"))
        .and_then(Value::as_object);
    let required: HashSet<&str> = entry
        .get("parameters")
        .and_then(|p| p.get("required"))
        .and_then(Value::as_array)
        .map(|r| r.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    for (k, v) in properties.into_iter().flatten().filter(|(k, _)| k.as_str() != "json") {
        let star = if required.contains(k.as_str()) { "*" } else { "" };
        let abbrev = type_abbrev(v.get("type").and_then(Value::as_str).unwrap_or("value"));
        let desc = v
            .get("description")
            .and_then(Value::as_str)
            .map(|d| d.split_whitespace().collect::<Vec<_>>().join(" "))
            .unwrap_or_default();
        if desc.is_empty() {
            lines.push(format!("  --{k}{star} ({abbrev})"));
        } else if desc.chars().count() > BRIEF_DESC_MAX {
            let cut: String = desc.chars().take(BRIEF_DESC_MAX - 1).collect();
            lines.push(format!("  --{k}{star} ({abbrev}) — {cut}…"));
        } else {
            lines.push(format!("  --{k}{star} ({abbrev}) — {desc}"));
        }
    }
    lines
}

pub(crate) fn brief_card_text(name: &str) -> String {
    let Some(reg) = registry() else {
        return String::new();
    };
    reg.commands
        .iter()
        .find(|e| e.get("name").and_then(Value::as_str) == Some(name))
        .map(|e| brief_card(&Value::Object(manifest_entry(e))).join("\n"))
        .unwrap_or_default()
}

/// True when at least one rendered entry declares a `json` property — the
/// trigger for the one, render-wide header note that states its omission
/// instead of repeating it on every flags line.
fn any_entry_takes_json(entries: &[Value]) -> bool {
    entries.iter().any(|e| {
        e.as_object()
            .and_then(|m| m.get("parameters"))
            .and_then(|p| p.get("properties"))
            .and_then(Value::as_object)
            .is_some_and(|props| props.contains_key("json"))
    })
}

fn render_help_text(entries: &[Value], footer_lines: &[String], schema_version: &Value) -> String {
    let mut lines: Vec<String> = vec![format!(
        "bee — unified CLI dispatcher (schema_version {})",
        jsjson::js_to_string(schema_version)
    )];
    if any_entry_takes_json(entries) {
        lines.push(
            "Nearly every command below also takes a `json` flag for machine-readable output \
             — omitted from every flags line."
                .to_string(),
        );
    }
    lines.push(String::new());
    let is_single = entries.len() == 1;
    for entry in entries {
        let get = |k: &str| entry.as_object().and_then(|m| m.get(k));
        lines.push(js_display(get("invoke")));
        let description = js_display(get("description"));
        let mut rest = String::new();
        if is_single {
            let first;
            (first, rest) = split_description(&description);
            lines.push(format!("    {first}"));
            if let Some(detail) = flags_detail_lines(entry) {
                lines.push("    flags:".to_string());
                for flag in detail {
                    lines.push(format!("      {flag}"));
                }
            }
        } else {
            lines.push(format!("    {description}"));
            if let Some(flags) = flags_line(entry) {
                lines.push(format!("    flags: {flags}"));
            }
        }
        if !rest.is_empty() {
            lines.push("    details:".to_string());
            for line in rest.lines() {
                lines.push(if line.is_empty() { String::new() } else { format!("      {line}") });
            }
        }
        if let Some(surface) = get("surface")
            && js_truthy(surface) {
                lines.push(format!("    surface: {}", jsjson::js_to_string(surface)));
            }
        if let Some(dep) = get("deprecated")
            && js_truthy(dep) {
                lines.push(format!(
                    "    DEPRECATED since {} — use \"{}\" instead.",
                    js_display(dep.get("since")),
                    js_display(dep.get("use_instead"))
                ));
            }
        // Same shape as the DEPRECATED line, and deliberately louder: a
        // deprecated command still runs, an unavailable one does not.
        if let Some(gap) = get("unavailable")
            && js_truthy(gap) {
                lines.push(format!(
                    "    NOT BUILT INTO THIS BINARY — {}.",
                    js_display(gap.get("reason"))
                ));
                lines.push(format!("    instead: {}", js_display(gap.get("fix"))));
            }
        lines.push(String::new());
    }
    let joined = lines.join("\n");
    let body = joined.trim_end_matches(is_js_whitespace);
    let footer = if footer_lines.is_empty() {
        String::new()
    } else {
        format!("\n\n{}", footer_lines.join("\n"))
    };
    format!("{body}{footer}\n")
}
