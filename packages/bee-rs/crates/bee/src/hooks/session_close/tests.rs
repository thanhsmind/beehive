// Split out of the single 2.8k-line hooks/session_close.rs. Code unchanged; only module placement and item visibility moved.
//
// Moved verbatim out of the parent file's inline module, indentation
// and all: a moved inline module is the same child of the same parent,
// so no path changes, and the fixtures inside are raw strings whose
// leading whitespace is content.

// The parent module's own `use` block travels with the tests: they reach
// for names mod.rs no longer imports now that the code using them lives
// in sibling modules.
#![allow(unused_imports)]

use crate::fsutil::{read_json, ReadJson};
use crate::hooks::adapter::{emit_hook_output, encode_block, log_crash, now_iso, read_hook_context, HookContext};
use crate::hooks::Outcome;
use crate::jsjson::{self, js_to_string};
use crate::state::{bypass_level, read_config_raw};
use serde_json::{Map, Value};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use sha2::Digest;
    use super::*;
    use serde_json::json;

    fn fixture() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        seed_fixture(dir.path());
        dir
    }

    fn seed_fixture(root: &Path) {
        let lib = root.join(".bee").join("bin").join("lib");
        std::fs::create_dir_all(&lib).unwrap();
        std::fs::write(root.join(".bee").join("onboarding.json"), "{}\n").unwrap();
        for name in ["state.mjs", "inject.mjs", "decisions.mjs", "capture.mjs", "knowledge.mjs", "cells.mjs", "reservations.mjs"] {
            std::fs::write(lib.join(name), "// stub\n").unwrap();
        }
    }

    fn write_json_file(path: &Path, v: &Value) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, format!("{}\n", serde_json::to_string_pretty(v).unwrap())).unwrap();
    }

    fn run_stop(root: &Path, extra: Value) -> Result<(String, Vec<String>, String), ()> {
        // Runs the advisory pipeline the way run_inner does (skipping the perf
        // refresh so tests never touch the machine-global perf store), and
        // returns (stdout, parts, stderr).
        let mut body = json!({"hook_event_name": "Stop", "cwd": root.to_string_lossy()});
        if let Value::Object(m) = extra {
            for (k, v) in m {
                body[k.as_str()] = v;
            }
        }
        let stdin = serde_json::to_string(&body).unwrap();
        let ctx = read_hook_context(HOOK_NAME, &[], &stdin);
        let root = ctx.root.clone().expect("fixture root resolves");
        let session_id = get_session_id(&ctx.payload);
        clear_corrupt_json_warnings();
        let config = preflight(&root)?;
        let mut parts = Vec::new();
        let mut stderr = String::new();
        let mut stdout = String::new();
        match advisory(&root, &ctx, &config, session_id.as_deref(), &mut parts, &mut stderr) {
            Ok(AdvisoryOutcome::Block(reason)) => stdout = encode_block(&reason),
            Ok(_) => {}
            Err(Flow::Delegate) => return Err(()),
            Err(Flow::Crash(_)) => {}
        }
        // flush() writes the queued corrupt-JSON warnings ahead of `stderr`;
        // tests read them from the same string.
        Ok((stdout, parts, format!("{}{stderr}", take_corrupt_json_warnings())))
    }

    #[test]
    fn bypass_net_blocks_planning_once_then_steps_aside() {
        let fx = fixture();
        let root = fx.path();
        write_json_file(&root.join(".bee").join("config.json"), &json!({"gate_bypass": "total"}));
        write_json_file(
            &root.join(".bee").join("state.json"),
            &json!({"phase": "planning", "mode": "standard", "approved_gates": {"execution": false}}),
        );
        let (stdout, parts, _) = run_stop(root, json!({"session_id": "s-1"})).unwrap();
        assert!(stdout.starts_with("{\"decision\":\"block\",\"reason\":\"⚡ GATE BYPASS (total): "));
        assert!(stdout.contains("mid-planning with Gate 2 (shape+execution) still pending"));
        // The net prescribes the MERGED approval, not the standalone --name
        // path: Gate 2 flips `shape` and `execution` together, so a net that
        // set only execution would leave the gate it just "approved" half open.
        assert!(stdout.contains("state gate --merge --approved true"));
        assert!(!stdout.contains("--name execution"));
        assert!(!stdout.contains("High-risk execution requires"));
        assert!(parts.is_empty());
        // loop-guard: the same (session, phase, gate, level) key degrades to advisory
        let (stdout2, _, _) = run_stop(root, json!({"session_id": "s-1"})).unwrap();
        assert_eq!(stdout2, "");
    }

    /// Gate 2 has passed only when BOTH of its components are true. A record
    /// carrying just one of them is a half-open merged gate, and the net must
    /// still fire on it — otherwise the standalone `--name` path is a hole
    /// straight through the bypass net.
    #[test]
    fn bypass_net_fires_on_a_half_open_merged_gate_and_stands_down_on_a_whole_one() {
        for half in [
            json!({"shape": true, "execution": false}),
            json!({"shape": false, "execution": true}),
        ] {
            let fx = fixture();
            let root = fx.path();
            write_json_file(&root.join(".bee").join("config.json"), &json!({"gate_bypass": "total"}));
            write_json_file(
                &root.join(".bee").join("state.json"),
                &json!({"phase": "planning", "mode": "standard", "approved_gates": half}),
            );
            let (stdout, _, _) = run_stop(root, json!({"session_id": "s-1"})).unwrap();
            assert!(
                stdout.contains("state gate --merge --approved true"),
                "half-open gate {half} did not fire the net: {stdout}"
            );
        }

        // Both components granted: the gate is whole, so the net stands down.
        let fx = fixture();
        let root = fx.path();
        write_json_file(&root.join(".bee").join("config.json"), &json!({"gate_bypass": "total"}));
        write_json_file(
            &root.join(".bee").join("state.json"),
            &json!({"phase": "planning", "mode": "standard", "approved_gates": {"shape": true, "execution": true}}),
        );
        let (stdout, _, _) = run_stop(root, json!({"session_id": "s-1"})).unwrap();
        assert_eq!(stdout, "");
    }

    #[test]
    fn bypass_net_high_risk_consult_sentence_and_mode_floor() {
        let fx = fixture();
        let root = fx.path();
        write_json_file(&root.join(".bee").join("config.json"), &json!({"gate_bypass": "full"}));
        write_json_file(
            &root.join(".bee").join("state.json"),
            &json!({"phase": "validating", "mode": "high-risk", "approved_gates": {}}),
        );
        let (stdout, _, _) = run_stop(root, json!({})).unwrap();
        // legacy 'validating' coerces to planning; full covers high-risk
        assert!(stdout.contains("High-risk execution requires a live advisor consult first"));
        // normal does NOT cover high-risk
        let fx2 = fixture();
        let root2 = fx2.path();
        write_json_file(&root2.join(".bee").join("config.json"), &json!({"gate_bypass": true}));
        write_json_file(
            &root2.join(".bee").join("state.json"),
            &json!({"phase": "planning", "mode": "high-risk", "approved_gates": {}}),
        );
        let (stdout2, _, _) = run_stop(root2, json!({})).unwrap();
        assert_eq!(stdout2, "");
    }

    #[test]
    fn mid_phase_warning_lists_cells_and_reservations() {
        let fx = fixture();
        let root = fx.path();
        write_json_file(&root.join(".bee").join("config.json"), &json!({}));
        write_json_file(&root.join(".bee").join("state.json"), &json!({"phase": "swarming"}));
        write_json_file(
            &root.join(".bee").join("cells").join("b.json"),
            &json!({"id": "w-10", "status": "claimed", "trace": {"worker": "worker-b"}}),
        );
        write_json_file(
            &root.join(".bee").join("cells").join("a.json"),
            &json!({"id": "w-2", "status": "claimed"}),
        );
        write_json_file(
            &root.join(".bee").join("cells").join("c.json"),
            &json!({"id": "w-3", "status": "capped"}),
        );
        write_json_file(
            &root.join(".bee").join("runtime").join("leases").join("paths").join("h1.json"),
            &json!({"resource": "path:src/api", "workflow_id": "w-2", "workspace_id": "agent:alpha", "acquired_at": "2026-01-01T00:00:00.000Z", "expires_at": null}),
        );
        let (stdout, parts, _) = run_stop(root, json!({})).unwrap();
        assert_eq!(stdout, "");
        assert_eq!(parts.len(), 1);
        let text = &parts[0];
        assert!(text.starts_with("bee session-close warning: session is ending mid-phase (phase: swarming) "));
        // numeric-aware id sort: w-2 before w-10
        assert!(text.contains("Claimed-but-uncapped cells: w-2, w-10 (worker-b)."));
        assert!(text.contains("Active reservations: alpha -> src/api (cell w-2)."));
        // three sanctioned exits: finish-and-cap, HANDOFF.json + release, or a
        // decision-0017 capture stub (p-808487c4) — the third was missing.
        assert!(text.contains(
            "Either finish and cap the work, write .bee/HANDOFF.json and release reservations \
so the next session can resume cleanly, or record a capture stub for what settled \
(bee capture add) and close cleanly."
        ));
        assert!(text.ends_with("close cleanly."));
    }

    #[test]
    fn handoff_suppresses_warning_and_expired_leases_drop() {
        let fx = fixture();
        let root = fx.path();
        write_json_file(&root.join(".bee").join("config.json"), &json!({}));
        write_json_file(&root.join(".bee").join("state.json"), &json!({"phase": "swarming"}));
        write_json_file(&root.join(".bee").join("HANDOFF.json"), &json!({"kind": "pause"}));
        let (_, parts, _) = run_stop(root, json!({})).unwrap();
        assert!(parts.is_empty());
        // expired lease is not "active"
        std::fs::remove_file(root.join(".bee").join("HANDOFF.json")).unwrap();
        write_json_file(
            &root.join(".bee").join("runtime").join("leases").join("paths").join("h1.json"),
            &json!({"resource": "path:src", "workflow_id": "w", "workspace_id": "agent:a", "acquired_at": "2020-01-01T00:00:00.000Z", "expires_at": "2020-01-01T01:00:00.000Z"}),
        );
        let (_, parts, _) = run_stop(root, json!({})).unwrap();
        assert_eq!(parts.len(), 1);
        assert!(!parts[0].contains("Active reservations"));
    }

    #[test]
    fn capture_queue_nudge_counts_pending_and_dedupes() {
        let fx = fixture();
        let root = fx.path();
        write_json_file(&root.join(".bee").join("config.json"), &json!({}));
        write_json_file(&root.join(".bee").join("state.json"), &json!({"phase": "idle"}));
        let queue = root.join(".bee").join("capture-queue.jsonl");
        // s2's `at` must stay recent — U3 (docs/history/knowledge-usable/
        // CONTEXT.md) escalates the nudge once the oldest PENDING stub is
        // older than the configured day threshold (default 7); a fixed
        // past date would drift stale and flip this test's wording.
        let recent = now_iso();
        std::fs::write(
            &queue,
            format!(
                "{{\"kind\":\"stub\",\"id\":\"s1\",\"at\":\"2026-01-01T00:00:00.000Z\",\"outcome\":\"x\"}}\n\
{{\"kind\":\"stub\",\"id\":\"s2\",\"at\":\"{recent}\",\"outcome\":\"y\"}}\n\
{{\"kind\":\"flush\",\"id\":\"s1\",\"at\":\"2026-01-03T00:00:00.000Z\"}}\n"
            ),
        )
        .unwrap();
        let (_, parts, _) = run_stop(root, json!({})).unwrap();
        assert!(parts.iter().any(|p| p.starts_with("bee capture queue (decision 0017): 1 settlement stub(s) are queued")));
        // deduped on the second run (same pending set, < 30 min)
        let (_, parts2, _) = run_stop(root, json!({})).unwrap();
        assert!(!parts2.iter().any(|p| p.contains("bee capture queue")));
    }

    #[test]
    fn capture_nudge_fires_when_decision_newer_than_docs() {
        let fx = fixture();
        let root = fx.path();
        write_json_file(&root.join(".bee").join("config.json"), &json!({}));
        write_json_file(&root.join(".bee").join("state.json"), &json!({"phase": "idle"}));
        std::fs::create_dir_all(root.join("docs").join("specs")).unwrap();
        std::fs::write(root.join("docs").join("specs").join("area.md"), "# spec\n").unwrap();
        let recent = ms_to_iso(now_ms() + 60_000.0).unwrap(); // decision newer than the spec file
        std::fs::write(
            root.join(".bee").join("decisions.jsonl"),
            format!("{{\"id\":\"d1\",\"type\":\"decide\",\"date\":\"{recent}\",\"decision\":\"x\"}}\n"),
        )
        .unwrap();
        let (_, parts, _) = run_stop(root, json!({})).unwrap();
        let nudge = parts.iter().find(|p| p.starts_with("bee capture nudge (decision 0003)")).unwrap();
        assert!(nudge.contains("area spec under docs/specs/")); // no-bundle variant
        // bundle variant: a concept with type frontmatter flips the wording
        let fx2 = fixture();
        let root2 = fx2.path();
        write_json_file(&root2.join(".bee").join("config.json"), &json!({}));
        write_json_file(&root2.join(".bee").join("state.json"), &json!({"phase": "idle"}));
        let bundle = root2.join("docs").join("knowledge").join("areas").join("x");
        std::fs::create_dir_all(&bundle).unwrap();
        std::fs::write(bundle.join("concept.md"), "---\ntype: concept\n---\nbody\n").unwrap();
        std::fs::write(
            root2.join(".bee").join("decisions.jsonl"),
            format!("{{\"id\":\"d1\",\"type\":\"decide\",\"date\":\"{recent}\",\"decision\":\"x\"}}\n"),
        )
        .unwrap();
        // make the concept file older than the decision
        let old = filetime::FileTime::from_unix_time(1_600_000_000, 0);
        filetime::set_file_mtime(bundle.join("concept.md"), old).unwrap();
        let (_, parts2, _) = run_stop(root2, json!({})).unwrap();
        let nudge2 = parts2.iter().find(|p| p.starts_with("bee capture nudge (decision 0003)")).unwrap();
        assert!(nudge2.contains("knowledge bundle (docs/knowledge/)"));
    }

    #[test]
    fn superseded_and_redacted_decisions_are_skipped() {
        let fx = fixture();
        let root = fx.path();
        std::fs::write(
            root.join(".bee").join("decisions.jsonl"),
            concat!(
                "{\"id\":\"a\",\"type\":\"decide\",\"date\":\"2026-01-01T00:00:00.000Z\"}\n",
                "{\"id\":\"b\",\"type\":\"decide\",\"date\":\"2026-01-02T00:00:00.000Z\"}\n",
                "{\"id\":\"c\",\"type\":\"redact\",\"redacts\":\"b\",\"date\":\"2026-01-03T00:00:00.000Z\"}\n"
            ),
        )
        .unwrap();
        let (id, date) = newest_active_decision(root).unwrap();
        assert_eq!(id, json!("a"));
        assert_eq!(date, json!("2026-01-01T00:00:00.000Z"));
    }

    #[test]
    fn corrupt_state_reads_as_defaults_and_precompact_still_delegates() {
        let fx = fixture();
        let root = fx.path();
        write_json_file(&root.join(".bee").join("config.json"), &json!({}));
        std::fs::write(root.join(".bee").join("state.json"), "{broken").unwrap();
        let (stdout, parts, stderr) = run_stop(root, json!({})).expect("must run natively");
        // defaultState() → phase idle → the decision-nudge branch, never the
        // mid-phase warning; no block; the corruption is reported once.
        assert_eq!(stdout, "");
        assert!(!parts.iter().any(|p| p.contains("hive door open")));
        // TWO lines, matching Node: bee-session-close.mjs reads state.json
        // once itself and once more through resolvePipeline's defaults().
        assert_eq!(stderr.matches("could not parse JSON at").count(), 2);
        assert!(stderr.contains("Using fallback; fix the file."));
        // PreCompact still delegates in run_inner.
        let fx2 = fixture();
        write_json_file(&fx2.path().join(".bee").join("config.json"), &json!({}));
        let body = json!({"hook_event_name": "PreCompact", "cwd": fx2.path().to_string_lossy()});
        assert!(run_inner(&[], &serde_json::to_string(&body).unwrap()).is_err());
    }

    #[test]
    fn corrupt_handoff_still_raises_the_mid_phase_warning() {
        let fx = fixture();
        let root = fx.path();
        write_json_file(&root.join(".bee").join("config.json"), &json!({}));
        write_json_file(
            &root.join(".bee").join("state.json"),
            &json!({"phase": "swarming", "mode": "standard"}),
        );
        std::fs::write(root.join(".bee").join("HANDOFF.json"), "{broken").unwrap();
        let (stdout, parts, stderr) = run_stop(root, json!({})).expect("must run natively");
        assert_eq!(stdout, "");
        // readHandoff's null fallback = "no handoff" → the door-open warning.
        assert!(parts.iter().any(|p| p.contains("You are about to leave the hive door open")));
        assert_eq!(stderr.matches("could not parse JSON at").count(), 1);
    }

    #[test]
    fn corrupt_lane_record_refuses_and_falls_back_to_state() {
        let fx = fixture();
        let root = fx.path();
        write_json_file(&root.join(".bee").join("config.json"), &json!({}));
        write_json_file(&root.join(".bee").join("state.json"), &json!({"phase": "idle"}));
        write_json_file(
            &root.join(".bee").join("sessions").join("s-1.json"),
            &json!({"id": "s-1", "lane": "l1"}),
        );
        std::fs::create_dir_all(root.join(".bee").join("lanes")).unwrap();
        std::fs::write(root.join(".bee").join("lanes").join("l1.json"), "{broken").unwrap();
        let (_, _, stderr) = run_stop(root, json!({"session_id": "s-1"})).expect("native");
        // Both of Node's lines, in Node's order: readJson's, then readLane's.
        let readjson_at = stderr.find("could not parse JSON at").unwrap();
        let readlane_at = stderr.find("readLane: skipping corrupt lane record").unwrap();
        assert!(readjson_at < readlane_at);
        assert_eq!(stderr.matches("could not parse JSON at").count(), 1);
    }

    #[test]
    fn corrupt_session_record_reads_as_no_session() {
        let fx = fixture();
        let root = fx.path();
        write_json_file(&root.join(".bee").join("config.json"), &json!({}));
        write_json_file(&root.join(".bee").join("state.json"), &json!({"phase": "idle"}));
        std::fs::create_dir_all(root.join(".bee").join("sessions")).unwrap();
        std::fs::write(root.join(".bee").join("sessions").join("s-1.json"), "{broken").unwrap();
        let (stdout, _, stderr) = run_stop(root, json!({"session_id": "s-1"})).expect("native");
        assert_eq!(stdout, "");
        assert_eq!(stderr.matches("could not parse JSON at").count(), 1);
    }

    #[test]
    fn corrupt_cell_is_skipped_from_the_claimed_list() {
        let fx = fixture();
        let root = fx.path();
        let cells = root.join(".bee").join("cells");
        write_json_file(&cells.join("c-1.json"), &json!({"id": "c-1", "status": "claimed"}));
        std::fs::write(cells.join("bad.json"), "{broken").unwrap();
        let listed = list_claimed_cells(root).expect("must not delegate");
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].get("id"), Some(&json!("c-1")));
        assert_eq!(take_corrupt_json_warnings().matches("bad.json").count(), 1);
    }

    #[test]
    fn corrupt_inject_cache_falls_through_to_empty() {
        let fx = fixture();
        let root = fx.path();
        clear_corrupt_json_warnings();
        std::fs::create_dir_all(root.join(".bee").join("cache")).unwrap();
        std::fs::write(inject_cache_path(root), "{broken").unwrap();
        // Reads as absent → `{}` → every key is due for injection again.
        let cache = read_inject_cache(root).expect("must not delegate");
        assert!(cache.is_empty());
        assert!(should_inject(root, "any-key", "h1").unwrap());
        // A non-object cache is still a delegate (JS assignment exotica).
        std::fs::write(inject_cache_path(root), "[1,2]").unwrap();
        assert!(read_inject_cache(root).is_err());
        clear_corrupt_json_warnings();
    }

    #[test]
    fn frontmatter_subset_rules() {
        assert!(frontmatter_has_type("---\ntype: concept\n---\nbody\n"));
        assert!(frontmatter_has_type("---\r\ntitle: \"x: y\"\r\ntype: note\r\n---\r\n"));
        assert!(!frontmatter_has_type("no frontmatter"));
        assert!(!frontmatter_has_type("---\ntype: concept\n")); // unclosed
        assert!(!frontmatter_has_type("---\ntype: concept\n\n---\n")); // blank line
        assert!(!frontmatter_has_type("---\ntype: true\n---\n")); // boolean type
        assert!(!frontmatter_has_type("---\ntype: \"\"\n---\n")); // empty string
        assert!(!frontmatter_has_type("---\ntype: concept\ntype: again\n---\n")); // dup
        assert!(!frontmatter_has_type("---\nnested:\n  k: v\n---\n")); // non-bee map
        assert!(frontmatter_has_type("---\ntype: concept\nbee:\n  cell: x\n---\n"));
        assert!(!frontmatter_has_type("---\ntags: [a, \"b\"\ntype: t\n---\n")); // bad list
        assert!(frontmatter_has_type("---\ntags: [a, \"b\"]\ntype: t\n---\n"));
    }

    #[test]
    fn locale_numeric_sort_matches_expected_slug_order() {
        let mut ids = vec!["w-10", "w-2", "w-1", "x-1", "a2", "a10", "A3"];
        ids.sort_by(|a, b| cmp_locale_numeric(a, b));
        assert_eq!(ids, vec!["a2", "A3", "a10", "w-1", "w-2", "w-10", "x-1"]);
    }

    #[test]
    fn perf_helpers_match_node_shapes() {
        // Cutover fix: the drive colon is encoded away too, so the name is
        // legal on NTFS (Node spelled "D:-a-b-c", a component mkdir rejects).
        assert_eq!(encode_project_dir("D:\\a\\b.c"), "D--a-b-c");
        assert_eq!(encode_project_dir("/a/b.c"), "-a-b-c");
        assert_eq!(humanize_ms(3_723_000.0), "1h2m3s");
        assert_eq!(humanize_ms(0.0), "0s");
        assert_eq!(fmt_tokens(1_234.0), "1.2k");
        assert_eq!(fmt_tokens(999.0), "999");
        assert_eq!(fmt_tokens(2_500_000.0), "2.50M");
        assert_eq!(short_model("claude-sonnet-4-20250514"), "sonnet-4");
        assert_eq!(short_model("gpt-5.5"), "gpt-5.5");
        assert_eq!(cache_pct(200.0, 50.0), "25%");
        assert_eq!(cache_pct(0.0, 0.0), "—");
        assert_eq!(project_name(&json!("D:\\x\\proj\\")), "proj");
        assert_eq!(project_name(&Value::Null), "(unknown)");
    }

    /// Serializes every test that mutates the process-global `BEEHIVE_PERF_DIR`
    /// var — `cargo test` runs test fns on multiple threads in the SAME
    /// process, so two such tests racing would each read the other's tempdir.
    struct EnvGuard {
        _lock: std::sync::MutexGuard<'static, ()>,
        _home: Option<crate::hooks::ScratchHome>,
    }

    fn lock_perf_env() -> EnvGuard {
        static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let home = crate::hooks::ScratchHome::ensure();
        EnvGuard { _lock: LOCK.lock().unwrap_or_else(|e| e.into_inner()), _home: home }
    }

    #[test]
    fn rollup_and_upsert_roundtrip_in_isolated_perf_dir() {
        let _guard = lock_perf_env();
        // BEEHIVE_PERF_DIR isolates the machine-global store for this test.
        let perf = tempfile::tempdir().unwrap();
        unsafe { std::env::set_var("BEEHIVE_PERF_DIR", perf.path()) };
        let tdir = tempfile::tempdir().unwrap();
        let transcript = tdir.path().join("sess-1.jsonl");
        std::fs::write(
            &transcript,
            concat!(
                "{\"type\":\"assistant\",\"timestamp\":\"2026-01-01T00:00:00.000Z\",\"requestId\":\"r1\",\"cwd\":\"D:\\\\p\\\\demo\",\"message\":{\"model\":\"claude-sonnet-4-20250514\",\"usage\":{\"input_tokens\":10,\"output_tokens\":5,\"cache_read_input_tokens\":100}}}\n",
                "{\"type\":\"assistant\",\"timestamp\":\"2026-01-01T00:01:00.000Z\",\"requestId\":\"r1\",\"message\":{\"model\":\"claude-sonnet-4-20250514\",\"usage\":{\"input_tokens\":10,\"output_tokens\":9,\"cache_read_input_tokens\":100}}}\n",
                "{\"type\":\"system\",\"subtype\":\"turn_duration\",\"timestamp\":\"2026-01-01T00:01:01.000Z\",\"durationMs\":1500}\n"
            ),
        )
        .unwrap();
        let rollup = rollup_transcript(&transcript).unwrap();
        assert_eq!(rollup.session_id, "sess-1");
        assert_eq!(rollup.event_count, 3);
        assert_eq!(rollup.running_time_ms, 1500.0);
        // requestId dedupe keeps the larger-output record
        assert_eq!(
            jsjson::stringify(&rollup.models),
            r#"{"claude-sonnet-4-20250514":{"input":10,"output":9,"cache_write":0,"cache_read":100,"new":19,"cached":100,"total":119}}"#
        );
        let record = session_record(&rollup).unwrap();
        upsert_session_records(&[record.clone()]).unwrap();
        upsert_session_records(&[record]).unwrap(); // dedupe by session_id
        assert_eq!(read_session_records().len(), 1);
        let projects = build_matrix_from_log();
        assert_eq!(projects.len(), 1);
        assert_eq!(projects[0].project, "demo");
        assert_eq!(projects[0].total_tokens, 119.0);
        let html = render_matrix_html(&projects, "2026-01-01T00:00:00.000Z").unwrap();
        assert!(html.contains("<title>bee performance</title>"));
        assert!(html.contains("sonnet-4"));
        unsafe { std::env::remove_var("BEEHIVE_PERF_DIR") };
    }

    // ─── SessionEnd (close the session record) ─────────────────────────────

    #[test]
    fn session_end_marks_the_session_record_closed() {
        let fx = fixture();
        let root = fx.path();
        write_json_file(
            &root.join(".bee").join("sessions").join("s-1.json"),
            &json!({"id": "s-1", "started_at": "2026-01-01T00:00:00.000Z"}),
        );
        let body = json!({
            "hook_event_name": "SessionEnd",
            "cwd": root.to_string_lossy(),
            "session_id": "s-1",
        });
        let stdin = serde_json::to_string(&body).unwrap();
        // The SessionEnd branch returns before the perf refresh runs, so no
        // BEEHIVE_PERF_DIR isolation is needed here.
        assert_eq!(run_inner(&[], &stdin), Ok(()));
        let record: Value = serde_json::from_str(
            &std::fs::read_to_string(root.join(".bee").join("sessions").join("s-1.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(record["status"], "closed");
        assert!(record["closed_at"].as_str().unwrap().ends_with('Z'), "{record}");
        // The rest of the record survives the write untouched.
        assert_eq!(record["started_at"], "2026-01-01T00:00:00.000Z");
    }

    #[test]
    fn stop_payload_leaves_the_session_record_untouched() {
        let _home = crate::hooks::ScratchHome::new();
        let fx = fixture();
        let root = fx.path();
        // BEEHIVE_PERF_DIR isolates the machine-global store the Stop path's
        // perf refresh touches — see rollup_and_upsert_roundtrip_in_isolated_
        // perf_dir above; lock_perf_env keeps the two tests from racing on it.
        let _guard = lock_perf_env();
        let perf = tempfile::tempdir().unwrap();
        unsafe { std::env::set_var("BEEHIVE_PERF_DIR", perf.path()) };
        write_json_file(&root.join(".bee").join("config.json"), &json!({}));
        write_json_file(&root.join(".bee").join("state.json"), &json!({"phase": "idle"}));
        let record = json!({"id": "s-1", "started_at": "2026-01-01T00:00:00.000Z"});
        write_json_file(&root.join(".bee").join("sessions").join("s-1.json"), &record);
        let body = json!({
            "hook_event_name": "Stop",
            "cwd": root.to_string_lossy(),
            "session_id": "s-1",
        });
        let stdin = serde_json::to_string(&body).unwrap();
        let _ = run_inner(&[], &stdin);
        unsafe { std::env::remove_var("BEEHIVE_PERF_DIR") };
        let after: Value = serde_json::from_str(
            &std::fs::read_to_string(root.join(".bee").join("sessions").join("s-1.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(after, record, "Stop must never touch status/closed_at");
    }

    // ─── auto-wait-mark D1/D5/D6: the Stop-only turn-end mark ──────────────
    //
    // These drive `run_inner` (the real dispatch entry every Stop payload
    // reaches), not `run_stop` above — `run_stop` calls `advisory()`
    // directly and never touches `run_inner`'s match arms, which is exactly
    // where the turn-end setter hangs (mirrors `SessionEnd`/`PreCompact`'s
    // own placement, both handled in `run_inner` before `advisory()` is ever
    // reached).

    /// `Err2`'s `Exotic` payload has no `Debug` impl, so a plain
    /// `.unwrap()` on a `Result<_, Err2>` does not compile — same helper
    /// `prompt_context.rs`'s own tests already carry for the same reason.
    fn ok<T, E>(r: Result<T, E>) -> T {
        match r {
            Ok(v) => v,
            Err(_) => panic!("unexpected error result"),
        }
    }

    /// Serializes every test that mutates the process-global
    /// `CLAUDE_CONFIG_DIR` var (`resolve_transcript_for`'s own root) — same
    /// hazard `lock_perf_env` guards for `BEEHIVE_PERF_DIR`.
    fn lock_transcript_env() -> EnvGuard {
        static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let home = crate::hooks::ScratchHome::ensure();
        EnvGuard { _lock: LOCK.lock().unwrap_or_else(|e| e.into_inner()), _home: home }
    }

    fn run_inner(args: &[String], stdin: &str) -> Result<(), ()> {
        let _home = crate::hooks::ScratchHome::ensure();
        super::run_inner(args, stdin)
    }

    fn run_inner_as(args: &[String], stdin: &str, worker: bool) -> Result<(), ()> {
        let _home = crate::hooks::ScratchHome::ensure();
        super::run_inner_as(args, stdin, worker)
    }

    /// Writes a real transcript `.jsonl`, at exactly the path
    /// `resolve_transcript_for` looks for under an isolated
    /// `CLAUDE_CONFIG_DIR`: `<config>/projects/<encode_project_dir(root)>/
    /// <session>.jsonl`. `lines` are raw JSONL text, one per transcript
    /// event, oldest first.
    fn write_transcript(config_dir: &Path, root: &Path, session: &str, lines: &[&str]) {
        let dir = config_dir.join("projects").join(encode_project_dir(&root.to_string_lossy()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(format!("{session}.jsonl")), format!("{}\n", lines.join("\n"))).unwrap();
    }

    #[test]
    fn stop_with_no_live_mark_sets_a_turn_end_mark_from_the_transcripts_last_line() {
        let _perf_guard = lock_perf_env();
        let _transcript_guard = lock_transcript_env();
        let perf = tempfile::tempdir().unwrap();
        let config = tempfile::tempdir().unwrap();
        unsafe { std::env::set_var("BEEHIVE_PERF_DIR", perf.path()) };
        unsafe { std::env::set_var("CLAUDE_CONFIG_DIR", config.path()) };

        let fx = fixture();
        // resolve_roots realpaths the root (dunce::canonicalize). A Windows
        // runner's temp path carries 8.3 short components (RUNNER~1) that
        // canonicalize to a different STRING, and the transcript's
        // projects-dir name is built from that string — so the fixture has to
        // use the canonical spelling the hook itself resolves.
        let root_canon = dunce::canonicalize(fx.path()).unwrap();
        let root = root_canon.as_path();
        write_json_file(&root.join(".bee").join("config.json"), &json!({}));
        write_json_file(&root.join(".bee").join("state.json"), &json!({"phase": "idle"}));
        // The turn's FINAL assistant entry is a bare tool_use (no text) —
        // the setter must scan backward past it to the entry that actually
        // carries a text block.
        write_transcript(
            config.path(),
            root,
            "s-1",
            &[
                r#"{"type":"assistant","message":{"content":[{"type":"text","text":"line one\n\nSay go and I will do it.  \n"}]}}"#,
                r#"{"type":"assistant","message":{"content":[{"type":"tool_use","name":"Bash","input":{}}]}}"#,
            ],
        );

        let body = json!({
            "hook_event_name": "Stop",
            "cwd": root.to_string_lossy(),
            "session_id": "s-1",
        });
        let stdin = serde_json::to_string(&body).unwrap();
        assert_eq!(run_inner(&[], &stdin), Ok(()));

        unsafe { std::env::remove_var("BEEHIVE_PERF_DIR") };
        unsafe { std::env::remove_var("CLAUDE_CONFIG_DIR") };

        let state: Value = serde_json::from_str(
            &std::fs::read_to_string(root.join(".bee").join("state.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(state["waiting_on"]["kind"], "turn-end");
        assert_eq!(state["waiting_on"]["subject"], "Say go and I will do it.");
        assert_eq!(state["waiting_on"]["session"], "s-1");
        assert_eq!(state["run_state"], "awaiting-approval");
    }

    /// auto-wait-mark rework: the perf-refresh rollup and the turn-end mark
    /// setter both need this Stop's transcript — `perf_refresh` resolves and
    /// reads it for the rollup, and `turn_end_subject` needs its final
    /// assistant line. Pins the fix by COUNTING `read_jsonl` calls against
    /// the transcript's own path rather than eyeballing the call graph: the
    /// old code called `read_jsonl` on this exact path twice per Stop (once
    /// inside `perf_refresh`'s rollup, once again inside `turn_end_subject`);
    /// the fix threads the one parsed event vector through both, so it must
    /// land at exactly one.
    #[test]
    fn stop_reads_the_transcript_exactly_once_per_turn() {
        let _perf_guard = lock_perf_env();
        let _transcript_guard = lock_transcript_env();
        let perf = tempfile::tempdir().unwrap();
        let config = tempfile::tempdir().unwrap();
        unsafe { std::env::set_var("BEEHIVE_PERF_DIR", perf.path()) };
        unsafe { std::env::set_var("CLAUDE_CONFIG_DIR", config.path()) };

        let fx = fixture();
        // resolve_roots realpaths the root (dunce::canonicalize). A Windows
        // runner's temp path carries 8.3 short components (RUNNER~1) that
        // canonicalize to a different STRING, and the transcript's
        // projects-dir name is built from that string — so the fixture has to
        // use the canonical spelling the hook itself resolves.
        let root_canon = dunce::canonicalize(fx.path()).unwrap();
        let root = root_canon.as_path();
        write_json_file(&root.join(".bee").join("config.json"), &json!({}));
        write_json_file(&root.join(".bee").join("state.json"), &json!({"phase": "idle"}));
        write_transcript(
            config.path(),
            root,
            "s-1",
            &[r#"{"type":"assistant","message":{"content":[{"type":"text","text":"hello there"}]}}"#],
        );
        let transcript_path = config
            .path()
            .join("projects")
            .join(encode_project_dir(&root.to_string_lossy()))
            .join("s-1.jsonl");

        let body = json!({
            "hook_event_name": "Stop",
            "cwd": root.to_string_lossy(),
            "session_id": "s-1",
        });
        let stdin = serde_json::to_string(&body).unwrap();

        READ_JSONL_LOG.with(|log| log.borrow_mut().clear());
        assert_eq!(run_inner(&[], &stdin), Ok(()));
        let transcript_reads = READ_JSONL_LOG
            .with(|log| log.borrow().iter().filter(|p| **p == transcript_path).count());

        unsafe { std::env::remove_var("BEEHIVE_PERF_DIR") };
        unsafe { std::env::remove_var("CLAUDE_CONFIG_DIR") };

        assert_eq!(
            transcript_reads, 1,
            "expected exactly one std::fs::read of the transcript per Stop, got {transcript_reads}"
        );
        // The mark itself must still have been written from that one read.
        let state: Value = serde_json::from_str(
            &std::fs::read_to_string(root.join(".bee").join("state.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(state["waiting_on"]["kind"], "turn-end");
        assert_eq!(state["waiting_on"]["subject"], "hello there");
    }

    /// auto-wait-mark second rework: the same one-read guarantee, but on the
    /// path where the perf refresh FAILS *after* its read. `BEEHIVE_PERF_DIR`
    /// points at a regular file here, so `upsert_session_records`'
    /// `create_dir_all` errors — strictly after the transcript was read. The
    /// previous shape folded the events into that `Err`, `run_inner` turned
    /// it into `None`, and `turn_end_subject` then re-resolved and re-read
    /// the same file: two reads per Stop, the one thing
    /// `docs/history/auto-wait-mark/CONTEXT.md` forbids. The events now
    /// survive the failure, so this lands at exactly one read — and the mark
    /// is still written from it, with the perf error still logged.
    #[test]
    fn a_late_perf_refresh_failure_still_reads_the_transcript_exactly_once() {
        let _perf_guard = lock_perf_env();
        let _transcript_guard = lock_transcript_env();
        let perf = tempfile::tempdir().unwrap();
        let config = tempfile::tempdir().unwrap();
        // A regular FILE where the perf dir belongs: every write under it
        // fails, and the first such failure comes after the transcript read.
        let perf_file = perf.path().join("not-a-dir");
        std::fs::write(&perf_file, "").unwrap();
        unsafe { std::env::set_var("BEEHIVE_PERF_DIR", &perf_file) };
        unsafe { std::env::set_var("CLAUDE_CONFIG_DIR", config.path()) };

        let fx = fixture();
        // resolve_roots realpaths the root (dunce::canonicalize). A Windows
        // runner's temp path carries 8.3 short components (RUNNER~1) that
        // canonicalize to a different STRING, and the transcript's
        // projects-dir name is built from that string — so the fixture has to
        // use the canonical spelling the hook itself resolves.
        let root_canon = dunce::canonicalize(fx.path()).unwrap();
        let root = root_canon.as_path();
        write_json_file(&root.join(".bee").join("config.json"), &json!({}));
        write_json_file(&root.join(".bee").join("state.json"), &json!({"phase": "idle"}));
        write_transcript(
            config.path(),
            root,
            "s-1",
            &[r#"{"type":"assistant","message":{"content":[{"type":"text","text":"hello there"}]}}"#],
        );
        let transcript_path = config
            .path()
            .join("projects")
            .join(encode_project_dir(&root.to_string_lossy()))
            .join("s-1.jsonl");

        // The failure is real, and it lands after the read: the same call
        // the hook makes returns Err, and hands the events back anyway.
        let refreshed = perf_refresh(root, Some("s-1"));
        assert!(refreshed.result.is_err(), "the perf refresh must fail on a file-shaped perf dir");
        assert!(
            refreshed.events.as_ref().is_some_and(|e| !e.is_empty()),
            "a failing perf refresh must still hand back the events it read"
        );

        let body = json!({
            "hook_event_name": "Stop",
            "cwd": root.to_string_lossy(),
            "session_id": "s-1",
        });
        let stdin = serde_json::to_string(&body).unwrap();

        READ_JSONL_LOG.with(|log| log.borrow_mut().clear());
        assert_eq!(run_inner(&[], &stdin), Ok(()));
        let transcript_reads = READ_JSONL_LOG
            .with(|log| log.borrow().iter().filter(|p| **p == transcript_path).count());

        unsafe { std::env::remove_var("BEEHIVE_PERF_DIR") };
        unsafe { std::env::remove_var("CLAUDE_CONFIG_DIR") };

        assert_eq!(
            transcript_reads, 1,
            "a Stop whose perf refresh fails after its read must still read the transcript once, got {transcript_reads}"
        );
        // The mark is still written, from that one read.
        let state: Value = serde_json::from_str(
            &std::fs::read_to_string(root.join(".bee").join("state.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(state["waiting_on"]["kind"], "turn-end");
        assert_eq!(state["waiting_on"]["subject"], "hello there");
    }

    #[test]
    fn a_final_assistant_text_block_that_is_blank_still_yields_a_non_empty_subject() {
        let _perf_guard = lock_perf_env();
        let _transcript_guard = lock_transcript_env();
        let perf = tempfile::tempdir().unwrap();
        let config = tempfile::tempdir().unwrap();
        unsafe { std::env::set_var("BEEHIVE_PERF_DIR", perf.path()) };
        unsafe { std::env::set_var("CLAUDE_CONFIG_DIR", config.path()) };

        let fx = fixture();
        // resolve_roots realpaths the root (dunce::canonicalize). A Windows
        // runner's temp path carries 8.3 short components (RUNNER~1) that
        // canonicalize to a different STRING, and the transcript's
        // projects-dir name is built from that string — so the fixture has to
        // use the canonical spelling the hook itself resolves.
        let root_canon = dunce::canonicalize(fx.path()).unwrap();
        let root = root_canon.as_path();
        write_json_file(&root.join(".bee").join("config.json"), &json!({}));
        write_json_file(&root.join(".bee").join("state.json"), &json!({"phase": "idle"}));
        // A transcript that resolves and parses fine, but the only text
        // block it carries is whitespace-only.
        write_transcript(
            config.path(),
            root,
            "s-1",
            &[r#"{"type":"assistant","message":{"content":[{"type":"text","text":"   \n  \n"}]}}"#],
        );

        let body = json!({
            "hook_event_name": "Stop",
            "cwd": root.to_string_lossy(),
            "session_id": "s-1",
        });
        let stdin = serde_json::to_string(&body).unwrap();
        assert_eq!(run_inner(&[], &stdin), Ok(()));

        unsafe { std::env::remove_var("BEEHIVE_PERF_DIR") };
        unsafe { std::env::remove_var("CLAUDE_CONFIG_DIR") };

        let state: Value = serde_json::from_str(
            &std::fs::read_to_string(root.join(".bee").join("state.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(state["waiting_on"]["kind"], "turn-end");
        let subject = state["waiting_on"]["subject"].as_str().unwrap();
        assert!(!subject.trim().is_empty(), "subject must be non-empty: {state}");
    }

    #[test]
    fn a_missing_or_malformed_transcript_writes_no_mark_but_leaves_the_hook_native() {
        let _perf_guard = lock_perf_env();
        let _transcript_guard = lock_transcript_env();
        let perf = tempfile::tempdir().unwrap();
        let config = tempfile::tempdir().unwrap();
        unsafe { std::env::set_var("BEEHIVE_PERF_DIR", perf.path()) };
        unsafe { std::env::set_var("CLAUDE_CONFIG_DIR", config.path()) };

        // Case one: no transcript file at all (nothing written under
        // config/projects/...).
        let fx = fixture();
        let root = fx.path();
        write_json_file(&root.join(".bee").join("config.json"), &json!({}));
        write_json_file(&root.join(".bee").join("state.json"), &json!({"phase": "idle"}));
        let body = json!({"hook_event_name": "Stop", "cwd": root.to_string_lossy(), "session_id": "s-1"});
        let stdin = serde_json::to_string(&body).unwrap();
        assert_eq!(run_inner(&[], &stdin), Ok(()), "a missing transcript must never take the hook down");
        let state: Value = serde_json::from_str(
            &std::fs::read_to_string(root.join(".bee").join("state.json")).unwrap(),
        )
        .unwrap();
        assert!(state.get("waiting_on").is_none() || state["waiting_on"].is_null(), "{state}");

        // Case two: a transcript file exists but carries zero parseable
        // JSONL lines.
        let fx2 = fixture();
        // Same canonical-spelling requirement as the tests above: on a raw
        // tempdir path this case never reaches the malformed-transcript
        // branch — the hook simply finds no file and the assertion passes
        // for the wrong reason.
        let root2_canon = dunce::canonicalize(fx2.path()).unwrap();
        let root2 = root2_canon.as_path();
        write_json_file(&root2.join(".bee").join("config.json"), &json!({}));
        write_json_file(&root2.join(".bee").join("state.json"), &json!({"phase": "idle"}));
        write_transcript(config.path(), root2, "s-2", &["not json at all"]);
        let body2 = json!({"hook_event_name": "Stop", "cwd": root2.to_string_lossy(), "session_id": "s-2"});
        let stdin2 = serde_json::to_string(&body2).unwrap();
        assert_eq!(run_inner(&[], &stdin2), Ok(()), "a malformed transcript must never take the hook down");
        let state2: Value = serde_json::from_str(
            &std::fs::read_to_string(root2.join(".bee").join("state.json")).unwrap(),
        )
        .unwrap();
        assert!(state2.get("waiting_on").is_none() || state2["waiting_on"].is_null(), "{state2}");

        unsafe { std::env::remove_var("BEEHIVE_PERF_DIR") };
        unsafe { std::env::remove_var("CLAUDE_CONFIG_DIR") };
    }

    #[test]
    fn session_end_pre_compact_and_a_non_stop_event_write_no_mark() {
        for event in ["SessionEnd", "PreCompact", "SubagentStop"] {
            let _perf_guard = lock_perf_env();
            let perf = tempfile::tempdir().unwrap();
            unsafe { std::env::set_var("BEEHIVE_PERF_DIR", perf.path()) };

            let fx = fixture();
            let root = fx.path();
            write_json_file(&root.join(".bee").join("config.json"), &json!({}));
            write_json_file(&root.join(".bee").join("state.json"), &json!({"phase": "idle"}));
            let body = json!({
                "hook_event_name": event,
                "cwd": root.to_string_lossy(),
                "session_id": "s-1",
            });
            let stdin = serde_json::to_string(&body).unwrap();
            let _ = run_inner(&[], &stdin); // PreCompact returns Err(()) (delegate) — expected

            unsafe { std::env::remove_var("BEEHIVE_PERF_DIR") };

            let state: Value = serde_json::from_str(
                &std::fs::read_to_string(root.join(".bee").join("state.json")).unwrap(),
            )
            .unwrap();
            assert!(
                state.get("waiting_on").is_none() || state["waiting_on"].is_null(),
                "{event}: {state}"
            );
        }
    }

    #[test]
    fn stop_never_overwrites_a_live_declared_wait() {
        let _perf_guard = lock_perf_env();
        let _transcript_guard = lock_transcript_env();
        let perf = tempfile::tempdir().unwrap();
        let config = tempfile::tempdir().unwrap();
        unsafe { std::env::set_var("BEEHIVE_PERF_DIR", perf.path()) };
        unsafe { std::env::set_var("CLAUDE_CONFIG_DIR", config.path()) };

        let fx = fixture();
        // resolve_roots realpaths the root (dunce::canonicalize). A Windows
        // runner's temp path carries 8.3 short components (RUNNER~1) that
        // canonicalize to a different STRING, and the transcript's
        // projects-dir name is built from that string — so the fixture has to
        // use the canonical spelling the hook itself resolves.
        let root_canon = dunce::canonicalize(fx.path()).unwrap();
        let root = root_canon.as_path();
        write_json_file(&root.join(".bee").join("config.json"), &json!({}));
        write_json_file(&root.join(".bee").join("state.json"), &json!({"phase": "idle"}));
        write_transcript(
            config.path(),
            root,
            "s-1",
            &[r#"{"type":"assistant","message":{"content":[{"type":"text","text":"a different, later line"}]}}"#],
        );
        // A declared wait, set through the real setter — the same shape
        // `state waiting-on set` produces (D2: no provenance to tell them
        // apart, so the ONLY thing protecting it is D5's kind-blind live
        // check).
        ok(crate::verbs::state_group::set_default_state_waiting_on(
            root,
            "question",
            "should we ship the v3 index?",
            "sess-asker",
        ));

        let body = json!({
            "hook_event_name": "Stop",
            "cwd": root.to_string_lossy(),
            "session_id": "s-1",
        });
        let stdin = serde_json::to_string(&body).unwrap();
        assert_eq!(run_inner(&[], &stdin), Ok(()));

        unsafe { std::env::remove_var("BEEHIVE_PERF_DIR") };
        unsafe { std::env::remove_var("CLAUDE_CONFIG_DIR") };

        let state: Value = serde_json::from_str(
            &std::fs::read_to_string(root.join(".bee").join("state.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(state["waiting_on"]["kind"], "question");
        assert_eq!(state["waiting_on"]["subject"], "should we ship the v3 index?");
        assert_eq!(state["waiting_on"]["session"], "sess-asker");
    }

    /// Probe (auto-wait-mark plan, "Deferred To Planning" Q2): does a
    /// re-entrant Stop (Claude Code's own `stop_hook_active` continuation)
    /// double the mark? It cannot — D5's live-check already guards every
    /// write, so a second Stop before the next `UserPromptSubmit` clear
    /// finds the mark the FIRST Stop just wrote and leaves it untouched. No
    /// `stop_hook_active` guard is added; this is the proof.
    #[test]
    fn a_second_stop_before_any_clear_never_doubles_or_changes_the_mark() {
        let _perf_guard = lock_perf_env();
        let _transcript_guard = lock_transcript_env();
        let perf = tempfile::tempdir().unwrap();
        let config = tempfile::tempdir().unwrap();
        unsafe { std::env::set_var("BEEHIVE_PERF_DIR", perf.path()) };
        unsafe { std::env::set_var("CLAUDE_CONFIG_DIR", config.path()) };

        let fx = fixture();
        // resolve_roots realpaths the root (dunce::canonicalize). A Windows
        // runner's temp path carries 8.3 short components (RUNNER~1) that
        // canonicalize to a different STRING, and the transcript's
        // projects-dir name is built from that string — so the fixture has to
        // use the canonical spelling the hook itself resolves.
        let root_canon = dunce::canonicalize(fx.path()).unwrap();
        let root = root_canon.as_path();
        write_json_file(&root.join(".bee").join("config.json"), &json!({}));
        write_json_file(&root.join(".bee").join("state.json"), &json!({"phase": "idle"}));
        write_transcript(
            config.path(),
            root,
            "s-1",
            &[r#"{"type":"assistant","message":{"content":[{"type":"text","text":"first stop's line"}]}}"#],
        );

        let body = json!({"hook_event_name": "Stop", "cwd": root.to_string_lossy(), "session_id": "s-1"});
        let stdin = serde_json::to_string(&body).unwrap();
        assert_eq!(run_inner(&[], &stdin), Ok(()));

        // As if the agent kept talking through a re-entrant continuation —
        // a DIFFERENT last line, so a second write would be visible.
        write_transcript(
            config.path(),
            root,
            "s-1",
            &[
                r#"{"type":"assistant","message":{"content":[{"type":"text","text":"first stop's line"}]}}"#,
                r#"{"type":"assistant","message":{"content":[{"type":"text","text":"second stop's line"}]}}"#,
            ],
        );
        assert_eq!(run_inner(&[], &stdin), Ok(()));

        unsafe { std::env::remove_var("BEEHIVE_PERF_DIR") };
        unsafe { std::env::remove_var("CLAUDE_CONFIG_DIR") };

        let state: Value = serde_json::from_str(
            &std::fs::read_to_string(root.join(".bee").join("state.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(
            state["waiting_on"]["subject"], "first stop's line",
            "D5 must keep the FIRST Stop's mark, never the second's"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_failing_store_write_is_logged_and_never_fails_the_stop_hook() {
        use std::os::unix::fs::PermissionsExt;

        let _perf_guard = lock_perf_env();
        let _transcript_guard = lock_transcript_env();
        let perf = tempfile::tempdir().unwrap();
        let config = tempfile::tempdir().unwrap();
        unsafe { std::env::set_var("BEEHIVE_PERF_DIR", perf.path()) };
        unsafe { std::env::set_var("CLAUDE_CONFIG_DIR", config.path()) };

        let fx = fixture();
        let root = fx.path();
        write_json_file(&root.join(".bee").join("config.json"), &json!({}));
        write_json_file(&root.join(".bee").join("state.json"), &json!({"phase": "idle"}));
        write_transcript(
            config.path(),
            root,
            "s-1",
            &[r#"{"type":"assistant","message":{"content":[{"type":"text","text":"still waiting on you"}]}}"#],
        );

        let bee_dir = root.join(".bee");
        // Pre-create every subdirectory the rest of the hook writes into so
        // ONLY the mark's own `write_json_atomic(state.json, ..)` tmp-file
        // creation fails — same shape `prompt_context.rs`'s own failure-
        // injection test uses for the clear path.
        std::fs::create_dir_all(bee_dir.join("locks")).unwrap();
        std::fs::create_dir_all(bee_dir.join("cache")).unwrap();
        std::fs::create_dir_all(bee_dir.join("logs")).unwrap();
        let writable = std::fs::metadata(&bee_dir).unwrap().permissions();
        let mut readonly = writable.clone();
        readonly.set_mode(0o555); // r-x, no write: no new file inside .bee/
        std::fs::set_permissions(&bee_dir, readonly).unwrap();

        let body = json!({"hook_event_name": "Stop", "cwd": root.to_string_lossy(), "session_id": "s-1"});
        let stdin = serde_json::to_string(&body).unwrap();
        let outcome = run_inner(&[], &stdin);

        // Restore write access before any assertion can panic and before
        // the tempdir's own Drop tries to remove a directory it can no
        // longer write into.
        std::fs::set_permissions(&bee_dir, writable).unwrap();
        unsafe { std::env::remove_var("BEEHIVE_PERF_DIR") };
        unsafe { std::env::remove_var("CLAUDE_CONFIG_DIR") };

        assert_eq!(
            outcome,
            Ok(()),
            "a write that fails on disk must still resolve natively, never crash the hook"
        );
        let crash_log =
            std::fs::read_to_string(bee_dir.join("logs").join("hooks.jsonl")).unwrap_or_default();
        assert!(
            crash_log.contains(HOOK_NAME) && crash_log.contains("waiting_on"),
            "the failed write must be logged: {crash_log}"
        );
    }

    #[test]
    fn codex_transcript_resolution_via_stored_path() {
        let fx = fixture();
        let root = dunce::canonicalize(fx.path()).unwrap();
        let transcript_dir = tempfile::tempdir().unwrap();
        let codex_file = transcript_dir.path().join("rollout-2026-09-12T14-28-28-s-codex-1.jsonl");

        std::fs::write(
            &codex_file,
            "{\"type\":\"session_meta\",\"payload\":{\"id\":\"s-codex-1\",\"cwd\":\"/tmp\"}}\n",
        )
        .unwrap();

        let sessions_dir = root.join(".bee").join("sessions");
        std::fs::create_dir_all(&sessions_dir).unwrap();
        write_json_file(
            &sessions_dir.join("s-codex-1.json"),
            &json!({
                "id": "s-codex-1",
                "transcript_path": codex_file.to_string_lossy()
            }),
        );

        let resolved = resolve_transcript_for(&root, Some("s-codex-1"));
        assert_eq!(resolved, Some(codex_file));
    }

    #[test]
    fn codex_transcript_resolution_via_fallback_dir() {
        let _transcript_guard = lock_transcript_env();
        let fx = fixture();
        let root = dunce::canonicalize(fx.path()).unwrap();

        let codex_home_dir = tempfile::tempdir().unwrap();
        unsafe { std::env::set_var("CODEX_HOME", codex_home_dir.path()) };

        let rollout_dir = codex_home_dir.path().join("sessions").join("2026").join("09").join("12");
        std::fs::create_dir_all(&rollout_dir).unwrap();
        let rollout_file = rollout_dir.join("rollout-2026-09-12T14-28-28-s-codex-fallback.jsonl");

        std::fs::write(
            &rollout_file,
            "{\"type\":\"session_meta\",\"payload\":{\"id\":\"s-codex-fallback\",\"cwd\":\"/tmp\"}}\n",
        )
        .unwrap();

        let resolved = resolve_transcript_for(&root, Some("s-codex-fallback"));
        unsafe { std::env::remove_var("CODEX_HOME") };

        assert_eq!(resolved, Some(rollout_file));
    }

    #[test]
    fn refusal_to_pick_another_sessions_newest_file() {
        let _transcript_guard = lock_transcript_env();
        let fx = fixture();
        let root = dunce::canonicalize(fx.path()).unwrap();

        let claude_config = tempfile::tempdir().unwrap();
        let codex_home = tempfile::tempdir().unwrap();
        unsafe { std::env::set_var("CLAUDE_CONFIG_DIR", claude_config.path()) };
        unsafe { std::env::set_var("CODEX_HOME", codex_home.path()) };

        // Create transcript for session-alpha in Claude projects dir
        write_transcript(
            claude_config.path(),
            &root,
            "session-alpha",
            &[r#"{"type":"session_meta","payload":{"id":"session-alpha"}}"#],
        );

        // Create transcript for session-alpha in Codex dir
        let codex_dir = codex_home.path().join("sessions").join("2026").join("09").join("12");
        std::fs::create_dir_all(&codex_dir).unwrap();
        std::fs::write(
            codex_dir.join("rollout-2026-09-12T15-00-00-session-alpha.jsonl"),
            "{\"type\":\"session_meta\",\"payload\":{\"id\":\"session-alpha\"}}\n",
        )
        .unwrap();

        // Querying for session-beta (which has no transcript) must return None, NOT borrow session-alpha
        let resolved_beta = resolve_transcript_for(&root, Some("session-beta"));
        assert_eq!(resolved_beta, None, "must refuse to borrow another session's file");

        // Querying with None session_id must return None, NOT pick newest file
        let resolved_none = resolve_transcript_for(&root, None);
        assert_eq!(resolved_none, None, "must return None when session_id is None");

        // Stored transcript_path pointing to a file with mismatched identity must be refused
        let sessions_dir = root.join(".bee").join("sessions");
        std::fs::create_dir_all(&sessions_dir).unwrap();
        let alpha_codex_path = codex_dir.join("rollout-2026-09-12T15-00-00-session-alpha.jsonl");
        write_json_file(
            &sessions_dir.join("session-gamma.json"),
            &json!({
                "id": "session-gamma",
                "transcript_path": alpha_codex_path.to_string_lossy()
            }),
        );
        let resolved_gamma = resolve_transcript_for(&root, Some("session-gamma"));
        assert_eq!(resolved_gamma, None, "mismatched identity in stored transcript_path must be refused");

        unsafe { std::env::remove_var("CLAUDE_CONFIG_DIR") };
        unsafe { std::env::remove_var("CODEX_HOME") };
    }

    #[test]
    fn token_usage_aggregation_without_double_counting_cumulative_totals() {
        let events = vec![
            json!({
                "type": "turn_context",
                "payload": {
                    "model": "o3-mini"
                }
            }),
            // Codex event_msg token_count request 1
            json!({
                "type": "event_msg",
                "payload": {
                    "type": "token_count",
                    "info": {
                        "last_token_usage": {
                            "input_tokens": 100,
                            "output_tokens": 60,
                            "cached_input_tokens": 20,
                            "cache_write_input_tokens": 10,
                            "total_tokens": 160
                        },
                        "total_token_usage": {
                            "input_tokens": 100,
                            "output_tokens": 60,
                            "cached_input_tokens": 20,
                            "cache_write_input_tokens": 10,
                            "total_tokens": 160
                        }
                    }
                }
            }),
            // Duplicate of request 1
            json!({
                "type": "event_msg",
                "payload": {
                    "type": "token_count",
                    "info": {
                        "last_token_usage": {
                            "input_tokens": 100,
                            "output_tokens": 60,
                            "cached_input_tokens": 20,
                            "cache_write_input_tokens": 10,
                            "total_tokens": 160
                        },
                        "total_token_usage": {
                            "input_tokens": 100,
                            "output_tokens": 60,
                            "cached_input_tokens": 20,
                            "cache_write_input_tokens": 10,
                            "total_tokens": 160
                        }
                    }
                }
            }),
            // Codex event_msg token_count request 2
            json!({
                "type": "event_msg",
                "payload": {
                    "type": "token_count",
                    "info": {
                        "last_token_usage": {
                            "input_tokens": 40,
                            "output_tokens": 20,
                            "cached_input_tokens": 5,
                            "cache_write_input_tokens": 0,
                            "total_tokens": 60
                        },
                        "total_token_usage": {
                            "input_tokens": 140,
                            "output_tokens": 80,
                            "cached_input_tokens": 25,
                            "cache_write_input_tokens": 10,
                            "total_tokens": 220
                        }
                    }
                }
            }),
            // Codex event_msg token_count request 3
            json!({
                "type": "event_msg",
                "payload": {
                    "type": "token_count",
                    "info": {
                        "last_token_usage": {
                            "input_tokens": 10,
                            "output_tokens": 5,
                            "cached_input_tokens": 0,
                            "cache_write_input_tokens": 0,
                            "total_tokens": 15
                        },
                        "total_token_usage": {
                            "input_tokens": 150,
                            "output_tokens": 85,
                            "cached_input_tokens": 25,
                            "cache_write_input_tokens": 10,
                            "total_tokens": 235
                        }
                    }
                }
            }),
        ];

        let agg = aggregate_usage(&events);
        assert_eq!(agg.models.0.len(), 1);
        let (model, acc) = &agg.models.0[0];
        assert_eq!(model, "o3-mini");
        // Normalized uncached input:
        // req 1: 100 - 20 - 10 = 70
        // req 2: 40 - 5 - 0 = 35
        // req 3: 10 - 0 - 0 = 10
        // Total uncached input: 70 + 35 + 10 = 115
        assert_eq!(acc.input, 115.0);
        // Incremental output: 60 + 20 + 5 = 85
        assert_eq!(acc.output, 85.0);
        // Incremental cached: 20 + 5 + 0 = 25
        assert_eq!(acc.cache_read, 25.0);
        // Incremental cache_write: 10 + 0 + 0 = 10
        assert_eq!(acc.cache_write, 10.0);
        // Total = 115 + 85 + 10 + 25 = 235
        assert_eq!(acc.total, 235.0);
    }

    #[test]
    fn commentary_only_and_tool_only_turn_end_subject() {
        // Commentary only
        let commentary_events = vec![
            json!({
                "type": "response_item",
                "payload": {
                    "type": "message",
                    "role": "assistant",
                    "phase": "commentary",
                    "content": [
                        {
                            "type": "output_text",
                            "text": "Reviewing tests...\nReady to verify changes."
                        }
                    ]
                }
            }),
        ];
        assert_eq!(
            turn_end_subject(Some(commentary_events)),
            Some("Ready to verify changes.".to_string())
        );

        // Commentary and final_answer: final_answer takes priority
        let both_events = vec![
            json!({
                "type": "response_item",
                "payload": {
                    "type": "message",
                    "role": "assistant",
                    "phase": "commentary",
                    "content": [{"type": "output_text", "text": "Commentary here"}]
                }
            }),
            json!({
                "type": "response_item",
                "payload": {
                    "type": "message",
                    "role": "assistant",
                    "phase": "final_answer",
                    "content": [{"type": "output_text", "text": "Final answer here"}]
                }
            }),
        ];
        assert_eq!(
            turn_end_subject(Some(both_events)),
            Some("Final answer here".to_string())
        );

        // Tool-only turn
        let tool_only_events = vec![
            json!({
                "type": "response_item",
                "payload": {
                    "type": "function_call",
                    "name": "spawn_agent",
                    "arguments": "{}"
                }
            }),
        ];
        assert_eq!(
            turn_end_subject(Some(tool_only_events)),
            Some("(turn ended)".to_string())
        );

        // Whitespace-only turn
        let ws_events = vec![
            json!({
                "type": "response_item",
                "payload": {
                    "type": "message",
                    "role": "assistant",
                    "phase": "final_answer",
                    "content": [{"type": "output_text", "text": "   \n\t  \n"}]
                }
            }),
        ];
        assert_eq!(
            turn_end_subject(Some(ws_events)),
            Some("(turn ended)".to_string())
        );
    }

    #[test]
    fn concurrent_session_isolation() {
        let _perf_guard = lock_perf_env();
        let _transcript_guard = lock_transcript_env();
        let perf = tempfile::tempdir().unwrap();
        let claude_config = tempfile::tempdir().unwrap();
        unsafe { std::env::set_var("BEEHIVE_PERF_DIR", perf.path()) };
        unsafe { std::env::set_var("CLAUDE_CONFIG_DIR", claude_config.path()) };

        let fx1 = fixture();
        let root1 = dunce::canonicalize(fx1.path()).unwrap();
        write_json_file(&root1.join(".bee").join("config.json"), &json!({}));
        write_json_file(&root1.join(".bee").join("state.json"), &json!({"phase": "idle"}));

        let fx2 = fixture();
        let root2 = dunce::canonicalize(fx2.path()).unwrap();
        write_json_file(&root2.join(".bee").join("config.json"), &json!({}));
        write_json_file(&root2.join(".bee").join("state.json"), &json!({"phase": "idle"}));

        // Write distinct transcripts for s-1 and s-2 in their respective project roots
        write_transcript(
            claude_config.path(),
            &root1,
            "s-1",
            &[r#"{"type":"assistant","message":{"content":[{"type":"text","text":"s1 waiting for user"}]}}"#],
        );
        write_transcript(
            claude_config.path(),
            &root2,
            "s-2",
            &[r#"{"type":"assistant","message":{"content":[{"type":"text","text":"s2 waiting for approval"}]}}"#],
        );

        // Verify transcript resolution isolation
        assert_eq!(
            resolve_transcript_for(&root1, Some("s-1")),
            Some(claude_config.path().join("projects").join(encode_project_dir(&root1.to_string_lossy())).join("s-1.jsonl"))
        );
        assert_eq!(resolve_transcript_for(&root1, Some("s-2")), None);
        assert_eq!(
            resolve_transcript_for(&root2, Some("s-2")),
            Some(claude_config.path().join("projects").join(encode_project_dir(&root2.to_string_lossy())).join("s-2.jsonl"))
        );
        assert_eq!(resolve_transcript_for(&root2, Some("s-1")), None);

        // Stop s-1
        let body1 = json!({
            "hook_event_name": "Stop",
            "cwd": root1.to_string_lossy(),
            "session_id": "s-1",
        });
        assert_eq!(run_inner(&[], &serde_json::to_string(&body1).unwrap()), Ok(()));

        let state1: Value = serde_json::from_str(
            &std::fs::read_to_string(root1.join(".bee").join("state.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(state1["waiting_on"]["session"], "s-1");
        assert_eq!(state1["waiting_on"]["subject"], "s1 waiting for user");

        // Stop s-2
        let body2 = json!({
            "hook_event_name": "Stop",
            "cwd": root2.to_string_lossy(),
            "session_id": "s-2",
        });
        assert_eq!(run_inner(&[], &serde_json::to_string(&body2).unwrap()), Ok(()));

        let state2: Value = serde_json::from_str(
            &std::fs::read_to_string(root2.join(".bee").join("state.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(state2["waiting_on"]["session"], "s-2");
        assert_eq!(state2["waiting_on"]["subject"], "s2 waiting for approval");

        unsafe { std::env::remove_var("BEEHIVE_PERF_DIR") };
        unsafe { std::env::remove_var("CLAUDE_CONFIG_DIR") };
    }

    #[test]
    fn codex_repeated_token_count_dedup_and_multiple_requests_in_turn() {
        let events = vec![
            // Model settings
            json!({
                "type": "event_msg",
                "payload": {
                    "type": "thread_settings_applied",
                    "thread_settings": { "model": "o3-mini" }
                }
            }),
            // Turn starts
            json!({
                "type": "event_msg",
                "payload": { "type": "task_started", "turn_id": "turn-1" }
            }),
            // First LLM request: info has no turn_id/response_id.
            // Emitted four times identically as observed in live Codex transcripts!
            json!({
                "type": "event_msg",
                "payload": {
                    "type": "token_count",
                    "info": {
                        "last_token_usage": {
                            "input_tokens": 1000,
                            "cached_input_tokens": 800,
                            "output_tokens": 100,
                            "total_tokens": 1100
                        },
                        "total_token_usage": {
                            "input_tokens": 1000,
                            "cached_input_tokens": 800,
                            "output_tokens": 100,
                            "total_tokens": 1100
                        }
                    }
                }
            }),
            json!({
                "type": "event_msg",
                "payload": {
                    "type": "token_count",
                    "info": {
                        "last_token_usage": {
                            "input_tokens": 1000,
                            "cached_input_tokens": 800,
                            "output_tokens": 100,
                            "total_tokens": 1100
                        },
                        "total_token_usage": {
                            "input_tokens": 1000,
                            "cached_input_tokens": 800,
                            "output_tokens": 100,
                            "total_tokens": 1100
                        }
                    }
                }
            }),
            json!({
                "type": "event_msg",
                "payload": {
                    "type": "token_count",
                    "info": {
                        "last_token_usage": {
                            "input_tokens": 1000,
                            "cached_input_tokens": 800,
                            "output_tokens": 100,
                            "total_tokens": 1100
                        },
                        "total_token_usage": {
                            "input_tokens": 1000,
                            "cached_input_tokens": 800,
                            "output_tokens": 100,
                            "total_tokens": 1100
                        }
                    }
                }
            }),
            json!({
                "type": "event_msg",
                "payload": {
                    "type": "token_count",
                    "info": {
                        "last_token_usage": {
                            "input_tokens": 1000,
                            "cached_input_tokens": 800,
                            "output_tokens": 100,
                            "total_tokens": 1100
                        },
                        "total_token_usage": {
                            "input_tokens": 1000,
                            "cached_input_tokens": 800,
                            "output_tokens": 100,
                            "total_tokens": 1100
                        }
                    }
                }
            }),
            // Second LLM request within the same turn: total_token_usage advances
            json!({
                "type": "event_msg",
                "payload": {
                    "type": "token_count",
                    "info": {
                        "last_token_usage": {
                            "input_tokens": 1500,
                            "cached_input_tokens": 1200,
                            "output_tokens": 150,
                            "total_tokens": 1650
                        },
                        "total_token_usage": {
                            "input_tokens": 2500,
                            "cached_input_tokens": 2000,
                            "output_tokens": 250,
                            "total_tokens": 2750
                        }
                    }
                }
            }),
            // Duplicate of second request
            json!({
                "type": "event_msg",
                "payload": {
                    "type": "token_count",
                    "info": {
                        "last_token_usage": {
                            "input_tokens": 1500,
                            "cached_input_tokens": 1200,
                            "output_tokens": 150,
                            "total_tokens": 1650
                        },
                        "total_token_usage": {
                            "input_tokens": 2500,
                            "cached_input_tokens": 2000,
                            "output_tokens": 250,
                            "total_tokens": 2750
                        }
                    }
                }
            }),
        ];

        let agg = aggregate_usage(&events);
        assert_eq!(agg.models.0.len(), 1);
        let (model, acc) = &agg.models.0[0];
        // Dedup must NOT count identical records 4 times:
        // First request: uncached input = 1000 - 800 = 200, output = 100, cached = 800
        // Second request: uncached input = 1500 - 1200 = 300, output = 150, cached = 1200
        // Total uncached input = 500
        assert_eq!(acc.input, 500.0);
        assert_eq!(acc.output, 250.0);
        assert_eq!(acc.cache_read, 2000.0);
        assert_eq!(acc.total, 2750.0);
        assert_eq!(model, "o3-mini");
    }

    #[test]
    fn codex_input_tokens_includes_cached_normalization() {
        // Observed live Codex record: input=202967, cached=194560, output=440, total=203407
        let events = vec![
            json!({
                "type": "turn_context",
                "payload": { "model": "o3-mini" }
            }),
            json!({
                "type": "event_msg",
                "payload": {
                    "type": "token_count",
                    "info": {
                        "last_token_usage": {
                            "input_tokens": 202967,
                            "cached_input_tokens": 194560,
                            "cache_write_input_tokens": 0,
                            "output_tokens": 440,
                            "total_tokens": 203407
                        },
                        "total_token_usage": {
                            "input_tokens": 202967,
                            "cached_input_tokens": 194560,
                            "cache_write_input_tokens": 0,
                            "output_tokens": 440,
                            "total_tokens": 203407
                        }
                    }
                }
            }),
        ];
        let agg = aggregate_usage(&events);
        let (_, acc) = &agg.models.0[0];
        // Normalized uncached input = 202967 - 194560 = 8407
        assert_eq!(acc.input, 8407.0);
        assert_eq!(acc.cache_read, 194560.0);
        assert_eq!(acc.output, 440.0);
        // Total must equal raw input + output = 203407, NOT double-counting cached tokens!
        assert_eq!(acc.total, 203407.0);
    }

    #[test]
    fn codex_thread_settings_applied_nested_and_no_past_model_assignment() {
        let events = vec![
            // Session starts with model A
            json!({
                "type": "turn_context",
                "payload": { "model": "model-a" }
            }),
            json!({
                "type": "event_msg",
                "payload": {
                    "type": "token_count",
                    "info": {
                        "last_token_usage": { "input_tokens": 100, "cached_input_tokens": 0, "output_tokens": 20, "total_tokens": 120 },
                        "total_token_usage": { "input_tokens": 100, "cached_input_tokens": 0, "output_tokens": 20, "total_tokens": 120 }
                    }
                }
            }),
            // Model changes mid-session via nested event_msg thread_settings_applied
            json!({
                "type": "event_msg",
                "payload": {
                    "type": "thread_settings_applied",
                    "thread_settings": { "model": "model-b" }
                }
            }),
            json!({
                "type": "event_msg",
                "payload": {
                    "type": "token_count",
                    "info": {
                        "last_token_usage": { "input_tokens": 200, "cached_input_tokens": 0, "output_tokens": 40, "total_tokens": 240 },
                        "total_token_usage": { "input_tokens": 300, "cached_input_tokens": 0, "output_tokens": 60, "total_tokens": 360 }
                    }
                }
            }),
        ];

        let agg = aggregate_usage(&events);
        assert_eq!(agg.models.0.len(), 2);
        // Past record must remain with model-a, NOT assigned to model-b!
        assert_eq!(agg.models.0[0].0, "model-a");
        assert_eq!(agg.models.0[0].1.input, 100.0);
        assert_eq!(agg.models.0[0].1.output, 20.0);
        assert_eq!(agg.models.0[1].0, "model-b");
        assert_eq!(agg.models.0[1].1.input, 200.0);
        assert_eq!(agg.models.0[1].1.output, 40.0);
    }

    #[test]
    fn codex_turn_boundary_latest_tool_only_turn_does_not_reuse_old_final() {
        // Counterexample:
        // old task_started; old final_answer OLD; old task_complete;
        // new task_started; new function_call
        let events = vec![
            json!({
                "type": "event_msg",
                "payload": { "type": "task_started", "turn_id": "turn-1" }
            }),
            json!({
                "type": "response_item",
                "payload": {
                    "type": "message",
                    "role": "assistant",
                    "phase": "final_answer",
                    "content": [{ "type": "output_text", "text": "OLD answer" }]
                }
            }),
            json!({
                "type": "event_msg",
                "payload": { "type": "task_complete", "turn_id": "turn-1", "last_agent_message": "OLD answer" }
            }),
            json!({
                "type": "event_msg",
                "payload": { "type": "task_started", "turn_id": "turn-2" }
            }),
            json!({
                "type": "response_item",
                "payload": {
                    "type": "function_call",
                    "name": "shell",
                    "arguments": "{}"
                }
            }),
        ];

        // The latest turn (turn-2) is tool-only; it must NOT return "OLD answer"!
        let subject = turn_end_subject(Some(events));
        assert_eq!(subject, Some("(turn ended)".to_string()));
    }

    #[test]
    fn codex_rollup_preserves_full_uuid_when_session_meta_missing() {
        let file = PathBuf::from("/path/to/rollout-2026-09-12T14-28-28-01a095e4-8306-70d0-bf1f-7a48da530e71.jsonl");
        let events = vec![
            json!({
                "type": "turn_context",
                "payload": { "model": "o3-mini" }
            }),
            json!({
                "type": "event_msg",
                "payload": {
                    "type": "token_count",
                    "info": {
                        "last_token_usage": { "input_tokens": 10, "output_tokens": 5 },
                        "total_token_usage": { "input_tokens": 10, "output_tokens": 5 }
                    }
                }
            }),
        ];

        let rollup = rollup_from_events(&file, &events).expect("rollup must succeed");
        // Must preserve the FULL 36-character UUID, NOT truncate to "7a48da530e71"!
        assert_eq!(rollup.session_id, "01a095e4-8306-70d0-bf1f-7a48da530e71");
    }

    #[test]
    fn codex_rollup_does_not_use_response_item_payload_id_as_session_id() {
        let file = PathBuf::from("/path/to/rollout-2026-09-12T14-28-28-01a095e4-8306-70d0-bf1f-7a48da530e71.jsonl");
        let events = vec![
            json!({
                "type": "turn_context",
                "payload": { "model": "o3-mini" }
            }),
            json!({
                "type": "response_item",
                "payload": {
                    "id": "msg_123",
                    "type": "message",
                    "role": "assistant",
                    "content": [{"type": "text", "text": "Hello"}]
                }
            }),
            json!({
                "type": "event_msg",
                "payload": {
                    "type": "token_count",
                    "info": {
                        "last_token_usage": { "input_tokens": 10, "output_tokens": 5 },
                        "total_token_usage": { "input_tokens": 10, "output_tokens": 5 }
                    }
                }
            }),
        ];

        let rollup = rollup_from_events(&file, &events).expect("rollup must succeed");
        // Must NOT use "msg_123" from response_item payload.id!
        assert_eq!(rollup.session_id, "01a095e4-8306-70d0-bf1f-7a48da530e71");
    }

    #[test]
    fn claude_turn_end_subject_preserves_assistant_text_across_tool_result() {
        let events = vec![
            json!({
                "type": "assistant",
                "message": {
                    "content": [
                        { "type": "text", "text": "Keep existing subject" }
                    ]
                }
            }),
            json!({
                "type": "user",
                "message": {
                    "content": [
                        {
                            "type": "tool_result",
                            "tool_use_id": "tool_123",
                            "content": "some result"
                        }
                    ]
                }
            }),
            json!({
                "type": "assistant",
                "message": {
                    "content": [
                        {
                            "type": "tool_use",
                            "id": "tool_456",
                            "name": "bash",
                            "input": {}
                        }
                    ]
                }
            }),
        ];

        let subject = turn_end_subject(Some(events));
        assert_eq!(subject, Some("Keep existing subject".to_string()));
    }

    #[test]
    fn extract_validated_session_id_from_stem_safety_and_rejection() {
        // Safe UTF-8 handling: malformed Unicode slicing must not panic
        let non_boundary_stem = format!("A日{}", "x".repeat(34));
        assert_eq!(extract_validated_session_id_from_stem(&non_boundary_stem), None);

        let unicode_rollout = "rollout-2026-🎉-something";
        assert_eq!(extract_validated_session_id_from_stem(unicode_rollout), None);

        // Reject arbitrary rollout suffix without timestamp or uuid
        assert_eq!(extract_validated_session_id_from_stem("rollout-arbitrary-suffix"), None);
        assert_eq!(extract_validated_session_id_from_stem("rollout-invalid-uuid-format"), None);

        // Valid timestamped rollout with custom session slug
        assert_eq!(
            extract_validated_session_id_from_stem("rollout-2026-09-12T14-28-28-s-codex-1"),
            Some("s-codex-1".to_string())
        );

        // Valid timestamped rollout with UUID
        assert_eq!(
            extract_validated_session_id_from_stem("rollout-2026-09-12T14-28-28-01a095e4-8306-70d0-bf1f-7a48da530e71"),
            Some("01a095e4-8306-70d0-bf1f-7a48da530e71".to_string())
        );

        // Valid direct UUID rollout
        assert_eq!(
            extract_validated_session_id_from_stem("rollout-01a095e4-8306-70d0-bf1f-7a48da530e71"),
            Some("01a095e4-8306-70d0-bf1f-7a48da530e71".to_string())
        );

        // Non-rollout standard session id
        assert_eq!(
            extract_validated_session_id_from_stem("sess-1"),
            Some("sess-1".to_string())
        );
    }

    fn settle_with_worker_env(root: &Path, extra: Value, worker: bool) -> Option<String> {
        let _guard = crate::hooks::herding_env_lock();
        let prior = std::env::var_os("BEE_HERDING_WORKER");
        unsafe {
            if worker {
                std::env::set_var("BEE_HERDING_WORKER", "1");
            } else {
                std::env::remove_var("BEE_HERDING_WORKER");
            }
        };
        let mut body = json!({"hook_event_name": "Stop", "cwd": root.to_string_lossy()});
        if let Value::Object(m) = extra {
            for (k, v) in m {
                body[k.as_str()] = v;
            }
        }
        let ctx = read_hook_context(HOOK_NAME, &[], &serde_json::to_string(&body).unwrap());
        let root = ctx.root.clone().expect("fixture root resolves");
        let res = super::obligations::answer(&root, &ctx);
        unsafe {
            match prior {
                Some(v) => std::env::set_var("BEE_HERDING_WORKER", v),
                None => std::env::remove_var("BEE_HERDING_WORKER"),
            }
        };
        res
    }

    fn settle(root: &Path, extra: Value) -> Option<String> {
        settle_with_worker_env(root, extra, false)
    }

    fn record_scope_input_with_worker_env(root: &Path, text: &str, worker: bool) {
        let _guard = crate::hooks::ScratchHome::new();
        let prior = std::env::var_os("BEE_HERDING_WORKER");
        unsafe {
            if worker {
                std::env::set_var("BEE_HERDING_WORKER", "1");
            } else {
                std::env::remove_var("BEE_HERDING_WORKER");
            }
        };
        let body = json!({
            "hook_event_name": "Stop",
            "cwd": root.to_string_lossy(),
            "record_scope_input": text,
        });
        let stdin = serde_json::to_string(&body).unwrap();
        let _ = run_inner(&[], &stdin);
        unsafe {
            match prior {
                Some(v) => std::env::set_var("BEE_HERDING_WORKER", v),
                None => std::env::remove_var("BEE_HERDING_WORKER"),
            }
        };
    }

    fn record_scope(root: &Path, text: &str) {
        record_scope_input_with_worker_env(root, text, false);
    }

    fn owed(root: &Path) -> Vec<Value> {
        let out = settle(root, json!({"obligations_only": true})).expect("an obligations payload answers");
        let parsed: Value = serde_json::from_str(&out).unwrap();
        parsed["obligations"].as_array().unwrap().clone()
    }

    fn claimed_cell_fixture() -> tempfile::TempDir {
        let fx = fixture();
        write_json_file(
            &fx.path().join(".bee").join("cells").join("demo-1.json"),
            &json!({"id": "demo-1", "feature": "demo", "status": "claimed"}),
        );
        fx
    }

    fn high_risk_planning_fixture() -> tempfile::TempDir {
        let fx = fixture();
        let root = fx.path();
        let plan = root.join("docs").join("history").join("demo").join("plan.md");
        std::fs::create_dir_all(plan.parent().unwrap()).unwrap();
        std::fs::write(&plan, "# plan\n").unwrap();
        write_json_file(
            &root.join(".bee").join("state.json"),
            &json!({"feature": "demo", "phase": "planning", "mode": "high-risk", "gate_preview": {"feature": "demo"}}),
        );
        fx
    }

    #[test]
    fn settle_returns_a_claimed_uncapped_cell_once_as_cap() {
        let fx = claimed_cell_fixture();
        let owed = owed(fx.path());
        assert_eq!(owed.len(), 1, "{owed:?}");
        assert_eq!(owed[0]["kind"], "cap");
        assert_eq!(owed[0]["key"], "demo:cap:demo-1");
        assert_eq!(owed[0]["cell"], "demo-1");
        assert!(owed[0]["message"].as_str().unwrap().contains("bee cells finish --id demo-1"));
        assert!(owed[0]["user_notice"].as_str().unwrap().contains("demo-1"));
    }

    #[test]
    fn settle_never_returns_the_same_key_twice() {
        let fx = claimed_cell_fixture();
        assert_eq!(owed(fx.path()).len(), 1);
        assert!(owed(fx.path()).is_empty());
    }

    #[test]
    fn settle_returns_missing_advisor_debt_once_for_a_gate_ready_high_risk_plan() {
        let fx = high_risk_planning_fixture();
        let root = fx.path();
        let sha = crate::verbs::state_group::advisor_ref_anchors(root, &json!("demo"))["plan_sha256"]
            .as_str()
            .unwrap()
            .to_string();
        let first = owed(root);
        assert_eq!(first.len(), 1, "{first:?}");
        assert_eq!(first[0]["kind"], "advisor");
        assert_eq!(first[0]["key"], format!("demo:advisor:{sha}"));
        assert!(first[0].get("cell").is_none());
        assert!(first[0]["message"].as_str().unwrap().contains("5 runs"));
        assert!(first[0]["message"].as_str().unwrap().contains("hat-facts-gaps, hat-risks, hat-value, hat-alternatives, hat-user-impact"));
        assert!(first[0]["user_notice"].as_str().unwrap().contains("5 runs"));
        assert!(first[0]["user_notice"].as_str().unwrap().contains("hat-facts-gaps, hat-risks, hat-value, hat-alternatives, hat-user-impact"));
        assert!(owed(root).is_empty());
    }

    #[test]
    fn settle_owes_no_advisor_once_a_fresh_advisor_ref_is_recorded() {
        let fx = high_risk_planning_fixture();
        let root = fx.path();
        let anchors = crate::verbs::state_group::advisor_ref_anchors(root, &json!("demo"));
        write_json_file(
            &root.join(".bee").join("state.json"),
            &json!({"feature": "demo", "phase": "planning", "mode": "high-risk", "gate_preview": {"feature": "demo"},
                    "advisor_ref": {"feature": "demo", "newest_decision_id": anchors["newest_decision_id"], "plan_sha256": anchors["plan_sha256"]}}),
        );
        assert!(owed(root).is_empty());
    }

    #[test]
    fn settle_in_a_herding_worker_returns_no_obligations() {
        let fx = claimed_cell_fixture();
        let worker_owed = {
            let out = settle_with_worker_env(fx.path(), json!({"obligations_only": true}), true)
                .expect("an obligations payload answers");
            let parsed: Value = serde_json::from_str(&out).unwrap();
            parsed["obligations"].as_array().unwrap().clone()
        };
        let non_worker_owed = owed(fx.path());
        assert!(worker_owed.is_empty(), "{worker_owed:?}");
        assert_eq!(non_worker_owed.len(), 1);
    }

    #[test]
    fn settle_with_pi_harness_workflow_off_returns_no_obligations() {
        let fx = claimed_cell_fixture();
        write_json_file(&fx.path().join(".bee").join("config.json"), &json!({"pi_harness_workflow": false}));
        assert!(owed(fx.path()).is_empty());
    }

    #[test]
    fn settle_with_an_unwritable_served_record_returns_no_obligations() {
        let fx = claimed_cell_fixture();
        std::fs::write(fx.path().join(".bee").join("runtime"), "not a directory").unwrap();
        assert!(owed(fx.path()).is_empty());
    }

    #[test]
    fn settle_skip_key_marks_the_key_served() {
        let fx = claimed_cell_fixture();
        let out = settle(fx.path(), json!({"skip_key": "demo:cap:demo-1"}));
        assert_eq!(out.as_deref(), Some(""));
        assert!(owed(fx.path()).is_empty());
    }

    #[test]
    fn a_payload_without_obligations_only_is_not_an_obligations_answer() {
        let fx = claimed_cell_fixture();
        assert_eq!(settle(fx.path(), json!({})), None);
        assert_eq!(settle(fx.path(), json!({"obligations_only": false})), None);
        assert!(!fx.path().join(".bee").join("runtime").join("settle-obligations.json").exists());
        assert_eq!(owed(fx.path()).len(), 1);
    }

    #[test]
    fn settle_owes_no_cap_while_dispatched_worker_is_running() {
        let fx = claimed_cell_fixture();
        let root = fx.path();
        write_json_file(
            &root.join(".bee").join("state.json"),
            &json!({"workers": [{"nickname": "w-demo", "cell": "demo-1", "status": "running"}]}),
        );
        let job_dir = root.join(".bee").join("mailbox").join("w-demo");
        write_json_file(&job_dir.join("job.json"), &json!({"job_id": "w-demo", "cell_id": "demo-1"}));
        assert!(owed(root).is_empty());
        write_json_file(&job_dir.join("result-1.json"), &json!({"status": "done"}));
        let after = owed(root);
        assert_eq!(after.len(), 1, "{after:?}");
        assert_eq!(after[0]["kind"], "cap");
        assert_eq!(after[0]["cell"], "demo-1");
        assert!(owed(root).is_empty());
    }

    #[test]
    fn settle_owes_cap_when_claim_belongs_to_live_session_without_running_worker() {
        let fx = claimed_cell_fixture();
        let root = fx.path();
        write_json_file(
            &root.join(".bee").join("claims").join("demo-1.json"),
            &json!({"cell": "demo-1", "session": "s-live", "ttl_seconds": 3600, "claimed_at": now_iso()}),
        );
        write_json_file(
            &root.join(".bee").join("sessions").join("s-live.json"),
            &json!({"id": "s-live", "status": "active", "last_heartbeat": now_iso()}),
        );
        let after = owed(root);
        assert_eq!(after.len(), 1, "{after:?}");
        assert_eq!(after[0]["kind"], "cap");
        assert_eq!(after[0]["cell"], "demo-1");
    }

    #[test]
    fn a_matching_scope_input_is_recorded_and_non_matching_is_not() {
        let fx = fixture();
        let root = fx.path();
        record_scope(root, "please change the interface");
        let runtime_file = root.join(".bee").join("runtime").join("scope-inputs.jsonl");
        assert!(runtime_file.exists());
        let lines = super::read_jsonl(&runtime_file);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0]["text"], "please change the interface");

        record_scope(root, "just an ordinary greeting");
        let lines_after = super::read_jsonl(&runtime_file);
        assert_eq!(lines_after.len(), 1);
    }

    #[test]
    fn config_pi_scope_words_replaces_default_list() {
        let fx = fixture();
        let root = fx.path();
        write_json_file(
            &root.join(".bee").join("config.json"),
            &json!({"pi_scope_words": ["custom_trigger"]}),
        );
        record_scope(root, "please change the interface");
        let runtime_file = root.join(".bee").join("runtime").join("scope-inputs.jsonl");
        assert!(!runtime_file.exists());

        record_scope(root, "we have custom_trigger here");
        let lines = super::read_jsonl(&runtime_file);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0]["text"], "we have custom_trigger here");
    }

    #[test]
    fn default_list_does_not_match_vietnamese_khong_or_bare_change() {
        let fx = fixture();
        let root = fx.path();
        record_scope(root, "Tôi không thích làm thế");
        record_scope(root, "Please change this now");
        let runtime_file = root.join(".bee").join("runtime").join("scope-inputs.jsonl");
        assert!(!runtime_file.exists());
    }

    #[test]
    fn empty_pi_scope_words_records_nothing() {
        let fx = fixture();
        let root = fx.path();
        write_json_file(
            &root.join(".bee").join("config.json"),
            &json!({"pi_scope_words": []}),
        );
        record_scope(root, "please change the interface");
        let runtime_file = root.join(".bee").join("runtime").join("scope-inputs.jsonl");
        assert!(!runtime_file.exists());
    }

    #[test]
    fn kill_switch_and_worker_env_record_nothing() {
        let fx = fixture();
        let root = fx.path();
        write_json_file(
            &root.join(".bee").join("config.json"),
            &json!({"pi_harness_workflow": false}),
        );
        record_scope(root, "please change the interface");
        let runtime_file = root.join(".bee").join("runtime").join("scope-inputs.jsonl");
        assert!(!runtime_file.exists());

        let fx2 = fixture();
        let root2 = fx2.path();
        record_scope_input_with_worker_env(root2, "please change the interface", true);
        let runtime_file2 = root2.join(".bee").join("runtime").join("scope-inputs.jsonl");
        assert!(!runtime_file2.exists());
    }

    #[test]
    fn recorded_scope_input_returned_once_with_obligation_message_and_skip() {
        let fx = fixture();
        let root = fx.path();
        write_json_file(
            &root.join(".bee").join("state.json"),
            &json!({"feature": "demo"}),
        );
        record_scope(root, "change the database schema");
        let first = owed(root);
        assert_eq!(first.len(), 1, "{first:?}");
        assert_eq!(first[0]["kind"], "scope");
        let sha = sha2::Sha256::digest(b"change the database schema");
        let sha_hex = format!("{sha:x}");
        assert_eq!(first[0]["key"], format!("demo:scope:{sha_hex}"));
        let msg = first[0]["message"].as_str().unwrap();
        assert!(msg.contains("a change to an approved plan reopens the gate and only the user answers it"));
        assert!(msg.contains("/bee-obligation-skip"));
        assert!(first[0]["user_notice"].as_str().unwrap().contains("Esc stops it"));
        assert!(owed(root).is_empty());
    }

    #[test]
    fn decision_logged_after_input_clears_it() {
        let fx = fixture();
        let root = fx.path();
        write_json_file(
            &root.join(".bee").join("state.json"),
            &json!({"feature": "demo"}),
        );
        let runtime_file = root.join(".bee").join("runtime").join("scope-inputs.jsonl");
        std::fs::create_dir_all(runtime_file.parent().unwrap()).unwrap();
        std::fs::write(
            &runtime_file,
            json!({"text": "change the plan", "time": "2026-10-02T10:00:00.000Z", "feature": "demo"}).to_string() + "\n",
        ).unwrap();
        let dec_file = root.join(".bee").join("decisions.jsonl");
        std::fs::write(
            &dec_file,
            json!({"type": "decide", "id": "dec-1", "date": "2026-10-02T11:00:00.000Z"}).to_string() + "\n",
        ).unwrap();
        assert!(owed(root).is_empty());
    }

    #[test]
    fn at_most_one_scope_obligation_per_settle_picks_newest_and_pruning_cleans_file() {
        let fx = fixture();
        let root = fx.path();
        write_json_file(
            &root.join(".bee").join("state.json"),
            &json!({"feature": "demo"}),
        );
        let runtime_file = root.join(".bee").join("runtime").join("scope-inputs.jsonl");
        std::fs::create_dir_all(runtime_file.parent().unwrap()).unwrap();
        std::fs::write(
            &runtime_file,
            format!(
                "{}\n{}\n",
                json!({"text": "change the first thing", "time": "2026-10-02T10:00:00.000Z", "feature": "demo"}),
                json!({"text": "change the second thing", "time": "2026-10-02T10:05:00.000Z", "feature": "demo"})
            ),
        ).unwrap();
        let first = owed(root);
        assert_eq!(first.len(), 1, "{first:?}");
        assert_eq!(first[0]["kind"], "scope");
        let sha2 = format!("{:x}", sha2::Sha256::digest(b"change the second thing"));
        assert_eq!(first[0]["key"], format!("demo:scope:{sha2}"));

        let second = owed(root);
        assert_eq!(second.len(), 1, "{second:?}");
        let sha1 = format!("{:x}", sha2::Sha256::digest(b"change the first thing"));
        assert_eq!(second[0]["key"], format!("demo:scope:{sha1}"));

        assert!(owed(root).is_empty());

        record_scope(root, "change the third thing");
        let lines = super::read_jsonl(&runtime_file);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0]["text"], "change the third thing");
    }


    fn claude_turn(user: &str, assistant_texts: &[&str]) -> Vec<Value> {
        let mut events = vec![json!({"type":"user","message":{"content":user}})];
        for text in assistant_texts {
            events.push(json!({"type":"assistant","message":{"content":[{"type":"text","text":text}]}}));
        }
        events
    }

    #[test]
    fn agreement_without_a_verified_label_warns() {
        let events = claude_turn("use a cache?", &["You're right, a cache is the way to go."]);
        let warning = unverified_agreement_warning(&events).expect("warns");
        assert!(warning.contains("agents-verify-before-agreeing"), "{warning}");
        assert!(!warning.contains('\n'));
    }

    #[test]
    fn vietnamese_agreement_without_a_label_warns() {
        let events = claude_turn("dùng cache nhé?", &["Ý này hợp lý, em làm luôn."]);
        assert!(unverified_agreement_warning(&events).is_some());
    }

    #[test]
    fn a_reply_with_no_agreement_phrase_stays_quiet() {
        let events = claude_turn("use a cache?", &["The loader reads the file twice, so a cache helps."]);
        assert_eq!(unverified_agreement_warning(&events), None);
    }

    #[test]
    fn agreement_in_an_earlier_turn_stays_quiet() {
        let mut events = claude_turn("use a cache?", &["You're right, a cache is the way to go."]);
        events.extend(claude_turn("now rename it", &["Renamed the function."]));
        assert_eq!(unverified_agreement_warning(&events), None);
    }

    #[test]
    fn agreement_in_any_message_of_the_last_turn_warns() {
        let mut events = claude_turn("use a cache?", &["I agree with that plan."]);
        events.push(json!({"type":"assistant","message":{"content":[{"type":"tool_use","name":"Bash","input":{}}]}}));
        events.push(json!({"type":"user","message":{"content":[{"type":"tool_result","content":"ok"}]}}));
        events.push(json!({"type":"assistant","message":{"content":[{"type":"text","text":"Done."}]}}));
        assert!(unverified_agreement_warning(&events).is_some());
    }

    #[test]
    fn codex_shaped_agreement_without_a_label_warns() {
        let events = vec![
            json!({"type":"event_msg","payload":{"type":"task_started"}}),
            json!({"type":"response_item","payload":{"type":"message","role":"assistant","phase":"final_answer","content":[{"type":"output_text","text":"Makes sense, I will wire it up."}]}}),
        ];
        assert!(unverified_agreement_warning(&events).is_some());
    }

    #[test]
    fn codex_agreement_before_the_last_turn_start_stays_quiet() {
        let events = vec![
            json!({"type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"Makes sense."}]}}),
            json!({"type":"event_msg","payload":{"type":"task_started"}}),
            json!({"type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"Wired it up."}]}}),
        ];
        assert_eq!(unverified_agreement_warning(&events), None);
    }

    fn tool_turn(reply: &str) -> Vec<Value> {
        let mut events = vec![json!({"type":"user","message":{"content":"count the rows"}})];
        events.push(json!({"type":"assistant","message":{"content":[{"type":"tool_use","id":"t1","name":"Bash","input":{}}]}}));
        events.push(json!({"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"t1","content":"42"}]}}));
        events.push(json!({"type":"assistant","message":{"content":[{"type":"text","text":reply}]}}));
        events
    }

    fn long_reply() -> String {
        "The table holds 42 rows and the loader skipped none of them. ".repeat(8)
    }

    #[test]
    fn a_long_checked_reply_with_no_sources_block_warns() {
        let warning = uncited_checked_reply_warning(&tool_turn(&long_reply())).expect("warns");
        assert!(warning.contains("agents-verify-before-agreeing"), "{warning}");
    }

    #[test]
    fn a_cited_or_unverified_or_short_or_toolless_reply_is_not_flagged() {
        let cited = format!("{} See [1].\n\nSources:\n[1] rows.csv", long_reply());
        assert_eq!(uncited_checked_reply_warning(&tool_turn(&cited)), None);
        let unverified = format!("{} [unverified]", long_reply());
        assert_eq!(uncited_checked_reply_warning(&tool_turn(&unverified)), None);
        let all_marked = format!("{}\n", "The table holds 42 rows [unverified]. ".repeat(12));
        assert_eq!(uncited_checked_reply_warning(&tool_turn(&all_marked)), None);
        assert_eq!(uncited_checked_reply_warning(&tool_turn("Done, 42 rows.")), None);
        assert_eq!(uncited_checked_reply_warning(&claude_turn("count", &[&long_reply()])), None);
    }

    #[test]
    fn one_unverified_line_does_not_exempt_the_rest_of_a_long_reply() {
        let reply = format!("{}\nThe cache is cold [unverified].\n{}", long_reply(), long_reply());
        assert!(uncited_checked_reply_warning(&tool_turn(&reply)).is_some());
    }

    #[test]
    fn a_leading_unverified_line_does_not_exempt_many_short_uncited_lines() {
        let rest = "The loader skipped no rows here.\n".repeat(16);
        let reply = format!("Summary [unverified]\n{rest}");
        assert!(uncited_checked_reply_warning(&tool_turn(&reply)).is_some());
    }

    #[test]
    fn mixed_case_and_reasoned_markers_on_every_claim_line_pass() {
        let reply = format!(
            "{}\n\n{}",
            "The table holds 42 rows [UNVERIFIED].\n".repeat(8),
            "The cache is cold [unverified: no log read].\n".repeat(8)
        );
        assert!(reply.chars().count() >= 400);
        assert_eq!(uncited_checked_reply_warning(&tool_turn(&reply)), None);
    }

    #[test]
    fn a_marker_without_a_matching_sources_line_still_warns() {
        let reply = format!("{} See [2].\n\nSources:\n[1] rows.csv", long_reply());
        assert!(uncited_checked_reply_warning(&tool_turn(&reply)).is_some());
    }

    #[test]
    fn the_uncited_check_counts_characters_and_starts_at_four_hundred() {
        let at = "ồ".repeat(400);
        let under = "ồ".repeat(399);
        assert!(under.len() >= 400);
        assert!(uncited_checked_reply_warning(&tool_turn(&at)).is_some());
        assert_eq!(uncited_checked_reply_warning(&tool_turn(&under)), None);
    }

    #[test]
    fn a_vietnamese_nguon_sources_block_cites_a_checked_reply() {
        for heading in ["Nguồn:", "**Nguồn**", "## Nguồn", "NGUỒN:"] {
            let reply = format!("{} Xem [1].\n\n{heading}\n[1] rows.csv", long_reply());
            assert_eq!(uncited_checked_reply_warning(&tool_turn(&reply)), None, "{heading}");
        }
        let unmatched = format!("{} Xem [2].\n\nNguồn:\n[1] rows.csv", long_reply());
        assert!(uncited_checked_reply_warning(&tool_turn(&unmatched)).is_some());
    }

    fn cited_passes(body_tail: &str) -> bool {
        let reply = format!("{} {body_tail}", long_reply());
        uncited_checked_reply_warning(&tool_turn(&reply)).is_none()
    }

    #[test]
    fn sources_entries_on_the_heading_line_cite_a_checked_reply() {
        assert!(cited_passes("Xem [1] và [2].\n\nSources: [1] `a.rs:1` · [2] `b.rs:2`"));
        assert!(cited_passes("Xem [1].\n\n**Nguồn:** [1] x"));
        assert!(cited_passes("Xem [2].\n\nSources: [1] a · [2] b"));
        assert!(!cited_passes("Xem [3].\n\nSources: [1] a · [2] b"));
    }

    #[test]
    fn bulleted_sources_entries_cite_a_checked_reply() {
        assert!(cited_passes("Xem [1].\n\nSources:\n- [1] x"));
        assert!(cited_passes("Xem [1].\n\nSources:\n* [1] x"));
        assert!(cited_passes("Xem [1].\n\nNguồn:\n+ [1]: x"));
        assert!(!cited_passes("Xem [2].\n\nSources:\n- [1] x"));
        assert!(!cited_passes("Xem [2].\n\nSources:\n* [1] x"));
    }

    #[test]
    fn numbered_sources_entries_cite_a_checked_reply() {
        assert!(cited_passes("Xem [1].\n\nSources:\n1. x"));
        assert!(cited_passes("Xem [1].\n\nNguồn:\n1) x"));
        assert!(!cited_passes("Xem [2].\n\nSources:\n1. x"));
        assert!(!cited_passes("Xem [2].\n\nNguồn:\n1) x"));
    }

    #[test]
    fn replies_that_only_look_cited_stay_flagged() {
        assert!(!cited_passes(""));
        assert!(!cited_passes("Xem [1].\n\n[1] src/x.rs"));
        assert!(!cited_passes("Steps:\n1. step one\n2. step two"));
    }

    #[test]
    fn every_citation_refusal_ends_with_the_shared_reply_with_only_the_fix_sentence() {
        let agreement = claude_turn("use a cache?", &["You're right, a cache is the way to go."]);
        let no_marker = format!("{}\n\nSources:\n[1] rows.csv", long_reply());
        let no_sources = format!("{} See [1].", long_reply());
        let uncited = long_reply();
        let fx = tempfile::tempdir().unwrap();
        let missing = claude_turn("check missing", &["See [1].\n\nSources:\n[1] src/missing.rs:10 — `nope`"]);
        let refusals = [
            ("agreement", unverified_agreement_warning(&agreement)),
            ("uncited", uncited_checked_reply_warning(&tool_turn(&uncited))),
            ("no marker", uncited_checked_reply_warning(&tool_turn(&no_marker))),
            ("no sources", uncited_checked_reply_warning(&tool_turn(&no_sources))),
            ("failed citation", citation_source_warning(fx.path(), &missing)),
        ];
        for (name, warning) in refusals {
            let warning = warning.unwrap_or_else(|| panic!("{name} refusal did not fire"));
            assert!(warning.ends_with(REPLY_WITH_ONLY_THE_FIX), "{name}: {warning}");
            assert_eq!(warning.matches(REPLY_WITH_ONLY_THE_FIX).count(), 1, "{name}: {warning}");
            assert!(!warning.contains('\n'), "{name}: {warning}");
        }
    }

    #[test]
    fn the_uncited_message_names_what_is_missing() {
        let no_marker = format!("{}\n\nSources:\n[1] rows.csv", long_reply());
        let warning = uncited_checked_reply_warning(&tool_turn(&no_marker)).expect("warns");
        assert!(warning.contains("next to the claim"), "{warning}");
        assert!(warning.contains("agents-verify-before-agreeing"), "{warning}");

        let no_sources = format!("{} See [1].", long_reply());
        let warning = uncited_checked_reply_warning(&tool_turn(&no_sources)).expect("warns");
        assert!(warning.contains("add a Sources block"), "{warning}");
        assert!(warning.contains("agents-verify-before-agreeing"), "{warning}");

        let neither = uncited_checked_reply_warning(&tool_turn(&long_reply())).expect("warns");
        assert!(neither.contains("cites no source"), "{neither}");
        assert!(!neither.contains("next to the claim") && !neither.contains("add a Sources block"), "{neither}");
    }

    #[test]
    fn citation_source_bullet_numbered_and_same_line_entries_are_checked() {
        let fx = tempfile::tempdir().unwrap();
        for entry in ["- [1] missing/file.rs:3", "1. missing/file.rs:3"] {
            let events = claude_turn("check", &[&format!("See [1].\n\nSources:\n{entry}")]);
            let warning = citation_source_warning(fx.path(), &events).expect(entry);
            assert!(warning.contains("[1] missing/file.rs:3: file not found"), "{entry}: {warning}");
        }
        let events = claude_turn("check", &["See [1].\n\nSources: [1] `cmdnotrun --x`"]);
        let warning = citation_source_warning(fx.path(), &events).expect("warns");
        assert!(warning.contains("command not run"), "{warning}");
    }

    #[test]
    fn plus_bulleted_entry_with_a_colon_cites_a_checked_reply() {
        assert!(cited_passes("Xem [3].\n\nSources:\n+ [3]: x"));
        assert!(!cited_passes("Xem [4].\n\nSources:\n+ [3]: x"));
    }

    #[test]
    fn semicolon_separated_nguon_entries_on_the_heading_line_cite_each_marker() {
        assert!(cited_passes("Xem [1] và [2].\n\nNguồn: [1] a; [2] b"));
        assert!(cited_passes("Xem [2].\n\nNguồn: [1] a; [2] b"));
        assert!(!cited_passes("Xem [3].\n\nNguồn: [1] a; [2] b"));
    }

    #[test]
    fn an_uppercase_sources_heading_with_entries_cites_a_checked_reply() {
        assert!(cited_passes("Xem [1].\n\nSOURCES:\n[1] x"));
        assert!(cited_passes("Xem [1].\n\nSOURCES: [1] x"));
        assert!(!cited_passes("Xem [2].\n\nSOURCES:\n[1] x"));
    }

    #[test]
    fn prose_after_a_mid_reply_sources_heading_still_carries_its_marker() {
        assert!(cited_passes("Intro.\n\nSources:\n[1] x\n\nThe loader kept every row [1]."));
        assert!(!cited_passes("Intro.\n\nSources:\n[1] x\n\nThe loader kept every row [2]."));
    }

    #[test]
    fn a_reply_cited_for_one_claim_still_flags_the_weaker_shapes() {
        assert!(cited_passes("The count is 42 [1].\n\nSources:\n[1] rows.csv"));
        assert!(!cited_passes("The count is 42 [1].\n\n[1] rows.csv"));
        assert!(!cited_passes("The count is 42 [1].\n\n- [1] rows.csv\n1. rows.csv"));
        assert!(!cited_passes("The count is 42 [2].\n\nSources:\n[1] rows.csv"));
        assert!(!cited_passes("The count is 42.\n\nSources: see the log"));
        assert!(!cited_passes("The count is 42.\n\nSources say the count is 42 [1].\n[1] rows.csv"));
        let short = "The count is 42 [1].";
        assert!(uncited_checked_reply_warning(&tool_turn(short)).is_none());
    }

    #[test]
    fn citation_source_reads_the_same_new_shapes_as_the_uncited_check() {
        let fx = tempfile::tempdir().unwrap();
        for reply in [
            "See [3].\n\nSOURCES:\n+ [3]: missing/file.rs:3",
            "See [1] [2].\n\nNguồn: [1] missing/file.rs:3; [2] other",
            "Intro.\nSources:\n[1] missing/file.rs:3\n\nThe loader kept every row [1].",
        ] {
            let events = claude_turn("check", &[reply]);
            let warning = citation_source_warning(fx.path(), &events).expect(reply);
            assert!(warning.contains("missing/file.rs:3: file not found"), "{reply}: {warning}");
            let long = format!("{} {reply}", long_reply());
            assert!(uncited_checked_reply_warning(&tool_turn(&long)).is_none(), "{reply}");
        }
    }

    #[test]
    fn a_tool_call_in_an_earlier_turn_does_not_make_this_reply_checked() {
        let mut events = tool_turn("Done, 42 rows.");
        events.extend(claude_turn("explain the loader", &[&long_reply()]));
        assert_eq!(uncited_checked_reply_warning(&events), None);
    }

    #[test]
    fn codex_shaped_cited_or_toolless_replies_are_not_flagged() {
        let codex = |call: bool, text: String| {
            let mut events = vec![json!({"type":"event_msg","payload":{"type":"task_started"}})];
            if call {
                events.push(json!({"type":"response_item","payload":{"type":"function_call","name":"shell","call_id":"c1","arguments":"{}"}}));
                events.push(json!({"type":"response_item","payload":{"type":"function_call_output","call_id":"c1","output":"42"}}));
            }
            events.push(json!({"type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":text}]}}));
            events
        };
        assert!(uncited_checked_reply_warning(&codex(true, long_reply())).is_some());
        assert_eq!(uncited_checked_reply_warning(&codex(false, long_reply())), None);
        let cited = format!("{} Xem [1].\n\nNguồn:\n[1] rows.csv", long_reply());
        assert_eq!(uncited_checked_reply_warning(&codex(true, cited)), None);
    }

    #[test]
    fn codex_shaped_uncited_checked_reply_warns() {
        let events = vec![
            json!({"type":"event_msg","payload":{"type":"task_started"}}),
            json!({"type":"response_item","payload":{"type":"function_call","name":"shell","call_id":"c1","arguments":"{}"}}),
            json!({"type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":long_reply()}]}}),
        ];
        assert!(uncited_checked_reply_warning(&events).is_some());
    }

    fn stop_ctx_for(extra: Value) -> HookContext {
        let mut body = json!({"hook_event_name": "Stop", "cwd": "/tmp"});
        if let Value::Object(m) = extra {
            for (k, v) in m {
                body[k.as_str()] = v;
            }
        }
        read_hook_context(HOOK_NAME, &[], &serde_json::to_string(&body).unwrap())
    }

    #[test]
    fn errors_a_stop_block_writes_one_stop_block_row_with_its_kind() {
        let fx = fixture();
        let root = fx.path();
        write_json_file(&root.join(".bee").join("config.json"), &json!({"gate_bypass": "total"}));
        write_json_file(
            &root.join(".bee").join("state.json"),
            &json!({"phase": "planning", "mode": "standard", "approved_gates": {"execution": false}}),
        );
        let log = root.join(".bee").join("logs").join("errors.jsonl");
        let stdin = json!({"hook_event_name": "Stop", "cwd": root.to_string_lossy(), "session_id": "s-3"}).to_string();
        assert!(run_inner_as(&[], &stdin, false).is_ok());
        let raw = std::fs::read_to_string(&log).unwrap();
        let rows: Vec<Value> = raw.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
        assert_eq!(rows.len(), 1, "{raw}");
        assert_eq!(rows[0]["source"], "stop-block");
        assert_eq!(rows[0]["surface"], "Stop");
        assert_eq!(rows[0]["code"], "advisory");
        assert_eq!(rows[0]["session"], "s-3");
        assert!(run_inner_as(&[], &stdin, false).is_ok());
        let again = std::fs::read_to_string(&log).unwrap();
        assert_eq!(again.lines().count(), 1, "the loop guard steps aside, so no second block row");
    }

    #[test]
    fn the_claims_block_applies_once_and_never_on_the_continuation() {
        assert!(claims_block_applies(&stop_ctx_for(json!({})), false));
        assert!(!claims_block_applies(&stop_ctx_for(json!({})), true));
        assert!(claims_block_applies(&stop_ctx_for(json!({"stop_hook_active": false})), false));
        assert!(!claims_block_applies(&stop_ctx_for(json!({"stop_hook_active": true})), false));
    }

    fn orient_turn(reply: &str, reads: &[Value], situation: bool) -> Vec<Value> {
        let mut out = String::from("Route: bugfix\nPrinciples (class=bugfix) — name each one you apply:\n  - `bee-principle-red-before-green` — x\n");
        if situation {
            out.push_str("situation: .claude/skills/bee-planning/playbooks/bugfix/a.md — x\n");
        }
        let mut events = vec![
            json!({"type":"user","message":{"content":"fix the bug"}}),
            json!({"type":"assistant","message":{"content":[{"type":"tool_use","id":"t1","name":"Bash","input":{"command":"bee orient --class bugfix"}}]}}),
            json!({"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"t1","content":out}]}}),
        ];
        events.extend(reads.iter().cloned());
        events.push(json!({"type":"assistant","message":{"content":[{"type":"text","text":reply}]}}));
        events
    }

    fn read_of(path: &str) -> Value {
        json!({"type":"assistant","message":{"content":[{"type":"tool_use","id":"r1","name":"Read","input":{"file_path":path}}]}})
    }

    #[test]
    fn a_plain_no_principle_statement_stays_quiet() {
        assert!(routed_reply_warnings(&orient_turn("Không có principle nào đổi quyết định.", &[], false)).is_empty());
    }

    #[test]
    fn a_read_or_cat_of_a_playbook_file_stays_quiet() {
        let reads = [read_of("/p/.claude/skills/bee-planning/playbooks/bugfix/a.md")];
        assert!(routed_reply_warnings(&orient_turn("No principle applied.", &reads, true)).is_empty());
        let cat = json!({"type":"assistant","message":{"content":[{"type":"tool_use","id":"c1","name":"Bash","input":{"command":"cat .claude/skills/bee-planning/playbooks/bugfix/a.md"}}]}});
        assert!(routed_reply_warnings(&orient_turn("No principle applied.", &[cat], true)).is_empty());
    }

    #[test]
    fn a_turn_without_orient_class_warns_nothing() {
        let mut other = orient_turn("Fixed it.", &[], true);
        other[1] = json!({"type":"assistant","message":{"content":[{"type":"tool_use","id":"t1","name":"Bash","input":{"command":"bee orient"}}]}});
        assert!(routed_reply_warnings(&other).is_empty());
    }

    #[derive(Clone, Copy, Debug)]
    enum Shape {
        Claude,
        Codex,
    }

    const SHAPES: [Shape; 2] = [Shape::Claude, Shape::Codex];
    const BUG_FIX_PLAYBOOK: &str = ".claude/skills/bee-planning/playbooks/bugfix/bug-fix.md";
    const PRINCIPLE_RULE: &str = "agents-name-applied-principles";
    const PLAYBOOK_TEXT: &str = "never opened a playbooks/ file";

    fn user_message(shape: Shape, text: &str) -> Value {
        match shape {
            Shape::Claude => json!({"type":"user","message":{"content":text}}),
            Shape::Codex => json!({"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":text}]}}),
        }
    }

    fn shell_call(shape: Shape, id: &str, command: &str) -> Value {
        match shape {
            Shape::Claude => json!({"type":"assistant","message":{"content":[{"type":"tool_use","id":id,"name":"Bash","input":{"command":command}}]}}),
            Shape::Codex => {
                let arguments = json!({"command":["bash","-lc",command]}).to_string();
                json!({"type":"response_item","payload":{"type":"function_call","name":"shell","call_id":id,"arguments":arguments}})
            }
        }
    }

    fn call_output(shape: Shape, id: &str, text: &str) -> Value {
        match shape {
            Shape::Claude => json!({"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":id,"content":text}]}}),
            Shape::Codex => json!({"type":"response_item","payload":{"type":"function_call_output","call_id":id,"output":text}}),
        }
    }

    fn playbook_read(shape: Shape) -> Vec<Value> {
        let call = match shape {
            Shape::Claude => json!({"type":"assistant","message":{"content":[{"type":"tool_use","id":"r1","name":"Read","input":{"file_path":format!("/repo/{BUG_FIX_PLAYBOOK}")}}]}}),
            Shape::Codex => shell_call(shape, "r1", &format!("sed -n '1,200p' {BUG_FIX_PLAYBOOK}")),
        };
        vec![call, call_output(shape, "r1", "# Bug fix\n1. Reproduce the bug.")]
    }

    fn assistant_reply(shape: Shape, text: &str) -> Value {
        match shape {
            Shape::Claude => json!({"type":"assistant","message":{"content":[{"type":"text","text":text}]}}),
            Shape::Codex => json!({"type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":text}]}}),
        }
    }

    fn orient_output(situation: bool) -> String {
        let mut out = String::from(
            "Route: bugfix\nPrinciples (class=bugfix) — name each one you apply and the decision it changed:\n  - `bee-principle-red-before-green` — x\n",
        );
        if situation {
            out.push_str(&format!("situation: {BUG_FIX_PLAYBOOK} — triggers: a reported bug\n"));
        }
        out
    }

    fn routed_turn(shape: Shape, command: &str, situation: bool, read_playbook: bool, reply: &str) -> Vec<Value> {
        let mut events = vec![
            user_message(shape, "fix the bug"),
            shell_call(shape, "t1", command),
            call_output(shape, "t1", &orient_output(situation)),
        ];
        if read_playbook {
            events.extend(playbook_read(shape));
        }
        events.push(assistant_reply(shape, reply));
        events
    }

    struct RoutedCase {
        name: &'static str,
        events: Vec<Value>,
        principle_warning: bool,
        playbook_warning: bool,
    }

    fn routed_cases(shape: Shape) -> Vec<RoutedCase> {
        let orient = "bee orient --class bugfix";
        let slug = "Fixed it. bee-principle-red-before-green: wrote the failing test before the fix.";
        let case = |name, events, principle_warning, playbook_warning| RoutedCase { name, events, principle_warning, playbook_warning };
        let mut earlier = routed_turn(shape, orient, true, false, "Fixed it.");
        earlier.push(user_message(shape, "now rename it"));
        earlier.push(assistant_reply(shape, "Renamed."));
        vec![
            case("principles, no slug", routed_turn(shape, orient, false, false, "Fixed the off-by-one."), true, false),
            case("principles, slug", routed_turn(shape, orient, false, false, slug), false, false),
            case("principles, none changed", routed_turn(shape, orient, false, false, "Fixed it. No principle changed anything."), false, false),
            case("situation, playbook read", routed_turn(shape, orient, true, true, slug), false, false),
            case("situation, no playbook", routed_turn(shape, orient, true, false, slug), false, true),
            case("situation, no playbook, no slug", routed_turn(shape, orient, true, false, "Fixed it."), true, true),
            case("orient in an earlier turn", earlier, false, false),
            case("no orient", routed_turn(shape, "cargo test", true, false, "Fixed it."), false, false),
        ]
    }

    fn check_warnings(shape: Shape, case: &RoutedCase, out: &str) {
        let label = format!("{shape:?} / {}", case.name);
        assert_eq!(out.contains(PRINCIPLE_RULE), case.principle_warning, "{label}: {out}");
        assert_eq!(out.contains(PLAYBOOK_TEXT), case.playbook_warning, "{label}: {out}");
    }

    #[test]
    fn routed_reply_warnings_match_each_claude_and_codex_fixture() {
        for shape in SHAPES {
            for case in routed_cases(shape) {
                let warnings = routed_reply_warnings(&case.events);
                let expected = usize::from(case.principle_warning) + usize::from(case.playbook_warning);
                assert_eq!(warnings.len(), expected, "{shape:?} / {}: {warnings:?}", case.name);
                check_warnings(shape, &case, &warnings.join("\n"));
            }
        }
    }
    const AGREEMENT_RULE: &str = "agents-verify-before-agreeing";

    struct AgreementCase {
        name: &'static str,
        events: Vec<Value>,
        warns: bool,
    }

    fn agreement_cases(shape: Shape) -> Vec<AgreementCase> {
        let turn = |reply: &str| vec![user_message(shape, "use a cache?"), assistant_reply(shape, reply)];
        let case = |name, reply: &str, warns| AgreementCase { name, events: turn(reply), warns };
        vec![
            case("inline [1], Sources: [1]", "Good idea. The loader reads the file twice [1].\n\nSources:\n[1] src/loader.rs:42", false),
            case("inline [2], Nguồn heading, [2] line", "Ý này hợp lý, loader đọc file hai lần [2].\n\n## Nguồn\n[2] cargo test loader — 3 passed", false),
            case("inline [1], Sources lists only [3]", "Good idea. The loader reads the file twice [1].\n\nSources:\n[3] src/loader.rs:42", true),
            case("inline [1], no Sources heading", "Good idea. The loader reads the file twice [1].\n[1] src/loader.rs:42", true),
            case("array index v[1], no Sources block", "You're right, v[1] holds the cached loader.", true),
            case("legacy [verified]", "Good idea. [verified: src/loader.rs:42] the loader reads the file twice.", false),
            case("conditional, checking first", "Sounds right; checking the loader first.", false),
        ]
    }

    #[test]
    fn agreement_warning_matches_each_claude_and_codex_fixture() {
        for shape in SHAPES {
            for case in agreement_cases(shape) {
                let warning = unverified_agreement_warning(&case.events);
                assert_eq!(warning.is_some(), case.warns, "{shape:?} / {}: {warning:?}", case.name);
                if let Some(w) = warning {
                    assert!(w.contains(AGREEMENT_RULE) && w.contains("Sources"), "{shape:?} / {}: {w}", case.name);
                }
            }
        }
    }

    #[cfg(unix)]
    fn stdout_of(f: impl FnOnce()) -> String {
        crate::hooks::adapter::capture_hook_stdout(f)
    }

    #[cfg(unix)]
    #[test]
    fn stdout_of_ignores_writes_from_other_threads() {
        let out = stdout_of(|| {
            std::thread::spawn(|| {
                use std::io::Write;
                let mut o = std::io::stdout();
                let _ = o.write_all(b"OTHER-THREAD-MARKER\n");
                let _ = o.flush();
            })
            .join()
            .unwrap();
        });
        assert!(!out.contains("OTHER-THREAD-MARKER"), "{out}");
    }

    #[cfg(unix)]
    #[test]
    fn stdout_of_captures_emit_hook_output_from_the_test_thread() {
        let ctx = stop_ctx_for(json!({}));
        let out = stdout_of(|| emit_hook_output(&ctx, "SAME-THREAD-MARKER", "Stop"));
        assert!(out.contains("SAME-THREAD-MARKER"), "{out}");
    }

    #[cfg(unix)]
    fn run_stop_transcript(session: &str, events: &[Value], extra: Value, worker: bool) -> String {
        let _perf_guard = lock_perf_env();
        let _transcript_guard = lock_transcript_env();
        let perf = tempfile::tempdir().unwrap();
        let config = tempfile::tempdir().unwrap();
        unsafe { std::env::set_var("BEEHIVE_PERF_DIR", perf.path()) };
        unsafe { std::env::set_var("CLAUDE_CONFIG_DIR", config.path()) };
        let root_canon = crate::hooks::own_root();
        seed_fixture(&root_canon);
        let root = root_canon.as_path();
        write_json_file(&root.join(".bee").join("config.json"), &json!({}));
        write_json_file(&root.join(".bee").join("state.json"), &json!({"phase": "idle"}));
        let lines: Vec<String> = events.iter().map(Value::to_string).collect();
        let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
        write_transcript(config.path(), root, session, &lines);
        let mut body = json!({"hook_event_name": "Stop", "cwd": root.to_string_lossy(), "session_id": session});
        if let Value::Object(m) = extra {
            for (k, v) in m {
                body[k.as_str()] = v;
            }
        }
        let stdin = serde_json::to_string(&body).unwrap();
        let mut result = Err(());
        let out = stdout_of(|| result = run_inner_as(&[], &stdin, worker));
        unsafe { std::env::remove_var("BEEHIVE_PERF_DIR") };
        unsafe { std::env::remove_var("CLAUDE_CONFIG_DIR") };
        assert_eq!(result, Ok(()));
        out
    }

    #[cfg(unix)]
    #[test]
    fn an_uncited_checked_reply_is_blocked_once_with_the_rule_named() {
        let out = run_stop_transcript("u-1", &tool_turn(&long_reply()), json!({}), false);
        assert!(out.contains("\"decision\":\"block\""), "{out}");
        assert!(out.contains("agents-verify-before-agreeing"), "{out}");
        assert!(!out.contains("systemMessage"), "{out}");
    }

    #[cfg(unix)]
    #[test]
    fn the_continuation_of_an_uncited_checked_reply_gets_a_system_message_never_a_block() {
        let out = run_stop_transcript("u-2", &tool_turn(&long_reply()), json!({"stop_hook_active": true}), false);
        assert!(!out.contains("\"decision\":\"block\""), "{out}");
        assert!(out.contains("systemMessage"), "{out}");
        assert!(out.contains("agents-verify-before-agreeing"), "{out}");
    }

    #[cfg(unix)]
    #[test]
    fn a_herding_worker_is_never_blocked_on_an_uncited_checked_reply() {
        let out = run_stop_transcript("u-3", &tool_turn(&long_reply()), json!({}), true);
        assert!(!out.contains("\"decision\":\"block\""), "{out}");
        assert!(out.contains("systemMessage"), "{out}");
        assert!(out.contains("agents-verify-before-agreeing"), "{out}");
        let out = run_stop_transcript("u-4", &tool_turn(&long_reply()), json!({"stop_hook_active": true}), true);
        assert!(!out.contains("\"decision\":\"block\""), "{out}");
    }

    #[cfg(unix)]
    #[test]
    fn each_citation_refusal_through_the_stop_hook_ends_by_asking_for_only_the_fix() {
        let sentence = "Reply with only the corrected [n] markers and the Sources list; the human already has the answer, so do not repeat it.";
        let cases = [
            ("agreement", claude_turn("use a cache?", &["You're right, a cache is the way to go."]), "agrees with a proposal"),
            ("uncited", tool_turn(&long_reply()), "cites no source"),
            ("no marker", tool_turn(&format!("{}\n\nSources:\n[1] rows.csv", long_reply())), "no inline marker matches"),
            (
                "failed citation",
                claude_turn("check missing", &["See [1].\n\nSources:\n[1] src/missing.rs:10 — `nope`"]),
                "did not check out",
            ),
        ];
        for (i, (name, events, trigger)) in cases.into_iter().enumerate() {
            let out = run_stop_transcript(&format!("fix-only-{i}"), &events, json!({}), false);
            let block: Value = serde_json::from_str(out.trim()).unwrap_or_else(|e| panic!("{name}: {e}: {out}"));
            assert_eq!(block["decision"], "block", "{name}: {out}");
            let reason = block["reason"].as_str().unwrap();
            let line = reason.lines().find(|l| l.contains(trigger)).unwrap_or_else(|| panic!("{name}: {reason}"));
            assert!(line.ends_with(sentence), "{name}: {line}");
            assert_eq!(line.matches(sentence).count(), 1, "{name}: {line}");
            assert!(reason.lines().all(|l| l.ends_with(sentence)), "{name}: {reason}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_wrong_citation_in_the_markers_own_sentence_still_blocks_beside_a_correct_neighbour() {
        let root = crate::hooks::own_root();
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("src/loader.rs"), "fn init() {}\nfn load_cache() {}\n").unwrap();
        let wrong = "The loader calls `load_cache` [1]. It also calls `warm_pool` [2].\n\nSources:\n[1] src/loader.rs\n[2] src/loader.rs";
        let out = run_stop_transcript("cms-wrong", &claude_turn("check", &[wrong]), json!({}), false);
        let block: Value = serde_json::from_str(out.trim()).unwrap_or_else(|e| panic!("{e}: {out}"));
        assert_eq!(block["decision"], "block", "{out}");
        let reason = block["reason"].as_str().unwrap();
        assert!(reason.contains("[2] src/loader.rs: text not found: `warm_pool`"), "{reason}");
        assert!(!reason.contains("[1] src/loader.rs"), "{reason}");
        let right = "Landed in commit `abc1234` [1]. The loader calls `load_cache` [2].\n\nSources:\n[1] https://example.com/commit\n[2] src/loader.rs";
        let out = run_stop_transcript("cms-right", &claude_turn("check", &[right]), json!({}), false);
        assert!(!out.contains("\"decision\":\"block\""), "{out}");
    }

    #[cfg(unix)]
    fn run_stop_transcript_as_role(session: &str, role: &str, events: &[Value]) -> (String, Value) {
        let root = crate::hooks::own_root();
        write_json_file(
            &root.join(".bee").join("sessions").join(format!("{session}.json")),
            &json!({"session_id": session, "role": role}),
        );
        let out = run_stop_transcript(session, events, json!({}), false);
        let state: Value =
            serde_json::from_str(&std::fs::read_to_string(root.join(".bee").join("state.json")).unwrap()).unwrap();
        (out, state)
    }

    #[cfg(unix)]
    #[test]
    fn a_supervisor_session_prints_nothing_for_an_uncited_checked_reply() {
        let (out, _) = run_stop_transcript_as_role("sup-e2e-1", "supervisor", &tool_turn(&long_reply()));
        assert!(out.trim().is_empty(), "{out}");
    }

    #[cfg(unix)]
    #[test]
    fn a_leader_session_still_blocks_the_same_uncited_checked_reply() {
        let (out, _) = run_stop_transcript_as_role("sup-e2e-2", "leader", &tool_turn(&long_reply()));
        assert!(out.contains("\"decision\":\"block\""), "{out}");
        assert!(out.contains("agents-verify-before-agreeing"), "{out}");
    }

    #[cfg(unix)]
    #[test]
    fn a_supervisor_stop_still_sets_the_turn_end_mark() {
        let (_, state) = run_stop_transcript_as_role("sup-e2e-3", "supervisor", &tool_turn(&long_reply()));
        assert_eq!(state["waiting_on"]["kind"], "turn-end", "{state}");
        assert_eq!(state["waiting_on"]["session"], "sup-e2e-3", "{state}");
        assert_eq!(state["run_state"], "awaiting-approval", "{state}");
    }

    #[cfg(unix)]
    #[test]
    fn the_stop_hook_passes_short_toolless_and_nguon_cited_replies_without_a_finding() {
        let short = "ồ".repeat(399);
        let cited = format!("{} Xem [1].\n\nNguồn:\n[1] `.bee/config.json`", long_reply());
        let same_line = format!("{} Xem [1].\n\nSources: [1] `.bee/config.json` · [2] `.bee/config.json`", long_reply());
        let cases = [
            ("u-5", tool_turn(&short)),
            ("u-6", claude_turn("count the rows", &[&long_reply()])),
            ("u-7", tool_turn(&cited)),
            ("u-8", tool_turn(&same_line)),
        ];
        for (session, events) in cases {
            let out = run_stop_transcript(session, &events, json!({}), false);
            assert!(!out.contains("\"decision\":\"block\""), "{session}: {out}");
            assert!(!out.contains("cites no source"), "{session}: {out}");
        }
    }

    fn marker_line_citation_reply_406() -> &'static str {
        r#"Không có cách đọc lại secret trực tiếp. Cloudflare chỉ cho ghi secret, không cho xem lại, cả trên dashboard lẫn API [unverified, theo tài liệu Cloudflare]. Máy này cũng không có bản lưu: thư mục `workers/sb-proxy` chỉ có `.dev.vars.example`, không có `.dev.vars` [13].

Vẫn còn hai cách:

**Cách 1: lấy lại hoặc tạo mới từ nguồn (tôi khuyên dùng).** Phần lớn các key lấy lại được trong vài phút:

| Secret | Lấy ở đâu |
|---|---|
| `SUPABASE_KEY`, `SUPABASE_SERVICE_KEY` | Supabase → project chính → Settings → API |
| `BLOG_SUPABASE_URL/ANON_KEY/SERVICE_KEY` | Supabase → project blog → Settings → API |
| `ANPHABE_CF_ZONE_ID` | Cloudflare → zone anphabe.com → Overview (không phải bí mật) |
| `ANPHABE_CF_API_TOKEN` | Tạo token mới trong Cloudflare |
| `BI_ACCESS_CLIENT_ID/SECRET` | Tạo service token mới trong Zero Trust tài khoản gogl.be (cho app bi.gogl.be) |
| `CLARITY_API_TOKEN` | Clarity → Settings → Data export → tạo token mới |
| `CRM_API_KEY` | Trang admin crm.anphabe.com |
| `GOOGLE_SA_JSON` | Google Cloud → Service account → Keys → tạo key JSON mới |
| `ZOOM_ACCOUNT_ID/CLIENT_ID/CLIENT_SECRET` | Zoom Marketplace → app Server-to-Server OAuth (hiện sẵn cả ba) |

Tạo key mới không làm hỏng bản gogl.be, vì key cũ vẫn chạy song song. Riêng service token BI và key Google thì giữ cả cũ lẫn mới cho đến cutover.

**Cách 2: chép tự động, không ai phải nhìn thấy giá trị.** Tôi upload một *version chưa deploy* của `anphabe-sb-proxy` cũ. Version này kế thừa secret nhưng không nhận traffic thật. Nó chạy đúng một lần để ghi 15 secret sang Worker mới qua API Cloudflare, rồi tôi xoá đoạn code đó. Có hai điểm trừ:
- Anh phải tạo một API token có quyền sửa Workers trên Anphabe JSC.
- Cách này chạm vào Worker production gogl.be (thêm một version, chưa đổi traffic), trái lệnh "không động vào production trước cutover". Vì vậy phải có anh đồng ý rõ ràng.

Tôi khuyên cách 1. Cách này an toàn hơn, và nhân dịp chuyển nhà thì xoay key luôn cũng tốt. Nếu có key nào không lấy lại được (ví dụ CRM), mình dùng cách 2 chỉ cho key đó.

Anh muốn đi theo cách 1, hay cho phép tôi dùng cách 2?

Nguồn:
[13] `ls -a workers/sb-proxy` + `git ls-files`: chỉ có `.dev.vars.example`"#
    }

    fn marker_line_citation_reply_437() -> &'static str {
        r#"Trỏ thẳng Worker anphabe.gogl.be sang D1 và R2 mới thì không làm được, vì binding D1/R2 chỉ hoạt động trong cùng một tài khoản Cloudflare [unverified, docs tôi tìm được không nói thẳng điều này; nhưng dashboard chỉ cho chọn DB của chính tài khoản đó [14]]. Worker gogl.be nằm ở tài khoản cá nhân, còn DB mới ở Anphabe JSC.

Có hai đường vòng:

- **A. Worker cũ gọi D1/R2 mới qua API.** Phải viết lại mọi chỗ đọc ghi comments/ảnh để gọi qua mạng (D1 REST API, R2 S3 API). Cách này chậm hơn, cần thêm một API token mới làm secret, và phải sửa code production. Tôi không khuyên.
- **B. Cutover sớm (tôi khuyên).** Bản trên mio.anphabe.com đã chạy sẵn với D1/R2 mới. Mình chuyển hẳn sang đó, rồi cho anphabe.gogl.be redirect về mio, đúng kế hoạch ban đầu.

Đi đường nào thì vẫn phải có secret. Bản mio cần ít nhất `SUPABASE_KEY` và `SUPABASE_SERVICE_KEY` thì `/sb` mới chạy, mà toàn bộ dashboard dựa vào `/sb`. Đường A cũng cần thêm một token mới. Vì vậy bước gỡ vướng vẫn là lấy lại secret: theo cách 1 (tạo lại từ nguồn), hoặc cho phép tôi chép tự động (cách 2) như tin trước.

Nếu anh chỉ muốn từ giờ dữ liệu comments/ảnh ghi vào D1/R2 mới, thì đó chính là cutover (bước 6 trong kế hoạch). Bước này cần khoá ghi, chép lại D1+R2 lần cuối, chuyển cron và bật 301.

Anh chọn cách 1 hay cách 2 để có secret?

Nguồn:
[14] `cf docs search` → "Bind a D1 database to a Worker": "select the D1 database you wish to access from this Worker" (Workers & Pages → Bindings → Add binding)"#
    }

    #[test]
    fn marker_line_citation_in_the_real_replies_is_not_an_uncited_warning() {
        for reply in [marker_line_citation_reply_406(), marker_line_citation_reply_437()] {
            assert_eq!(uncited_checked_reply_warning(&tool_turn(reply)), None, "{reply}");
        }
    }

    fn marker_line_citation_long_reply(heading: &str, listed: u32) -> String {
        format!(
            "{}\nThe cache is cold [unverified, per the vendor docs] [3].\n\n{heading}\n[{listed}] rows.csv",
            long_reply()
        )
    }

    #[test]
    fn marker_line_citation_with_an_unmatched_sources_number_still_warns() {
        let reply = marker_line_citation_long_reply("Sources:", 4);
        let warning = uncited_checked_reply_warning(&tool_turn(&reply)).expect("warns");
        assert!(warning.contains("next to the claim"), "{warning}");
    }

    #[test]
    fn marker_line_citation_with_a_matching_nguon_line_passes() {
        let reply = marker_line_citation_long_reply("Nguồn:", 3);
        assert_eq!(uncited_checked_reply_warning(&tool_turn(&reply)), None);
    }

    #[cfg(unix)]
    #[test]
    fn marker_line_citation_in_the_real_replies_passes_the_stop_hook() {
        let cases = [
            ("u-mlc-406", marker_line_citation_reply_406()),
            ("u-mlc-437", marker_line_citation_reply_437()),
        ];
        for (session, reply) in cases {
            let out = run_stop_transcript(session, &tool_turn(reply), json!({}), false);
            assert!(!out.contains("cites no source"), "{session}: {out}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn stop_hook_carries_routed_reply_warnings_and_never_blocks() {
        let _perf_guard = lock_perf_env();
        let _transcript_guard = lock_transcript_env();
        let perf = tempfile::tempdir().unwrap();
        let config = tempfile::tempdir().unwrap();
        unsafe { std::env::set_var("BEEHIVE_PERF_DIR", perf.path()) };
        unsafe { std::env::set_var("CLAUDE_CONFIG_DIR", config.path()) };

        let fx = fixture();
        let root_canon = dunce::canonicalize(fx.path()).unwrap();
        let root = root_canon.as_path();
        write_json_file(&root.join(".bee").join("config.json"), &json!({}));
        write_json_file(&root.join(".bee").join("state.json"), &json!({"phase": "idle"}));

        let mut runs = Vec::new();
        for shape in SHAPES {
            for (i, case) in routed_cases(shape).into_iter().enumerate() {
                let session = format!("s-{shape:?}-{i}");
                let lines: Vec<String> = case.events.iter().map(Value::to_string).collect();
                let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
                write_transcript(config.path(), root, &session, &lines);
                let stdin = serde_json::to_string(&json!({
                    "hook_event_name": "Stop",
                    "cwd": root.to_string_lossy(),
                    "session_id": session,
                }))
                .unwrap();
                let mut result = Err(());
                let out = stdout_of(|| result = run_inner_as(&[], &stdin, false));
                runs.push((shape, case, result, out));
            }
        }

        unsafe { std::env::remove_var("BEEHIVE_PERF_DIR") };
        unsafe { std::env::remove_var("CLAUDE_CONFIG_DIR") };

        assert_eq!(runs.len(), 16);
        for (shape, case, result, out) in &runs {
            assert_eq!(*result, Ok(()), "{shape:?} / {}", case.name);
            assert!(!out.contains("\"decision\":\"block\""), "{shape:?} / {}: {out}", case.name);
            check_warnings(*shape, case, out);
        }
    }

    #[cfg(unix)]
    #[test]
    fn stop_hook_blocks_an_uncited_agreement_once_and_passes_the_rest() {
        let _perf_guard = lock_perf_env();
        let _transcript_guard = lock_transcript_env();
        let perf = tempfile::tempdir().unwrap();
        let config = tempfile::tempdir().unwrap();
        unsafe { std::env::set_var("BEEHIVE_PERF_DIR", perf.path()) };
        unsafe { std::env::set_var("CLAUDE_CONFIG_DIR", config.path()) };

        let fx = fixture();
        let root_canon = dunce::canonicalize(fx.path()).unwrap();
        let root = root_canon.as_path();
        write_json_file(&root.join(".bee").join("config.json"), &json!({}));
        write_json_file(&root.join(".bee").join("state.json"), &json!({"phase": "idle"}));

        let mut runs = Vec::new();
        for shape in SHAPES {
            for (i, case) in agreement_cases(shape).into_iter().enumerate() {
                let session = format!("a-{shape:?}-{i}");
                let lines: Vec<String> = case.events.iter().map(Value::to_string).collect();
                let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
                write_transcript(config.path(), root, &session, &lines);
                let stdin = serde_json::to_string(&json!({
                    "hook_event_name": "Stop",
                    "cwd": root.to_string_lossy(),
                    "session_id": session,
                }))
                .unwrap();
                let mut result = Err(());
                let out = stdout_of(|| result = run_inner_as(&[], &stdin, false));
                runs.push((shape, case, result, out));
            }
        }

        unsafe { std::env::remove_var("BEEHIVE_PERF_DIR") };
        unsafe { std::env::remove_var("CLAUDE_CONFIG_DIR") };

        assert_eq!(runs.len(), 14);
        assert!(runs.iter().any(|(_, case, ..)| case.warns));
        for (shape, case, result, out) in &runs {
            assert_eq!(*result, Ok(()), "{shape:?} / {}", case.name);
            assert_eq!(
                out.contains("\"decision\":\"block\""),
                case.warns || out.contains("cited source(s) did not check out"),
                "{shape:?} / {}: {out}",
                case.name
            );
            assert_eq!(out.contains("agrees with a proposal but cites no source"), case.warns, "{shape:?} / {}: {out}", case.name);
        }
    }

    #[test]
    fn citation_source_real_path_line_with_matching_token_is_quiet() {
        let fx = tempfile::tempdir().unwrap();
        let root = fx.path();
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("src/loader.rs"), "fn init() {}\nfn load_cache() {\n    let size = 10;\n}\n").unwrap();
        let events = claude_turn(
            "check loader",
            &["The function `load_cache` reads the file [1].\n\nSources:\n[1] src/loader.rs:2 — `load_cache`"],
        );
        assert_eq!(citation_source_warning(root, &events), None);
    }

    #[test]
    fn citation_source_missing_file_warns() {
        let fx = tempfile::tempdir().unwrap();
        let events = claude_turn(
            "check missing",
            &["See [1].\n\nSources:\n[1] src/missing.rs:10 — `nope`"],
        );
        let warning = citation_source_warning(fx.path(), &events).expect("warns");
        assert!(warning.contains("1 cited source(s) did not check out"), "{warning}");
        assert!(warning.contains("agents-verify-before-agreeing"), "{warning}");
        assert!(warning.contains("[1] src/missing.rs:10: file not found"), "{warning}");
        assert!(!warning.contains('\n'));
    }

    #[test]
    fn citation_source_line_past_end_warns() {
        let fx = tempfile::tempdir().unwrap();
        let root = fx.path();
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("src/short.rs"), "line 1\nline 2\n").unwrap();
        let events = claude_turn(
            "check line",
            &["See [1].\n\nSources:\n[1] src/short.rs:99"],
        );
        let warning = citation_source_warning(root, &events).expect("warns");
        assert!(warning.contains("[1] src/short.rs:99: line 99 past end (file has 2 lines)"), "{warning}");
    }

    #[test]
    fn citation_source_token_absent_near_line_warns() {
        let fx = tempfile::tempdir().unwrap();
        let root = fx.path();
        std::fs::create_dir_all(root.join("src")).unwrap();
        let mut content = String::new();
        for i in 1..=60 {
            if i == 55 {
                content.push_str("fn target_symbol() {}\n");
            } else {
                content.push_str(&format!("fn filler_{i}() {{}}\n"));
            }
        }
        std::fs::write(root.join("src/long.rs"), content).unwrap();
        let events = claude_turn(
            "check token",
            &["Found `target_symbol` [1].\n\nSources:\n[1] src/long.rs:5"],
        );
        let warning = citation_source_warning(root, &events).expect("warns");
        assert!(warning.contains("[1] src/long.rs:5: text not found near line 5: `target_symbol`"), "{warning}");
    }

    fn sentence_scope_fixture() -> tempfile::TempDir {
        let fx = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(fx.path().join("src")).unwrap();
        std::fs::write(fx.path().join("src/loader.rs"), "fn init() {}\nfn load_cache() {}\n").unwrap();
        fx
    }

    fn sentence_scope_warning(fx: &tempfile::TempDir, reply: &str) -> Option<String> {
        let events = claude_turn("check", &[reply]);
        citation_source_warning(fx.path(), &events)
    }

    #[test]
    fn a_neighbouring_sentence_span_is_not_a_token_for_the_marker() {
        let fx = sentence_scope_fixture();
        let reply = "Landed in commit `abc1234` [1]. Eleven of twelve runs went red [2].\n\nSources:\n[1] https://example.com/commit\n[2] src/loader.rs";
        assert_eq!(sentence_scope_warning(&fx, reply), None);
    }

    #[test]
    fn a_marker_sentence_span_still_needs_to_sit_in_the_cited_file() {
        let fx = sentence_scope_fixture();
        let absent = "Eleven runs went red in `abc1234` [2]. Other [1].\n\nSources:\n[1] https://example.com/x\n[2] src/loader.rs";
        let warning = sentence_scope_warning(&fx, absent).expect("warns");
        assert!(warning.contains("[2] src/loader.rs: text not found"), "{warning}");
        let present = "Eleven runs went red in `load_cache` [2]. Other [1].\n\nSources:\n[1] https://example.com/x\n[2] src/loader.rs";
        assert_eq!(sentence_scope_warning(&fx, present), None);
    }

    #[test]
    fn a_marker_after_the_final_stop_belongs_to_the_sentence_before_it() {
        let fx = sentence_scope_fixture();
        let reply = "The run went red in `abc1234`. [1] Next sentence.\n\nSources:\n[1] src/loader.rs";
        let warning = sentence_scope_warning(&fx, reply).expect("warns");
        assert!(warning.contains("text not found"), "{warning}");
    }

    #[test]
    fn a_semicolon_ends_the_sentence_for_the_marker() {
        let fx = sentence_scope_fixture();
        let reply = "Commit `abc1234` landed; eleven runs went red [1].\n\nSources:\n[1] src/loader.rs";
        assert_eq!(sentence_scope_warning(&fx, reply), None);
    }

    #[test]
    fn a_question_or_exclamation_mark_ends_the_sentence_for_the_marker() {
        let fx = sentence_scope_fixture();
        for stop in ["?", "!"] {
            let reply = format!("Did `abc1234` land{stop} Eleven runs went red [1].\n\nSources:\n[1] src/loader.rs");
            assert_eq!(sentence_scope_warning(&fx, &reply), None, "{stop}");
        }
    }

    #[test]
    fn a_period_inside_a_backtick_span_does_not_end_the_sentence() {
        let fx = sentence_scope_fixture();
        let reply = "The run read `abc. 1234` [1].\n\nSources:\n[1] src/loader.rs";
        let warning = sentence_scope_warning(&fx, reply).expect("warns");
        assert!(warning.contains("text not found: `abc. 1234`"), "{warning}");
    }

    #[test]
    fn a_sources_entry_span_still_counts_as_a_token() {
        let fx = sentence_scope_fixture();
        let absent = "Eleven runs went red [1].\n\nSources:\n[1] src/loader.rs — `abc1234`";
        let warning = sentence_scope_warning(&fx, absent).expect("warns");
        assert!(warning.contains("text not found: `abc1234`"), "{warning}");
        let present = "Eleven runs went red [1].\n\nSources:\n[1] src/loader.rs — `load_cache`";
        assert_eq!(sentence_scope_warning(&fx, present), None);
    }

    #[test]
    fn the_not_found_text_quotes_its_token_in_backticks() {
        let fx = sentence_scope_fixture();
        let reply = "Found `abc1234` [1].\n\nSources:\n[1] src/loader.rs";
        let warning = sentence_scope_warning(&fx, reply).expect("warns");
        assert!(warning.contains("[1] src/loader.rs: text not found: `abc1234`"), "{warning}");
    }

    #[test]
    fn citation_source_url_is_quiet() {
        let fx = tempfile::tempdir().unwrap();
        let events = claude_turn(
            "check url",
            &["Docs say so [1].\n\nSources:\n[1] https://example.com/docs/missing.rs:99 — `absent_token`"],
        );
        assert_eq!(citation_source_warning(fx.path(), &events), None);
    }

    #[test]
    fn citation_source_command_run_in_transcript_is_quiet() {
        let fx = tempfile::tempdir().unwrap();
        let events = vec![
            user_message(Shape::Claude, "run tests"),
            shell_call(Shape::Claude, "t1", "cargo test --release -- session_close"),
            call_output(Shape::Claude, "t1", "test result: ok. 5 passed"),
            assistant_reply(
                Shape::Claude,
                "Tests pass [1].\n\nSources:\n[1] cargo test session_close — 5 passed",
            ),
        ];
        assert_eq!(citation_source_warning(fx.path(), &events), None);
    }

    #[test]
    fn citation_source_backticked_json_fragment_is_not_a_command() {
        let fx = tempfile::tempdir().unwrap();
        let events = vec![
            user_message(Shape::Claude, "check status"),
            shell_call(Shape::Claude, "t1", "git status"),
            call_output(Shape::Claude, "t1", "clean"),
            assistant_reply(
                Shape::Claude,
                "Idle [1].\n\nSources:\n[1] `{\"phase\":\"idle\"}` from bee status --json",
            ),
        ];
        assert_eq!(citation_source_warning(fx.path(), &events), None);
    }

    #[test]
    fn citation_source_json_array_and_bare_key_fragments_are_not_commands() {
        let fx = tempfile::tempdir().unwrap();
        for shape in SHAPES {
            let events = vec![
                user_message(shape, "check status"),
                shell_call(shape, "t1", "git status"),
                call_output(shape, "t1", "clean"),
                assistant_reply(
                    shape,
                    "Idle [1], two cells [2].\n\nSources:\n[1] `\"phase\": \"idle\"` from bee status --json\n[2] `[\"mgc-1\",\"mgc-2\"]` from the cells list",
                ),
            ];
            assert_eq!(citation_source_warning(fx.path(), &events), None);
        }
    }

    #[test]
    fn citation_source_json_fragment_before_an_em_dash_is_not_a_command() {
        let fx = tempfile::tempdir().unwrap();
        let events = vec![
            user_message(Shape::Claude, "check status"),
            shell_call(Shape::Claude, "t1", "git status"),
            call_output(Shape::Claude, "t1", "clean"),
            assistant_reply(
                Shape::Claude,
                "Idle [1].\n\nSources:\n[1] `{\"phase\":\"idle\"}` — bee status --json output",
            ),
        ];
        assert_eq!(citation_source_warning(fx.path(), &events), None);
    }

    #[test]
    fn citation_source_json_fragment_then_command_span_checks_the_command() {
        let fx = tempfile::tempdir().unwrap();
        let events = vec![
            user_message(Shape::Claude, "check status"),
            shell_call(Shape::Claude, "t1", "git status"),
            call_output(Shape::Claude, "t1", "clean"),
            assistant_reply(
                Shape::Claude,
                "Counted [1].\n\nSources:\n[1] `{\"a\":1}` from `cargo test`",
            ),
        ];
        let warning = citation_source_warning(fx.path(), &events).expect("warns");
        assert!(warning.contains("cargo test"));
    }

    #[test]
    fn a_trailing_unverified_line_does_not_exempt_the_long_body_above_it() {
        let reply = format!("{}\n[unverified]", long_reply());
        assert!(uncited_checked_reply_warning(&tool_turn(&reply)).is_some());
    }

    #[test]
    fn a_crlf_reply_scopes_the_unverified_marker_to_its_own_line() {
        let reply = format!("{}\r\nThe cache is cold [unverified].\r\n{}", long_reply(), long_reply());
        assert!(uncited_checked_reply_warning(&tool_turn(&reply)).is_some());
    }

    #[test]
    fn marked_claim_lines_with_blank_lines_and_a_short_heading_pass() {
        let body = "The table holds 42 rows [unverified].\r\n   \r\n\r\n".repeat(14);
        let reply = format!("Findings:\n{body}");
        assert!(reply.chars().count() >= 400);
        assert_eq!(uncited_checked_reply_warning(&tool_turn(&reply)), None);
    }

    #[test]
    fn citation_source_json_fragments_under_a_nguon_heading_are_not_commands() {
        let fx = tempfile::tempdir().unwrap();
        for shape in SHAPES {
            let events = vec![
                user_message(shape, "check status"),
                shell_call(shape, "t1", "git status"),
                call_output(shape, "t1", "clean"),
                assistant_reply(
                    shape,
                    "Idle [1], empty [2], none [3].\n\nNguồn:\n[1] `{ \"phase\": \"idle\" }` from bee status --json\n[2] `{}` — bee status --json\n[3] ` [] ` from the cells list",
                ),
            ];
            let warning = citation_source_warning(fx.path(), &events);
            assert!(!warning.as_deref().unwrap_or("").contains("command not run"), "{shape:?}: {warning:?}");
            assert_eq!(warning, None, "{shape:?}");
        }
    }

    #[test]
    fn citation_source_json_fragment_alone_in_a_turn_with_no_shell_call_is_not_a_command() {
        let fx = tempfile::tempdir().unwrap();
        for shape in SHAPES {
            let events = vec![
                user_message(shape, "check status"),
                assistant_reply(shape, "Idle [1].\n\nSources:\n[1] `{\"phase\":\"idle\",\"cells\":[]}`"),
            ];
            assert_eq!(citation_source_warning(fx.path(), &events), None, "{shape:?}");
        }
    }

    #[test]
    fn citation_source_json_fragment_then_a_run_command_span_passes() {
        let fx = tempfile::tempdir().unwrap();
        for shape in SHAPES {
            let events = vec![
                user_message(shape, "check status"),
                shell_call(shape, "t1", "git status"),
                call_output(shape, "t1", "clean"),
                assistant_reply(shape, "Clean [1].\n\nSources:\n[1] `{\"a\":1}` from `git status`"),
            ];
            assert_eq!(citation_source_warning(fx.path(), &events), None, "{shape:?}");
        }
    }

    #[test]
    fn citation_source_command_never_run_warns() {
        let fx = tempfile::tempdir().unwrap();
        let events = vec![
            user_message(Shape::Claude, "run tests"),
            shell_call(Shape::Claude, "t1", "git status"),
            call_output(Shape::Claude, "t1", "clean"),
            assistant_reply(
                Shape::Claude,
                "Tests pass [1].\n\nSources:\n[1] `cargo test --release` — 5 passed",
            ),
        ];
        let warning = citation_source_warning(fx.path(), &events).expect("warns");
        assert!(warning.contains("[1] cargo test --release: command not run"), "{warning}");
    }

    #[test]
    fn citation_source_backticked_command_starting_with_path_run_is_quiet() {
        let fx = tempfile::tempdir().unwrap();
        let events = vec![
            user_message(Shape::Claude, "list cells"),
            shell_call(Shape::Claude, "t1", ".bee/bin/bee cells list"),
            call_output(Shape::Claude, "t1", "3 open"),
            assistant_reply(
                Shape::Claude,
                "There are 3 open cells [1].\n\nSources:\n[1] `.bee/bin/bee cells list` — 3 open",
            ),
        ];
        assert_eq!(citation_source_warning(fx.path(), &events), None);
    }

    #[test]
    fn citation_source_backticked_command_starting_with_path_never_run_warns() {
        let fx = tempfile::tempdir().unwrap();
        let events = vec![
            user_message(Shape::Claude, "list cells"),
            shell_call(Shape::Claude, "t1", "git status"),
            call_output(Shape::Claude, "t1", "clean"),
            assistant_reply(
                Shape::Claude,
                "There are 3 open cells [1].\n\nSources:\n[1] `.bee/bin/bee cells list` — 3 open",
            ),
        ];
        let warning = citation_source_warning(fx.path(), &events).expect("warns");
        assert!(warning.contains("[1] .bee/bin/bee cells list: command not run"), "{warning}");
    }

    #[test]
    fn citation_source_path_only_in_later_word_is_command_source() {
        let fx = tempfile::tempdir().unwrap();
        let events = vec![
            user_message(Shape::Claude, "run tests"),
            shell_call(Shape::Claude, "t1", "cargo test --manifest-path packages/x/Cargo.toml"),
            call_output(Shape::Claude, "t1", "ok"),
            assistant_reply(
                Shape::Claude,
                "Tests pass [1].\n\nSources:\n[1] cargo test --manifest-path packages/x/Cargo.toml — ok, ran",
            ),
        ];
        assert_eq!(citation_source_warning(fx.path(), &events), None);

        let never_run_events = vec![
            user_message(Shape::Claude, "run tests"),
            shell_call(Shape::Claude, "t1", "git status"),
            call_output(Shape::Claude, "t1", "clean"),
            assistant_reply(
                Shape::Claude,
                "Tests pass [1].\n\nSources:\n[1] cargo test --manifest-path packages/x/Cargo.toml — ok, ran",
            ),
        ];
        let warning = citation_source_warning(fx.path(), &never_run_events).expect("warns");
        assert!(
            warning.contains("[1] cargo test --manifest-path packages/x/Cargo.toml: command not run"),
            "{warning}"
        );
    }

    fn cited_fixture(token_line: usize, total: usize) -> tempfile::TempDir {
        let fx = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(fx.path().join("src")).unwrap();
        let content: String = (1..=total)
            .map(|i| if i == token_line { "fn target_symbol() {}\n".to_string() } else { format!("fn filler_{i}() {{}}\n") })
            .collect();
        std::fs::write(fx.path().join("src/long.rs"), content).unwrap();
        fx
    }

    fn cited_turn(shape: Shape, ran: &[&str], reply: &str) -> Vec<Value> {
        let mut events = vec![user_message(shape, "check it")];
        for (i, cmd) in ran.iter().enumerate() {
            let id = format!("c{i}");
            events.push(shell_call(shape, &id, cmd));
            events.push(call_output(shape, &id, "ok"));
        }
        events.push(assistant_reply(shape, reply));
        events
    }

    #[test]
    fn citation_source_range_with_token_inside_is_quiet() {
        let fx = cited_fixture(50, 80);
        for shape in SHAPES {
            let events = cited_turn(shape, &[], "Found it [1].\n\nSources:\n[1] src/long.rs:5-50 — `target_symbol`");
            assert_eq!(citation_source_warning(fx.path(), &events), None, "{shape:?}");
        }
    }

    #[test]
    fn citation_source_token_only_in_reply_line_checks_near_the_cited_line() {
        let fx = cited_fixture(50, 80);
        for shape in SHAPES {
            let near = cited_turn(shape, &[], "The loader calls `target_symbol` [1].\n\nSources:\n[1] src/long.rs:45");
            assert_eq!(citation_source_warning(fx.path(), &near), None, "{shape:?}");
            let far = cited_turn(shape, &[], "The loader calls `target_symbol` [1].\n\nSources:\n[1] src/long.rs:5");
            let warning = citation_source_warning(fx.path(), &far).expect("warns");
            assert!(warning.contains("[1] src/long.rs:5: text not found near line 5: `target_symbol`"), "{shape:?}: {warning}");
        }
    }

    #[test]
    fn citation_source_path_without_line_finds_token_anywhere() {
        let fx = cited_fixture(75, 80);
        for shape in SHAPES {
            let events = cited_turn(shape, &[], "Found it [1].\n\nSources:\n[1] src/long.rs — `target_symbol`");
            assert_eq!(citation_source_warning(fx.path(), &events), None, "{shape:?}");
        }
    }

    fn proxy_fixture() -> tempfile::TempDir {
        let fx = tempfile::tempdir().unwrap();
        let dir = fx.path().join("workers/sb-proxy/src");
        std::fs::create_dir_all(&dir).unwrap();
        let content: String = (1..=60).map(|i| format!("fn filler_{i}() {{}}\n")).collect();
        std::fs::write(dir.join("index.ts"), content).unwrap();
        fx
    }

    #[test]
    fn citation_source_path_trailing_colon_after_backtick_range_is_quiet() {
        let fx = proxy_fixture();
        for shape in SHAPES {
            let events = cited_turn(
                shape,
                &[],
                "Found it [16].\n\nSources:\n[16] `workers/sb-proxy/src/index.ts:36-47`: the proxy handler",
            );
            assert_eq!(citation_source_warning(fx.path(), &events), None, "{shape:?}");
        }
    }

    #[test]
    fn citation_source_path_trailing_colon_after_backtick_single_line_is_quiet() {
        let fx = proxy_fixture();
        for shape in SHAPES {
            let events =
                cited_turn(shape, &[], "Found it [1].\n\nSources:\n[1] `workers/sb-proxy/src/index.ts:12`: the entry");
            assert_eq!(citation_source_warning(fx.path(), &events), None, "{shape:?}");
        }
    }

    #[test]
    fn citation_source_path_trailing_colon_still_warns_for_a_missing_file() {
        let fx = proxy_fixture();
        for shape in SHAPES {
            let events =
                cited_turn(shape, &[], "Found it [1].\n\nSources:\n[1] `workers/sb-proxy/src/gone.ts:12`: the entry");
            let warning = citation_source_warning(fx.path(), &events).expect("warns");
            assert!(warning.contains("workers/sb-proxy/src/gone.ts:12: file not found"), "{shape:?}: {warning}");
        }
    }

    #[test]
    fn citation_source_path_trailing_colon_verbatim_report_line_is_quiet() {
        let fx = proxy_fixture();
        for shape in SHAPES {
            let events =
                cited_turn(shape, &[], "Found it [16].\n\nSources:\n[16] `workers/sb-proxy/src/index.ts:36-47`: ...");
            assert_eq!(citation_source_warning(fx.path(), &events), None, "{shape:?}");
        }
    }

    #[test]
    fn citation_source_path_trailing_colon_bare_single_line_is_quiet() {
        let fx = proxy_fixture();
        for shape in SHAPES {
            let events = cited_turn(shape, &[], "Found it [1].\n\nSources:\n[1] `workers/sb-proxy/src/index.ts:12`:");
            assert_eq!(citation_source_warning(fx.path(), &events), None, "{shape:?}");
        }
    }

    #[test]
    fn citation_source_path_trailing_colon_missing_range_names_the_clean_path() {
        let fx = proxy_fixture();
        for shape in SHAPES {
            let events = cited_turn(
                shape,
                &[],
                "Found it [16].\n\nSources:\n[16] `workers/sb-proxy/src/gone.ts:36-47`: the proxy handler",
            );
            let warning = citation_source_warning(fx.path(), &events).expect("warns");
            assert!(
                warning.contains("[16] workers/sb-proxy/src/gone.ts:36-47: file not found"),
                "{shape:?}: {warning}"
            );
            assert!(!warning.contains('`'), "{shape:?}: {warning}");
        }
    }

    #[test]
    fn citation_source_path_trailing_colon_on_a_spaced_span_stays_a_command() {
        let fx = proxy_fixture();
        for shape in SHAPES {
            let line = "Ran it [1].\n\nSources:\n[1] `cargo test route_rejects_unknown_lane`: the lane test";
            let unrun = cited_turn(shape, &[], line);
            let warning = citation_source_warning(fx.path(), &unrun).expect("warns");
            assert!(
                warning.contains("[1] cargo test route_rejects_unknown_lane: command not run"),
                "{shape:?}: {warning}"
            );
            let ran = cited_turn(shape, &["cargo test route_rejects_unknown_lane"], line);
            assert_eq!(citation_source_warning(fx.path(), &ran), None, "{shape:?}");
        }
    }

    #[test]
    fn citation_source_doctrine_command_form_matches_a_longer_run() {
        let fx = tempfile::tempdir().unwrap();
        let reply = "The lane check holds [2].\n\nSources:\n[2] cargo test route_rejects_unknown_lane — 1 passed";
        for shape in SHAPES {
            let ran = cited_turn(shape, &["PATH=x cargo test --release -- route_rejects_unknown_lane"], reply);
            assert_eq!(citation_source_warning(fx.path(), &ran), None, "{shape:?}");
            let not_ran = cited_turn(shape, &["git status"], reply);
            let warning = citation_source_warning(fx.path(), &not_ran).expect("warns");
            assert!(warning.contains("[2] cargo test route_rejects_unknown_lane: command not run"), "{shape:?}: {warning}");
        }
    }

    #[test]
    fn citation_source_codex_function_call_cmd_string_counts_as_run() {
        let fx = tempfile::tempdir().unwrap();
        let arguments = json!({"cmd":"cargo test --release -- session_close"}).to_string();
        let events = vec![
            user_message(Shape::Codex, "run tests"),
            json!({"type":"response_item","payload":{"type":"function_call","name":"exec_command","call_id":"x1","arguments":arguments}}),
            call_output(Shape::Codex, "x1", "ok"),
            assistant_reply(Shape::Codex, "Tests pass [1].\n\nSources:\n[1] `cargo test session_close` — 5 passed"),
        ];
        assert_eq!(citation_source_warning(fx.path(), &events), None);
    }

    #[test]
    fn citation_source_four_failures_lists_three() {
        let fx = tempfile::tempdir().unwrap();
        let reply = "See [1] [2] [3] [4].\n\nSources:\n[1] src/a.rs:1\n[2] src/b.rs:2\n[3] src/c.rs:3\n[4] src/d.rs:4";
        for shape in SHAPES {
            let warning = citation_source_warning(fx.path(), &cited_turn(shape, &[], reply)).expect("warns");
            assert!(warning.contains("bee: 4 cited source(s) did not check out"), "{shape:?}: {warning}");
            assert!(warning.contains("[1] src/a.rs:1: file not found"), "{shape:?}: {warning}");
            assert!(warning.contains("[3] src/c.rs:3: file not found"), "{shape:?}: {warning}");
            assert!(!warning.contains("src/d.rs"), "{shape:?}: {warning}");
        }
    }

    #[test]
    fn citation_source_plain_prose_source_is_quiet() {
        let fx = tempfile::tempdir().unwrap();
        for shape in SHAPES {
            let events = cited_turn(shape, &["git status"], "The team chose this [1].\n\nSources:\n[1] the design review notes from last week");
            assert_eq!(citation_source_warning(fx.path(), &events), None, "{shape:?}");
        }
    }

    #[test]
    fn citation_source_reply_without_sources_block_is_quiet() {
        let fx = tempfile::tempdir().unwrap();
        for shape in SHAPES {
            let events = cited_turn(shape, &[], "Steps to read:\n[1] src/missing.rs:9 holds `absent_token`\n[2] `cargo test never_ran` — 1 passed");
            assert_eq!(citation_source_warning(fx.path(), &events), None, "{shape:?}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn memory_note_stop_blocks_once_on_a_fresh_note_without_a_home_line() {
        let home = crate::hooks::ScratchHome::new();
        home.note("bad.md", "---\ntype: user\n---\nLikes tea.\n");
        let first = run_stop_transcript("mn-1", &tool_turn("short"), json!({}), false);
        assert!(first.contains("\"decision\":\"block\""), "{first}");
        assert!(first.contains("bad.md"), "{first}");
        assert!(first.contains("FIX:"), "{first}");
        let second = run_stop_transcript("mn-1", &tool_turn("short"), json!({"stop_hook_active": true}), false);
        assert!(!second.contains("\"decision\":\"block\""), "{second}");
    }

    #[cfg(unix)]
    #[test]
    fn memory_note_stop_stays_quiet_when_every_note_has_a_home_line() {
        let home = crate::hooks::ScratchHome::new();
        home.note("good.md", "Home: beehive LEADER.md\n");
        home.note("MEMORY.md", "- [x](x.md)\n");
        let out = run_stop_transcript("mn-2", &tool_turn("short"), json!({}), false);
        assert!(!out.contains("bee memory guard"), "{out}");
    }

    #[cfg(unix)]
    #[test]
    fn memory_note_stop_blocks_on_a_note_in_a_scoped_project_whose_body_never_named_memory() {
        let home = crate::hooks::ScratchHome::new();
        crate::hooks::scope_also(&["-home-u-other"]);
        let other = home.path().join(".claude").join("projects").join("-home-u-other").join("memory");
        std::fs::create_dir_all(&other).unwrap();
        std::fs::write(other.join("elsewhere.md"), "---\ntype: reference\n---\nSee x.\n").unwrap();
        let out = run_stop_transcript("mn-3", &tool_turn("short"), json!({}), false);
        assert!(out.contains("\"decision\":\"block\""), "{out}");
        assert!(out.contains("elsewhere.md"), "{out}");
    }

    #[cfg(unix)]
    #[test]
    fn memory_note_stop_spares_another_projects_note_and_names_the_sessions_own() {
        let home = crate::hooks::ScratchHome::new();
        let foreign = home.projects().join("-mnt-data-Projects-goglbe-jarvis").join("memory");
        std::fs::create_dir_all(&foreign).unwrap();
        std::fs::write(foreign.join("theirs.md"), "no pointer\n").unwrap();
        let quiet = run_stop_transcript("msp-stop-1", &tool_turn("short"), json!({}), false);
        assert!(!quiet.contains("theirs.md") && !quiet.contains("bee memory guard"), "{quiet}");
        home.note("mine.md", "no pointer\n");
        let out = run_stop_transcript("msp-stop-2", &tool_turn("short"), json!({}), false);
        assert!(out.contains("\"decision\":\"block\"") && out.contains("mine.md"), "{out}");
        assert!(!out.contains("theirs.md"), "{out}");
    }

    #[cfg(unix)]
    #[test]
    fn memory_note_msp_1t_stop_drops_another_projects_note_from_a_carried_named_list() {
        let home = crate::hooks::ScratchHome::new();
        let foreign_dir = home.projects().join("-mnt-data-Projects-goglbe-jarvis").join("memory");
        std::fs::create_dir_all(&foreign_dir).unwrap();
        let foreign = foreign_dir.join("theirs-listed.md");
        std::fs::write(&foreign, "no pointer\n").unwrap();
        let own = home.note("mine-listed.md", "no pointer\n");
        let root = crate::hooks::own_root();
        write_json_file(
            &root.join(".bee").join("sessions").join("msp1t-stop-named.json"),
            &json!({
                "id": "msp1t-stop-named",
                "started_at": "2999-01-01T00:00:00.000Z",
                "state": "working",
                "memory_notes_named": [foreign.to_string_lossy(), own.to_string_lossy()]
            }),
        );
        let out = run_stop_transcript("msp1t-stop-named", &tool_turn("short"), json!({}), false);
        assert!(out.contains("\"decision\":\"block\"") && out.contains("mine-listed.md"), "{out}");
        assert!(!out.contains("theirs-listed.md"), "{out}");
    }

    #[cfg(unix)]
    #[test]
    fn memory_note_stop_ignores_an_unhomed_index() {
        let home = crate::hooks::ScratchHome::new();
        home.note("MEMORY.md", "no pointer\n");
        let out = run_stop_transcript("mn-4", &tool_turn("short"), json!({}), false);
        assert!(!out.contains("bee memory guard"), "{out}");
    }

    #[cfg(unix)]
    #[test]
    fn memory_note_stop_continuation_does_not_block_twice_but_still_reports_the_note() {
        let home = crate::hooks::ScratchHome::new();
        home.note("bad.md", "no pointer\n");
        let first = run_stop_transcript("mn-5", &tool_turn("short"), json!({}), false);
        assert!(first.contains("\"decision\":\"block\"") && first.contains("bad.md"), "{first}");
        let again = run_stop_transcript("mn-5", &tool_turn("short"), json!({"stop_hook_active": true}), false);
        assert!(!again.contains("\"decision\":\"block\""), "{again}");
        assert!(again.contains("bad.md"), "{again}");
    }

    #[cfg(unix)]
    #[test]
    fn memory_note_stop_blocks_on_a_nested_note_and_quiets_once_it_gains_a_home_line() {
        let home = crate::hooks::ScratchHome::new();
        let sub = home.projects().join(crate::hooks::own_key()).join("memory").join("topic");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(sub.join("deep.md"), "---\ntype: feedback\n---\nAlways y.\n").unwrap();
        let out = run_stop_transcript("mnt9-1", &tool_turn("short"), json!({}), false);
        assert!(out.contains("\"decision\":\"block\"") && out.contains("deep.md"), "{out}");
        std::fs::write(sub.join("deep.md"), "  Home: beehive LEADER.md\n").unwrap();
        let out = run_stop_transcript("mnt9-2", &tool_turn("short"), json!({}), false);
        assert!(!out.contains("bee memory guard"), "{out}");
    }

    #[cfg(unix)]
    #[test]
    fn memory_note_stop_never_blocks_again_on_any_later_continuation() {
        let home = crate::hooks::ScratchHome::new();
        home.note("bad.md", "no pointer\n");
        let first = run_stop_transcript("mnt9-3", &tool_turn("short"), json!({}), false);
        assert_eq!(first.matches("\"decision\":\"block\"").count(), 1, "{first}");
        for _ in 0..3 {
            let again = run_stop_transcript("mnt9-3", &tool_turn("short"), json!({"stop_hook_active": true}), false);
            assert!(!again.contains("\"decision\":\"block\""), "{again}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn memory_note_stop_with_home_unset_stays_quiet() {
        let home = crate::hooks::ScratchHome::new();
        home.note("bad.md", "no pointer\n");
        unsafe { std::env::remove_var("HOME") };
        let out = run_stop_transcript("mnt9-4", &tool_turn("short"), json!({}), false);
        assert!(!out.contains("bee memory guard"), "{out}");
    }

    #[cfg(unix)]
    #[test]
    fn memory_note_t10_stop_blocks_once_through_a_symlinked_dot_claude_on_a_non_utf8_note() {
        let home = crate::hooks::ScratchHome::new();
        crate::hooks::scope_also(&["-home-u-other"]);
        let real = home.path().join("dotfiles-claude");
        let notes = real.join("projects").join("-home-u-other").join("memory");
        std::fs::create_dir_all(&notes).unwrap();
        std::os::unix::fs::symlink(&real, home.path().join(".claude")).unwrap();
        std::fs::write(notes.join("bytes.md"), b"\xff\xfe rule: always y\n").unwrap();
        let first = run_stop_transcript("t10-s1", &tool_turn("short"), json!({}), false);
        assert_eq!(first.matches("\"decision\":\"block\"").count(), 1, "{first}");
        assert!(first.contains("bytes.md"), "{first}");
        let again = run_stop_transcript("t10-s1", &tool_turn("short"), json!({"stop_hook_active": true}), false);
        assert!(!again.contains("\"decision\":\"block\""), "{again}");
    }

#[cfg(unix)]
fn memory_note_t11_post_then_stop(session: &str, between: impl FnOnce(), stop_extras: &[Value]) -> (String, Vec<String>) {
    let _perf_guard = lock_perf_env();
    let _transcript_guard = lock_transcript_env();
    let perf = tempfile::tempdir().unwrap();
    let config = tempfile::tempdir().unwrap();
    unsafe { std::env::set_var("BEEHIVE_PERF_DIR", perf.path()) };
    unsafe { std::env::set_var("CLAUDE_CONFIG_DIR", config.path()) };
    let root_canon = crate::hooks::own_root();
    seed_fixture(&root_canon);
    let root = root_canon.as_path();
    write_json_file(&root.join(".bee").join("config.json"), &json!({}));
    write_json_file(&root.join(".bee").join("state.json"), &json!({"phase": "idle"}));
    let lines: Vec<String> = tool_turn("short").iter().map(Value::to_string).collect();
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    write_transcript(config.path(), root, session, &lines);
    let post = json!({"hook_event_name": "PostToolUse", "cwd": root.to_string_lossy(), "session_id": session,
        "tool_name": "Bash", "tool_input": {"command": "true"}});
    let post_out = stdout_of(|| {
        crate::hooks::activity::run(&[], &post.to_string());
    });
    between();
    let mut outs = vec![post_out];
    for extra in stop_extras {
        let mut body = json!({"hook_event_name": "Stop", "cwd": root.to_string_lossy(), "session_id": session});
        if let Value::Object(m) = extra {
            for (k, v) in m {
                body[k.as_str()] = v.clone();
            }
        }
        let stdin = serde_json::to_string(&body).unwrap();
        let mut result = Err(());
        outs.push(stdout_of(|| result = run_inner_as(&[], &stdin, false)));
        assert_eq!(result, Ok(()));
    }
    unsafe { std::env::remove_var("BEEHIVE_PERF_DIR") };
    unsafe { std::env::remove_var("CLAUDE_CONFIG_DIR") };
    let first = outs.remove(0);
    (first, outs)
}

#[cfg(unix)]
#[test]
fn memory_note_t11_a_session_that_opens_with_post_tool_use_still_blocks_its_stop_once() {
    let home = crate::hooks::ScratchHome::new();
    let bad = home.note("first-event.md", "---\ntype: feedback\n---\nAlways y.\n");
    std::thread::sleep(std::time::Duration::from_millis(30));
    let (post, stops) = memory_note_t11_post_then_stop(
        "t11-ps1",
        || {},
        &[json!({}), json!({"stop_hook_active": true}), json!({"stop_hook_active": true})],
    );
    let name = bad.to_string_lossy().into_owned();
    assert!(post.contains("\"decision\":\"block\"") && post.contains(&name), "{post}");
    assert_eq!(stops[0].matches("\"decision\":\"block\"").count(), 1, "{}", stops[0]);
    assert!(stops[0].contains(&name), "{}", stops[0]);
    for again in &stops[1..] {
        assert!(!again.contains("\"decision\":\"block\""), "{again}");
    }
}

#[cfg(unix)]
#[test]
fn memory_note_t11_a_note_homed_after_the_post_tool_use_named_it_lets_stop_pass() {
    let home = crate::hooks::ScratchHome::new();
    let note = home.note("fixed-later.md", "no pointer\n");
    let (post, stops) = memory_note_t11_post_then_stop(
        "t11-ps2",
        || std::fs::write(&note, "Home: beehive LEADER.md\n").unwrap(),
        &[json!({})],
    );
    assert!(post.contains("fixed-later.md"), "{post}");
    assert!(!stops[0].contains("bee memory guard") && !stops[0].contains("fixed-later.md"), "{}", stops[0]);
}

#[cfg(unix)]
fn memory_note_t12_stop_with_snapshot(session: &str, before: impl FnOnce(), between: impl FnOnce()) -> Vec<String> {
    memory_note_t13_stop_with_keyed_snapshot(session, before, between, |snapshot| crate::hooks::activity::snapshot_value(&snapshot))
}

#[cfg(unix)]
fn memory_note_t13_stop_with_keyed_snapshot(
    session: &str,
    before: impl FnOnce(),
    between: impl FnOnce(),
    keyed: impl FnOnce(crate::hooks::write_guard::NoteSnapshot) -> Value,
) -> Vec<String> {
    let _perf_guard = lock_perf_env();
    let _transcript_guard = lock_transcript_env();
    let perf = tempfile::tempdir().unwrap();
    let config = tempfile::tempdir().unwrap();
    unsafe { std::env::set_var("BEEHIVE_PERF_DIR", perf.path()) };
    unsafe { std::env::set_var("CLAUDE_CONFIG_DIR", config.path()) };
    let root_canon = crate::hooks::own_root();
    seed_fixture(&root_canon);
    let root = root_canon.as_path();
    write_json_file(&root.join(".bee").join("config.json"), &json!({}));
    write_json_file(&root.join(".bee").join("state.json"), &json!({"phase": "idle"}));
    let lines: Vec<String> = tool_turn("short").iter().map(Value::to_string).collect();
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    write_transcript(config.path(), root, session, &lines);
    before();
    let home = crate::hooks::activity::harness_home().unwrap();
    let snapshot = crate::hooks::write_guard::memory_note_snapshot(&home, &crate::hooks::every_project_key(&home));
    let started = (chrono::Utc::now() - chrono::Duration::seconds(3600)).format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string();
    write_json_file(
        &root.join(".bee").join("sessions").join(format!("{session}.json")),
        &json!({"id": session, "started_at": started, "state": "working",
            "memory_notes_snapshot": keyed(snapshot)}),
    );
    between();
    let mut outs = Vec::new();
    for extra in [json!({}), json!({"stop_hook_active": true})] {
        let mut body = json!({"hook_event_name": "Stop", "cwd": root.to_string_lossy(), "session_id": session});
        if let Value::Object(m) = extra {
            for (k, v) in m {
                body[k.as_str()] = v;
            }
        }
        let stdin = serde_json::to_string(&body).unwrap();
        let mut result = Err(());
        outs.push(stdout_of(|| result = run_inner_as(&[], &stdin, false)));
        assert_eq!(result, Ok(()));
    }
    unsafe { std::env::remove_var("BEEHIVE_PERF_DIR") };
    unsafe { std::env::remove_var("CLAUDE_CONFIG_DIR") };
    outs
}

#[cfg(unix)]
#[test]
fn memory_note_msp_1t_stop_with_a_pre_change_snapshot_spares_another_projects_rewritten_note() {
    let home = crate::hooks::ScratchHome::new();
    let foreign = home.projects().join("-mnt-data-Projects-goglbe-jarvis").join("memory");
    let theirs = foreign.join("theirs.md");
    let outs = memory_note_t12_stop_with_snapshot(
        "msp1t-stop-oldsnap",
        || {
            std::fs::create_dir_all(&foreign).unwrap();
            std::fs::write(&theirs, "no pointer\n").unwrap();
        },
        || {
            std::fs::write(&theirs, "rewritten by their session, still no pointer\n").unwrap();
            home.note("mine.md", "no pointer\n");
        },
    );
    assert!(outs[0].contains("\"decision\":\"block\"") && outs[0].contains("mine.md"), "{}", outs[0]);
    assert!(!outs[0].contains("theirs.md"), "{}", outs[0]);
}

#[cfg(unix)]
#[test]
fn memory_note_t12_stop_with_a_start_snapshot_ignores_old_unhomed_notes_beside_fresh_writes() {
    let home = crate::hooks::ScratchHome::new();
    let topic = home.projects().join(crate::hooks::own_key()).join("memory").join("topic");
    std::fs::create_dir_all(&topic).unwrap();
    let outs = memory_note_t12_stop_with_snapshot(
        "t12-stop-quiet",
        || {
            std::fs::write(topic.join("old.md"), "no pointer\n").unwrap();
            home.note("top-old.md", "no pointer\n");
        },
        || {
            std::fs::write(topic.join("fresh.md"), "Home: beehive LEADER.md\n").unwrap();
            home.note("sib.md", "Home: beehive LEADER.md\n");
        },
    );
    for out in &outs {
        assert!(!out.contains("bee memory guard") && !out.contains("old.md"), "{out}");
    }
}

#[cfg(unix)]
#[test]
fn memory_note_t12_stop_with_a_start_snapshot_blocks_once_on_a_memory_dir_moved_in() {
    let home = crate::hooks::ScratchHome::new();
    crate::hooks::scope_also(&["p2"]);
    let stash = home.path().join("stash");
    let p2 = home.projects().join("p2");
    let outs = memory_note_t12_stop_with_snapshot(
        "t12-stop-moved",
        || {
            std::fs::create_dir_all(&stash).unwrap();
            std::fs::write(stash.join("moved.md"), "---\ntype: feedback\n---\nAlways y.\n").unwrap();
            std::fs::create_dir_all(&p2).unwrap();
            home.note("kept.md", "no pointer\n");
        },
        || std::fs::rename(&stash, p2.join("memory")).unwrap(),
    );
    assert_eq!(outs[0].matches("\"decision\":\"block\"").count(), 1, "{}", outs[0]);
    assert!(outs[0].contains("moved.md") && !outs[0].contains("kept.md"), "{}", outs[0]);
    assert!(!outs[1].contains("\"decision\":\"block\""), "{}", outs[1]);
}

#[cfg(unix)]
#[test]
fn memory_note_t13_stop_on_a_round5_lossy_record_blocks_once_naming_only_the_unhomed_note() {
    use std::os::unix::ffi::OsStrExt;
    let home = crate::hooks::ScratchHome::new();
    let memory = home.projects().join(crate::hooks::own_key()).join("memory");
    let bad = memory.join(std::ffi::OsStr::from_bytes(b"\xff.md"));
    let good = memory.join(std::ffi::OsStr::from_bytes(b"\xfe.md"));
    let outs = memory_note_t13_stop_with_keyed_snapshot(
        "t13-stop-lossy",
        || {
            std::fs::create_dir_all(&memory).unwrap();
            std::fs::write(&bad, "no pointer\n").unwrap();
            std::fs::write(&good, "Home: beehive LEADER.md\n").unwrap();
            home.note("plain.md", "no pointer\n");
        },
        || {},
        |snapshot| {
            let mut lossy = serde_json::Map::new();
            for (k, v) in snapshot {
                let key = match k.strip_prefix("hex:") {
                    Some(hex) => {
                        let bytes: Vec<u8> =
                            (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
                        String::from_utf8_lossy(&bytes).into_owned()
                    }
                    None => k,
                };
                lossy.insert(key, Value::String(v));
            }
            assert_eq!(lossy.len(), 2, "{lossy:?}");
            Value::Object(lossy)
        },
    );
    assert_eq!(outs[0].matches("\"decision\":\"block\"").count(), 1, "{}", outs[0]);
    assert_eq!(outs[0].matches("/memory/").count(), 1, "{}", outs[0]);
    assert!(outs[0].contains(&bad.to_string_lossy().into_owned()) && !outs[0].contains("plain.md"), "{}", outs[0]);
    assert!(!outs[1].contains("\"decision\":\"block\""), "{}", outs[1]);
}

#[cfg(test)]
mod supervisor_stop_tests {
    use super::supervisor_stop;
    use crate::hooks::session_role::SessionRole;

    #[test]
    fn stop_in_a_supervisor_session_is_silent() {
        assert!(supervisor_stop("Stop", Some(SessionRole::Supervisor)));
    }

    #[test]
    fn stop_in_a_leader_or_worker_session_is_untouched() {
        assert!(!supervisor_stop("Stop", Some(SessionRole::Leader)));
        assert!(!supervisor_stop("Stop", Some(SessionRole::Worker)));
    }

    #[test]
    fn stop_with_no_recorded_role_is_untouched() {
        assert!(!supervisor_stop("Stop", None));
    }

    #[test]
    fn other_events_in_a_supervisor_session_are_untouched() {
        assert!(!supervisor_stop("SessionEnd", Some(SessionRole::Supervisor)));
        assert!(!supervisor_stop("SubagentStop", Some(SessionRole::Supervisor)));
        assert!(!supervisor_stop("PreCompact", Some(SessionRole::Supervisor)));
    }
}
