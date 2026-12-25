// cli_shape — write-guard check (d), the CLI-shape schema guard. Recognizes a
// bee-CLI-shaped token in a Bash command and validates it against the
// embedded command registry — a malformed bee CLI call is denied rather than
// executing unguarded.
//
// The command registry is NOT re-derived here: crate::registry::
// REGISTRY_PAYLOAD is the `{schema_version, commands}` JSON string compiled
// into the binary (shape and freshness pinned by
// tests/registry_contracts.rs). It is parsed once, insertion-ordered, the
// same way verbs/help.rs parses it for the help surface.
//
// RECOGNIZED SPELLINGS: both the legacy `node .bee/bin/bee.mjs <verb>` /
// `node .bee/bin/bee_<group>.mjs <verb>` shapes (DISPATCHER_RE /
// LEGACY_HELPER_RE) and the current BINARY spelling (`.bee/bin/bee <verb>`,
// or a bare `bee <verb>` on PATH) are recognized identically by
// `recognize_script`, so a malformed call is denied the same way regardless
// of which spelling it uses.
//
// The bare (path-less) `bee` token is only honoured in COMMAND position — the
// first token of a shell segment, or the first token after a run of
// `NAME=value` environment assignments (`BEE_AGENT_NAME=w1 bee cells cap …`,
// the spelling AGENTS.md prescribes). A `bee` appearing as a mid-command
// argument (`echo bee cells cap`) is left alone, which keeps recognition from
// inventing denials for prose. A PATH-SPELLED token (`.bee/bin/bee` or
// `.bee/bin/bee.mjs`) is recognized anywhere in the segment.
//
// Never fails: every arm is deterministic, so unlike most guard branches this
// one never needs the `Nd` delegate refusal.

use crate::hooks::write_guard::{js_trim, tokenize};
use serde_json::{Map, Value};
use std::sync::OnceLock;

// ─── embedded registry ─────────────────────────────────────────────────────

pub(crate) struct Entry {
    pub(crate) name: String,
    /// `${entry.invoke}` as a template string would render it — a missing key
    /// interpolates the literal "undefined" in JS, so that is what a missing
    /// `invoke` produces here too.
    pub(crate) invoke: String,
    /// `entry.parameters` verbatim (absent → Value::Null, which fails
    /// isValidParameterSchema exactly as `undefined` does).
    pub(crate) parameters: Value,
}

/// `String(v)` for the value kinds this module ever interpolates: a registry
/// `invoke` (always a string — pinned by tests/registry_contracts.rs) and an
/// `enum` member (always a string — same pin). The remaining arms exist so a
/// hand-edited registry degrades the way JS would rather than panicking; an
/// array/object would render as `1,2` / `[object Object]` in JS, and those are
/// spelled out here rather than left to serde.
fn js_string_of(v: Option<&Value>) -> String {
    match v {
        None => "undefined".to_string(),
        Some(Value::Null) => "null".to_string(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Bool(b)) => b.to_string(),
        Some(Value::Number(n)) => crate::jsjson::stringify(&Value::Number(n.clone())),
        Some(Value::Array(items)) => items
            .iter()
            .map(|i| match i {
                Value::Null => String::new(), // Array.join renders null/undefined as ""
                other => js_string_of(Some(other)),
            })
            .collect::<Vec<_>>()
            .join(","),
        Some(Value::Object(_)) => "[object Object]".to_string(),
    }
}

fn parse_registry() -> Vec<Entry> {
    let Ok(payload) = serde_json::from_str::<Value>(crate::registry::REGISTRY_PAYLOAD) else {
        return Vec::new();
    };
    let Some(commands) = payload.get("commands").and_then(Value::as_array) else {
        return Vec::new();
    };
    commands
        .iter()
        .filter_map(|e| {
            let obj = e.as_object()?;
            // `registry.map((e) => e.name)` / `registry.find(c => c.name === …)`
            // — an entry without a string name can never be matched by either.
            let name = match obj.get("name") {
                Some(Value::String(s)) => s.clone(),
                _ => return None,
            };
            Some(Entry {
                name,
                invoke: js_string_of(obj.get("invoke")),
                parameters: obj.get("parameters").cloned().unwrap_or(Value::Null),
            })
        })
        .collect()
}

