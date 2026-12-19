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
    doctrine_ref: Option<String>,
    doctrine_quote: Option<String>,
    unguarded_reason: Option<String>,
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
            doctrine_ref: fields.get("doctrine_ref").map(|v| unquote(v)),
            doctrine_quote: fields.get("doctrine_quote").map(|v| unquote(v)),
            unguarded_reason: fields.get("unguarded_reason").map(|v| unquote(v)),
        });
    }
    out
}

fn is_behavioral(c: &Critical) -> bool {
    c.kind.as_deref() == Some("behavioral")
}

fn is_doctrine(c: &Critical) -> bool {
    c.kind.as_deref() == Some("doctrine")
}

fn is_declared_unguarded(c: &Critical) -> bool {
    c.kind.as_deref() == Some("unguarded")
}

fn signature_patterns(all: &[Critical]) -> Vec<&Critical> {
    all.iter().filter(|c| c.signature.is_some()).collect()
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

fn cfg_requires_test(predicate: &str) -> bool {
    let mut negated: Vec<bool> = Vec::new();
    let mut word = String::new();
    let mut pending_not = false;
    for ch in predicate.chars().chain(std::iter::once(' ')) {
        if ch.is_alphanumeric() || ch == '_' {
            word.push(ch);
            continue;
        }
        if !word.is_empty() {
            if word == "not" && ch == '(' {
                pending_not = true;
            } else if word == "test" && !negated.last().copied().unwrap_or(false) {
                return true;
            }
            word.clear();
        }
        match ch {
            '(' => {
                let outer = negated.last().copied().unwrap_or(false);
                negated.push(outer ^ pending_not);
                pending_not = false;
            }
            ')' => {
                negated.pop();
            }
            _ => {}
        }
    }
    false
}

fn is_ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn raw_string_end(bytes: &[u8], at: usize) -> Option<usize> {
    let starts_token = at == 0 || !is_ident_byte(bytes[at - 1]) || (matches!(bytes[at - 1], b'b' | b'c') && (at < 2 || !is_ident_byte(bytes[at - 2])));
    if bytes[at] != b'r' || !starts_token {
        return None;
    }
    let mut j = at + 1;
    while j < bytes.len() && bytes[j] == b'#' {
        j += 1;
    }
    if j >= bytes.len() || bytes[j] != b'"' {
        return None;
    }
    let hashes = j - at - 1;
    j += 1;
    while j < bytes.len() {
        if bytes[j] == b'"' && bytes[j + 1..].iter().take(hashes).filter(|b| **b == b'#').count() == hashes && j + hashes < bytes.len() {
            return Some(j + hashes + 1);
        }
        j += 1;
    }
    Some(bytes.len())
}

fn char_literal_end(text: &str, at: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    if bytes.get(at + 1) == Some(&b'\\') {
        let close = bytes.get(at + 3..)?.iter().position(|b| *b == b'\'')?;
        return Some(at + 3 + close + 1);
    }
    let width = text[at + 1..].chars().next()?.len_utf8();
    (bytes.get(at + 1 + width) == Some(&b'\'')).then_some(at + width + 2)
}

fn module_end(text: &str, open: usize) -> usize {
    let bytes = text.as_bytes();
    let mut depth = 0usize;
    let mut i = open;
    while i < bytes.len() {
        if let Some(end) = raw_string_end(bytes, i) {
            i = end;
            continue;
        }
        match bytes[i] {
            b'/' if bytes.get(i + 1) == Some(&b'/') => {
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
            }
            b'/' if bytes.get(i + 1) == Some(&b'*') => {
                let mut nesting = 0usize;
                while i < bytes.len() {
                    if bytes[i] == b'/' && bytes.get(i + 1) == Some(&b'*') {
                        nesting += 1;
                        i += 2;
                    } else if bytes[i] == b'*' && bytes.get(i + 1) == Some(&b'/') {
                        nesting -= 1;
                        i += 2;
                        if nesting == 0 {
                            break;
                        }
                    } else {
                        i += 1;
                    }
                }
                continue;
            }
            b'"' => {
                i += 1;
                while i < bytes.len() && bytes[i] != b'"' {
                    i += if bytes[i] == b'\\' { 2 } else { 1 };
                }
            }
            b'\'' => {
                if let Some(end) = char_literal_end(text, i) {
                    i = end;
                    continue;
                }
            }
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return i + 1;
                }
            }
            _ => {}
        }
        i += 1;
    }
    text.len()
}

fn without_test_module(text: &str) -> String {
    let module = Regex::new(r"#\[cfg\(([^\]]*)\)\]\s*(?:#\[[^\]]*\]\s*)*(?:pub(?:\([a-z]+\))?\s+)?mod\s+\w+\s*\{").unwrap();
    let mut out = String::new();
    let mut from = 0;
    for cap in module.captures_iter(text) {
        let whole = cap.get(0).unwrap();
        if whole.start() < from || !cfg_requires_test(&cap[1]) {
            continue;
        }
        out.push_str(&text[from..whole.start()]);
        from = module_end(text, whole.end() - 1);
    }
    out.push_str(&text[from..]);
    out
}

