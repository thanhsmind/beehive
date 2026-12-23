use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .and_then(Path::parent)
        .and_then(Path::parent)
        .unwrap_or_else(|| panic!("CARGO_MANIFEST_DIR too shallow: {}", env!("CARGO_MANIFEST_DIR")))
        .to_path_buf()
}

fn bee_bin() -> PathBuf {
    assert_cmd::cargo::cargo_bin("bee")
}

fn pi_plugin_source() -> &'static str {
    static SOURCE: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    SOURCE.get_or_init(|| {
        let dir = repo_root().join(".pi/extensions/bee-guard");
        let index_file = dir.join("index.ts");
        let index_content = std::fs::read_to_string(&index_file)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", index_file.display()));

        let mut other_files = Vec::new();
        let entries = std::fs::read_dir(&dir)
            .unwrap_or_else(|e| panic!("failed to read_dir {}: {e}", dir.display()));
        for entry in entries {
            let entry = entry.unwrap_or_else(|e| panic!("dir entry error in {}: {e}", dir.display()));
            let path = entry.path();
            if path.is_file()
                && path.extension().and_then(|s| s.to_str()) == Some("ts")
                && entry.file_name() != "index.ts"
            {
                other_files.push((entry.file_name(), path));
            }
        }
        other_files.sort_by(|a, b| a.0.cmp(&b.0));

        let mut sources = Vec::with_capacity(1 + other_files.len());
        sources.push(index_content);
        for (_name, path) in other_files {
            let content = std::fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
            sources.push(content);
        }
        sources.join("\n")
    }).as_str()
}

const HOOK_CONTRACTS_SOURCE: &str = include_str!("hook_contracts.rs");
const DENY_SHAPE: &str = "deny (exit code 2)";
const REPAIR_SHAPE: &str = "exit-0 updatedInput repair";
const ASK_SHAPE: &str = "exit-0 permissionDecision ask";
const WRITE_GUARD_MAIN_SOURCE: &str = include_str!("../src/hooks/write_guard/main.rs");
const MODEL_GUARD_SOURCE: &str = include_str!("../src/hooks/model_guard.rs");
const WRITE_GUARD_TESTS_SOURCE: &str = include_str!("../src/hooks/write_guard/tests.rs");
const WORKER_GUARD_SOURCE: &str = include_str!("../src/hooks/worker_guard.rs");
const SUPPLY_CHAIN_SOURCE: &str = include_str!("../src/hooks/supply_chain/mod.rs");
const SUPPLY_CHAIN_TESTS_SOURCE: &str = include_str!("../src/hooks/supply_chain/tests.rs");

const CLAUDE_AND_PI_ONLY: &[(&str, &str)] = &[(
    "worker-guard",
    "claude-read-only D2 (store 63bd6725): Paseo workers run on Claude and Pi only, so Codex carries no worker-guard",
)];

fn claude_and_pi_only(hook: &str) -> Option<&'static str> {
    CLAUDE_AND_PI_ONLY.iter().find(|(h, _)| *h == hook).map(|(_, why)| *why)
}

const CLAUDE_AND_CODEX_ONLY: &[(&str, &str)] = &[(
    "supply-chain",
    "talos-guards D15 (store 32fbf9f8): the supply-chain hook ships on the Claude and Codex belts only, so Pi carries no supply-chain hook until its own belt work lands",
)];

fn claude_and_codex_only(hook: &str) -> Option<&'static str> {
    CLAUDE_AND_CODEX_ONLY.iter().find(|(h, _)| *h == hook).map(|(_, why)| *why)
}

fn emittable_shapes(hook: &str) -> Vec<&'static str> {
    let source = match hook {
        "write-guard" => WRITE_GUARD_MAIN_SOURCE,
        "model-guard" => MODEL_GUARD_SOURCE,
        "worker-guard" => WORKER_GUARD_SOURCE,
        "supply-chain" => SUPPLY_CHAIN_SOURCE,
        other => panic!(
            "no known emit-path source for BLOCKING rule \"{other}\" — add one to \
             `emittable_shapes` before trusting verdict-shape derivation for it"
        ),
    };
    let mut shapes = Vec::new();
    if source.contains("emit.code = 2") || source.contains("Ok((2,") || source.contains("ExitCode::from(2)")
        || source.contains("Output { code: 2,")
    {
        shapes.push(DENY_SHAPE);
    }
    if source.contains("\"updatedInput\".into()") {
        shapes.push(REPAIR_SHAPE);
    }
    if source.contains("Value::String(\"ask\".into())") {
        shapes.push(ASK_SHAPE);
    }
    assert!(
        !shapes.is_empty(),
        "BLOCKING rule \"{hook}\": emittable_shapes derivation found ZERO verdict shapes in its \
         own emit-path source — the markers likely drifted from the source"
    );
    shapes
}

