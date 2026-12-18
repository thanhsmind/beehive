// Split out of the single 4.4k-line verbs/knowledge.rs. Code unchanged; only module placement and item visibility moved.
//
// Moved verbatim out of the parent file's inline module, indentation
// and all: a moved inline module is the same child of the same parent,
// so no path changes, and the fixtures inside are raw strings whose
// leading whitespace is content.

// The parent module's own `use` block travels with the tests: they reach
// for names mod.rs no longer imports now that the code using them lives
// in sibling modules.
#![allow(unused_imports)]

use crate::jsjson;
use crate::registry::check_manifest_drift;
use crate::roots::{resolve_store_root_any as resolve_store_root, Roots};
use crate::state::read_config_raw;
use crate::verbs::{emit_no_root_error, emit_unsupported_root};
use crate::verbs::reservations::{js_trim, keys_known, parse_flags, FlagV, Flags};
use serde_json::{json, Map, Number, Value};
use std::collections::HashSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;
    use super::*;

    fn parse_ok(text: &str) -> Map<String, Value> {
        match parse_frontmatter(text) {
            Fm::Parsed { data, .. } => data,
            _ => panic!("expected parse"),
        }
    }

    #[test]
    fn frontmatter_round_trips_canonical_form() {
        let text = "---\ntype: bee.pattern\ntitle: \"A: colon title\"\ntags: [one, two]\nbee:\n  id: p-1\n  lifecycle: active\n  critical: true\n---\nbody\n";
        let (data, block, body) = match parse_frontmatter(text) {
            Fm::Parsed { data, block, body } => (data, block, body),
            _ => panic!("parse failed"),
        };
        assert_eq!(body, "body\n");
        assert_eq!(emit_frontmatter(&data).unwrap(), block);
        assert_eq!(data["title"], Value::String("A: colon title".into()));
        assert_eq!(data["bee"]["critical"], Value::Bool(true));
    }

    #[test]
    fn frontmatter_failures_match_node_codes() {
        match parse_frontmatter("---\ntitle 'x'\n---\n") {
            Fm::Failed { code, .. } => assert_eq!(code, "unrecognized_line"),
            _ => panic!("expected failure"),
        }
        match parse_frontmatter("---\ntitle: 'x'\n---\n") {
            Fm::Failed { code, .. } => assert_eq!(code, "single_quoted_string"),
            _ => panic!("expected failure"),
        }
        match parse_frontmatter("---\n\ntitle: x\n---\n") {
            Fm::Failed { code, line, .. } => {
                assert_eq!(code, "blank_line");
                assert_eq!(line, 2);
            }
            _ => panic!("expected failure"),
        }
        match parse_frontmatter("---\ntitle: x") {
            Fm::Failed { code, .. } => assert_eq!(code, "unclosed_frontmatter"),
            _ => panic!("expected failure"),
        }
        // CUTOVER: a lone-surrogate escape used to be NeedsNode (delegate).
        // It is now the ordinary undecodable-quoted-scalar finding.
        match parse_frontmatter("---\ntitle: \"\\ud800\"\n---\n") {
            Fm::Failed { code, .. } => assert_eq!(code, "bad_quoted_string"),
            _ => panic!("a lone surrogate must be a finding, not a delegation"),
        }
    }

    #[test]
    fn crlf_parses_but_block_keeps_bytes() {
        let text = "---\r\ntype: bee.pattern\r\n---\r\nbody";
        match parse_frontmatter(text) {
            Fm::Parsed { data, block, .. } => {
                assert_eq!(data["type"], Value::String("bee.pattern".into()));
                assert!(block.contains('\r'));
                assert_ne!(emit_frontmatter(&data).unwrap(), block); // not_canonical trigger
            }
            _ => panic!("expected parse"),
        }
    }

    #[test]
    fn iso_heading_calendar_check_matches_date_utc() {
        assert!(is_iso_date_heading("2026-02-28"));
        assert!(is_iso_date_heading("2024-02-29"));
        assert!(!is_iso_date_heading("2026-02-29"));
        assert!(!is_iso_date_heading("2026-13-01"));
        assert!(!is_iso_date_heading("0099-01-01")); // Date.UTC maps 0-99 to 1900+y
        assert!(is_iso_date_heading("2026-07-01T10:30"));
        assert!(is_iso_date_heading("2026-07-01 10:30:05.123Z"));
        assert!(is_iso_date_heading("2026-07-01T10:30:05+07:00"));
        assert!(!is_iso_date_heading("yesterday"));
    }

    #[test]
    fn bundle_check_and_index_render() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("docs").join("knowledge");
        std::fs::create_dir_all(dir.join("areas/billing")).unwrap();
        std::fs::write(
            dir.join("areas/billing/refunds.md"),
            "---\ntype: bee.pattern\ntitle: Refund flow\ndescription: How refunds settle\nbee:\n  id: pat-1\n  lifecycle: active\n  critical: true\n---\nRead when: a refund has to settle.\n\nBody here.\n",
        )
        .unwrap();
        std::fs::write(dir.join("notes.md"), "no frontmatter\n").unwrap();

        let report = check_bundle(&dir, false).unwrap();
        assert_eq!(report.files, 2);
        assert_eq!(report.concepts, 2);
        assert_eq!(report.okf_errors.len(), 1); // notes.md missing_frontmatter
        assert_eq!(report.okf_errors[0]["code"], "missing_frontmatter");
        assert!(report.warnings.is_empty());
        assert!(!report.ok);

        let files = compute_index_files(&dir).unwrap();
        // Dir-sort order: '' sorts first, so the root index leads the set.
        let rels: Vec<&str> = files.iter().map(|(r, _)| r.as_str()).collect();
        assert_eq!(rels, vec!["index.md", "areas/index.md", "areas/billing/index.md"]);
        let root = &files[0].1;
        assert!(root.starts_with("---\nokf_version: 0.1\n---\n<!--\n"));
        assert!(root.contains("## Critical patterns"));
        assert!(root.contains("- [Refund flow](areas/billing/refunds.md) — How refunds settle"));
        assert!(root.contains("- [areas/](areas/index.md) — 1 concept(s)"));
        // Non-root indexes carry no frontmatter.
        assert!(files[1].1.starts_with("<!--\n"));
    }

    /// knowledge.mjs foldEncoding + normalizeSubject, unit-level. Every row is
    /// an ENCODING difference that must NOT be able to buy a second authority
    /// for one subject, paired with the genuine-difference control.
    #[test]
    fn normalize_subject_is_a_skeleton_not_a_string() {
        // Case, punctuation and whitespace are not identity.
        assert_eq!(normalize_subject("Billing: Refunds!"), "billing refunds");
        assert_eq!(normalize_subject("  BILLING---refunds.  "), "billing refunds");
        // No letters or digits at all -> '' (the signal layer 2 refuses on).
        for empty in ["", "   ", "...", "-- //"] {
            assert_eq!(normalize_subject(empty), "", "{empty:?}");
        }

        // NFKC: fullwidth, ligature and math-alphanumeric forms all fold.
        assert_eq!(normalize_subject("\u{ff47}\u{ff41}\u{ff54}\u{ff45}\u{ff53}"), "gates");
        assert_eq!(normalize_subject("\u{fb01}le"), "file"); // ﬁ ligature
        assert_eq!(normalize_subject("\u{1d420}ates"), "gates"); // 𝐠 math bold
        assert_eq!(normalize_subject("\u{2460}"), "1"); // ① circled digit
        // NFD + \p{M} strip: diacritics are not identity, precomposed or not.
        assert_eq!(normalize_subject("caf\u{e9}"), "cafe");
        assert_eq!(normalize_subject("cafe\u{301}"), "cafe");
        assert_eq!(normalize_subject("N\u{c3}\u{a9}"), normalize_subject("N\u{c3}\u{a9}"));
        // Confusable fold: NFKC alone leaves these distinct forever.
        assert_eq!(normalize_subject("g\u{430}tes"), "gates"); // Cyrillic 'а'
        assert_eq!(normalize_subject("gat\u{435}s"), "gates"); // Cyrillic 'е'
        assert_eq!(normalize_subject("g\u{3b1}tes"), "gates"); // Greek 'α'
        assert_eq!(normalize_subject("\u{41a}ey"), "key"); // uppercase Cyrillic 'К'
        assert_eq!(normalize_subject("\u{451}poch"), "epoch"); // Cyrillic 'ё'
        // The fold is bounded: a letter with no ASCII look-alike survives, so
        // two genuinely different scripts are still two subjects.
        assert_ne!(normalize_subject("gates"), normalize_subject("шлюзы"));
        // …and a word-order paraphrase is a DIFFERENT subject, never folded
        // (the residual layer-1 cannot close, by design).
        assert_ne!(
            normalize_subject("refunds and reversals"),
            normalize_subject("reversals and refunds")
        );
    }

    /// The confusable table is transcribed by hand from the .mjs map, so it is
    /// pinned as a set: exactly the 25 Cyrillic + 17 Greek entries, no more.
    #[test]
    fn the_confusable_table_is_exactly_the_mjs_map() {
        assert_eq!(CONFUSABLE_FOLD.len(), 42);
        let mut seen: Vec<char> = CONFUSABLE_FOLD.iter().map(|(f, _)| *f).collect();
        let before = seen.len();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), before, "a duplicated key would silently shadow");
        for (from, to) in CONFUSABLE_FOLD {
            assert!(to.is_ascii(), "{from:?} folds to a non-ASCII target {to:?}");
            assert_eq!(from.to_lowercase().next(), Some(from), "{from:?} must be a lowercase key");
        }
    }

    #[test]
    fn bundle_target_normalization_matches_path_resolve_containment() {
        // An absolute dir whose components this platform can actually see:
        // on Linux "D:\\repo\\docs\\knowledge" is ONE opaque component, so
        // `../knowledge/y.md` escapes the base and the containment cases
        // below stop testing containment.
        #[cfg(windows)]
        let dir = Path::new("D:\\repo\\docs\\knowledge");
        #[cfg(not(windows))]
        let dir = Path::new("/repo/docs/knowledge");
        let norm = |t: &str| normalize_bundle_target(dir, t);
        assert_eq!(norm("areas/x.md").unwrap().unwrap(), "areas/x.md");
        assert_eq!(norm("a/./b/../c.md").unwrap().unwrap(), "a/c.md");
        assert_eq!(norm("../escape.md").unwrap(), None);
        // Climb out and re-enter — path.resolve calls this contained.
        assert_eq!(norm("../knowledge/y.md").unwrap().unwrap(), "y.md");
        assert_eq!(norm("../KNOWLEDGE/y.md").unwrap(), None); // case-sensitive prefix
        assert!(norm("/abs.md").is_err()); // rooted → delegate
        assert!(norm("C:/x.md").is_err()); // drive shape → delegate
    }

    #[test]
    fn relevance_tokens_stop_and_singularize() {
        let stops = stopwords();
        // "rows".length is 4, NOT > 4 — Node keeps it plural; "refunds" drops the s.
        assert_eq!(
            relevance_tokens("The refunds and Reversals of class rows!", &stops),
            vec!["refund", "reversal", "class", "rows"]
        );
        // <=2 chars and stopwords drop; 'ss' endings keep.
        assert_eq!(relevance_tokens("is at process", &stops), vec!["process"]);
    }

    #[test]
    fn js_number_conv_subset() {
        assert_eq!(js_number_conv("20000"), Some(20000.0));
        assert_eq!(js_number_conv("  1.5e3 "), Some(1500.0));
        assert_eq!(js_number_conv(".5"), Some(0.5));
        assert_eq!(js_number_conv(""), Some(0.0));
        assert_eq!(js_number_conv("0x10"), None); // JS-valid but delegated
        assert_eq!(js_number_conv("Infinity"), None);
        assert_eq!(js_number_conv("12px"), None);
    }

    #[test]
    fn context_manifest_orders_and_cuts() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("docs").join("knowledge");
        std::fs::create_dir_all(dir.join("tasks/w1")).unwrap();
        std::fs::write(
            dir.join("tasks/w1/item.md"),
            // required_context targets resolve against the BUNDLE root (D19).
            "---\ntype: bee.work-item\ntitle: Widget work\ndescription: widgets and gears\nbee:\n  id: w1\n  lifecycle: active\n  areas: [billing]\n  decisions: [\"0001\"]\n  required_context: [ctx.md]\n---\nwidgets gears assembly\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("tasks/w1/plan.md"),
            "---\ntype: bee.plan\ntitle: Plan\nbee:\n  id: w1-plan\n  lifecycle: active\n---\nplan body\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("ctx.md"),
            "---\ntype: bee.pattern\ntitle: Context doc\nbee:\n  id: ctx\n  lifecycle: active\n---\nctx body\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("crit.md"),
            "---\ntype: bee.pattern\ntitle: Widget gear lesson\ndescription: widgets gears\nbee:\n  id: crit\n  lifecycle: active\n  critical: true\n---\nwidgets gears everywhere\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("dec.md"),
            "---\ntype: bee.decision\ntitle: Billing decision\nbee:\n  id: dec\n  lifecycle: active\n  areas: [billing]\n---\ndecision body\n",
        )
        .unwrap();

        let manifest = match build_context_manifest(&dir, "w1", 20000.0, &json_raw("20000")) {
            ManifestOut::Built(m) => m,
            _ => panic!("expected manifest"),
        };
        let entries: Vec<String> = manifest["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["path"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(
            entries,
            vec![
                "docs/knowledge/tasks/w1/item.md",
                "docs/knowledge/tasks/w1/plan.md",
                "docs/knowledge/ctx.md",
                "docs/knowledge/crit.md",
                "docs/knowledge/dec.md",
            ]
        );
        assert_eq!(manifest["decisions"], serde_json::json!(["0001"]));
        assert_eq!(manifest["critical_total"], serde_json::json!(1));
        assert_eq!(manifest["floor"], serde_json::json!(["docs/knowledge/crit.md"]));
        let reasons: Vec<&str> = manifest["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["reason"].as_str().unwrap())
            .collect();
        assert_eq!(reasons[0], "work item");
        assert_eq!(reasons[1], "plan sibling in tasks/w1/");
        assert_eq!(reasons[2], "required_context depth 1 via tasks/w1/item.md");
        assert!(reasons[3].starts_with("critical pattern (relevance "));
        assert!(reasons[3].ends_with(", rank 1 of 1, floor)"));
        assert_eq!(reasons[4], "decision for area billing");

        // Zero budget still includes nothing — hard ceiling.
        let manifest0 = match build_context_manifest(&dir, "w1", 0.0, &json_raw("0")) {
            ManifestOut::Built(m) => m,
            _ => panic!("expected manifest"),
        };
        assert!(manifest0["entries"].as_array().unwrap().is_empty());
        assert_eq!(manifest0["truncated"].as_array().unwrap().len(), 5);

        // Unknown work id throws the typed error.
        match build_context_manifest(&dir, "nope", 100.0, &json_raw("100")) {
            ManifestOut::Thrown(msg) => assert!(msg.contains("unknown_work")),
            _ => panic!("expected thrown"),
        }

        // bad_budget quotes the RAW CLI string, JSON.stringify-style.
        match build_context_manifest(&dir, "w1", -5.0, &json_raw("-5")) {
            ManifestOut::Thrown(msg) => assert!(msg.contains("got \"-5\" (D27)")),
            _ => panic!("expected thrown"),
        }
    }

    fn json_raw(s: &str) -> Value {
        Value::String(s.to_string())
    }

    #[test]
    fn to_fixed6_matches_number_tofixed_shape() {
        assert_eq!(to_fixed6(0.05), 0.05);
        assert_eq!(to_fixed6(0.1234567), 0.123457);
        assert_eq!(to_fixed6(0.0), 0.0);
    }

    // ── knowledge promote ──────────────────────────────────────────────────

    #[test]
    fn compare_cell_ids_is_natural_order() {
        use std::cmp::Ordering::*;
        let mut ids = vec!["okf-10", "okf-9", "okf-1", "okf-2b", "okf-2a", "zz", "okf"];
        ids.sort_by(|a, b| compare_cell_ids(a, b));
        assert_eq!(ids, vec!["okf", "okf-1", "okf-2a", "okf-2b", "okf-9", "okf-10", "zz"]);
        assert_eq!(compare_cell_ids("a1", "a1"), Equal);
        assert_eq!(compare_cell_ids("a01", "a1"), Equal); // Number('01') === 1
        assert_eq!(compare_cell_ids("a", "a1"), Less);    // shorter split runs out
        assert_eq!(compare_cell_ids("a1", "a"), Greater);
    }

    #[test]
    fn one_line_collapses_whitespace_and_caps() {
        assert_eq!(one_line("  a\n\tb   c  ", 0), "a b c");
        assert_eq!(one_line("", 0), "");
        assert_eq!(one_line("abcdef", 4), "abc\u{2026}");
        assert_eq!(one_line("abcd", 4), "abcd"); // exactly at the limit
        assert_eq!(strip_one_trailing_newline("x\n"), "x");
        assert_eq!(strip_one_trailing_newline("x\n\n"), "x\n");
    }

    #[test]
    fn deviation_text_handles_both_recorded_shapes() {
        assert_eq!(deviation_text(&json!("plain")), "plain");
        assert_eq!(
            deviation_text(&json!({"type": "scope", "description": "why"})),
            "scope: why"
        );
        assert_eq!(deviation_text(&json!({"description": "why"})), "why");
        assert_eq!(deviation_text(&json!({"note": "x"})), r#"{"note":"x"}"#);
        assert_eq!(deviation_text(&json!(["a"])), r#"["a"]"#);
        assert_eq!(deviation_text(&json!(7)), "7");
    }

    #[test]
    fn verify_summary_prefers_the_recorded_keys() {
        let ev = |raw: &str| verify_summary(&json!({"verification_evidence": raw}));
        assert_eq!(ev("").unwrap(), "");
        assert_eq!(ev("   ").unwrap(), "");
        assert_eq!(ev(r#"{"summary":"s","verify_tail":"t"}"#).unwrap(), "t"); // key order fixed
        assert_eq!(ev(r#"{"evidence":"e"}"#).unwrap(), "e");
        assert_eq!(ev(r#"{"other":"x"}"#).unwrap(), r#"{"other":"x"}"#);
        assert_eq!(ev("just text  here").unwrap(), "just text here");
        assert_eq!(verify_summary(&json!({})).unwrap(), "");
        // CUTOVER: JSON-looking text this CLI cannot parse used to delegate
        // ("only V8 knows which branch ran"). With one parser left, the catch
        // branch IS the answer — the raw text, one-lined.
        assert_eq!(ev(r#"{"a":"\ud800"}"#).unwrap(), r#"{"a":"\ud800"}"#);
        assert_eq!(ev("{not json").unwrap(), "{not json");
    }

    #[test]
    fn iso_date_and_touches_subject() {
        assert_eq!(iso_date(Some(&json!("2024-06-02T10:00:00Z"))).as_deref(), Some("2024-06-02"));
        assert_eq!(iso_date(Some(&json!("2024-06-02"))).as_deref(), Some("2024-06-02"));
        assert_eq!(iso_date(Some(&json!("2024-6-2"))), None);
        assert_eq!(iso_date(Some(&json!(20240602))), None);
        assert_eq!(iso_date(None), None);
        assert!(touches_subject("src/cli/main.rs", "src/cli"));
        assert!(touches_subject("src/cli", "src/cli/main.rs"));
        assert!(touches_subject("a", "a"));
        assert!(!touches_subject("src/clix/main.rs", "src/cli"));
    }

    #[test]
    fn the_bundle_walk_lists_nothing_under_a_top_level_work_directory() {
        let tmp = tempfile::tempdir().unwrap();
        let put = |rel: &str| {
            let file = tmp.path().join(rel);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, "---\ntype: bee.area\n---\nx\n").unwrap();
        };
        put("areas/a.md");
        put("work/f1/delivery.md");
        put("areas/work/kept.md");
        assert_eq!(
            list_bundle_markdown(tmp.path()).unwrap(),
            vec!["areas/a.md".to_string(), "areas/work/kept.md".to_string()]
        );
    }

    #[test]
    fn promotion_mines_capped_traces_and_proposes_without_writing() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let kn = root.join("docs").join("knowledge");
        std::fs::create_dir_all(kn.join("items")).unwrap();
        std::fs::create_dir_all(kn.join("areas")).unwrap();
        std::fs::write(
            kn.join("items").join("w1.md"),
            "---\ntype: bee.work-item\ntitle: Widget work\ndescription: does widgets\ntags: [alpha]\nbee:\n  id: w1\n  lifecycle: active\n  areas: [cli]\n  lane: small\n---\n\n# Widget work\n",
        )
        .unwrap();
        std::fs::write(
            kn.join("areas").join("cli.md"),
            "---\ntype: bee.area\ntitle: CLI\ndescription: the cli\nbee:\n  id: a-cli\n  lifecycle: active\n  areas: [cli]\n  sources: [\"src/cli\"]\n---\n\n# CLI\n",
        )
        .unwrap();
        let cells = root.join(".bee").join("cells");
        std::fs::create_dir_all(cells.join("archive")).unwrap();
        std::fs::write(
            cells.join("w1-10.json"),
            r#"{"id":"w1-10","feature":"w1","status":"capped","title":"tenth","verify":"cargo test","trace":{"behavior_change":true,"outcome":"did   the  thing","files_changed":["src/cli/main.rs","other.rs"],"deviations":["dev one",{"type":"scope","description":"dev two"},"  "],"attempts":[{"failure_signature":"boom"}],"capped_at":"2024-06-02T10:00:00.000Z","verification_evidence":"{\"verify_tail\":\"green\"}"}}"#,
        )
        .unwrap();
        std::fs::write(
            cells.join("w1-9.json"),
            r#"{"id":"w1-9","feature":"w1","status":"capped","title":"ninth","verify":"npm test","behavior_change":true,"trace":{"files_changed":["src/store/x.rs"],"capped_at":"2024-06-01T00:00:00.000Z"}}"#,
        )
        .unwrap();
        std::fs::write(
            cells.join("w1-3.json"),
            r#"{"id":"w1-3","feature":"w1","status":"open","title":"open cell"}"#,
        )
        .unwrap();
        std::fs::write(
            cells.join("archive").join("w1-99.json"),
            r#"{"id":"w1-99","feature":"w1","status":"capped","title":"archived"}"#,
        )
        .unwrap();

        let Some(Promo::Ok(p)) = build_promotion(root, &kn, "w1") else {
            panic!("expected a proposal")
        };
        // Natural id order; the archive subdir and the open cell never appear.
        let ids: Vec<&str> = p["cells"].as_array().unwrap().iter().map(|c| c["id"].as_str().unwrap()).collect();
        assert_eq!(ids, vec!["w1-9", "w1-10"]);
        assert_eq!(p["writes"], json!([]));
        assert_eq!(p["work_item"], "items/w1.md");
        assert!(p.get("delivery").is_none());
        // trace.outcome wins over the title; the fallback is the title.
        assert_eq!(p["cells"][1]["outcome"], "did   the  thing");
        assert_eq!(p["cells"][0]["outcome"], "ninth");
        assert_eq!(p["cells"][1]["verify_summary"], "green");
        // behavior_change: trace.true, and the cell-level fallback.
        assert_eq!(p["cells"][0]["behavior_change"], true);
        let text = promote_text(&p);
        assert!(!text.contains("DELIVERY"));
        assert!(!text.contains("delivery draft"));
        assert!(text.contains("(b) AREA UPDATES"));
        assert!(text.contains("(c) PATTERN CANDIDATES"));

        // Area bullets: only the behavior_change cell whose files touch the
        // area subjects (src/cli via the area concept's sources).
        let areas = p["area_updates"].as_array().unwrap();
        assert_eq!(areas.len(), 1);
        assert_eq!(areas[0]["area"], "cli");
        assert_eq!(
            areas[0]["subjects"],
            json!(["docs/knowledge/areas/cli.md", "docs/knowledge/items/w1.md", "src/cli"])
        );
        assert_eq!(areas[0]["bullets"].as_array().unwrap().len(), 1);
        assert_eq!(areas[0]["bullets"][0]["files"], json!(["src/cli/main.rs"]));
        // The work item's own bee.areas is a non-empty source: the ledger
        // is never consulted, and the output says so.
        assert_eq!(p["areas_source"]["kind"], "work_item");

        // Pattern candidates: only cells carrying a deviation or a signature.
        let cands = p["pattern_candidates"].as_array().unwrap();
        assert_eq!(cands.len(), 1);
        assert_eq!(cands[0]["cell"], "w1-10");
        assert_eq!(cands[0]["repo_path"], "docs/knowledge/patterns/w1-w1-10-pitfall.md");
        assert_eq!(
            cands[0]["evidence"],
            json!([
                {"kind": "deviation", "text": "dev one"},
                {"kind": "deviation", "text": "scope: dev two"},
                {"kind": "failure_signature", "text": "boom"},
            ])
        );
        assert!(cands[0]["content"].as_str().unwrap().contains("polarity: pitfall"));

        // Nothing was written anywhere under docs/knowledge/.
        assert!(!kn.join("work").exists());
        assert!(!kn.join("patterns").exists());

        // Typed refusals.
        assert!(matches!(
            build_promotion(root, &kn, "   "),
            Some(Promo::Thrown(m)) if m == "knowledge promote: missing_work — --work <id> is required (D38)."
        ));
        assert!(matches!(
            build_promotion(root, &kn, "nope"),
            Some(Promo::Thrown(m)) if m.starts_with("knowledge promote: unknown_work — no bee.work-item concept")
        ));
    }

    /// D1/D38: neither a bee.work-item concept nor a docs/history/<work>/
    /// file exists — the refusal text and its (D38) tag survive resolve_anchor
    /// byte for byte, unchanged from before this feature.
    #[test]
    fn promotion_unknown_work_message_is_unchanged() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let kn = root.join("docs").join("knowledge");
        std::fs::create_dir_all(&kn).unwrap();
        assert!(matches!(
            build_promotion(root, &kn, "ghost"),
            Some(Promo::Thrown(m)) if m == "knowledge promote: unknown_work — no bee.work-item concept in docs/knowledge/ carries bee.id \"ghost\" (D38)."
        ));
    }

    /// D1: a feature with no bee.work-item concept but a docs/history/<slug>/
    /// CONTEXT.md still proposes off its capped cell traces — the anchor
    /// stands in for the work-item concept the rest of build_promotion reads.
    #[test]
    fn promotion_resolves_a_history_anchor_when_no_work_item_concept_exists() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let kn = root.join("docs").join("knowledge");
        std::fs::create_dir_all(&kn).unwrap();
        std::fs::create_dir_all(root.join("docs").join("history").join("hist-1")).unwrap();
        std::fs::write(
            root.join("docs").join("history").join("hist-1").join("CONTEXT.md"),
            "# Hist One Context\n\nBody.\n",
        )
        .unwrap();
        let cells = root.join(".bee").join("cells");
        std::fs::create_dir_all(&cells).unwrap();
        std::fs::write(
            cells.join("hist-1-1.json"),
            r#"{"id":"hist-1-1","feature":"hist-1","status":"capped","title":"first","verify":"cargo test","trace":{"behavior_change":true,"outcome":"did the thing","files_changed":["src/a.rs"],"capped_at":"2024-06-02T10:00:00.000Z"}}"#,
        )
        .unwrap();

        let Some(Promo::Ok(p)) = build_promotion(root, &kn, "hist-1") else {
            panic!("expected a proposal off the history anchor")
        };
        assert_eq!(p["writes"], json!([]));
        assert_eq!(p["anchor"]["kind"], "history");
        assert_eq!(p["anchor"]["paths"], json!(["docs/history/hist-1/CONTEXT.md"]));
        assert_eq!(p["work_item"], "docs/history/hist-1/CONTEXT.md");
        // The canonical proposed save path — a PROPOSAL only; D5 holds, nothing
        // under docs/knowledge/ is ever created, moved, or deleted here.
        assert!(p.get("delivery").is_none());
        let ids: Vec<&str> =
            p["cells"].as_array().unwrap().iter().map(|c| c["id"].as_str().unwrap()).collect();
        assert_eq!(ids, vec!["hist-1-1"]);
        assert!(!kn.join("work").exists());

        // Empty bee.areas keeps its existing D19 render, unchanged, and the
        // text names the anchor on its own line. No scribing-runs.jsonl
        // exists in this fixture either, so reach two's ledger fallback also
        // yields nothing — areas_source is null, and the render is untouched.
        assert_eq!(p["areas_source"], Value::Null);
        let text = promote_text(&p);
        assert!(text.contains(
            "None: the work item declares no bee.areas, so there is no area to sync (D19)."
        ));
        assert!(text.contains("anchor: history — docs/history/hist-1/CONTEXT.md"));
    }

    /// D34ccf18d: neither a bee.work-item concept nor a docs/history/<slug>/
    /// file exists, but the feature's most recent .bee/logs/scribing-runs.jsonl
    /// entry does (a small/tiny-lane feature logs its scoping synthesis as a
    /// decision instead of a docs/history/ artifact) — the ledger arm resolves
    /// in its place, and the same reach-two area fallback the history arm
    /// already exercises still supplies the area list from that same stamp.
    #[test]
    fn promotion_resolves_a_ledger_anchor_when_no_work_item_or_history_exists() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let kn = root.join("docs").join("knowledge");
        std::fs::create_dir_all(&kn).unwrap();
        std::fs::create_dir_all(root.join(".bee").join("logs")).unwrap();
        std::fs::write(
            root.join(".bee").join("logs").join("scribing-runs.jsonl"),
            "{\"ts\":\"2026-08-05T07:00:30.067Z\",\"feature\":\"led-1\",\"areas\":[\"okf-profile\"]}\n",
        )
        .unwrap();
        std::fs::create_dir_all(root.join(".bee").join("lanes")).unwrap();
        std::fs::write(
            root.join(".bee").join("lanes").join("led-1.json"),
            r#"{"schema_version":"1.0","feature":"led-1","mode":"small","phase":"compounding","approved_gates":{"context":false,"shape":true,"execution":true,"review":false},"summary":"","next_action":"Merge wt/led-1, then close the feature.","created_at":"2026-08-05T06:32:21.769Z","last_scribing_run":{"feature":"led-1","date":"2026-08-05","at":"2026-08-05T07:00:30.067Z","areas_synced":["okf-profile"],"next_action":"Merge wt/led-1, then close the feature."}}"#,
        )
        .unwrap();
        let cells = root.join(".bee").join("cells");
        std::fs::create_dir_all(&cells).unwrap();
        std::fs::write(
            cells.join("led-1-1.json"),
            r#"{"id":"led-1-1","feature":"led-1","status":"capped","title":"first","verify":"cargo test","trace":{"behavior_change":true,"outcome":"did the ledger thing","files_changed":["src/a.rs"],"capped_at":"2026-08-05T07:00:00.000Z"}}"#,
        )
        .unwrap();

        let Some(Promo::Ok(p)) = build_promotion(root, &kn, "led-1") else {
            panic!("expected a proposal off the ledger anchor")
        };
        assert_eq!(p["writes"], json!([]));
        assert_eq!(p["anchor"]["kind"], "ledger");
        assert_eq!(
            p["anchor"]["paths"],
            json!([".bee/logs/scribing-runs.jsonl", ".bee/lanes/led-1.json"])
        );
        assert_eq!(p["work_item"], ".bee/logs/scribing-runs.jsonl + .bee/lanes/led-1.json");
        assert!(p.get("delivery").is_none());
        assert!(!kn.join("work").exists());

        // Same reach-two fallback the history arm already exercises: the
        // ledger anchor carries no bee.areas of its own, so the feature's
        // own scribing-ledger stamp supplies the area list, named in both
        // the JSON and the render.
        assert_eq!(p["areas_source"]["kind"], "scribing_ledger");
        assert_eq!(p["areas_source"]["ts"], "2026-08-05T07:00:30.067Z");
        let areas = p["area_updates"].as_array().unwrap();
        assert_eq!(areas.len(), 1);
        assert_eq!(areas[0]["area"], "okf-profile");
        let text = promote_text(&p);
        assert!(text.contains("anchor: ledger — .bee/logs/scribing-runs.jsonl, .bee/lanes/led-1.json"));
    }

    /// U5: this session's own repro — a feature bound the moment
    /// `bee state bind` writes its `.bee/lanes/<feature>.json` record
    /// resolves an anchor even with NO scribing-runs.jsonl entry (no
    /// scribing run has happened yet) and no docs/history/<feature>/ file.
    /// Before this widening, `resolve_anchor` returned None here — a bound
    /// feature fell all the way through to the caller's recency fallback.
    #[test]
    fn resolve_anchor_widens_the_ledger_arm_to_a_bare_lane_record_alone() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        std::fs::create_dir_all(root.join(".bee").join("lanes")).unwrap();
        std::fs::write(
            root.join(".bee").join("lanes").join("bare-1.json"),
            r#"{"schema_version":"1.0","feature":"bare-1","mode":"small","phase":"shaping","approved_gates":{"context":false,"shape":false,"execution":false,"review":false},"summary":"","created_at":"2026-08-10T00:00:00.000Z"}"#,
        )
        .unwrap();

        let concepts: Vec<Concept> = Vec::new();
        let anchor = resolve_anchor(&concepts, root, "bare-1")
            .expect("a bare lane record alone must resolve an anchor (U5)");
        assert_eq!(anchor.kind(), "ledger");
        assert_eq!(anchor.paths(), vec![".bee/lanes/bare-1.json".to_string()]);
    }

    /// U5: a docs/history/<feature>/ file that is neither CONTEXT.md nor
    /// plan.md (so the History arm above never looked for it) still counts
    /// as SOMETHING on disk for the feature — the ledger arm's third
    /// widened signal.
    #[test]
    fn resolve_anchor_widens_the_ledger_arm_to_any_docs_history_file() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        std::fs::create_dir_all(root.join("docs").join("history").join("other-1")).unwrap();
        std::fs::write(
            root.join("docs").join("history").join("other-1").join("notes.md"),
            "a differently named artifact, not CONTEXT.md or plan.md\n",
        )
        .unwrap();

        let concepts: Vec<Concept> = Vec::new();
        let anchor = resolve_anchor(&concepts, root, "other-1")
            .expect("any docs/history/<work>/ file must resolve an anchor (U5)");
        assert_eq!(anchor.kind(), "ledger");
        assert_eq!(anchor.paths(), vec!["docs/history/other-1/notes.md".to_string()]);
    }

    /// backlog-anchor D1 (a98e27c2): neither a work-item concept, a
    /// docs/history/<work>/ file, nor any ledger-arm signal exists, but a
    /// folded `.bee/backlog.jsonl` PBI row whose id whole-matches `work`
    /// does — the fourth and last arm fires: `meta` is the row's title,
    /// `body` its cos, `kind()` "backlog", `paths()` the store file alone.
    #[test]
    fn resolve_anchor_resolves_a_backlog_row_when_no_other_arm_exists() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        std::fs::create_dir_all(root.join(".bee")).unwrap();
        std::fs::write(
            root.join(".bee").join("backlog.jsonl"),
            "{\"kind\":\"pbi\",\"event\":\"add\",\"id\":\"bl-1\",\"title\":\"Backlog Row Title\",\"cos\":\"cos text\",\"status\":\"proposed\"}\n",
        )
        .unwrap();

        let concepts: Vec<Concept> = Vec::new();
        let anchor = resolve_anchor(&concepts, root, "bl-1")
            .expect("a matching backlog row alone must resolve an anchor (D1)");
        assert_eq!(anchor.kind(), "backlog");
        assert_eq!(anchor.paths(), vec![".bee/backlog.jsonl".to_string()]);
        match &anchor {
            Anchor::Backlog { meta, body, .. } => {
                assert_eq!(meta, "Backlog Row Title");
                assert_eq!(body, "cos text");
            }
            other => panic!("expected the backlog arm, got kind {}", other.kind()),
        }
    }

    /// backlog-anchor D1: arm priority stays WorkItem > History > Ledger >
    /// Backlog — a present ledger signal (here, a bare lane record, U5)
    /// still wins over a backlog row that ALSO matches the same work id,
    /// since the backlog row is the thinnest text and the last resort.
    #[test]
    fn ledger_anchor_still_wins_over_a_present_backlog_row() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        std::fs::create_dir_all(root.join(".bee").join("lanes")).unwrap();
        std::fs::write(
            root.join(".bee").join("lanes").join("bl-2.json"),
            r#"{"schema_version":"1.0","feature":"bl-2","mode":"small","phase":"shaping","approved_gates":{"context":false,"shape":false,"execution":false,"review":false},"summary":"","created_at":"2026-08-10T00:00:00.000Z"}"#,
        )
        .unwrap();
        std::fs::write(
            root.join(".bee").join("backlog.jsonl"),
            "{\"kind\":\"pbi\",\"event\":\"add\",\"id\":\"bl-2\",\"title\":\"Backlog Row Title\",\"cos\":\"cos text\",\"status\":\"proposed\"}\n",
        )
        .unwrap();

        let concepts: Vec<Concept> = Vec::new();
        let anchor = resolve_anchor(&concepts, root, "bl-2")
            .expect("a present ledger signal must resolve an anchor");
        assert_eq!(anchor.kind(), "ledger");
    }

    /// backlog-anchor D1: a backlog.jsonl row for a DIFFERENT work id does
    /// not resolve an anchor for an unrelated one — unknown_work still
    /// refuses exactly as before this arm existed.
    #[test]
    fn unknown_work_still_refuses_with_an_unrelated_backlog_row_present() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        std::fs::create_dir_all(root.join(".bee")).unwrap();
        std::fs::write(
            root.join(".bee").join("backlog.jsonl"),
            "{\"kind\":\"pbi\",\"event\":\"add\",\"id\":\"bl-3\",\"title\":\"Backlog Row Title\",\"cos\":\"cos text\",\"status\":\"proposed\"}\n",
        )
        .unwrap();

        let concepts: Vec<Concept> = Vec::new();
        assert!(resolve_anchor(&concepts, root, "ghost").is_none());
    }

    /// D34ccf18d keeps its place as the LAST arm: a docs/history/ file for
    /// the feature wins over its own scribing-ledger entry, and a
    /// bee.work-item concept wins over both.
    #[test]
    fn history_and_work_item_anchors_still_win_over_a_present_ledger_entry() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let kn = root.join("docs").join("knowledge");
        std::fs::create_dir_all(&kn).unwrap();
        std::fs::create_dir_all(root.join(".bee").join("logs")).unwrap();
        std::fs::write(
            root.join(".bee").join("logs").join("scribing-runs.jsonl"),
            "{\"ts\":\"2026-08-05T07:00:30.067Z\",\"feature\":\"prec-1\",\"areas\":[\"okf-profile\"]}\n",
        )
        .unwrap();
        std::fs::create_dir_all(root.join("docs").join("history").join("prec-1")).unwrap();
        std::fs::write(
            root.join("docs").join("history").join("prec-1").join("CONTEXT.md"),
            "# Precedence Context\n\nBody.\n",
        )
        .unwrap();

        let Some(Promo::Ok(p)) = build_promotion(root, &kn, "prec-1") else {
            panic!("expected a proposal off the history anchor, not the ledger")
        };
        assert_eq!(p["anchor"]["kind"], "history");

        // A work item, once present, wins over both fallbacks.
        std::fs::create_dir_all(kn.join("tasks")).unwrap();
        std::fs::write(
            kn.join("tasks").join("prec-1.md"),
            "---\ntype: bee.work-item\ntitle: Precedence work\ndescription: wins over both fallbacks\ntags: []\nbee:\n  id: prec-1\n  lifecycle: active\n---\n\n# Precedence work\n",
        )
        .unwrap();
        let Some(Promo::Ok(p2)) = build_promotion(root, &kn, "prec-1") else {
            panic!("expected a proposal off the work item")
        };
        assert_eq!(p2["anchor"]["kind"], "work-item");
    }

    /// Reach one: a feature whose cells already retired is no longer
    /// invisible to promote — `.bee/cells/archive/<feature>/*.json` is mined
    /// alongside the live store, deduped by id with the live copy winning,
    /// and each mined cell's trace_path names wherever it actually lives.
    #[test]
    fn promotion_mines_archived_cells_and_dedups_the_live_copy() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let kn = root.join("docs").join("knowledge");
        std::fs::create_dir_all(kn.join("tasks")).unwrap();
        std::fs::write(
            kn.join("tasks").join("w2.md"),
            "---\ntype: bee.work-item\ntitle: Archived work\ndescription: a retired feature\ntags: []\nbee:\n  id: w2\n  lifecycle: active\n---\n\n# Archived work\n",
        )
        .unwrap();
        let cells = root.join(".bee").join("cells");
        let archive = cells.join("archive").join("w2");
        std::fs::create_dir_all(&archive).unwrap();
        // Archived-only cell: no live copy exists for w2-1 at all.
        std::fs::write(
            archive.join("w2-1.json"),
            r#"{"id":"w2-1","feature":"w2","status":"capped","title":"first","verify":"cargo test","trace":{"outcome":"did the archived thing","capped_at":"2024-06-01T00:00:00.000Z"}}"#,
        )
        .unwrap();
        // w2-2 exists BOTH live and archived, with different outcomes — the
        // live copy must win, and only once.
        std::fs::create_dir_all(&cells).unwrap();
        std::fs::write(
            cells.join("w2-2.json"),
            r#"{"id":"w2-2","feature":"w2","status":"capped","title":"second","verify":"cargo test","trace":{"outcome":"live version","capped_at":"2024-06-02T00:00:00.000Z"}}"#,
        )
        .unwrap();
        std::fs::write(
            archive.join("w2-2.json"),
            r#"{"id":"w2-2","feature":"w2","status":"capped","title":"second","verify":"cargo test","trace":{"outcome":"stale archived version","capped_at":"2024-06-02T00:00:00.000Z"}}"#,
        )
        .unwrap();

        let Some(Promo::Ok(p)) = build_promotion(root, &kn, "w2") else {
            panic!("expected a proposal");
        };
        let cells_out = p["cells"].as_array().unwrap();
        let ids: Vec<&str> = cells_out.iter().map(|c| c["id"].as_str().unwrap()).collect();
        // Deduped: w2-2 appears exactly once, not twice.
        assert_eq!(ids, vec!["w2-1", "w2-2"]);
        // Archived-only cell names its real archive location.
        assert_eq!(cells_out[0]["trace_path"], ".bee/cells/archive/w2/w2-1.json");
        // The live copy wins over the archived duplicate — both the outcome
        // text and the trace_path prove it came from the live store.
        assert_eq!(cells_out[1]["outcome"], "live version");
        assert_eq!(cells_out[1]["trace_path"], ".bee/cells/w2-2.json");
    }

    /// frd-1 mining proof: `cells cap/finish --deviation "<one line>"` writes
    /// through the REAL cap path (`crate::verbs::cells::cap_cell_from_flags`,
    /// handlers_close.rs) rather than a hand-authored trace fixture, and the
    /// line it wrote is what `build_promotion`'s pattern-candidate mining
    /// (`capped_cell_from_file` reading `trace.deviations`, this file's own
    /// "pattern candidates" section) surfaces — the loop the WHY names as
    /// broken end to end, not just the write half or the read half alone.
    #[test]
    fn deviation_flag_written_by_cap_reaches_pattern_candidate_mining() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let kn = root.join("docs").join("knowledge");
        std::fs::create_dir_all(kn.join("tasks")).unwrap();
        std::fs::write(
            kn.join("tasks").join("frd-mine.md"),
            "---\ntype: bee.work-item\ntitle: frd-1 mining\ndescription: proves --deviation reaches promote\ntags: []\nbee:\n  id: frd-mine\n  lifecycle: active\n---\n\n# frd-1 mining\n",
        )
        .unwrap();
        let cells = root.join(".bee").join("cells");
        std::fs::create_dir_all(&cells).unwrap();
        std::fs::write(
            cells.join("frd-mine-1.json"),
            r#"{"id":"frd-mine-1","feature":"frd-mine","title":"t","action":"a","verify":"echo ok","lane":"tiny","status":"claimed","deps":[],"files":[],"trace":{}}"#,
        )
        .unwrap();

        // `--deviations-file` line first, then the new `--deviation` line —
        // both land in `trace.deviations`, in that order.
        let flags = crate::verbs::cells::CapFlags {
            id: "frd-mine-1".to_string(),
            outcome: None,
            friction: None,
            files_changed: Vec::new(),
            deviations: vec![json!("dev-file-line")],
            deviation: Some("  dev-flag-line  ".to_string()),
            override_reason: String::new(),
            mistake: None,
            fix_at: None,
            no_mistakes: false,
            knowledge_used: None,
            knowledge_wrong: None,
            no_knowledge_used: false,
            principle_used: None,
            no_principle_used: false,
            session_flag: None,
            force_ownership: false,
            commit_pending: None,
            inline_reason: None,
            // D8 (docs/history/test-doctrine/CONTEXT.md): --report is now
            // required on every cap path — this fixture is not exercising
            // the --report contract itself, so it just needs SOME valid
            // proof string.
            report: Some(
                r#"{"outcome":"o","commit":"c","files":[],"tests":"echo ok — green:unit — fixture","deviations":[]}"#
                    .to_string(),
            ),
            sync_ack: None,
            from_job: None,
            proof_result: None,
            proof_reason: None,
        };
        // decision 13ce1858 (test-cadence-boundary D1): `cap_cell_from_flags`
        // dropped its `test_root` parameter with the per-cap test run.
        crate::verbs::cells::cap_cell_from_flags(root, &flags, false)
            .expect("cap through --deviation must succeed");

        let Some(Promo::Ok(p)) = build_promotion(root, &kn, "frd-mine") else {
            panic!("expected a proposal");
        };
        let cands = p["pattern_candidates"].as_array().unwrap();
        assert_eq!(cands.len(), 1, "the capped cell's two deviation lines mine one candidate");
        assert_eq!(cands[0]["cell"], "frd-mine-1");
        assert_eq!(
            cands[0]["evidence"],
            json!([
                {"kind": "deviation", "text": "dev-file-line"},
                {"kind": "deviation", "text": "dev-flag-line"},
            ]),
            "both the file line and the --deviation flag's (trimmed) line reach mining"
        );
    }

    /// Reach two: when the resolved work item declares no bee.areas — a
    /// history anchor never carries one — the feature's most recent
    /// .bee/logs/scribing-runs.jsonl entry supplies the area list instead,
    /// and the output names that source (and its timestamp).
    #[test]
    fn promotion_derives_areas_from_the_scribing_ledger_when_the_work_item_has_none() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let kn = root.join("docs").join("knowledge");
        std::fs::create_dir_all(kn.join("areas")).unwrap();
        std::fs::write(
            kn.join("areas").join("widgets.md"),
            "---\ntype: bee.area\ntitle: Widgets\ndescription: the widgets area\nbee:\n  id: a-widgets\n  lifecycle: active\n  areas: [widgets]\n  sources: [\"src/widgets\"]\n---\n\n# Widgets\n",
        )
        .unwrap();
        std::fs::create_dir_all(root.join("docs").join("history").join("hist-2")).unwrap();
        std::fs::write(
            root.join("docs").join("history").join("hist-2").join("CONTEXT.md"),
            "# Hist Two Context\n\nBody.\n",
        )
        .unwrap();
        let cells = root.join(".bee").join("cells");
        std::fs::create_dir_all(&cells).unwrap();
        std::fs::write(
            cells.join("hist-2-1.json"),
            r#"{"id":"hist-2-1","feature":"hist-2","status":"capped","title":"first","verify":"cargo test","trace":{"behavior_change":true,"outcome":"shipped widgets","files_changed":["src/widgets/a.rs"],"capped_at":"2024-06-02T10:00:00.000Z"}}"#,
        )
        .unwrap();
        std::fs::create_dir_all(root.join(".bee").join("logs")).unwrap();
        std::fs::write(
            root.join(".bee").join("logs").join("scribing-runs.jsonl"),
            "{\"ts\":\"2024-05-01T00:00:00.000Z\",\"feature\":\"hist-2\",\"areas\":[\"stale\"]}\n\
             {\"ts\":\"2024-06-03T00:00:00.000Z\",\"feature\":\"hist-2\",\"areas\":[\"widgets\"]}\n",
        )
        .unwrap();

        let Some(Promo::Ok(p)) = build_promotion(root, &kn, "hist-2") else {
            panic!("expected a proposal");
        };
        // The MOST RECENT entry wins, not the first or the stale one.
        assert_eq!(p["areas_source"]["kind"], "scribing_ledger");
        assert_eq!(p["areas_source"]["ts"], "2024-06-03T00:00:00.000Z");
        let areas = p["area_updates"].as_array().unwrap();
        assert_eq!(areas.len(), 1);
        assert_eq!(areas[0]["area"], "widgets");
        assert_eq!(areas[0]["bullets"].as_array().unwrap().len(), 1);

        // The text render names the source and the timestamp.
        let text = promote_text(&p);
        assert!(text.contains("areas: from the scribing stamp for \"hist-2\""));
        assert!(text.contains("2024-06-03T00:00:00.000Z"));
    }

    /// Decision b032be35: a scribing-ledger area list carries no per-file
    /// evidence — the area concepts' `bee.sources` are prose citations and
    /// doc anchors, never code paths in practice, so `touches_subject`
    /// structurally never matches and every area stayed at 0 bullets. When
    /// `areas_source.kind == "scribing_ledger"`, every capped
    /// `behavior_change` cell of the feature is attributed to EVERY stamped
    /// area instead — the stamp already asserts that this feature's work
    /// synced these areas. A cell with `behavior_change: false` is still
    /// excluded, and each bullet's `files` cites the cell's full
    /// `files_changed`, unfiltered by subject.
    #[test]
    fn promotion_attributes_every_capped_cell_to_every_scribing_ledger_area() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let kn = root.join("docs").join("knowledge");
        std::fs::create_dir_all(kn.join("areas")).unwrap();
        // bee.sources is a prose citation, not a code path — it will never
        // match any file under touches_subject, reproducing the real defect.
        std::fs::write(
            kn.join("areas").join("widgets.md"),
            "---\ntype: bee.area\ntitle: Widgets\ndescription: the widgets area\nbee:\n  id: a-widgets\n  lifecycle: active\n  areas: [widgets]\n  sources: [\"docs/specs/widgets.md#B5\"]\n---\n\n# Widgets\n",
        )
        .unwrap();
        std::fs::write(
            kn.join("areas").join("gizmos.md"),
            "---\ntype: bee.area\ntitle: Gizmos\ndescription: the gizmos area\nbee:\n  id: a-gizmos\n  lifecycle: active\n  areas: [gizmos]\n  sources: [\"See the gizmos spec\"]\n---\n\n# Gizmos\n",
        )
        .unwrap();
        std::fs::create_dir_all(root.join("docs").join("history").join("hist-3")).unwrap();
        std::fs::write(
            root.join("docs").join("history").join("hist-3").join("CONTEXT.md"),
            "# Hist Three Context\n\nBody.\n",
        )
        .unwrap();
        let cells = root.join(".bee").join("cells");
        std::fs::create_dir_all(&cells).unwrap();
        std::fs::write(
            cells.join("hist-3-1.json"),
            r#"{"id":"hist-3-1","feature":"hist-3","status":"capped","title":"first","verify":"cargo test","trace":{"behavior_change":true,"outcome":"shipped the first change","files_changed":["src/a.rs"],"capped_at":"2024-06-02T10:00:00.000Z"}}"#,
        )
        .unwrap();
        std::fs::write(
            cells.join("hist-3-2.json"),
            r#"{"id":"hist-3-2","feature":"hist-3","status":"capped","title":"second","verify":"cargo test","trace":{"behavior_change":true,"outcome":"shipped the second change","files_changed":["src/b.rs"],"capped_at":"2024-06-03T00:00:00.000Z"}}"#,
        )
        .unwrap();
        // Not a behavior_change cell — must stay excluded from every area.
        std::fs::write(
            cells.join("hist-3-3.json"),
            r#"{"id":"hist-3-3","feature":"hist-3","status":"capped","title":"third","verify":"cargo test","trace":{"behavior_change":false,"outcome":"housekeeping only","files_changed":["src/c.rs"],"capped_at":"2024-06-04T00:00:00.000Z"}}"#,
        )
        .unwrap();
        std::fs::create_dir_all(root.join(".bee").join("logs")).unwrap();
        std::fs::write(
            root.join(".bee").join("logs").join("scribing-runs.jsonl"),
            "{\"ts\":\"2024-06-05T00:00:00.000Z\",\"feature\":\"hist-3\",\"areas\":[\"widgets\",\"gizmos\"]}\n",
        )
        .unwrap();

        let Some(Promo::Ok(p)) = build_promotion(root, &kn, "hist-3") else {
            panic!("expected a proposal");
        };
        assert_eq!(p["areas_source"]["kind"], "scribing_ledger");
        let areas = p["area_updates"].as_array().unwrap();
        assert_eq!(areas.len(), 2);
        for area in areas {
            let bullets = area["bullets"].as_array().unwrap();
            // Every capped behavior_change cell reaches every stamped area —
            // not the 0 bullets the file-based match produced before the fix.
            assert_eq!(bullets.len(), 2);
            let ids: Vec<&str> = bullets.iter().map(|b| b["cell"].as_str().unwrap()).collect();
            assert_eq!(ids, vec!["hist-3-1", "hist-3-2"]);
            // The excluded, non-behavior_change cell never appears.
            assert!(!ids.contains(&"hist-3-3"));
            // Unfiltered by subject: the full files_changed list is cited.
            assert_eq!(bullets[0]["files"], json!(["src/a.rs"]));
            assert_eq!(bullets[1]["files"], json!(["src/b.rs"]));
        }

        // The render distinguishes this feature-grain attribution from the
        // per-file "touched ..." wording the work-item source still uses.
        let text = promote_text(&p);
        assert!(text.contains("feature-wide sync per the scribing stamp"));
        assert!(!text.contains("(no capped behavior_change cell touched this area's subjects)"));
        assert!(!text.contains(" — touched "));
    }

    // ═══ R5: fixture builders ══════════════════════════════════════════════
    //
    // Node oracle: tests/test_knowledge.mjs makeRepo / writeBundleFile /
    // conceptText (l.60–108). Fixtures are authored THROUGH `emit_frontmatter`
    // — D12 makes the emitter the subset's source of truth — so every fixture
    // is canonical by construction and `not_canonical` can only fire where a
    // test bends the bytes on purpose.

    fn bundle() -> (tempfile::TempDir, PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("docs").join("knowledge");
        std::fs::create_dir_all(dir.join("areas").join("demo-area")).unwrap();
        (tmp, dir)
    }

    fn write_bundle_file(dir: &Path, rel: &str, text: &str) {
        let abs = join_rel(dir, rel);
        std::fs::create_dir_all(abs.parent().unwrap()).unwrap();
        std::fs::write(abs, text).unwrap();
    }

    struct Cx {
        ty: &'static str,
        title: String,
        description: Option<String>,
        id: String,
        lifecycle: &'static str,
        tags: Vec<String>,
        areas: Vec<String>,
        bee_extra: Vec<(&'static str, Value)>,
        body: String,
    }

    impl Cx {
        fn new(id: &str) -> Self {
            Cx {
                ty: "bee.pattern",
                title: "A demo pattern".into(),
                description: Some("A canonical fixture concept".into()),
                id: id.into(),
                lifecycle: "active",
                tags: vec!["demo".into()],
                areas: vec!["demo-area".into()],
                bee_extra: Vec::new(),
                body: "Read when: a fixture concept is checked.\n\nBody.".into(),
            }
        }
        fn ty(mut self, t: &'static str) -> Self {
            self.ty = t;
            self
        }
        fn title(mut self, t: &str) -> Self {
            self.title = t.into();
            self
        }
        fn description(mut self, d: &str) -> Self {
            self.description = Some(d.into());
            self
        }
        fn no_description(mut self) -> Self {
            self.description = None;
            self
        }
        fn lifecycle(mut self, l: &'static str) -> Self {
            self.lifecycle = l;
            self
        }
        fn tags(mut self, t: &[&str]) -> Self {
            self.tags = t.iter().map(|s| (*s).to_string()).collect();
            self
        }
        fn areas(mut self, a: &[&str]) -> Self {
            self.areas = a.iter().map(|s| (*s).to_string()).collect();
            self
        }
        fn body(mut self, b: &str) -> Self {
            self.body = b.into();
            self
        }
        fn bee(mut self, key: &'static str, value: Value) -> Self {
            self.bee_extra.push((key, value));
            self
        }
        fn critical(self) -> Self {
            self.bee("critical", json!(true))
        }

        fn text(&self) -> String {
            let mut data = Map::new();
            data.insert("type".into(), json!(self.ty));
            data.insert("title".into(), json!(self.title));
            if let Some(d) = &self.description {
                data.insert("description".into(), json!(d));
            }
            data.insert("tags".into(), json!(self.tags));
            data.insert("timestamp".into(), json!("2026-07-22"));
            let mut bee = Map::new();
            bee.insert("id".into(), json!(self.id));
            bee.insert("lifecycle".into(), json!(self.lifecycle));
            bee.insert("areas".into(), json!(self.areas));
            bee.insert("required_context".into(), json!([]));
            bee.insert("decisions".into(), json!([]));
            bee.insert("sources".into(), json!([]));
            for (k, v) in &self.bee_extra {
                bee.insert((*k).to_string(), v.clone());
            }
            data.insert("bee".into(), Value::Object(bee));
            format!("{}\n# {}\n\n{}\n", emit_frontmatter(&data).unwrap(), self.title, self.body)
        }
    }

    fn put(dir: &Path, rel: &str, c: Cx) {
        write_bundle_file(dir, rel, &c.text());
    }

    fn codes(list: &[Value]) -> Vec<&str> {
        list.iter().map(|f| f["code"].as_str().unwrap()).collect()
    }

    fn of_code<'a>(list: &'a [Value], code: &str) -> Vec<&'a Value> {
        list.iter().filter(|f| f["code"] == code).collect()
    }

    fn msg(f: &Value) -> &str {
        f["message"].as_str().unwrap()
    }

    // ═══ profile WARNINGS (D4) ═════════════════════════════════════════════

    /// Node: 'profile warning: type outside the D18 nine warns, does not
    /// error, exits ok un-strict' (test_knowledge.mjs l.271).
    #[test]
    fn unknown_type_warns_without_erroring_and_a_profile_type_stays_silent() {
        let (_tmp, dir) = bundle();
        put(&dir, "patterns/guide.md", Cx::new("guide-1").ty("bee.guide"));
        put(&dir, "patterns/known.md", Cx::new("known-1")); // control: bee.pattern is in the nine
        let report = check_bundle(&dir, false).unwrap();
        assert!(
            report.okf_errors.is_empty(),
            "an unknown type is a SHOULD, never an OKF error: {:?}",
            codes(&report.okf_errors)
        );
        let warns = of_code(&report.warnings, "unknown_type");
        assert_eq!(warns.len(), 1, "only the off-vocabulary file may warn: {:?}", report.warnings);
        assert_eq!(warns[0]["file"], "patterns/guide.md");
        assert!(msg(warns[0]).contains("bee.guide"), "the offending type must flow into the message: {}", msg(warns[0]));
        assert!(report.ok, "warnings alone must not fail un-strict");
    }

    /// Node: 'profile warning: missing profile-required field (D10: never
    /// invented, warned by name)' (l.281). The nested `bee.id`/`bee.lifecycle`
    /// paths exercise readPath's object walk, which the flat cases cannot.
    #[test]
    fn missing_profile_field_warns_by_name_and_a_complete_concept_stays_silent() {
        let (_tmp, dir) = bundle();
        put(&dir, "patterns/complete.md", Cx::new("complete")); // control: all four present
        put(&dir, "patterns/undescribed.md", Cx::new("undescribed").no_description());
        // No `bee:` map at all — readPath stops mid-walk on both nested keys.
        write_bundle_file(
            &dir,
            "patterns/nobee.md",
            "---\ntype: bee.pattern\ntitle: No bee map\ndescription: Has no bee map\n---\nBody.\n",
        );
        let report = check_bundle(&dir, false).unwrap();
        assert!(report.okf_errors.is_empty(), "a missing profile field is never an OKF error: {:?}", codes(&report.okf_errors));
        let warns = of_code(&report.warnings, "missing_profile_field");
        // Walk order: files path-sorted, keys in PROFILE_REQUIRED order.
        let got: Vec<(&str, &str)> = warns.iter().map(|w| (w["file"].as_str().unwrap(), msg(w))).collect();
        assert_eq!(got.len(), 3, "exactly the three absent fields may warn: {:?}", report.warnings);
        assert_eq!(got[0].0, "patterns/nobee.md");
        assert!(got[0].1.contains("\"bee.id\""), "{}", got[0].1);
        assert_eq!(got[1].0, "patterns/nobee.md");
        assert!(got[1].1.contains("\"bee.lifecycle\""), "{}", got[1].1);
        assert_eq!(got[2].0, "patterns/undescribed.md");
        assert!(got[2].1.contains("\"description\""), "{}", got[2].1);
        assert!(report.ok, "a missing profile field is a warning, green un-strict");
    }

    #[test]
    fn writing_warnings_name_only_the_breaking_file() {
        let (tmp, dir) = bundle();
        let root = tmp.path();
        std::fs::create_dir_all(root.join("src/widgets")).unwrap();
        std::fs::write(root.join("src/widgets/render.rs"), "pub fn render() {}\n").unwrap();

        put(
            &dir,
            "patterns/compliant.md",
            Cx::new("compliant")
                .bee("anchors", json!(["src/widgets/render.rs"]))
                .body("Read when: you add a warning code to knowledge check.\n\nKeep it short."),
        );
        put(&dir, "patterns/no-read-when.md", Cx::new("no-read-when").body("No opening line here.\n\nJust prose."));
        put(
            &dir,
            "patterns/dir-anchor.md",
            Cx::new("dir-anchor")
                .bee("anchors", json!(["src/widgets/", "src/widgets", "src/widgets/render.rs"]))
                .body("Read when: an anchor grades suspect on every commit.\n\nAnchors name files."),
        );
        put(
            &dir,
            "patterns/long.md",
            Cx::new("long")
                .body(&format!("Read when: a concept grows past its budget.\n\n{}", "One line of prose.\n".repeat(320))),
        );

        let report = check_bundle(&dir, false).unwrap();
        assert!(report.okf_errors.is_empty(), "a writing rule is never an OKF error: {:?}", report.okf_errors);
        assert!(
            report.profile_errors.is_empty(),
            "a writing rule is never a profile error: {:?}",
            report.profile_errors
        );
        assert!(report.ok, "warnings alone must not fail un-strict");
        assert!(!check_bundle(&dir, true).unwrap().ok, "--strict promotes them, as it promotes every warning");

        let files_of = |code: &str| -> Vec<String> {
            of_code(&report.warnings, code).iter().map(|f| f["file"].as_str().unwrap().to_string()).collect()
        };
        assert_eq!(files_of("missing_read_when"), vec!["patterns/no-read-when.md".to_string()], "{:?}", report.warnings);
        assert_eq!(
            files_of("directory_anchor"),
            vec!["patterns/dir-anchor.md".to_string(), "patterns/dir-anchor.md".to_string()],
            "one finding per directory anchor, and the file anchor beside them stays silent: {:?}",
            report.warnings
        );
        assert_eq!(files_of("long_concept"), vec!["patterns/long.md".to_string()], "{:?}", report.warnings);

        let compliant = ["missing_read_when", "directory_anchor", "long_concept"]
            .iter()
            .filter(|code| files_of(code).iter().any(|f| f == "patterns/compliant.md"))
            .collect::<Vec<_>>();
        assert!(compliant.is_empty(), "the compliant concept must draw none of the three: {compliant:?}");

        let long = of_code(&report.warnings, "long_concept");
        assert!(msg(long[0]).contains("300"), "the limit must be named: {}", msg(long[0]));
        let dir_anchor = of_code(&report.warnings, "directory_anchor");
        assert!(dir_anchor.iter().all(|f| msg(f).contains("src/widgets")), "{:?}", dir_anchor);
    }

    /// Node: 'profile warning: dangling required_context path; a resolving
    /// path stays silent' (l.290).
    #[test]
    fn dangling_required_context_warns_only_for_the_unresolvable_target() {
        let (_tmp, dir) = bundle();
        put(
            &dir,
            "areas/demo/overview.md",
            Cx::new("demo-overview")
                .ty("bee.area")
                .bee("owns.code", json!(["areas/demo/overview.md"])),
        );
        put(
            &dir,
            "patterns/linked.md",
            Cx::new("linked").bee(
                "required_context",
                // one resolving target (the control) + one ghost
                json!(["areas/demo/overview.md", "areas/ghost/nothing.md"]),
            ),
        );
        let report = check_bundle(&dir, false).unwrap();
        let dangling = of_code(&report.warnings, "dangling_required_context");
        assert_eq!(dangling.len(), 1, "only the ghost path may warn: {:?}", report.warnings);
        assert_eq!(dangling[0]["file"], "patterns/linked.md");
        assert!(
            msg(dangling[0]).contains("areas/ghost/nothing.md"),
            "the unresolved target must be named: {}",
            msg(dangling[0])
        );
        assert!(report.ok);
    }

    /// U2: a `bee.sources` entry naming a repo-relative path that no longer
    /// exists on disk warns by name; a resolving path, a URL, and free-text
    /// prose all stay silent. Files live under the REPO root (`tmp.path()`),
    /// never the bundle dir — sources cite code, not bundle-relative targets.
    #[test]
    fn dangling_source_warns_only_for_the_unresolvable_repo_path() {
        let (tmp, dir) = bundle();
        let root = tmp.path();
        std::fs::create_dir_all(root.join("src/cli")).unwrap();
        std::fs::write(root.join("src/cli/main.rs"), "fn main() {}\n").unwrap();
        put(
            &dir,
            "patterns/linked.md",
            Cx::new("linked").bee(
                "sources",
                json!([
                    "src/cli/main.rs",                        // resolves — the control
                    "src/cli/ghost.rs",                        // repo-relative, deleted/moved
                    "src/cli/main.rs (see the entrypoint)",     // path prefix + free text — resolves
                    "docs/specs/widgets.md#B5",                 // fragment stripped; still dangling
                    "https://example.com/src/cli/ghost.rs",     // URL scheme — never a path
                    "git@example.com:org/repo.git",             // ssh remote — never a path
                    "See the gizmos spec",                      // prose — no path token at all
                ]),
            ),
        );
        let report = check_bundle(&dir, false).unwrap();
        let dangling = of_code(&report.warnings, "dangling_source");
        assert_eq!(
            dangling.len(),
            2,
            "only the two unresolvable repo paths may warn: {:?}",
            report.warnings
        );
        assert!(dangling.iter().all(|f| f["file"] == "patterns/linked.md"));
        assert!(dangling.iter().any(|f| msg(f).contains("src/cli/ghost.rs")), "{:?}", report.warnings);
        assert!(dangling.iter().any(|f| msg(f).contains("docs/specs/widgets.md")), "{:?}", report.warnings);
        assert!(report.ok, "a warning alone must not fail un-strict");
        assert!(!check_bundle(&dir, true).unwrap().ok, "--strict flips a dangling source to failing");

        // Control: every source resolving (or reading as a URL/prose) stays silent.
        let (_tmp2, clean_dir) = bundle();
        put(&clean_dir, "patterns/clean.md", Cx::new("clean").bee("sources", json!(["See the gizmos spec"])));
        let clean = check_bundle(&clean_dir, false).unwrap();
        assert!(of_code(&clean.warnings, "dangling_source").is_empty(), "{:?}", clean.warnings);
        assert!(clean.ok);
    }

    fn git_in(root: &Path, args: &[&str]) {
        let out = std::process::Command::new("git").args(args).current_dir(root).output().unwrap();
        assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    }

    fn git_root_with(files: &[&str], ignore: &str) -> (tempfile::TempDir, PathBuf) {
        let (tmp, dir) = bundle();
        let root = tmp.path();
        git_in(root, &["init", "-q"]);
        std::fs::write(root.join(".gitignore"), ignore).unwrap();
        for f in files {
            let abs = root.join(f);
            std::fs::create_dir_all(abs.parent().unwrap()).unwrap();
            std::fs::write(abs, "x\n").unwrap();
        }
        (tmp, dir)
    }

    #[test]
    fn dangling_source_gitignored_existing_file_is_dangling_in_a_git_root() {
        let (tmp, dir) = git_root_with(&[".bee/bin/bee", "scripts/install.sh"], ".bee/\n");
        git_in(tmp.path(), &["add", "-A"]);
        put(
            &dir,
            "patterns/linked.md",
            Cx::new("linked").bee("sources", json!([".bee/bin/bee", "scripts/install.sh"])),
        );
        let report = check_bundle(&dir, false).unwrap();
        let dangling = of_code(&report.warnings, "dangling_source");
        assert_eq!(dangling.len(), 1, "{:?}", report.warnings);
        assert!(msg(dangling[0]).contains(".bee/bin/bee"), "{:?}", report.warnings);
    }

    #[test]
    fn dangling_source_tracked_file_and_tracked_directory_prefix_are_present() {
        let (tmp, dir) = git_root_with(&["scripts/install.sh", "src/cli/main.rs"], "");
        git_in(tmp.path(), &["add", "-A"]);
        put(
            &dir,
            "patterns/linked.md",
            Cx::new("linked").bee("sources", json!(["scripts/install.sh", "src/cli/"])),
        );
        let report = check_bundle(&dir, false).unwrap();
        assert!(of_code(&report.warnings, "dangling_source").is_empty(), "{:?}", report.warnings);
    }

    #[test]
    fn dangling_source_non_git_root_keeps_the_exists_rule() {
        let (tmp, dir) = bundle();
        std::fs::create_dir_all(tmp.path().join(".bee/bin")).unwrap();
        std::fs::write(tmp.path().join(".bee/bin/bee"), "x\n").unwrap();
        put(&dir, "patterns/linked.md", Cx::new("linked").bee("sources", json!([".bee/bin/bee"])));
        let report = check_bundle(&dir, false).unwrap();
        assert!(of_code(&report.warnings, "dangling_source").is_empty(), "{:?}", report.warnings);
    }

    #[test]
    fn dangling_required_context_gitignored_existing_file_is_dangling_in_a_git_root() {
        let (tmp, dir) = git_root_with(&["notes/kept.md", "notes/local.md"], "notes/local.md\n");
        git_in(tmp.path(), &["add", "-A"]);
        put(
            &dir,
            "patterns/linked.md",
            Cx::new("linked").bee("required_context", json!(["notes/kept.md", "notes/local.md"])),
        );
        let report = check_bundle(&dir, false).unwrap();
        let dangling = of_code(&report.warnings, "dangling_required_context");
        assert_eq!(dangling.len(), 1, "{:?}", report.warnings);
        assert!(msg(dangling[0]).contains("notes/local.md"), "{:?}", report.warnings);
    }

    #[test]
    fn dangling_required_context_non_git_root_keeps_the_exists_rule() {
        let (tmp, dir) = bundle();
        std::fs::create_dir_all(tmp.path().join("notes")).unwrap();
        std::fs::write(tmp.path().join("notes/kept.md"), "x\n").unwrap();
        put(
            &dir,
            "patterns/linked.md",
            Cx::new("linked").bee("required_context", json!(["notes/kept.md", "notes/ghost.md"])),
        );
        let report = check_bundle(&dir, false).unwrap();
        let dangling = of_code(&report.warnings, "dangling_required_context");
        assert_eq!(dangling.len(), 1, "{:?}", report.warnings);
        assert!(msg(dangling[0]).contains("notes/ghost.md"), "{:?}", report.warnings);
    }

    #[test]
    fn dangling_source_untracked_existing_file_is_dangling_in_a_git_root() {
        let (tmp, dir) = git_root_with(&["scripts/install.sh", "scripts/local.sh"], "");
        git_in(tmp.path(), &["add", "scripts/install.sh"]);
        put(
            &dir,
            "patterns/linked.md",
            Cx::new("linked").bee("sources", json!(["scripts/install.sh", "scripts/local.sh"])),
        );
        let report = check_bundle(&dir, false).unwrap();
        let dangling = of_code(&report.warnings, "dangling_source");
        assert_eq!(dangling.len(), 1, "{:?}", report.warnings);
        assert!(msg(dangling[0]).contains("scripts/local.sh"), "{:?}", report.warnings);
    }

    #[test]
    fn dangling_source_dot_slash_tracked_path_is_present_in_a_git_root() {
        let (tmp, dir) = git_root_with(&["scripts/install.sh"], "");
        git_in(tmp.path(), &["add", "-A"]);
        put(
            &dir,
            "patterns/linked.md",
            Cx::new("linked").bee("sources", json!(["./scripts/install.sh", "./scripts/ghost.sh"])),
        );
        let report = check_bundle(&dir, false).unwrap();
        let dangling = of_code(&report.warnings, "dangling_source");
        assert_eq!(dangling.len(), 1, "{:?}", report.warnings);
        assert!(msg(dangling[0]).contains("scripts/ghost.sh"), "{:?}", report.warnings);
    }

    /// A body `[text](target.md)` link resolves against the CONTAINING
    /// file's directory, must stay inside the bundle, and only a relative
    /// `.md` target is even a candidate: http(s), mailto, absolute (`/…`)
    /// and anchor-only (`#…`) targets never warn (dangling_md_link).
    #[test]
    fn dangling_md_link_warns_only_for_the_unresolvable_relative_target() {
        let (_tmp, dir) = bundle();
        put(&dir, "areas/overview.md", Cx::new("demo-overview").ty("bee.area"));
        put(
            &dir,
            "patterns/linked.md",
            Cx::new("linked").body(
                "See [overview](../areas/overview.md), a [ghost](../areas/ghost.md) link, \
                 an [anchor](#skip), an [absolute](/etc/passwd.md), \
                 a [mail link](mailto:person@example.com), and a [site](https://example.com/readme.md).",
            ),
        );
        let report = check_bundle(&dir, false).unwrap();
        let dangling = of_code(&report.warnings, "dangling_md_link");
        assert_eq!(
            dangling.len(),
            1,
            "only the ghost relative .md target may warn — external/anchor/absolute/mailto never do: {:?}",
            report.warnings
        );
        assert_eq!(dangling[0]["file"], "patterns/linked.md");
        assert!(
            msg(dangling[0]).contains("../areas/ghost.md"),
            "the unresolved target must be named: {}",
            msg(dangling[0])
        );
        assert!(report.ok, "a warning alone must not fail un-strict");
    }

    /// A body `[[target]]` wiki link resolves when `target`, or `target`
    /// minus an optional `pattern-` prefix, matches the stem of any `.md` in
    /// the bundle (dangling_wiki_link).
    #[test]
    fn dangling_wiki_link_warns_only_for_the_unresolvable_target() {
        let (_tmp, dir) = bundle();
        put(&dir, "areas/overview.md", Cx::new("demo-overview").ty("bee.area"));
        put(
            &dir,
            "patterns/linked.md",
            Cx::new("linked").body("See [[overview]], also [[pattern-overview]], and a [[ghost]] link."),
        );
        let report = check_bundle(&dir, false).unwrap();
        let dangling = of_code(&report.warnings, "dangling_wiki_link");
        assert_eq!(
            dangling.len(),
            1,
            "the bare stem and the pattern- prefixed stem must both resolve silently: {:?}",
            report.warnings
        );
        assert_eq!(dangling[0]["file"], "patterns/linked.md");
        assert!(msg(dangling[0]).contains("ghost"), "the unresolved target must be named: {}", msg(dangling[0]));
        assert!(report.ok, "a warning alone must not fail un-strict");
    }

    /// Quoted syntax is not linkage: a `[[target]]` or `](x.md)` inside an
    /// inline backtick span or a fenced code block never feeds the link
    /// extractors (strip_code_regions).
    #[test]
    fn code_quoted_link_syntax_never_warns() {
        let (_tmp, dir) = bundle();
        put(
            &dir,
            "patterns/quoting.md",
            Cx::new("quoting").body(
                "A `[[target]]` form and a `[x](ghost.md)` form are quoted.\n\n```\n[[fenced-ghost]] and [y](fenced-ghost.md)\n```\n\nBut [[real-ghost]] still warns.",
            ),
        );
        let report = check_bundle(&dir, false).unwrap();
        let wiki = of_code(&report.warnings, "dangling_wiki_link");
        let md = of_code(&report.warnings, "dangling_md_link");
        assert_eq!(md.len(), 0, "code-quoted md links must stay silent: {:?}", report.warnings);
        assert_eq!(wiki.len(), 1, "only the prose wiki link may warn: {:?}", report.warnings);
        assert!(msg(wiki[0]).contains("real-ghost"), "the prose target must be named: {}", msg(wiki[0]));
    }

    /// Node: 'profile warning: dangling supersedes id; a resolving id stays
    /// silent' (l.300).
    #[test]
    fn dangling_supersedes_warns_only_for_the_id_no_concept_claims() {
        let (_tmp, dir) = bundle();
        put(&dir, "patterns/old.md", Cx::new("old-pattern").lifecycle("superseded"));
        put(&dir, "patterns/new.md", Cx::new("new-pattern").bee("supersedes", json!("old-pattern")));
        put(&dir, "patterns/orphan.md", Cx::new("orphan").bee("supersedes", json!("never-existed")));
        let report = check_bundle(&dir, false).unwrap();
        let dangling = of_code(&report.warnings, "dangling_supersedes");
        assert_eq!(dangling.len(), 1, "the resolving supersedes must stay silent: {:?}", report.warnings);
        assert_eq!(dangling[0]["file"], "patterns/orphan.md");
        assert!(msg(dangling[0]).contains("never-existed"), "{}", msg(dangling[0]));
        assert!(report.ok);
    }

    /// Node: 'profile warning: duplicate bee.id (D31: id is globally unique)'
    /// (l.310). A duplicate id is a WARNING — the pair to the authority ERROR
    /// below, which fails the chain on its own.
    #[test]
    fn duplicate_id_warns_and_names_every_claimant() {
        let (_tmp, dir) = bundle();
        put(&dir, "patterns/a.md", Cx::new("same-id"));
        put(&dir, "patterns/b.md", Cx::new("same-id"));
        put(&dir, "patterns/c.md", Cx::new("unique-id")); // control: never named
        let report = check_bundle(&dir, false).unwrap();
        assert!(report.profile_errors.is_empty(), "a duplicate id is not a profile error: {:?}", codes(&report.profile_errors));
        let dup = of_code(&report.warnings, "duplicate_id");
        assert_eq!(dup.len(), 1, "one finding per duplicated id: {:?}", report.warnings);
        assert_eq!(dup[0]["file"], "patterns/a.md", "the finding is filed against the first claimant");
        let m = msg(dup[0]);
        assert!(m.contains("same-id"), "{m}");
        assert!(m.contains("patterns/a.md") && m.contains("patterns/b.md"), "both claimants must be traceable: {m}");
        assert!(!m.contains("patterns/c.md"), "the unique id must not be dragged in: {m}");
        assert!(report.ok, "a duplicate id alone stays green un-strict");
    }

    // ═══ profile warning: invalid_evidence_state (el-1) ════════════════════

    /// The three enum states are silent; absent is likewise silent and reads
    /// as `present` (never guessed at a higher rung).
    #[test]
    fn evidence_states_and_absence_are_silent() {
        let (_tmp, dir) = bundle();
        put(&dir, "patterns/present.md", Cx::new("present-one").bee("evidence", json!("present")));
        put(&dir, "patterns/wired.md", Cx::new("wired-one").bee("evidence", json!("wired")).bee("evidence_ref", json!("the guard test")));
        put(&dir, "patterns/exercised.md", Cx::new("exercised-one").bee("evidence", json!("exercised")).bee("evidence_ref", json!("the guard test")));
        put(&dir, "patterns/absent.md", Cx::new("absent-one")); // no bee.evidence at all
        let report = check_bundle(&dir, false).unwrap();
        assert!(
            of_code(&report.warnings, "invalid_evidence_state").is_empty(),
            "every enum value and absence must stay silent: {:?}",
            report.warnings
        );
        assert!(report.ok);
        assert!(check_bundle(&dir, true).unwrap().ok, "--strict must not invent a failure here either");
    }

    /// A non-enum value warns by file and value, never errors the bundle;
    /// the OKF layer never sees it either — a profile SHOULD, not a MUST.
    #[test]
    fn invalid_evidence_state_warns_by_file_and_value_never_errors() {
        for bad in [json!("doc-only"), json!(""), json!(true), json!(["present"])] {
            let (_tmp, dir) = bundle();
            put(&dir, "patterns/bad.md", Cx::new("bad-one").bee("evidence", bad.clone()));
            let report = check_bundle(&dir, false).unwrap();
            assert!(report.okf_errors.is_empty(), "{bad}: never an OKF error: {:?}", report.okf_errors);
            assert!(report.profile_errors.is_empty(), "{bad}: never a profile error: {:?}", report.profile_errors);
            let warns = of_code(&report.warnings, "invalid_evidence_state");
            assert_eq!(warns.len(), 1, "{bad}: {:?}", report.warnings);
            assert_eq!(warns[0]["file"], "patterns/bad.md");
            let m = msg(warns[0]);
            assert!(m.contains("present|wired|exercised"), "{bad}: {m}");
            assert!(report.ok, "{bad}: a warning alone must not fail un-strict");
            assert!(!check_bundle(&dir, true).unwrap().ok, "{bad}: --strict promotes the warning to failing");
        }
        // The value itself must be traceable in the message for the string case.
        let (_tmp, dir) = bundle();
        put(&dir, "patterns/typo.md", Cx::new("typo-one").bee("evidence", json!("doc-only")));
        let report = check_bundle(&dir, false).unwrap();
        let warns = of_code(&report.warnings, "invalid_evidence_state");
        assert_eq!(warns.len(), 1);
        assert!(msg(warns[0]).contains("doc-only"), "the bad value must be named: {}", msg(warns[0]));
    }

    fn touch(dir: &Path, rel: &str) {
        let abs = dir.parent().unwrap().parent().unwrap().join(rel);
        std::fs::create_dir_all(abs.parent().unwrap()).unwrap();
        std::fs::write(abs, "").unwrap();
    }

    fn evidence_ref_codes(dir: &Path) -> Vec<String> {
        let report = check_bundle(dir, false).unwrap();
        report
            .warnings
            .iter()
            .filter(|f| f["code"] == "evidence_ref_missing_path" || f["code"] == "evidence_without_ref")
            .map(|f| format!("{}: {}", f["code"].as_str().unwrap(), msg(f)))
            .collect()
    }

    #[test]
    fn evidence_ref_check_missing_packages_path_warns() {
        let (_tmp, dir) = bundle();
        let missing = "packages/bee-rs/crates/bee/src/verbs/knowledge/gone.rs";
        put(&dir, "patterns/p.md", Cx::new("p-one").bee("evidence", json!("wired")).bee("evidence_ref", json!(missing)));
        let report = check_bundle(&dir, false).unwrap();
        let warns = of_code(&report.warnings, "evidence_ref_missing_path");
        assert_eq!(warns.len(), 1, "{:?}", report.warnings);
        assert_eq!(warns[0]["file"], "patterns/p.md");
        assert!(msg(warns[0]).contains(missing), "{}", msg(warns[0]));
        assert!(report.ok, "a warning alone must not fail un-strict");
    }

    #[test]
    fn evidence_ref_check_crate_relative_path_under_src_is_silent() {
        let (_tmp, dir) = bundle();
        touch(&dir, "packages/bee-rs/crates/bee/src/verbs/knowledge/check.rs");
        put(&dir, "patterns/p.md", Cx::new("p-one").bee("evidence", json!("wired")).bee("evidence_ref", json!("verbs/knowledge/check.rs")));
        assert!(evidence_ref_codes(&dir).is_empty(), "{:?}", evidence_ref_codes(&dir));
    }

    #[test]
    fn evidence_ref_check_path_under_crate_base_is_silent() {
        let (_tmp, dir) = bundle();
        touch(&dir, "packages/bee-rs/crates/bee/tests/guard.rs");
        put(&dir, "patterns/p.md", Cx::new("p-one").bee("evidence", json!("exercised")).bee("evidence_ref", json!("tests/guard.rs")));
        assert!(evidence_ref_codes(&dir).is_empty(), "{:?}", evidence_ref_codes(&dir));
    }

    #[test]
    fn evidence_ref_check_two_paths_warn_only_for_the_missing_one() {
        let (_tmp, dir) = bundle();
        touch(&dir, "packages/bee-rs/crates/bee/src/verbs/real.rs");
        put(&dir, "patterns/p.md", Cx::new("p-one").bee("evidence", json!("wired")).bee("evidence_ref", json!("verbs/real.rs;verbs/gone.rs")));
        let report = check_bundle(&dir, false).unwrap();
        let warns = of_code(&report.warnings, "evidence_ref_missing_path");
        assert_eq!(warns.len(), 1, "{:?}", report.warnings);
        assert!(msg(warns[0]).contains("\"verbs/gone.rs\""), "{}", msg(warns[0]));
        assert!(!msg(warns[0]).contains("real.rs"), "{}", msg(warns[0]));
    }

    #[test]
    fn evidence_ref_check_wired_or_exercised_without_ref_warns() {
        for state in ["wired", "exercised"] {
            let (_tmp, dir) = bundle();
            put(&dir, "patterns/p.md", Cx::new("p-one").bee("evidence", json!(state)));
            let report = check_bundle(&dir, false).unwrap();
            let warns = of_code(&report.warnings, "evidence_without_ref");
            assert_eq!(warns.len(), 1, "{state}: {:?}", report.warnings);
            assert_eq!(warns[0]["file"], "patterns/p.md");
            assert!(report.ok, "{state}: a warning alone must not fail un-strict");
        }
        let (_tmp, dir) = bundle();
        put(&dir, "patterns/p.md", Cx::new("p-one").bee("evidence", json!("present")));
        assert!(evidence_ref_codes(&dir).is_empty(), "{:?}", evidence_ref_codes(&dir));
    }

    #[test]
    fn evidence_ref_check_prose_without_a_path_is_silent() {
        let (_tmp, dir) = bundle();
        put(
            &dir,
            "patterns/p.md",
            Cx::new("p-one").bee("evidence", json!("wired")).bee("evidence_ref", json!("the guard test (run by hand); see the knowledge suite")),
        );
        assert!(evidence_ref_codes(&dir).is_empty(), "{:?}", evidence_ref_codes(&dir));
        assert!(check_bundle(&dir, true).unwrap().ok);
    }

    #[test]
    fn evidence_ref_check_strict_fails_on_the_warning() {
        let (_tmp, dir) = bundle();
        put(&dir, "patterns/p.md", Cx::new("p-one").bee("evidence", json!("wired")).bee("evidence_ref", json!("src/verbs/gone.rs")));
        let loose = check_bundle(&dir, false).unwrap();
        assert_eq!(of_code(&loose.warnings, "evidence_ref_missing_path").len(), 1, "{:?}", loose.warnings);
        assert!(loose.ok);
        assert!(!check_bundle(&dir, true).unwrap().ok, "--strict promotes evidence_ref_missing_path to failing");
    }

    // ═══ profile ERRORS (G14 layer 3 / cell f3-3) ══════════════════════════

    /// Node: 'profile ERROR: duplicate bee.authoritative_for FAILS the chain'
    /// (l.337) + 'grouped by the HARDENED subject' (l.352). The chain runs
    /// `knowledge check` WITHOUT --strict, so this must be an error, not a
    /// warning promoted only under strict.
    #[test]
    fn duplicate_authoritative_for_is_a_chain_failing_error_over_the_hardened_subject() {
        // Control: two DIFFERENT subjects stay green — the grouping is not a
        // blanket "two claims anywhere" rule.
        {
            let (_tmp, dir) = bundle();
            put(&dir, "areas/x/one.md", Cx::new("x-one").ty("bee.area").bee("authoritative_for", json!("gates")));
            put(&dir, "areas/x/two.md", Cx::new("x-two").ty("bee.area").bee("authoritative_for", json!("locks")));
            let report = check_bundle(&dir, false).unwrap();
            assert!(report.profile_errors.is_empty(), "distinct subjects: {:?}", report.profile_errors);
            assert!(report.ok);
        }
        // Every ASCII spelling that normalizeSubject folds onto "gates".
        for second in ["gates", "gates.", "  GATES  ", "Gates!", "GATES---"] {
            let (_tmp, dir) = bundle();
            put(&dir, "areas/x/one.md", Cx::new("x-one").ty("bee.area").bee("authoritative_for", json!("gates")));
            put(&dir, "areas/x/two.md", Cx::new("x-two").ty("bee.area").bee("authoritative_for", json!(second)));
            let report = check_bundle(&dir, false).unwrap();
            let dup = of_code(&report.profile_errors, "duplicate_authoritative_for");
            assert_eq!(dup.len(), 1, "{second:?}: exact-string grouping misses this, hardened grouping must not: {:?}", report.profile_errors);
            assert_eq!(dup[0]["file"], "areas/x/one.md");
            let m = msg(dup[0]);
            assert!(m.contains("areas/x/one.md") && m.contains("areas/x/two.md"), "{second:?}: both claimants must be named: {m}");
            assert!(m.contains("\"gates\""), "{second:?}: the RAW claim is quoted, not the normalized key: {m}");
            assert!(
                !report.ok,
                "{second:?}: a forked subject must fail the chain with no --strict"
            );
            assert!(
                of_code(&report.warnings, "duplicate_authoritative_for").is_empty(),
                "{second:?}: promoted to profile.errors, not duplicated across buckets"
            );
        }
    }

    /// Node's hardened grouping folds NFKC + confusables (l.352: Cyrillic 'а',
    /// fullwidth). This port used to model only the ASCII-identity slice and
    /// DELEGATE a non-ASCII claim; it now answers natively, so a homoglyph can
    /// no longer buy a second authority for an already-owned subject.
    #[test]
    fn a_homoglyph_authority_claim_is_caught_natively_as_a_duplicate() {
        // Every non-ASCII spelling that normalizeSubject folds onto "gates".
        for second in [
            "g\u{430}tes",                                   // Cyrillic 'а'
            "\u{ff47}\u{ff41}\u{ff54}\u{ff45}\u{ff53}",      // fullwidth
            "\u{1d420}ates",                                 // math bold 𝐠
            "G\u{430}TES.",                                  // homoglyph + case + punctuation
            "g\u{3b1}t\u{435}s",                             // Greek 'α' + Cyrillic 'е'
        ] {
            let (_tmp, dir) = bundle();
            put(&dir, "areas/x/one.md", Cx::new("x-one").ty("bee.area").bee("authoritative_for", json!("gates")));
            put(&dir, "areas/x/two.md", Cx::new("x-two").ty("bee.area").bee("authoritative_for", json!(second)));
            let report = check_bundle(&dir, false)
                .unwrap_or_else(|| panic!("{second:?}: a non-ASCII claim must be ANSWERED, not delegated"));
            let dup = of_code(&report.profile_errors, "duplicate_authoritative_for");
            assert_eq!(dup.len(), 1, "{second:?}: {:?}", report.profile_errors);
            assert_eq!(dup[0]["file"], "areas/x/one.md");
            let m = msg(dup[0]);
            assert!(m.contains("areas/x/one.md") && m.contains("areas/x/two.md"), "{second:?}: {m}");
            assert!(m.contains(&format!("\"{second}\"")), "{second:?}: the RAW claim is quoted: {m}");
            assert!(!report.ok, "{second:?}: a forked subject must fail the chain");
        }

        // A diacritic is likewise not identity — and the control beside it: a
        // genuinely different subject in another script is NOT a duplicate.
        for (a, b, is_dup) in [
            ("caf\u{e9}", "cafe", true),
            ("caf\u{e9}", "cafe\u{301}", true),
            ("gates", "\u{448}\u{43b}\u{44e}\u{437}\u{44b}", false),
        ] {
            let (_tmp, dir) = bundle();
            put(&dir, "areas/x/one.md", Cx::new("x-one").ty("bee.area").bee("authoritative_for", json!(a)));
            put(&dir, "areas/x/two.md", Cx::new("x-two").ty("bee.area").bee("authoritative_for", json!(b)));
            let report = check_bundle(&dir, false).expect("answered natively");
            assert_eq!(
                of_code(&report.profile_errors, "duplicate_authoritative_for").len(),
                usize::from(is_dup),
                "{a:?} vs {b:?}"
            );
        }
    }

    /// Node: 'profile ERROR: a MALFORMED bee.authoritative_for is a
    /// chain-failing error naming the file, never a silent skip' (l.369). The
    /// reachable set is measured against the D12 parser: `42`/`null` parse as
    /// STRINGS, and a mapping is already an unparseable_frontmatter OKF error.
    #[test]
    fn malformed_authoritative_for_is_a_chain_failing_error_naming_the_got_type() {
        for (literal, got) in [
            (json!(["gates", "locks"]), "array"),
            (json!(true), "boolean"),
            (json!(""), "string"),
            (json!("   "), "string"),
        ] {
            let (_tmp, dir) = bundle();
            put(&dir, "areas/x/bad.md", Cx::new("x-bad").ty("bee.area").bee("authoritative_for", literal.clone()));
            let report = check_bundle(&dir, false).unwrap();
            assert!(
                report.okf_errors.is_empty(),
                "{literal}: the frontmatter itself parses — this is a profile fault, not an OKF one: {:?}",
                report.okf_errors
            );
            let bad = of_code(&report.profile_errors, "malformed_authoritative_for");
            assert_eq!(bad.len(), 1, "{literal}: {:?}", report.profile_errors);
            assert_eq!(bad[0]["file"], "areas/x/bad.md");
            assert!(msg(bad[0]).contains(&format!("(got {got})")), "{literal}: {}", msg(bad[0]));
            assert!(!report.ok, "{literal}: a claim bee cannot read must fail the chain");
        }
        // Control: a well-formed claim produces neither finding.
        let (_tmp, dir) = bundle();
        put(&dir, "areas/x/good.md", Cx::new("x-good").ty("bee.area").bee("authoritative_for", json!("gates")));
        let report = check_bundle(&dir, false).unwrap();
        assert!(report.profile_errors.is_empty(), "{:?}", report.profile_errors);
        assert!(report.ok);
    }

    // ═══ --strict (D4/D13) ═════════════════════════════════════════════════

    /// Node: 'strict flip: a warnings-only bundle is ok un-strict and not ok
    /// under strict' (l.473) + 'CLI (f3-3): a duplicated authority exits
    /// NON-ZERO with no --strict' (l.511). `run_check` turns `!report.ok`
    /// straight into the exit code (l.1815/1862), so `ok` IS the exit-code
    /// contract at this level.
    #[test]
    fn strict_flips_a_warnings_only_bundle_but_an_authority_error_fails_without_it() {
        let (_tmp, warn_dir) = bundle();
        put(&warn_dir, "patterns/guide.md", Cx::new("guide-1").ty("bee.guide"));
        let loose = check_bundle(&warn_dir, false).unwrap();
        assert!(loose.okf_errors.is_empty() && loose.profile_errors.is_empty());
        assert!(!loose.warnings.is_empty(), "the fixture must actually warn or the flip proves nothing");
        assert!(loose.ok, "un-strict passes on warnings only");
        assert!(!check_bundle(&warn_dir, true).unwrap().ok, "--strict fails on any finding");

        // Control: strict must not invent a failure on a clean bundle.
        let (_tmp2, clean_dir) = bundle();
        put(&clean_dir, "patterns/clean.md", Cx::new("clean"));
        assert!(check_bundle(&clean_dir, false).unwrap().ok);
        assert!(check_bundle(&clean_dir, true).unwrap().ok, "--strict is a warning promoter, not a new check");

        // A forked authority is non-zero WITHOUT --strict.
        let (_tmp3, dup_dir) = bundle();
        put(&dup_dir, "areas/x/one.md", Cx::new("x-one").ty("bee.area").bee("authoritative_for", json!("gates")));
        put(&dup_dir, "areas/x/two.md", Cx::new("x-two").ty("bee.area").bee("authoritative_for", json!("gates")));
        let dup = check_bundle(&dup_dir, false).unwrap();
        assert!(dup.warnings.is_empty(), "nothing in this bundle is a mere warning: {:?}", dup.warnings);
        assert_eq!(codes(&dup.profile_errors), vec!["duplicate_authoritative_for"]);
        assert!(!dup.ok, "the fork fails the chain with the flag absent");
    }

    // ═══ round-trip guard: not_canonical (D12) ═════════════════════════════

    /// Node: round-trip guard for an unquoted colon (l.416), a mid-value '#'
    /// (l.429) and CRLF (l.441), plus 'a fully canonical bundle yields zero
    /// not_canonical warnings' (l.452). Each bend must keep the DATA intact
    /// and warn — a silent misparse is the failure this guard exists to stop.
    #[test]
    fn not_canonical_warns_on_bent_bytes_and_a_canonical_bundle_warns_zero_times() {
        let canonical = Cx::new("bent").text();
        for (rel, bent, expected_title) in [
            (
                "patterns/colon.md",
                canonical.replace("title: A demo pattern", "title: Routing: the golden rule"),
                "Routing: the golden rule",
            ),
            (
                "patterns/hash.md",
                canonical.replace("title: A demo pattern", "title: value # not a comment"),
                "value # not a comment",
            ),
            ("patterns/crlf.md", canonical.replace('\n', "\r\n"), "A demo pattern"),
        ] {
            let (_tmp, dir) = bundle();
            write_bundle_file(&dir, rel, &bent);
            let report = check_bundle(&dir, false).unwrap();
            assert!(report.okf_errors.is_empty(), "{rel}: bent bytes are a profile warning, never an OKF error: {:?}", report.okf_errors);
            let warns = of_code(&report.warnings, "not_canonical");
            assert_eq!(warns.len(), 1, "{rel}: {:?}", report.warnings);
            assert_eq!(warns[0]["file"], rel);
            // The value survived the bend intact — never comment-stripped,
            // never truncated at the colon.
            let data = parse_ok(&bent);
            assert_eq!(data["title"], json!(expected_title), "{rel}");
            assert_eq!(data["bee"]["id"], json!("bent"), "{rel}");
        }
        // Control: the same concept, unbent, warns zero times.
        let (_tmp, dir) = bundle();
        write_bundle_file(&dir, "patterns/clean.md", &canonical);
        let report = check_bundle(&dir, false).unwrap();
        assert!(report.warnings.is_empty(), "a canonical file must not warn: {:?}", report.warnings);
        assert!(report.ok);
    }

    // ═══ owns.* and applied_at frontmatter keys (koh-1 / D4) ═════════════════

    #[test]
    fn parse_each_new_frontmatter_key_individually() {
        for (key, val) in [
            ("owns.code", "[crates/bee/src/verbs/knowledge/*, crates/bee/src/verbs/knowledge.rs]"),
            ("owns.skills", "[skills/bee-hive/SKILL.md]"),
            ("owns.tests", "[tests/registry_contracts.rs, tests/hook_contracts.rs]"),
            ("applied_at", "[docs/history/knowledge-one-home/CONTEXT.md]"),
        ] {
            let text = format!("---\ntype: bee.pattern\ntitle: Demo\ntags: []\nbee:\n  id: p-1\n  lifecycle: active\n  {key}: {val}\n---\nbody\n");
            let Fm::Parsed { data, block, .. } = parse_frontmatter(&text) else {
                panic!("failed to parse {key}");
            };
            let bee = data["bee"].as_object().unwrap();
            assert!(bee.contains_key(key), "bee block must contain {key}");
            assert_eq!(emit_frontmatter(&data).unwrap(), block, "round-trip for {key}");
        }
    }

    #[test]
    fn owns_and_applied_at_keys_emit_in_fixed_bee_key_order() {
        let mut data = Map::new();
        data.insert("type".into(), json!("bee.area"));
        data.insert("title".into(), json!("Demo Area"));
        data.insert("tags".into(), json!([]));
        let mut bee = Map::new();
        // Insert in reverse / mixed order
        bee.insert("applied_at".into(), json!(["docs/history/CONTEXT.md"]));
        bee.insert("custom_unknown_key".into(), json!("tail"));
        bee.insert("owns.tests".into(), json!(["tests/a.rs"]));
        bee.insert("id".into(), json!("area-demo"));
        bee.insert("owns.skills".into(), json!(["skills/a/SKILL.md"]));
        bee.insert("superseded_by".into(), json!("next-id"));
        bee.insert("owns.code".into(), json!(["crates/a/*", "crates/b.rs"]));
        bee.insert("lifecycle".into(), json!("active"));
        data.insert("bee".into(), Value::Object(bee));

        let emitted = emit_frontmatter(&data).unwrap();
        let expected = "---\ntype: bee.area\ntitle: Demo Area\ntags: []\nbee:\n  id: area-demo\n  lifecycle: active\n  superseded_by: next-id\n  owns.code: [crates/a/*, crates/b.rs]\n  owns.skills: [skills/a/SKILL.md]\n  owns.tests: [tests/a.rs]\n  applied_at: [docs/history/CONTEXT.md]\n  custom_unknown_key: tail\n---\n";
        assert_eq!(emitted, expected);
    }

    #[test]
    fn concept_carrying_all_four_new_keys_parses_cleanly_and_round_trips() {
        let (tmp, dir) = bundle();
        let root = tmp.path();
        std::fs::create_dir_all(root.join("crates/bee/src/verbs/knowledge")).unwrap();
        std::fs::write(root.join("crates/bee/src/verbs/knowledge/a.rs"), "pub fn foo() {}\n").unwrap();
        std::fs::write(root.join("crates/bee/src/verbs/knowledge.rs"), "pub fn bar() {}\n").unwrap();
        std::fs::create_dir_all(root.join("skills/bee-hive")).unwrap();
        std::fs::write(root.join("skills/bee-hive/SKILL.md"), "skill info (rule: rule-demo)\n").unwrap();
        std::fs::create_dir_all(root.join("tests")).unwrap();
        std::fs::write(root.join("tests/registry_contracts.rs"), "test\n").unwrap();
        std::fs::create_dir_all(root.join("docs/history/knowledge-one-home")).unwrap();
        std::fs::write(root.join("docs/history/knowledge-one-home/CONTEXT.md"), "ctx (rule: rule-demo)\n").unwrap();
        std::fs::create_dir_all(root.join("crates/bee/src/verbs/cells")).unwrap();
        std::fs::write(root.join("crates/bee/src/verbs/cells/obligation.rs"), "ob (rule: rule-demo)\n").unwrap();

        put(
            &dir,
            "areas/demo/overview.md",
            Cx::new("area-demo")
                .ty("bee.area")
                .title("Demo Area")
                .description("Area description")
                .bee("owns.code", json!(["crates/bee/src/verbs/knowledge/*", "crates/bee/src/verbs/knowledge.rs"]))
                .bee("owns.skills", json!(["skills/bee-hive/SKILL.md"]))
                .bee("owns.tests", json!(["tests/registry_contracts.rs"]))
                .bee("applied_at", json!(["docs/history/knowledge-one-home/CONTEXT.md", "crates/bee/src/verbs/cells/obligation.rs"]))
                .body("Read when: the four new frontmatter keys are read.\n\n<!-- rule: rule-demo -->\nDemo rule\n<!-- /rule -->"),
        );
        let report = check_bundle(&dir, false).unwrap();
        assert!(report.okf_errors.is_empty(), "okf errors: {:?}", report.okf_errors);
        assert!(report.profile_errors.is_empty(), "profile errors: {:?}", report.profile_errors);
        assert!(report.warnings.is_empty(), "warnings: {:?}", report.warnings);
        assert!(report.ok, "concept with all four keys must pass bundle check");
    }

    // ═══ profile ERRORS (D4 single-home rules and ownership) ═════════════════

    #[test]
    fn dangling_applied_at_errors_only_for_the_unresolvable_target() {
        let (tmp, dir) = bundle();
        let root = tmp.path();
        std::fs::create_dir_all(root.join("skills/demo")).unwrap();
        std::fs::write(root.join("skills/demo/SKILL.md"), "Rule copy (rule: demo-rule)\n").unwrap();
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("src/lib.rs"), "fn main() {}\n").unwrap();

        put(
            &dir,
            "areas/demo/overview.md",
            Cx::new("demo-overview")
                .ty("bee.area")
                .bee("owns.code", json!(["src/*"]))
                .bee(
                    "applied_at",
                    json!(["skills/demo/SKILL.md", "skills/ghost/SKILL.md"]),
                )
                .body("<!-- rule: demo-rule -->\nRule body\n<!-- /rule -->"),
        );

        let report = check_bundle(&dir, false).unwrap();
        let dangling = of_code(&report.profile_errors, "dangling_applied_at");
        assert_eq!(dangling.len(), 1, "only the ghost path may error: {:?}", report.profile_errors);
        assert_eq!(dangling[0]["file"], "areas/demo/overview.md");
        assert!(
            msg(dangling[0]).contains("skills/ghost/SKILL.md"),
            "the unresolved target must be named: {}",
            msg(dangling[0])
        );
        assert!(!report.ok, "profile errors fail the check non-strict");
    }

    #[test]
    fn dangling_owns_errors_only_for_the_unresolvable_glob() {
        let (tmp, dir) = bundle();
        let root = tmp.path();
        std::fs::create_dir_all(root.join("src/cli")).unwrap();
        std::fs::write(root.join("src/cli/main.rs"), "fn main() {}\n").unwrap();
        put(
            &dir,
            "areas/demo/overview.md",
            Cx::new("demo-overview")
                .ty("bee.area")
                .bee("owns.code", json!(["src/cli/*", "src/ghost/*"]))
                .bee("owns.skills", json!(["skills/ghost/**"])),
        );

        let report = check_bundle(&dir, false).unwrap();
        let dangling = of_code(&report.profile_errors, "dangling_owns");
        assert_eq!(dangling.len(), 2, "only unresolvable owns paths may error: {:?}", report.profile_errors);
        assert!(dangling.iter().all(|f| f["file"] == "areas/demo/overview.md"));
        assert!(
            dangling.iter().any(|f| msg(f).contains("src/ghost/*")),
            "src/ghost/* must be named: {:?}",
            report.profile_errors
        );
        assert!(
            dangling.iter().any(|f| msg(f).contains("skills/ghost/**")),
            "skills/ghost/** must be named: {:?}",
            report.profile_errors
        );
        assert!(!report.ok);
    }

    #[test]
    fn duplicate_rule_home_errors_when_one_rule_id_is_marked_in_two_files() {
        let (tmp, dir) = bundle();
        let root = tmp.path();
        std::fs::write(
            root.join("AGENTS.md"),
            "# AGENTS\n<!-- rule: discipline-proof -->\nDiscipline text\n<!-- /rule -->\n",
        )
        .unwrap();
        put(
            &dir,
            "areas/demo/overview.md",
            Cx::new("demo-overview")
                .ty("bee.area")
                .bee("owns.code", json!(["src/*"]))
                .body("<!-- rule: discipline-proof -->\nDuplicated rule home\n<!-- /rule -->"),
        );
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("src/lib.rs"), "code\n").unwrap();

        let report = check_bundle(&dir, false).unwrap();
        let dups = of_code(&report.profile_errors, "duplicate_rule_home");
        assert_eq!(dups.len(), 1, "duplicate rule id must be flagged as profile error: {:?}", report.profile_errors);
        assert!(msg(dups[0]).contains("discipline-proof"), "{}", msg(dups[0]));
        assert!(!report.ok, "duplicate rule home fails without --strict");
    }

    #[test]
    fn unknown_rule_ref_errors_for_unhomed_rule_reference() {
        let (tmp, dir) = bundle();
        let root = tmp.path();
        std::fs::create_dir_all(root.join("skills/demo")).unwrap();
        std::fs::write(
            root.join("skills/demo/SKILL.md"),
            "Follow rule (rule: phantom-rule) and (rule: homed-rule)\n",
        )
        .unwrap();
        put(
            &dir,
            "areas/demo/overview.md",
            Cx::new("demo-overview")
                .ty("bee.area")
                .bee("owns.code", json!(["src/*"]))
                .body("<!-- rule: homed-rule -->\nHomed rule text\n<!-- /rule -->"),
        );
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("src/lib.rs"), "code\n").unwrap();

        let report = check_bundle(&dir, false).unwrap();
        let unk = of_code(&report.profile_errors, "unknown_rule_ref");
        assert_eq!(unk.len(), 1, "only unhomed rule ref must error: {:?}", report.profile_errors);
        assert_eq!(unk[0]["file"], "skills/demo/SKILL.md");
        assert!(msg(unk[0]).contains("phantom-rule"), "{}", msg(unk[0]));
        assert!(!report.ok);
    }

    #[test]
    fn rule_refs_resolve_against_leader_doctrine_in_source_and_host_layouts() {
        let (tmp, dir) = bundle();
        let root = tmp.path();
        std::fs::create_dir_all(root.join("skills/demo")).unwrap();
        std::fs::write(
            root.join("skills/demo/SKILL.md"),
            "See (rule: leader-rule), (rule: playbook-rule) and (rule: phantom-rule)\n",
        )
        .unwrap();
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("src/lib.rs"), "code\n").unwrap();
        put(
            &dir,
            "areas/demo/overview.md",
            Cx::new("demo-overview").ty("bee.area").bee("owns.code", json!(["src/*"])).body("Demo."),
        );
        let rule = |id: &str| format!("<!-- rule: {id} -->\n- text\n<!-- /rule -->\n");

        std::fs::create_dir_all(root.join(".bee/playbooks")).unwrap();
        std::fs::write(root.join(".bee/LEADER.md"), rule("leader-rule")).unwrap();
        std::fs::write(root.join(".bee/playbooks/p.md"), rule("playbook-rule")).unwrap();
        let host = check_bundle(&dir, false).unwrap();
        let unk = of_code(&host.profile_errors, "unknown_rule_ref");
        assert_eq!(unk.len(), 1, "host layout: only the phantom ref errors: {:?}", host.profile_errors);
        assert!(msg(unk[0]).contains("phantom-rule"), "{}", msg(unk[0]));

        std::fs::create_dir_all(root.join("packages/bee/playbooks")).unwrap();
        std::fs::write(root.join("packages/bee/LEADER.md"), rule("leader-rule")).unwrap();
        std::fs::write(root.join("packages/bee/playbooks/p.md"), rule("playbook-rule")).unwrap();
        let source = check_bundle(&dir, false).unwrap();
        assert!(
            of_code(&source.profile_errors, "duplicate_rule_home").is_empty(),
            "the vendored copy never counts beside its source: {:?}",
            source.profile_errors
        );
        assert_eq!(of_code(&source.profile_errors, "unknown_rule_ref").len(), 1);
    }

    /// D4: quoted rule syntax is documentation, not a home. A marker or a
    /// `(rule: id)` inside an inline backtick span or a fenced block is an
    /// example of the spelling — the doc that teaches the syntax must not
    /// register as a second home for every rule id it names.
    #[test]
    fn code_quoted_rule_marker_is_never_a_home_or_a_reference() {
        let (tmp, dir) = bundle();
        let root = tmp.path();
        std::fs::write(
            root.join("AGENTS.md"),
            "# AGENTS\n<!-- rule: discipline-proof -->\nDiscipline text\n<!-- /rule -->\n",
        )
        .unwrap();
        std::fs::create_dir_all(root.join("skills/demo")).unwrap();
        std::fs::write(
            root.join("skills/demo/SKILL.md"),
            "Spell a home as `<!-- rule: discipline-proof -->` and a pointer as `(rule: phantom-rule)`.\n\n```\n<!-- rule: fenced-rule -->\n(rule: fenced-ref)\n```\n",
        )
        .unwrap();
        put(
            &dir,
            "areas/demo/overview.md",
            Cx::new("demo-overview")
                .ty("bee.area")
                .bee("owns.code", json!(["src/*"]))
                .body("Teaching doc: `<!-- rule: discipline-proof -->` is the marker form."),
        );
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("src/lib.rs"), "code\n").unwrap();

        let report = check_bundle(&dir, false).unwrap();
        assert!(
            of_code(&report.profile_errors, "duplicate_rule_home").is_empty(),
            "a backticked marker is quotation, not a second home: {:?}",
            report.profile_errors
        );
        assert!(
            of_code(&report.profile_errors, "unknown_rule_ref").is_empty(),
            "a backticked or fenced (rule: id) is not a reference: {:?}",
            report.profile_errors
        );
    }

    /// The control pair for the test above: a real marker standing beside a
    /// quoted one still yields exactly one home, and a real reference beside
    /// a quoted one still yields exactly one reference.
    #[test]
    fn a_real_rule_marker_beside_a_quoted_one_yields_exactly_one() {
        let quoted_only = "Only quotation here: `<!-- rule: quoted-home -->` and `(rule: quoted-ref)`.\n\n```\n<!-- rule: fenced-home -->\n(rule: fenced-ref)\n```\n";
        assert!(
            extract_rule_markers(quoted_only).is_empty(),
            "quoted markers must not register: {:?}",
            extract_rule_markers(quoted_only)
        );
        assert!(
            extract_rule_refs(quoted_only).is_empty(),
            "quoted refs must not register: {:?}",
            extract_rule_refs(quoted_only)
        );

        let mixed = "The form is `<!-- rule: quoted-home -->`.\n\n<!-- rule: real-home -->\nBody\n<!-- /rule -->\n\nPointer forms: `(rule: quoted-ref)` versus the live (rule: real-ref).\n";
        assert_eq!(
            extract_rule_markers(mixed),
            vec!["real-home".to_string()],
            "exactly the unquoted marker registers"
        );
        assert_eq!(
            extract_rule_refs(mixed),
            vec!["real-ref".to_string()],
            "exactly the unquoted reference registers"
        );
    }

    #[test]
    fn applied_at_unlinked_errors_when_target_contains_no_matching_rule_reference() {
        let (tmp, dir) = bundle();
        let root = tmp.path();
        std::fs::create_dir_all(root.join("skills/demo")).unwrap();
        std::fs::write(
            root.join("skills/demo/SKILL.md"),
            "This skill does not cite the homed rule.\n",
        )
        .unwrap();
        put(
            &dir,
            "areas/demo/overview.md",
            Cx::new("demo-overview")
                .ty("bee.area")
                .bee("owns.code", json!(["src/*"]))
                .bee("applied_at", json!(["skills/demo/SKILL.md"]))
                .body("<!-- rule: demo-rule -->\nDemo rule\n<!-- /rule -->"),
        );
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("src/lib.rs"), "code\n").unwrap();

        let report = check_bundle(&dir, false).unwrap();
        let unlinked = of_code(&report.profile_errors, "applied_at_unlinked");
        assert_eq!(unlinked.len(), 1, "unlinked applied_at target must error: {:?}", report.profile_errors);
        assert_eq!(unlinked[0]["file"], "areas/demo/overview.md");
        assert!(msg(unlinked[0]).contains("skills/demo/SKILL.md"), "{}", msg(unlinked[0]));
        assert!(!report.ok);
    }

    #[test]
    fn owns_missing_errors_when_area_overview_carries_no_owns_keys() {
        let (_tmp, dir) = bundle();
        put(
            &dir,
            "areas/demo/overview.md",
            Cx::new("demo-overview").ty("bee.area"),
        );
        put(
            &dir,
            "patterns/plain.md",
            Cx::new("plain-one").title("Plain pattern"),
        );

        let report = check_bundle(&dir, false).unwrap();
        let missing = of_code(&report.profile_errors, "owns_missing");
        assert_eq!(missing.len(), 1, "area overview missing owns.* must error: {:?}", report.profile_errors);
        assert_eq!(missing[0]["file"], "areas/demo/overview.md");
        assert!(!report.ok);
    }

    #[test]
    fn missing_decision_link_passes_an_area_concept_with_one_decision() {
        let (_tmp, dir) = bundle();
        put(
            &dir,
            "areas/demo/linked.md",
            Cx::new("demo-linked")
                .ty("bee.area")
                .bee("decisions", json!(["demo D1 (aaaaaaaa): the settling decision"])),
        );

        let report = check_bundle(&dir, false).unwrap();
        let rows = of_code(&report.profile_errors, "missing_decision_link");
        assert!(rows.is_empty(), "a linked area concept must not error: {:?}", report.profile_errors);
        assert!(
            !report.notes.iter().any(|n| n.contains("missing_decision_link")),
            "an armed bundle emits no arming note: {:?}",
            report.notes
        );
    }

    #[test]
    fn missing_decision_link_errors_on_an_area_concept_with_an_empty_list() {
        let (_tmp, dir) = bundle();
        put(
            &dir,
            "areas/demo/linked.md",
            Cx::new("demo-linked")
                .ty("bee.area")
                .bee("decisions", json!(["demo D1 (aaaaaaaa): the settling decision"])),
        );
        put(
            &dir,
            "areas/demo/bare.md",
            Cx::new("demo-bare").ty("bee.area").bee("decisions", json!([])),
        );

        let report = check_bundle(&dir, true).unwrap();
        let rows = of_code(&report.profile_errors, "missing_decision_link");
        assert_eq!(rows.len(), 1, "exactly one area concept lacks a link: {:?}", report.profile_errors);
        assert_eq!(rows[0]["file"], "areas/demo/bare.md");
        assert!(msg(rows[0]).contains("areas/demo/bare.md"), "{}", msg(rows[0]));
        assert!(msg(rows[0]).contains("bee decisions log"), "{}", msg(rows[0]));
        assert!(msg(rows[0]).contains("decisions"), "{}", msg(rows[0]));
        assert!(!report.ok);
    }

    #[test]
    fn missing_decision_link_ignores_a_pattern_concept_and_arms_on_the_first_link() {
        let (_tmp, dir) = bundle();
        put(
            &dir,
            "areas/demo/bare.md",
            Cx::new("demo-bare").ty("bee.area").bee("decisions", json!([])),
        );
        put(&dir, "patterns/plain.md", Cx::new("plain-one").title("Plain pattern"));

        let report = check_bundle(&dir, false).unwrap();
        assert!(
            of_code(&report.profile_errors, "missing_decision_link").is_empty(),
            "no area links a decision, so the rule is unarmed: {:?}",
            report.profile_errors
        );
        let notes: Vec<&String> = report.notes.iter().filter(|n| n.contains("missing_decision_link")).collect();
        assert_eq!(notes.len(), 1, "one arming note: {:?}", report.notes);

        put(
            &dir,
            "areas/demo/linked.md",
            Cx::new("demo-linked")
                .ty("bee.area")
                .bee("decisions", json!(["demo D1 (aaaaaaaa): the settling decision"])),
        );
        let armed = check_bundle(&dir, false).unwrap();
        let rows = of_code(&armed.profile_errors, "missing_decision_link");
        assert_eq!(rows.len(), 1, "{:?}", armed.profile_errors);
        assert_eq!(rows[0]["file"], "areas/demo/bare.md");
    }

    #[test]
    fn exempt_tree_produces_no_rule_findings() {
        let (tmp, dir) = bundle();
        let root = tmp.path();
        // Place stale copies / duplicate rule markers under exempt trees
        std::fs::create_dir_all(root.join("docs/history/old-feature")).unwrap();
        std::fs::write(
            root.join("docs/history/old-feature/plan.md"),
            "<!-- rule: active-rule -->\n(rule: ghost-rule-not-homed)\n",
        )
        .unwrap();
        std::fs::create_dir_all(root.join("docs/discovery/old-idea")).unwrap();
        std::fs::write(
            root.join("docs/discovery/old-idea/MAP.md"),
            "<!-- rule: active-rule -->\n(rule: ghost-rule-not-homed)\n",
        )
        .unwrap();
        std::fs::create_dir_all(root.join("docs/specs")).unwrap();
        std::fs::write(
            root.join("docs/specs/spec.md"),
            "<!-- rule: active-rule -->\n(rule: ghost-rule-not-homed)\n",
        )
        .unwrap();
        std::fs::create_dir_all(root.join(".bee")).unwrap();
        std::fs::write(
            root.join(".bee/state.json"),
            "<!-- rule: active-rule -->\n(rule: ghost-rule-not-homed)\n",
        )
        .unwrap();

        put(
            &dir,
            "areas/demo/overview.md",
            Cx::new("demo-overview")
                .ty("bee.area")
                .bee("owns.code", json!(["src/*"]))
                .body("<!-- rule: active-rule -->\nHomed rule\n<!-- /rule -->"),
        );
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("src/lib.rs"), "code\n").unwrap();

        let report = check_bundle(&dir, false).unwrap();
        assert!(
            report.profile_errors.is_empty(),
            "exempt trees must produce zero rule findings: {:?}",
            report.profile_errors
        );
        assert!(report.ok);
    }

    #[test]
    fn no_repo_root_skips_out_of_bundle_targets_and_notes() {
        let tmp = tempfile::tempdir().unwrap();
        // Standalone directory with no parent repo root
        let dir = tmp.path().to_path_buf();
        put(
            &dir,
            "areas/demo/overview.md",
            Cx::new("demo-overview")
                .ty("bee.area")
                .bee("owns.code", json!(["src/outside/*"]))
                .bee("applied_at", json!(["skills/demo/SKILL.md"]))
                .body("<!-- rule: demo-rule -->\nBody\n<!-- /rule -->"),
        );

        let report = check_bundle(&dir, false).unwrap();
        assert!(
            report.profile_errors.is_empty(),
            "out-of-bundle targets must be skipped when no repo root exists: {:?}",
            report.profile_errors
        );
        assert!(!report.notes.is_empty(), "report must carry note: {:?}", report.notes);
        assert!(report.notes[0].contains("out-of-bundle targets skipped"));
        assert!(report.ok);
    }

    // ═══ knowledge index (D21) ═════════════════════════════════════════════

    /// makeIndexFixture (test_knowledge.mjs l.573): nested dirs, one critical,
    /// one plain, and a log.md with an ISO heading.
    fn index_fixture(dir: &Path) {
        put(
            dir,
            "areas/demo/overview.md",
            Cx::new("demo-overview")
                .ty("bee.area")
                .title("Demo overview")
                .description("Overview of the demo area")
                .areas(&["routing"])
                .bee("authoritative_for", json!("demo-overview"))
                .bee("owns.code", json!(["areas/demo/overview.md"])),
        );
        put(
            dir,
            "areas/demo/rules.md",
            Cx::new("demo-rules")
                .ty("bee.area")
                .title("Demo rules")
                .description("Rules of the demo area")
                .lifecycle("draft")
                .areas(&["routing"])
                .bee("authoritative_for", json!("demo-rules")),
        );
        put(
            dir,
            "patterns/critical-one.md",
            Cx::new("critical-one").title("A critical pattern").description("Always in context").critical(),
        );
        put(dir, "patterns/plain.md", Cx::new("plain-one").title("A plain pattern").description("Not critical"));
        write_bundle_file(dir, "log.md", "# Log\n\n## 2026-07-22\n\n- Fixture bundle created.\n");
    }

    /// Node: 'index generates an index at every level ... two consecutive runs
    /// are byte-identical, LF-only' (l.594) + 'index --check exits non-zero
    /// naming a doctored stale index; regeneration heals it' (l.614).
    ///
    /// `run_index --check` (l.1877-1884) is `compute_index_files` plus a
    /// read-and-compare per file; it cannot be entered without a process cwd,
    /// so both production halves are driven directly and only the three-line
    /// join is written here.
    #[test]
    fn index_check_flags_exactly_the_doctored_index_and_regeneration_heals_it() {
        let (_tmp, dir) = bundle();
        index_fixture(&dir);
        let expected = compute_index_files(&dir).unwrap();
        let rels: Vec<&str> = expected.iter().map(|(r, _)| r.as_str()).collect();
        assert_eq!(rels, vec!["index.md", "areas/index.md", "areas/demo/index.md", "patterns/index.md"]);
        for (rel, content) in &expected {
            assert!(!content.contains('\r'), "{rel}: a generated index is LF-only");
            let has_clock = content.as_bytes().windows(8).any(|w| {
                w[0].is_ascii_digit()
                    && w[1].is_ascii_digit()
                    && w[2] == b':'
                    && w[3].is_ascii_digit()
                    && w[4].is_ascii_digit()
                    && w[5] == b':'
                    && w[6].is_ascii_digit()
                    && w[7].is_ascii_digit()
            });
            assert!(!has_clock, "{rel}: a generated index carries no wall-clock value");
        }
        assert_eq!(compute_index_files(&dir).unwrap(), expected, "recomputation must be byte-identical");

        // Render, exactly as run_index's write loop does.
        for (rel, content) in &expected {
            write_bundle_file(&dir, rel, content);
        }
        let stale = |exp: &Vec<(String, String)>| -> Vec<String> {
            exp.iter()
                .filter(|(rel, content)| read_file_lossy(&join_rel(&dir, rel)).ok().as_deref() != Some(content.as_str()))
                .map(|(rel, _)| format!("docs/knowledge/{rel}"))
                .collect()
        };
        assert!(stale(&expected).is_empty(), "a fresh render is not stale: {:?}", stale(&expected));

        // Doctor exactly one index. index.md is a reserved basename, so the
        // expected SET must not move — only that one file goes stale.
        let doctored = join_rel(&dir, "areas/demo/index.md");
        let bent = format!("{}\nHand-edited drift.\n", read_file_lossy(&doctored).unwrap());
        std::fs::write(&doctored, &bent).unwrap();
        let after = compute_index_files(&dir).unwrap();
        assert_eq!(after, expected, "a hand-edited index is not a concept and cannot change the expected set");
        assert_eq!(stale(&after), vec!["docs/knowledge/areas/demo/index.md"]);

        // Regeneration heals it.
        for (rel, content) in &after {
            write_bundle_file(&dir, rel, content);
        }
        assert!(stale(&after).is_empty(), "regeneration must clear the drift: {:?}", stale(&after));
    }

    /// Node: 'generated non-root indexes carry NO frontmatter — only the HTML
    /// provenance comment' (l.631) + 'generated root index keeps
    /// okf_version-only frontmatter ... and the generated bundle passes
    /// knowledge check' (l.644).
    #[test]
    fn generated_indexes_obey_the_okf_frontmatter_rules_and_pass_check() {
        let (_tmp, dir) = bundle();
        index_fixture(&dir);
        let expected = compute_index_files(&dir).unwrap();
        for (rel, content) in &expected {
            if rel == "index.md" {
                let Fm::Parsed { data, .. } = parse_frontmatter(content) else {
                    panic!("the root index must carry frontmatter");
                };
                assert_eq!(
                    data.keys().map(String::as_str).collect::<Vec<_>>(),
                    vec!["okf_version"],
                    "root index frontmatter carries ONLY okf_version"
                );
                assert_eq!(data["okf_version"], json!("0.1"));
            } else {
                assert!(matches!(parse_frontmatter(content), Fm::Absent), "{rel}: a non-root index must carry no frontmatter");
                assert!(content.starts_with("<!--"), "{rel}: must open with the provenance comment");
            }
            // PINNED PROSE: D21 makes the provenance header part of the
            // artifact's contract (the Node oracle asserts it at l.639-640),
            // so these two strings are asserted deliberately.
            assert!(content.contains("GENERATED FILE — do not hand-edit"), "{rel}");
            assert!(content.contains("bee knowledge index"), "{rel}: the regenerate command must be named");
        }

        // Rendered into the bundle, the generated indexes keep check green —
        // the control proving check_index_file agrees with what index emits.
        for (rel, content) in &expected {
            write_bundle_file(&dir, rel, content);
        }
        let report = check_bundle(&dir, false).unwrap();
        assert!(report.okf_errors.is_empty(), "generated indexes must produce zero OKF errors: {:?}", report.okf_errors);
        assert!(report.ok);

        // And the control proving check_index_file BITES: hand-added
        // frontmatter on a NON-root index is an OKF error.
        let patterns = expected.iter().find(|(r, _)| r == "patterns/index.md").unwrap();
        write_bundle_file(&dir, "patterns/index.md", &format!("---\nokf_version: 0.1\n---\n{}", patterns.1));
        let bent = check_bundle(&dir, false).unwrap();
        assert_eq!(codes(&bent.okf_errors), vec!["index_frontmatter"]);
        assert!(!bent.ok);
    }

    // ═══ knowledge context: the relevance-cut invariants (G5/G11) ══════════

    fn built(dir: &Path, work: &str, budget: f64) -> Value {
        match build_context_manifest(dir, work, budget, &json_raw(&format!("{budget}"))) {
            ManifestOut::Built(m) => m,
            ManifestOut::Thrown(m) => panic!("unexpected throw: {m}"),
            ManifestOut::NeedsNode => panic!("unexpected delegation"),
        }
    }

    fn entry_paths(manifest: &Value) -> Vec<String> {
        manifest["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["path"].as_str().unwrap().to_string())
            .collect()
    }

    fn str_list(v: &Value) -> Vec<String> {
        v.as_array().unwrap().iter().map(|s| s.as_str().unwrap().to_string()).collect()
    }

    /// Node: 'knowledge context CONSERVES the critical set: entries +
    /// truncated + excluded == every bee.critical concept, no duplicates'
    /// (l.1360). buildContextManifest carries its own conservation guard; this
    /// asserts the PAYLOAD accounts for the set independently of it.
    #[test]
    fn context_conserves_the_critical_set_at_every_budget() {
        let (_tmp, dir) = bundle();
        put(
            &dir,
            "tasks/billing/work-item.md",
            Cx::new("billing-migration")
                .ty("bee.work-item")
                .title("Migrate the billing ledger onto the invoice schema")
                .description("Move every ledger row into the new billing schema behind a coverage gate.")
                .tags(&["billing", "ledger", "migration"])
                .areas(&["billing"])
                .body("Every ledger row is migrated into the invoice schema, one migration cell per ledger table."),
        );
        let critical_names = ["ledger-rows", "coverage-gate", "schema-rollback", "kiln-firing", "estuary-silt"];
        for name in critical_names {
            put(
                &dir,
                &format!("patterns/{name}.md"),
                Cx::new(name)
                    .title(&format!("{name} guidance"))
                    .description(&format!("{name} guidance for the ledger schema migration"))
                    .tags(&["pattern"])
                    .areas(&["billing"])
                    .critical()
                    .body(&format!("{name} guidance notes, technique and maintenance for a ledger row.")),
            );
        }
        let all: Vec<String> = critical_names.iter().map(|n| format!("docs/knowledge/patterns/{n}.md")).collect();

        for budget in [100000.0, 900.0, 0.0] {
            let manifest = built(&dir, "billing-migration", budget);
            let mut accounted: Vec<String> = entry_paths(&manifest);
            accounted.extend(str_list(&manifest["truncated"]));
            accounted.extend(
                manifest["excluded"].as_array().unwrap().iter().map(|e| e["path"].as_str().unwrap().to_string()),
            );
            accounted.retain(|p| all.contains(p));
            let unique: HashSet<&String> = accounted.iter().collect();
            assert_eq!(unique.len(), accounted.len(), "budget {budget}: a critical is accounted for exactly ONCE: {accounted:?}");
            assert_eq!(
                unique.len(),
                all.len(),
                "budget {budget}: CONSERVATION FAILED — {} criticals exist, {} accounted for",
                all.len(),
                unique.len()
            );
            assert_eq!(manifest["critical_total"], json!(all.len()), "budget {budget}: critical_total states the full population");
        }
    }

    /// Node: 'knowledge context FLOOR: the highest-scoring critical survives a
    /// budget that the plain prefix cut would have evicted it under' (l.1376).
    #[test]
    fn context_floor_keeps_the_top_criticals_a_plain_prefix_cut_would_evict() {
        let (_tmp, dir) = bundle();
        put(
            &dir,
            "tasks/billing/work-item.md",
            Cx::new("billing-migration")
                .ty("bee.work-item")
                .title("Migrate the billing ledger onto the invoice schema")
                .description("Move every ledger row into the new billing schema behind a coverage gate.")
                .tags(&["billing", "ledger", "migration"])
                .areas(&["billing"])
                .bee(
                    "required_context",
                    json!([
                        "areas/billing/ledger-schema.md",
                        "areas/billing/invoice-rows.md",
                        "areas/billing/rollback-runbook.md"
                    ]),
                )
                .body("Every ledger row is migrated into the invoice schema, one migration cell per ledger table."),
        );
        // The required_context chain is deliberately far larger than the floor:
        // under a plain prefix cut it eats the whole budget and every critical
        // is evicted, which is the failure the floor exists to stop.
        for name in ["ledger-schema", "invoice-rows", "rollback-runbook"] {
            put(
                &dir,
                &format!("areas/billing/{name}.md"),
                Cx::new(name)
                    .ty("bee.area")
                    .title(&format!("The {name}"))
                    .description(&format!("{name} reference"))
                    .tags(&["billing"])
                    .areas(&["billing"])
                    .body(&format!("{name} reference material. ").repeat(60)),
            );
        }
        for name in ["rel-ledger-rows", "rel-coverage-gate", "rel-schema-rollback", "irr-kiln-firing"] {
            put(
                &dir,
                &format!("patterns/{name}.md"),
                Cx::new(name)
                    .title(&format!("{name} guidance"))
                    .description(&format!("{name} guidance for the ledger schema migration"))
                    .tags(&["pattern"])
                    .areas(&["billing"])
                    .critical()
                    .body(&format!("{name} guidance notes and technique for a migrated ledger row.")),
            );
        }

        let full = built(&dir, "billing-migration", 100_000.0);
        let work_path = "docs/knowledge/tasks/billing/work-item.md";
        assert_eq!(full["entries"][0]["path"], work_path, "rank 1 is the work item");
        let floor = str_list(&full["floor"]);
        assert_eq!(floor.len(), FLOOR, "the floor is the pinned FLOOR: {floor:?}");
        let entries = full["entries"].as_array().unwrap();
        let top_critical = entries
            .iter()
            .find(|e| e["reason"].as_str().unwrap().starts_with("critical pattern"))
            .expect("a critical must be in entries at a large budget");
        assert!(floor.contains(&top_critical["path"].as_str().unwrap().to_string()), "the highest-scoring critical is in the floor");

        let est = |path: &str| -> f64 {
            entries.iter().find(|e| e["path"] == path).unwrap()["est_tokens"].as_f64().unwrap()
        };
        let work_cost = est(work_path);
        let floor_cost: f64 = floor.iter().map(|p| est(p)).sum();
        let req_cost: f64 = entries
            .iter()
            .filter(|e| e["reason"].as_str().unwrap().contains("required_context"))
            .map(|e| e["est_tokens"].as_f64().unwrap())
            .sum();
        assert!(
            req_cost > floor_cost,
            "the fixture must make the required_context chain the thing that would evict the floor ({req_cost} vs {floor_cost})"
        );

        // Exactly the work item plus the floor.
        let tight = work_cost + floor_cost;
        let cut = built(&dir, "billing-migration", tight);
        assert!(cut["total_est"].as_f64().unwrap() <= tight, "the budget stays a hard ceiling even with a floor");
        let cut_paths = entry_paths(&cut);
        for p in &floor {
            assert!(cut_paths.contains(p), "every floor critical must survive a tight budget; {p} was evicted from {cut_paths:?}");
        }
        assert_eq!(cut_paths[0], work_path, "the work item is never displaced by its own floor");
        assert_eq!(cut_paths.len(), 1 + floor.len(), "under this budget exactly the work item and the floor survive: {cut_paths:?}");
        let truncated = str_list(&cut["truncated"]);
        assert!(
            truncated.iter().any(|p| p.contains("areas/billing/")),
            "the floor must beat the higher-ranked required_context chain: {truncated:?}"
        );
    }

    /// Node: 'knowledge context FAILS when zero_signal_count exceeds the
    /// pinned threshold' (l.1423) + 'the zero-signal guard is inert below the
    /// pinned population floor' (l.1450).
    #[test]
    fn context_zero_signal_fails_above_the_population_floor_and_is_inert_below() {
        let work = || {
            Cx::new("signalless")
                .ty("bee.work-item")
                .title("Reconcile quarterly payroll withholding")
                .description("Withholding reconciliation across payroll periods.")
                .tags(&["payroll"])
                .areas(&["payroll"])
                .body("Payroll withholding reconciliation across quarterly periods, employer contributions included.")
        };
        let void = |topic: &str, i: usize| {
            Cx::new(&format!("void-{i}"))
                .title(&format!("{topic} guidance"))
                .description(&format!("{topic} guidance notes"))
                .tags(&["unrelated"])
                .areas(&["unrelated"])
                .critical()
                .body(&format!("{topic} guidance notes, {topic} technique, {topic} maintenance."))
        };
        let topics = [
            "kubernetes ingress",
            "sourdough hydration",
            "telescope collimation",
            "bicycle derailleur",
            "harpsichord tuning",
            "glacier moraine",
            "origami tessellation",
            "submarine ballast",
            "volcanic tephra",
            "lighthouse fresnel",
            "saffron cultivation",
            "permafrost drilling",
        ];

        let (_tmp, dir) = bundle();
        put(&dir, "tasks/lonely/work-item.md", work());
        for (i, topic) in topics.iter().enumerate() {
            put(&dir, &format!("patterns/void-{i:02}.md"), void(topic, i));
        }
        match build_context_manifest(&dir, "signalless", 100_000.0, &json_raw("100000")) {
            ManifestOut::Thrown(m) => {
                assert!(m.contains("zero_signal"), "the typed code must lead: {m}");
                assert!(m.contains("12 of 12"), "the measured counts must flow into the failure: {m}");
                assert!(m.contains("0.5"), "the pinned ratio must be named: {m}");
            }
            ManifestOut::Built(_) => panic!("an all-zero ranking must FAIL the run"),
            ManifestOut::NeedsNode => panic!("unexpected delegation"),
        }

        // Control: the SAME zero-signal vocabulary, one critical — below
        // ZERO_SIGNAL_MIN_POPULATION the guard is inert, and the count is
        // still reported.
        let (_tmp2, small) = bundle();
        put(&small, "tasks/lonely/work-item.md", work());
        put(&small, "patterns/void-00.md", void(topics[0], 0));
        let manifest = built(&small, "signalless", 100_000.0);
        assert_eq!(manifest["zero_signal_count"], json!(1), "the count is still REPORTED below the floor");
        assert_eq!(manifest["critical_total"], json!(1));
    }

    /// Node: 'knowledge context: relevance ties break DETERMINISTICALLY by
    /// path, and repeat runs are byte-identical' (l.1401).
    #[test]
    fn context_relevance_ties_break_deterministically_by_path() {
        let (_tmp, dir) = bundle();
        put(
            &dir,
            "tasks/twins/work-item.md",
            Cx::new("twins")
                .ty("bee.work-item")
                .title("Twin ranking")
                .description("Two criticals with identical vocabulary must not flap")
                .tags(&["twin"])
                .areas(&["twin"])
                .body("Identical vocabulary twin ranking flap determinism."),
        );
        for name in ["zulu-twin", "alpha-twin"] {
            put(
                &dir,
                &format!("patterns/{name}.md"),
                Cx::new(name)
                    .title("Twin pattern")
                    .description("Identical vocabulary twin")
                    .tags(&["twin"])
                    .areas(&["twin"])
                    .critical()
                    .body("Identical vocabulary twin ranking flap determinism, word for word."),
            );
        }
        let first = built(&dir, "twins", 100_000.0);
        let second = built(&dir, "twins", 100_000.0);
        assert_eq!(
            jsjson::stringify(&first),
            jsjson::stringify(&second),
            "two runs over the same bundle must serialize identically"
        );
        let criticals: Vec<String> = first["entries"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["reason"].as_str().unwrap().starts_with("critical pattern"))
            .map(|e| e["path"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(
            criticals,
            vec!["docs/knowledge/patterns/alpha-twin.md", "docs/knowledge/patterns/zulu-twin.md"],
            "tied scores must order by path"
        );
        // Control: the tie is real — both criticals carry the same score.
        let scores: Vec<&str> = first["entries"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|e| e["reason"].as_str())
            .filter(|r| r.starts_with("critical pattern"))
            .map(|r| r.split("relevance ").nth(1).unwrap().split(',').next().unwrap())
            .collect();
        assert_eq!(scores[0], scores[1], "the fixture must actually tie or the path tie-break proves nothing");
    }

    // ═══ knowledge context: the docs/history/ fallback anchor (D1/D5/D6/D7) ═

    fn write_history(root: &Path, work: &str, name: &str, text: &str) {
        let file = root.join("docs").join("history").join(work).join(name);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }

    /// Node oracle equivalent: D6 — CONTEXT.md alone, plan.md alone, and both
    /// together all resolve; the anchor is entry rank 1 with its real,
    /// non-zero byte size, and no bee.work-item concept is required.
    #[test]
    fn history_anchor_resolves_from_whichever_of_context_and_plan_exist() {
        let (tmp, dir) = bundle();
        let root = tmp.path();
        put(
            &dir,
            "patterns/dispatch.md",
            Cx::new("p-dispatch")
                .title("Dispatch prompt assembly")
                .description("how dispatch prompts are assembled")
                .tags(&["dispatch"])
                .areas(&["dispatch"])
                .critical()
                .body("Dispatch prompts are assembled from templates and rust code."),
        );

        // CONTEXT.md only.
        write_history(root, "ctx-only", "CONTEXT.md", "# Ctx Only Context\n\nDispatch prompts assembled from templates in rust.\n");
        let m = built(&dir, "ctx-only", 20_000.0);
        assert_eq!(m["anchor"]["kind"], json!("history"));
        assert_eq!(m["anchor"]["paths"], json!(["docs/history/ctx-only/CONTEXT.md"]));
        let entries = m["entries"].as_array().unwrap();
        assert_eq!(entries[0]["path"], "docs/history/ctx-only/CONTEXT.md");
        assert_eq!(entries[0]["reason"], "history anchor");
        assert!(entries[0]["bytes"].as_u64().unwrap() > 0, "the anchor must carry its real byte size, never zero");

        // plan.md only.
        write_history(root, "plan-only", "plan.md", "# Plan Only Context\n\nDispatch prompts assembled from templates in rust.\n");
        let m = built(&dir, "plan-only", 20_000.0);
        assert_eq!(m["anchor"]["kind"], json!("history"));
        assert_eq!(m["anchor"]["paths"], json!(["docs/history/plan-only/plan.md"]));
        assert!(m["entries"][0]["bytes"].as_u64().unwrap() > 0);

        // Both present — both paths in the anchor, bytes summed over both.
        write_history(root, "both", "CONTEXT.md", "# Both Context\n\nDispatch prompts assembled from templates in rust.\n");
        write_history(root, "both", "plan.md", "# Both Plan\n\nMore dispatch prompt template detail.\n");
        let m = built(&dir, "both", 20_000.0);
        assert_eq!(m["anchor"]["kind"], json!("history"));
        assert_eq!(
            m["anchor"]["paths"],
            json!(["docs/history/both/CONTEXT.md", "docs/history/both/plan.md"])
        );
        let ctx_bytes = std::fs::metadata(root.join("docs/history/both/CONTEXT.md")).unwrap().len();
        let plan_bytes = std::fs::metadata(root.join("docs/history/both/plan.md")).unwrap().len();
        assert_eq!(m["entries"][0]["bytes"], json!(ctx_bytes + plan_bytes));
    }

    #[test]
    fn history_anchor_ranks_bee_area_concepts_ahead_of_the_criticals() {
        let (tmp, dir) = bundle();
        let root = tmp.path();
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("src/manifest.rs"), "x\n").unwrap();
        put(
            &dir,
            "areas/dispatch/manifest.md",
            Cx::new("a-manifest")
                .ty("bee.area")
                .title("Manifest ranking of area concepts")
                .description("ranks area concepts by relevance against the anchor text")
                .tags(&["dispatch"])
                .areas(&["dispatch"])
                .bee("anchors", json!(["src/manifest.rs"]))
                .body("Area concepts are ranked by relevance against the anchor text, and the manifest keeps three."),
        );
        put(
            &dir,
            "areas/sourdough/hydration.md",
            Cx::new("a-sourdough")
                .ty("bee.area")
                .title("Sourdough hydration")
                .description("baking bread at home")
                .tags(&["baking"])
                .areas(&["baking"])
                .body("Knead the dough, proof it overnight, then bake at a high heat."),
        );
        put(
            &dir,
            "patterns/dispatch.md",
            Cx::new("p-dispatch")
                .title("Dispatch prompts")
                .description("dispatch prompts assembled")
                .tags(&["dispatch"])
                .areas(&["dispatch"])
                .critical()
                .body("Dispatch prompts are assembled from templates in rust."),
        );

        write_history(
            root,
            "ctx-areas",
            "CONTEXT.md",
            "# Dispatch Context\n\nThe manifest ranks area concepts by relevance against the anchor text.\n",
        );
        let m = built(&dir, "ctx-areas", 20_000.0);
        let entries = m["entries"].as_array().unwrap();
        assert_eq!(entries[0]["reason"], "history anchor");
        assert_eq!(entries[1]["path"], "docs/knowledge/areas/dispatch/manifest.md");
        assert!(
            entries[1]["reason"].as_str().unwrap().starts_with("area concept"),
            "the area reason must lead with the area step: {}",
            entries[1]["reason"]
        );
        let paths = entry_paths(&m);
        assert!(
            !paths.iter().any(|p| p.contains("areas/sourdough/hydration.md")),
            "an area scoring 0.0 against the anchor is never selected: {paths:?}"
        );
        let critical_at = entries
            .iter()
            .position(|e| e["reason"].as_str().unwrap().starts_with("critical pattern"))
            .expect("the critical pattern must still make the manifest");
        assert!(critical_at > 1, "the critical pattern comes after the area: {paths:?}");
    }

    #[test]
    fn a_work_item_manifest_is_unchanged_by_bee_area_concepts_it_does_not_require() {
        let (_tmp, dir) = bundle();
        put(
            &dir,
            "tasks/widgets/item.md",
            Cx::new("widgets").ty("bee.work-item").title("Widget work").description("widgets and gears"),
        );
        put(
            &dir,
            "patterns/gears.md",
            Cx::new("p-gears")
                .title("Gears")
                .description("gear teeth mesh")
                .critical()
                .body("Gears mesh with widgets on the shaft."),
        );
        let before = built(&dir, "widgets", 20_000.0);
        put(
            &dir,
            "areas/widgets/gears.md",
            Cx::new("a-gears")
                .ty("bee.area")
                .title("Gears and widgets")
                .description("widgets and gears")
                .body("Gears mesh with widgets on the shaft."),
        );
        let after = built(&dir, "widgets", 20_000.0);
        assert_eq!(
            jsjson::stringify(&before["entries"]),
            jsjson::stringify(&after["entries"]),
            "the work-item arm's entries are untouched by bee.area concepts"
        );
    }

    /// D5: an existing bee.work-item concept always wins over a present
    /// docs/history/ fallback, and its manifest keeps today's shape apart
    /// from the added `anchor` field.
    #[test]
    fn work_item_wins_over_a_present_history_anchor() {
        let (tmp, dir) = bundle();
        let root = tmp.path();
        put(
            &dir,
            "tasks/w1/item.md",
            Cx::new("w1").ty("bee.work-item").title("Widget work").description("widgets and gears"),
        );
        write_history(root, "w1", "CONTEXT.md", "# Should Not Win\n\nThis must never be the anchor.\n");

        let m = built(&dir, "w1", 20_000.0);
        assert_eq!(m["anchor"]["kind"], json!("work-item"));
        assert_eq!(m["anchor"]["paths"], json!(["docs/knowledge/tasks/w1/item.md"]));
        assert_eq!(m["entries"][0]["path"], "docs/knowledge/tasks/w1/item.md");
        assert_eq!(m["entries"][0]["reason"], "work item");
    }

    /// D34ccf18d: knowledge context also resolves the third and last arm —
    /// same kind, same rank-1 sizing discipline as the history arm — when
    /// neither a bee.work-item concept nor a docs/history/<work>/ file
    /// exists but the feature's most recent scribing-ledger entry does.
    #[test]
    fn context_resolves_a_ledger_anchor_when_no_work_item_or_history_exists() {
        let (tmp, dir) = bundle();
        let root = tmp.path();
        put(
            &dir,
            "patterns/dispatch.md",
            Cx::new("p-dispatch")
                .title("Dispatch prompt assembly")
                .description("how dispatch prompts are assembled")
                .tags(&["dispatch"])
                .areas(&["dispatch"])
                .critical()
                .body("Dispatch prompts are assembled from templates and rust code."),
        );
        std::fs::create_dir_all(root.join(".bee").join("logs")).unwrap();
        std::fs::write(
            root.join(".bee").join("logs").join("scribing-runs.jsonl"),
            "{\"ts\":\"2026-08-05T07:00:30.067Z\",\"feature\":\"led-ctx\",\"areas\":[\"dispatch\"]}\n",
        )
        .unwrap();
        std::fs::create_dir_all(root.join(".bee").join("lanes")).unwrap();
        std::fs::write(
            root.join(".bee").join("lanes").join("led-ctx.json"),
            r#"{"schema_version":"1.0","feature":"led-ctx","mode":"small","phase":"compounding","approved_gates":{"context":false,"shape":true,"execution":true,"review":false},"summary":"","next_action":"Merge wt/led-ctx, then close the feature.","created_at":"2026-08-05T06:32:21.769Z","last_scribing_run":{"feature":"led-ctx","date":"2026-08-05","at":"2026-08-05T07:00:30.067Z","areas_synced":["dispatch"],"next_action":"Merge wt/led-ctx, then close the feature."}}"#,
        )
        .unwrap();

        let m = built(&dir, "led-ctx", 20_000.0);
        assert_eq!(m["anchor"]["kind"], json!("ledger"));
        assert_eq!(
            m["anchor"]["paths"],
            json!([".bee/logs/scribing-runs.jsonl", ".bee/lanes/led-ctx.json"])
        );
        let entries = m["entries"].as_array().unwrap();
        assert_eq!(entries[0]["path"], ".bee/logs/scribing-runs.jsonl + .bee/lanes/led-ctx.json");
        assert_eq!(entries[0]["reason"], "ledger anchor");
        assert!(
            entries[0]["bytes"].as_u64().unwrap() > 0,
            "the ledger anchor must size off what it was built from, never zero"
        );
    }

    /// D7: a history anchor has no tags/areas, so a sparse-vocabulary bundle
    /// that would THROW zero_signal under a work-item anchor instead REPORTS
    /// it under a history anchor and still builds.
    #[test]
    fn history_anchor_reports_zero_signal_instead_of_throwing() {
        let void = |topic: &str, i: usize| {
            Cx::new(&format!("void-{i}"))
                .title(&format!("{topic} guidance"))
                .description(&format!("{topic} guidance notes"))
                .tags(&["unrelated"])
                .areas(&["unrelated"])
                .critical()
                .body(&format!("{topic} guidance notes, {topic} technique, {topic} maintenance."))
        };
        let topics = [
            "kubernetes ingress",
            "sourdough hydration",
            "telescope collimation",
            "bicycle derailleur",
            "harpsichord tuning",
            "glacier moraine",
            "origami tessellation",
            "submarine ballast",
            "volcanic tephra",
            "lighthouse fresnel",
            "saffron cultivation",
            "permafrost drilling",
        ];
        let (tmp, dir) = bundle();
        let root = tmp.path();
        for (i, topic) in topics.iter().enumerate() {
            put(&dir, &format!("patterns/void-{i:02}.md"), void(topic, i));
        }
        write_history(root, "quiet-close", "CONTEXT.md", "# Quiet Close\n\nQuarterly payroll withholding reconciliation.\n");

        match build_context_manifest(&dir, "quiet-close", 100_000.0, &json_raw("100000")) {
            ManifestOut::Built(m) => {
                assert_eq!(m["anchor"]["kind"], json!("history"));
                assert_eq!(m["zero_signal_count"], json!(12), "the count is still REPORTED under a history anchor");
            }
            ManifestOut::Thrown(msg) => panic!("a history anchor must report zero_signal, never throw it: {msg}"),
            ManifestOut::NeedsNode => panic!("unexpected delegation"),
        }
    }

    // ═══ host repo docs/knowledge bundle: real-bundle link integrity ═══════

    /// This crate is vendored into other repos by onboarding (AGENTS.md), so
    /// a checkout that carries no `docs/knowledge` bundle is a normal
    /// outside-repo posture, never a failure — the walk from
    /// CARGO_MANIFEST_DIR up through its ancestors either finds the host
    /// repo's bundle or the test skips with a named reason.
    #[test]
    fn repo_docs_knowledge_bundle_carries_no_dangling_body_links() {
        let start = Path::new(env!("CARGO_MANIFEST_DIR"));
        let Some(bundle_dir) = start.ancestors().map(|a| a.join("docs/knowledge")).find(|p| p.is_dir()) else {
            eprintln!(
                "skip: no docs/knowledge bundle found walking up from {} — this checkout carries no host repo docs (crate runs outside the bee repo)",
                start.display()
            );
            return;
        };
        let report = check_bundle(&bundle_dir, false)
            .expect("the host repo's own docs/knowledge bundle must not need Node delegation");
        let mut dangling: Vec<&Value> = of_code(&report.warnings, "dangling_md_link");
        dangling.extend(of_code(&report.warnings, "dangling_wiki_link"));
        assert!(
            dangling.is_empty(),
            "docs/knowledge carries {} dangling body link(s):\n{}",
            dangling.len(),
            dangling
                .iter()
                .map(|f| format!(
                    "  {} [{}]: {}",
                    f["file"].as_str().unwrap_or("?"),
                    f["code"].as_str().unwrap_or("?"),
                    msg(f)
                ))
                .collect::<Vec<_>>()
                .join("\n")
        );
    }

    // ═══ ownership loader and glob matching (D1/D4) ═════════════════════════

    #[test]
    fn load_ownership_collects_areas_and_homed_rules_including_agents_md() {
        let (tmp, dir) = bundle();
        let root = tmp.path();

        put(
            &dir,
            "areas/auth/overview.md",
            Cx::new("auth-overview")
                .ty("bee.area")
                .bee("areas", json!(["auth"]))
                .bee("owns.code", json!(["src/auth/*", "src/login.rs"]))
                .bee("owns.skills", json!(["skills/auth/**"]))
                .bee("owns.tests", json!(["tests/auth_tests.rs"]))
                .body("Auth overview"),
        );

        put(
            &dir,
            "areas/auth/token.md",
            Cx::new("auth-token")
                .ty("bee.area")
                .bee("areas", json!(["auth"]))
                .bee("applied_at", json!(["skills/auth/SKILL.md", "src/auth/token.rs"]))
                .body("<!-- rule: auth-token-entropy -->\nToken entropy rule\n<!-- /rule -->"),
        );

        put(
            &dir,
            "areas/doctrine/router.md",
            Cx::new("doctrine-router")
                .ty("bee.area")
                .bee("areas", json!(["doctrine"]))
                .body(
                    "## AGENTS.md rule homes\n\n- `agents-discipline-rule` (AGENTS.md § Test):\n  - applied_at:\n    - `skills/demo/SKILL.md`\n    - `docs/specs/demo.md`\n- `agents-leader-rule` (packages/bee/playbooks/demo.md § Demo):\n  spoken: a leader rule\n  - applied_at:\n    - `skills/demo/SKILL.md`\n",
                ),
        );

        let ownership = load_ownership(root);

        // Check area
        let auth_area = ownership.areas.get("auth").expect("auth area must be present");
        assert_eq!(auth_area.area, "auth");
        assert_eq!(auth_area.code, vec!["src/auth/*", "src/login.rs"]);
        assert_eq!(auth_area.skills, vec!["skills/auth/**"]);
        assert_eq!(auth_area.tests, vec!["tests/auth_tests.rs"]);

        // Check homed rule in concept
        let token_rule = ownership
            .rules
            .iter()
            .find(|r| r.rule == "auth-token-entropy")
            .expect("auth-token-entropy must be found");
        assert_eq!(token_rule.home, "docs/knowledge/areas/auth/token.md");
        assert_eq!(token_rule.areas, vec!["auth"]);
        assert_eq!(
            token_rule.applied_at,
            vec!["skills/auth/SKILL.md", "src/auth/token.rs"]
        );

        // Check AGENTS.md homed rule
        let agents_rule = ownership
            .rules
            .iter()
            .find(|r| r.rule == "agents-discipline-rule")
            .expect("agents-discipline-rule must be found");
        assert_eq!(agents_rule.home, "AGENTS.md");
        assert_eq!(agents_rule.areas, vec!["doctrine"]);
        let leader_rule = ownership
            .rules
            .iter()
            .find(|r| r.rule == "agents-leader-rule")
            .expect("agents-leader-rule must be found");
        assert_eq!(leader_rule.home, "packages/bee/playbooks/demo.md");
        assert_eq!(leader_rule.applied_at, vec!["skills/demo/SKILL.md"]);
        assert_eq!(
            agents_rule.applied_at,
            vec!["skills/demo/SKILL.md", "docs/specs/demo.md"]
        );
    }

    #[test]
    fn matches_owned_evaluates_exact_trailing_and_glob_patterns() {
        let code_patterns = vec![
            "packages/bee-rs/crates/bee/src/verbs/decisions/*".to_string(),
            "packages/bee-rs/crates/bee/src/main.rs".to_string(),
            "skills/**".to_string(),
            "crates/*/src/lib.rs".to_string(),
        ];

        // Exact match
        assert!(matches_owned(
            &code_patterns,
            "packages/bee-rs/crates/bee/src/main.rs"
        ));

        // Trailing /* match
        assert!(matches_owned(
            &code_patterns,
            "packages/bee-rs/crates/bee/src/verbs/decisions/verbs_read.rs"
        ));

        // Trailing /** match
        assert!(matches_owned(
            &code_patterns,
            "skills/bee-hive/references/gates.md"
        ));

        // Wildcard segment match
        assert!(matches_owned(&code_patterns, "crates/foo/src/lib.rs"));

        // Negative cases
        assert!(!matches_owned(
            &code_patterns,
            "packages/bee-rs/crates/bee/src/verbs/cells/handlers_close.rs"
        ));
        assert!(!matches_owned(&code_patterns, "docs/knowledge/overview.md"));
    }

mod freshness_tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::process::Command;

    fn git(dir: &Path, args: &[&str]) -> String {
        let out = Command::new("git").args(args).current_dir(dir).output().unwrap();
        assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    fn put(root: &Path, rel: &str, body: &str) {
        let file = join_rel(root, rel);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, body).unwrap();
    }

    fn read(root: &Path, rel: &str) -> String {
        std::fs::read_to_string(join_rel(root, rel)).unwrap()
    }

    fn commit(root: &Path, message: &str) -> String {
        git(root, &["add", "-A"]);
        git(root, &["commit", "-q", "-m", message]);
        git(root, &["rev-parse", "HEAD"])
    }

    fn init_repo(root: &Path) {
        std::fs::create_dir_all(root).unwrap();
        git(root, &["init", "-q"]);
        git(root, &["symbolic-ref", "HEAD", "refs/heads/main"]);
        git(root, &["config", "user.email", "fresh@example.com"]);
        git(root, &["config", "user.name", "freshness tests"]);
        git(root, &["config", "commit.gpgsign", "false"]);
        put(root, ".bee/onboarding.json", "{}\n");
        put(root, ".bee/config.json", "{}\n");
    }

    fn concept(id: &str, anchors: Option<&[&str]>, verified: Option<&str>, body: &str) -> String {
        let mut text = format!(
            "---\ntype: bee.area\ntitle: {id}\ndescription: {id} area\nbee:\n  id: {id}\n  lifecycle: active\n"
        );
        if let Some(list) = anchors {
            text.push_str(&format!("  anchors: [{}]\n", list.join(", ")));
        }
        if let Some(vc) = verified {
            text.push_str(&format!("  verified_at: 2026-01-01\n  verified_commit: {vc}\n"));
        }
        text.push_str("---\n");
        text.push_str(body);
        text
    }

    fn bees_of(checkout: &Path) -> Vec<(String, Map<String, Value>)> {
        let dir = checkout.join("docs").join("knowledge");
        collect_concepts(&dir)
            .unwrap()
            .into_iter()
            .map(|c| (c.path.clone(), bee_of(&c.data)))
            .collect()
    }

    fn grade_all(checkout: &Path) -> BTreeMap<String, Grade> {
        let bees = bees_of(checkout);
        let refs: Vec<(&str, &Map<String, Value>)> = bees.iter().map(|(p, b)| (p.as_str(), b)).collect();
        grade_bundle(checkout, &refs)
    }

    fn area_path(name: &str) -> String {
        format!("docs/knowledge/areas/demo/{name}.md")
    }

    struct Cwd {
        _lock: std::sync::MutexGuard<'static, ()>,
        orig: PathBuf,
    }

    impl Cwd {
        fn enter(path: &Path) -> Self {
            let lock = crate::verbs::drivers::TEST_CWD_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let orig = std::env::current_dir().unwrap();
            std::env::set_current_dir(path).unwrap();
            Self { _lock: lock, orig }
        }
    }

    impl Drop for Cwd {
        fn drop(&mut self) {
            let _ = std::env::set_current_dir(&self.orig);
        }
    }

    fn run_verb(args: &[&str]) -> Option<ExitCode> {
        let mut argv: Vec<OsString> = vec![OsString::from("knowledge")];
        argv.extend(args.iter().map(OsString::from));
        try_native(&argv, Instant::now())
    }

    fn four_grade_repo(root: &Path) -> String {
        init_repo(root);
        put(root, "src/a.rs", "a1\n");
        put(root, "src/b.rs", "b1\n");
        let first = commit(root, "code");
        put(root, &area_path("conf"), &concept("conf", Some(&["src/a.rs"]), Some(&first), "Body.\n"));
        put(root, &area_path("susp"), &concept("susp", Some(&["src/b.rs"]), Some(&first), "Body.\n"));
        put(root, &area_path("orph"), &concept("orph", Some(&["src/gone.rs"]), Some(&first), "Body.\n"));
        put(root, &area_path("unv"), &concept("unv", Some(&["src/a.rs"]), None, "Body.\n"));
        put(root, &area_path("anchorless"), &concept("anchorless", None, None, "Body.\n"));
        commit(root, "concepts");
        put(root, "src/b.rs", "b2\n");
        commit(root, "change b");
        first
    }

    #[test]
    fn each_of_the_four_grades_is_derived_from_anchors_and_git() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("repo");
        let first = four_grade_repo(&root);
        let graded = grade_all(&root);

        let conf = &graded["areas/demo/conf.md"];
        assert_eq!(conf.grade, CONFIRMED);
        assert_eq!(conf.verified_commit.as_deref(), Some(first.as_str()));
        assert_eq!(conf.verified_at.as_deref(), Some("2026-01-01"));
        assert!(conf.changed.is_empty());

        let susp = &graded["areas/demo/susp.md"];
        assert_eq!(susp.grade, SUSPECT);
        assert_eq!(susp.changed, vec!["src/b.rs".to_string()]);

        let orph = &graded["areas/demo/orph.md"];
        assert_eq!(orph.grade, ORPHAN);
        assert!(orph.reason.as_deref().unwrap().contains("src/gone.rs"));

        let unv = &graded["areas/demo/unv.md"];
        assert_eq!(unv.grade, UNVERIFIED);
        assert!(unv.reason.as_deref().unwrap().contains("verified_commit"));

        let anchorless = &graded["areas/demo/anchorless.md"];
        assert_eq!(anchorless.grade, UNVERIFIED);
        assert!(anchorless.reason.as_deref().unwrap().contains("bee.anchors"));
    }

    #[test]
    fn grade_concept_matches_the_bundle_pass() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("repo");
        four_grade_repo(&root);
        let bees = bees_of(&root);
        let (rel, bee) = bees.iter().find(|(p, _)| p.ends_with("susp.md")).unwrap();
        let grade = grade_concept(&root, rel, bee);
        assert_eq!(grade.grade, SUSPECT);
        assert_eq!(grade.changed, vec!["src/b.rs".to_string()]);
    }

    #[test]
    fn an_anchor_changed_in_a_commit_that_also_touched_the_concept_is_confirmed() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("repo");
        init_repo(&root);
        put(&root, "src/a.rs", "a1\n");
        let first = commit(&root, "code");
        put(&root, &area_path("x"), &concept("x", Some(&["src/a.rs"]), Some(&first), "Body.\n"));
        commit(&root, "concept");
        put(&root, "src/a.rs", "a2\n");
        put(&root, &area_path("x"), &concept("x", Some(&["src/a.rs"]), Some(&first), "Body, edited.\n"));
        commit(&root, "code and concept together");
        assert_eq!(grade_all(&root)["areas/demo/x.md"].grade, CONFIRMED);

        put(&root, "src/a.rs", "a3\n");
        commit(&root, "code alone");
        let after = grade_all(&root);
        assert_eq!(after["areas/demo/x.md"].grade, SUSPECT);
        assert_eq!(after["areas/demo/x.md"].changed, vec!["src/a.rs".to_string()]);
    }

    #[test]
    fn a_sha_that_is_not_an_ancestor_of_head_is_unverified_with_a_reason() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("repo");
        init_repo(&root);
        put(&root, "src/a.rs", "a1\n");
        commit(&root, "code");
        git(&root, &["checkout", "-q", "-b", "side"]);
        put(&root, "src/side.rs", "s\n");
        let side = commit(&root, "side only");
        git(&root, &["checkout", "-q", "main"]);
        let unknown = "0123456789abcdef0123456789abcdef01234567";
        put(&root, &area_path("off"), &concept("off", Some(&["src/a.rs"]), Some(&side), "Body.\n"));
        put(&root, &area_path("ghost"), &concept("ghost", Some(&["src/a.rs"]), Some(unknown), "Body.\n"));
        commit(&root, "concepts");

        let graded = grade_all(&root);
        let off = &graded["areas/demo/off.md"];
        assert_eq!(off.grade, UNVERIFIED);
        assert!(off.reason.as_deref().unwrap().contains("not an ancestor"));
        let ghost = &graded["areas/demo/ghost.md"];
        assert_eq!(ghost.grade, UNVERIFIED);
        assert!(ghost.reason.as_deref().unwrap().contains("unknown to git"));
    }

    #[test]
    fn a_checkout_without_git_grades_unverified_with_a_reason() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("plain");
        put(&root, "src/a.rs", "a\n");
        put(
            &root,
            &area_path("x"),
            &concept("x", Some(&["src/a.rs"]), Some("0123456789abcdef0123456789abcdef01234567"), "Body.\n"),
        );
        let grade = &grade_all(&root)["areas/demo/x.md"];
        assert_eq!(grade.grade, UNVERIFIED);
        assert!(grade.reason.as_deref().unwrap().contains("not a git repository"));
    }

    #[test]
    fn a_merge_commit_that_brings_in_an_anchor_change_is_seen() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("repo");
        init_repo(&root);
        put(&root, "src/a.rs", "a1\n");
        put(&root, "src/other.rs", "o1\n");
        let first = commit(&root, "code");
        put(&root, &area_path("x"), &concept("x", Some(&["src/a.rs"]), Some(&first), "Body.\n"));
        put(&root, &area_path("calm"), &concept("calm", Some(&["src/other.rs"]), Some(&first), "Body.\n"));
        commit(&root, "concepts");
        git(&root, &["checkout", "-q", "-b", "feature"]);
        put(&root, "src/a.rs", "a2\n");
        commit(&root, "feature change");
        git(&root, &["checkout", "-q", "main"]);
        put(&root, "notes.txt", "n\n");
        commit(&root, "unrelated on main");
        git(&root, &["merge", "-q", "--no-ff", "feature", "-m", "merge feature"]);

        let graded = grade_all(&root);
        assert_eq!(graded["areas/demo/x.md"].grade, SUSPECT);
        assert_eq!(graded["areas/demo/x.md"].changed, vec!["src/a.rs".to_string()]);
        assert_eq!(graded["areas/demo/calm.md"].grade, CONFIRMED);
    }

    #[test]
    fn many_concepts_with_distinct_verified_commits_grade_in_one_pass() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("repo");
        init_repo(&root);
        let mut shas = Vec::new();
        for n in 0..6 {
            put(&root, &format!("src/f{n}.rs"), "v1\n");
            shas.push(commit(&root, &format!("f{n}")));
        }
        for (n, sha) in shas.iter().enumerate() {
            put(
                &root,
                &area_path(&format!("c{n}")),
                &concept(&format!("c{n}"), Some(&[format!("src/f{n}.rs").as_str()]), Some(sha), "Body.\n"),
            );
        }
        commit(&root, "concepts");
        put(&root, "src/f3.rs", "v2\n");
        commit(&root, "touch f3");

        let graded = grade_all(&root);
        for n in 0..6 {
            let want = if n == 3 { SUSPECT } else { CONFIRMED };
            assert_eq!(graded[&format!("areas/demo/c{n}.md")].grade, want, "c{n}");
        }
    }

    fn merged_branch_repo(root: &Path) -> (String, String, String) {
        init_repo(root);
        put(root, "src/a.rs", "a1\n");
        put(root, "src/b.rs", "b1\n");
        let base = commit(root, "base");
        git(root, &["checkout", "-q", "-b", "side"]);
        put(root, "src/a.rs", "a2\n");
        let side_one = commit(root, "side changes a");
        put(root, "src/side.rs", "s\n");
        let side_two = commit(root, "side adds a file");
        git(root, &["checkout", "-q", "main"]);
        put(root, "notes.txt", "n\n");
        commit(root, "main moves on");
        git(root, &["merge", "-q", "--no-ff", "side", "-m", "merge side"]);
        let _ = side_two;
        (base, side_one, git(root, &["rev-parse", "HEAD"]))
    }

    #[test]
    fn a_verified_commit_on_a_merged_branch_is_not_suspect_for_changes_that_precede_it() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("repo");
        let (base, side_one, _) = merged_branch_repo(&root);
        put(&root, &area_path("onside"), &concept("onside", Some(&["src/a.rs"]), Some(&side_one), "Body.\n"));
        put(&root, &area_path("early"), &concept("early", Some(&["src/b.rs"]), Some(&base), "Body.\n"));
        commit(&root, "concepts");

        let graded = grade_all(&root);
        assert_eq!(graded["areas/demo/onside.md"].grade, CONFIRMED, "{:?}", graded["areas/demo/onside.md"].changed);
        assert_eq!(graded["areas/demo/early.md"].grade, CONFIRMED);
    }

    #[test]
    fn an_anchor_change_on_the_merged_branch_after_the_verified_commit_is_suspect() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("repo");
        let (base, side_one, _) = merged_branch_repo(&root);
        put(&root, &area_path("early_a"), &concept("early_a", Some(&["src/a.rs"]), Some(&base), "Body.\n"));
        put(&root, &area_path("dir"), &concept("dir", Some(&["src"]), Some(&side_one), "Body.\n"));
        put(&root, &area_path("calm"), &concept("calm", Some(&["src/b.rs"]), Some(&side_one), "Body.\n"));
        commit(&root, "concepts");

        let graded = grade_all(&root);
        assert_eq!(graded["areas/demo/early_a.md"].grade, SUSPECT);
        assert_eq!(graded["areas/demo/early_a.md"].changed, vec!["src/a.rs".to_string()]);
        assert_eq!(graded["areas/demo/dir.md"].grade, SUSPECT);
        assert_eq!(graded["areas/demo/calm.md"].grade, CONFIRMED);
    }

    #[test]
    fn a_merge_commit_that_edits_an_anchor_in_its_own_tree_makes_the_concept_suspect() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("repo");
        init_repo(&root);
        put(&root, "src/a.rs", "a1\n");
        put(&root, "src/b.rs", "b1\n");
        let base = commit(&root, "base");
        git(&root, &["checkout", "-q", "-b", "side"]);
        put(&root, "src/side.rs", "s\n");
        commit(&root, "side adds a file");
        git(&root, &["checkout", "-q", "main"]);
        put(&root, "notes.txt", "n\n");
        commit(&root, "main moves on");
        git(&root, &["merge", "-q", "--no-ff", "--no-commit", "side"]);
        put(&root, "src/a.rs", "a-evil\n");
        git(&root, &["add", "-A"]);
        git(&root, &["commit", "-q", "-m", "merge side with an edit"]);
        put(&root, &area_path("evil"), &concept("evil", Some(&["src/a.rs"]), Some(&base), "Body.\n"));
        put(&root, &area_path("calm"), &concept("calm", Some(&["src/b.rs"]), Some(&base), "Body.\n"));
        commit(&root, "concepts");

        let graded = grade_all(&root);
        assert_eq!(graded["areas/demo/evil.md"].grade, SUSPECT);
        assert_eq!(graded["areas/demo/evil.md"].changed, vec!["src/a.rs".to_string()]);
        assert_eq!(graded["areas/demo/calm.md"].grade, CONFIRMED);
    }

    #[test]
    fn verified_commits_from_unrelated_histories_joined_into_head_stay_graded() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("repo");
        init_repo(&root);
        put(&root, "src/a.rs", "a1\n");
        put(&root, "src/b.rs", "b1\n");
        let main_root = commit(&root, "main root");
        git(&root, &["checkout", "-q", "--orphan", "other"]);
        git(&root, &["rm", "-rf", "-q", "."]);
        put(&root, "lib/c.rs", "c1\n");
        let other_root = commit(&root, "other root");
        put(&root, "lib/c.rs", "c2\n");
        commit(&root, "other changes c");
        git(&root, &["checkout", "-q", "main"]);
        git(&root, &["merge", "-q", "--allow-unrelated-histories", "--no-ff", "other", "-m", "join other"]);
        put(&root, "src/b.rs", "b2\n");
        commit(&root, "main changes b");
        put(&root, &area_path("main_calm"), &concept("main_calm", Some(&["src/a.rs"]), Some(&main_root), "Body.\n"));
        put(&root, &area_path("main_stale"), &concept("main_stale", Some(&["src/b.rs"]), Some(&main_root), "Body.\n"));
        put(&root, &area_path("other_stale"), &concept("other_stale", Some(&["lib/c.rs"]), Some(&other_root), "Body.\n"));
        put(&root, &area_path("other_calm"), &concept("other_calm", Some(&["src/a.rs"]), Some(&other_root), "Body.\n"));
        commit(&root, "concepts");

        let graded = grade_all(&root);
        for name in ["main_calm", "main_stale", "other_stale", "other_calm"] {
            let g = &graded[&format!("areas/demo/{name}.md")];
            assert_ne!(g.grade, UNVERIFIED, "{name}: {:?}", g.reason);
        }
        assert_eq!(graded["areas/demo/main_calm.md"].grade, CONFIRMED);
        assert_eq!(graded["areas/demo/main_stale.md"].grade, SUSPECT);
        assert_eq!(graded["areas/demo/main_stale.md"].changed, vec!["src/b.rs".to_string()]);
        assert_eq!(graded["areas/demo/other_stale.md"].grade, SUSPECT);
        assert_eq!(graded["areas/demo/other_stale.md"].changed, vec!["lib/c.rs".to_string()]);
        assert_eq!(graded["areas/demo/other_calm.md"].grade, SUSPECT);

        let (calls, _) = counted_calls(&root, &[&main_root, &other_root]);
        assert_eq!((calls_to(&calls, "log"), calls_to(&calls, "merge-base")), (1, 1), "{calls:?}");
    }

    #[test]
    fn a_directory_anchor_covers_every_file_under_it_and_nothing_beside_it() {
        assert!(anchor_covers("src", "src/a.rs"));
        assert!(anchor_covers("./src/", "src/deep/a.rs"));
        assert!(anchor_covers("src/a.rs", "src/a.rs"));
        assert!(!anchor_covers("src", "src2/a.rs"));
        assert!(!anchor_covers("src/a.rs", "src/a.rs.bak"));
    }

    fn counted_calls(root: &Path, vcs: &[&str]) -> (Vec<Vec<String>>, BTreeMap<String, Grade>) {
        let mut text_concepts: Vec<(String, Map<String, Value>)> = Vec::new();
        for (n, vc) in vcs.iter().enumerate() {
            let rel = format!("areas/demo/k{n}.md");
            put(root, &format!("docs/knowledge/{rel}"), &concept(&format!("k{n}"), Some(&["src/a.rs"]), Some(vc), "Body.\n"));
            text_concepts.push((rel, bee_of(&parse_concept_data(root, n))));
        }
        let refs: Vec<(&str, &Map<String, Value>)> = text_concepts.iter().map(|(p, b)| (p.as_str(), b)).collect();
        let calls: std::cell::RefCell<Vec<Vec<String>>> = std::cell::RefCell::new(Vec::new());
        let runner = |cwd: &Path, args: &[&str]| {
            calls.borrow_mut().push(args.iter().map(|a| a.to_string()).collect());
            crate::verbs::worktree::run_git(cwd, args)
        };
        let graded = grade_bundle_with(root, &refs, &runner);
        (calls.into_inner(), graded)
    }

    fn parse_concept_data(root: &Path, n: usize) -> Map<String, Value> {
        let text = read(root, &format!("docs/knowledge/areas/demo/k{n}.md"));
        match parse_frontmatter(&text) {
            Fm::Parsed { data, .. } => data,
            _ => panic!("fixture concept does not parse"),
        }
    }

    fn calls_to(calls: &[Vec<String>], verb: &str) -> usize {
        calls.iter().filter(|c| c.iter().any(|a| a == verb)).count()
    }

    #[test]
    fn grading_a_bundle_costs_one_log_and_at_most_one_merge_base_per_distinct_verified_commit() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("repo");
        init_repo(&root);
        let mut shas = Vec::new();
        for n in 0..3 {
            put(&root, "src/a.rs", &format!("v{n}\n"));
            shas.push(commit(&root, &format!("c{n}")));
        }
        let first_zero = "0000000000000000000000000000000000000001";
        let last_f = "ffffffffffffffffffffffffffffffffffffffff";

        let (calls, graded) = counted_calls(&root, &[&shas[0]]);
        assert_eq!((calls_to(&calls, "log"), calls_to(&calls, "merge-base")), (1, 0), "{calls:?}");
        assert_eq!(graded["areas/demo/k0.md"].grade, SUSPECT);

        let (calls, _) = counted_calls(&root, &[&shas[0], &shas[1]]);
        assert_eq!((calls_to(&calls, "log"), calls_to(&calls, "merge-base")), (1, 1), "{calls:?}");

        for unknown in [first_zero, last_f] {
            let vcs = [shas[0].as_str(), shas[1].as_str(), unknown];
            let (calls, graded) = counted_calls(&root, &vcs);
            assert_eq!(calls_to(&calls, "log"), 1, "{calls:?}");
            assert!(calls_to(&calls, "merge-base") <= 3, "{calls:?}");
            assert_eq!(calls.len(), calls_to(&calls, "log") + calls_to(&calls, "merge-base"), "{calls:?}");
            assert_eq!(graded["areas/demo/k2.md"].grade, UNVERIFIED);
            assert!(graded["areas/demo/k2.md"].reason.as_deref().unwrap().contains("unknown to git"));
            assert_eq!(graded["areas/demo/k0.md"].grade, SUSPECT);
            assert_eq!(graded["areas/demo/k1.md"].grade, SUSPECT);
        }

        let only_unknown = [first_zero];
        let (calls, graded) = counted_calls(&root, &only_unknown);
        assert!(calls.len() <= 1, "{calls:?}");
        assert!(graded["areas/demo/k0.md"].reason.as_deref().unwrap().contains("unknown to git"));
    }

    fn seed_repo(root: &Path) {
        init_repo(root);
        put(root, "src/a.rs", "a\n");
        put(root, "src/b.rs", "b\n");
        put(root, "src/generated/g.rs", "g\n");
        put(root, "docs/guide.md", "g\n");
        put(
            root,
            &area_path("plain"),
            &concept(
                "plain",
                None,
                None,
                "See `src/a.rs` and `src/a.rs:12`, also `docs/guide.md`, `src/generated/g.rs`, `.bee/config.json`, `missing/z.rs`, `not a path`.\n\n```\n`src/b.rs`\n```\n",
            ),
        );
        put(
            root,
            &area_path("kept"),
            &concept("kept", Some(&["src/b.rs"]), None, "Mentions `src/a.rs` too.\n"),
        );
        put(root, &area_path("bare"), &concept("bare", None, None, "No paths here, only `word`.\n"));
        put(root, "docs/knowledge/patterns/pat.md", "---\ntype: bee.pattern\ntitle: pat\ndescription: pat\nbee:\n  id: pat-1\n  lifecycle: active\n---\nUses `src/a.rs`.\n");
        commit(root, "seed fixture");
        put(
            root,
            &area_path("fresh"),
            &concept("fresh", None, None, "Untracked yet, uses `src/b.rs`.\n"),
        );
    }

    #[test]
    fn seed_anchors_writes_anchors_and_a_baseline_only_where_anchors_are_absent() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("repo");
        seed_repo(&root);
        let plain_before = read(&root, &area_path("plain"));
        let kept_before = read(&root, &area_path("kept"));
        let bare_before = read(&root, &area_path("bare"));
        let pattern_before = read(&root, "docs/knowledge/patterns/pat.md");

        let _cwd = Cwd::enter(&root);
        assert_eq!(run_verb(&["seed-anchors", "--dry-run"]), Some(ExitCode::SUCCESS));
        assert_eq!(read(&root, &area_path("plain")), plain_before, "--dry-run must not write");

        assert_eq!(run_verb(&["seed-anchors"]), Some(ExitCode::SUCCESS));
        let plain = bees_of(&root).into_iter().find(|(p, _)| p.ends_with("plain.md")).unwrap().1;
        assert_eq!(plain["anchors"], json!(["src/a.rs"]));
        let seeded_at = git(&root, &["log", "-1", "--format=%H", "--", &area_path("plain")]);
        assert_eq!(plain["verified_commit"], json!(seeded_at));
        let day = git(&root, &["log", "-1", "--format=%cs", "--", &area_path("plain")]);
        assert_eq!(plain["verified_at"], json!(day));

        assert_eq!(read(&root, &area_path("kept")), kept_before, "a concept with anchors is never rewritten");
        assert_eq!(read(&root, &area_path("bare")), bare_before, "zero resolving paths leaves the file alone");
        assert_eq!(read(&root, "docs/knowledge/patterns/pat.md"), pattern_before, "patterns are never seeded");

        let fresh = bees_of(&root).into_iter().find(|(p, _)| p.ends_with("fresh.md")).unwrap().1;
        assert_eq!(fresh["anchors"], json!(["src/b.rs"]));
        assert!(!fresh.contains_key("verified_commit"), "a concept with no commit gets anchors only");

        let report = check_bundle(&root.join("docs").join("knowledge"), false).unwrap();
        assert!(
            report.warnings.iter().all(|w| w["code"] != "not_canonical"),
            "seeded files must stay canonical: {:?}",
            report.warnings
        );
        assert!(report.okf_errors.is_empty() && report.profile_errors.is_empty());

        let seeded_plain = read(&root, &area_path("plain"));
        assert_eq!(run_verb(&["seed-anchors"]), Some(ExitCode::SUCCESS));
        assert_eq!(read(&root, &area_path("plain")), seeded_plain, "re-running is a no-op for anchored concepts");
    }

    fn confirm_repo(root: &Path) -> (String, String) {
        init_repo(root);
        put(root, "src/a.rs", "a1\n");
        put(root, "src/b.rs", "b1\n");
        let first = commit(root, "code");
        put(root, &area_path("one"), &concept("one", Some(&["src/a.rs"]), Some(&first), "Body.\n"));
        put(root, &area_path("two"), &concept("two", Some(&["src/a.rs", "src/b.rs"]), Some(&first), "Body.\n"));
        put(root, &area_path("three"), &concept("three", Some(&["src/b.rs"]), Some(&first), "Body.\n"));
        put(root, &area_path("gone"), &concept("gone", Some(&["src/gone.rs"]), Some(&first), "Body.\n"));
        put(root, &area_path("bare"), &concept("bare", None, None, "Body.\n"));
        commit(root, "concepts");
        put(root, "src/a.rs", "a2\n");
        let head = commit(root, "change a");
        (first, head)
    }

    fn field(root: &Path, name: &str, key: &str) -> Option<String> {
        let bees = bees_of(root);
        let (_, bee) = bees.iter().find(|(p, _)| p.ends_with(&format!("/{name}.md")))?;
        bee.get(key).and_then(Value::as_str).map(str::to_string)
    }

    #[test]
    fn confirm_stamps_both_fields_by_id_and_by_path() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("repo");
        let (first, head) = confirm_repo(&root);
        let today = chrono::Utc::now().format("%Y-%m-%d").to_string();
        let _cwd = Cwd::enter(&root);

        assert_eq!(grade_all(&root)["areas/demo/one.md"].grade, SUSPECT);
        assert_eq!(run_verb(&["confirm", "--id", "one"]), Some(ExitCode::SUCCESS));
        assert_eq!(field(&root, "one", "verified_commit"), Some(head.clone()));
        assert_eq!(field(&root, "one", "verified_at"), Some(today.clone()));
        assert_eq!(grade_all(&root)["areas/demo/one.md"].grade, CONFIRMED);
        assert_eq!(field(&root, "two", "verified_commit"), Some(first.clone()));

        assert_eq!(run_verb(&["confirm", "--path", "src/b.rs"]), Some(ExitCode::SUCCESS));
        assert_eq!(field(&root, "two", "verified_commit"), Some(head.clone()));
        assert_eq!(field(&root, "three", "verified_commit"), Some(head.clone()));
        assert_eq!(field(&root, "gone", "verified_commit"), Some(first.clone()));
        assert_eq!(field(&root, "two", "verified_at"), Some(today.clone()));

        assert_eq!(run_verb(&["confirm", "--id", "two", "--id", "gone"]), Some(ExitCode::SUCCESS));
        assert_eq!(field(&root, "gone", "verified_commit"), Some(head.clone()));

        let report = check_bundle(&root.join("docs").join("knowledge"), false).unwrap();
        assert!(report.warnings.iter().all(|w| w["code"] != "not_canonical"), "{:?}", report.warnings);
    }

    #[test]
    fn confirm_never_clears_an_orphan() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("repo");
        let (_, head) = confirm_repo(&root);
        let _cwd = Cwd::enter(&root);
        assert_eq!(run_verb(&["confirm", "--id", "gone"]), Some(ExitCode::SUCCESS));
        assert_eq!(field(&root, "gone", "verified_commit"), Some(head));
        let grade = &grade_all(&root)["areas/demo/gone.md"];
        assert_eq!(grade.grade, ORPHAN);
        assert!(orphan_anchor_message(grade).contains("fix bee.anchors"));
    }

    #[test]
    fn every_confirm_refusal_names_its_remedy() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("repo");
        confirm_repo(&root);
        let concepts = load_areas(&root.join("docs").join("knowledge")).unwrap();
        let none: Vec<String> = Vec::new();

        let unknown = confirm_targets(&concepts, &["nope".to_string()], None).unwrap_err();
        assert_eq!(unknown, "no concept with bee.id nope — bee knowledge list");

        let anchorless = confirm_targets(&concepts, &["bare".to_string()], None).unwrap_err();
        assert_eq!(
            anchorless,
            "docs/knowledge/areas/demo/bare.md has no bee.anchors — run bee knowledge seed-anchors or add anchors"
        );

        let no_path = confirm_targets(&concepts, &none, Some("src/never.rs")).unwrap_err();
        assert_eq!(no_path, "no concept anchors src/never.rs");

        let before = read(&root, &area_path("one"));
        let _cwd = Cwd::enter(&root);
        assert_ne!(run_verb(&["confirm", "--id", "one", "--id", "nope"]), Some(ExitCode::SUCCESS));
        assert_eq!(read(&root, &area_path("one")), before, "a refused confirm writes nothing");
        assert_eq!(run_verb(&["confirm"]), None);
        assert_eq!(run_verb(&["confirm", "--id", "one", "--path", "src/a.rs"]), None);
    }

    #[test]
    fn a_confirm_from_a_granted_worktree_writes_the_worktrees_concept_and_leaves_main_alone() {
        let tmp = tempfile::tempdir().unwrap();
        let main = tmp.path().join("main");
        let (_, main_head) = confirm_repo(&main);
        let granted = tmp.path().join("wt-granted");
        git(&main, &["worktree", "add", "-q", granted.to_str().unwrap(), "-b", "wt/g"]);
        put(&main, ".bee/runtime/worktree-grants.json", "{\"wt-granted\": true}\n");
        put(&granted, ".bee/onboarding.json", "{}\n");
        put(&granted, ".bee/runtime/worktree-identity.json", "{\"feature\":\"demo\"}\n");
        put(&granted, "src/a.rs", "a3 from the worktree\n");
        let worktree_head = commit(&granted, "worktree change");
        assert_ne!(worktree_head, main_head);

        let main_before = read(&main, &area_path("one"));
        {
            let _cwd = Cwd::enter(&granted);
            assert_eq!(bundle_root(&main, None), granted.join("docs").join("knowledge"));
            assert_eq!(run_verb(&["confirm", "--id", "one"]), Some(ExitCode::SUCCESS));
        }
        assert_eq!(field(&granted, "one", "verified_commit"), Some(worktree_head));
        assert_eq!(read(&main, &area_path("one")), main_before, "main's tree is untouched");
        {
            let _cwd = Cwd::enter(&main);
            assert_eq!(bundle_root(&main, None), main.join("docs").join("knowledge"));
        }
    }

    #[test]
    fn check_reports_freshness_counts_rows_warnings_and_never_grades_patterns() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("repo");
        four_grade_repo(&root);
        put(
            &root,
            "docs/knowledge/patterns/pat.md",
            &concept("pat", Some(&["src/b.rs"]), Some("0123456789abcdef0123456789abcdef01234567"), "Body.\n")
                .replace("type: bee.area", "type: bee.pattern"),
        );
        let report = check_bundle(&root.join("docs").join("knowledge"), false).unwrap();

        assert_eq!(freshness_line(&report.freshness), "freshness: 1 confirmed, 1 suspect, 1 orphan, 2 unverified");
        assert!(report.freshness.iter().all(|(p, _)| p.starts_with("areas/")));

        let value = freshness_json(&report.freshness);
        assert_eq!(value["confirmed"], 1);
        assert_eq!(value["suspect"], 1);
        assert_eq!(value["orphan"], 1);
        assert_eq!(value["unverified"], 2);
        let rows = value["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 5);
        let susp = rows.iter().find(|r| r["path"] == "areas/demo/susp.md").unwrap();
        assert_eq!(susp["grade"], "suspect");
        assert_eq!(susp["changed"], json!(["src/b.rs"]));
        assert!(susp["verified_commit"].is_string() && susp["verified_at"] == "2026-01-01");

        let stale: Vec<&Value> = report.warnings.iter().filter(|w| w["code"] == "stale_anchor").collect();
        assert_eq!(stale.len(), 1);
        assert_eq!(stale[0]["file"], "areas/demo/susp.md");
        let message = stale[0]["message"].as_str().unwrap();
        assert!(message.contains("src/b.rs") && message.contains("bee knowledge confirm --id susp"), "{message}");

        let orphan: Vec<&Value> = report.warnings.iter().filter(|w| w["code"] == "orphan_anchor").collect();
        assert_eq!(orphan.len(), 1);
        assert!(orphan[0]["message"].as_str().unwrap().contains("src/gone.rs"));
        assert!(orphan[0]["message"].as_str().unwrap().contains("fix bee.anchors"));

        assert!(report.warnings.iter().all(|w| w["file"] != "patterns/pat.md" || w["code"] != "stale_anchor"));
        assert!(!report.notes.iter().any(|n| n.contains("seed-anchors")));
    }

    #[test]
    fn check_prints_the_seed_note_when_no_area_concept_carries_anchors() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("repo");
        init_repo(&root);
        put(&root, "src/a.rs", "a\n");
        put(&root, &area_path("x"), &concept("x", None, None, "Body `src/a.rs`.\n"));
        commit(&root, "init");
        let report = check_bundle(&root.join("docs").join("knowledge"), false).unwrap();
        assert!(report.notes.contains(&"no concept carries bee.anchors — run bee knowledge seed-anchors once".to_string()));
        assert_eq!(freshness_line(&report.freshness), "freshness: 0 confirmed, 0 suspect, 0 orphan, 1 unverified");
        assert!(report.warnings.iter().all(|w| w["code"] != "stale_anchor" && w["code"] != "orphan_anchor"));

        let empty = tmp.path().join("empty");
        std::fs::create_dir_all(empty.join("docs").join("knowledge")).unwrap();
        let none = check_bundle(&empty.join("docs").join("knowledge"), false).unwrap();
        assert!(!none.notes.iter().any(|n| n.contains("seed-anchors")));
    }

    fn pattern_concept() -> String {
        "---\ntype: bee.pattern\ntitle: Body pattern\ndescription: Body pattern\ntimestamp: 2026-01-01\nbee:\n  id: pat\n  lifecycle: active\n---\nBody of the pattern.\n".to_string()
    }

    #[test]
    fn search_rows_carry_the_grade_of_an_area_concept_and_patterns_print_pattern() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("repo");
        let first = four_grade_repo(&root);
        put(&root, "docs/knowledge/patterns/pat.md", &pattern_concept());
        let dir = root.join("docs").join("knowledge");

        let hits = search_bundle(&dir, "body", 20, false).unwrap();
        let find = |suffix: &str| hits.iter().find(|h| h.path.ends_with(suffix)).unwrap();

        let conf = find("areas/demo/conf.md");
        assert_eq!(conf.grade, Some(CONFIRMED));
        assert_eq!(conf.verified_at.as_deref(), Some("2026-01-01"));
        assert_eq!(conf.verified_commit.as_deref(), Some(first.as_str()));
        assert!(hit_line(conf).contains(" — [confirmed @ 2026-01-01] — "), "{}", hit_line(conf));

        let susp = find("areas/demo/susp.md");
        assert_eq!(susp.grade, Some(SUSPECT));
        assert!(hit_line(susp).contains(" — [suspect @ 2026-01-01] — "), "{}", hit_line(susp));

        let unv = find("areas/demo/unv.md");
        assert_eq!(unv.grade, Some(UNVERIFIED));
        assert!(hit_line(unv).contains(" — [unverified @ never] — "), "{}", hit_line(unv));
        assert!(hit_line(find("areas/demo/anchorless.md")).contains(" — [unverified @ never] — "));

        let pat = find("patterns/pat.md");
        assert_eq!(pat.grade, None);
        assert!(hit_line(pat).contains(" — [pattern] — "), "{}", hit_line(pat));
        assert!(!hit_line(pat).contains(" @ "), "{}", hit_line(pat));

        let row = hit_row(susp);
        assert_eq!(row["grade"], json!("suspect"));
        assert_eq!(row["verified_at"], json!("2026-01-01"));
        assert_eq!(row["verified_commit"], json!(first));
        let prow = hit_row(pat);
        assert_eq!(prow["grade"], Value::Null);
        assert_eq!(prow["verified_at"], Value::Null);
        assert_eq!(prow["verified_commit"], Value::Null);
    }

    #[test]
    fn show_prints_the_freshness_line_and_carries_it_in_json() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("repo");
        let first = four_grade_repo(&root);
        put(&root, "docs/knowledge/patterns/pat.md", &pattern_concept());
        let dir = root.join("docs").join("knowledge");

        let susp = show_concept(&dir, "susp").unwrap();
        let bee_line = susp.lines.iter().position(|l| l.starts_with("bee.id:")).unwrap();
        let fresh_line = susp.lines.iter().position(|l| l.starts_with("freshness: suspect @ 2026-01-01")).unwrap();
        let links_line = susp.lines.iter().position(|l| l.starts_with("links_out:")).unwrap();
        assert!(bee_line < fresh_line && fresh_line < links_line, "{:?}", susp.lines);
        assert!(susp.lines[fresh_line].contains("src/b.rs"), "{}", susp.lines[fresh_line]);
        let value = show_value(susp);
        assert_eq!(value["grade"], json!("suspect"));
        assert_eq!(value["verified_at"], json!("2026-01-01"));
        assert_eq!(value["verified_commit"], json!(first));

        let conf = show_concept(&dir, "conf").unwrap();
        assert!(conf.lines.iter().any(|l| l == "freshness: confirmed @ 2026-01-01"), "{:?}", conf.lines);
        assert_eq!(show_value(conf)["grade"], json!("confirmed"));

        let pat = show_concept(&dir, "pat").unwrap();
        assert!(!pat.lines.iter().any(|l| l.starts_with("freshness:")), "{:?}", pat.lines);
        let pvalue = show_value(pat);
        assert_eq!(pvalue["grade"], Value::Null);
        assert_eq!(pvalue["verified_commit"], Value::Null);
    }

    #[test]
    fn context_entries_carry_the_grade_and_a_stale_entry_names_its_anchor() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("repo");
        four_grade_repo(&root);
        put(
            &root,
            "docs/knowledge/item.md",
            "---\ntype: bee.work-item\ntitle: Item\ndescription: item\nbee:\n  id: w1\n  lifecycle: active\n  required_context: [areas/demo/conf.md, areas/demo/susp.md, areas/demo/orph.md]\n---\nitem body\n",
        );
        let dir = root.join("docs").join("knowledge");
        let manifest = built(&dir, "w1", 100000.0);
        let entry = |suffix: &str| {
            manifest["entries"]
                .as_array()
                .unwrap()
                .iter()
                .find(|e| e["path"].as_str().unwrap().ends_with(suffix))
                .unwrap()
                .clone()
        };

        let conf = entry("areas/demo/conf.md");
        assert_eq!(conf["grade"], json!("confirmed"));
        assert_eq!(conf["verified_at"], json!("2026-01-01"));
        assert!(!conf["reason"].as_str().unwrap().contains("(grade:"), "{conf}");

        let susp = entry("areas/demo/susp.md");
        assert_eq!(susp["grade"], json!("suspect"));
        assert_eq!(susp["reason"], json!("required_context depth 1 via item.md (grade: suspect — src/b.rs)"));

        let orph = entry("areas/demo/orph.md");
        assert_eq!(orph["grade"], json!("orphan"));
        assert!(orph["reason"].as_str().unwrap().ends_with(" (grade: orphan — src/gone.rs)"), "{orph}");

        let item = entry("item.md");
        assert_eq!(item["grade"], Value::Null);
        assert_eq!(item["verified_at"], Value::Null);
        assert_eq!(item["reason"], json!("work item"));
    }

    #[test]
    fn check_runs_natively_from_the_repo() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("repo");
        four_grade_repo(&root);
        let _cwd = Cwd::enter(&root);
        assert!(run_verb(&["check", "--json"]).is_some());
    }

    fn session_record(root: &Path, id: &str, lane: Option<&str>) {
        let dir = root.join(".bee").join("sessions");
        std::fs::create_dir_all(&dir).unwrap();
        let mut rec = json!({"id": id, "last_heartbeat": "2026-11-07T00:00:00.000Z"});
        if let Some(l) = lane {
            rec["lane"] = json!(l);
        }
        std::fs::write(dir.join(format!("{id}.json")), rec.to_string()).unwrap();
    }

    fn timings_log(root: &Path, text: &str) {
        let dir = root.join(".bee").join("logs");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("timings.jsonl"), text).unwrap();
    }

    #[test]
    fn timings_feature_reads_the_bound_lane_of_the_env_session() {
        let tmp = tempfile::tempdir().unwrap();
        session_record(tmp.path(), "s-bound", Some("alpha"));
        session_record(tmp.path(), "s-free", None);
        assert_eq!(crate::verbs::timing_feature(tmp.path(), Some("s-bound")), Some("alpha".to_string()));
        assert_eq!(crate::verbs::timing_feature(tmp.path(), Some("s-free")), None);
        assert_eq!(crate::verbs::timing_feature(tmp.path(), Some("s-missing")), None);
    }

    #[test]
    fn timings_feature_is_null_without_an_env_session_even_with_one_live_session() {
        let tmp = tempfile::tempdir().unwrap();
        session_record(tmp.path(), "s-only", Some("alpha"));
        assert_eq!(crate::verbs::timing_feature(tmp.path(), None), None);
    }

    #[test]
    fn timings_row_keeps_the_four_keys_and_adds_feature_code_and_session() {
        let tmp = tempfile::tempdir().unwrap();
        session_record(tmp.path(), "s-bound", Some("alpha"));
        let row = crate::verbs::timing_row(tmp.path(), "knowledge show", 7, true, "2026-11-07T00:00:00.000Z", Some("s-bound"), None, tmp.path());
        assert_eq!(
            row,
            json!({"ts": "2026-11-07T00:00:00.000Z", "cmd": "knowledge show", "ms": 7, "ok": true, "code": null, "session": "s-bound", "feature": "alpha"})
        );
        let bare = crate::verbs::timing_row(tmp.path(), "status", 3, true, "2026-11-07T00:00:00.000Z", None, None, tmp.path());
        assert_eq!(bare["feature"], Value::Null);
        assert_eq!(bare["cmd"], "status");
    }

    #[test]
    fn timings_pull_rate_groups_by_feature_and_skips_malformed_rows() {
        let tmp = tempfile::tempdir().unwrap();
        let row = |cmd: &str, feature: Option<&str>| {
            let mut v = json!({"ts": "2026-11-07T00:00:00.000Z", "cmd": cmd, "ms": 1, "ok": true});
            if let Some(f) = feature {
                v["feature"] = json!(f);
            }
            format!("{v}\n")
        };
        let mut log = String::new();
        log += &row("knowledge search", Some("alpha"));
        log += &row("knowledge context", Some("alpha"));
        log += &row("knowledge show", Some("alpha"));
        log += &row("status", Some("alpha"));
        log += &row("knowledge search", Some("beta"));
        log += &row("status", Some("beta"));
        log += &row("status", Some("beta"));
        log += &row("status", Some("beta"));
        log += &row("knowledge show", None);
        log += &row("knowledge check", None);
        log += "{not json\n";
        log += "[1,2]\n";
        log += "\n";
        timings_log(tmp.path(), &log);

        let (section, lines) = build_pull_rate(tmp.path());
        let rows = section["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 3, "{section}");
        assert_eq!(rows[0]["feature"], "alpha");
        assert_eq!(rows[0]["search"], 1);
        assert_eq!(rows[0]["context"], 1);
        assert_eq!(rows[0]["show"], 1);
        assert_eq!(rows[0]["pulls"], 3);
        assert_eq!(rows[0]["calls"], 4);
        assert_eq!(rows[0]["rate"], 0.75);
        assert_eq!(rows[1]["feature"], "beta");
        assert_eq!(rows[1]["pulls"], 1);
        assert_eq!(rows[1]["calls"], 4);
        assert_eq!(rows[1]["rate"], 0.25);
        assert_eq!(rows[2]["feature"], "(unbound)");
        assert_eq!(rows[2]["show"], 1);
        assert_eq!(rows[2]["calls"], 2);
        assert_eq!(rows[2]["rate"], 0.5);
        assert_eq!(section["total"]["search"], 2);
        assert_eq!(section["total"]["pulls"], 5);
        assert_eq!(section["total"]["calls"], 10);
        assert_eq!(section["total"]["rate"], 0.5);
        assert_eq!(section["malformed_count"], 2);
        assert_eq!(lines[0], "Pull rate");
        assert!(lines.iter().any(|l| l.contains("alpha") && l.contains("0.75")), "{lines:?}");
        assert!(lines.iter().any(|l| l.contains("(unbound)")), "{lines:?}");
        assert!(lines.iter().any(|l| l.contains("total")), "{lines:?}");
    }

    #[test]
    fn timings_pull_rate_rounds_to_three_decimals() {
        let tmp = tempfile::tempdir().unwrap();
        let mut log = String::from("{\"cmd\":\"knowledge search\",\"feature\":\"a\"}\n");
        log += "{\"cmd\":\"status\",\"feature\":\"a\"}\n";
        log += "{\"cmd\":\"status\",\"feature\":\"a\"}\n";
        timings_log(tmp.path(), &log);
        let (section, _) = build_pull_rate(tmp.path());
        assert_eq!(section["rows"][0]["rate"], 0.333);
    }

    #[test]
    fn timings_pull_rate_over_a_missing_log_is_an_empty_table() {
        let tmp = tempfile::tempdir().unwrap();
        let (section, lines) = build_pull_rate(tmp.path());
        assert_eq!(section["rows"].as_array().unwrap().len(), 0);
        assert_eq!(section["total"]["calls"], 0);
        assert_eq!(section["total"]["rate"], 0.0);
        assert_eq!(section["malformed_count"], 0);
        assert_eq!(lines[0], "Pull rate");
    }

    #[test]
    fn feature_outcomes_pull_rate_counts_a_knowledge_pack_call_as_a_pull() {
        let tmp = tempfile::tempdir().unwrap();
        let mut log = String::from("{\"cmd\":\"knowledge pack\",\"feature\":\"a\"}\n");
        log += "{\"cmd\":\"status\",\"feature\":\"a\"}\n";
        timings_log(tmp.path(), &log);
        let (section, lines) = build_pull_rate(tmp.path());
        assert_eq!(section["rows"][0]["pack"], 1);
        assert_eq!(section["rows"][0]["pulls"], 1);
        assert_eq!(section["rows"][0]["calls"], 2);
        assert!(lines[1].contains("pack"), "{lines:?}");
    }

    fn feature_outcomes_fixture(root: &Path, rows: &[Value], cells: &[Value]) {
        std::fs::create_dir_all(root.join(".bee").join("logs")).unwrap();
        std::fs::create_dir_all(root.join(".bee").join("cells")).unwrap();
        let text: String = rows.iter().map(|r| format!("{r}\n")).collect();
        std::fs::write(root.join(".bee").join("logs").join("dispatch.jsonl"), text).unwrap();
        for cell in cells {
            let id = cell["id"].as_str().unwrap();
            std::fs::write(root.join(".bee").join("cells").join(format!("{id}.json")), cell.to_string()).unwrap();
        }
    }

    #[test]
    fn feature_outcomes_split_closed_cells_by_their_features_first_recorded_arm() {
        let tmp = tempfile::tempdir().unwrap();
        feature_outcomes_fixture(
            tmp.path(),
            &[
                json!({"source": "pack", "kind": "pack", "feature": "alpha", "stage": "shaping", "knowledge_arm": "knowledge"}),
                json!({"source": "prepare", "kind": "advisor", "feature": "alpha", "knowledge_arm": "holdout"}),
                json!({"source": "prepare", "kind": "advisor", "feature": "beta", "knowledge_arm": "holdout"}),
                json!({"source": "prepare", "kind": "gather", "feature": "gamma", "knowledge_arm": "knowledge"}),
                json!({"source": "pack", "kind": "pack", "feature": "delta", "stage": "planning", "knowledge_arm": "knowledge"}),
            ],
            &[
                json!({"id": "a-1", "feature": "alpha", "status": "capped", "trace": {"blocked_reason": "x"}}),
                json!({"id": "a-2", "feature": "alpha", "status": "capped", "trace": {"mistakes": ["m"]}}),
                json!({"id": "a-3", "feature": "alpha", "status": "open", "trace": {}}),
                json!({"id": "b-1", "feature": "beta", "status": "dropped", "trace": {"attempts": [{}]}}),
                json!({"id": "g-1", "feature": "gamma", "status": "capped", "trace": {}}),
            ],
        );
        let (section, lines) = build_feature_outcomes(tmp.path());
        let k = &section["arms"]["knowledge"];
        assert_eq!(k["features"], 2, "{section}");
        assert_eq!(k["cells"], 2);
        assert_eq!(k["blocked"], 1);
        assert_eq!(k["with_mistakes"], 1);
        let h = &section["arms"]["holdout"];
        assert_eq!(h["features"], 1);
        assert_eq!(h["cells"], 1);
        assert_eq!(h["red_rounds"], 1);
        assert_eq!(section["unrecorded_features"], 1);
        assert!(lines.iter().any(|l| l.starts_with("feature outcomes knowledge: 2 feature(s), 2 cell(s)")), "{lines:?}");
        assert!(lines.iter().any(|l| l.starts_with("feature outcomes holdout: 1 feature(s), 1 cell(s)")), "{lines:?}");
        assert!(lines.iter().any(|l| l == "feature outcomes unrecorded: 1 feature(s) with no recorded pack"), "{lines:?}");
    }

    #[test]
    fn feature_outcomes_over_a_missing_log_count_every_feature_unrecorded() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join(".bee").join("cells")).unwrap();
        std::fs::write(
            tmp.path().join(".bee").join("cells").join("c.json"),
            json!({"id": "c", "feature": "solo", "status": "capped", "trace": {}}).to_string(),
        )
        .unwrap();
        let (section, _) = build_feature_outcomes(tmp.path());
        assert_eq!(section["arms"]["knowledge"]["features"], 0);
        assert_eq!(section["arms"]["holdout"]["features"], 0);
        assert_eq!(section["unrecorded_features"], 1);
    }

    fn expiry_pattern(id: &str, bee_extra: &str) -> String {
        format!(
            "---\ntype: bee.pattern\ntitle: Expiry {id} gadget\ndescription: gadget lesson\nbee:\n  id: {id}\n  lifecycle: active\n  critical: true\n  anchors: [src/a.rs]\n{bee_extra}---\nRead when: gadget breaks.\ngadget body\n"
        )
    }

    fn expiry_repo(root: &Path) {
        init_repo(root);
        put(root, "src/a.rs", "a1\n");
        put(root, "docs/knowledge/patterns/fresh.md", &expiry_pattern("fresh", "  expires_at: 2999-01-01\n"));
        put(root, "docs/knowledge/patterns/stale.md", &expiry_pattern("stale", "  expires_at: 2020-01-01\n"));
        put(root, "docs/knowledge/patterns/plain.md", &expiry_pattern("plain", ""));
        commit(root, "bundle");
    }

    #[test]
    fn expiry_is_decided_by_a_past_expires_at_on_a_pattern_only() {
        let parse = |text: &str| parse_ok(text);
        let stale = parse(&expiry_pattern("s", "  expires_at: 2020-01-01\n"));
        assert!(is_expired(&stale, "2026-12-18"));
        assert!(!is_expired(&stale, "2019-12-31"));
        assert!(!is_expired(&stale, "2020-01-01"), "the expiry day itself is still valid");
        assert!(!is_expired(&parse(&expiry_pattern("p", "")), "2026-12-18"));
        assert!(!is_expired(&parse(&expiry_pattern("b", "  expires_at: soon\n")), "2026-12-18"));
        let area = parse(&concept("a", None, None, "x\n").replace("  lifecycle: active\n", "  lifecycle: active\n  expires_at: 2020-01-01\n"));
        assert!(!is_expired(&area, "2026-12-18"), "only patterns expire");
    }

    #[test]
    fn check_validates_the_shape_of_confidence_expiry_scope_and_dates() {
        let (_tmp, dir) = bundle();
        write_bundle_file(&dir, "patterns/good.md", &expiry_pattern("good", "  confidence: high\n  expires_at: 2999-01-01\n  scope: the gadget path\n  verified_at: 2026-12-01\n"));
        write_bundle_file(&dir, "patterns/bad.md", &expiry_pattern("bad", "  confidence: certain\n  expires_at: 2026-13-40\n  scope: \"\"\n  verified_at: yesterday\n"));
        let report = check_bundle(&dir, false).unwrap();
        let codes = |path: &str| -> Vec<String> {
            report
                .okf_errors
                .iter()
                .chain(report.profile_errors.iter())
                .filter(|f| f["file"].as_str().is_some_and(|p| p.ends_with(path)))
                .map(|f| f["code"].as_str().unwrap().to_string())
                .collect()
        };
        assert!(codes("good.md").is_empty(), "{:?}", report.okf_errors);
        let bad = codes("bad.md");
        for code in ["malformed_confidence", "malformed_date", "malformed_scope"] {
            assert!(bad.iter().any(|c| c == code), "{code} missing from {bad:?}");
        }
        assert_eq!(bad.iter().filter(|c| *c == "malformed_date").count(), 2, "{bad:?}");
    }

    #[test]
    fn search_hides_an_expired_pattern_by_default_and_marks_it_when_included() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("repo");
        expiry_repo(&root);
        let dir = root.join("docs").join("knowledge");

        let paths = |hits: &[SearchHit]| hits.iter().map(|h| h.path.clone()).collect::<Vec<_>>();
        let default = search_bundle(&dir, "gadget", 20, false).unwrap();
        assert!(!paths(&default).iter().any(|p| p.ends_with("stale.md")), "{:?}", paths(&default));
        assert!(paths(&default).iter().any(|p| p.ends_with("fresh.md")));
        assert!(paths(&default).iter().any(|p| p.ends_with("plain.md")));

        let all = search_bundle(&dir, "gadget", 20, true).unwrap();
        let stale = all.iter().find(|h| h.path.ends_with("stale.md")).expect("--include-expired shows it");
        assert!(stale.expired);
        assert!(hit_line(stale).contains("[pattern, expired]"), "{}", hit_line(stale));
        assert_eq!(hit_row(stale)["expired"], json!(true));
        assert!(all.iter().filter(|h| !h.path.ends_with("stale.md")).all(|h| !h.expired));
    }

    #[test]
    fn list_hides_an_expired_pattern_by_default_and_marks_it_when_included() {
        let tmp = tempfile::tempdir().unwrap();
        let root = dunce::canonicalize(tmp.path()).unwrap().join("repo");
        expiry_repo(&root);
        std::fs::create_dir_all(root.join(".bee")).unwrap();
        std::fs::write(root.join(".bee").join("onboarding.json"), "{}\n").unwrap();

        let default = super::report_upkeep_wiring_tests::verb_stdout(&root, &["list"]);
        assert!(default.contains("fresh.md") && default.contains("plain.md"), "{default}");
        assert!(!default.contains("stale.md"), "{default}");

        let all = super::report_upkeep_wiring_tests::verb_stdout(&root, &["list", "--include-expired"]);
        let line = all.lines().find(|l| l.contains("stale.md")).unwrap_or_else(|| panic!("{all}"));
        assert!(line.ends_with(" · expired"), "{line}");
        assert!(!all.lines().filter(|l| !l.contains("stale.md")).any(|l| l.contains("expired")), "{all}");
    }

    #[test]
    fn context_drops_an_expired_critical_pattern_unless_included() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("docs").join("knowledge");
        write_bundle_file(
            &dir,
            "tasks/w1/item.md",
            "---\ntype: bee.work-item\ntitle: Gadget work\ndescription: gadget\nbee:\n  id: w1\n  lifecycle: active\n---\ngadget work\n",
        );
        write_bundle_file(&dir, "patterns/fresh.md", &expiry_pattern("fresh", "  expires_at: 2999-01-01\n"));
        write_bundle_file(&dir, "patterns/stale.md", &expiry_pattern("stale", "  expires_at: 2020-01-01\n"));
        let entries = |include: bool| -> Vec<(String, String)> {
            match build_context_manifest_with(&dir, "w1", 20000.0, &json!(20000), include) {
                ManifestOut::Built(m) => m["entries"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|e| (e["path"].as_str().unwrap().to_string(), e["reason"].as_str().unwrap().to_string()))
                    .collect(),
                _ => panic!("expected manifest"),
            }
        };
        let default = entries(false);
        assert!(!default.iter().any(|(p, _)| p.ends_with("stale.md")), "{default:?}");
        assert!(default.iter().any(|(p, _)| p.ends_with("fresh.md")));
        let all = entries(true);
        let (_, reason) = all.iter().find(|(p, _)| p.ends_with("stale.md")).expect("included");
        assert!(reason.ends_with(", expired)") || reason.contains(", expired"), "{reason}");
    }

    #[test]
    fn confirm_restores_an_expired_pattern_and_moves_expires_at_forward() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("repo");
        expiry_repo(&root);
        let dir = root.join("docs").join("knowledge");
        let _cwd = Cwd::enter(&root);

        assert!(!search_bundle(&dir, "gadget", 20, false).unwrap().iter().any(|h| h.path.ends_with("stale.md")));
        assert_eq!(run_verb(&["confirm", "--id", "stale"]), Some(ExitCode::SUCCESS));

        let today = today_iso();
        assert_eq!(field(&root, "stale", "verified_at"), Some(today.clone()));
        let expires = field(&root, "stale", "expires_at").expect("expires_at stays");
        let expected = parse_iso_date(&today).unwrap() + chrono::Duration::days(DEFAULT_EXPIRY_DAYS);
        assert_eq!(expires, expected.format("%Y-%m-%d").to_string());
        assert!(search_bundle(&dir, "gadget", 20, false).unwrap().iter().any(|h| h.path.ends_with("stale.md")));

        assert_eq!(field(&root, "plain", "expires_at"), None);
        assert_eq!(run_verb(&["confirm", "--id", "plain"]), Some(ExitCode::SUCCESS));
        assert_eq!(field(&root, "plain", "expires_at"), None, "confirm never invents an expiry");
    }

    #[test]
    fn confirm_reads_the_expiry_window_from_config() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("repo");
        expiry_repo(&root);
        put(&root, ".bee/config.json", "{\"knowledge\":{\"expiry_days\":30}}\n");
        let _cwd = Cwd::enter(&root);
        assert_eq!(expiry_days(&root), 30);
        assert_eq!(run_verb(&["confirm", "--id", "stale"]), Some(ExitCode::SUCCESS));
        let expected = parse_iso_date(&today_iso()).unwrap() + chrono::Duration::days(30);
        assert_eq!(field(&root, "stale", "expires_at"), Some(expected.format("%Y-%m-%d").to_string()));
    }

    #[test]
    fn expiry_window_falls_back_to_the_default_when_config_is_missing_or_not_positive() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        assert_eq!(expiry_days(root), DEFAULT_EXPIRY_DAYS);
        for raw in ["0", "-5", "\"30\"", "null"] {
            put(root, ".bee/config.json", &format!("{{\"knowledge\":{{\"expiry_days\":{raw}}}}}\n"));
            assert_eq!(expiry_days(root), DEFAULT_EXPIRY_DAYS, "expiry_days {raw}");
        }
    }

    #[test]
    fn the_cli_hides_an_expired_pattern_in_search_list_and_context_until_confirm_restores_it() {
        let tmp = tempfile::tempdir().unwrap();
        let root = dunce::canonicalize(tmp.path()).unwrap().join("repo");
        expiry_repo(&root);
        put(
            &root,
            "docs/knowledge/tasks/w1/item.md",
            "---\ntype: bee.work-item\ntitle: Gadget work\ndescription: gadget\nbee:\n  id: w1\n  lifecycle: active\n---\ngadget work\n",
        );
        put(&root, ".bee/onboarding.json", "{}\n");
        let run =|args: &[&str]| super::report_upkeep_wiring_tests::verb_stdout(&root, args);
        let stale_line = |out: &str| out.lines().find(|l| l.contains("stale.md")).map(str::to_string);

        let search = run(&["search", "--text", "gadget"]);
        assert!(search.contains("fresh.md") && stale_line(&search).is_none(), "{search}");
        let search_all = run(&["search", "--text", "gadget", "--include-expired"]);
        let line = stale_line(&search_all).unwrap_or_else(|| panic!("{search_all}"));
        assert!(line.contains("[pattern, expired]"), "{line}");

        let context = run(&["context", "--work", "w1", "--budget", "20000"]);
        assert!(context.contains("fresh.md") && stale_line(&context).is_none(), "{context}");
        let context_all = run(&["context", "--work", "w1", "--budget", "20000", "--include-expired"]);
        let line = stale_line(&context_all).unwrap_or_else(|| panic!("{context_all}"));
        assert!(line.contains(", expired)"), "{line}");

        let list_json = run(&["list", "--include-expired", "--json"]);
        assert_eq!(list_json.matches("\"expired\": true").count(), 1, "{list_json}");

        let confirm = run(&["confirm", "--id", "stale"]);
        assert!(confirm.contains("stale.md: confirmed at"), "{confirm}");
        for args in [
            &["search", "--text", "gadget"][..],
            &["list"][..],
            &["context", "--work", "w1", "--budget", "20000"][..],
        ] {
            let out = run(args);
            let line = stale_line(&out).unwrap_or_else(|| panic!("{args:?} after confirm:\n{out}"));
            assert!(!line.contains("expired"), "{args:?}: {line}");
        }
    }
}

