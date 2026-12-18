use regex::Regex;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

const CROSS_MATCH_EXCEPTIONS: &[(&str, &str)] = &[];
fn release_on_red_sample() -> String {
    criticals().into_iter().find(|c| c.id == RELEASE_ON_RED).and_then(|c| c.sample).expect("release-on-red sample")
}

const RELEASE_ON_RED: &str = "pattern-20261218-release-tagged-while-required-ci-is-red-on-the-same-sha";

struct Critical {
    file: String,
    id: String,
    signature: Option<String>,
    sample: Option<String>,
    source: Option<String>,
    kind: Option<String>,
    regression_test: Option<String>,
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
            source: fields.get("signature_source").map(|v| unquote(v)),
            kind: fields.get("signature_kind").map(|v| unquote(v)),
            regression_test: fields.get("regression_test").map(|v| unquote(v)),
        });
    }
    out
}

fn is_behavioral(c: &Critical) -> bool {
    c.kind.as_deref() == Some("behavioral")
}

fn signature_patterns(all: &[Critical]) -> Vec<&Critical> {
    all.iter().filter(|c| !is_behavioral(c) && c.signature.is_some()).collect()
}

fn unguarded_in_review() -> Vec<String> {
    let text = std::fs::read_to_string(repo_root().join("docs/history/verify-results/reports/vr-6-review.md")).unwrap();
    text.lines()
        .filter_map(|l| {
            let cells: Vec<&str> = l.split('|').map(str::trim).collect();
            (cells.len() > 3 && cells[2] == "unguarded").then(|| cells[1].to_string())
        })
        .collect()
}

fn source_tree_text() -> String {
    let mut out = String::new();
    let mut stack = vec![repo_root().join("packages/bee-rs/crates/bee/src"), repo_root().join("packages/bee-rs/crates/bee/tests")];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push_str(&std::fs::read_to_string(&path).unwrap_or_default());
            }
        }
    }
    out
}

