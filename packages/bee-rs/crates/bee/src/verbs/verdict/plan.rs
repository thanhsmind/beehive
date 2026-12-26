use super::policy::Refusal;
use super::request::{parse_ci, CiBlock, Profile};
use super::{fields as f, runner, scope, store};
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
    pub fn from_vec(items: Vec<T>) -> Option<NonEmpty<T>> {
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
    pub fn parse(text: &str) -> Option<Id> {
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
    pub read_back: bool,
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
    pub scope: Vec<scope::Item>,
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
    if item.get(f::READ_BACK).is_some_and(|r| !r.is_boolean()) {
        problems.push(format!("{at}`read_back` must be true or false"));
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
    let read_back = item.get(f::READ_BACK).and_then(Value::as_bool).unwrap_or(false);
    Some(Criterion { id, text: expected, required, read_back, proof })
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

    let cases_of = |only_required: bool| criteria.iter().filter(|c| c.required || !only_required).flat_map(|c| c.proof.cases()).map(str::to_string).collect::<BTreeSet<_>>();
    let scope = scope::parse(v, &scope::PlanCases { all: &cases_of(false), required: &cases_of(true) }, p);

    let feature = text(v, "feature");
    let uat_asked = v.get("uat_required").and_then(Value::as_bool);
    match (request_id, profile, NonEmpty::from_vec(criteria), testing) {
        (Some(request_id), Some(profile), Some(criteria), Some(testing)) if problems.is_empty() => {
            let uat_required = uat_asked.unwrap_or_else(|| profile.needs_human_acceptance());
            Ok(Plan { request_id, project, goal_id, task_id, profile, feature, uat_required, ci, criteria, testing, scope })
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

pub(crate) fn digest(bytes: &[u8]) -> String {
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
    pub base: Option<String>,
    pub mapped: BTreeSet<String>,
    pub history_from: u64,
    value: Value,
}

fn files_json(files: &[HarnessFile]) -> Vec<Value> {
    files.iter().map(|h| json!({"path": h.path, "sha256": h.sha256, "executable": h.executable})).collect()
}

fn file_from(row: &Value) -> Option<HarnessFile> {
    Some(HarnessFile { path: relative(row.get("path")?.as_str()?)?, sha256: row.get("sha256")?.as_str()?.to_string(), executable: row.get("executable")?.as_bool()? })
}

pub(super) fn latest(root: &Path, request_id: &str) -> Result<Option<Locked>, Refusal> {
    let rows = store::events(root, request_id, "plan");
    let history_from = rows.iter().filter(|r| r.get(WIDENED) != Some(&Value::Bool(true))).filter_map(|r| r.get("criteria_revision").and_then(Value::as_u64)).max().unwrap_or(1);
    let row = rows.into_iter().max_by_key(|r| r.get("criteria_revision").and_then(Value::as_u64));
    let Some(row) = row else { return Ok(None) };
    let broken = || Refusal::store(format!("the stored plan of {request_id} in .bee/{} cannot be read", store::EVENT_FILE));
    let value = row.get("plan").cloned().ok_or_else(broken)?;
    Ok(Some(Locked {
        plan: parse(&value).map_err(|_| broken())?,
        revision: row.get("criteria_revision").and_then(Value::as_u64).ok_or_else(broken)?,
        plan_sha256: row.get("plan_sha256").and_then(Value::as_str).ok_or_else(broken)?.to_string(),
        harness: row.get("harness").and_then(Value::as_array).ok_or_else(broken)?.iter().map(|h| file_from(h).ok_or_else(broken)).collect::<Result<_, _>>()?,
        base: row.get(BASE).and_then(Value::as_str).map(str::to_string),
        mapped: row.get(MAPPED).and_then(Value::as_array).into_iter().flatten().filter_map(|n| n.as_str().map(str::to_string)).collect(),
        history_from,
        value,
    }))
}

const WIDENED: &str = "widened";
const BASE: &str = "base";
const MAPPED: &str = "mapped";

impl Testing {
    pub fn harness_paths(&self) -> Vec<String> {
        match self {
            Testing::Journeys { harness, .. } => harness.iter().cloned().collect(),
            Testing::NotApplicable => Vec::new(),
        }
    }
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

fn base_of(root: &Path, project: &Path, plan: &Plan, previous: Option<&Locked>, asked: Option<&str>) -> Result<Option<String>, Refusal> {
    let request_id = plan.request_id.as_str();
    let held = previous.and_then(|p| p.base.clone());
    let head = || runner::rev_parse(project, "HEAD^{commit}");
    if let Some(asked) = asked {
        if let Some(held) = held {
            return Err(Refusal::new("base_exists", format!("the plan of {request_id} already compares from {held}; lock it without --base")));
        }
        return runner::Commit::resolve(project, asked).map(|commit| Some(commit.as_str().to_string()));
    }
    if previous.is_none() {
        return Ok(head());
    }
    if held.is_some() || plan.scope.is_empty() {
        return Ok(held);
    }
    if store::events(root, request_id, "submit").is_empty() {
        return Ok(head());
    }
    Err(Refusal::new("scope_needs_base", format!("a build of {request_id} was already submitted; lock the scope with --base <commit>, --reason <text> and --approved-by <name>; the name is recorded as a claim and is no approval")))
}

fn unread_artifact_proof(plan: &Plan) -> Vec<String> {
    let mut problems = Vec::new();
    for c in plan.criteria.iter().filter(|c| matches!(c.proof, Proof::Artifact(_))) {
        let covered = match &plan.testing {
            Testing::Journeys { journeys, .. } => journeys.iter().any(|j| j.covers.iter().any(|id| *id == c.id)),
            Testing::NotApplicable => false,
        };
        let asked = [(c.read_back, "asks for `read_back`"), (covered, "is covered by a journey")];
        problems.extend(asked.into_iter().filter(|(asked, _)| *asked).map(|(_, what)| {
            format!("criterion {}: an `artifact` criterion {what}, and no run is read for it; give it evidence_kind contract or e2e, or remove that", c.id)
        }));
    }
    problems
}

pub(super) fn lock(root: &Path, project: &Path, raw: &str, approval: Option<Approval>, asked_base: Option<&str>) -> Result<LockOutcome, Refusal> {
    let invalid = |problems: Vec<String>| Refusal { kind: "invalid_plan", message: format!("the plan is invalid: {}", problems.join("; ")), problems };
    let value: Value = serde_json::from_str(raw).map_err(|e| invalid(vec![format!("the plan is not JSON: {e}")]))?;
    let plan = parse(&value).map_err(invalid)?;
    let files = collect(project, &plan.testing).map_err(invalid)?;
    let harness: Vec<HarnessFile> = files.iter().map(|(h, _)| h.clone()).collect();
    let request_id = plan.request_id.as_str().to_string();
    let _guard = store::lock_store(root).map_err(Refusal::store)?;
    let previous = latest(root, &request_id)?;
    if let Some(prev) = previous.as_ref().filter(|p| asked_base.is_none() && p.value == value && p.harness == harness) {
        return Ok(LockOutcome { request_id, revision: prev.revision, plan_sha256: prev.plan_sha256.clone(), unchanged: true });
    }
    if plan.profile.needs_human_acceptance() && matches!(plan.testing, Testing::Journeys { .. }) && plan.scope.is_empty() {
        return Err(invalid(vec![format!("a {} plan with a journey needs `scope`", plan.profile.as_str())]));
    }
    let unread = unread_artifact_proof(&plan);
    if !unread.is_empty() {
        return Err(invalid(unread));
    }
    let mapped = scope::check_pages(project, &plan.scope).map_err(invalid)?;
    let base = base_of(root, project, &plan, previous.as_ref(), asked_base)?;
    let widened = previous.as_ref().is_some_and(|prev| {
        scope::only_adds(
            scope::Side { plan: &prev.value, harness: &prev.plan.testing.harness_paths(), files: &prev.harness },
            scope::Side { plan: &value, harness: &plan.testing.harness_paths(), files: &harness },
            &plan.scope,
            |path| base.as_deref().is_none_or(|base| scope::exists_at(project, base, path)),
        )
    });
    let needs_approval = asked_base.is_some() || (previous.is_some() && !widened);
    if needs_approval && approval.is_none() {
        return Err(Refusal::new(
            "plan_change_needs_approval",
            format!("the locked plan of {request_id} differs; lock it again with --reason <text> and --approved-by <name>; the name is recorded as a claim and is no approval"),
        ));
    }
    let revision = previous.as_ref().map_or(1, |p| p.revision + 1);
    let plan_sha256 = digest(crate::jsjson::stringify(&sorted(&json!({"plan": value, "harness": files_json(&harness)}))).as_bytes());
    for (file, bytes) in &files {
        let target = copy_path(root, &request_id, revision, &file.path);
        let written = target.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(&target, bytes));
        written.map_err(|e| Refusal::store(format!("cannot store harness file `{}`: {e}", file.path)))?;
    }
    let approval = approval.filter(|_| previous.is_some() || asked_base.is_some());
    store::append_event(
        root,
        "plan",
        json!({
            (f::REQUEST_ID): request_id,
            "criteria_revision": revision,
            "plan_sha256": plan_sha256,
            "plan": value,
            "harness": files_json(&harness),
            (WIDENED): widened,
            (BASE): base,
            (MAPPED): mapped,
            (f::REASON): approval.as_ref().map(|a| a.reason.clone()),
            "approved_by": approval.as_ref().map(|a| a.approved_by.clone()),
        }),
    )
    .map_err(Refusal::store)?;
    Ok(LockOutcome { request_id, revision, plan_sha256, unchanged: false })
}
