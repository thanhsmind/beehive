use super::filter;
use super::recall::{spaced, Confirmed};
use super::sources::{Packet, Source};
use super::store::hash;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::Path;

const KINDS: [&str; 3] = ["functional_spec", "business_rule", "lesson"];
const ACTIONS: [&str; 4] = ["propose", "unknown", "conflict", "supersede"];
const MIN_QUOTE: usize = 8;
const REASON_WORDS: [&str; 10] =
    ["because", "so that", "in order to", "due to", "the reason", "to avoid", "to prevent", "vì", "bởi", "nhằm"];
const QUOTE_REASON_WORDS: [&str; 5] = ["since", "why", "để", "so the", "so we"];

#[derive(Default)]
pub(super) struct Checked {
    pub(super) accepted: Vec<Value>,
    pub(super) refused: Vec<Value>,
    pub(super) unknown: Vec<Value>,
}

fn field<'a>(item: &'a Value, key: &str) -> &'a str {
    item.get(key).and_then(Value::as_str).unwrap_or_default().trim()
}

fn has_word(text: &str, words: &[&str]) -> bool {
    let flat = format!(" {} ", spaced(&text.to_lowercase()).replace([',', '.', ':', ';'], " "));
    words.iter().any(|w| flat.contains(&format!(" {w} ")))
}

fn claim_key(item: &Value) -> String {
    let claim = spaced(&field(item, "claim").to_lowercase());
    format!("{}|{}|{}", field(item, "feature"), field(item, "kind"), claim.trim_end_matches(['.', '!']))
}

fn evidence_key(item: &Value) -> String {
    let set: BTreeSet<String> = item
        .get("evidence")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|e| format!("{}\u{1}{}", field(e, "id"), field(e, "quote")))
        .collect();
    format!("{}|{}|{set:?}", field(item, "kind"), field(item, "action"))
}

fn confirms(source: &Source, quote: &str, confirmed: &[Confirmed]) -> bool {
    let quote = spaced(quote);
    confirmed.iter().any(|c| {
        let words = spaced(&c.words);
        (source.id == c.decision || source.role == "owner_channel")
            && quote.chars().count() >= MIN_QUOTE
            && words.chars().count() >= MIN_QUOTE
            && (quote.contains(&words) || words.contains(&quote))
    })
}

fn target_holds(main: &Path, packet: &Packet, target: Option<&Value>) -> Result<(), &'static str> {
    let Some(target) = target else { return Err("supersede needs a target {path, sha256}") };
    let (path, sha) = (field(target, "path"), field(target, "sha256"));
    let page = packet.sources.iter().any(|s| s.role == "page" && s.path.as_deref() == Some(path) && s.sha256.as_deref() == Some(sha));
    if !page {
        return Err("the target is not a page of the packet");
    }
    match std::fs::read(main.join(path)) {
        Ok(bytes) if hash(&bytes) == sha => Ok(()),
        _ => Err("the target page changed on disk"),
    }
}