mod report_upkeep_wiring_tests {
    use super::*;

    const ARGV_ENV: &str = "BEE_RS_KNOWLEDGE_REPORT_TEST_ARGV";
    const CHILD_TEST: &str = "verbs::knowledge::tests::report_upkeep_wiring_tests::report_child_process";
    const OUT_OPEN: &str = "<<<bee-stdout";
    const OUT_CLOSE: &str = "bee-stdout>>>";

    #[test]
    #[ignore = "child process of report_stdout(): needs a fixture cwd, never runs in-process"]
    fn report_child_process() -> ExitCode {
        let raw = std::env::var(ARGV_ENV).expect("child spawned without an argv env var");
        let argv: Vec<OsString> = raw.split('\u{1f}').map(OsString::from).collect();
        println!("{OUT_OPEN}");
        let code = try_native(&argv, Instant::now()).expect("knowledge report must be served natively");
        println!("{OUT_CLOSE}");
        code
    }

    fn report_stdout(root: &Path) -> String {
        verb_stdout(root, &["report"])
    }

    pub(super) fn verb_stdout(root: &Path, args: &[&str]) -> String {
        let exe = std::env::current_exe().expect("test binary path");
        let mut argv = vec!["knowledge"];
        argv.extend(args);
        let out = std::process::Command::new(exe)
            .args([CHILD_TEST, "--exact", "--ignored", "--nocapture"])
            .env(ARGV_ENV, argv.join("\u{1f}"))
            .current_dir(root)
            .output()
            .expect("spawn the child test binary");
        let raw = String::from_utf8_lossy(&out.stdout).into_owned();
        let start = raw.find(OUT_OPEN).unwrap_or_else(|| panic!("child never printed {OUT_OPEN}:\n{raw}")) + OUT_OPEN.len();
        let end = raw[start..].find(OUT_CLOSE).unwrap_or_else(|| panic!("child never printed {OUT_CLOSE}:\n{raw}")) + start;
        raw[start..end].to_string()
    }

    #[test]
    fn knowledge_report_prints_exactly_one_upkeep_line() {
        let repo = tempfile::tempdir().unwrap();
        let root = dunce::canonicalize(repo.path()).unwrap();
        std::fs::create_dir_all(root.join(".bee")).unwrap();
        std::fs::write(root.join(".bee").join("onboarding.json"), "{}\n").unwrap();
        std::fs::create_dir_all(root.join("docs").join("knowledge")).unwrap();
        std::fs::write(root.join("docs").join("knowledge").join("index.md"), "# Index\n").unwrap();
        let stdout = report_stdout(&root);
        let upkeep: Vec<&str> = stdout.lines().filter(|l| l.starts_with("upkeep:")).collect();
        assert_eq!(upkeep.len(), 1, "{stdout}");
    }
}
