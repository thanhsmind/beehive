use crate::fsutil::{read_json, warn_corrupt_json, ReadJson};
use crate::state::merge_config_overlay;
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Layer {
    Global,
    Tracked,
    Team,
    Local,
}

impl Layer {
    pub(crate) const ORDER: [Layer; 4] = [Layer::Global, Layer::Tracked, Layer::Team, Layer::Local];

    pub(crate) fn path(self, root: &Path, global_dir: Option<&Path>) -> Option<PathBuf> {
        match self {
            Layer::Global => global_dir.map(|dir| dir.join("config.json")),
            Layer::Tracked => Some(root.join(".bee").join("config.json")),
            Layer::Team => Some(root.join(".bee").join("team.json")),
            Layer::Local => Some(root.join(".bee").join("config.local.json")),
        }
    }

    pub(crate) fn restrict(self, mut object: Map<String, Value>) -> Map<String, Value> {
        match self {
            Layer::Global => {
                for key in GLOBAL_FORBIDDEN_KEYS {
                    object.shift_remove(key);
                }
                object
            }
            Layer::Team => keep_paths(&object, &TEAM_FILE_KEYS),
            Layer::Tracked | Layer::Local => object,
        }
    }
}

pub(crate) const GLOBAL_FORBIDDEN_KEYS: [&str; 3] = ["guards", "gate_bypass", "hooks"];

pub(crate) const TEAM_FILE_KEYS: [&str; 3] = ["team", "herding.agents", "herding.agent_command"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CorruptPolicy {
    Strict,
    FailOpen,
}

pub(crate) type LayerSet = Vec<(Layer, Option<Map<String, Value>>)>;

fn keep_paths(source: &Map<String, Value>, paths: &[&str]) -> Map<String, Value> {
    let mut kept = Map::new();
    for path in paths {
        let mut segments = path.split('.').collect::<Vec<_>>();
        let leaf = segments.pop().unwrap_or_default();
        let mut cursor = Some(source);
        for segment in &segments {
            cursor = cursor.and_then(|m| m.get(*segment)).and_then(Value::as_object);
        }
        let Some(value) = cursor.and_then(|m| m.get(leaf)) else { continue };
        let mut target = &mut kept;
        for segment in &segments {
            target = target
                .entry((*segment).to_string())
                .or_insert_with(|| Value::Object(Map::new()))
                .as_object_mut()
                .expect("keep_paths only inserts objects on the way down");
        }
        target.insert(leaf.to_string(), value.clone());
    }
    kept
}

pub(crate) fn global_config_dir() -> Option<PathBuf> {
    use crate::hooks::session_close::{env_nonempty, node_homedir};
    if let Some(dir) = env_nonempty("BEEHIVE_CONFIG_DIR") {
        return Some(PathBuf::from(dir));
    }
    if let Some(xdg) = env_nonempty("XDG_CONFIG_HOME") {
        return Some(PathBuf::from(xdg).join("beehive"));
    }
    Some(PathBuf::from(node_homedir()).join(".config").join("beehive"))
}

pub(crate) fn build_layers(root: &Path, global_dir: Option<&Path>, policy: CorruptPolicy) -> LayerSet {
    Layer::ORDER
        .iter()
        .map(|layer| {
            let parsed = layer.path(root, global_dir).and_then(|file| match read_json(&file) {
                ReadJson::Missing => None,
                ReadJson::Corrupt => {
                    warn_corrupt_json(&file);
                    if policy == CorruptPolicy::Strict && *layer == Layer::Global {
                        eprintln!(
                            "bee: the global config file {} is unreadable and was skipped; run `bee config validate`.",
                            file.display()
                        );
                    }
                    None
                }
                ReadJson::Parsed(Value::Object(m)) => Some(layer.restrict(m)),
                ReadJson::Parsed(_) => None,
            });
            (*layer, parsed)
        })
        .collect()
}

pub(crate) fn merge_layers(layers: &LayerSet) -> Map<String, Value> {
    let merged = layers
        .iter()
        .filter_map(|(_, parsed)| parsed.as_ref())
        .fold(Value::Object(Map::new()), |acc, layer| {
            merge_config_overlay(&acc, &Value::Object(layer.clone()))
        });
    match merged {
        Value::Object(m) => m,
        _ => Map::new(),
    }
}

pub(crate) fn read_merged(root: &Path, policy: CorruptPolicy) -> Map<String, Value> {
    merge_layers(&build_layers(root, global_config_dir().as_deref(), policy))
}
