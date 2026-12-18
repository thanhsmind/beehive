use regex::Regex;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

const CROSS_MATCH_EXCEPTIONS: &[(&str, &str)] = &[];
const RELEASE_ON_RED: &str = "pattern-20261218-release-tagged-while-required-ci-is-red-on-the-same-sha";

struct Critical {
    file: String,
    id: String,
    signature: Option<String>,
    sample: Option<String>,
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).ancestors().nth(4).unwrap().to_path_buf()
}

fn patterns_dir() -> PathBuf {
    repo_root().join("docs").join("knowledge").join("patterns")
}

fn unquote(raw: &str) -> String {
    let raw = raw.trim();
    if let Some(inner) = raw.strip_prefix('\'').and_then(|r| r.strip_suffix('\'')) {
        return inner.replace("''", "'");
    }
    if raw.starts_with('"') {
        return serde_json::from_str::<String>(raw).unwrap_or_else(|e| panic!("bad double-quoted scalar {raw}: {e}"));
    }
    raw.to_string()
}

fn criticals() -> Vec<Critical> {
    let mut out = Vec::new();
    let mut files: Vec<_> = std::fs::read_dir(patterns_dir()).unwrap().flatten().map(|e| e.path()).collect();
    files.sort();
    for path in files {
        if path.extension().is_none_or(|e| e != "md") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let mut lines = text.lines();
        if lines.next() != Some("---") {
            continue;
        }
        let mut fields: BTreeMap<&str, String> = BTreeMap::new();
        for line in lines.by_ref().take_while(|l| *l != "---") {
            if let Some(rest) = line.strip_prefix("  ") {
                if let Some((key, value)) = rest.split_once(": ") {
                    if !key.starts_with(' ') {
                        fields.insert(key, value.to_string());
                    }
                }
            }
        }
        if fields.get("critical").map(String::as_str) != Some("true") {
            continue;
        }
        out.push(Critical {
            file: path.file_name().unwrap().to_string_lossy().into_owned(),
            id: fields.get("id").map(|v| unquote(v)).unwrap_or_default(),
            signature: fields.get("signature").map(|v| unquote(v)),
            sample: fields.get("signature_sample").map(|v| unquote(v)),
        });
    }
    out
}

#[test]
fn every_critical_pattern_has_a_signature_and_a_sample() {
    let all = criticals();
    assert!(all.len() >= 59, "expected at least 59 critical patterns, found {}", all.len());
    let missing: Vec<String> = all
        .iter()
        .filter(|c| c.signature.as_deref().is_none_or(str::is_empty) || c.sample.as_deref().is_none_or(str::is_empty))
        .map(|c| c.file.clone())
        .collect();
    assert!(missing.is_empty(), "critical patterns missing signature or signature_sample: {missing:#?}");
}

#[test]
fn every_signature_compiles_and_matches_its_own_sample() {
    for c in criticals() {
        let signature = c.signature.unwrap_or_default();
        let sample = c.sample.unwrap_or_default();
        let re = Regex::new(&signature).unwrap_or_else(|e| panic!("{}: signature {signature:?} does not compile: {e}", c.file));
        assert!(re.is_match(&sample), "{}: sample {sample:?} does not match signature {signature:?}", c.file);
    }
}

#[test]
fn no_sample_matches_another_critical_patterns_signature() {
    let all = criticals();
    let compiled: Vec<(&Critical, Regex)> = all.iter().map(|c| (c, Regex::new(c.signature.as_deref().unwrap_or("")).unwrap())).collect();
    let mut crossed = Vec::new();
    for (owner, re) in &compiled {
        for other in &all {
            if other.file == owner.file {
                continue;
            }
            let sample = other.sample.as_deref().unwrap_or("");
            if re.is_match(sample) && !CROSS_MATCH_EXCEPTIONS.contains(&(owner.file.as_str(), other.file.as_str())) {
                crossed.push(format!("{} signature matches the sample of {}", owner.file, other.file));
            }
        }
    }
    assert!(crossed.is_empty(), "{crossed:#?}");
}

#[test]
fn signature_ids_and_signatures_are_unique() {
    let all = criticals();
    let mut ids = BTreeMap::new();
    let mut sigs = BTreeMap::new();
    for c in &all {
        assert!(ids.insert(c.id.clone(), &c.file).is_none(), "duplicate id {}", c.id);
        assert!(sigs.insert(c.signature.clone().unwrap_or_default(), &c.file).is_none(), "duplicate signature in {}", c.file);
    }
}

fn ledger_line(ts: &str, code: &str, surface: &str, fingerprint: &str, detail: &str) -> String {
    serde_json::json!({
        "schema": "bee-error/1",
        "ts": ts,
        "source": "detector",
        "code": code,
        "surface": surface,
        "fingerprint": fingerprint,
        "detail": detail,
    })
    .to_string()
}

fn copy_patterns(to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(patterns_dir()).unwrap().flatten() {
        std::fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
    }
}

#[test]
fn a_duplicated_release_on_red_row_counts_one_recurrence() {
    let tmp = tempfile::tempdir().unwrap();
    let root = dunce_free_canonical(tmp.path());
    std::fs::create_dir_all(root.join(".git")).unwrap();
    std::fs::create_dir_all(root.join(".bee").join("logs")).unwrap();
    std::fs::write(root.join(".bee").join("onboarding.json"), "{}\n").unwrap();
    copy_patterns(&root.join("docs").join("knowledge").join("patterns"));

    let release = ledger_line(
        "2026-12-17T14:07:13.149Z",
        "release_on_red",
        "release",
        "0af4ed9fe001",
        "release v2.135.0 tagged while required CI failed on the release sha 0af4ed9fe",
    );
    let rows = [
        ledger_line("2026-12-17T10:00:00.000Z", "unknown_work", "knowledge promote", "aaaaaaaaaaaa", "refused: unknown_work for promote-reach"),
        release.clone(),
        ledger_line("2026-12-17T14:30:00.000Z", "reservation_conflict", "reservations", "bbbbbbbbbbbb", "reservation conflict on a file held by another worker"),
        release,
        ledger_line("2026-12-17T15:00:00.000Z", "stalled", "herding job", "cccccccccccc", "job stalled after 15 minutes without output"),
    ];
    std::fs::write(root.join(".bee").join("logs").join("errors.jsonl"), rows.join("\n") + "\n").unwrap();

    let out = Command::new(env!("CARGO_BIN_EXE_bee"))
        .args(["report", "errors", "--by", "pattern", "--json"])
        .current_dir(&root)
        .output()
        .unwrap();
    let report: serde_json::Value = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|e| panic!("report errors did not print JSON ({e}): {}", String::from_utf8_lossy(&out.stderr)));
    let groups = report["groups"].as_array().unwrap();
    let tagged: Vec<&serde_json::Value> = groups.iter().filter(|g| g["key"] == RELEASE_ON_RED).collect();
    assert_eq!(tagged.len(), 1, "{report}");
    assert_eq!(tagged[0]["count"], 1, "{report}");
    let none = groups.iter().find(|g| g["key"] == "(none)").expect("noise rows stay untagged");
    assert_eq!(none["count"], 3, "{report}");
    assert_eq!(groups.len(), 2, "{report}");
}

fn dunce_free_canonical(path: &Path) -> PathBuf {
    path.canonicalize().unwrap()
}
