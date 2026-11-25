use crate::config_layers::{build_layers, global_config_dir, merge_layers, CorruptPolicy, Layer, LayerSet};
use crate::fsutil::{read_json, write_json_atomic, ReadJson};
use crate::verbs::drivers::fold_team_key;
use crate::verbs::knowledge::{g_prelude, pre_json_scan, GCtx, GPre};
use crate::verbs::reservations::{js_trim, keys_known, parse_flags};
use crate::verbs::status_full::{validate_models_config, Problem};
use serde_json::{json, Map, Value};
use std::collections::BTreeSet;
use std::ffi::OsString;
use std::path::Path;
use std::process::ExitCode;
use std::sync::OnceLock;
use std::time::Instant;

pub(crate) const PROFILES: [(&str, &str); 1] = [(
    "only-agy",
    include_str!("../team_profiles/only-agy.json"),
)];

pub(crate) const AGENT_ENV_VARS: [&str; 8] = [
    "CLAUDECODE",
    "CLAUDE_CODE_SESSION_ID",
    "BEE_SESSION_ID",
    "PI_SESSION_ID",
    "ANTIGRAVITY_CONVERSATION_ID",
    "CODEX_THREAD_ID",
    "BEE_HERDING_WORKER",
    "PASEO_AGENT_ID",
];

#[derive(Clone, Debug)]
pub(crate) struct TeamProfile {
    pub(crate) name: String,
    pub(crate) description: String,
    pub(crate) team: Map<String, Value>,
    pub(crate) herding_agents: Map<String, Value>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ProfileMatch {
    pub(crate) name: String,
    pub(crate) matched: usize,
    pub(crate) total: usize,
    pub(crate) applied: bool,
}

impl TeamProfile {
    pub(crate) fn parse(raw: &str) -> Result<Self, String> {
        let value: Value = serde_json::from_str(raw).map_err(|e| format!("invalid profile JSON: {e}"))?;
        let obj = value.as_object().ok_or_else(|| "profile must be a JSON object".to_string())?;
        let name = obj
            .get("name")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| "profile missing string name".to_string())?
            .to_string();
        let description = obj
            .get("description")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| "profile missing string description".to_string())?
            .to_string();
        let team = obj
            .get("team")
            .and_then(Value::as_object)
            .cloned()
            .ok_or_else(|| "profile missing team object".to_string())?;
        let herding_agents = obj
            .get("herding")
            .and_then(Value::as_object)
            .and_then(|h| h.get("agents"))
            .and_then(Value::as_object)
            .cloned()
            .ok_or_else(|| "profile missing herding.agents object".to_string())?;
        Ok(Self {
            name,
            description,
            team,
            herding_agents,
        })
    }

    pub(crate) fn runtimes(&self) -> Vec<String> {
        self.team.keys().cloned().collect()
    }

    pub(crate) fn role_count(&self) -> usize {
        self.team
            .values()
            .filter_map(Value::as_object)
            .map(Map::len)
            .sum()
    }

    pub(crate) fn agent_names(&self) -> Vec<String> {
        self.herding_agents.keys().cloned().collect()
    }

    #[cfg(test)]
    pub(crate) fn as_config_value(&self) -> Value {
        json!({
            "team": self.team,
            "herding": {
                "agents": self.herding_agents
            }
        })
    }
}

static PARSED_PROFILES: OnceLock<Vec<TeamProfile>> = OnceLock::new();

pub(crate) fn profiles() -> &'static [TeamProfile] {
    PARSED_PROFILES.get_or_init(|| {
        PROFILES
            .iter()
            .map(|(key, raw)| {
                TeamProfile::parse(raw)
                    .unwrap_or_else(|e| panic!("embedded team profile {key} failed to parse: {e}"))
            })
            .collect()
    })
}

pub(crate) fn legal_profile_names() -> Vec<&'static str> {
    PROFILES.iter().map(|(name, _)| *name).collect()
}

pub(crate) fn plan_apply(target: &Map<String, Value>, profile: &TeamProfile) -> (Map<String, Value>, bool) {
    let mut next = target.clone();
    next.insert("team".to_string(), Value::Object(profile.team.clone()));
    let mut herding = match next.get("herding") {
        Some(Value::Object(m)) => m.clone(),
        _ => Map::new(),
    };
    let mut agents = match herding.get("agents") {
        Some(Value::Object(m)) => m.clone(),
        _ => Map::new(),
    };
    for (name, entry) in &profile.herding_agents {
        agents.insert(name.clone(), entry.clone());
    }
    herding.insert("agents".to_string(), Value::Object(agents));
    next.insert("herding".to_string(), Value::Object(herding));
    let changed = next != *target;
    (next, changed)
}