#[derive(Debug, Clone)]
struct CatalogRow {
    hook: String,
    blocking: bool,
    claude_pretooluse_matchers: Vec<String>,
    codex_pretooluse_matchers: Vec<String>,
}

impl CatalogRow {
    fn new(hook: &str) -> Self {
        CatalogRow {
            hook: hook.to_string(),
            blocking: false,
            claude_pretooluse_matchers: Vec::new(),
            codex_pretooluse_matchers: Vec::new(),
        }
    }
}

fn extract_hook_name(command: &str) -> Option<String> {
    let idx = command.find(" hook ")?;
    let rest = &command[idx + " hook ".len()..];
    let end = rest.find(|c: char| c == ';' || c.is_whitespace())?;
    Some(rest[..end].to_string())
}

fn events_map(v: &Value) -> BTreeMap<String, Vec<(Option<String>, String)>> {
    let hooks_obj = v["hooks"].as_object().expect("projection JSON has no top-level \"hooks\" object");
    let mut map = BTreeMap::new();
    for (event, groups) in hooks_obj {
        let mut rows = Vec::new();
        for g in groups.as_array().unwrap_or_else(|| panic!("{event}: groups must be an array")) {
            let matcher = g.get("matcher").and_then(|m| m.as_str()).map(str::to_string);
            for h in g["hooks"].as_array().unwrap_or_else(|| panic!("{event}: group hooks must be an array")) {
                let command = h["command"].as_str().unwrap_or_else(|| panic!("{event}: hook command must be a string"));
                let name = extract_hook_name(command)
                    .unwrap_or_else(|| panic!("{event}: could not extract a hook name from command: {command}"));
                rows.push((matcher.clone(), name));
            }
        }
        map.insert(event.clone(), rows);
    }
    map
}

fn read_projection(rel: &str) -> Value {
    let path = repo_root().join(rel);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: not valid JSON: {e}", path.display()))
}

fn derive_catalog() -> BTreeMap<String, CatalogRow> {
    let claude = events_map(&read_projection("packages/bee/hooks/claude-hooks.json"));
    let codex = events_map(&read_projection("packages/bee/hooks/hooks.json"));
    let mut rows: BTreeMap<String, CatalogRow> = BTreeMap::new();

    for (event, list) in &claude {
        for (matcher, name) in list {
            let row = rows.entry(name.clone()).or_insert_with(|| CatalogRow::new(name));
            if event == "PreToolUse" {
                if let Some(m) = matcher {
                    row.blocking = true;
                    row.claude_pretooluse_matchers = m.split('|').map(str::to_string).collect();
                }
            }
        }
    }
    for (event, list) in &codex {
        for (matcher, name) in list {
            let row = rows.entry(name.clone()).or_insert_with(|| CatalogRow::new(name));
            if event == "PreToolUse" {
                if let Some(m) = matcher {
                    row.blocking = true;
                    row.codex_pretooluse_matchers = m.split('|').map(str::to_string).collect();
                }
            }
        }
    }
    rows
}

fn pi_direct_blocking_hooks() -> BTreeSet<String> {
    let mut set = BTreeSet::new();
    for seg in pi_plugin_source().split("runBlockingHook(").skip(1) {
        let rest = seg.trim_start();
        let Some(rest) = rest.strip_prefix("directory") else { continue };
        let Some(rest) = rest.trim_start().strip_prefix(',') else { continue };
        let Some(rest) = rest.trim_start().strip_prefix('"') else { continue };
        if let Some(end) = rest.find('"') {
            set.insert(rest[..end].to_string());
        }
    }
    set
}