#[test]
fn every_critical_pattern_is_a_signature_behavioral_or_listed_unguarded() {
    let all = criticals();
    assert!(all.len() >= 59, "expected at least 59 critical patterns, found {}", all.len());
    let unguarded = unguarded_in_review();
    let mut bad = Vec::new();
    for c in &all {
        let stem = c.file.trim_end_matches(".md");
        if is_behavioral(c) {
            if c.regression_test.as_deref().is_none_or(str::is_empty) || c.signature.is_some() || c.sample.is_some() {
                bad.push(format!("{}: behavioral needs regression_test and no signature or sample", c.file));
            }
        } else if c.signature.is_some() {
            let ok = c.sample.as_deref().is_some_and(|s| !s.is_empty()) && c.source.as_deref().is_some_and(|s| !s.is_empty());
            if !ok {
                bad.push(format!("{}: signature needs signature_sample and signature_source", c.file));
            }
        } else if !unguarded.iter().any(|u| u == stem) {
            bad.push(format!("{}: no signature, not behavioral, and not listed unguarded in vr-6-review.md", c.file));
        }
    }
    for u in &unguarded {
        if !all.iter().any(|c| c.file.trim_end_matches(".md") == u && c.signature.is_none() && !is_behavioral(c)) {
            bad.push(format!("{u}: listed unguarded but carries a signature or is behavioral or is not critical"));
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

#[test]
fn every_signature_compiles_and_matches_its_own_sample() {
    for c in signature_patterns(&criticals()) {
        let signature = c.signature.clone().unwrap_or_default();
        let sample = c.sample.clone().unwrap_or_default();
        let re = Regex::new(&signature).unwrap_or_else(|e| panic!("{}: signature {signature:?} does not compile: {e}", c.file));
        assert!(re.is_match(&sample), "{}: sample {sample:?} does not match signature {signature:?}", c.file);
    }
}

#[test]
fn every_sample_is_verbatim_at_its_signature_source() {
    for c in signature_patterns(&criticals()) {
        let sample = c.sample.clone().unwrap_or_default();
        let source = c.source.clone().unwrap_or_default();
        let text = if source == "body" {
            std::fs::read_to_string(patterns_dir().join(&c.file)).unwrap().split_once("\n---\n").map(|(_, b)| b.to_string()).unwrap_or_default()
        } else if let Some((path, line)) = source.rsplit_once(':').filter(|(_, l)| l.chars().all(|ch| ch.is_ascii_digit())) {
            let line: usize = line.parse().unwrap();
            let file = std::fs::read_to_string(repo_root().join(path)).unwrap_or_else(|e| panic!("{}: cannot read {path}: {e}", c.file));
            let lines: Vec<&str> = file.lines().collect();
            let lo = line.saturating_sub(4);
            let hi = (line + 3).min(lines.len());
            lines[lo..hi].join("\n")
        } else {
            std::fs::read_to_string(repo_root().join(&source)).unwrap_or_else(|e| panic!("{}: cannot read {source}: {e}", c.file))
        };
        assert!(text.contains(&sample), "{}: sample {sample:?} is not verbatim at {source}", c.file);
    }
}

#[test]
fn no_sample_is_a_template_with_only_the_slug_changed() {
    let all = criticals();
    let samples: Vec<(&Critical, String)> = signature_patterns(&all)
        .into_iter()
        .map(|c| {
            let slug = c.file.trim_end_matches(".md");
            let tail = slug.split_once('-').map(|(_, t)| t).unwrap_or(slug);
            (c, c.sample.clone().unwrap_or_default().replace(tail, "<slug>").replace(&c.id, "<slug>"))
        })
        .collect();
    let digits = Regex::new(r"[0-9a-f]{7,40}|\d+").unwrap();
    let mut shapes: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for (c, s) in &samples {
        let shape = digits.replace_all(s, "#").to_string();
        shapes.entry(shape).or_default().push(&c.file);
    }
    let repeated: Vec<_> = shapes.iter().filter(|(_, v)| v.len() > 1).collect();
    assert!(repeated.is_empty(), "template-like samples: {repeated:#?}");
    for (c, _) in &samples {
        let sample = c.sample.as_deref().unwrap_or("");
        assert!(!sample.contains("pattern recurrence:") && !sample.contains("observed in a capped cell"), "{}: template sample", c.file);
    }
}

#[test]
fn no_sample_matches_another_critical_patterns_signature() {
    let all = criticals();
    let with_sig = signature_patterns(&all);
    let compiled: Vec<(&Critical, Regex)> = with_sig.iter().map(|c| (*c, Regex::new(c.signature.as_deref().unwrap()).unwrap())).collect();
    let mut crossed = Vec::new();
    for (owner, re) in &compiled {
        for other in &with_sig {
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
fn behavioral_patterns_name_an_existing_regression_test() {
    let tree = source_tree_text();
    let behavioral: Vec<Critical> = criticals().into_iter().filter(is_behavioral).collect();
    assert!(!behavioral.is_empty());
    for c in behavioral {
        let name = c.regression_test.unwrap_or_default();
        assert!(tree.contains(&format!("fn {name}(")), "{}: regression_test {name} is not a fn in the bee source tree", c.file);
    }
}

#[test]
fn signature_ids_and_signatures_are_unique() {
    let all = criticals();
    let mut ids = BTreeMap::new();
    let mut sigs = BTreeMap::new();
    for c in &all {
        assert!(ids.insert(c.id.clone(), &c.file).is_none(), "duplicate id {}", c.id);
        if let Some(sig) = &c.signature {
            assert!(sigs.insert(sig.clone(), &c.file).is_none(), "duplicate signature in {}", c.file);
        }
    }
}

fn ledger_line(ts: &str, code: &str, surface: &str, fingerprint: &str, detail: &str) -> String {
    ledger_line_with_id(ts, code, surface, fingerprint, detail, None)
}

fn ledger_line_with_id(ts: &str, code: &str, surface: &str, fingerprint: &str, detail: &str, id: Option<&str>) -> String {
    serde_json::json!({
        "id": id,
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

    let sample = release_on_red_sample().replace("${HEAD_SHA:0:8}", "0af4ed9f");
    let release = ledger_line_with_id("2026-12-17T14:07:13.149Z", "release_on_red", "release", "0af4ed9fe001", &sample, Some("evt-release-1"));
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