fn product_text() -> String {
    let mut files: Vec<(std::path::PathBuf, String)> = Vec::new();
    let mut stack = vec![repo_root().join("scripts")];
    let crates = repo_root().join("packages/bee-rs/crates");
    for krate in std::fs::read_dir(&crates).unwrap().flatten() {
        stack.push(krate.path().join("src"));
    }
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            if path.is_dir() {
                if name != "tests" {
                    stack.push(path);
                }
            } else if path.extension().is_some_and(|e| e == "rs") || (path.extension().is_some_and(|e| e == "sh") && path.starts_with(repo_root().join("scripts"))) {
                let text = std::fs::read_to_string(&path).unwrap_or_default();
                files.push((path, text));
            }
        }
    }
    let test_mod = Regex::new(r"#\[cfg\(([^\]]*)\)\]\s*(?:#\[[^\]]*\]\s*)*(?:pub(?:\([a-z]+\))?\s+)?mod\s+(\w+)\s*;").unwrap();
    let mut test_files: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    test_files.insert("tests".to_string());
    for (_, text) in &files {
        for cap in test_mod.captures_iter(text).filter(|c| cfg_requires_test(&c[1])) {
            test_files.insert(cap[2].to_string());
        }
    }
    let mut out = String::new();
    for (path, text) in &files {
        if path.extension().is_some_and(|e| e == "sh") {
            out.push_str(text);
        } else {
            let stem = path.file_stem().unwrap().to_string_lossy().into_owned();
            let owner = if stem == "mod" { path.parent().and_then(|d| d.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() } else { stem };
            if test_files.contains(&owner) {
                continue;
            }
            out.push_str(&without_test_module(text));
        }
        out.push('\n');
    }
    let placeholder = Regex::new(r"\{[A-Za-z0-9_:.#?]*\}").unwrap();
    let filled = placeholder.replace_all(&out, "7").into_owned();
    out.push_str(&filled);
    out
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
            let parts = [c.signature.is_some(), c.sample.is_some(), c.source.is_some()];
            if c.regression_test.as_deref().is_none_or(str::is_empty) || parts.iter().any(|p| *p) && !parts.iter().all(|p| *p) {
                bad.push(format!("{}: behavioral needs regression_test and either no signature or all of signature, signature_sample and signature_source", c.file));
            }
        } else if is_doctrine(c) {
            if c.signature.is_some() || c.sample.is_some() || c.doctrine_ref.is_none() || c.doctrine_quote.is_none() {
                bad.push(format!("{}: doctrine needs doctrine_ref and doctrine_quote and no signature or sample", c.file));
            }
        } else if is_declared_unguarded(c) {
            if c.signature.is_some() || c.sample.is_some() || c.unguarded_reason.is_none() || !unguarded.iter().any(|u| u == stem) {
                bad.push(format!("{}: unguarded needs unguarded_reason, no signature or sample, and a row in vr-6-review.md", c.file));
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
        if !all.iter().any(|c| c.file.trim_end_matches(".md") == u && c.signature.is_none() && !is_behavioral(c) && !is_doctrine(c)) {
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
fn every_signature_matches_text_in_non_test_product_source() {
    let product = product_text();
    let mut test_only = Vec::new();
    for c in signature_patterns(&criticals()) {
        let signature = c.signature.clone().unwrap_or_default();
        let re = Regex::new(&signature).unwrap_or_else(|e| panic!("{}: signature {signature:?} does not compile: {e}", c.file));
        if !re.is_match(&product) {
            test_only.push(format!("{}: signature {signature:?} matches no text in non-test product source", c.file));
        }
    }
    assert!(test_only.is_empty(), "{test_only:#?}");
}

#[test]
fn the_product_text_scan_skips_test_modules_and_test_files() {
    assert_eq!(without_test_module("fn a() {}\n#[cfg(test)]\nmod tests { fn b() {} }"), "fn a() {}\n");
    assert_eq!(without_test_module("#[cfg(test)]\nfn helper() {}\nfn product() {}"), "#[cfg(test)]\nfn helper() {}\nfn product() {}");
    assert_eq!(without_test_module("fn a() {}"), "fn a() {}");
    assert_eq!(without_test_module("fn a() {}\n#[cfg(all(test, unix))]\nmod tests { fn b() {} }"), "fn a() {}\n");
    assert_eq!(without_test_module("fn a() {}\n#[cfg(any(test, feature = \"x\"))]\n#[allow(clippy::unwrap_used)]\nmod tests { fn b() {} }"), "fn a() {}\n");
    assert_eq!(without_test_module("fn a() {}\n#[cfg(test)]\n#[allow(clippy::unwrap_used)]\nmod tests { fn b() {} }"), "fn a() {}\n");
    let kept = "fn a() {}\n#[cfg(not(test))]\nmod real { fn b() {} }";
    assert_eq!(without_test_module(kept), kept);
    let kept_any = "fn a() {}\n#[cfg(any(not(test), unix))]\nmod real { fn b() {} }";
    assert_eq!(without_test_module(kept_any), kept_any);
    let product = product_text();
    assert!(!product.contains("expected a native verdict, got Delegate"));
    assert!(product.contains("a published tag is the one thing a release can never take back"));
}

#[test]
fn the_product_text_scan_reads_nested_cfg_predicates_by_their_negation() {
    for cut in ["#[cfg(all(unix, any(windows, test)))]", "#[cfg( all( test , unix ) )]"] {
        assert_eq!(without_test_module(&format!("fn a() {{}}\n{cut}\nmod tests {{ fn b() {{}} }}")), "fn a() {}\n", "{cut} must be cut");
    }
    for kept in ["#[cfg(not(any(test, unix)))]", "#[cfg(all(unix, not(test)))]", "#[cfg(not(all(test, unix)))]", "#[cfg(feature = \"testing\")]", "#[cfg(unix)]"] {
        let text = format!("fn a() {{}}\n{kept}\nmod real {{ fn b() {{}} }}");
        assert_eq!(without_test_module(&text), text, "{kept} must be kept");
    }
    let attr_only = "fn a() {}\n#[cfg_attr(test, allow(dead_code))]\nmod real { fn b() {} }";
    assert_eq!(without_test_module(attr_only), attr_only);
}

#[test]
fn every_inline_cfg_test_module_form_in_the_tree_is_cut_and_not_test_items_are_kept() {
    let src = repo_root().join("packages/bee-rs/crates/bee/src");
    for rel in ["verbs/report.rs", "verbs/design_group.rs", "verbs/verdict/authority.rs"] {
        let text = std::fs::read_to_string(src.join(rel)).unwrap();
        assert!(text.contains("#[cfg(all(test, unix))]\nmod tests {"), "{rel} no longer has the all(test, unix) form this case pins");
        let kept = without_test_module(&text);
        assert!(!kept.contains("#[cfg(all(test, unix))]"), "{rel}: the all(test, unix) module stayed in the product text");
        assert!(kept.len() < text.len());
    }
    for rel in ["config_layers.rs", "herding/paseo.rs", "herding/paseo_state.rs", "onboard/util.rs", "verbs/skillstation_group.rs", "verbs/drivers/prepare.rs"] {
        let text = std::fs::read_to_string(src.join(rel)).unwrap();
        let in_file = text.matches("#[cfg(not(test))]").count();
        assert!(in_file > 0, "{rel} no longer has the not(test) form this case pins");
        assert_eq!(without_test_module(&text).matches("#[cfg(not(test))]").count(), in_file, "{rel}: a not(test) item was cut from the product text");
    }
}

#[test]
fn a_doubly_negated_test_predicate_is_cut_as_test_code() {
    assert_eq!(without_test_module("fn a() {}\n#[cfg(not(not(test)))]\nmod tests { fn b() {} }"), "fn a() {}\n");
    assert_eq!(without_test_module("fn a() {}\n#[cfg(not(any(unix, not(test))))]\nmod tests { fn b() {} }"), "fn a() {}\n");
}

#[test]
fn a_test_support_module_declared_under_cfg_any_test_is_not_product_text() {
    let decl = std::fs::read_to_string(repo_root().join("packages/bee-rs/crates/fleet/src/backend.rs")).unwrap();
    assert!(decl.contains("#[cfg(any(test, feature = \"test-support\"))]\npub mod fake;"));
    assert!(!product_text().contains("pub fn schedule_status("), "fleet/src/backend/fake.rs is test-support code and must not satisfy a signature");
}

#[test]
fn product_items_after_a_nested_test_module_stay_in_the_product_text() {
    let nested = "mod outer {\n    fn a() {}\n    #[cfg(test)]\n    mod tests { fn b() {} }\n}\nfn after() {}";
    assert!(product_text().contains("pub(crate) fn release_manifest_roots()"), "devtools/mod.rs items after its nested test module were cut");
    assert!(without_test_module(nested).contains("fn after() {}"));
}

#[test]
fn not_test_code_between_and_after_cut_test_modules_stays_in_the_product_text() {
    let text = "fn a() {}\n#[cfg(test)]\nmod t1 { fn b() {} }\n#[cfg(not(test))]\nmod real { fn c() {} }\n#[cfg(not(test))]\nfn d() {}\n#[cfg(all(test, unix))]\nmod t2 { mod inner { fn e() {} } }\nfn f() {}";
    assert_eq!(without_test_module(text), "fn a() {}\n\n#[cfg(not(test))]\nmod real { fn c() {} }\n#[cfg(not(test))]\nfn d() {}\n\nfn f() {}");
    assert_eq!(without_test_module("#[cfg(test)]\nmod t { const S: &str = \"}\"; const C: char = '{'; }\nfn g() {}"), "\nfn g() {}");
}

#[test]
fn a_test_module_cut_ends_at_its_own_closing_brace_past_comments_raw_strings_and_quote_chars() {
    let src = repo_root().join("packages/bee-rs/crates/bee/src");
    for rel in ["hooks/session_preamble/supervisor.rs", "devtools/prompts.rs", "onboard/hooks_wiring.rs", "hooks/session_role.rs"] {
        let text = std::fs::read_to_string(src.join(rel)).unwrap();
        assert!(text.contains("#[test]"), "{rel} no longer has the test module this case pins");
        assert_eq!(without_test_module(&text).matches("#[test]").count(), 0, "{rel}: part of its test module stayed in the product text");
    }
    for body in ["// a `}` in a comment", "const J: &str = r#\"a\\\"#;", "const Q: char = '\"';"] {
        let text = format!("#[cfg(test)]\nmod tests {{\n    {body}\n    fn b() {{}}\n}}\nfn after() {{}}");
        assert_eq!(without_test_module(&text), "\nfn after() {}", "{body}");
    }
}

#[test]
fn the_module_brace_matcher_skips_each_token_kind_that_can_hold_a_brace() {
    let cases = [
        "// a } in a line comment",
        "// a {{ in a line comment",
        "/* a } in a block comment */",
        "/* outer { /* nested } */ still } comment */",
        "const S: &str = \"a } in a string\";",
        "const S: &str = \"an escaped \\\" quote and a }\";",
        "const C: char = '}';",
        "const C: char = '{';",
        "const Q: char = '\"';",
        "const B: char = '\\'';",
        "const U: char = '\\u{7d}';",
        "const R: &str = r\"a } raw\";",
        "const R: &str = r#\"a \" and } raw\"#;",
        "const R: &str = r###\"a \"## and } raw\"###;",
        "const R: &str = r#\"a\\\"#;",
        "const R: &[u8] = br#\"a } bytes\"#;",
        "fn lifetime<'a>(x: &'a str) -> &'a str { x }",
        "const E: char = '\u{e9}'; const F: &str = \"}\";",
    ];
    for body in cases {
        let text = format!("#[cfg(test)]\nmod tests {{\n    {body}\n    fn b() {{}}\n}}\nfn after() {{}}");
        assert_eq!(without_test_module(&text), "\nfn after() {}", "{body}");
    }
    let text = "#[cfg(test)]\nmod tests {\n    fn b<'a>(x: &'a str) {}\n}\nfn after<'a>() {}";
    assert_eq!(without_test_module(text), "\nfn after<'a>() {}");
    let text = "#[cfg(test)]\nmod tests { const R: &str = r#\"} \"#; }\nfn after() {}";
    assert_eq!(without_test_module(text), "\nfn after() {}");
    let unterminated = "#[cfg(test)]\nmod tests { /* open";
    assert_eq!(without_test_module(unterminated), "");
}

fn assert_cut_ends_after_body(body: &str) {
    let text = format!("#[cfg(test)]\nmod tests {{\n    {body}\n    fn b() {{}}\n}}\nfn after() {{}}");
    assert_eq!(without_test_module(&text), "\nfn after() {}", "{body}");
}

#[test]
fn the_module_brace_matcher_skips_braces_in_doc_comments_byte_and_c_literals_and_spaced_escaped_quote_chars() {
    for body in [
        "/// a } in a doc comment",
        "/*! a } in an inner doc block */",
        "const T: &str = \"a \\\\\"; const U: &str = \"}\";",
        "const T: u8 = b'}';",
        "const T: &[u8] = b\"a } bytes\";",
        "const T: &str = r\"a \\\"; const U: char = '}';",
        "const T: &core::ffi::CStr = c\"a } cstr\";",
        "fn g() -> char { 'l: loop { break 'l '}'; } }",
        "const T: [char; 2] = ['\\'', '}'];",
        "const T: [u8; 2] = [b'\\'',b'}'];",
        "/* a { in a block */",
        "const T: &str = \"a { in a string\";",
        "const T: &str = r#\"a \" and { raw\"#;",
    ] {
        assert_cut_ends_after_body(body);
    }
}

#[test]
fn an_escaped_quote_char_followed_tightly_by_a_brace_char_does_not_move_the_cut() {
    for body in ["const T: [char; 2] = ['\\'','}'];", "fn h(c: char) -> bool { matches!(c, '\\''|'}') }", "const T: [char; 2] = ['\\'','{'];"] {
        assert_cut_ends_after_body(body);
    }
}

#[test]
fn a_brace_inside_a_c_raw_string_does_not_move_the_cut() {
    for body in ["const T: &core::ffi::CStr = cr#\"a\"}\"#;", "const T: &core::ffi::CStr = cr#\"a\"{\"#;"] {
        assert_cut_ends_after_body(body);
    }
}

#[test]
fn repeated_escaped_quotes_a_byte_escaped_quote_before_a_char_and_c_raw_strings_with_several_hashes_do_not_move_the_cut() {
    for body in [
        "const T: [char; 3] = ['\\'','\\'','}'];",
        "const T: (u8, char) = (b'\\'','}');",
        "const T: &core::ffi::CStr = cr##\"a\"#}\"##;",
        "const T: &core::ffi::CStr = cr##\"a\"}\"##;",
        "const T: [char; 3] = ['\\'','\\'','{'];",
        "const T: (u8, char) = (b'\\'','{');",
        "const T: &core::ffi::CStr = cr##\"a\"#{\"##;",
        "const T: &core::ffi::CStr = cr###\"a\"##\"#{\"###;",
    ] {
        assert_cut_ends_after_body(body);
    }
}

fn cut_at_rustfmt_closing_lines(text: &str) -> (String, usize) {
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let mut out = String::new();
    let mut cuts = 0;
    let mut k = 0;
    while k < lines.len() {
        let trimmed = lines[k].trim_start();
        let indent = &lines[k][..lines[k].len() - trimmed.len()];
        let predicate = trimmed.strip_prefix("#[cfg(").and_then(|r| r.trim_end().strip_suffix(")]"));
        if predicate.is_some_and(cfg_requires_test) {
            let mut m = k + 1;
            while m < lines.len() && lines[m].trim_start().starts_with("#[") {
                m += 1;
            }
            let header = lines.get(m).map(|l| l.trim_end()).unwrap_or("");
            let item = header.trim_start().trim_start_matches("pub(crate) ").trim_start_matches("pub(super) ").trim_start_matches("pub ");
            let close = format!("{indent}}}");
            let starts_item = |e: usize| match lines[e + 1..].iter().find(|l| !l.trim().is_empty()) {
                None => true,
                Some(next) => {
                    let rest = next.trim_start();
                    next.len() - rest.len() <= indent.len()
                        && ["}", "#", "//", "fn ", "pub", "mod ", "use ", "impl", "const ", "static ", "struct ", "enum ", "type ", "trait ", "macro_rules!", "async ", "unsafe "].iter().any(|p| rest.starts_with(p))
                }
            };
            let end = (m + 1..lines.len()).find(|&e| lines[e].trim_end() == close && starts_item(e));
            if let (true, Some(end)) = (item.starts_with("mod ") && header.ends_with('{'), end) {
                cuts += 1;
                out.push_str(indent);
                out.push_str(&lines[end][close.len()..]);
                k = end + 1;
                continue;
            }
        }
        out.push_str(lines[k]);
        k += 1;
    }
    (out, cuts)
}

#[test]
fn every_test_module_cut_in_the_tree_ends_at_the_closing_brace_at_its_own_indentation() {
    let mut stack = vec![repo_root().join("packages/bee-rs/crates")];
    let mut modules = 0;
    let mut wrong = Vec::new();
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                if path.file_name().is_some_and(|n| n != "target") {
                    stack.push(path);
                }
            } else if path.extension().is_some_and(|e| e == "rs") {
                let text = std::fs::read_to_string(&path).unwrap();
                let (expected, cuts) = cut_at_rustfmt_closing_lines(&text);
                modules += cuts;
                if without_test_module(&text) != expected {
                    wrong.push(path.display().to_string());
                }
            }
        }
    }
    assert!(modules >= 200, "expected at least 200 inline test modules in the crates, found {modules}");
    assert!(wrong.is_empty(), "the scan cut these files somewhere other than each test module's own closing brace: {wrong:?}");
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

const KINDS: &[&str] = &["signature", "behavioral", "doctrine", "unguarded"];

fn doctrine_problem(c: &Critical, tracked: &Option<Vec<String>>, read: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    let reference = c.doctrine_ref.as_deref()?;
    let quote = c.doctrine_quote.as_deref().unwrap_or("");
    let Some((path, line)) = reference.rsplit_once(':').and_then(|(p, l)| l.parse::<usize>().ok().map(|n| (p, n))) else {
        return Some(format!("{}: doctrine_ref {reference:?} is not <path>:<line>", c.file));
    };
    if quote.is_empty() {
        return Some(format!("{}: doctrine_quote is empty", c.file));
    }
    let listed = match tracked {
        Some(files) => files.iter().any(|t| t == path),
        None => read(path).is_some(),
    };
    if !listed {
        return Some(format!("{}: doctrine_ref path {path} is not a tracked file", c.file));
    }
    let Some(text) = read(path) else {
        return Some(format!("{}: cannot read {path}", c.file));
    };
    let lines: Vec<&str> = text.lines().collect();
    let lo = line.saturating_sub(6);
    let hi = (line + 5).min(lines.len());
    if lo >= hi || !lines[lo..hi].join("\n").contains(quote) {
        return Some(format!("{}: doctrine_quote {quote:?} is not verbatim within 5 lines of {reference}", c.file));
    }
    None
}

fn tracked_files() -> Option<Vec<String>> {
    let out = Command::new("git").args(["ls-files"]).current_dir(repo_root()).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).lines().map(str::to_string).collect())
}