fn pi_tool_hook_pairs() -> Vec<(String, String)> {
    let fn_start = pi_plugin_source()
        .find("function mapToolCall")
        .expect(".pi/extensions/bee-guard.ts: mapToolCall not found — has the routing function been renamed?");
    let unbounded = &pi_plugin_source()[fn_start..];
    let body = &unbounded[..unbounded
        .find("\n}\n")
        .expect(".pi/extensions/bee-guard.ts: could not find the end of mapToolCall")];
    let switch_start = body
        .find("switch (tool)")
        .expect(".pi/extensions/bee-guard.ts: mapToolCall no longer switches on `tool` — routing derivation needs an update");
    let switch_body = &body[switch_start..];

    let mut pairs = Vec::new();
    let mut pending: Vec<String> = Vec::new();
    for seg in switch_body.split("case \"").skip(1) {
        let tool_end = seg
            .find('"')
            .expect(".pi/extensions/bee-guard.ts: unterminated `case \"...\"` tool literal");
        pending.push(seg[..tool_end].to_string());
        if let Some(h) = seg.find("hook: \"") {
            let rest = &seg[h + "hook: \"".len()..];
            let hend = rest
                .find('"')
                .expect(".pi/extensions/bee-guard.ts: unterminated `hook: \"...\"` literal");
            let hook = rest[..hend].to_string();
            for tool in pending.drain(..) {
                pairs.push((tool, hook.clone()));
            }
        }
    }
    assert!(
        pending.is_empty(),
        ".pi/extensions/bee-guard.ts: case label(s) {pending:?} fall through to no `hook:` literal \
         — a routed tool with no destination is exactly the silent allow that belt exists to close"
    );
    assert!(
        pairs.len() >= 8,
        ".pi/extensions/bee-guard.ts: mapToolCall derivation found only {} routed tool cases — \
         expected at least Pi 0.84.3's eight built-ins; either the switch changed shape or this \
         parser broke",
        pairs.len()
    );
    pairs
}

fn pi_belt_shape_marker(shape: &str) -> &'static str {
    if shape == DENY_SHAPE {
        "err?.status === 2"
    } else if shape == REPAIR_SHAPE {
        "hso.updatedInput"
    } else if shape == ASK_SHAPE {
        "hso.permissionDecision === \"ask\""
    } else {
        panic!(
            "pi_belt_shape_marker: no marker wired for shape \"{shape}\" — add one before \
             trusting this cross-check"
        );
    }
}

fn pi_belt_names_the_exclusion(rule: &str) -> bool {
    pi_plugin_source().lines().any(|line| line.contains(rule) && line.contains("NAMED EXCLUSION"))
}

fn pi_advisory_hooks() -> BTreeSet<String> {
    const MARKER: &str = "runAdvisoryHook(directory, \"";
    let mut set = BTreeSet::new();
    let mut idx = 0usize;
    while let Some(pos) = pi_plugin_source()[idx..].find(MARKER) {
        let start = idx + pos + MARKER.len();
        let rest = &pi_plugin_source()[start..];
        let end = rest
            .find('"')
            .expect(".pi/extensions/bee-guard.ts: unterminated runAdvisoryHook name literal");
        set.insert(rest[..end].to_string());
        idx = start + end;
    }
    assert!(
        !set.is_empty(),
        ".pi/extensions/bee-guard.ts: found zero runAdvisoryHook call sites — advisory derivation broke"
    );
    set
}

struct HelperFixture {
    _dir: tempfile::TempDir,
    root: PathBuf,
}

fn helper_fixture() -> HelperFixture {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dunce::canonicalize(dir.path()).expect("canonicalize tempdir");
    std::fs::create_dir_all(root.join(".bee").join("logs")).unwrap();
    std::fs::create_dir_all(root.join(".bee").join("cells")).unwrap();
    std::fs::write(root.join(".bee").join("onboarding.json"), "{}\n").unwrap();
    std::fs::write(
        root.join(".bee").join("state.json"),
        serde_json::to_string_pretty(&json!({
            "phase": "swarming",
            "mode": "standard",
            "feature": "demo",
            "approved_gates": { "context": true, "shape": true, "execution": true, "review": false }
        }))
        .unwrap()
            + "\n",
    )
    .unwrap();
    HelperFixture { _dir: dir, root }
}

fn helper_env(hook: &str) -> &'static [(&'static str, &'static str)] {
    match hook {
        "worker-guard" => &[
            ("BEE_HERDING_WORKER", "1"),
            ("PASEO_AGENT_ID", "agent-parity"),
            ("BEE_HERDING_READ_ONLY", "1"),
            ("BEE_HERDING_JOB_ID", "job-parity"),
        ],
        _ => &[],
    }
}

