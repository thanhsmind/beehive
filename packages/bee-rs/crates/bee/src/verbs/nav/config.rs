use super::model::{Mode, Reason, SERVER_PIN, TYPESCRIPT_PIN};
use crate::config_layers::{self, CorruptPolicy, Layer};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct Settings {
    pub(crate) mode: Mode,
    pub(crate) start_secs: u64,
    pub(crate) query_secs: u64,
    pub(crate) max_groups: u64,
    pub(crate) page_bytes: u64,
    pub(crate) idle_secs: u64,
    pub(crate) max_open: u64,
}

const NUMBERS: [(&str, u64, u64, u64); 6] = [
    ("start_secs", 8, 1, 120),
    ("query_secs", 3, 1, 60),
    ("max_groups", 30, 1, 500),
    ("page_bytes", 8192, 512, 65536),
    ("idle_secs", 300, 1, 3600),
    ("max_open", 40, 1, 500),
];

const PROGRAM_KEYS: [&str; 4] = ["python", "node", "typescript_language_server", "tsserver"];

fn mode_of(value: &Value) -> Option<Mode> {
    match value.as_str()? {
        "off" => Some(Mode::Off),
        "auto" => Some(Mode::Auto),
        "shadow" => Some(Mode::Shadow),
        _ => None,
    }
}

fn settings(merged: &Map<String, Value>) -> (Settings, Vec<(String, String)>) {
    let mut problems = Vec::new();
    let empty = Map::new();
    let section = match merged.get("code_nav") {
        None => &empty,
        Some(Value::Object(section)) => section,
        Some(_) => {
            problems.push(("code_nav".to_string(), "`code_nav` must be an object".to_string()));
            &empty
        }
    };
    let mode = match section.get("mode") {
        None => Mode::Off,
        Some(value) => mode_of(value).unwrap_or_else(|| {
            problems.push(("code_nav.mode".to_string(), "`code_nav.mode` must be off, auto or shadow; off is used".to_string()));
            Mode::Off
        }),
    };
    let numbers = NUMBERS.map(|(key, fallback, low, high)| match section.get(key) {
        None => fallback,
        Some(value) => match value.as_u64().filter(|n| (low..=high).contains(n)) {
            Some(n) => n,
            None => {
                problems.push((
                    format!("code_nav.{key}"),
                    format!("`code_nav.{key}` must be a whole number from {low} to {high}; the default {fallback} is used"),
                ));
                fallback
            }
        },
    });
    let [start_secs, query_secs, max_groups, page_bytes, idle_secs, max_open] = numbers;
    (Settings { mode, start_secs, query_secs, max_groups, page_bytes, idle_secs, max_open }, problems)
}

fn has_backend(layer: Option<&Map<String, Value>>) -> bool {
    layer.and_then(|m| m.get("code_nav")).and_then(|v| v.get("backend")).is_some()
}

fn ignored_backend(file: &str) -> String {
    format!("`code_nav.backend` in {file} is ignored: only the global config of the user names the programs of the backend")
}

pub(crate) fn config_problems(raws: &[(Layer, Option<Map<String, Value>>)], merged: &Map<String, Value>) -> Vec<(String, String)> {
    let mut problems = settings(merged).1;
    for (layer, raw) in raws {
        if *layer != Layer::Global && has_backend(raw.as_ref()) {
            let file = layer.path(Path::new(""), None).map(|p| p.display().to_string()).unwrap_or_default();
            problems.push(("code_nav.backend".to_string(), ignored_backend(&file)));
        }
    }
    problems
}

pub(crate) struct Loaded {
    pub(crate) settings: Settings,
    pub(crate) session_off: bool,
    pub(crate) notes: Vec<String>,
    backend: Option<Value>,
}

