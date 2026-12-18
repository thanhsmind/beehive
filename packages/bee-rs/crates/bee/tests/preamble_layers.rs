use assert_cmd::Command;
use serde_json::Value;
use std::path::{Path, PathBuf};

fn report(dir: &Path) -> Value {
    let out = Command::cargo_bin("bee")
        .unwrap()
        .args(["report", "context", "--preamble", "--json"])
        .current_dir(dir)
        .env("BEEHIVE_CONFIG_DIR", dir.join("global-config"))
        .env_remove("BEE_HERDING_WORKER")
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&out.stdout)))
}

fn mode<'a>(value: &'a Value, name: &str) -> &'a Value {
    value["modes"].as_array().unwrap().iter().find(|m| m["mode"] == name).unwrap_or_else(|| panic!("{value}"))
}

fn assert_layered_finds_every_probe(value: &Value) {
    let probes = value["probes"].as_array().unwrap();
    assert_eq!(probes.len(), 20);
    let missing: Vec<&str> =
        probes.iter().filter(|p| p["layered_rendered"] != true).map(|p| p["verb"].as_str().unwrap()).collect();
    assert!(missing.is_empty(), "layered text lacks {missing:?}");
    let layered = mode(value, "layered");
    let full = mode(value, "full");
    assert_eq!(layered["rendered_hits"], 20, "{layered}");
    assert_eq!(layered["hits"], 20, "{layered}");
    assert_eq!(full["hits"], 20, "{full}");
    let (l, f) = (layered["bytes"].as_u64().unwrap(), full["bytes"].as_u64().unwrap());
    assert!(l < f, "layered {l} bytes is not below full {f} bytes");
}

#[test]
fn layered_default_finds_every_probe_in_a_fresh_onboarded_project() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join(".bee")).unwrap();
    std::fs::write(dir.path().join(".bee/onboarding.json"), r#"{"version":1,"completed":true}"#).unwrap();
    std::fs::write(dir.path().join(".bee/state.json"), r#"{"phase":"idle"}"#).unwrap();
    assert!(!dir.path().join("docs/knowledge").exists());
    assert_layered_finds_every_probe(&report(dir.path()));
}

#[test]
fn layered_default_finds_every_probe_in_this_checkout() {
    let root: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../..");
    assert_layered_finds_every_probe(&report(&root));
}