fn run_helper_hook(hook: &str, stdin: &[u8], cwd: &Path) -> Output {
    let empty_global_cfg = cwd.join(".bee").join("empty-global-config");
    std::fs::create_dir_all(&empty_global_cfg).expect("create empty global config dir");
    let mut child = Command::new(bee_bin())
        .args(["hook", hook])
        .current_dir(cwd)
        .env("BEE_HOOK_NO_DELEGATE", "1")
        .env("BEEHIVE_CONFIG_DIR", &empty_global_cfg)
        .env_remove("BEE_HERDING_WORKER")
        .env_remove("PASEO_AGENT_ID")
        .env_remove("BEE_HERDING_READ_ONLY")
        .env_remove("BEE_HERDING_JOB_ID")
        .env_remove("BEE_SUPERVISOR_ALLOWED")
        .envs(helper_env(hook).iter().copied())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("failed to launch `bee hook {hook}`: {e}"));
    child.stdin.take().unwrap().write_all(stdin).ok();
    child.wait_with_output().unwrap_or_else(|e| panic!("`bee hook {hook}` never exited: {e}"))
}

fn helper_deny_payload(hook: &str, claude_tool_name: &str, root: &Path) -> Value {
    match hook {
        "write-guard" => json!({
            "tool_name": claude_tool_name,
            "tool_input": { "file_path": ".bee/state.json" },
            "cwd": root.to_string_lossy(),
        }),
        "model-guard" => json!({
            "tool_name": claude_tool_name,
            "tool_input": { "prompt": "implement the widget", "description": "some description" },
            "cwd": root.to_string_lossy(),
        }),
        "worker-guard" => json!({
            "tool_name": claude_tool_name,
            "tool_input": { "file_path": "src/a.rs" },
            "cwd": root.to_string_lossy(),
        }),
        "supply-chain" => {
            seed_supply_chain_malware_verdict(root);
            json!({
                "hook_event_name": "PreToolUse",
                "tool_name": claude_tool_name,
                "tool_input": { "command": format!("npm install {SUPPLY_CHAIN_MALWARE_SPEC}") },
                "cwd": root.to_string_lossy(),
            })
        }
        other => panic!("no known deny-payload shape for BLOCKING rule \"{other}\" — add one before trusting this parity check"),
    }
}

const SUPPLY_CHAIN_MALWARE_SPEC: &str = "bee-parity-malware-fixture@1.0.0";

fn seed_supply_chain_malware_verdict(root: &Path) {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock after epoch")
        .as_secs();
    let cache_dir = root.join(".bee").join("cache");
    std::fs::create_dir_all(&cache_dir).expect("create supply-chain cache dir");
    std::fs::write(
        cache_dir.join("supply-chain-osv.json"),
        json!({ format!("npm:{SUPPLY_CHAIN_MALWARE_SPEC}"): { "at": now, "ids": ["MAL-0000-0001"] } }).to_string(),
    )
    .expect("seed supply-chain cache");
}

fn supply_chain_claude_deny_fixture_exists(tool_names: &[String]) -> bool {
    let Some(start) = SUPPLY_CHAIN_TESTS_SOURCE.find("fn pre_bash(") else {
        return false;
    };
    let rest = &SUPPLY_CHAIN_TESTS_SOURCE[start..];
    let helper = &rest[..rest.find("\n}\n").unwrap_or(rest.len())];
    let names_a_tool = tool_names.iter().any(|t| helper.contains(&format!("\"tool_name\": \"{t}\"")));
    let is_pre_tool_use = helper.contains("\"hook_event_name\": \"PreToolUse\"");
    let a_test_denies = SUPPLY_CHAIN_TESTS_SOURCE
        .split("#[test]")
        .skip(1)
        .any(|block| block.contains("pre_bash(") && block.contains(".code, 2"));
    names_a_tool && is_pre_tool_use && a_test_denies
}

fn claude_belt_deny_fixture_exists(tool_names: &[String]) -> bool {
    let idxs: Vec<usize> = HOOK_CONTRACTS_SOURCE.match_indices("#[test]").map(|(i, _)| i).collect();
    for (n, &start) in idxs.iter().enumerate() {
        let end = idxs.get(n + 1).copied().unwrap_or(HOOK_CONTRACTS_SOURCE.len());
        let block = &HOOK_CONTRACTS_SOURCE[start..end];
        let names_a_tool =
            tool_names.iter().any(|t| block.contains(&format!("\"tool_name\": \"{t}\"")));
        let asserts_deny = block.contains("code(&out), 2") || block.contains("code(out), 2");
        if names_a_tool && asserts_deny {
            return true;
        }
    }
    false
}

