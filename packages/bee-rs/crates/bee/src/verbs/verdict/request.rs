use super::fields as f;
use chrono::{DateTime, Utc};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profile {
    Research,
    Audit,
    Plan,
    Code,
    Bug,
    Docs,
    Deploy,
    Maintenance,
    Investigation,
}

impl Profile {
    pub fn parse(s: &str) -> Option<Profile> {
        Some(match s {
            "research" => Profile::Research,
            "audit" => Profile::Audit,
            "plan" => Profile::Plan,
            "code" => Profile::Code,
            "bug" => Profile::Bug,
            "docs" => Profile::Docs,
            "deploy" => Profile::Deploy,
            "maintenance" => Profile::Maintenance,
            "investigation" => Profile::Investigation,
            _ => return None,
        })
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Profile::Research => "research",
            Profile::Audit => "audit",
            Profile::Plan => "plan",
            Profile::Code => "code",
            Profile::Bug => "bug",
            Profile::Docs => "docs",
            Profile::Deploy => "deploy",
            Profile::Maintenance => "maintenance",
            Profile::Investigation => "investigation",
        }
    }

    pub fn needs_human_acceptance(self) -> bool {
        matches!(self, Profile::Code | Profile::Bug | Profile::Deploy)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Executor {
    BeeTest,
    CiGithub,
    RerunIsolated,
    Reviewer,
    SelfReported,
    Human,
    Other(String),
}

impl Executor {
    pub fn parse(s: &str) -> Executor {
        match s {
            f::EXEC_BEE_TEST => Executor::BeeTest,
            f::EXEC_CI => Executor::CiGithub,
            f::EXEC_RERUN => Executor::RerunIsolated,
            f::EXEC_REVIEWER => Executor::Reviewer,
            f::EXEC_SELF => Executor::SelfReported,
            f::EXEC_HUMAN => Executor::Human,
            other => Executor::Other(other.to_string()),
        }
    }

    pub fn as_str(&self) -> &str {
        match self {
            Executor::BeeTest => f::EXEC_BEE_TEST,
            Executor::CiGithub => f::EXEC_CI,
            Executor::RerunIsolated => f::EXEC_RERUN,
            Executor::Reviewer => f::EXEC_REVIEWER,
            Executor::SelfReported => f::EXEC_SELF,
            Executor::Human => f::EXEC_HUMAN,
            Executor::Other(s) => s,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Criterion {
    pub id: String,
    pub text: String,
    pub required: bool,
    pub scope: Vec<String>,
    pub evidence_kind: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Evidence {
    pub criterion_id: String,
    pub evidence_ref: Option<String>,
    pub executor: Executor,
    pub runs_file: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Approved,
    Declined,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Approval {
    pub request_id: Option<String>,
    pub actor: String,
    pub decision: Decision,
    pub scope: Option<Scope>,
    pub confirmation_ref: Option<String>,
    pub at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CiBlock {
    pub required: bool,
    pub checks: Vec<String>,
    pub runs_file: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scope {
    pub goal_id: Option<String>,
    pub task_id: Option<String>,
    pub revision: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Request {
    pub request_id: String,
    pub event_id: String,
    pub project: String,
    pub goal_id: Option<String>,
    pub task_id: Option<String>,
    pub profile: Profile,
    pub expected_revision: Option<String>,
    pub criteria: Vec<Criterion>,
    pub evidence: Vec<Evidence>,
    pub approval: Option<Approval>,
    pub ci: Option<CiBlock>,
    pub issued_at: DateTime<Utc>,
    pub issued_at_text: String,
    pub criteria_revision: Option<Value>,
}

#[derive(Debug)]
pub enum Parsed {
    Request(Box<Request>),
    UnknownSchema { schema: String, request_id: Option<String>, event_id: Option<String> },
    Invalid(String),
}

fn text(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
}

fn need(v: &Value, key: &str) -> Result<String, String> {
    text(v, key).ok_or_else(|| format!("`{key}` is required and must be a non-empty string"))
}

fn schema_known(schema: &str) -> bool {
    match schema.strip_prefix(f::REQUEST_SCHEMA_PREFIX) {
        Some(rest) => rest == f::REQUEST_MAJOR || rest.strip_prefix(f::REQUEST_MAJOR).is_some_and(|m| m.starts_with('.') && m.len() > 1),
        None => false,
    }
}

pub fn parse(raw: &str) -> Parsed {
    let value: Value = match serde_json::from_str(raw) {
        Ok(v) => v,
        Err(e) => return Parsed::Invalid(format!("the request is not JSON: {e}")),
    };
    if !value.is_object() {
        return Parsed::Invalid("the request must be a JSON object".to_string());
    }
    let schema = value.get(f::SCHEMA).and_then(Value::as_str).unwrap_or("").to_string();
    if !schema_known(&schema) {
        return Parsed::UnknownSchema { schema, request_id: text(&value, f::REQUEST_ID), event_id: text(&value, f::EVENT_ID) };
    }
    match parse_known(&value) {
        Ok(r) => Parsed::Request(Box::new(r)),
        Err(why) => Parsed::Invalid(why),
    }
}

fn parse_known(v: &Value) -> Result<Request, String> {
    let profile_text = need(v, f::PROFILE)?;
    let profile = Profile::parse(&profile_text).ok_or_else(|| format!("`{}` is `{profile_text}`; it must be one of research, audit, plan, code, bug, docs, deploy, maintenance, investigation", f::PROFILE))?;
    let issued_at_text = need(v, f::ISSUED_AT)?;
    let issued_at = DateTime::parse_from_rfc3339(&issued_at_text).map_err(|e| format!("`{}` is not RFC3339: {e}", f::ISSUED_AT))?.with_timezone(&Utc);
    let criteria = parse_criteria(v)?;
    let evidence = parse_evidence(v)?;
    let approval = match v.get(f::ACCEPTANCE) {
        None | Some(Value::Null) => None,
        Some(a) => Some(parse_approval(a)?),
    };
    Ok(Request {
        request_id: need(v, f::REQUEST_ID)?,
        event_id: need(v, f::EVENT_ID)?,
        project: need(v, f::PROJECT)?,
        goal_id: text(v, f::GOAL_ID),
        task_id: text(v, f::TASK_ID),
        profile,
        expected_revision: text(v, f::EXPECTED_REVISION),
        criteria,
        evidence,
        approval,
        ci: parse_ci(v)?,
        issued_at,
        issued_at_text,
        criteria_revision: v.get(f::CRITERIA_REVISION).filter(|r| !r.is_null()).cloned(),
    })
}

pub fn parse_ci(v: &Value) -> Result<Option<CiBlock>, String> {
    let block = match v.get(f::CI) {
        None | Some(Value::Null) => return Ok(None),
        Some(b) if b.is_object() => b,
        Some(_) => return Err(format!("`{}` must be an object", f::CI)),
    };
    let checks = match block.get(f::CHECKS) {
        None | Some(Value::Null) => Vec::new(),
        Some(c) => c
            .as_array()
            .ok_or_else(|| format!("`{}.{}` must be a list", f::CI, f::CHECKS))?
            .iter()
            .map(|n| n.as_str().map(str::to_string).ok_or_else(|| format!("`{}.{}` holds only strings", f::CI, f::CHECKS)))
            .collect::<Result<Vec<_>, _>>()?,
    };
    Ok(Some(CiBlock { required: block.get(f::REQUIRED).and_then(Value::as_bool).unwrap_or(false), checks, runs_file: text(block, f::RUNS_FILE) }))
}

pub fn parse_criteria(v: &Value) -> Result<Vec<Criterion>, String> {
    let items = v.get(f::CRITERIA).and_then(Value::as_array).ok_or_else(|| format!("`{}` must be a list", f::CRITERIA))?;
    let mut out: Vec<Criterion> = Vec::new();
    for item in items {
        let id = need(item, f::CRITERION_ID)?;
        if out.iter().any(|c| c.id == id) {
            return Err(format!("`{}` {id} appears twice", f::CRITERION_ID));
        }
        out.push(Criterion {
            id,
            text: text(item, f::TEXT).unwrap_or_default(),
            required: item.get(f::REQUIRED).and_then(Value::as_bool).unwrap_or(true),
            scope: item.get(f::SCOPE).and_then(Value::as_array).map(|a| a.iter().filter_map(|s| s.as_str().map(str::to_string)).collect()).unwrap_or_default(),
            evidence_kind: text(item, f::EVIDENCE_KIND).unwrap_or_default(),
        });
    }
    Ok(out)
}

fn parse_evidence(v: &Value) -> Result<Vec<Evidence>, String> {
    let Some(items) = v.get(f::EVIDENCE) else { return Ok(Vec::new()) };
    let items = items.as_array().ok_or_else(|| format!("`{}` must be a list", f::EVIDENCE))?;
    items
        .iter()
        .map(|item| {
            Ok(Evidence {
                criterion_id: need(item, f::CRITERION_ID)?,
                evidence_ref: text(item, f::EVIDENCE_REF),
                executor: Executor::parse(&text(item, f::EXECUTOR).unwrap_or_default()),
                runs_file: text(item, f::RUNS_FILE),
            })
        })
        .collect()
}

fn parse_approval(a: &Value) -> Result<Approval, String> {
    let decision = match need(a, f::DECISION)?.as_str() {
        "approved" => Decision::Approved,
        "declined" => Decision::Declined,
        other => return Err(format!("`{}.{}` is `{other}`; it must be approved or declined", f::ACCEPTANCE, f::DECISION)),
    };
    let scope = a.get(f::SCOPE).filter(|s| s.is_object()).map(|s| Scope { goal_id: text(s, f::GOAL_ID), task_id: text(s, f::TASK_ID), revision: text(s, f::REVISION) });
    Ok(Approval {
        request_id: text(a, f::REQUEST_ID),
        actor: need(a, f::ACTOR)?,
        decision,
        scope,
        confirmation_ref: text(a, f::CONFIRMATION_REF),
        at: text(a, f::AT),
    })
}

impl Scope {
    pub fn matches(&self, other: &Scope) -> bool {
        self.goal_id.is_some()
            && self.task_id.is_some()
            && self.goal_id == other.goal_id
            && self.task_id == other.task_id
            && match (self.revision.as_deref(), other.revision.as_deref()) {
                (Some(a), Some(b)) => same_sha(a, b),
                _ => false,
            }
    }
}

pub fn same_sha(a: &str, b: &str) -> bool {
    let (a, b) = (a.trim().to_ascii_lowercase(), b.trim().to_ascii_lowercase());
    !a.is_empty() && a == b
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> Value {
        serde_json::json!({
            "schema": "bee-verify-request/1", "request_id": "r", "event_id": "e", "project": "p",
            "goal_id": "g", "task_id": "t", "profile": "code", "expected_revision": "abc",
            "criteria": [{"criterion_id": "a", "required": true, "evidence_kind": "test"}],
            "issued_at": "2026-12-18T10:00:00Z"
        })
    }

    #[test]
    fn verdict_request_parses_once_into_typed_fields() {
        let Parsed::Request(r) = parse(&base().to_string()) else { panic!("not a request") };
        assert_eq!(r.profile, Profile::Code);
        assert_eq!(r.criteria.len(), 1);
        assert!(r.criteria[0].required);
        assert!(r.approval.is_none());
    }

    #[test]
    fn verdict_request_unknown_major_is_not_parsed_further() {
        let mut v = base();
        v["schema"] = "bee-verify-request/2".into();
        match parse(&v.to_string()) {
            Parsed::UnknownSchema { request_id, event_id, .. } => {
                assert_eq!(request_id.as_deref(), Some("r"));
                assert_eq!(event_id.as_deref(), Some("e"));
            }
            other => panic!("{other:?}"),
        }
        v["schema"] = "bee-verify-request/1.3".into();
        assert!(matches!(parse(&v.to_string()), Parsed::Request(_)));
        v["schema"] = "bee-verify-request/10".into();
        assert!(matches!(parse(&v.to_string()), Parsed::UnknownSchema { .. }));
    }

    #[test]
    fn verdict_request_rejects_unknown_profile_and_bad_time() {
        let mut v = base();
        v["profile"] = "magic".into();
        assert!(matches!(parse(&v.to_string()), Parsed::Invalid(_)));
        let mut v = base();
        v["issued_at"] = "yesterday".into();
        assert!(matches!(parse(&v.to_string()), Parsed::Invalid(_)));
        assert!(matches!(parse("[]"), Parsed::Invalid(_)));
    }

    #[test]
    fn verdict_request_all_nine_profiles_parse() {
        for p in ["research", "audit", "plan", "code", "bug", "docs", "deploy", "maintenance", "investigation"] {
            assert_eq!(Profile::parse(p).unwrap().as_str(), p);
        }
        assert!(Profile::parse("other").is_none());
    }
}
