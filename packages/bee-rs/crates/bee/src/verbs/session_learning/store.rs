use crate::fsutil::write_json_atomic;
use crate::lock::acquire_store_lock;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub(super) const SCHEMA: &str = "bee-session-learning/1";
const LOCK: &str = "session-learning";
const LOCK_ATTEMPTS: u32 = 100;

#[derive(Serialize, Deserialize, Clone, Default)]
pub(super) struct Mark {
    pub(super) path: String,
    pub(super) offset: u64,
    pub(super) line_hash: String,
    pub(super) prefix_hash: String,
}

#[derive(Serialize, Deserialize, Clone)]
pub(super) struct Store {
    pub(super) schema: String,
    pub(super) revision: u64,
    pub(super) marks: BTreeMap<String, Mark>,
    pub(super) records_sent: BTreeMap<String, String>,
    pub(super) proposals: Vec<Value>,
    pub(super) runs: Vec<Value>,
}

impl Default for Store {
    fn default() -> Self {
        Store {
            schema: SCHEMA.to_string(),
            revision: 0,
            marks: BTreeMap::new(),
            records_sent: BTreeMap::new(),
            proposals: Vec::new(),
            runs: Vec::new(),
        }
    }
}

pub(super) fn hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

pub(super) fn dir(main: &Path) -> PathBuf {
    main.join(".bee").join("logs").join("session-learning")
}

pub(super) fn path(main: &Path, feature: &str, suffix: &str) -> PathBuf {
    dir(main).join(format!("{feature}{suffix}"))
}

pub(super) fn load(main: &Path, feature: &str) -> Result<Store, String> {
    let file = path(main, feature, ".json");
    let bytes = match std::fs::read(&file) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Store::default()),
        Err(e) => return Err(format!("cannot read {}: {e}", file.display())),
    };
    match serde_json::from_slice::<Store>(&bytes) {
        Ok(store) if store.schema == SCHEMA => Ok(store),
        _ => Err(format!("{} is not a valid {SCHEMA} file; it stays as it is", file.display())),
    }
}

pub(super) fn update(
    main: &Path,
    feature: &str,
    base_revision: u64,
    change: impl FnOnce(&mut Store),
) -> Result<(), String> {
    let _guard = acquire_store_lock(main, LOCK, LOCK_ATTEMPTS).map_err(|_| "the session-learning lock is busy".to_string())?;
    let mut store = load(main, feature)?;
    if store.revision != base_revision {
        return Err(format!(
            "the packet was made at revision {base_revision} and the file is at revision {}; run pack again",
            store.revision
        ));
    }
    change(&mut store);
    store.revision += 1;
    let value = serde_json::to_value(&store).map_err(|e| e.to_string())?;
    let file = path(main, feature, ".json");
    write_json_atomic(&file, &value).map_err(|e| format!("cannot write {}: {e}", file.display()))
}
