use serde_json::Value;

pub(crate) const ACCEPTANCE_POLICY: &str = "bee-acceptance-policy/2";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    Off,
    Observe,
    Enforce,
}

pub(crate) fn mode_from_config(config: &Value) -> Result<Mode, String> {
    let refusal = |found: &str| format!("config acceptance.mode is {found}; it must be off, observe or enforce");
    match config.get("acceptance").and_then(|a| a.get("mode")) {
        None | Some(Value::Null) => Ok(Mode::Off),
        Some(Value::String(word)) => match word.as_str() {
            "off" => Ok(Mode::Off),
            "observe" => Ok(Mode::Observe),
            "enforce" => Ok(Mode::Enforce),
            other => Err(refusal(&format!("\"{other}\""))),
        },
        Some(other) => Err(refusal(&other.to_string())),
    }
}

#[derive(Debug)]
pub(crate) struct Refusal {
    pub kind: &'static str,
    pub message: String,
    pub problems: Vec<String>,
}

impl Refusal {
    pub fn new(kind: &'static str, message: impl Into<String>) -> Refusal {
        Refusal { kind, message: message.into(), problems: Vec::new() }
    }

    pub fn store(message: impl Into<String>) -> Refusal {
        Refusal::new("store_error", message)
    }
}