pub(crate) fn registry() -> &'static [Entry] {
    static CELL: OnceLock<Vec<Entry>> = OnceLock::new();
    CELL.get_or_init(parse_registry)
}

// ─── JS Number(string) finiteness (validate-args typeMatches) ──────────────

/// `Number.isFinite(Number(s))` for a string `s`. The StringNumericLiteral
/// grammar in full: optional sign + `Infinity`, the 0x/0o/0b radix forms (no
/// sign permitted), or a decimal literal. Anything else is NaN → not finite.
/// The caller has already excluded the all-whitespace case, whose `Number("")
/// === 0` would be finite.
fn js_number_is_finite(s: &str) -> bool {
    let t = js_trim(s);
    if t.is_empty() {
        return true; // Number("") === 0
    }
    let (body, signed) = match t.strip_prefix(['+', '-']) {
        Some(rest) => (rest, true),
        None => (t, false),
    };
    if body == "Infinity" {
        return false;
    }
    if !signed && body.len() > 2 {
        let radix = match &body[..2] {
            "0x" | "0X" => Some(16u32),
            "0o" | "0O" => Some(8),
            "0b" | "0B" => Some(2),
            _ => None,
        };
        if let Some(radix) = radix {
            let digits = &body[2..];
            let mut acc = 0f64;
            for c in digits.chars() {
                let Some(d) = c.to_digit(radix) else { return false };
                acc = acc * f64::from(radix) + f64::from(d);
                if !acc.is_finite() {
                    return false; // overflowed to Infinity
                }
            }
            return true;
        }
    }
    // DecimalLiteral: digits [ '.' digits? ] | '.' digits , optional exponent.
    let b = body.as_bytes();
    let mut i = 0usize;
    let int_start = i;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    let int_len = i - int_start;
    let mut frac_len = 0usize;
    if i < b.len() && b[i] == b'.' {
        i += 1;
        let fs = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        frac_len = i - fs;
    }
    if int_len == 0 && frac_len == 0 {
        return false;
    }
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        i += 1;
        if matches!(b.get(i), Some(b'+') | Some(b'-')) {
            i += 1;
        }
        let es = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if i == es {
            return false;
        }
    }
    if i != b.len() {
        return false;
    }
    // Rust's f64 FromStr accepts this grammar exactly; overflow yields inf,
    // matching JS.
    t.parse::<f64>().map(f64::is_finite).unwrap_or(false)
}

// ─── parsed argv values ────────────────────────────────────────────────────

/// parseCliFlags only ever produces a string or the boolean `true` — argv
/// parsing never yields a real number or array. Modelling exactly that domain
/// keeps typeMatches total.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ArgVal {
    Str(String),
    True,
}

/// Insertion-ordered `{flag: value}` object. A repeated flag OVERWRITES in
/// place (JS keeps a property's original insertion position on re-assignment).
#[derive(Debug, Default, Clone)]
pub(crate) struct ParsedArgs(Vec<(String, ArgVal)>);

impl ParsedArgs {
    fn set(&mut self, key: String, value: ArgVal) {
        match self.0.iter_mut().find(|(k, _)| *k == key) {
            Some(slot) => slot.1 = value,
            None => self.0.push((key, value)),
        }
    }