pub(crate) fn load(root: &Path) -> Loaded {
    let global = config_layers::global_config_dir();
    let layers = config_layers::build_layers(root, global.as_deref(), CorruptPolicy::FailOpen);
    let (mut settings, problems) = settings(&config_layers::merge_layers(&layers));
    let mut notes: Vec<String> = problems.into_iter().map(|(_, message)| message).collect();
    let mut backend = None;
    for (layer, parsed) in &layers {
        if *layer == Layer::Global {
            backend = parsed.as_ref().and_then(|m| m.get("code_nav")).and_then(|v| v.get("backend")).cloned();
            continue;
        }
        let Some(path) = layer.path(root, None) else { continue };
        let raw = match crate::fsutil::read_json(&path) {
            crate::fsutil::ReadJson::Parsed(Value::Object(m)) => Some(m),
            _ => None,
        };
        if has_backend(raw.as_ref()) {
            let file = crate::path_identity::strip_root_lexical(&path, root).unwrap_or(&path).display().to_string();
            notes.push(ignored_backend(&file));
        }
    }
    let session_off = std::env::var_os("BEE_NAV").is_some_and(|v| v == "off");
    if session_off {
        settings.mode = Mode::Off;
    }
    Loaded { settings, session_off, notes, backend }
}

#[derive(Clone, Debug)]
pub(crate) struct Programs {
    pub(crate) python: PathBuf,
    pub(crate) node: PathBuf,
    pub(crate) typescript_language_server: PathBuf,
    pub(crate) tsserver: PathBuf,
}

impl Programs {
    pub(crate) fn named(&self) -> [(&'static str, &Path); 4] {
        [
            (PROGRAM_KEYS[0], &self.python),
            (PROGRAM_KEYS[1], &self.node),
            (PROGRAM_KEYS[2], &self.typescript_language_server),
            (PROGRAM_KEYS[3], &self.tsserver),
        ]
    }
}

fn trusted(path: &Path, root: &Path) -> Result<(), Reason> {
    if !path.is_absolute() || path.starts_with(root) {
        return Err(Reason::BackendUntrusted);
    }
    let real = path.canonicalize().map_err(|_| Reason::BackendMissing)?;
    let parent_inside = path.parent().and_then(|p| p.canonicalize().ok()).is_some_and(|p| p.starts_with(root));
    if parent_inside || real.starts_with(root) || !real.is_file() {
        return Err(Reason::BackendUntrusted);
    }
    Ok(())
}

pub(crate) fn package_version(script: &Path) -> Option<String> {
    let manifest = script.parent()?.parent()?.join("package.json");
    let value: Value = serde_json::from_slice(&std::fs::read(manifest).ok()?).ok()?;
    value.get("version")?.as_str().map(str::to_string)
}

impl Loaded {
    pub(crate) fn declared(&self) -> Result<Programs, Reason> {
        let backend = self.backend.as_ref().ok_or(Reason::BackendNotConfigured)?;
        if backend.get("kind").and_then(Value::as_str) != Some(super::model::BACKEND_NAME) {
            return Err(Reason::BackendNotConfigured);
        }
        let [python, node, typescript_language_server, tsserver] =
            PROGRAM_KEYS.map(|key| backend.get(key).and_then(Value::as_str).map(PathBuf::from));
        match (python, node, typescript_language_server, tsserver) {
            (Some(python), Some(node), Some(typescript_language_server), Some(tsserver)) => {
                Ok(Programs { python, node, typescript_language_server, tsserver })
            }
            _ => Err(Reason::BackendNotConfigured),
        }
    }

    pub(crate) fn programs(&self, root: &Path) -> Result<Programs, Reason> {
        let programs = self.declared()?;
        for (_, path) in programs.named() {
            trusted(path, root)?;
        }
        let pinned = |script: &Path, pin: &str| package_version(script).as_deref() == Some(pin);
        if !pinned(&programs.typescript_language_server, SERVER_PIN) || !pinned(&programs.tsserver, TYPESCRIPT_PIN) {
            return Err(Reason::BackendVersion);
        }
        Ok(programs)
    }
}

pub(crate) fn program_problem(path: &Path, root: &Path) -> Option<Reason> {
    trusted(path, root).err()
}
