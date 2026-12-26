use serde::Serialize;
use serde_json::{json, Value};
use std::collections::BTreeSet;

pub(crate) const SCHEMA: &str = "bee-nav/1";
pub(crate) const BACKEND_NAME: &str = "swelsp";
pub(crate) const WORKSPACE_COMMIT: &str = "7248816ac053cc0fb774b542f06b0954fd16cae0";
pub(crate) const SERENA_COMMIT: &str = "daa98c404a96a9b2afc0a307defb3e872cc797b4";
pub(crate) const UNPROVEN: &str = "commit not proven by the install";
pub(crate) const SERVER_PIN: &str = "5.1.3";
pub(crate) const TYPESCRIPT_PIN: &str = "5.9.3";
pub(crate) const SERENA_PIN: &str = "1.1.2";
pub(crate) const WORKSPACE_PIN: &str = "0.1.0";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Op {
    Capabilities,
    Overview,
    Definition,
    References,
    Annotate,
    Status,
    Stop,
    Report,
}

impl Op {
    pub(crate) fn word(self) -> &'static str {
        match self {
            Op::Capabilities => "capabilities",
            Op::Overview => "overview",
            Op::Definition => "definition",
            Op::References => "references",
            Op::Annotate => "annotate",
            Op::Report => "report",
            Op::Status => "status",
            Op::Stop => "stop",
        }
    }

    pub(crate) fn queries(self) -> bool {
        match self {
            Op::Overview | Op::Definition | Op::References | Op::Annotate => true,
            Op::Capabilities | Op::Status | Op::Stop | Op::Report => false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) enum Mode {
    #[default]
    Off,
    Auto,
    Shadow,
}

impl Mode {
    pub(crate) fn word(self) -> &'static str {
        match self {
            Mode::Off => "off",
            Mode::Auto => "auto",
            Mode::Shadow => "shadow",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum State {
    Ok,
    Empty,
    Ambiguous,
    Stale,
    Unsupported,
    Timeout,
    Error,
}

impl State {
    pub(crate) fn word(self) -> &'static str {
        match self {
            State::Ok => "ok",
            State::Empty => "empty",
            State::Ambiguous => "ambiguous",
            State::Stale => "stale",
            State::Unsupported => "unsupported",
            State::Timeout => "timeout",
            State::Error => "error",
        }
    }

    pub(crate) fn exit(self) -> u8 {
        match self {
            State::Ok | State::Empty => 0,
            State::Error => 1,
            State::Ambiguous => 3,
            State::Stale => 4,
            State::Unsupported => 5,
            State::Timeout => 6,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reason {
    ModeOff,
    Shadow,
    Platform,
    NoGit,
    Language,
    FileTooLarge,
    Encoding,
    BackendNotConfigured,
    BackendUntrusted,
    BackendMissing,
    BackendVersion,
    BackendIncompatible,
    BackendPaused,
    RuntimeUnusable,
    ContentChanged,
    CursorExpired,
    Start,
    Query,
    GitHung,
    Busy,
    OutsideRoot,
    NotListed,
    BackendFailed,
    PositionOutsideFile,
    BadCursor,
    Declarations,
    Targets,
    NoReference,
    NoLocation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) enum Verdict {
    #[default]
    Found,
    NoReference,
    NoLocation,
    Declarations,
    Targets,
}

impl Verdict {
    pub(crate) fn reason(self) -> Option<Reason> {
        match self {
            Verdict::Found => None,
            Verdict::NoReference => Some(Reason::NoReference),
            Verdict::NoLocation => Some(Reason::NoLocation),
            Verdict::Declarations => Some(Reason::Declarations),
            Verdict::Targets => Some(Reason::Targets),
        }
    }
}

impl Reason {
    pub(crate) fn word(self) -> &'static str {
        match self {
            Reason::ModeOff => "mode_off",
            Reason::Shadow => "shadow",
            Reason::Platform => "platform",
            Reason::NoGit => "no_git",
            Reason::Language => "language",
            Reason::FileTooLarge => "file_too_large",
            Reason::Encoding => "encoding",
            Reason::BackendNotConfigured => "backend_not_configured",
            Reason::BackendUntrusted => "backend_untrusted",
            Reason::BackendMissing => "backend_missing",
            Reason::BackendVersion => "backend_version",
            Reason::BackendIncompatible => "backend_incompatible",
            Reason::BackendPaused => "backend_paused",
            Reason::RuntimeUnusable => "runtime_unusable",
            Reason::ContentChanged => "content_changed",
            Reason::CursorExpired => "cursor_expired",
            Reason::Start => "start",
            Reason::Query | Reason::GitHung => "query",
            Reason::Busy => "busy",
            Reason::OutsideRoot => "outside_root",
            Reason::NotListed => "not_listed",
            Reason::BackendFailed => "backend_failed",
            Reason::PositionOutsideFile => "position_outside_file",
            Reason::BadCursor => "bad_cursor",
            Reason::Declarations => "declarations",
            Reason::Targets => "targets",
            Reason::NoReference => "no_reference",
            Reason::NoLocation => "no_location",
        }
    }

    pub(crate) fn state(self) -> State {
        match self {
            Reason::ModeOff
            | Reason::Shadow
            | Reason::Platform
            | Reason::NoGit
            | Reason::Language
            | Reason::FileTooLarge
            | Reason::Encoding
            | Reason::BackendNotConfigured
            | Reason::BackendUntrusted
            | Reason::BackendMissing
            | Reason::BackendVersion
            | Reason::BackendIncompatible
            | Reason::BackendPaused
            | Reason::RuntimeUnusable => State::Unsupported,
            Reason::ContentChanged | Reason::CursorExpired => State::Stale,
            Reason::Start | Reason::Query | Reason::GitHung | Reason::Busy => State::Timeout,
            Reason::OutsideRoot | Reason::NotListed | Reason::BackendFailed | Reason::PositionOutsideFile | Reason::BadCursor => State::Error,
            Reason::Declarations | Reason::Targets => State::Ambiguous,
            Reason::NoReference | Reason::NoLocation => State::Empty,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Gap {
    TextOnlyMatches,
    OpenLimit,
    OutsideRoot,
    IgnoredFile,
    NoProjectConfig,
    DynamicName,
    DefaultExport,
    PageLimit,
    PositionMismatch,
    ConfigLimit,
    NoDeclaration,
}

impl Gap {
    pub(crate) fn word(self) -> &'static str {
        match self {
            Gap::TextOnlyMatches => "text_only_matches",
            Gap::OpenLimit => "open_limit",
            Gap::OutsideRoot => "outside_root",
            Gap::IgnoredFile => "ignored_file",
            Gap::NoProjectConfig => "no_project_config",
            Gap::DynamicName => "dynamic_name",
            Gap::DefaultExport => "default_export",
            Gap::PageLimit => "page_limit",
            Gap::PositionMismatch => "position_mismatch",
            Gap::ConfigLimit => "config_limit",
            Gap::NoDeclaration => "no_declaration",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Commits {
    pub(crate) workspace: Option<String>,
    pub(crate) serena: Option<String>,
}

impl Commits {
    pub(crate) fn of(value: &Value) -> Commits {
        let read = |name: &str| value.get(name).and_then(Value::as_str).map(str::to_string);
        Commits { workspace: read("swelsp-workspace"), serena: read("serena-agent") }
    }

    pub(crate) fn refused(&self) -> bool {
        let other = |seen: &Option<String>, pin: &str| seen.as_deref().is_some_and(|c| c != pin);
        other(&self.workspace, WORKSPACE_COMMIT) || other(&self.serena, SERENA_COMMIT)
    }

    pub(crate) fn proven(&self) -> bool {
        self.workspace.is_some() && self.serena.is_some()
    }

    fn version(&self) -> String {
        if self.proven() {
            return format!("{}+{}", &WORKSPACE_COMMIT[..7], &SERENA_COMMIT[..7]);
        }
        let part = |seen: &Option<String>, pin: &str, package: &str| match seen {
            Some(_) => pin[..7].to_string(),
            None => package.to_string(),
        };
        format!(
            "{}+{}",
            part(&self.workspace, WORKSPACE_COMMIT, WORKSPACE_PIN),
            part(&self.serena, SERENA_COMMIT, SERENA_PIN)
        )
    }
}

#[derive(Debug, Serialize)]
pub(crate) struct BackendId {
    pub(crate) name: &'static str,
    pub(crate) version: String,
    pub(crate) server: String,
}

impl BackendId {
    pub(crate) fn of(commits: &Commits) -> BackendId {
        BackendId {
            name: BACKEND_NAME,
            version: commits.version(),
            server: format!("typescript-language-server {SERVER_PIN}, typescript {TYPESCRIPT_PIN}"),
        }
    }
}

#[derive(Debug, Serialize)]
pub(crate) struct Document {
    pub(crate) file: String,
    pub(crate) version: String,
}

#[derive(Debug)]
pub(crate) struct Answer {
    pub(crate) data: Value,
    pub(crate) gaps: BTreeSet<Gap>,
    pub(crate) cursor: Option<String>,
    pub(crate) verdict: Verdict,
    pub(crate) module: Option<String>,
}

impl Answer {
    pub(crate) fn complete(data: Value) -> Answer {
        Answer { data, gaps: BTreeSet::new(), cursor: None, verdict: Verdict::Found, module: None }
    }
}

#[derive(Debug)]
pub(crate) enum Outcome {
    Answered(Answer),
    Refused(Reason),
}

#[derive(Debug)]
pub(crate) struct Reply {
    pub(crate) op: Op,
    pub(crate) mode: Mode,
    pub(crate) outcome: Outcome,
    pub(crate) document: Option<Document>,
    pub(crate) backend: Option<BackendId>,
    pub(crate) notes: Vec<String>,
    pub(crate) file: Option<String>,
    pub(crate) symbol: Option<String>,
    pub(crate) way_up: String,
    pub(crate) search_tracked: bool,
    pub(crate) elapsed_ms: u64,
}

fn quote(word: &str) -> String {
    format!("'{}'", word.replace('\'', r"'\''"))
}

impl Reply {
    pub(crate) fn state(&self) -> State {
        match &self.outcome {
            Outcome::Answered(answer) => answer.verdict.reason().map_or(State::Ok, Reason::state),
            Outcome::Refused(reason) => reason.state(),
        }
    }

    pub(crate) fn reason(&self) -> Option<Reason> {
        match &self.outcome {
            Outcome::Answered(answer) => answer.verdict.reason(),
            Outcome::Refused(reason) => Some(*reason),
        }
    }

    pub(crate) fn gaps(&self) -> Vec<&'static str> {
        match &self.outcome {
            Outcome::Answered(answer) => answer.gaps.iter().map(|g| g.word()).collect(),
            Outcome::Refused(_) => Vec::new(),
        }
    }

    pub(crate) fn coverage(&self) -> &'static str {
        match &self.outcome {
            Outcome::Answered(answer) if answer.gaps.is_empty() => "complete",
            _ => "partial",
        }
    }

    pub(crate) fn truncated(&self) -> bool {
        matches!(&self.outcome, Outcome::Answered(answer) if answer.cursor.is_some())
    }

    pub(crate) fn sought(&self) -> Option<&str> {
        let symbol = self.symbol.as_deref()?;
        symbol.split(['.', '/', ':']).rfind(|part| !part.is_empty())
    }

    pub(crate) fn needs_fallback(&self) -> bool {
        self.coverage() != "complete" || self.state() != State::Ok
    }

    fn fallback(&self) -> Option<Value> {
        if !self.needs_fallback() {
            return None;
        }
        let why = match self.reason() {
            Some(reason) => reason.word().to_string(),
            None => self.gaps().join(", "),
        };
        let mut commands = Vec::new();
        let top = match self.way_up.trim_end_matches('/') {
            "" => ".",
            up => up,
        };
        let module = match &self.outcome {
            Outcome::Answered(answer) => answer.module.as_deref(),
            Outcome::Refused(_) => None,
        };
        if let Some(name) = self.sought() {
            commands.push(format!("rg -n -w -F --hidden --no-ignore-dot -g '!.git' -- {} {top}", quote(name)));
            if let Some(module) = module.filter(|module| *module != name) {
                commands.push(format!("rg -n -w -F --hidden --no-ignore-dot -g '!.git' -- {} {top}", quote(module)));
            }
            if self.search_tracked {
                commands.push(format!("git grep -n -w -F -e {} -- {top}", quote(name)));
            }
        }
        match &self.file {
            Some(file) => {
                let file = format!("{}{file}", self.way_up);
                if self.symbol.is_none() {
                    commands.push(format!(
                        r"rg -n '^\s*(export\s+)?(default\s+)?(declare\s+)?(async\s+)?(abstract\s+)?(function|class|interface|type|enum|const|let)\b' -- {}",
                        quote(&file)
                    ));
                }
                commands.push(format!("sed -n '1,200p' -- {}", quote(&file)));
            }
            None => commands.push(format!("git ls-files -co --exclude-standard -- {top}")),
        }
        Some(json!({"why": why, "commands": commands}))
    }

    pub(crate) fn json(&self) -> Value {
        let (data, cursor) = match &self.outcome {
            Outcome::Answered(answer) => (answer.data.clone(), answer.cursor.clone()),
            Outcome::Refused(_) => (Value::Null, None),
        };
        json!({
            "schema": SCHEMA,
            "op": self.op.word(),
            "status": self.state().word(),
            "reason": self.reason().map(Reason::word),
            "backend": self.backend,
            "mode": self.mode.word(),
            "document": self.document,
            "coverage": {"state": self.coverage(), "reasons": self.gaps()},
            "elapsed_ms": self.elapsed_ms,
            "truncated": self.truncated(),
            "cursor": cursor,
            "data": data,
            "fallback": self.fallback(),
            "notes": self.notes,
        })
    }

    pub(crate) fn text(&self) -> String {
        let value = self.json();
        let mut out = format!("nav {} {}", self.op.word(), self.state().word());
        if let Some(reason) = self.reason() {
            out.push_str(&format!(" {}", reason.word()));
        }
        out.push_str(&format!(" mode={} coverage={}", self.mode.word(), self.coverage()));
        let gaps = self.gaps();
        if !gaps.is_empty() {
            out.push_str(&format!(" ({})", gaps.join(",")));
        }
        if let Some(document) = &self.document {
            out.push_str(&format!("\n{} @{}", document.file, document.version));
        }
        data_text(self.op, &value["data"], &mut out);
        if let Some(cursor) = value["cursor"].as_str() {
            out.push_str(&format!("\nmore: --cursor {cursor}"));
        }
        for note in &self.notes {
            out.push_str(&format!("\nnote: {note}"));
        }
        if let Some(commands) = value["fallback"]["commands"].as_array() {
            out.push_str("\nfallback:");
            for command in commands.iter().filter_map(Value::as_str) {
                out.push_str(&format!("\n  {command}"));
            }
        }
        out
    }
}

fn scalar(value: &Value) -> String {
    value.as_str().map(str::to_string).unwrap_or_else(|| value.to_string())
}

fn each(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

fn declaration_line(value: &Value) -> String {
    format!(
        "{}:{}:{} {} {} {}-{}",
        scalar(&value["file"]),
        value["line"],
        value["column"],
        scalar(&value["kind"]),
        scalar(&value["path"]),
        value["start_line"],
        value["end_line"]
    )
}

fn candidates_text(data: &Value, out: &mut String) {
    for candidate in each(&data["candidates"]) {
        out.push_str(&format!(
            "\ncandidate {}:{}:{} {} {}: {}",
            scalar(&candidate["file"]),
            candidate["line"],
            candidate["column"],
            scalar(&candidate["kind"]),
            scalar(&candidate["path"]),
            scalar(&candidate["text"])
        ));
    }
}

fn lines_of(value: &Value) -> String {
    each(value).map(scalar).collect::<Vec<_>>().join(",")
}

fn data_text(op: Op, data: &Value, out: &mut String) {
    let Some(map) = data.as_object() else { return };
    match op {
        Op::Overview => {
            for symbol in each(&data["symbols"]) {
                let indent = "  ".repeat(symbol["depth"].as_u64().unwrap_or(0) as usize);
                out.push_str(&format!(
                    "\n{indent}{} {} {}-{}",
                    scalar(&symbol["kind"]),
                    scalar(&symbol["path"]),
                    symbol["start_line"],
                    symbol["end_line"]
                ));
            }
            if data["unnamed"].as_u64().unwrap_or(0) > 0 {
                out.push_str(&format!("\nunnamed: {}", data["unnamed"]));
            }
        }
        Op::Definition => {
            candidates_text(data, out);
            if !data["declaration"].is_null() {
                out.push_str(&format!("\n{} via {}", declaration_line(&data["declaration"]), scalar(&data["via"])));
            }
            if let Some(text) = data["body"]["text"].as_str() {
                let body = &data["body"];
                out.push_str(&format!(
                    "\nlines {}-{} of {}, {} left\n{text}",
                    body["lines"][0], body["lines"][1], body["of_lines"], body["remaining_lines"]
                ));
            }
            if data["external"].as_u64().unwrap_or(0) > 0 {
                out.push_str(&format!("\nexternal: {}", data["external"]));
            }
        }
        Op::References => {
            candidates_text(data, out);
            if !data["declaration"].is_null() {
                out.push_str(&format!("\ndeclaration {}", declaration_line(&data["declaration"])));
            }
            out.push_str(&format!("\ntotal: {}", data["total"]));
            for group in each(&data["groups"]) {
                match group["symbol"].as_str() {
                    Some(symbol) => out.push_str(&format!(
                        "\n{} {symbol} {}-{}",
                        scalar(&group["file"]),
                        group["start_line"],
                        group["end_line"]
                    )),
                    None => out.push_str(&format!("\n{}", scalar(&group["file"]))),
                }
                for used in each(&group["uses"]) {
                    out.push_str(&format!(
                        "\n  {}:{} {} {}",
                        used["line"],
                        used["column"],
                        scalar(&used["kind"]),
                        scalar(&used["text"])
                    ));
                }
            }
            for entry in each(&data["unconfirmed"]) {
                out.push_str(&format!(
                    "\nunconfirmed {} count={} lines={}",
                    scalar(&entry["file"]),
                    entry["count"],
                    lines_of(&entry["lines"])
                ));
            }
            for key in ["outside", "ignored"] {
                if data[key].as_u64().unwrap_or(0) > 0 {
                    out.push_str(&format!("\n{key}: {}", data[key]));
                }
            }
            if let Some(saved) = data["saved"].as_str() {
                out.push_str(&format!("\nsaved: {saved}"));
            }
        }
        Op::Annotate => {
            for note in each(&data["annotations"]) {
                out.push_str(&format!("\n{}:{}", scalar(&note["file"]), note["line"]));
                if !note["symbol"].is_null() {
                    out.push_str(&format!(
                        " {} {} {}-{}",
                        scalar(&note["kind"]),
                        scalar(&note["symbol"]),
                        note["start_line"],
                        note["end_line"]
                    ));
                }
            }
            out.push_str(&format!("\nskipped: {}", data["skipped"]));
        }
        Op::Capabilities | Op::Status | Op::Stop | Op::Report => {
            for (key, value) in map {
                match value.as_array() {
                    Some(items) => {
                        for item in items {
                            let fields: Vec<String> = match item.as_object() {
                                Some(o) => o.iter().filter(|(_, v)| !v.is_null()).map(|(k, v)| format!("{k}={}", scalar(v))).collect(),
                                None => vec![scalar(item)],
                            };
                            out.push_str(&format!("\n{key}: {}", fields.join(" ")));
                        }
                    }
                    None => out.push_str(&format!("\n{key}: {}", scalar(value))),
                }
            }
        }
    }
}
