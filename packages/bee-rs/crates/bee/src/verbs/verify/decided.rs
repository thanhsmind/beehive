use super::map::{Behavior, Check, Expect, Risk};
use crate::roots::{resolve_store_root_worktree, RootsWt};
use crate::verbs::verdict::digest;
use regex::Regex;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::fmt;
use std::path::Path;

const REV_LEN: usize = 12;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Rev(String);

impl Rev {
    pub(crate) fn of(behavior: &Behavior) -> Rev {
        let mut criteria: Vec<&str> = behavior.criteria.iter().map(|c| c.trim()).collect();
        criteria.sort_unstable();
        let risk = behavior.risk.map(|risk| match risk {
            Risk::Low => "low",
            Risk::Medium => "medium",
            Risk::High => "high",
        });
        let ran = behavior.checks.iter().map(|Check { id, expect, .. }| (id, expect));
        let mut checks: Vec<(&String, Vec<String>)> = ran
            .chain(behavior.held.iter().map(|(id, expect)| (id, expect)))
            .map(|(id, expect)| {
                let mut items: Vec<String> = expect.iter().map(expect_text).collect();
                items.sort_unstable();
                (id, items)
            })
            .collect();
        checks.sort();
        let e2e = behavior.e2e.as_ref().map(|rule| {
            let when = rule.when.as_ref().map(|when| {
                let mut globs: Vec<&str> = when.iter().map(|p| p.text.as_str()).collect();
                globs.sort_unstable();
                globs
            });
            json!({"when": when})
        });
        let business = json!({"criteria": criteria, "result": behavior.result, "risk": risk, "checks": checks, "e2e": e2e});
        let mut rev = digest(business.to_string().as_bytes());
        rev.truncate(REV_LEN);
        Rev(rev)
    }

    fn content(bytes: &[u8]) -> Rev {
        let mut rev = digest(bytes);
        rev.truncate(REV_LEN);
        Rev(rev)
    }
}

impl fmt::Display for Rev {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&self.0)
    }
}

const EXACT: f64 = 9_007_199_254_740_992.0;

pub(crate) fn whole(value: &Value) -> Value {
    match value {
        Value::Number(number) if number.is_f64() => match number.as_f64() {
            Some(real) if real.fract() == 0.0 && real.abs() <= EXACT => Value::from(real as i64),
            _ => value.clone(),
        },
        Value::Object(map) => Value::Object(map.iter().map(|(key, item)| (key.clone(), whole(item))).collect()),
        Value::Array(items) => Value::Array(items.iter().map(whole).collect()),
        other => other.clone(),
    }
}

fn sorted(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort_unstable();
            Value::Object(keys.into_iter().map(|key| (key.clone(), sorted(&map[key]))).collect())
        }
        Value::Array(items) => Value::Array(items.iter().map(sorted).collect()),
        other => other.clone(),
    }
}

fn expect_text(expect: &Expect) -> String {
    match expect {
        Expect::Exit(code) => json!({"exit": code}),
        Expect::Json { pointer, equals } => json!({"json": pointer, "equals": sorted(&whole(equals))}),
        Expect::Contains(text) => json!({"contains": text}),
        Expect::Absent(text) => json!({"absent": text}),
        Expect::SameAs(path) => json!({"same_as": path}),
    }
    .to_string()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Change {
    Lost(Rev),
    Changed { from: Rev, to: Rev },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Token {
    pub(crate) feature: String,
    pub(crate) behavior: String,
    pub(crate) change: Change,
}

impl Token {
    pub(crate) fn lost(feature: &str, base: &Behavior) -> Token {
        Token { feature: feature.to_string(), behavior: base.id.clone(), change: Change::Lost(Rev::of(base)) }
    }

    pub(crate) fn changed(feature: &str, base: &Behavior, new: &Behavior) -> Token {
        Token { feature: feature.to_string(), behavior: base.id.clone(), change: Change::Changed { from: Rev::of(base), to: Rev::of(new) } }
    }
}

impl Token {
    pub(crate) fn content(feature: &str, behavior: &str, base: &[u8], new: &[u8]) -> Token {
        Token { feature: feature.to_string(), behavior: behavior.to_string(), change: Change::Changed { from: Rev::content(base), to: Rev::content(new) } }
    }
}

impl fmt::Display for Token {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{}/{}@", self.feature, self.behavior)?;
        match &self.change {
            Change::Lost(rev) => write!(out, "{rev}"),
            Change::Changed { from, to } => write!(out, "{from}>{to}"),
        }
    }
}

pub(crate) fn tokens_in(text: &str) -> BTreeSet<String> {
    let Ok(token) = Regex::new(r"[a-z0-9][a-z0-9-]{0,63}/[a-z0-9][a-z0-9-]{0,63}@[0-9a-f]{12}(?:>[0-9a-f]{12})?") else { return BTreeSet::new() };
    let joined = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '/' | '@' | '>');
    token
        .find_iter(text)
        .filter(|found| !text[..found.start()].chars().next_back().is_some_and(joined) && !text[found.end()..].chars().next().is_some_and(joined))
        .map(|found| found.as_str().to_string())
        .collect()
}

const DEPRECATED: &str = "deprecated:";

fn ending(criterion: &str) -> bool {
    criterion.trim_start().starts_with(DEPRECATED)
}

pub(crate) fn deprecated(behavior: &Behavior) -> bool {
    behavior.criteria.iter().any(|c| ending(c))
}

pub(crate) fn retires(named: &BTreeSet<String>, feature: &str, behavior: &Behavior) -> bool {
    let mut live = behavior.clone();
    live.criteria.retain(|c| !ending(c));
    [behavior, &live].into_iter().any(|version| named.contains(&Token::lost(feature, version).to_string()))
}

pub(crate) fn named_at(tree: &Path) -> BTreeSet<String> {
    let main = match resolve_store_root_worktree(tree) {
        RootsWt::Go(roots) => roots.main_root(),
        _ => tree.to_path_buf(),
    };
    named(&main, tree)
}

pub(crate) fn named(main: &Path, tree: &Path) -> BTreeSet<String> {
    let mut stores = vec![main];
    if tree != main {
        stores.push(tree);
    }
    stores
        .into_iter()
        .flat_map(|store| crate::verbs::decisions::active_decisions(store, false).unwrap_or_default())
        .flat_map(|event| event["decision"].as_str().map(tokens_in).unwrap_or_default())
        .collect()
}
