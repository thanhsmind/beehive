use super::policy::Refusal;
use super::request::{parse_ci, CiBlock, Profile};
use super::{fields as f, store};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};

pub(super) const PLAN_SCHEMA: &str = "bee-acceptance-plan/1";
pub(super) const PLAN_DIR: &str = "verdict-plans";

#[derive(Debug, Clone)]
pub(super) struct NonEmpty<T> {
    first: T,
    rest: Vec<T>,
}

impl<T> NonEmpty<T> {
    fn from_vec(items: Vec<T>) -> Option<NonEmpty<T>> {
        let mut items = items.into_iter();
        let first = items.next()?;
        Some(NonEmpty { first, rest: items.collect() })
    }

    pub fn iter(&self) -> impl Iterator<Item = &T> {
        std::iter::once(&self.first).chain(&self.rest)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Id(String);

impl Id {
    fn parse(text: &str) -> Option<Id> {
        let safe = !text.is_empty() && !text.starts_with('.') && text.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
        safe.then(|| Id(text.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone)]
pub(super) enum Proof {
    Cases(NonEmpty<String>),
    Artifact(Vec<String>),
}

impl Proof {
    pub fn cases(&self) -> Vec<&str> {
        match self {
            Proof::Cases(cases) => cases.iter().map(String::as_str).collect(),
            Proof::Artifact(cases) => cases.iter().map(String::as_str).collect(),
        }
    }
}

#[derive(Debug, Clone)]
pub(super) struct Criterion {
    pub id: String,
    pub text: String,
    pub required: bool,
    pub proof: Proof,
}

#[derive(Debug, Clone)]
pub(super) struct Journey {
    pub id: Id,
    pub command: String,
    pub covers: NonEmpty<String>,
    pub timeout_secs: std::num::NonZeroU64,
}

#[derive(Debug, Clone)]
pub(super) enum Testing {
    Journeys { journeys: NonEmpty<Journey>, harness: NonEmpty<String> },
    NotApplicable,
}

#[derive(Debug, Clone)]
pub(super) struct Plan {
    pub request_id: Id,
    pub project: String,
    pub goal_id: String,
    pub task_id: String,
    pub profile: Profile,
    pub feature: Option<String>,
    pub uat_required: bool,
    pub ci: Option<CiBlock>,
    pub criteria: NonEmpty<Criterion>,
    pub testing: Testing,
}

fn text(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
}

fn need(v: &Value, key: &str, at: &str, problems: &mut Vec<String>) -> String {
    text(v, key).unwrap_or_else(|| {
        problems.push(format!("{at}`{key}` is required and must be a non-empty string"));
        String::new()
    })
}

fn items<'a>(v: &'a Value, key: &str, at: &str, problems: &mut Vec<String>) -> &'a [Value] {
    match v.get(key) {
        None | Some(Value::Null) => &[],
        Some(Value::Array(a)) => a,
        Some(_) => {
            problems.push(format!("{at}`{key}` must be a list"));
            &[]
        }
    }
}

fn words(v: &Value, key: &str, at: &str, problems: &mut Vec<String>) -> Vec<String> {
    let mut out = Vec::new();
    for item in items(v, key, at, problems) {
        match item.as_str().map(str::trim).filter(|s| !s.is_empty()) {
            Some(word) => out.push(word.to_string()),
            None => problems.push(format!("{at}`{key}` holds only non-empty strings")),
        }
    }
    out
}

fn relative(path: &str) -> Option<String> {
    let mut parts = Vec::new();
    for part in Path::new(path).components() {
        match part {
            Component::Normal(p) => parts.push(p.to_str()?.to_string()),
            Component::CurDir => {}
            _ => return None,
        }
    }
    (!parts.is_empty() && parts[0] != ".git").then(|| parts.join("/"))
}

fn criterion(item: &Value, profile: Option<Profile>, seen_cases: &mut BTreeSet<String>, problems: &mut Vec<String>) -> Option<Criterion> {
    let id = need(item, f::CRITERION_ID, "a criterion: ", problems);
    let at = format!("criterion {id}: ");
    let expected = need(item, f::TEXT, &at, problems);
    if item.get(f::REQUIRED).is_some_and(|r| !r.is_boolean()) {
        problems.push(format!("{at}`required` must be true or false"));
    }
    let cases = words(item, "cases", &at, problems);
    for case in &cases {
        if !seen_cases.insert(case.clone()) {
            problems.push(format!("{at}case id `{case}` is not unique in the plan"));
        }
    }
    let kind = need(item, f::EVIDENCE_KIND, &at, problems);
    let proof = match kind.as_str() {
        "e2e" | "contract" => {
            if kind == "contract" {
                let reason = item.get("contract_reason").cloned().unwrap_or(Value::Null);
                for key in ["impact", "complexity", "stable_interface"] {
                    need(&reason, key, &format!("{at}contract_reason."), problems);
                }
            }
            match NonEmpty::from_vec(cases) {
                Some(cases) => Proof::Cases(cases),
                None => {
                    problems.push(format!("{at}an {kind} criterion needs at least one case"));
                    return None;
                }
            }
        }
        "artifact" => {
            let allowed = matches!(profile, Some(Profile::Docs | Profile::Research | Profile::Plan | Profile::Audit | Profile::Investigation));
            if profile.is_some() && !allowed {
                problems.push(format!("{at}`artifact` is legal only with profile docs, research, plan, audit or investigation"));
            }
            Proof::Artifact(cases)
        }
        "" => return None,
        other => {
            problems.push(format!("{at}evidence_kind `{other}` is refused; use e2e, contract or artifact"));
            return None;
        }
    };
    let required = item.get(f::REQUIRED).and_then(Value::as_bool).unwrap_or(true);
    Some(Criterion { id, text: expected, required, proof })
}

fn journey(item: &Value, criteria: &[String], problems: &mut Vec<String>) -> Option<Journey> {
    let raw = need(item, "id", "a journey: ", problems);
    let at = format!("journey {raw}: ");
    let id = Id::parse(&raw);
    if id.is_none() && !raw.is_empty() {
        problems.push(format!("{at}the id holds only letters, digits, `-`, `_` and `.`, and does not start with `.`"));
    }
    let command = need(item, "command", &at, problems);
    let covers = words(item, "covers", &at, problems);
    for name in &covers {
        if !criteria.contains(name) {
            problems.push(format!("{at}covers `{name}`, which is not a criterion of the plan"));
        }
    }
    let timeout_secs = item.get("timeout_secs").and_then(Value::as_u64).and_then(std::num::NonZeroU64::new);
    if timeout_secs.is_none() {
        problems.push(format!("{at}`timeout_secs` must be a whole number above 0"));
    }
    let covers = NonEmpty::from_vec(covers);
    if covers.is_none() {
        problems.push(format!("{at}`covers` names at least one criterion"));
    }
    Some(Journey { id: id?, command, covers: covers?, timeout_secs: timeout_secs? })
}

pub(super) fn parse(v: &Value) -> Result<Plan, Vec<String>> {
    let mut problems = Vec::new();
    let p = &mut problems;
    if v.get(f::SCHEMA).and_then(Value::as_str) != Some(PLAN_SCHEMA) {
        p.push(format!("`schema` must be `{PLAN_SCHEMA}`"));
    }
    let raw_id = need(v, f::REQUEST_ID, "", p);
    let request_id = Id::parse(&raw_id);
    if request_id.is_none() && !raw_id.is_empty() {
        p.push("`request_id` holds only letters, digits, `-`, `_` and `.`, and does not start with `.`".to_string());
    }
    let project = need(v, f::PROJECT, "", p);
    let goal_id = need(v, f::GOAL_ID, "", p);
    let task_id = need(v, f::TASK_ID, "", p);
    need(v, "goal", "", p);
    need(v, "author", "", p);
    let word = need(v, f::PROFILE, "", p);
    let profile = Profile::parse(&word);
    if profile.is_none() && !word.is_empty() {
        p.push(format!("`profile` `{word}` is not a known profile"));
    }
    if v.get("feature").is_some_and(|x| !x.is_null() && !x.is_string()) {
        p.push("`feature` must be a string".to_string());
    }
    if v.get("uat_required").is_some_and(|x| !x.is_null() && !x.is_boolean()) {
        p.push("`uat_required` must be true or false".to_string());
    }
    if v.get("rollout").is_some_and(|x| !x.is_null() && !x.is_object()) {
        p.push("`rollout` must be an object".to_string());
    }
    let ci = match parse_ci(v) {
        Ok(ci) => ci.map(|block| CiBlock { runs_file: None, ..block }),
        Err(why) => {
            p.push(why);
            None
        }
    };

    let mut seen_cases = BTreeSet::new();
    let mut ids: Vec<String> = Vec::new();
    let mut criteria = Vec::new();
    for item in items(v, f::CRITERIA, "", p) {
        let id = text(item, f::CRITERION_ID).unwrap_or_default();
        if !id.is_empty() && ids.contains(&id) {
            p.push(format!("criterion {id} appears twice"));
        }
        ids.push(id);
        criteria.extend(criterion(item, profile, &mut seen_cases, p));
    }
    if ids.is_empty() {
        p.push("`criteria` names at least one criterion".to_string());
    }

    let raw_journeys = items(v, "journeys", "", p);
    let mut journey_ids = BTreeSet::new();
    let mut journeys = Vec::new();
    for item in raw_journeys {
        if let Some(id) = text(item, "id")
            && !journey_ids.insert(id.clone())
        {
            p.push(format!("journey {id} appears twice"));
        }
        journeys.extend(journey(item, &ids, p));
    }
    for c in &criteria {
        let covered = journeys.iter().any(|j: &Journey| j.covers.iter().any(|name| *name == c.id));
        if matches!(c.proof, Proof::Cases(_)) && !covered {
            p.push(format!("criterion {}: no journey covers it", c.id));
        }
    }

    let mut harness = Vec::new();
    for path in words(v, "harness", "", p) {
        match relative(&path) {
            Some(path) => harness.push(path),
            None => p.push(format!("harness path `{path}` must be a relative path inside the project")),
        }
    }
    let no_reason = text(v, "e2e_not_applicable").is_none();
    let testing = if raw_journeys.is_empty() {
        if no_reason {
            p.push("a plan with no journey needs a non-empty `e2e_not_applicable`".to_string());
        }
        Some(Testing::NotApplicable)
    } else {
        if harness.is_empty() {
            p.push("a plan with a journey needs at least one `harness` path".to_string());
        }
        NonEmpty::from_vec(journeys).zip(NonEmpty::from_vec(harness)).map(|(journeys, harness)| Testing::Journeys { journeys, harness })
    };

    let feature = text(v, "feature");
    let uat_asked = v.get("uat_required").and_then(Value::as_bool);
    match (request_id, profile, NonEmpty::from_vec(criteria), testing) {
        (Some(request_id), Some(profile), Some(criteria), Some(testing)) if problems.is_empty() => {
            let uat_required = uat_asked.unwrap_or_else(|| profile.needs_human_acceptance());
            Ok(Plan { request_id, project, goal_id, task_id, profile, feature, uat_required, ci, criteria, testing })
        }
        _ => Err(problems),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct HarnessFile {
    pub path: String,
    pub sha256: String,
    pub executable: bool,
}

pub(super) fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path).is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn is_executable(_path: &Path) -> bool {
    false
}

fn walk(project: &Path, rel: &str, out: &mut Vec<(HarnessFile, Vec<u8>)>, depth: usize) -> Result<(), String> {
    let path = project.join(rel);
    let real = std::fs::canonicalize(&path).map_err(|_| format!("harness path `{rel}` does not exist"))?;
    if !real.starts_with(project) {
        return Err(format!("harness path `{rel}` leaves the project"));
    }
    if real.is_dir() {
        if depth > 32 {
            return Err(format!("harness path `{rel}` is nested too deeply"));
        }
        let entries = std::fs::read_dir(&real).map_err(|e| format!("cannot read harness folder `{rel}`: {e}"))?;
        for entry in entries {
            let name = entry.map_err(|e| format!("cannot read harness folder `{rel}`: {e}"))?.file_name();
            let name = name.to_str().ok_or_else(|| format!("harness folder `{rel}` holds a name that is not UTF-8"))?;
            walk(project, &format!("{rel}/{name}"), out, depth + 1)?;
        }
    } else {
        let bytes = std::fs::read(&real).map_err(|e| format!("cannot read harness file `{rel}`: {e}"))?;
        out.push((HarnessFile { path: rel.to_string(), sha256: digest(&bytes), executable: is_executable(&real) }, bytes));
    }
    Ok(())
}

fn collect(project: &Path, testing: &Testing) -> Result<Vec<(HarnessFile, Vec<u8>)>, Vec<String>> {
    let Testing::Journeys { harness, .. } = testing else { return Ok(Vec::new()) };
    let project = std::fs::canonicalize(project).map_err(|e| vec![format!("cannot read the project folder: {e}")])?;
    let mut out = Vec::new();
    let problems: Vec<String> = harness.iter().filter_map(|rel| walk(&project, rel, &mut out, 0).err()).collect();
    if !problems.is_empty() {
        return Err(problems);
    }
    out.sort_by(|a, b| a.0.path.cmp(&b.0.path));
    out.dedup_by(|a, b| a.0.path == b.0.path);
    Ok(out)
}

pub(super) struct Locked {
    pub plan: Plan,
    pub revision: u64,
    pub plan_sha256: String,
    pub harness: Vec<HarnessFile>,
    value: Value,
}

fn files_json(files: &[HarnessFile]) -> Vec<Value> {
    files.iter().map(|h| json!({"path": h.path, "sha256": h.sha256, "executable": h.executable})).collect()
}

fn file_from(row: &Value) -> Option<HarnessFile> {
    Some(HarnessFile { path: relative(row.get("path")?.as_str()?)?, sha256: row.get("sha256")?.as_str()?.to_string(), executable: row.get("executable")?.as_bool()? })
}

pub(super) fn latest(root: &Path, request_id: &str) -> Result<Option<Locked>, Refusal> {
    let row = store::events(root, request_id, "plan").into_iter().max_by_key(|r| r.get("criteria_revision").and_then(Value::as_u64));
    let Some(row) = row else { return Ok(None) };
    let broken = || Refusal::store(format!("the stored plan of {request_id} in .bee/{} cannot be read", store::EVENT_FILE));
    let value = row.get("plan").cloned().ok_or_else(broken)?;
    Ok(Some(Locked {
        plan: parse(&value).map_err(|_| broken())?,
        revision: row.get("criteria_revision").and_then(Value::as_u64).ok_or_else(broken)?,
        plan_sha256: row.get("plan_sha256").and_then(Value::as_str).ok_or_else(broken)?.to_string(),
        harness: row.get("harness").and_then(Value::as_array).ok_or_else(broken)?.iter().map(|h| file_from(h).ok_or_else(broken)).collect::<Result<_, _>>()?,
        value,
    }))
}

pub(super) fn copy_path(root: &Path, request_id: &str, revision: u64, rel: &str) -> PathBuf {
    root.join(".bee").join(PLAN_DIR).join(request_id).join(revision.to_string()).join(rel)
}

fn sorted(v: &Value) -> Value {
    match v {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            Value::Object(keys.into_iter().map(|k| (k.clone(), sorted(&map[k]))).collect())
        }
        Value::Array(a) => Value::Array(a.iter().map(sorted).collect()),
        other => other.clone(),
    }
}

pub(super) struct Approval {
    pub reason: String,
    pub approved_by: String,
}

pub(super) struct LockOutcome {
    pub request_id: String,
    pub revision: u64,
    pub plan_sha256: String,
    pub unchanged: bool,
}

pub(super) fn lock(root: &Path, project: &Path, raw: &str, approval: Option<Approval>) -> Result<LockOutcome, Refusal> {
    let invalid = |problems: Vec<String>| Refusal { kind: "invalid_plan", message: format!("the plan is invalid: {}", problems.join("; ")), problems };
    let value: Value = serde_json::from_str(raw).map_err(|e| invalid(vec![format!("the plan is not JSON: {e}")]))?;
    let plan = parse(&value).map_err(invalid)?;
    let files = collect(project, &plan.testing).map_err(invalid)?;
    let harness: Vec<HarnessFile> = files.iter().map(|(h, _)| h.clone()).collect();
    let request_id = plan.request_id.as_str().to_string();
    let _guard = store::lock_store(root).map_err(Refusal::store)?;
    let previous = latest(root, &request_id)?;
    if let Some(prev) = previous.as_ref().filter(|p| p.value == value && p.harness == harness) {
        return Ok(LockOutcome { request_id, revision: prev.revision, plan_sha256: prev.plan_sha256.clone(), unchanged: true });
    }
    if previous.is_some() && approval.is_none() {
        return Err(Refusal::new(
            "plan_change_needs_approval",
            format!("the locked plan of {request_id} differs; lock it again with --reason <text> and --approved-by <name>"),
        ));
    }
    let revision = previous.as_ref().map_or(1, |p| p.revision + 1);
    let plan_sha256 = digest(crate::jsjson::stringify(&sorted(&json!({"plan": value, "harness": files_json(&harness)}))).as_bytes());
    for (file, bytes) in &files {
        let target = copy_path(root, &request_id, revision, &file.path);
        let written = target.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(&target, bytes));
        written.map_err(|e| Refusal::store(format!("cannot store harness file `{}`: {e}", file.path)))?;
    }
    let approval = previous.and(approval);
    store::append_event(
        root,
        "plan",
        json!({
            (f::REQUEST_ID): request_id,
            "criteria_revision": revision,
            "plan_sha256": plan_sha256,
            "plan": value,
            "harness": files_json(&harness),
            (f::REASON): approval.as_ref().map(|a| a.reason.clone()),
            "approved_by": approval.as_ref().map(|a| a.approved_by.clone()),
        }),
    )
    .map_err(Refusal::store)?;
    Ok(LockOutcome { request_id, revision, plan_sha256, unchanged: false })
}