pub(crate) fn shadowed_roles(profile: &TeamProfile, higher_team: &Map<String, Value>) -> Vec<String> {
    let mut shadowed = Vec::new();
    for (runtime, slots) in &profile.team {
        let Some(profile_slots) = slots.as_object() else { continue };
        let Some(higher_slots) = higher_team.get(runtime).and_then(Value::as_object) else { continue };
        for (role, profile_slot) in profile_slots {
            if let Some(higher_slot) = higher_slots.get(role)
                && higher_slot != profile_slot
            {
                shadowed.push(format!("{runtime}.{role}"));
            }
        }
    }
    shadowed.sort();
    shadowed
}

fn slot_matches(profile_slot: &Value, merged_slot: &Value) -> bool {
    match (profile_slot, merged_slot) {
        (Value::Object(expected), Value::Object(actual)) => {
            expected.iter().all(|(k, v)| actual.get(k) == Some(v))
        }
        _ => profile_slot == merged_slot,
    }
}

pub(crate) fn best_match(profiles: &[TeamProfile], merged_team: &Map<String, Value>) -> Option<ProfileMatch> {
    let mut best: Option<ProfileMatch> = None;
    for profile in profiles {
        let total = profile.role_count();
        let mut matched = 0usize;
        for (runtime, slots) in &profile.team {
            let Some(profile_slots) = slots.as_object() else { continue };
            let Some(merged_slots) = merged_team.get(runtime).and_then(Value::as_object) else { continue };
            for (role, profile_slot) in profile_slots {
                if merged_slots
                    .get(role)
                    .is_some_and(|merged_slot| slot_matches(profile_slot, merged_slot))
                {
                    matched += 1;
                }
            }
        }
        if matched == 0 {
            continue;
        }
        let candidate = ProfileMatch {
            name: profile.name.clone(),
            matched,
            total,
            applied: matched == total && total > 0,
        };
        let replace = match &best {
            None => true,
            Some(current) => candidate.matched > current.matched,
        };
        if replace {
            best = Some(candidate);
        }
    }
    best
}

pub(crate) fn best_match_json(merged_team: Option<&Map<String, Value>>) -> Value {
    let empty = Map::new();
    match best_match(profiles(), merged_team.unwrap_or(&empty)) {
        Some(m) => json!({
            "name": m.name,
            "matched": m.matched,
            "total": m.total,
            "applied": m.applied,
        }),
        None => Value::Null,
    }
}

pub(crate) fn agent_env_refusal_from<F>(exact_cmd: &str, lookup: F) -> Option<String>
where
    F: Fn(&str) -> Option<String>,
{
    for var in AGENT_ENV_VARS {
        if let Some(val) = lookup(var)
            && !js_trim(&val).is_empty()
        {
            return Some(format!(
                "refused, nothing changed. A team profile changes resolved role models, a governed config key (detected {var}). FIX: ask the owner to run `{exact_cmd}` in their own terminal."
            ));
        }
    }
    None
}

fn problem_id(p: &Problem) -> String {
    format!("{}|{}|{}", p.code, p.runtime.unwrap_or(""), p.slot.as_deref().unwrap_or(""))
}

fn model_refusal(before: &Value, after: &Value) -> Option<String> {
    let had: BTreeSet<String> = validate_models_config(Some(before)).iter().map(problem_id).collect();
    let introduced: Vec<String> = validate_models_config(Some(after))
        .into_iter()
        .filter(|p| !had.contains(&problem_id(p)))
        .map(|p| format!("[{}] {}", p.code, p.message))
        .collect();
    if introduced.is_empty() {
        return None;
    }
    Some(format!(
        "refusing to write, nothing changed — this would make the config invalid:\n{}",
        introduced.join("\n")
    ))
}

fn with_layer(set: &LayerSet, layer: Layer, replacement: Option<Map<String, Value>>) -> LayerSet {
    set.iter()
        .map(|(l, m)| (*l, if *l == layer { replacement.clone() } else { m.clone() }))
        .collect()
}

