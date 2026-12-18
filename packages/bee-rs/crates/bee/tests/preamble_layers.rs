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

fn fresh_project() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join(".bee")).unwrap();
    std::fs::write(dir.path().join(".bee/onboarding.json"), r#"{"version":1,"completed":true}"#).unwrap();
    std::fs::write(dir.path().join(".bee/state.json"), r#"{"phase":"idle"}"#).unwrap();
    dir
}

fn u(value: &Value, key: &str) -> u64 {
    value[key].as_u64().unwrap_or_else(|| panic!("{key} in {value}"))
}

#[test]
fn layer_sizes_sum_to_each_mode_and_tokens_are_bytes_over_four() {
    let dir = fresh_project();
    let value = report(dir.path());
    let layers = value["layers"].as_array().unwrap();
    let names: Vec<&str> = layers.iter().map(|l| l["layer"].as_str().unwrap()).collect();
    assert_eq!(names, vec!["core", "project", "task", "reference"]);
    for l in layers {
        assert_eq!(u(l, "tokens"), u(l, "bytes") / 4, "{l}");
    }
    let (layered, full) = (mode(&value, "layered"), mode(&value, "full"));
    for m in [layered, full] {
        assert_eq!(u(m, "tokens"), u(m, "bytes") / 4, "{m}");
        assert_eq!(u(m, "probes"), 20, "{m}");
    }
    let sum = |n: usize| layers[..n].iter().map(|l| u(l, "bytes")).sum::<u64>();
    assert_eq!(sum(3), u(layered, "bytes"), "{value}");
    assert_eq!(sum(4), u(full, "bytes"), "{value}");
    assert_eq!(u(&layers[3], "bytes"), u(full, "bytes") - u(layered, "bytes"));
    assert!(u(&layers[3], "bytes") > 0, "{value}");
}

#[test]
fn fresh_project_hits_come_only_from_the_rendered_preamble() {
    let dir = fresh_project();
    let value = report(dir.path());
    for p in value["probes"].as_array().unwrap() {
        assert_eq!(p["via_route"], false, "{p}");
        assert_eq!(p["via_knowledge"], false, "{p}");
        assert_eq!(p["full_rendered"], true, "{p}");
        assert_eq!(p["layered_rendered"], true, "{p}");
    }
}

#[test]
fn the_report_is_the_same_on_a_second_run() {
    let dir = fresh_project();
    assert_eq!(report(dir.path()), report(dir.path()));
}

#[test]
fn the_report_measures_the_probe_fixture_and_every_probe_is_a_real_command() {
    let fixture: Value = serde_json::from_str(include_str!("fixtures/preamble_probes.json")).unwrap();
    let dir = fresh_project();
    let value = report(dir.path());
    let pairs = |v: &Value| -> Vec<(String, String)> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|p| (p["question"].as_str().unwrap().to_string(), p["verb"].as_str().unwrap().to_string()))
            .collect()
    };
    let measured = pairs(&value["probes"]);
    assert_eq!(measured, pairs(&fixture));
    let mut verbs: Vec<&str> = measured.iter().map(|(_, v)| v.as_str()).collect();
    verbs.sort_unstable();
    verbs.dedup();
    assert_eq!(verbs.len(), 20, "{verbs:?}");
    for verb in verbs {
        let mut args: Vec<&str> = verb.split('.').collect();
        args.extend(["--help", "--brief"]);
        let out = Command::cargo_bin("bee")
            .unwrap()
            .args(&args)
            .current_dir(dir.path())
            .env("BEEHIVE_CONFIG_DIR", dir.path().join("global-config"))
            .output()
            .unwrap();
        assert!(out.status.success(), "{verb}: {}", String::from_utf8_lossy(&out.stderr));
    }
}
