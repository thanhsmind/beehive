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

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Limits {
    pub max_entries: Option<u64>,
    pub max_bytes: Option<u64>,
    pub max_runs: Option<u64>,
    pub evidence_max_bytes: Option<u64>,
}

pub(crate) fn limits_from_config(config: &Value) -> Result<Limits, String> {
    let mut limits = Limits::default();
    let set = match config.get("acceptance").and_then(|a| a.get("limits")) {
        None | Some(Value::Null) => return Ok(limits),
        Some(Value::Object(set)) => set,
        Some(other) => return Err(format!("config acceptance.limits is {other}; it must be an object")),
    };
    for (key, value) in set {
        let slot = match key.as_str() {
            "max_entries" => &mut limits.max_entries,
            "max_bytes" => &mut limits.max_bytes,
            "max_runs" => &mut limits.max_runs,
            "evidence_max_bytes" => &mut limits.evidence_max_bytes,
            _ => return Err(format!("config acceptance.limits.{key} is not a limit; use max_entries, max_bytes, max_runs or evidence_max_bytes")),
        };
        *slot = Some(value.as_u64().filter(|n| *n > 0).ok_or_else(|| format!("config acceptance.limits.{key} is {value}; it must be a positive whole number"))?);
    }
    Ok(limits)
}

pub(crate) const OWNER_LOCK: &str = "Only the owner can confirm this lock: show them the exact difference. After their own answer, --reason carries the words of the owner and --approved-by the name of the owner; write neither for them, and the name is recorded as a claim and is no approval. You may take the change back, or end with unverified and the list of what is missing.";

pub(crate) fn next_step(kind: &str) -> &'static str {
    match kind {
        "acceptance_off" => "Set config acceptance.mode to observe or enforce.",
        "base_exists" => "Lock the plan again without --base.",
        "harness_changed" => "Lock the plan again with bee verdict plan lock, then run it.",
        "invalid_config" => "Correct the named key of .bee/config.json, then send the command again.",
        "invalid_plan" => "Correct each listed problem in the plan file, then lock it again.",
        "no_candidate" => "Run bee verdict submit for the build, or name --revision.",
        "no_plan" => "Lock a plan with bee verdict plan lock --file <plan>.",
        "no_shell" => "Install a POSIX shell, then run the command again.",
        "planned_request" => "Change the criteria with bee verdict plan lock.",
        "plan_change_needs_approval" => OWNER_LOCK,
        "scope_needs_base" => OWNER_LOCK,
        "unknown_revision" => "Name a commit that this repository has.",
        "unreadable_file" => "Name a file that exists and can be read with --file.",
        "too_many_runs" => "Wait until a live run ends, or raise config acceptance.limits.max_runs.",
        "run_active" => "Wait until the run ends or stop its process, then run bee verdict reclaim.",
        "not_owner" => "Reclaim it from the store that made the run, with bee verdict reclaim; a folder that no store owns is for a person to remove.",
        "outside_scratch" => "A person must look at the path and remove the link or folder; then run bee verdict reclaim again.",
        "not_reclaimed" => "Make the folder and its content writable for this user, then run bee verdict reclaim again.",
        _ => "Read the error, correct the cause and run the command again.",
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