fn higher_layers_team(set: &LayerSet, global: bool) -> Map<String, Value> {
    let higher: LayerSet = set
        .iter()
        .filter(|(layer, _)| {
            if global {
                matches!(layer, Layer::Tracked | Layer::Team | Layer::Local)
            } else {
                *layer == Layer::Local
            }
        })
        .cloned()
        .collect();
    let mut merged = merge_layers(&higher);
    fold_team_key(&mut merged);
    merged
        .get("team")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
}

fn read_target_object(path: &Path, label: &str) -> Result<Map<String, Value>, String> {
    match read_json(path) {
        ReadJson::Missing => Ok(Map::new()),
        ReadJson::Parsed(Value::Object(m)) => Ok(m),
        ReadJson::Corrupt => Err(format!(
            "{label} exists but is not valid JSON. Nothing changed. FIX: repair the file by hand, then run the command again."
        )),
        ReadJson::Parsed(_) => Err(format!(
            "{label} is not a JSON object. Nothing changed. FIX: repair the file by hand, then run the command again."
        )),
    }
}

fn run_profiles() -> (Value, String) {
    let list = profiles();
    let rows: Vec<Value> = list
        .iter()
        .map(|p| {
            json!({
                "name": p.name,
                "description": p.description,
                "runtimes": p.runtimes(),
                "role_count": p.role_count(),
                "agents": p.agent_names(),
            })
        })
        .collect();
    let mut lines = Vec::new();
    for p in list {
        lines.push(format!(
            "{} — {} (runtimes: {}; roles: {}; agents: {})",
            p.name,
            p.description,
            p.runtimes().join(", "),
            p.role_count(),
            p.agent_names().join(", "),
        ));
    }
    let result = json!({
        "profiles": rows,
        "count": list.len(),
    });
    (result, lines.join("\n"))
}

fn format_shadowed_warning(profile_name: &str, shadowed: &[String]) -> String {
    let preview: Vec<&str> = shadowed.iter().take(5).map(String::as_str).collect();
    let suffix = if shadowed.len() > 5 {
        format!(", and {} more", shadowed.len() - 5)
    } else {
        String::new()
    };
    format!(
        "warning: {} role(s) shadowed by higher config layers: {}{}. FIX: run `bee team use {}` in that project.",
        shadowed.len(),
        preview.join(", "),
        suffix,
        profile_name
    )
}

fn run_use(ctx: &GCtx, profile_name: &str, global: bool) -> Result<(Value, String), String> {
    let exact_cmd = if global {
        format!("bee team use {profile_name} --global")
    } else {
        format!("bee team use {profile_name}")
    };
    if let Some(refusal) = agent_env_refusal_from(&exact_cmd, |k| std::env::var(k).ok()) {
        return Err(refusal);
    }

    let profile = profiles()
        .iter()
        .find(|p| p.name == profile_name)
        .ok_or_else(|| {
            format!(
                "unknown team profile \"{profile_name}\". Legal profiles: {}.",
                legal_profile_names().join(", ")
            )
        })?;

    let global_dir = global_config_dir();
    let (target_path, target_label, target_layer) = if global {
        let dir = global_dir
            .as_ref()
            .ok_or_else(|| "no global config directory is configured.".to_string())?;
        let path = dir.join("config.json");
        let label = path.display().to_string();
        (path, label, Layer::Global)
    } else {
        let path = ctx.root.join(".bee").join("team.json");
        (path, ".bee/team.json".to_string(), Layer::Team)
    };

    let current = read_target_object(&target_path, &target_label)?;
    let (next, changed) = plan_apply(&current, profile);

    let set = build_layers(&ctx.root, global_dir.as_deref(), CorruptPolicy::FailOpen);
    let shadowed = shadowed_roles(profile, &higher_layers_team(&set, global));

    if !changed {
        let mut text = format!("team use {profile_name}: {target_label} already matches; nothing changed.");
        if !shadowed.is_empty() {
            text.push('\n');
            text.push_str(&format_shadowed_warning(profile_name, &shadowed));
        }
        let result = json!({
            "profile": profile.name,
            "target": target_label,
            "global": global,
            "changed": false,
            "shadowed": shadowed,
            "shadowed_count": shadowed.len(),
        });
        return Ok((result, text));
    }

    let before = Value::Object(merge_layers(&set));
    let after = Value::Object(merge_layers(&with_layer(
        &set,
        target_layer,
        Some(target_layer.restrict(next.clone())),
    )));
    if let Some(reason) = model_refusal(&before, &after) {
        return Err(reason);
    }

    if let Some(parent) = target_path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("could not create {}: {e}", parent.display()))?;
    }
    write_json_atomic(&target_path, &Value::Object(next))
        .map_err(|e| format!("could not write {target_label}: {e}"))?;

    let mut text = format!("team use {profile_name}: applied to {target_label}.");
    if !shadowed.is_empty() {
        text.push('\n');
        text.push_str(&format_shadowed_warning(profile_name, &shadowed));
    }
    let result = json!({
        "profile": profile.name,
        "target": target_label,
        "global": global,
        "changed": true,
        "shadowed": shadowed,
        "shadowed_count": shadowed.len(),
    });
    Ok((result, text))
}