fn read_in_repo(path: &str) -> Option<String> {
    std::fs::read_to_string(repo_root().join(path)).ok()
}

fn unguarded_reason_problem(c: &Critical) -> Option<String> {
    let reason = c.unguarded_reason.as_deref()?;
    (reason.split_whitespace().count() < 12).then(|| format!("{}: unguarded_reason has fewer than 12 words", c.file))
}

fn recurrence_template() -> Regex {
    Regex::new(r"pattern recurrence: \S+ observed in").unwrap()
}

#[test]
fn signature_kind_is_one_of_the_four_kinds_and_matches_its_fields() {
    let mut bad = Vec::new();
    for c in criticals() {
        let Some(kind) = c.kind.as_deref() else { continue };
        if !KINDS.contains(&kind) {
            bad.push(format!("{}: signature_kind {kind:?} is not one of {KINDS:?}", c.file));
        }
        if kind == "signature" && (c.signature.is_none() || c.sample.is_none() || c.source.is_none()) {
            bad.push(format!("{}: signature kind needs signature, signature_sample and signature_source", c.file));
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

#[test]
fn doctrine_patterns_quote_a_tracked_file_near_the_given_line() {
    let tracked = tracked_files();
    let bad: Vec<String> = criticals().iter().filter(|c| is_doctrine(c)).filter_map(|c| doctrine_problem(c, &tracked, &read_in_repo)).collect();
    assert!(bad.is_empty(), "{bad:#?}");
}

#[test]
fn unguarded_reasons_are_specific_and_long_enough() {
    let bad: Vec<String> = criticals().iter().filter_map(unguarded_reason_problem).collect();
    assert!(bad.is_empty(), "{bad:#?}");
}

#[test]
fn no_two_critical_patterns_share_reason_sample_or_quote() {
    let all = criticals();
    let mut seen: BTreeMap<(&str, String), &str> = BTreeMap::new();
    let mut shared = Vec::new();
    for c in &all {
        let texts = [("unguarded_reason", &c.unguarded_reason), ("signature_sample", &c.sample), ("doctrine_quote", &c.doctrine_quote)];
        for (field, value) in texts {
            let Some(value) = value.as_deref().map(str::trim).filter(|v| !v.is_empty()) else { continue };
            if let Some(first) = seen.insert((field, value.to_string()), &c.file) {
                shared.push(format!("{field} of {} repeats {first}", c.file));
            }
        }
    }
    assert!(shared.is_empty(), "{shared:#?}");
}

#[test]
fn no_critical_sample_has_the_recurrence_template_form() {
    let template = recurrence_template();
    assert!(template.is_match("pattern recurrence: some-slug observed in"));
    let bad: Vec<String> = criticals().iter().filter(|c| c.sample.as_deref().is_some_and(|s| template.is_match(s))).map(|c| c.file.clone()).collect();
    assert!(bad.is_empty(), "{bad:#?}");
}

fn synthetic(kind: &str) -> Critical {
    Critical {
        file: "synthetic.md".into(),
        id: "synthetic".into(),
        signature: None,
        sample: None,
        source: None,
        kind: Some(kind.into()),
        regression_test: None,
        doctrine_ref: None,
        doctrine_quote: None,
        unguarded_reason: None,
    }
}

#[test]
fn the_doctrine_and_reason_checks_refuse_bad_input() {
    let file = "one\ntwo\nthree\nfour\nfive\nsix\nseven\neight\nnine\nten\neleven\ntwelve\n".to_string();
    let read = |_: &str| Some(file.clone());
    let tracked = Some(vec!["AGENTS.md".to_string()]);
    let mut c = synthetic("doctrine");
    c.doctrine_ref = Some("AGENTS.md:6".into());
    c.doctrine_quote = Some("one".into());
    assert!(doctrine_problem(&c, &tracked, &read).is_none());
    c.doctrine_quote = Some("twelve".into());
    assert!(doctrine_problem(&c, &tracked, &read).is_some());
    c.doctrine_quote = Some("six".into());
    c.doctrine_ref = Some("other.md:6".into());
    assert!(doctrine_problem(&c, &tracked, &read).is_some());
    c.doctrine_ref = Some("AGENTS.md".into());
    assert!(doctrine_problem(&c, &tracked, &read).is_some());
    let mut u = synthetic("unguarded");
    u.unguarded_reason = Some("too short to say anything specific".into());
    assert!(unguarded_reason_problem(&u).is_some());
    u.unguarded_reason = Some("the failure lives in a human review habit and no repository text or runtime path shows it".into());
    assert!(unguarded_reason_problem(&u).is_none());
}

#[test]
fn doctrine_paths_fall_back_to_the_file_on_disk_when_git_lists_nothing() {
    let file = "one\ntwo\nthree\nfour\nfive\nsix\n".to_string();
    let mut c = synthetic("doctrine");
    c.doctrine_ref = Some("AGENTS.md:3".into());
    c.doctrine_quote = Some("three".into());
    let on_disk = |_: &str| Some(file.clone());
    let absent = |_: &str| None;
    assert!(doctrine_problem(&c, &None, &on_disk).is_none());
    assert!(doctrine_problem(&c, &None, &absent).is_some());
    assert!(doctrine_problem(&c, &Some(Vec::new()), &on_disk).is_some());
}

fn current_kind(c: &Critical) -> &str {
    match c.kind.as_deref() {
        Some(k) => k,
        None if c.signature.is_some() => "signature",
        None => "unguarded",
    }
}

fn review_rows() -> Vec<Vec<String>> {
    let text = std::fs::read_to_string(repo_root().join("docs/history/verify-results/reports/vr-6-review.md")).unwrap();
    text.lines()
        .filter(|l| l.starts_with("| 2026"))
        .map(|l| l.split('|').map(|c| c.trim().to_string()).collect())
        .collect()
}

#[test]
fn review_totals_match_the_frontmatter_kinds() {
    let all = criticals();
    let count = |kind: &str| all.iter().filter(|c| current_kind(c) == kind).count();
    let want = format!(
        "Totals: {} signature, {} behavioral, {} doctrine, {} unguarded ({} critical).",
        count("signature"),
        count("behavioral"),
        count("doctrine"),
        count("unguarded"),
        all.len()
    );
    let text = std::fs::read_to_string(repo_root().join("docs/history/verify-results/reports/vr-6-review.md")).unwrap();
    assert!(text.lines().any(|l| l == want), "vr-6-review.md has no line {want:?}");
    let rows = review_rows();
    assert_eq!(rows.len(), all.len(), "vr-6-review.md rows do not cover every critical pattern");
    for c in &all {
        let stem = c.file.trim_end_matches(".md");
        let row = rows.iter().find(|r| r[1] == stem).unwrap_or_else(|| panic!("{stem}: no row in vr-6-review.md"));
        assert_eq!(row[2], current_kind(c), "{stem}: review row kind differs from frontmatter");
    }
}

#[test]
fn review_unguarded_rows_carry_the_frontmatter_reason() {
    let rows = review_rows();
    for c in criticals().iter().filter(|c| is_declared_unguarded(c)) {
        let stem = c.file.trim_end_matches(".md");
        let row = rows.iter().find(|r| r[1] == stem).unwrap_or_else(|| panic!("{stem}: no row in vr-6-review.md"));
        let reason = c.unguarded_reason.clone().unwrap_or_default().replace('|', "/");
        assert_eq!(row[4], reason, "{stem}: review reason differs from frontmatter unguarded_reason");
        assert!(!row[4].contains("a design or process lesson"), "{stem}: template reason");
    }
}

#[test]
fn the_vr_30_reconciliation_names_the_current_kind_of_every_audited_pattern() {
    let text = std::fs::read_to_string(repo_root().join("docs/history/verify-results/reports/vr-30.md")).unwrap();
    let all = criticals();
    let tables = text.split("## Exceptions").next().unwrap();
    let mut audited = 0;
    for line in tables.lines().filter(|l| l.starts_with("| 2026")) {
        let cells: Vec<&str> = line.split('|').map(str::trim).collect();
        let stem = cells[1];
        let c = all.iter().find(|c| c.file.trim_end_matches(".md") == stem).unwrap_or_else(|| panic!("{stem}: not a critical pattern"));
        let kind = if cells.len() == 4 { cells[2] } else { cells[3] };
        assert_eq!(kind, current_kind(c), "{stem}: vr-30.md kind differs from frontmatter");
        audited += 1;
    }
    assert_eq!(audited, 60, "vr-30.md must name the 52 audited and the 8 added patterns");
}

#[test]
fn the_vr_30_exceptions_are_exactly_the_unguarded_patterns_with_their_reasons() {
    let text = std::fs::read_to_string(repo_root().join("docs/history/verify-results/reports/vr-30.md")).unwrap();
    let section = text.split("## Exceptions").nth(1).expect("vr-30.md has an Exceptions section");
    let section = section.split("\n## ").next().unwrap();
    let rows: Vec<Vec<String>> = section
        .lines()
        .filter(|l| l.starts_with("| 2026"))
        .map(|l| l.split('|').map(|c| c.trim().to_string()).collect())
        .collect();
    let all = criticals();
    let unguarded: Vec<&Critical> = all.iter().filter(|c| current_kind(c) == "unguarded").collect();
    let mut named: Vec<&str> = rows.iter().map(|r| r[1].as_str()).collect();
    named.sort_unstable();
    named.dedup();
    assert_eq!(named.len(), rows.len(), "vr-30.md names an exception twice");
    let mut want: Vec<&str> = unguarded.iter().map(|c| c.file.trim_end_matches(".md")).collect();
    want.sort_unstable();
    assert_eq!(named, want, "vr-30.md exceptions differ from the unguarded patterns in the frontmatter");
    for c in unguarded {
        let stem = c.file.trim_end_matches(".md");
        let row = rows.iter().find(|r| r[1] == stem).unwrap();
        assert_eq!(row[2], c.unguarded_reason.clone().unwrap_or_default().replace('|', "/"), "{stem}: vr-30.md reason differs from frontmatter");
    }
}

#[test]
fn two_distinct_release_on_red_events_count_two_and_a_near_miss_stays_untagged() {
    let tmp = tempfile::tempdir().unwrap();
    let root = dunce_free_canonical(tmp.path());
    std::fs::create_dir_all(root.join(".git")).unwrap();
    std::fs::create_dir_all(root.join(".bee").join("logs")).unwrap();
    std::fs::write(root.join(".bee").join("onboarding.json"), "{}\n").unwrap();
    copy_patterns(&root.join("docs").join("knowledge").join("patterns"));

    let template = release_on_red_sample();
    let first = template.replace("${HEAD_SHA:0:8}", "0af4ed9f");
    let second = template.replace("${HEAD_SHA:0:8}", "7c21b0d4");
    let rows = [
        ledger_line_with_id("2026-12-17T14:07:13.149Z", "release_on_red", "release", "0af4ed9fe001", &first, Some("evt-release-1")),
        ledger_line_with_id("2026-12-17T14:07:13.149Z", "release_on_red", "release", "0af4ed9fe001", &first, Some("evt-release-1")),
        ledger_line_with_id("2026-12-18T09:12:40.000Z", "release_on_red", "release", "7c21b0d4e002", &second, Some("evt-release-2")),
        ledger_line("2026-12-18T10:00:00.000Z", "release_check", "release", "dddddddddddd", "required CI is green on 7c21b0d4 — tagged v2.136.0"),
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
    assert_eq!(tagged[0]["count"], 2, "{report}");
    let none = groups.iter().find(|g| g["key"] == "(none)").expect("the near-miss row stays untagged");
    assert_eq!(none["count"], 1, "{report}");
    assert_eq!(groups.len(), 2, "{report}");
}

fn vr_41_rows() -> Vec<Vec<String>> {
    let text = std::fs::read_to_string(repo_root().join("docs/history/verify-results/reports/vr-41.md")).unwrap();
    text.lines()
        .filter(|l| l.starts_with("| 2026"))
        .map(|l| l.split('|').map(|c| c.trim().to_string()).collect())
        .collect()
}

fn audited_stems() -> Vec<String> {
    let text = std::fs::read_to_string(repo_root().join("docs/history/verify-results/reports/vr-30.md")).unwrap();
    let first = text.split("## The 8 added").next().unwrap();
    first.lines().filter(|l| l.starts_with("| 2026")).map(|l| l.split('|').nth(1).unwrap().trim().to_string()).collect()
}

fn pair_status(c: &Critical) -> &'static str {
    let has_signature = c.signature.is_some();
    let has_test = c.regression_test.as_deref().is_some_and(|t| !t.is_empty());
    match (has_signature, has_test) {
        (true, true) => "both",
        (true, false) => "signature only",
        (false, true) => "test only",
        (false, false) => "neither",
    }
}

#[test]
fn the_vr_41_table_matches_the_frontmatter() {
    let all = criticals();
    let rows = vr_41_rows();
    let stems = audited_stems();
    assert_eq!(stems.len(), 52, "vr-30.md must list the 52 audited patterns");
    let mut named: Vec<&str> = rows.iter().map(|r| r[1].as_str()).collect();
    named.sort_unstable();
    let mut want: Vec<&str> = stems.iter().map(String::as_str).collect();
    want.sort_unstable();
    assert_eq!(named, want, "vr-41.md must have exactly one row for each of the 52 audited patterns");
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for row in &rows {
        let c = all.iter().find(|c| c.file.trim_end_matches(".md") == row[1]).unwrap_or_else(|| panic!("{}: not a critical pattern", row[1]));
        let status = pair_status(c);
        assert_eq!(row[4], status, "{}: vr-41.md status differs from frontmatter", row[1]);
        let want_signature = if status.starts_with("signature") || status == "both" {
            format!("yes: `{}`", c.signature.clone().unwrap_or_default().replace('|', "/"))
        } else {
            "no".to_string()
        };
        assert_eq!(row[2], want_signature, "{}: vr-41.md signature cell differs from frontmatter", row[1]);
        let want_test = match c.regression_test.as_deref().filter(|t| !t.is_empty()) {
            Some(t) => format!("yes: `{t}`"),
            None => "no".to_string(),
        };
        assert_eq!(row[3], want_test, "{}: vr-41.md regression test cell differs from frontmatter", row[1]);
        if status != "both" {
            assert!(!row[5].is_empty() && row[5] != "-", "{}: a row that is not both needs its reason", row[1]);
            assert!(!row[6].is_empty() && row[6] != "-", "{}: a row that is not both needs a closing PRD ID or none", row[1]);
        }
        if is_declared_unguarded(c) {
            assert_eq!(row[5], c.unguarded_reason.clone().unwrap_or_default().replace('|', "/"), "{}: exception reason differs from frontmatter", row[1]);
            assert_ne!(status, "both", "{}: an exception is never counted as done", row[1]);
        }
        *counts.entry(status).or_default() += 1;
    }
    let count = |k: &str| counts.get(k).copied().unwrap_or(0);
    let text = std::fs::read_to_string(repo_root().join("docs/history/verify-results/reports/vr-41.md")).unwrap();
    let line = format!(
        "Both signature and regression test: {} of 52. Signature only: {}. Test only: {}. Neither: {}.",
        count("both"),
        count("signature only"),
        count("test only"),
        count("neither")
    );
    assert!(text.contains(&line), "vr-41.md has no count line starting {line:?}");
}

#[cfg(unix)]
#[test]
fn a_no_test_release_stops_at_its_checklist_and_authorization_before_any_tag() {
    let out = Command::new("bash")
        .arg(repo_root().join("scripts/tests/release-confirm-gate.sh"))
        .env_remove("BEE_DISPATCH_ID")
        .env("BASH_FUNC_gh%%", "() {  return 0\n}")
        .output()
        .expect("bash runs the release confirm gate script");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "stdout={stdout} stderr={}", String::from_utf8_lossy(&out.stderr));
    assert!(stdout.contains("All 3 release confirm gate paths verified successfully."), "{stdout}");
}

#[test]
fn the_bee03_table_has_one_object_per_audited_pattern_and_counts_done_only_with_both_and_both_replays() {
    let text = std::fs::read_to_string(repo_root().join("docs/history/verify-results/reports/bee03-table.json")).unwrap();
    let rows: Vec<serde_json::Value> = serde_json::from_str(&text).unwrap();
    let all = criticals();
    let mut want = audited_stems();
    want.sort_unstable();
    let mut named: Vec<String> = rows.iter().map(|r| r["stem"].as_str().unwrap().to_string()).collect();
    named.sort_unstable();
    assert_eq!(named, want, "bee03-table.json must hold exactly the 52 audited patterns");
    let open = ["duplicate_of", "retired", "not_reproducible", "needs_owner_decision"];
    for r in &rows {
        let stem = r["stem"].as_str().unwrap();
        let c = all.iter().find(|c| c.file.trim_end_matches(".md") == stem).unwrap_or_else(|| panic!("{stem}: not a critical pattern"));
        let status = r["status"].as_str().unwrap();
        let both = pair_status(c) == "both";
        assert_eq!(status == "done", both, "{stem}: done exactly when the frontmatter holds a signature and a regression test");
        assert_eq!(r["signature"].as_str().map(str::to_string), c.signature, "{stem}: signature differs from frontmatter");
        assert_eq!(r["regression_test"].as_str().map(str::to_string), c.regression_test.clone().filter(|t| !t.is_empty()), "{stem}: regression test differs from frontmatter");
        if status == "done" {
            assert_eq!(r["positive_replay"], true, "{stem}: positive replay");
            assert_eq!(r["negative_replay"], true, "{stem}: negative replay");
            let source = r["product_source"].as_str().unwrap_or_default();
            assert!(!source.is_empty(), "{stem}: product source");
            let source_file = source.rsplit_once(':').map_or(source, |(file, _)| file);
            assert!(!source_file.ends_with("tests.rs") && !source_file.contains("/tests/"), "{stem}: product source {source} names a test file");
            assert!(r["regression_test_path"].as_str().is_some_and(|s| !s.is_empty()), "{stem}: regression test path");
            let re = Regex::new(c.signature.as_deref().unwrap()).unwrap();
            assert!(re.is_match(c.sample.as_deref().unwrap()), "{stem}: positive replay no longer matches");
        } else {
            assert!(open.iter().any(|o| status.starts_with(o)), "{stem}: status {status} is not done or one of {open:?}");
            assert!(r["reason"].as_str().is_some_and(|s| !s.is_empty()), "{stem}: an open row needs its reason");
            assert!(r["evidence_path"].as_str().is_some_and(|s| !s.is_empty()), "{stem}: an open row needs its evidence path");
        }
    }
}

#[test]
fn every_named_regression_test_exists() {
    let tree = source_tree_text();
    let mut missing = Vec::new();
    for c in criticals() {
        if let Some(name) = c.regression_test.as_deref().filter(|t| !t.is_empty()) {
            if !tree.contains(&format!("fn {name}(")) {
                missing.push(format!("{}: regression_test {name} is not a fn in the bee source tree", c.file));
            }
        }
    }
    assert!(missing.is_empty(), "{missing:#?}");
}
