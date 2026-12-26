use super::lang::{Group, Key, Pin};
use super::model::{Mode, Reason};
use crate::config_layers::{self, CorruptPolicy, Layer};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug)]
pub(crate) struct Settings {
    pub(crate) mode: Mode,
    pub(crate) start_secs: u64,
    pub(crate) query_secs: u64,
    pub(crate) max_groups: u64,
    pub(crate) page_bytes: u64,
    pub(crate) idle_secs: u64,
    pub(crate) max_open: u64,
    pub(crate) load_secs: u64,
}

const NUMBERS: [(&str, u64, u64, u64); 7] = [
    ("start_secs", 8, 1, 120),
    ("query_secs", 10, 1, 60),
    ("max_groups", 30, 1, 500),
    ("page_bytes", 8192, 512, 65536),
    ("idle_secs", 300, 1, 3600),
    ("max_open", 40, 1, 500),
    ("load_secs", 180, 1, 3600),
];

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
    let [start_secs, query_secs, max_groups, page_bytes, idle_secs, max_open, load_secs] = numbers;
    (Settings { mode, start_secs, query_secs, max_groups, page_bytes, idle_secs, max_open, load_secs }, problems)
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

const PYTHON: &str = "python";
pub(crate) const PYTHON_KEY: Key =
    Key { name: PYTHON, pin: Pin::Any, asks: &[], linked: false, rustup_refused: false };

#[derive(Clone, Debug)]
pub(crate) struct Programs {
    pub(crate) group: Group,
    pub(crate) python: PathBuf,
    pub(crate) own: Vec<(&'static str, PathBuf)>,
}

impl Programs {
    pub(crate) fn named(&self) -> Vec<(&'static str, &Path)> {
        std::iter::once((PYTHON, self.python.as_path())).chain(self.own.iter().map(|(key, path)| (*key, path.as_path()))).collect()
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Refused {
    pub(crate) reason: Reason,
    pub(crate) key: Option<&'static str>,
}

impl Refused {
    pub(crate) fn note(&self, group: Group) -> Option<String> {
        let word = group.spec().languages.iter().map(|(language, _)| *language).collect::<Vec<_>>().join(", ");
        let key = self.key?;
        Some(match self.reason {
            Reason::BackendNotConfigured => format!("{word}: code_nav.backend.{key} is not set in the global config"),
            reason => format!("{word}: code_nav.backend.{key} is refused with {}", reason.word()),
        })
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

#[cfg(unix)]
fn rustup_proxy(path: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    let Ok(real) = path.canonicalize() else { return false };
    let identity = |file: &Path| std::fs::metadata(file).ok().map(|m| (m.dev(), m.ino()));
    real.file_name().is_some_and(|name| name == "rustup")
        || [path.parent(), real.parent()].into_iter().flatten().any(|folder| {
            identity(&folder.join("rustup")).is_some_and(|proxy| identity(&real) == Some(proxy))
        })
}

#[cfg(not(unix))]
fn rustup_proxy(_: &Path) -> bool {
    false
}

pub(crate) fn package_version(pin: &Pin, script: &Path) -> Option<String> {
    let folder = match pin {
        Pin::Beside(_) => script.parent()?,
        _ => script.parent()?.parent()?,
    };
    let manifest = folder.join("package.json");
    let value: Value = serde_json::from_slice(&std::fs::read(manifest).ok()?).ok()?;
    value.get("version")?.as_str().map(str::to_string)
}

pub(crate) fn program_problem(key: &Key, path: &Path, root: &Path) -> Option<Reason> {
    trusted(path, root)
        .err()
        .or_else(|| (key.rustup_refused && rustup_proxy(path)).then_some(Reason::BackendUntrusted))
}

impl Loaded {
    fn declared(&self) -> Option<&Value> {
        self.backend.as_ref().filter(|b| b.get("kind").and_then(Value::as_str) == Some(super::model::BACKEND_NAME))
    }

    pub(crate) fn path(&self, key: &str) -> Option<PathBuf> {
        self.declared()?.get(key)?.as_str().map(PathBuf::from)
    }

    pub(crate) fn absent(&self, group: Group) -> Vec<&'static str> {
        std::iter::once(PYTHON)
            .chain(group.spec().keys.iter().map(|key| key.name))
            .filter(|key| self.path(key).is_none())
            .collect()
    }

    pub(crate) fn programs(&self, root: &Path, group: Group) -> Result<Programs, Refused> {
        let absent = |key: &'static str| Refused { reason: Reason::BackendNotConfigured, key: Some(key) };
        if self.declared().is_none() {
            return Err(Refused { reason: Reason::BackendNotConfigured, key: None });
        }
        if let Some(key) = self.absent(group).first() {
            return Err(absent(key));
        }
        let python = self.path(PYTHON).ok_or(absent(PYTHON))?;
        trusted(&python, root).map_err(|reason| Refused { reason, key: Some(PYTHON) })?;
        let mut own = Vec::new();
        for key in group.spec().keys {
            let path = self.path(key.name).ok_or(absent(key.name))?;
            if let Some(reason) = program_problem(key, &path, root) {
                return Err(Refused { reason, key: Some(key.name) });
            }
            own.push((key.name, path));
        }
        for (key, (_, path)) in group.spec().keys.iter().zip(&own) {
            if let Pin::Package(pin) | Pin::Beside(pin) = key.pin
                && package_version(&key.pin, path).as_deref() != Some(pin)
            {
                return Err(Refused { reason: Reason::BackendVersion, key: Some(key.name) });
            }
        }
        Ok(Programs { group, python, own })
    }
}
