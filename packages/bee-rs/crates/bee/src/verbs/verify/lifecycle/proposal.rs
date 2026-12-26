use super::super::decided::whole;
use super::super::map::{self, CheckStage, Entry, Method, Risk, Start};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::fmt;
use unicode_normalization::char::is_combining_mark;
use unicode_normalization::UnicodeNormalization;

const ID_LIMIT: usize = 64;
const VALID_MAP: &str = r#"{"behaviors":[{"id":"return-draft","checks":[{"id":"c1","method":"command","run":"node check.mjs","expect":[{"contains":"total=3"}]}]}]}"#;

pub(crate) fn refused(why: &str) -> String {
    format!("{why}. A valid map: {VALID_MAP}")
}

fn one_or_list<'de, D: Deserializer<'de>>(from: D) -> Result<Option<Vec<Value>>, D::Error> {
    match Value::deserialize(from)? {
        item @ Value::Object(_) => Ok(Some(vec![item])),
        other => Deserialize::deserialize(other).map_err(serde::de::Error::custom),
    }
}

fn id_char(c: char) -> bool {
    c.is_ascii_lowercase() || c.is_ascii_digit()
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(try_from = "String", into = "String")]
pub(crate) struct Slug(String);

impl TryFrom<String> for Slug {
    type Error = String;

    fn try_from(text: String) -> Result<Slug, String> {
        let good = text.len() <= ID_LIMIT && text.starts_with(id_char) && text.chars().all(|c| id_char(c) || c == '-');
        if good {
            Ok(Slug(text))
        } else {
            Err(format!("id \"{text}\" must match [a-z0-9][a-z0-9-]{{0,63}}"))
        }
    }
}

impl From<Slug> for String {
    fn from(slug: Slug) -> String {
        slug.0
    }
}

impl fmt::Display for Slug {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&self.0)
    }
}

impl Slug {
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }

    pub(crate) fn from_text(text: &str) -> Option<Slug> {
        let mut out = String::new();
        for c in text.nfd().filter(|c| !is_combining_mark(*c)) {
            for c in c.to_lowercase() {
                let plain = match c {
                    'đ' => "d",
                    'ß' => "ss",
                    'ø' => "o",
                    'ł' => "l",
                    'æ' => "ae",
                    'œ' => "oe",
                    _ if id_char(c) => {
                        out.push(c);
                        continue;
                    }
                    _ if is_combining_mark(c) => continue,
                    _ => "-",
                };
                if plain != "-" || !(out.is_empty() || out.ends_with('-')) {
                    out.push_str(plain);
                }
            }
        }
        out.truncate(ID_LIMIT);
        Slug::try_from(out.trim_end_matches('-').to_string()).ok()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "String", into = "String")]
pub(crate) struct Target {
    pub(crate) feature: Slug,
    pub(crate) behavior: Slug,
}

impl TryFrom<String> for Target {
    type Error = String;

    fn try_from(text: String) -> Result<Target, String> {
        let (feature, behavior) = text.split_once('/').ok_or_else(|| format!("\"{text}\" is not <feature>/<behavior>"))?;
        Ok(Target { feature: Slug::try_from(feature.to_string())?, behavior: Slug::try_from(behavior.to_string())? })
    }
}

impl From<Target> for String {
    fn from(target: Target) -> String {
        format!("{}/{}", target.feature, target.behavior)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum End {
    Retire,
    Expectation,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Decided {
    pub(crate) behavior: Target,
    pub(crate) change: End,
    pub(crate) why: String,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Cost {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) secs: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) starts: Option<BTreeSet<Start>>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Check {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) method: Option<Method>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) run: Option<String>,
    #[serde(default, deserialize_with = "one_or_list", skip_serializing_if = "Option::is_none")]
    pub(crate) expect: Option<Vec<Value>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) observe: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) cost: Option<Cost>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) timeout_secs: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) ready: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) reset: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) stage: Option<CheckStage>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct E2e {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) when: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) why: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Behavior {
    pub(crate) id: Slug,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) line: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) criteria: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) result: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) risk: Option<Risk>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) paths: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) e2e: Option<E2e>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) observe: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) checks: Vec<Check>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) entry_points: Vec<Entry>,
}

