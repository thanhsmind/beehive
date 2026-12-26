use crate::config_layers::{build_layers, global_config_dir, CorruptPolicy, Layer};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub(crate) const FAILED_RUN_HOURS: u64 = 24;

#[derive(Debug, Clone)]
pub(crate) struct Limits {
    pub(crate) project_cache_bytes: u64,
    pub(crate) machine_cache_bytes: u64,
    pub(crate) test_data_bytes: u64,
    pub(crate) log_bytes: u64,
    pub(crate) log_copies: u64,
    pub(crate) ignored: Vec<String>,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits {
            project_cache_bytes: 200_000_000,
            machine_cache_bytes: 2_000_000_000,
            test_data_bytes: 1_000_000_000,
            log_bytes: 10_000_000,
            log_copies: 2,
            ignored: Vec::new(),
        }
    }
}

impl Limits {
    pub(crate) fn read(checkouts: &[&Path]) -> Limits {
        let global = global_config_dir();
        let mut limits = Limits::default();
        for checkout in checkouts {
            for (layer, parsed) in build_layers(checkout, global.as_deref(), CorruptPolicy::FailOpen) {
                let Some(section) = parsed.as_ref().and_then(|m| m.get("storage")) else { continue };
                let file = layer.path(checkout, global.as_deref()).unwrap_or_default();
                limits.lower(section, &file);
            }
        }
        limits.ignored.sort();
        limits.ignored.dedup();
        limits
    }

    fn lower(&mut self, section: &Value, file: &Path) {
        let shown = file.display();
        let Some(section) = section.as_object() else {
            self.ignored.push(format!("storage in {shown} is not an object"));
            return;
        };
        for (key, value) in section {
            let slot = match key.as_str() {
                "project_cache_bytes" => &mut self.project_cache_bytes,
                "machine_cache_bytes" => &mut self.machine_cache_bytes,
                "test_data_bytes" => &mut self.test_data_bytes,
                "log_bytes" => &mut self.log_bytes,
                "log_copies" => &mut self.log_copies,
                "failed_run_hours" => {
                    if value.as_u64() != Some(FAILED_RUN_HOURS) {
                        self.ignored.push(format!("storage.{key} = {value} in {shown} has no effect: bee never shortens or extends the {FAILED_RUN_HOURS} hours"));
                    }
                    continue;
                }
                "cache_dir" => continue,
                _ => {
                    self.ignored.push(format!("storage.{key} in {shown} has no effect: bee does not know this key"));
                    continue;
                }
            };
            let floor = u64::from(key != "log_copies");
            let default = default_of(key);
            match value.as_u64().filter(|v| (floor..=default).contains(v)) {
                Some(v) => *slot = (*slot).min(v),
                None => self.ignored.push(format!("storage.{key} = {value} in {shown} has no effect: a config can only lower {default}")),
            }
        }
    }

    pub(crate) fn json(&self) -> Value {
        json!({
            "project_cache_bytes": self.project_cache_bytes,
            "machine_cache_bytes": self.machine_cache_bytes,
            "test_data_bytes": self.test_data_bytes,
            "log_bytes": self.log_bytes,
            "log_copies": self.log_copies,
            "failed_run_hours": FAILED_RUN_HOURS,
        })
    }
}

fn default_of(key: &str) -> u64 {
    let d = Limits::default();
    match key {
        "project_cache_bytes" => d.project_cache_bytes,
        "machine_cache_bytes" => d.machine_cache_bytes,
        "test_data_bytes" => d.test_data_bytes,
        "log_bytes" => d.log_bytes,
        _ => d.log_copies,
    }
}

pub(crate) fn shared_cache_dir() -> Option<PathBuf> {
    let file = Layer::Global.path(Path::new("."), global_config_dir().as_deref())?;
    let parsed: Value = serde_json::from_slice(&std::fs::read(file).ok()?).ok()?;
    parsed.get("storage")?.get("cache_dir")?.as_str().filter(|dir| !dir.is_empty()).map(PathBuf::from)
}