pub fn try_native(args: &[OsString], t0: Instant) -> Option<ExitCode> {
    if args.first()?.to_str()? != "team" {
        return None;
    }
    let sub = args.get(1)?.to_str()?;
    let toks: Vec<&str> = args[2..].iter().map(|a| a.to_str()).collect::<Option<Vec<_>>>()?;
    if toks.contains(&"--help") {
        return None;
    }

    match sub {
        "profiles" => {
            let pre_json = pre_json_scan(&toks);
            let (flags, json) = parse_flags(&toks)?;
            if !keys_known(&flags, &[]) {
                return None;
            }
            let ctx = match g_prelude("team profiles", json, pre_json, t0)? {
                GPre::Go(c) => c,
                GPre::Emitted(code) => return Some(code),
            };
            let (result, text) = run_profiles();
            Some(ctx.emit(&result, &text, 0))
        }
        "use" => {
            let pre_json = pre_json_scan(&toks);
            let mut positionals = Vec::new();
            let mut flag_toks = Vec::new();
            let mut global = false;
            for tok in toks {
                if tok == "--global" {
                    global = true;
                } else if tok.starts_with("--") {
                    flag_toks.push(tok);
                } else {
                    positionals.push(tok);
                }
            }
            if positionals.len() != 1 {
                return None;
            }
            let (flags, json) = parse_flags(&flag_toks)?;
            if !keys_known(&flags, &[]) {
                return None;
            }
            let ctx = match g_prelude("team use", json, pre_json, t0)? {
                GPre::Go(c) => c,
                GPre::Emitted(code) => return Some(code),
            };
            match run_use(&ctx, positionals[0], global) {
                Ok((result, text)) => Some(ctx.emit(&result, &text, 0)),
                Err(message) => Some(ctx.fail(&format!("bee team use: {message}"))),
            }
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn team_profile_shipped_profiles_pass_d1_checks() {
        assert!(!PROFILES.is_empty());
        for (table_key, raw) in PROFILES {
            let parsed = TeamProfile::parse(raw).expect("profile must parse");
            assert_eq!(parsed.name, *table_key, "name must equal table key");
            let defined: HashSet<&str> = parsed.herding_agents.keys().map(String::as_str).collect();
            for (rt, slots) in &parsed.team {
                let slots_obj = slots.as_object().expect("runtime slots must be an object");
                for (role, slot) in slots_obj {
                    if slot.get("kind").and_then(Value::as_str) == Some("herding") {
                        let agent = slot
                            .get("agent")
                            .and_then(Value::as_str)
                            .unwrap_or_else(|| panic!("{table_key}.{rt}.{role} missing agent"));
                        assert!(
                            defined.contains(agent),
                            "{table_key}.{rt}.{role} names undefined agent {agent}"
                        );
                    }
                }
            }
            let problems: Vec<String> = validate_models_config(Some(&parsed.as_config_value()))
                .into_iter()
                .map(|p| format!("[{}] {}", p.code, p.message))
                .collect();
            assert!(problems.is_empty(), "{table_key} had model problems: {problems:?}");
        }
    }

    #[test]
    fn team_profile_plan_apply_replaces_team_merges_agents_and_keeps_other_keys() {
        let profile = &profiles()[0];
        let target: Map<String, Value> = serde_json::from_value(json!({
            "ship_visibility": "draft-pr",
            "team": {
                "claude": {
                    "code": "sonnet"
                }
            },
            "herding": {
                "transport": "tmux",
                "agents": {
                    "custom-agent": {"paseo": {"provider": "pi"}},
                    "agy-hydrogen": {"stale": true}
                }
            }
        }))
        .unwrap();

        let (next, changed) = plan_apply(&target, profile);
        assert!(changed);
        assert_eq!(next["ship_visibility"], json!("draft-pr"));
        assert_eq!(next["team"], Value::Object(profile.team.clone()));
        assert_eq!(next["herding"]["transport"], json!("tmux"));
        assert_eq!(
            next["herding"]["agents"]["custom-agent"],
            json!({"paseo": {"provider": "pi"}})
        );
        assert_eq!(
            next["herding"]["agents"]["agy-hydrogen"],
            profile.herding_agents["agy-hydrogen"]
        );
    }

    #[test]
    fn team_profile_second_plan_apply_reports_no_change() {
        let profile = &profiles()[0];
        let target = Map::new();
        let (first, changed1) = plan_apply(&target, profile);
        assert!(changed1);
        let (second, changed2) = plan_apply(&first, profile);
        assert!(!changed2);
        assert_eq!(first, second);
    }

    #[test]
    fn team_profile_d5_refuses_for_each_env_name_and_passes_with_none() {
        assert!(agent_env_refusal_from("bee team use only-agy", |_| None).is_none());
        assert!(agent_env_refusal_from("bee team use only-agy", |_| Some("   ".to_string())).is_none());

        for var in AGENT_ENV_VARS {
            let refusal = agent_env_refusal_from("bee team use only-agy --global", |k| {
                if k == var {
                    Some("session-123".to_string())
                } else {
                    None
                }
            })
            .unwrap_or_else(|| panic!("expected refusal for {var}"));
            assert!(refusal.starts_with("refused, nothing changed."), "{var}: {refusal}");
            assert!(refusal.contains("FIX:"), "{var}: {refusal}");
            assert!(refusal.contains("bee team use only-agy --global"), "{var}: {refusal}");
        }
    }

    #[test]
    fn team_profile_shadowed_roles_names_local_override() {
        let profile = &profiles()[0];
        let higher: Map<String, Value> = serde_json::from_value(json!({
            "claude": {
                "code": {"kind": "native", "model": "opus"},
                "read": profile.team["claude"]["read"].clone()
            }
        }))
        .unwrap();

        let shadowed = shadowed_roles(profile, &higher);
        assert_eq!(shadowed, vec!["claude.code".to_string()]);
    }

    #[test]
    fn team_profile_best_match_reports_84_of_84_for_only_agy_applied() {
        let profile = &profiles()[0];
        let matched = best_match(profiles(), &profile.team).expect("should match only-agy");
        assert_eq!(matched.name, "only-agy");
        assert_eq!(matched.matched, 84);
        assert_eq!(matched.total, 84);
        assert!(matched.applied);

        let empty = Map::new();
        assert!(best_match(profiles(), &empty).is_none());
    }

    #[test]
    fn team_profile_best_match_subset_matches_when_merged_slot_has_extra_key() {
        let profile = &profiles()[0];
        let mut merged_team = profile.team.clone();
        let claude_code = merged_team
            .get_mut("claude")
            .and_then(Value::as_object_mut)
            .and_then(|slots| slots.get_mut("code"))
            .and_then(Value::as_object_mut)
            .expect("claude.code slot must exist");
        claude_code.insert("model".to_string(), json!("opus"));

        let matched = best_match(profiles(), &merged_team).expect("should match only-agy");
        assert_eq!(matched.name, "only-agy");
        assert_eq!(matched.matched, 84);
        assert_eq!(matched.total, 84);
        assert!(matched.applied);

        let claude_read = merged_team
            .get_mut("claude")
            .and_then(Value::as_object_mut)
            .and_then(|slots| slots.get_mut("read"))
            .and_then(Value::as_object_mut)
            .expect("claude.read slot must exist");
        claude_read.insert("agent".to_string(), json!("different-agent"));

        let partial = best_match(profiles(), &merged_team).expect("should partially match only-agy");
        assert_eq!(partial.matched, 83);
        assert_eq!(partial.total, 84);
        assert!(!partial.applied);
    }
}
