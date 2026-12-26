use super::map::{expects, patterns, Cost, Expect, Pattern, RawCost};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;

const QUICK_SECS: u64 = 30;
const AFFECTED_SECS: u64 = 180;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Stage {
    Quick,
    Affected,
    Full,
}

impl Stage {
    pub(crate) fn parse(word: &str) -> Option<Stage> {
        match word {
            "quick" => Some(Stage::Quick),
            "affected" => Some(Stage::Affected),
            "full" => Some(Stage::Full),
            _ => None,
        }
    }

    pub(crate) fn word(self) -> &'static str {
        match self {
            Stage::Quick => "quick",
            Stage::Affected => "affected",
            Stage::Full => "full",
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Required {
    pub(crate) id: String,
    pub(crate) stage: Stage,
    pub(crate) run: String,
    pub(crate) expect: Vec<Expect>,
    pub(crate) cost: Option<Cost>,
    pub(crate) timeout_secs: Option<u64>,
    pub(crate) when: Option<Vec<Pattern>>,
}

impl Required {
    pub(crate) fn keeps(&self, base: &Required) -> bool {
        let when = |r: &Required| r.when.as_ref().map(|w| w.iter().map(|p| p.text.clone()).collect::<BTreeSet<_>>());
        self.stage == base.stage && self.run == base.run && self.expect == base.expect && self.cost == base.cost && self.timeout_secs == base.timeout_secs && when(self) == when(base)
    }
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct Budget {
    pub(crate) quick_secs: u64,
    pub(crate) affected_secs: u64,
}

#[derive(Debug, Clone)]
pub(crate) struct Config {
    pub(crate) budget: Budget,
    pub(crate) required: Vec<Required>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct RawConfig {
    budget: Option<RawBudget>,
    required: Option<Vec<RawRequired>>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct RawBudget {
    quick_secs: Option<u64>,
    affected_secs: Option<u64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRequired {
    id: String,
    stage: Stage,
    run: String,
    expect: Option<Vec<Value>>,
    cost: Option<RawCost>,
    timeout_secs: Option<u64>,
    when: Option<Vec<String>>,
}

fn required(raw: RawRequired) -> Result<Required, String> {
    if raw.id.trim().is_empty() || raw.run.trim().is_empty() {
        return Err("a required item needs a non-empty `id` and `run`".to_string());
    }
    let at = |why: String| format!("required item {}: {why}", raw.id);
    let when = match raw.when {
        Some(when) => Some(patterns(Some(when)).map_err(at)?),
        None => None,
    };
    Ok(Required {
        expect: expects(raw.expect).map_err(at)?,
        when,
        cost: raw.cost.and_then(RawCost::known),
        timeout_secs: raw.timeout_secs,
        stage: raw.stage,
        run: raw.run,
        id: raw.id,
    })
}

pub(crate) fn parse(raw: Option<&Value>) -> Result<Config, String> {
    let raw: RawConfig = match raw {
        None | Some(Value::Null) => RawConfig::default(),
        Some(value) => RawConfig::deserialize(value).map_err(|e| format!("invalid_config: verify: {e}"))?,
    };
    let budget = raw.budget.unwrap_or_default();
    let items: Vec<Required> = raw
        .required
        .unwrap_or_default()
        .into_iter()
        .map(required)
        .collect::<Result<_, _>>()
        .map_err(|why| format!("invalid_config: verify: {why}"))?;
    let mut ids = BTreeSet::new();
    if let Some(double) = items.iter().find(|r| !ids.insert(r.id.as_str())) {
        return Err(format!("invalid_config: verify: required id \"{}\" appears twice", double.id));
    }
    Ok(Config {
        budget: Budget { quick_secs: budget.quick_secs.unwrap_or(QUICK_SECS), affected_secs: budget.affected_secs.unwrap_or(AFFECTED_SECS) },
        required: items,
    })
}
