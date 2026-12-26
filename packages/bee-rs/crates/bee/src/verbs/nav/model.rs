use serde::Serialize;
use serde_json::{json, Value};
use std::collections::BTreeSet;

pub(crate) const SCHEMA: &str = "bee-nav/1";
pub(crate) const BACKEND_NAME: &str = "swelsp";
pub(crate) const BACKEND_VERSION: &str = "7248816+daa98c4";
pub(crate) const SERVER_PIN: &str = "5.1.3";
pub(crate) const TYPESCRIPT_PIN: &str = "5.9.3";
pub(crate) const SERENA_PIN: &str = "1.1.2";
pub(crate) const WORKSPACE_PIN: &str = "0.1.0";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Op {
    Capabilities,
    Overview,
    Status,
    Stop,
}

impl Op {
    pub(crate) fn word(self) -> &'static str {
        match self {
            Op::Capabilities => "capabilities",
            Op::Overview => "overview",
            Op::Status => "status",
            Op::Stop => "stop",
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

#[allow(dead_code)]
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

#[allow(dead_code)]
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
            Reason::Query => "query",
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
            Reason::Start | Reason::Query | Reason::Busy => State::Timeout,
            Reason::OutsideRoot | Reason::NotListed | Reason::BackendFailed | Reason::PositionOutsideFile | Reason::BadCursor => State::Error,
            Reason::Declarations | Reason::Targets => State::Ambiguous,
            Reason::NoReference | Reason::NoLocation => State::Empty,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Gap {
    PageLimit,
    PositionMismatch,
    ConfigLimit,
}

impl Gap {
    pub(crate) fn word(self) -> &'static str {
        match self {
            Gap::PageLimit => "page_limit",
            Gap::PositionMismatch => "position_mismatch",
            Gap::ConfigLimit => "config_limit",
        }
    }
}

#[derive(Debug, Serialize)]
pub(crate) struct BackendId {
    pub(crate) name: &'static str,
    pub(crate) version: &'static str,
    pub(crate) server: String,
}

impl BackendId {
    pub(crate) fn pinned() -> BackendId {
        BackendId {
            name: BACKEND_NAME,
            version: BACKEND_VERSION,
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
}

impl Answer {
    pub(crate) fn complete(data: Value) -> Answer {
        Answer { data, gaps: BTreeSet::new(), cursor: None }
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
    pub(crate) elapsed_ms: u64,
}

fn quote(word: &str) -> String {
    format!("'{}'", word.replace('\'', r"'\''"))
}

impl Reply {
    pub(crate) fn state(&self) -> State {
        match &self.outcome {
            Outcome::Answered(_) => State::Ok,
            Outcome::Refused(reason) => reason.state(),
        }
    }

    pub(crate) fn reason(&self) -> Option<Reason> {
        match &self.outcome {
            Outcome::Answered(_) => None,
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

    fn fallback(&self) -> Option<Value> {
        if self.coverage() == "complete" {
            return None;
        }
        let why = match self.reason() {
            Some(reason) => reason.word().to_string(),
            None => self.gaps().join(", "),
        };
        let commands = match &self.file {
            Some(file) => vec![
                format!(
                    r"rg -n '^\s*(export\s+)?(default\s+)?(declare\s+)?(async\s+)?(abstract\s+)?(function|class|interface|type|enum|const|let)\b' -- {}",
                    quote(file)
                ),
                format!("sed -n '1,200p' -- {}", quote(file)),
            ],
            None => vec!["git ls-files -co --exclude-standard".to_string()],
        };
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

fn data_text(op: Op, data: &Value, out: &mut String) {
    let Some(map) = data.as_object() else { return };
    match op {
        Op::Overview => {
            for symbol in data["symbols"].as_array().into_iter().flatten() {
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
        Op::Capabilities | Op::Status | Op::Stop => {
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