impl Behavior {
    pub(crate) fn named(id: Slug) -> Behavior {
        Behavior { id, line: None, criteria: Vec::new(), result: None, risk: None, paths: Vec::new(), e2e: None, observe: None, checks: Vec::new(), entry_points: Vec::new() }
    }
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Proposal {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) feature: Option<Slug>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) summary: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) paths: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) depends_on: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) behaviors: Vec<Behavior>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) decided: Vec<Decided>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CellRef {
    pub(crate) feature: String,
    pub(crate) id: String,
}

impl CellRef {
    pub(crate) fn key(&self, n: usize) -> String {
        format!("{}/{}#{n}", self.feature, self.id)
    }

    pub(crate) fn owns(&self, key: &str) -> bool {
        key.strip_prefix(&format!("{}/{}#", self.feature, self.id)).is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Origin {
    Cell(CellRef),
    Report,
    #[allow(dead_code)]
    Survey,
}

fn glob_check(texts: &[String]) -> Result<(), String> {
    map::patterns(Some(texts.to_vec())).map(|_| ())
}

fn behavior_check(behavior: &Behavior) -> Result<(), String> {
    let at = |why: String| format!("behavior {}: {why}", behavior.id);
    glob_check(&behavior.paths).map_err(|why| at(format!("paths: {why}")))?;
    map::entry_shape(&behavior.entry_points).map_err(at)?;
    let outside = |file: &str| file.starts_with('/') || file.split('/').any(|part| part == "..");
    if let Some(entry) = behavior.entry_points.iter().find(|entry| outside(&entry.file)) {
        return Err(at(format!("entry_points file \"{}\" leads outside the project", entry.file)));
    }
    if let Some(when) = behavior.e2e.as_ref().and_then(|rule| rule.when.as_ref()) {
        glob_check(when).map_err(|why| at(format!("e2e.when: {why}")))?;
    }
    let mut ids = BTreeSet::new();
    for check in &behavior.checks {
        if let Some(id) = &check.id
            && (id.trim().is_empty() || id.contains('@') || !ids.insert(id.trim()))
        {
            return Err(at(format!("check id \"{id}\" is empty, double or holds `@`")));
        }
        map::expects(check.expect.clone()).map_err(at)?;
    }
    Ok(())
}

fn refuses<'de, T: Deserialize<'de>>(mut base: Value, key: &str, value: &Value) -> bool {
    base[key] = value.clone();
    T::deserialize(base).is_err()
}

fn entries<'a>(value: &'a Value, key: &str) -> impl Iterator<Item = (usize, &'a serde_json::Map<String, Value>)> {
    value[key].as_array().into_iter().flatten().enumerate().filter_map(|(n, item)| Some((n, item.as_object()?)))
}

fn blamed(value: &Value) -> Option<String> {
    for (b, behavior) in entries(value, "behaviors") {
        let held = Value::Object(behavior.clone());
        for (c, check) in entries(&held, "checks") {
            if let Some((key, _)) = check.iter().find(|(key, v)| refuses::<Check>(json!({}), key, v)) {
                return Some(format!("behaviors[{b}].checks[{c}].{key}"));
            }
        }
        if let Some((key, _)) = behavior.iter().find(|(key, v)| refuses::<Behavior>(json!({"id": "x"}), key, v)) {
            return Some(format!("behaviors[{b}].{key}"));
        }
    }
    value.as_object()?.iter().find(|(key, v)| refuses::<Proposal>(json!({}), key, v)).map(|(key, _)| key.clone())
}

pub(crate) fn parse(value: &Value) -> Result<Proposal, String> {
    if !value.is_object() {
        return Err(refused("the map must be one object with `behaviors[]`"));
    }
    read(value).map_err(|why| refused(&blamed(value).map_or_else(|| why.clone(), |part| format!("{part}: {why}"))))
}

fn read(value: &Value) -> Result<Proposal, String> {
    let proposal = Proposal::deserialize(whole(value)).map_err(|e| e.to_string())?;
    glob_check(&proposal.paths).map_err(|why| format!("paths: {why}"))?;
    glob_check(&proposal.depends_on).map_err(|why| format!("depends_on: {why}"))?;
    let mut ids = BTreeSet::new();
    for behavior in &proposal.behaviors {
        if !ids.insert(&behavior.id) {
            return Err(format!("behavior id \"{}\" appears twice", behavior.id));
        }
        behavior_check(behavior)?;
    }
    if let Some(empty) = proposal.decided.iter().find(|d| d.why.trim().is_empty()) {
        return Err(format!("decided {}: why is empty", String::from(empty.behavior.clone())));
    }
    Ok(proposal)
}