    fn get(&self, key: &str) -> Option<&ArgVal> {
        self.0.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    /// `Object.entries(args)` order: array-index-like keys first in ascending
    /// numeric order, then every other key in insertion order.
    fn entries(&self) -> Vec<(&String, &ArgVal)> {
        let mut indexed: Vec<(u32, &(String, ArgVal))> = Vec::new();
        let mut rest: Vec<&(String, ArgVal)> = Vec::new();
        for pair in &self.0 {
            match array_index_key(&pair.0) {
                Some(n) => indexed.push((n, pair)),
                None => rest.push(pair),
            }
        }
        indexed.sort_by_key(|(n, _)| *n);
        indexed
            .into_iter()
            .map(|(_, p)| p)
            .chain(rest)
            .map(|(k, v)| (k, v))
            .collect()
    }
}

/// An "array index" property key: the canonical decimal spelling of a u32
/// below 2^32-1.
fn array_index_key(key: &str) -> Option<u32> {
    if key.is_empty() || !key.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if key.len() > 1 && key.starts_with('0') {
        return None;
    }
    let n: u32 = key.parse().ok()?;
    (n != u32::MAX).then_some(n)
}

// ─── parameter-schema validation ────────────────────────────────────────────

/// isValidParameterSchema — the structural D3 check.
pub(crate) fn is_valid_parameter_schema(schema: &Value) -> bool {
    let Value::Object(obj) = schema else { return false };
    if !matches!(obj.get("type"), Some(Value::String(t)) if t == "object") {
        return false;
    }
    let Some(Value::Object(props)) = obj.get("properties") else {
        return false;
    };
    let Some(Value::Array(required)) = obj.get("required") else {
        return false;
    };
    for field in required {
        match field {
            Value::String(name) if props.contains_key(name) => {}
            _ => return false,
        }
    }
    for prop_schema in props.values() {
        // `!propSchema || typeof propSchema.type !== 'string'` — every
        // non-object (and every object without a string `type`) fails, because
        // reading `.type` off it yields undefined.
        match prop_schema {
            Value::Object(m) if matches!(m.get("type"), Some(Value::String(_))) => {}
            _ => return false,
        }
    }
    true
}

/// isPresent — `value !== undefined && value !== null && value !== ''`.
fn is_present(value: Option<&ArgVal>) -> bool {
    match value {
        None => false,
        Some(ArgVal::Str(s)) => !s.is_empty(),
        Some(ArgVal::True) => true,
    }
}

/// typeMatches, over the argv value domain (string | true).
fn type_matches(json_type: &str, value: &ArgVal) -> bool {
    match json_type {
        "string" => matches!(value, ArgVal::Str(_)),
        "boolean" => match value {
            ArgVal::True => true,
            ArgVal::Str(s) => s == "true" || s == "false",
        },
        "number" | "integer" => match value {
            ArgVal::True => false, // typeof true is neither 'number' nor 'string'
            ArgVal::Str(s) => !js_trim(s).is_empty() && js_number_is_finite(s),
        },
        // Array.isArray(true) is false and typeof true !== 'string'.
        "array" => matches!(value, ArgVal::Str(_)),
        _ => true,
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Problem {
    /// `null` for the schema-invalid problem, otherwise the flag name.
    pub(crate) field: Option<String>,
    pub(crate) reason: String,
}

/// validate() — `None` is `{ok:true}`; `Some(problems)` is the batched
/// refusal, `problems[0]` being the `error` shape Node reports.
pub(crate) fn validate(entry: &Entry, args: &ParsedArgs) -> Option<Vec<Problem>> {
    if !is_valid_parameter_schema(&entry.parameters) {
        return Some(vec![Problem {
            field: None,
            reason: "command has no valid JSON-Schema parameters".to_string(),
        }]);
    }
    let schema = entry.parameters.as_object().expect("validated above");
    let props = schema
        .get("properties")
        .and_then(Value::as_object)
        .expect("validated above");
    let required: Vec<&str> = schema
        .get("required")
        .and_then(Value::as_array)
        .expect("validated above")
        .iter()
        .filter_map(Value::as_str)
        .collect();

    let mut problems: Vec<Problem> = Vec::new();

    for field in &required {
        let alternative = format!("{field}-file");
        let satisfied = is_present(args.get(field))
            || (props.contains_key(&alternative) && is_present(args.get(&alternative)));
        if !satisfied {
            problems.push(Problem {
                field: Some((*field).to_string()),
                reason: "required, missing".to_string(),
            });
        }
    }

    for (field, value) in args.entries() {
        // `schema.properties[field]` reaching a prototype method (toString,
        // constructor, __proto__) yields something whose `.type` is undefined,
        // so typeMatches falls to its `default: true` arm and the enum arm
        // cannot fire either (the name is never in `required`) — indistinguish-
        // able from the `continue` below. Own properties only is exact.
        let Some(prop_schema) = props.get(field.as_str()) else {
            continue;
        };
        let prop_type = prop_schema.get("type").and_then(Value::as_str).unwrap_or("");
        if !type_matches(prop_type, value) {
            problems.push(Problem {
                field: Some(field.clone()),
                reason: format!("invalid type, expected {prop_type}"),
            });
            continue;
        }
        // DB3 guard: enum is enforced on REQUIRED fields only.
        if required.contains(&field.as_str())
            && let Some(Value::Array(choices)) = prop_schema.get("enum") {
                let hit = choices.iter().any(|c| match (c, value) {
                    (Value::String(c), ArgVal::Str(v)) => c == v,
                    (Value::Bool(true), ArgVal::True) => true,
                    _ => false,
                });
                if !hit {
                    let joined = choices
                        .iter()
                        .map(|c| js_string_of(Some(c)))
                        .collect::<Vec<_>>()
                        .join(", ");
                    problems.push(Problem {
                        field: Some(field.clone()),
                        reason: format!("invalid value, expected one of {joined}"),
                    });
                }
            }
    }

    (!problems.is_empty()).then_some(problems)
}

// ─── check_cli_shape ────────────────────────────────────────────────────────

const CLI_SEGMENT_SEPARATORS: [&str; 5] = ["&&", "||", ";", "|", "&"];

/// splitCliSegments.
fn split_cli_segments(tokens: Vec<String>) -> Vec<Vec<String>> {
    let mut segments = Vec::new();
    let mut current: Vec<String> = Vec::new();
    for token in tokens {
        if CLI_SEGMENT_SEPARATORS.contains(&token.as_str()) {
            if !current.is_empty() {
                segments.push(std::mem::take(&mut current));
            }
        } else {
            current.push(token);
        }
    }
    if !current.is_empty() {
        segments.push(current);
    }
    segments
}

/// Which CLI spelling a token's basename is, if any.
enum Script {
    /// LEGACY_HELPER_RE — carries `match[1]` in its ORIGINAL case (the regex is
    /// case-insensitive, so `bee_Cells.mjs` yields the group "Cells", which
    /// then fails to match any registry name and correctly fails open).
    Legacy(String),
    /// DISPATCHER_RE, or (R6a widening) the `bee` / `bee.exe` binary.
    Dispatcher,
}

/// `token.replace(/\\/g, '/').split('/').pop()`.
fn basename(token: &str) -> &str {
    let cut = token.rfind(['/', '\\']).map_or(0, |i| i + 1);
    &token[cut..]
}

fn eq_ignore_ascii_case(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.eq_ignore_ascii_case(b)
}

/// `/^bee_([a-z]+)\.mjs$/i` — the `i` flag widens `[a-z]` to both cases.
fn legacy_group(base: &str) -> Option<String> {
    let mid = base.strip_prefix("bee_").or_else(|| {
        base.get(..4)
            .filter(|p| eq_ignore_ascii_case(p, "bee_"))
            .and_then(|_| base.get(4..))
    })?;
    let mid = match mid.len().checked_sub(4).and_then(|n| mid.get(..n)) {
        Some(m) if eq_ignore_ascii_case(&mid[mid.len() - 4..], ".mjs") => m,
        _ => return None,
    };
    if mid.is_empty() || !mid.chars().all(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    Some(mid.to_string())
}

/// `NAME=value` — the only tokens allowed to precede a bare `bee` in command
/// position (POSIX per-command environment assignments).
fn is_env_assignment(token: &str) -> bool {
    let Some(eq) = token.find('=') else { return false };
    let name = &token[..eq];
    let mut chars = name.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn recognize_script(segment: &[String], index: usize) -> Option<Script> {
    let token = &segment[index];
    let base = basename(token);
    if let Some(group) = legacy_group(base) {
        return Some(Script::Legacy(group));
    }
    if eq_ignore_ascii_case(base, "bee.mjs") {
        return Some(Script::Dispatcher);
    }
    // The binary spelling, recognized identically to the dispatcher shape.
    if eq_ignore_ascii_case(base, "bee") || eq_ignore_ascii_case(base, "bee.exe") {
        let path_spelled = token.contains('/') || token.contains('\\');
        let command_position =
            segment[..index].iter().all(|t| is_env_assignment(t));
        if path_spelled || command_position {
            return Some(Script::Dispatcher);
        }
    }
    None
}

struct Resolved {
    command_name: String,
    consumed: usize,
}

/// resolveCliCommandName — longest-prefix match over the registry's own names.
fn resolve_cli_command_name(
    script: &Script,
    positional: &[String],
    registry: &[Entry],
) -> Option<Resolved> {
    let is_dispatcher = matches!(script, Script::Dispatcher);
    let group: String = match script {
        Script::Legacy(g) => g.clone(),
        Script::Dispatcher => match positional.first() {
            // `!group` — an absent OR empty first token both fail the check.
            Some(g) if !g.is_empty() => g.clone(),
            _ => return None,
        },
    };
    if let Script::Legacy(_) = script {
        if group == "status" {
            return Some(Resolved { command_name: "status".into(), consumed: 0 });
        }
    } else {
        if group.starts_with('-') {
            return None;
        }
        if group == "status" {
            return Some(Resolved { command_name: "status".into(), consumed: 1 });
        }
    }

    let scan_from: &[String] = if is_dispatcher { &positional[1..] } else { positional };
    let mut verb_tokens: Vec<&String> = Vec::new();
    for token in scan_from {
        if token.starts_with('-') {
            break;
        }
        verb_tokens.push(token);
    }
    if verb_tokens.is_empty() {
        return None; // no verb token at all: ambiguous, fail open
    }

    let mut name_segments: Vec<&str> = vec![group.as_str()];
    name_segments.extend(verb_tokens.iter().map(|t| t.as_str()));
    for n in (2..=name_segments.len()).rev() {
        let candidate = name_segments[..n].join(".");
        if registry.iter().any(|e| e.name == candidate) {
            return Some(Resolved {
                command_name: candidate,
                consumed: if is_dispatcher { n } else { n - 1 },
            });
        }
    }
    None
}

/// parseCliFlags — the resolved entry's own schema decides whether a `--flag`
/// is boolean (consumes nothing) or value-taking (consumes the next token
/// UNCONDITIONALLY, even when that token itself starts with `--`).
fn parse_cli_flags(flag_tokens: &[String], properties: Option<&Map<String, Value>>) -> ParsedArgs {
    let mut parsed = ParsedArgs::default();
    let mut i = 0usize;
    while i < flag_tokens.len() {
        let token = &flag_tokens[i];
        if !token.starts_with("--") {
            i += 1;
            continue;
        }
        if let Some(eq) = token.find('=') {
            parsed.set(token[2..eq].to_string(), ArgVal::Str(token[eq + 1..].to_string()));
            i += 1;
            continue;
        }
        let name = token[2..].to_string();
        let is_boolean = properties
            .and_then(|p| p.get(&name))
            .and_then(|s| s.get("type"))
            .and_then(Value::as_str)
            == Some("boolean");
        if is_boolean {
            parsed.set(name, ArgVal::True);
        } else if let Some(next) = flag_tokens.get(i + 1) {
            parsed.set(name, ArgVal::Str(next.clone()));
            i += 1;
        } else {
            parsed.set(name, ArgVal::True);
        }
        i += 1;
    }
    parsed
}

pub(crate) fn command_runs_bee_verb(command: &str) -> bool {
    if command.is_empty() {
        return false;
    }
    let registry = registry();
    if registry.is_empty() {
        return false;
    }
    for segment in split_cli_segments(tokenize(command)) {
        for i in 0..segment.len() {
            let Some(script) = recognize_script(&segment, i) else {
                continue;
            };
            let positional = &segment[i + 1..];
            if resolve_cli_command_name(&script, positional, registry).is_some() {
                return true;
            }
            break;
        }
    }
    false
}

/// checkCliShape — scan every shell segment for a recognizable bee-CLI
/// invocation and validate it. `Some(reason)` on the first structural mismatch.
pub(crate) fn check_cli_shape(command: &str) -> Option<String> {
    if command.is_empty() {
        return None;
    }
    let registry = registry();
    if registry.is_empty() {
        return None; // `!Array.isArray(registry)` — nothing to resolve against
    }
    for segment in split_cli_segments(tokenize(command)) {
        for i in 0..segment.len() {
            let Some(script) = recognize_script(&segment, i) else {
                continue;
            };
            let positional = &segment[i + 1..];
            // `break` on every non-match below: one bee-CLI call per segment.
            let Some(resolved) = resolve_cli_command_name(&script, positional, registry) else {
                break;
            };
            let Some(entry) = registry.iter().find(|e| e.name == resolved.command_name) else {
                break;
            };
            let flag_tokens = &positional[resolved.consumed.min(positional.len())..];
            let parsed = parse_cli_flags(
                flag_tokens,
                entry.parameters.get("properties").and_then(Value::as_object),
            );
            // `--help` is never a schema parameter — no registry entry declares a
            // `help` property — so a parsed `help` key can only be the caller
            // asking for the help surface. Required-parameter validation must not
            // stand in front of it: the denial's own Correction line names
            // `bee <cmd> --help --json`, which the guard would deny in turn.
            // The test is the PARSED key, not a raw token scan, so a `--help`
            // swallowed as another flag's value never disarms the guard.
            if parsed.get("help").is_some() {
                break;
            }
            if let Some(problems) = validate(entry, &parsed) {
                return Some(render_denial(command, entry, &problems));
            }
            break;
        }
    }
    None
}

/// The exact refusal bytes (ce-1: every problem rendered, the pinned
/// substrings unmoved — "bee CLI-shape guard", the entry name, and
/// "field: <first>" still naming the FIRST problem at the end).
fn render_denial(command: &str, entry: &Entry, problems: &[Problem]) -> String {
    let detail = problems
        .iter()
        .map(|p| match &p.field {
            Some(f) if !f.is_empty() => format!("{} (--{f})", p.reason),
            _ => p.reason.clone(),
        })
        .collect::<Vec<_>>()
        .join("; ");
    let first_field = problems
        .first()
        .and_then(|p| p.field.as_deref())
        .filter(|f| !f.is_empty());
    let field_clause = match first_field {
        Some(f) => format!(" (field: {f})"),
        None => String::new(),
    };
    let card = crate::verbs::help::brief_card_text(&entry.name);
    let card = if card.is_empty() { card } else { format!("\nflags:\n{card}") };
    format!(
        "bee CLI-shape guard: \"{}\" does not match {}'s schema — {detail}{field_clause}. \
Correction: run `{}` with the required parameters (see `{} --help --brief`).{card}",
        js_trim(command),
        entry.name,
        entry.invoke,
        entry.invoke
    )
}

// ─── tests ─────────────────────────────────────────────────────────────────

// ─── the widening's safety fence ───────────────────────────────────────────
// Recognizing the binary spelling turns previously-unguarded calls into
// potential denials, so the corpus that matters is the instruction layer every
// agent copies from: if a SHIPPED command spelling would be refused, the
// widening is wrong, not the doc. This sweep is what makes that a test failure
// instead of a field incident.