fn claude_belt_test_block_has(source: &str, tool_names: &[String], markers: &[&str]) -> bool {
    let idxs: Vec<usize> = source.match_indices("#[test]").map(|(i, _)| i).collect();
    for (n, &start) in idxs.iter().enumerate() {
        let end = idxs.get(n + 1).copied().unwrap_or(source.len());
        let block = &source[start..end];
        let names_a_tool = tool_names.iter().any(|t| {
            block.contains(&format!("\"tool_name\": \"{t}\"")) || block.contains(&format!("\"tool_name\":\"{t}\""))
        });
        let has_markers = markers.iter().all(|m| block.contains(m));
        if names_a_tool && has_markers {
            return true;
        }
    }
    false
}

fn claude_belt_shape_fixture_exists(hook: &str, shape: &str, tool_names: &[String]) -> bool {
    if shape == DENY_SHAPE {
        if hook == "worker-guard" {
            return claude_belt_test_block_has(WORKER_GUARD_SOURCE, tool_names, &["ExitCode::from(2)"]);
        }
        if hook == "supply-chain" {
            return supply_chain_claude_deny_fixture_exists(tool_names);
        }
        return claude_belt_deny_fixture_exists(tool_names);
    }
    let source = match hook {
        "write-guard" => WRITE_GUARD_TESTS_SOURCE,
        "model-guard" => MODEL_GUARD_SOURCE,
        other => panic!("no known CLAUDE-belt fixture source for BLOCKING rule \"{other}\""),
    };
    if shape == REPAIR_SHAPE {
        claude_belt_test_block_has(source, tool_names, &["updatedInput"])
    } else if shape == ASK_SHAPE {
        claude_belt_test_block_has(source, tool_names, &["permissionDecision", "\"ask\""])
    } else {
        panic!("claude_belt_shape_fixture_exists: no fixture-search wired for shape \"{shape}\"");
    }
}

fn helper_shape_payload(hook: &str, shape: &str, claude_tool: &str, root: &Path) -> Value {
    if shape == DENY_SHAPE {
        return helper_deny_payload(hook, claude_tool, root);
    }
    match (hook, shape) {
        (h, s) if h == "write-guard" && (s == REPAIR_SHAPE || s == ASK_SHAPE) => json!({
            "tool_name": "AskUserQuestion",
            "tool_input": { "questions": [{
                "question": "q",
                "header": "Worktree switch",
                "options": [{"label": "A", "description": "x"}, {"label": "B", "description": "y"}],
            }]},
            "cwd": root.to_string_lossy(),
        }),
        (h, s) if h == "model-guard" && s == REPAIR_SHAPE => json!({
            "tool_name": claude_tool,
            "tool_input": { "prompt": "[bee-tier: generation] go", "model": "opus" },
            "cwd": root.to_string_lossy(),
        }),
        (h, s) => panic!(
            "no known payload shape for BLOCKING rule \"{h}\" / verdict shape \"{s}\" — add one to \
             `helper_shape_payload` before trusting this parity check"
        ),
    }
}