fn accept(main: &Path, packet: &Packet, confirmed: &[Confirmed], item: &Value) -> Result<Vec<Value>, String> {
    let (kind, action, claim) = (field(item, "kind"), field(item, "action"), field(item, "claim"));
    if field(item, "feature") != packet.feature {
        return Err("the feature is not the packet feature".to_string());
    }
    if !KINDS.contains(&kind) {
        return Err("the kind is not functional_spec, business_rule or lesson".to_string());
    }
    if !ACTIONS.contains(&action) {
        return Err("the action is not propose, unknown, conflict or supersede".to_string());
    }
    if claim.is_empty() {
        return Err("the claim is empty".to_string());
    }
    if action == "unknown" {
        return Ok(Vec::new());
    }
    if kind != "functional_spec" && field(item, "future_decision").is_empty() {
        return Err(format!("{kind} needs future_decision"));
    }
    let list = item.get("evidence").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    if list.is_empty() {
        return Err("the item has no evidence".to_string());
    }
    let mut evidence = Vec::new();
    let mut used: Vec<(&Source, &str)> = Vec::new();
    for entry in list {
        let quote = entry.get("quote").and_then(Value::as_str).unwrap_or_default();
        let Some(source) = packet.sources.iter().find(|s| s.id == field(entry, "id")) else {
            return Err("an evidence id is not in the packet".to_string());
        };
        if quote.chars().count() < MIN_QUOTE {
            return Err(format!("a quote is shorter than {MIN_QUOTE} characters"));
        }
        if !source.text.contains(quote) {
            return Err(format!("a quote is not an exact part of {}", source.id));
        }
        used.push((source, quote));
        evidence.push(json!({
            "id": source.id, "quote": quote, "role": source.role, "origin": source.origin,
            "at": source.at, "session": source.session, "job": source.job,
        }));
    }
    if used.iter().all(|(s, _)| s.role == "prior") {
        return Err("the item has prior evidence only".to_string());
    }
    let role = |roles: &[&str]| used.iter().any(|(s, _)| roles.contains(&s.role.as_str()));
    let owner_said = used.iter().any(|(s, q)| confirms(s, q, confirmed));
    if action == "conflict" {
        if used.iter().map(|(s, _)| s.id.as_str()).collect::<BTreeSet<_>>().len() < 2 {
            return Err("conflict needs two sources".to_string());
        }
    } else if action == "supersede" {
        if !owner_said {
            return Err("supersede needs confirmed owner words".to_string());
        }
        target_holds(main, packet, item.get("target"))?;
    }
    if kind == "functional_spec" && !role(&["code"]) {
        return Err("functional_spec needs a delivered code source".to_string());
    }
    if kind == "business_rule" && !owner_said {
        return Err("business_rule needs confirmed owner words".to_string());
    }
    if kind == "lesson" && !(role(&["cell", "code"]) && role(&["owner_channel", "agent"])) {
        return Err("lesson needs a cell or code source and a turn".to_string());
    }
    let quote_words: Vec<&str> = REASON_WORDS.iter().chain(&QUOTE_REASON_WORDS).copied().collect();
    if has_word(claim, &REASON_WORDS) && !used.iter().any(|(_, q)| has_word(q, &quote_words)) {
        return Err("the claim states a reason and no quote states one".to_string());
    }
    Ok(evidence)
}

pub(super) fn check(main: &Path, packet: &Packet, confirmed: &[Confirmed], known: &[Value], items: &[Value]) -> Checked {
    let mut out = Checked::default();
    let mut claims: BTreeSet<String> = known.iter().map(claim_key).collect();
    let mut sets: BTreeSet<String> = known.iter().map(evidence_key).collect();
    for (index, item) in items.iter().enumerate() {
        let quotes = item.get("evidence").and_then(Value::as_array).into_iter().flatten().map(|e| field(e, "quote"));
        let texts: Vec<&str> = ["claim", "future_decision", "missing"].iter().map(|k| field(item, k)).collect();
        if let Some(rule) = texts.into_iter().chain(quotes).find_map(|t| filter::hit(t, false)) {
            out.refused.push(json!({"item": index, "reason": format!("the text is filtered by rule {rule}")}));
            continue;
        }
        let evidence = match accept(main, packet, confirmed, item) {
            Ok(evidence) => evidence,
            Err(reason) => {
                out.refused.push(json!({"item": index, "reason": reason, "claim": field(item, "claim")}));
                continue;
            }
        };
        if field(item, "action") == "unknown" {
            out.unknown.push(json!({"kind": field(item, "kind"), "claim": field(item, "claim"), "missing": field(item, "missing")}));
            continue;
        }
        let (claim, set) = (claim_key(item), evidence_key(item));
        if claims.contains(&claim) || sets.contains(&set) {
            out.refused.push(json!({"item": index, "reason": "duplicate", "claim": field(item, "claim")}));
            continue;
        }
        let id = format!("SL-{}", &hash(claim.as_bytes())[..10]);
        claims.insert(claim);
        sets.insert(set);
        out.accepted.push(json!({
            "id": id,
            "feature": packet.feature,
            "kind": field(item, "kind"),
            "action": field(item, "action"),
            "claim": field(item, "claim"),
            "evidence": evidence,
            "future_decision": item.get("future_decision"),
            "target": item.get("target"),
            "status": "pending_owner",
        }));
    }
    out
}
