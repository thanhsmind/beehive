use crate::jsjson;
use serde_json::{json, Map, Value};
use std::fmt;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeError(pub String);

impl fmt::Display for MergeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for MergeError {}

fn hook_command(neutral_answer: &str) -> String {
    let arm = super::hooks_wiring::main_checkout_arm("agy-belt", "..", "");
    format!(
        "for b in ../.bee/bin/bee ../.bee/bin/bee.exe; do [ -x \"$b\" ] && exec \"$b\" hook agy-belt; done; {arm}; printf '%s\\n' '{neutral_answer}'"
    )
}

fn handler(neutral_answer: &str) -> Value {
    json!({
        "type": "command",
        "command": hook_command(neutral_answer),
        "timeout": 30
    })
}

pub fn render_bee_key() -> Value {
    json!({
        "SessionStart": [handler("{}")],
        "PreInvocation": [handler("{}")],
        "PreToolUse": [{
            "matcher": "",
            "hooks": [handler("{\"decision\":\"ask\"}")]
        }],
        "PostToolUse": [{
            "matcher": "",
            "hooks": [handler("{}")]
        }],
        "Stop": [handler("{}")]
    })
}

pub fn merge_into(existing: Option<&str>) -> Result<String, MergeError> {
    let bee = render_bee_key();
    let mut obj = match existing {
        None => Map::new(),
        Some(raw) => {
            let parsed: Value = serde_json::from_str(raw)
                .map_err(|e| MergeError(format!(".agents/hooks.json is not valid JSON: {e}")))?;
            match parsed {
                Value::Object(map) => map,
                _ => return Err(MergeError(".agents/hooks.json must be a JSON object".to_string())),
            }
        }
    };
    obj.insert("bee".to_string(), bee);
    Ok(format!("{}\n", jsjson::stringify_pretty(&Value::Object(obj))))
}

pub fn needs_apply(hooks_path: &Path) -> bool {
    match std::fs::read_to_string(hooks_path) {
        Err(_) => true,
        Ok(raw) => match serde_json::from_str::<Value>(&raw) {
            Ok(Value::Object(obj)) => obj.get("bee") != Some(&render_bee_key()),
            _ => true,
        },
    }
}

pub fn merge_file(hooks_path: &Path) -> Result<Option<String>, MergeError> {
    match std::fs::read_to_string(hooks_path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => merge_into(None).map(Some),
        Err(e) => Err(MergeError(format!(".agents/hooks.json cannot be read: {e}"))),
        Ok(raw) => {
            let parsed: Value = serde_json::from_str(&raw)
                .map_err(|e| MergeError(format!(".agents/hooks.json is not valid JSON: {e}")))?;
            let Value::Object(ref obj) = parsed else {
                return Err(MergeError(".agents/hooks.json must be a JSON object".to_string()));
            };
            if obj.get("bee") == Some(&render_bee_key()) {
                return Ok(None);
            }
            merge_into(Some(&raw)).map(Some)
        }
    }
}