fn helper_shape_gap(hook: &str, shape: &str, claude_tool: &str, root: &Path) -> Option<String> {
    let payload = helper_shape_payload(hook, shape, claude_tool, root);
    let out = run_helper_hook(hook, payload.to_string().as_bytes(), root);
    let code = out.status.code().unwrap_or(-1);
    if code == 42 {
        return Some(format!(
            "{hook} / {shape} / helper belt: `bee hook {hook}` still delegates to Node under \
             BEE_HOOK_NO_DELEGATE — the native decision path was never reached"
        ));
    }
    if shape == DENY_SHAPE {
        return if code != 2 {
            Some(format!(
                "{hook} / {shape} / helper belt: expected exit 2 (deny) for the known-denying \
                 payload, got exit {code} stderr={}",
                String::from_utf8_lossy(&out.stderr)
            ))
        } else {
            None
        };
    }
    if code != 0 {
        return Some(format!(
            "{hook} / {shape} / helper belt: expected exit 0 (a verdict-carrying allow) for the \
             known-triggering payload, got exit {code} stderr={}",
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    let parsed: Value = match serde_json::from_str(stdout.trim()) {
        Ok(v) => v,
        Err(e) => {
            return Some(format!(
                "{hook} / {shape} / helper belt: exit-0 stdout was not valid JSON ({e}): {stdout}"
            ))
        }
    };
    let hso = &parsed["hookSpecificOutput"];
    let has_shape = if shape == REPAIR_SHAPE {
        !hso["updatedInput"].is_null()
    } else if shape == ASK_SHAPE {
        hso["permissionDecision"].as_str() == Some("ask")
    } else {
        panic!("helper_shape_gap: no verdict-shape marker check wired for \"{shape}\"");
    };
    if has_shape {
        None
    } else {
        Some(format!(
            "{hook} / {shape} / helper belt: exit-0 verdict did not carry the expected shape: {parsed}"
        ))
    }
}

#[test]
fn every_blocking_rule_and_verdict_shape_reaches_the_helper_claude_codex_and_pi() {
    let catalog = derive_catalog();
    let blocking: Vec<&CatalogRow> = catalog.values().filter(|r| r.blocking).collect();
    assert!(
        blocking.len() >= 2,
        "derived catalog found only {} BLOCKING rule(s) — expected at least write-guard and \
         model-guard; the derivation likely broke: {:?}",
        blocking.len(),
        catalog.keys().collect::<Vec<_>>()
    );

    let pi_pairs = pi_tool_hook_pairs();
    let pi_direct = pi_direct_blocking_hooks();
    let pi_hooks: BTreeSet<&str> =
        pi_pairs.iter().map(|(_, h)| h.as_str()).chain(pi_direct.iter().map(String::as_str)).collect();

    for (hook, why) in CLAUDE_AND_PI_ONLY {
        assert!(
            catalog.get(*hook).is_some_and(|r| r.blocking && !r.claude_pretooluse_matchers.is_empty()),
            "\"{hook}\" is exempt from the Codex belt ({why}) but is no longer a BLOCKING \
             Claude rule in the derived catalog, so the exemption is vacuous; remove it"
        );
    }

    for (hook, why) in CLAUDE_AND_CODEX_ONLY {
        assert!(
            catalog.get(*hook).is_some_and(|r| {
                r.blocking && !r.claude_pretooluse_matchers.is_empty() && !r.codex_pretooluse_matchers.is_empty()
            }),
            "\"{hook}\" is exempt from the Pi belt ({why}) but is no longer a BLOCKING \
             rule wired on both the Claude and Codex belts in the derived catalog, so the exemption is \
             vacuous; remove it"
        );
    }

    let mut gaps: Vec<String> = Vec::new();

    for row in &blocking {
        let hook = row.hook.as_str();
        let claude_tool = row
            .claude_pretooluse_matchers
            .first()
            .unwrap_or_else(|| panic!("BLOCKING rule \"{hook}\" has no claude PreToolUse matcher to derive a tool name from"));

        for shape in emittable_shapes(hook) {
            {
                let fx = helper_fixture();
                if let Some(gap) = helper_shape_gap(hook, shape, claude_tool, &fx.root) {
                    gaps.push(gap);
                }
            }

            if row.claude_pretooluse_matchers.is_empty() {
                gaps.push(format!("{hook} / {shape} / claude belt: not wired under PreToolUse in claude-hooks.json"));
            } else if !claude_belt_shape_fixture_exists(hook, shape, &row.claude_pretooluse_matchers) {
                gaps.push(format!(
                    "{hook} / {shape} / claude belt: no fixture proves a Claude-shaped tool_name \
                     literal (one of {:?}) reaches this shape",
                    row.claude_pretooluse_matchers
                ));
            }

            if let Some(why) = claude_and_pi_only(hook) {
                if !row.codex_pretooluse_matchers.is_empty() {
                    gaps.push(format!(
                        "{hook} / {shape} / codex belt: wired under PreToolUse in \
                         packages/bee/hooks/hooks.json, but {why}"
                    ));
                }
            } else if row.codex_pretooluse_matchers.is_empty() {
                gaps.push(format!(
                    "{hook} / {shape} / codex belt: not wired under PreToolUse in \
                     packages/bee/hooks/hooks.json"
                ));
            }

            if let Some(why) = claude_and_codex_only(hook) {
                if pi_hooks.contains(hook) {
                    gaps.push(format!(
                        "{hook} / {shape} / pi belt: .pi/extensions/bee-guard.ts routes a tool to this hook, but {why}"
                    ));
                }
            } else if !pi_hooks.contains(hook) {
                if !pi_belt_names_the_exclusion(hook) {
                    gaps.push(format!(
                        "{hook} / {shape} / pi belt: .pi/extensions/bee-guard.ts's mapToolCall routes \
                         no tool to this hook AND does not name it as a NAMED EXCLUSION on its own \
                         line (derived pairs: {pi_pairs:?})"
                    ));
                }
            } else if !pi_plugin_source().contains(pi_belt_shape_marker(shape)) {
                gaps.push(format!(
                    "{hook} / {shape} / pi belt: .pi/extensions/bee-guard.ts's runBlockingHook no \
                     longer implements this shape (marker {:?} not found)",
                    pi_belt_shape_marker(shape)
                ));
            }
        }
    }

    assert!(
        catalog.get("model-guard").is_some_and(|r| r.blocking),
        "model-guard is no longer a BLOCKING rule in the derived catalog — the Pi belt's named \
         exclusion for it would now be vacuous; re-derive the exclusion before trusting it"
    );
    if !pi_hooks.contains("model-guard") {
        assert!(
            pi_belt_names_the_exclusion("model-guard"),
            "pi belt: model-guard is wired to no Pi tool, so `.pi/extensions/bee-guard.ts` must name \
             it as a NAMED EXCLUSION on its own line, stating why (Pi has no Agent/Task/subagent \
             surface — store decision 7f9c8518). A missing rule with no written reason is \
             indistinguishable from a rule someone forgot."
        );
    }

    eprintln!(
        "verdict-shape parity: an unparseable exit-0 verdict is a NAMED EXCLUSION for the helper, \
         claude, and codex belts — bee's own `jsjson::stringify` never emits invalid JSON, so \
         there is nothing to parse at the point of emission, and the claude/codex belts' stdout is \
         parsed by their closed-source host applications, outside this repo. Asserted only where a \
         belt in this repo actually parses bee's own stdout: the pi belt \
         (.pi/extensions/bee-guard.ts's runBlockingHook, live-proven by \
         pi_plugin_contracts.rs's own UnparseableVerdict scenario)."
    );
    if !pi_plugin_source().contains("could not parse") {
        gaps.push(
            "unparseable exit-0 verdict / pi belt: .pi/extensions/bee-guard.ts's runBlockingHook no \
             longer blocks with a \"could not parse\" reason on invalid exit-0 verdict JSON"
                .to_string(),
        );
    }

    assert!(
        gaps.is_empty(),
        "verdict-shape parity gap(s), naming the rule, the shape, and the belt that missed it:\n{}",
        gaps.join("\n")
    );
}

#[test]
fn no_parity_test_is_parked() {
    let source = include_str!("belt_parity_contracts.rs");
    let parked = source.lines().filter(|l| l.trim_start().starts_with("#[ignore")).count();
    assert_eq!(parked, 0, "a parked parity test hides the Claude, Codex and Pi belts together");
}

#[test]
fn every_advisory_hook_the_pi_belt_does_not_wire_is_a_named_exclusion() {
    let catalog = derive_catalog();
    let advisory_rules: Vec<&str> = catalog.values().filter(|r| !r.blocking).map(|r| r.hook.as_str()).collect();
    assert!(
        advisory_rules.len() >= 2,
        "derived catalog found too few ADVISORY rules to be a meaningful check: {advisory_rules:?}"
    );

    let pi_wired = pi_advisory_hooks();
    let mut unnamed_gaps: Vec<String> = Vec::new();
    for rule in advisory_rules {
        if !pi_wired.contains(rule) && !pi_belt_names_the_exclusion(rule) {
            unnamed_gaps.push(format!(
                "{rule} / pi belt: not wired by .pi/extensions/bee-guard.ts's runAdvisoryHook AND not documented \
                 on its own line as a NAMED EXCLUSION"
            ));
        }
    }

    assert!(
        unnamed_gaps.is_empty(),
        "silent ADVISORY coverage gap(s) — every hook an enforcement belt does not wire must be a \
         NAMED exclusion:\n{}",
        unnamed_gaps.join("\n")
    );
}
