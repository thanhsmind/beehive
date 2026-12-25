use crate::audit;
use crate::fsutil::append_jsonl;
use crate::hooks::write_guard::{glob_match, glob_tokens};
use crate::jsjson;
use crate::roots::{resolve_store_root_worktree, RootsWt};
use crate::verbs::record_timing;
use crate::verbs::reservations::{keys_known, now_iso, parse_flags, pseudo_uuid_v4, FlagV, Flags};
use crate::verbs::test_impact::is_code_path;
use crate::verbs::worktree::run_git;
use chrono::DateTime;
use serde_json::{json, Map, Value};
use std::collections::BTreeSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

const STORE_FILE: &str = "deep-verify.jsonl";
const CONFIG_PATH: &str = ".bee/config.json";
const AUDIT_KIND: &str = "deep-verify";
const SCHEMA: &str = "bee-deep-verify/1";
const EXIT_REFUSED: u8 = 1;
const EXIT_UNREADABLE: u8 = 2;
const RANGE_RISK: &str = "bee deep-verify range --risk";
const START_AGAIN: &str = "bee deep-verify start --again --reason <text>";

#[derive(Debug, Clone, PartialEq, Eq)]
struct Sha(String);

impl Sha {
    fn parse(raw: &str) -> Option<Sha> {
        let raw = raw.trim();
        (matches!(raw.len(), 40 | 64) && raw.bytes().all(|b| b.is_ascii_hexdigit()))
            .then(|| Sha(raw.to_ascii_lowercase()))
    }

    fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Scope {
    All,
    Risk,
}

impl Scope {
    fn parse(raw: &str) -> Option<Scope> {
        match raw {
            "all" => Some(Scope::All),
            "risk" => Some(Scope::Risk),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Scope::All => "all",
            Scope::Risk => "risk",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    Clean,
    Filed,
    Blocked,
}

impl Outcome {
    fn parse(raw: &str) -> Option<Outcome> {
        match raw {
            "clean" => Some(Outcome::Clean),
            "filed" => Some(Outcome::Filed),
            "blocked" => Some(Outcome::Blocked),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Outcome::Clean => "clean",
            Outcome::Filed => "filed",
            Outcome::Blocked => "blocked",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Run {
    from: Sha,
    to: Sha,
    scope: Scope,
    outcome: Outcome,
    faults: u64,
    serious: u64,
    actor: String,
    report: Option<String>,
}

impl Run {
    fn check_counts(&self) -> Result<(), String> {
        if self.serious > self.faults {
            return Err(format!("--serious {} is above --faults {}", self.serious, self.faults));
        }
        if self.outcome == Outcome::Clean && self.faults > 0 {
            return Err(format!("--outcome clean needs --faults 0, not {}", self.faults));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Body {
    Start { sha: Sha, risk: Sha, again: bool },
    Run(Run),
    Void { target: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Row {
    id: String,
    ts: String,
    body: Body,
}

fn parse_row(value: &Value) -> Option<Row> {
    let text = |key: &str| value.get(key).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());
    let sha = |key: &str| text(key).and_then(Sha::parse);
    let count = |key: &str| value.get(key).and_then(Value::as_u64);
    let id = text("id")?.to_string();
    let ts = text("ts")?.to_string();
    let body = match text("type")? {
        "start" => Body::Start {
            sha: sha("sha")?,
            risk: sha("risk_sha")?,
            again: value.get("again").and_then(Value::as_bool)?,
        },
        "run" => {
            let run = Run {
                from: sha("from")?,
                to: sha("to")?,
                scope: Scope::parse(text("scope")?)?,
                outcome: Outcome::parse(text("outcome")?)?,
                faults: count("faults")?,
                serious: count("serious")?,
                actor: text("actor")?.to_string(),
                report: text("report").map(str::to_string),
            };
            run.check_counts().ok()?;
            Body::Run(run)
        }
        "void" => Body::Void { target: text("target")?.to_string() },
        _ => return None,
    };
    Some(Row { id, ts, body })
}

fn row_json(row: &Row, reason: Option<&str>) -> Value {
    let mut map = Map::new();
    map.insert("id".into(), json!(row.id));
    map.insert("ts".into(), json!(row.ts));
    match &row.body {
        Body::Start { sha, risk, again } => {
            map.insert("type".into(), json!("start"));
            map.insert("sha".into(), json!(sha.as_str()));
            map.insert("risk_sha".into(), json!(risk.as_str()));
            map.insert("again".into(), json!(again));
        }
        Body::Run(run) => {
            map.insert("type".into(), json!("run"));
            map.insert("from".into(), json!(run.from.as_str()));
            map.insert("to".into(), json!(run.to.as_str()));
            map.insert("scope".into(), json!(run.scope.name()));
            map.insert("outcome".into(), json!(run.outcome.name()));
            map.insert("faults".into(), json!(run.faults));
            map.insert("serious".into(), json!(run.serious));
            map.insert("actor".into(), json!(run.actor));
            if let Some(report) = &run.report {
                map.insert("report".into(), json!(report));
            }
        }
        Body::Void { target } => {
            map.insert("type".into(), json!("void"));
            map.insert("target".into(), json!(target));
        }
    }
    if let Some(reason) = reason {
        map.insert("reason".into(), json!(reason));
    }
    Value::Object(map)
}

#[derive(Debug, Default)]
struct Store {
    rows: Vec<Row>,
    damage: Option<String>,
}

fn store_path(main: &Path) -> PathBuf {
    main.join(".bee").join(STORE_FILE)
}

fn voided(rows: &[Row]) -> BTreeSet<&str> {
    rows.iter()
        .filter_map(|r| match &r.body {
            Body::Void { target } => Some(target.as_str()),
            _ => None,
        })
        .collect()
}

fn parse_store(text: &str) -> Store {
    let mut rows = Vec::new();
    let mut bad: Vec<(usize, usize)> = Vec::new();
    for (line, raw) in text.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()) {
        match serde_json::from_str::<Value>(raw.trim()).ok().as_ref().and_then(parse_row) {
            Some(row) => rows.push(row),
            None => bad.push((rows.len(), line + 1)),
        }
    }
    let gone = voided(&rows);
    let cut = rows
        .iter()
        .rposition(|r| matches!(r.body, Body::Start { again: true, .. }) && !gone.contains(r.id.as_str()));
    let lines: Vec<String> = bad
        .iter()
        .filter(|(before, _)| cut.is_none_or(|c| *before > c))
        .map(|(_, line)| line.to_string())
        .collect();
    let damage = (!lines.is_empty())
        .then(|| format!(".bee/{STORE_FILE} has malformed row(s) at line {}", lines.join(", ")));
    Store { rows, damage }
}

fn load(main: &Path) -> Store {
    match std::fs::read(store_path(main)) {
        Ok(bytes) => parse_store(&String::from_utf8_lossy(&bytes)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Store::default(),
        Err(e) => Store { rows: Vec::new(), damage: Some(format!("cannot read .bee/{STORE_FILE}: {e}")) },
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Marks {
    schedule: Sha,
    risk: Sha,
}

fn fold(rows: &[Row], ancestor: &dyn Fn(&Sha, &Sha) -> bool) -> Option<Marks> {
    let gone = voided(rows);
    let mut seen = BTreeSet::new();
    let mut marks: Option<Marks> = None;
    for row in rows {
        if gone.contains(row.id.as_str()) || !seen.insert(row.id.as_str()) {
            continue;
        }
        match &row.body {
            Body::Start { sha, risk, again } => match &mut marks {
                None => marks = Some(Marks { schedule: sha.clone(), risk: risk.clone() }),
                Some(m) if *again => {
                    m.schedule = sha.clone();
                    if !ancestor(&m.risk, risk) {
                        m.risk = risk.clone();
                    }
                }
                Some(_) => {}
            },
            Body::Run(run) => {
                if let Some(m) = &mut marks {
                    apply_run(m, run, ancestor);
                }
            }
            Body::Void { .. } => {}
        }
    }
    marks
}

fn apply_run(marks: &mut Marks, run: &Run, ancestor: &dyn Fn(&Sha, &Sha) -> bool) {
    if run.outcome == Outcome::Blocked {
        return;
    }
    let covers = |mark: &Sha| ancestor(&run.from, mark) && ancestor(mark, &run.to);
    if run.scope == Scope::All && covers(&marks.schedule) {
        marks.schedule = run.to.clone();
    }
    if run.serious == 0 {
        if covers(&marks.risk) {
            marks.risk = run.to.clone();
        }
    } else if run.from != marks.risk && ancestor(&run.from, &marks.risk) {
        marks.risk = run.from.clone();
    }
}

fn git_out(root: &Path, args: &[&str]) -> Option<String> {
    let out = run_git(root, args);
    (out.status == Some(0)).then_some(out.stdout?)
}

fn resolve_commit(root: &Path, rev: &str) -> Option<Sha> {
    let spec = format!("{rev}^{{commit}}");
    git_out(root, &["rev-parse", "--verify", "--quiet", "--end-of-options", &spec]).and_then(|s| Sha::parse(&s))
}

fn main_head(main: &Path) -> Option<Sha> {
    ["refs/heads/main", "refs/heads/master", "HEAD"].iter().find_map(|rev| resolve_commit(main, rev))
}

fn is_ancestor(root: &Path, a: &Sha, b: &Sha) -> bool {
    a == b || run_git(root, &["merge-base", "--is-ancestor", a.as_str(), b.as_str()]).status == Some(0)
}

fn marks_of(main: &Path, store: &Store) -> Option<Marks> {
    fold(&store.rows, &|a, b| is_ancestor(main, a, b))
}

fn newest_release_tag(main: &Path, start: &Sha) -> Option<Sha> {
    let list = git_out(main, &["tag", "--merged", start.as_str(), "--sort=-creatordate", "--list", "v*"])?;
    resolve_commit(main, &format!("refs/tags/{}", list.lines().next()?.trim()))
}

fn changed_paths(root: &Path, from: &Sha, to: &Sha) -> Option<Vec<String>> {
    let out = git_out(
        root,
        &["diff", "--no-renames", "--no-relative", "--name-only", "-z", from.as_str(), to.as_str(), "--"],
    )?;
    Some(out.split('\0').filter(|p| !p.is_empty()).map(str::to_string).collect())
}

fn risk_globs_of(config: &Value) -> impl Iterator<Item = String> + '_ {
    config
        .get("deep_verify")
        .and_then(|b| b.get("risk_paths"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_string)
}

fn risk_paths_fault(config: &Value) -> Option<String> {
    let value = config.get("deep_verify")?.get("risk_paths")?;
    let listed = value.is_null() || value.as_array().is_some_and(|l| l.iter().all(Value::is_string));
    (!listed).then(|| {
        format!(
            "config deep_verify.risk_paths is {value}, not a list of strings such as [\"<glob>\"]; fix it in {CONFIG_PATH}"
        )
    })
}

fn risk_paths_faults(main: &Path, head: Option<&Sha>) -> Vec<String> {
    let mut configs = vec![crate::state::read_config_value(main)];
    configs.extend(head.map(|sha| committed_config(main, sha)));
    let faults: BTreeSet<String> = configs.iter().filter_map(risk_paths_fault).collect();
    faults.into_iter().collect()
}

fn committed_config(root: &Path, sha: &Sha) -> Value {
    git_out(root, &["show", &format!("{}:{CONFIG_PATH}", sha.as_str())])
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or(Value::Null)
}

fn risk_globs(main: &Path, mark: Option<&Sha>, head: Option<&Sha>) -> Vec<String> {
    let mut configs = vec![crate::state::read_config_value(main)];
    configs.extend([mark, head].into_iter().flatten().map(|sha| committed_config(main, sha)));
    let globs: BTreeSet<String> = configs.iter().flat_map(risk_globs_of).collect();
    globs.into_iter().collect()
}

fn risky(paths: &[String], globs: &[String]) -> Vec<String> {
    let compiled: Vec<_> = globs.iter().map(|g| glob_tokens(g)).collect();
    paths
        .iter()
        .filter(|p| {
            let input: Vec<char> = p.chars().collect();
            compiled.iter().any(|tokens| glob_match(tokens, &input))
        })
        .cloned()
        .collect()
}

fn risk_paths_since(main: &Path, mark: &Sha, head: &Sha) -> Option<Vec<String>> {
    let changed = changed_paths(main, mark, head)?;
    Some(risky(&changed, &risk_globs(main, Some(mark), Some(head))))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ReleaseGate {
    AfterRelease,
    BeforeRelease,
}

impl ReleaseGate {
    fn from_config(config: &Value) -> (ReleaseGate, Option<String>) {
        match config.get("deep_verify").and_then(|b| b.get("release_gate")) {
            None | Some(Value::Null) => (ReleaseGate::AfterRelease, None),
            Some(Value::String(s)) if s == "after_release" => (ReleaseGate::AfterRelease, None),
            Some(Value::String(s)) if s == "before_release" => (ReleaseGate::BeforeRelease, None),
            Some(other) => (
                ReleaseGate::AfterRelease,
                Some(format!(
                    "config deep_verify.release_gate is {other}, not after_release or before_release; it reads as after_release"
                )),
            ),
        }
    }

    fn name(self) -> &'static str {
        match self {
            ReleaseGate::AfterRelease => "after_release",
            ReleaseGate::BeforeRelease => "before_release",
        }
    }
}

struct Reply {
    code: u8,
    json: Value,
    text: String,
}

impl Reply {
    fn ok(json: Value, text: String) -> Reply {
        Reply { code: 0, json, text }
    }
}

struct Places {
    main: PathBuf,
    work: PathBuf,
}

fn append_row(main: &Path, row: &Row, reason: Option<&str>) -> Result<(), String> {
    let path = store_path(main);
    let torn = std::fs::read(&path).is_ok_and(|b| b.last().is_some_and(|c| *c != b'\n'));
    let written = if torn {
        std::fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .and_then(|mut f| std::io::Write::write_all(&mut f, b"\n"))
    } else {
        Ok(())
    };
    written
        .and_then(|()| append_jsonl(&path, &row_json(row, reason)))
        .map_err(|e| format!("cannot write .bee/{STORE_FILE}: {e}"))
}

fn new_row(body: Body) -> Row {
    Row { id: pseudo_uuid_v4(), ts: now_iso(), body }
}

fn audit_row(main: &Path, note: &str) -> Result<(), String> {
    audit::append(main, AUDIT_KIND, AUDIT_KIND, None, note, AUDIT_KIND, None)
        .map(|_| ())
        .map_err(|e| format!("the store row is written but the audit row failed: {e}"))
}

fn marks_json(marks: Option<&Marks>) -> (Value, Value) {
    match marks {
        Some(m) => (json!(m.schedule.as_str()), json!(m.risk.as_str())),
        None => (Value::Null, Value::Null),
    }
}

fn marks_text(marks: Option<&Marks>) -> String {
    match marks {
        Some(m) => format!("schedule mark {}, risk mark {}", m.schedule.as_str(), m.risk.as_str()),
        None => "no baseline".to_string(),
    }
}

fn text_flag<'a>(flags: &'a Flags, name: &str) -> Option<&'a str> {
    match flags.get(name) {
        Some(FlagV::S(s)) if !s.trim().is_empty() => Some(s.trim()),
        _ => None,
    }
}

fn required<'a>(flags: &'a Flags, name: &str) -> Result<&'a str, String> {
    text_flag(flags, name).ok_or_else(|| format!("--{name} is required"))
}

fn start(places: &Places, again: bool, flags: &Flags) -> Result<Reply, String> {
    let main = &places.main;
    let reason = text_flag(flags, "reason");
    if again && reason.is_none() {
        return Err("--again needs --reason <text>".to_string());
    }
    let store = load(main);
    let before = marks_of(main, &store);
    if !again {
        if let Some(marks) = &before {
            let (schedule, risk) = marks_json(Some(marks));
            return Ok(Reply::ok(
                json!({"schema": SCHEMA, "written": false, "schedule": schedule, "risk": risk}),
                format!("the baseline exists, nothing changed: {}", marks_text(Some(marks))),
            ));
        }
        if let Some(damage) = &store.damage {
            return Err(format!("{damage}, so a new baseline could skip commits. Next: {START_AGAIN}"));
        }
    }
    let head = main_head(main).ok_or("main has no commit")?;
    let risk = newest_release_tag(main, &head).unwrap_or_else(|| head.clone());
    let row = new_row(Body::Start { sha: head, risk, again });
    append_row(main, &row, reason)?;
    let after = marks_of(main, &load(main));
    if again {
        audit_row(main, &format!("start --again: {} ({})", reason.unwrap_or_default(), marks_text(after.as_ref())))?;
    }
    let (schedule, risk) = marks_json(after.as_ref());
    Ok(Reply::ok(
        json!({"schema": SCHEMA, "written": true, "id": row.id, "schedule": schedule, "risk": risk}),
        format!("baseline written: {}", marks_text(after.as_ref())),
    ))
}

fn range(places: &Places, risk_only: bool) -> Result<Reply, String> {
    let main = &places.main;
    let store = load(main);
    let marks = marks_of(main, &store).ok_or_else(|| match &store.damage {
        Some(damage) => format!("{damage}, and no baseline reads. Next: {START_AGAIN}"),
        None => "no baseline. Next: bee deep-verify start".to_string(),
    })?;
    let from = if risk_only { &marks.risk } else { &marks.schedule };
    let to = main_head(main).ok_or("main has no commit")?;
    if !is_ancestor(main, from, &to) {
        return Err(format!("the mark {} is not on main. Next: {START_AGAIN}", from.as_str()));
    }
    let span = format!("{}..{}", from.as_str(), to.as_str());
    let log = git_out(main, &["log", "--format=%H %s", &span, "--"]).ok_or("git log failed")?;
    let commits: Vec<&str> = log.lines().collect();
    let risk_first = risk_paths_since(main, &marks.risk, &to).ok_or("git diff from the risk mark failed")?;
    let files: Vec<String> = if risk_only {
        risk_first.clone()
    } else {
        changed_paths(main, from, &to).ok_or("git diff failed")?.into_iter().filter(|p| is_code_path(p)).collect()
    };
    let mut text = vec![format!("from {}", from.as_str()), format!("to {}", to.as_str())];
    let mut section = |title: &str, lines: &mut dyn Iterator<Item = &str>| {
        let lines: Vec<String> = lines.map(|l| format!("  {l}")).collect();
        text.push(format!("{title} ({})", lines.len()));
        text.extend(lines);
    };
    section("commits", &mut commits.iter().copied());
    section(if risk_only { "risk files" } else { "code files" }, &mut files.iter().map(String::as_str));
    section("risk_first", &mut risk_first.iter().map(String::as_str));
    let mut warnings: Vec<String> = store.damage.iter().cloned().collect();
    warnings.extend(risk_paths_faults(main, Some(&to)));
    text.extend(warnings.iter().map(|w| format!("warning: {w}")));
    let commit_rows: Vec<Value> = commits
        .iter()
        .map(|line| {
            let (sha, subject) = line.split_once(' ').unwrap_or((line, ""));
            json!({"sha": sha, "subject": subject})
        })
        .collect();
    Ok(Reply::ok(
        json!({
            "schema": SCHEMA,
            "risk_only": risk_only,
            "from": from.as_str(),
            "to": to.as_str(),
            "commits": commit_rows,
            "files": files,
            "risk_first": risk_first,
            "warnings": warnings,
        }),
        text.join("\n"),
    ))
}

fn run_from_flags(flags: &Flags) -> Result<Run, String> {
    let sha = |name: &str| {
        let raw = required(flags, name)?;
        Sha::parse(raw).ok_or_else(|| format!("--{name} {raw} is not a full commit sha"))
    };
    let count = |name: &str| {
        let raw = required(flags, name)?;
        raw.parse::<u64>().map_err(|_| format!("--{name} {raw} is not a whole number of 0 or more"))
    };
    let scope = required(flags, "scope")?;
    let outcome = required(flags, "outcome")?;
    let run = Run {
        from: sha("from")?,
        to: sha("to")?,
        scope: Scope::parse(scope).ok_or_else(|| format!("--scope {scope} must be all or risk"))?,
        outcome: Outcome::parse(outcome).ok_or_else(|| format!("--outcome {outcome} must be clean, filed or blocked"))?,
        faults: count("faults")?,
        serious: count("serious")?,
        actor: required(flags, "actor")?.to_string(),
        report: text_flag(flags, "report").map(str::to_string),
    };
    run.check_counts()?;
    Ok(run)
}

fn reachable(main: &Path, sha: &Sha, head: &Sha) -> bool {
    resolve_commit(main, sha.as_str()).as_ref() == Some(sha)
        && (is_ancestor(main, sha, head)
            || git_out(main, &["for-each-ref", "--count=1", "--contains", sha.as_str()]).is_some_and(|s| !s.trim().is_empty()))
}

fn record(places: &Places, cwd: &Path, flags: &Flags) -> Result<Reply, String> {
    let main = &places.main;
    let run = run_from_flags(flags)?;
    let head = main_head(main).ok_or("main has no commit")?;
    for (name, sha) in [("from", &run.from), ("to", &run.to)] {
        if !reachable(main, sha, &head) {
            return Err(format!("--{name} {} is not a reachable commit", sha.as_str()));
        }
    }
    if !is_ancestor(main, &run.to, &head) {
        return Err(format!("--to {} is not on main", run.to.as_str()));
    }
    if !is_ancestor(main, &run.from, &run.to) {
        return Err(format!(
            "--from {} is not an ancestor of --to {}: --from is the older commit and --to the newer one",
            run.from.as_str(),
            run.to.as_str()
        ));
    }
    if run.outcome != Outcome::Blocked {
        let report = run.report.as_deref().ok_or_else(|| format!("--outcome {} needs --report <path>", run.outcome.name()))?;
        if !cwd.join(report).is_file() && !main.join(report).is_file() {
            return Err(format!("the report file {report} does not exist"));
        }
    }
    let note = format!(
        "{} run of {} {}..{}: faults {}, serious {}, by {}",
        run.outcome.name(),
        run.scope.name(),
        run.from.as_str(),
        run.to.as_str(),
        run.faults,
        run.serious,
        run.actor
    );
    let row = new_row(Body::Run(run));
    append_row(main, &row, None)?;
    audit_row(main, &format!("{note} (row {})", row.id))?;
    let after = marks_of(main, &load(main));
    let (schedule, risk) = marks_json(after.as_ref());
    Ok(Reply::ok(
        json!({"schema": SCHEMA, "id": row.id, "schedule": schedule, "risk": risk}),
        format!("recorded row {}: {}", row.id, marks_text(after.as_ref())),
    ))
}

fn void(places: &Places, flags: &Flags) -> Result<Reply, String> {
    let main = &places.main;
    let id = required(flags, "id")?;
    let reason = required(flags, "reason")?;
    let store = load(main);
    if !store.rows.iter().any(|r| r.id == id && !matches!(r.body, Body::Void { .. })) {
        return Err(format!("no start or run row has the id {id}"));
    }
    let changed = !voided(&store.rows).contains(id);
    if changed {
        append_row(main, &new_row(Body::Void { target: id.to_string() }), Some(reason))?;
        audit_row(main, &format!("void row {id}: {reason}"))?;
    }
    let after = marks_of(main, &load(main));
    let (schedule, risk) = marks_json(after.as_ref());
    let head = if changed { "voided" } else { "already void, nothing changed:" };
    Ok(Reply::ok(
        json!({"schema": SCHEMA, "voided": id, "changed": changed, "schedule": schedule, "risk": risk}),
        format!("{head} row {id}: {}", marks_text(after.as_ref())),
    ))
}

fn check(places: &Places, flags: &Flags) -> Result<Reply, String> {
    let main = &places.main;
    let (gate, gate_warning) = ReleaseGate::from_config(&crate::state::read_config_value(main));
    let store = load(main);
    let mut unreadable: Vec<String> = store.damage.iter().cloned().collect();
    let mark = match marks_of(main, &store) {
        Some(marks) => Some(marks.risk),
        None => match text_flag(flags, "base") {
            Some(base) => {
                let found = resolve_commit(main, base);
                if found.is_none() {
                    unreadable.push(format!("--base {base} is not a commit"));
                }
                found
            }
            None => {
                unreadable.push("there is no baseline and no --base".to_string());
                None
            }
        },
    };
    let head = resolve_commit(&places.work, "HEAD");
    let mut paths = Vec::new();
    if let Some(mark) = &mark {
        match head.as_ref().and_then(|head| risk_paths_since(main, mark, head)) {
            Some(found) => paths = found,
            None => unreadable.push(format!("the range from {} to HEAD cannot be read", mark.as_str())),
        }
    }
    let faults = risk_paths_faults(main, head.as_ref());
    let from = mark.as_ref().map(Sha::as_str);
    let to = head.as_ref().map(Sha::as_str);
    let blocking = gate == ReleaseGate::BeforeRelease;
    let (verdict, code) = match (blocking, unreadable.is_empty() && faults.is_empty(), paths.is_empty()) {
        (true, false, _) => ("unreadable", EXIT_UNREADABLE),
        (true, true, false) => ("refuse", EXIT_REFUSED),
        (false, false, _) | (false, true, false) => ("warn", 0),
        (_, true, true) => ("pass", 0),
    };
    let level = if blocking { "refused" } else { "warning" };
    let mut text: Vec<String> = gate_warning.iter().map(|w| format!("bee deep-verify check: warning: {w}")).collect();
    text.extend(unreadable.iter().chain(&faults).map(|why| format!("bee deep-verify check: {level}: {why}")));
    let span = format!("{}..{}", from.unwrap_or("unknown"), to.unwrap_or("unknown"));
    if !paths.is_empty() {
        text.push(format!(
            "bee deep-verify check: {level}: {} risky path(s) changed after the risk mark with no deep run, range {span}:",
            paths.len()
        ));
        text.extend(paths.iter().map(|p| format!("  {p}")));
        if !blocking {
            text.push("A later deep run takes these paths first.".to_string());
        }
    }
    let next = match (paths.is_empty(), unreadable.is_empty()) {
        (false, _) => Some(format!("{RANGE_RISK}, run the bee-deep-verify skill, then bee deep-verify record --scope risk")),
        (true, false) => Some(format!("bee deep-verify start, or {START_AGAIN}")),
        (true, true) if !faults.is_empty() => Some(format!("fix deep_verify.risk_paths in {CONFIG_PATH}")),
        (true, true) => None,
    };
    match &next {
        Some(next) => text.push(format!("Next: {next}")),
        None => text.push(format!("bee deep-verify check: no risky path waits for a deep run, range {span}")),
    }
    let mut warnings: Vec<&String> = gate_warning.iter().collect();
    warnings.extend(unreadable.iter().chain(&faults));
    Ok(Reply {
        code,
        json: json!({
            "schema": SCHEMA,
            "gate": gate.name(),
            "verdict": verdict,
            "from": from,
            "to": to,
            "count": paths.len(),
            "paths": paths,
            "warnings": warnings,
            "next": next,
        }),
        text: text.join("\n"),
    })
}

pub(crate) struct LastFinished {
    pub(crate) at: String,
    pub(crate) outcome: &'static str,
    pub(crate) note: String,
}

pub(crate) struct Upkeep {
    pub(crate) enabled: bool,
    pub(crate) cadence_hours: u64,
    pub(crate) last: Option<LastFinished>,
    pub(crate) debt: Vec<(&'static str, String)>,
}

fn upkeep_warnings(config: &Value, mut warnings: Vec<String>) -> Vec<String> {
    let field = |name: &str| config.get("deep_verify").and_then(|b| b.get(name)).filter(|v| !v.is_null());
    if let Some(value) = field("enabled").filter(|v| !v.is_boolean()) {
        warnings.push(format!("config deep_verify.enabled is {value}, not true or false; it reads as false"));
    }
    if let Some(value) = field("cadence_hours").filter(|v| !v.as_u64().is_some_and(|n| (1..=720).contains(&n))) {
        warnings.push(format!(
            "config deep_verify.cadence_hours is {value}, not a whole number from 1 to 720; it reads as 24"
        ));
    }
    warnings
}

pub(crate) fn upkeep(root: &Path) -> Upkeep {
    let main = match resolve_store_root_worktree(root) {
        RootsWt::Go(r) => r.main_root(),
        _ => root.to_path_buf(),
    };
    let config = crate::state::read_config_value(&main);
    for warning in upkeep_warnings(&config, risk_paths_faults(&main, main_head(&main).as_ref())) {
        eprintln!("bee upkeep due: warning: {warning}");
    }
    let block = config.get("deep_verify");
    let field = |name: &str| block.and_then(|b| b.get(name));
    let enabled = field("enabled").and_then(Value::as_bool).unwrap_or(false);
    let cadence_hours =
        field("cadence_hours").and_then(Value::as_u64).filter(|n| (1..=720).contains(n)).unwrap_or(24);
    if !enabled {
        return Upkeep { enabled, cadence_hours, last: None, debt: Vec::new() };
    }
    let store = load(&main);
    let last = last_finished_all(&store.rows, &|a, b| is_ancestor(&main, a, b));
    Upkeep { enabled, cadence_hours, last, debt: debt(&main, &store) }
}

fn last_finished_all(rows: &[Row], ancestor: &dyn Fn(&Sha, &Sha) -> bool) -> Option<LastFinished> {
    let gone = voided(rows);
    let mut finished: Vec<_> = rows
        .iter()
        .filter(|r| !gone.contains(r.id.as_str()))
        .filter_map(|r| match &r.body {
            Body::Run(run) if run.scope == Scope::All && run.outcome != Outcome::Blocked => {
                Some((DateTime::parse_from_rfc3339(&r.ts).ok()?, r, run))
            }
            _ => None,
        })
        .collect();
    finished.sort_by_key(|(at, _, _)| *at);
    finished
        .into_iter()
        .rev()
        .find(|(_, _, run)| run.from != run.to && ancestor(&run.from, &run.to))
        .map(|(_, row, run)| LastFinished {
            at: row.ts.clone(),
            outcome: run.outcome.name(),
            note: format!(
                "{} run to {}: faults {}, serious {}, by {}",
                run.outcome.name(),
                run.to.as_str(),
                run.faults,
                run.serious,
                run.actor
            ),
        })
}

fn debt(main: &Path, store: &Store) -> Vec<(&'static str, String)> {
    let Some(marks) = marks_of(main, store) else {
        return vec![("never_started", "no baseline; run bee deep-verify start".to_string())];
    };
    let Some(head) = main_head(main) else { return Vec::new() };
    let lost = |name: &str| format!("the range from the {name} mark cannot be read; run {START_AGAIN}");
    let mut debt = Vec::new();
    let span = format!("{}..{}", marks.schedule.as_str(), head.as_str());
    let log = is_ancestor(main, &marks.schedule, &head)
        .then(|| git_out(main, &["log", "--no-renames", "--no-relative", "--name-only", "-z", "--format=%x01", &span, "--"]))
        .flatten();
    match log {
        Some(log) => {
            let commits = log
                .split('\u{1}')
                .filter(|chunk| chunk.split(['\0', '\n']).any(|p| !p.is_empty() && is_code_path(p)))
                .count();
            if commits > 0 {
                debt.push(("unverified_commits", format!("{commits} code commit(s) after the schedule mark")));
            }
        }
        None => debt.push(("unverified_commits", lost("schedule"))),
    }
    match risk_paths_since(main, &marks.risk, &head) {
        Some(paths) if paths.is_empty() => {}
        Some(paths) => debt.push(("unverified_risk", format!("{} risky path(s) after the risk mark", paths.len()))),
        None => debt.push(("unverified_risk", lost("risk"))),
    }
    debt
}

fn run_verb(verb: &str, places: &Places, cwd: &Path, toks: &[&str]) -> Option<(Result<Reply, String>, bool)> {
    let switch = match verb {
        "start" => Some("--again"),
        "range" => Some("--risk"),
        _ => None,
    };
    let on = switch.is_some_and(|s| toks.contains(&s));
    let rest: Vec<&str> = toks.iter().copied().filter(|t| Some(*t) != switch).collect();
    let (flags, json) = parse_flags(&rest)?;
    let known: &[&str] = match verb {
        "start" => &["reason"],
        "range" => &[],
        "record" => &["from", "to", "scope", "outcome", "faults", "serious", "actor", "report"],
        "void" => &["id", "reason"],
        "check" => &["base"],
        _ => return None,
    };
    if !keys_known(&flags, known) {
        return None;
    }
    let reply = match verb {
        "start" => start(places, on, &flags),
        "range" => range(places, on),
        "record" => record(places, cwd, &flags),
        "void" => void(places, &flags),
        _ => check(places, &flags),
    };
    Some((reply, json))
}

pub fn try_native(args: &[OsString], t0: Instant) -> Option<ExitCode> {
    if args.first()?.to_str()? != "deep-verify" {
        return None;
    }
    let verb = args.get(1)?.to_str()?;
    if !["start", "range", "record", "void", "check"].contains(&verb) {
        return None;
    }
    let toks: Vec<&str> = args[2..].iter().map(|a| a.to_str()).collect::<Option<Vec<_>>>()?;
    if toks.contains(&"--help") {
        return None;
    }
    let cmd = format!("deep-verify {verb}");
    let cwd = std::env::current_dir().ok()?;
    let places = match resolve_store_root_worktree(&cwd) {
        RootsWt::Go(r) => Places { main: r.main_root(), work: r.work_root.clone() },
        RootsWt::Unsupported(why) => {
            return Some(crate::verbs::emit_unsupported_root(&cwd, &cmd, toks.contains(&"--json"), t0, &why));
        }
        RootsWt::None => {
            return Some(crate::verbs::emit_no_root_error(&cwd, &cmd, toks.contains(&"--json"), t0));
        }
    };
    let (reply, json) = run_verb(verb, &places, &cwd, &toks)?;
    let ok = reply.is_ok();
    let code = match reply {
        Ok(reply) => {
            if json {
                println!("{}", jsjson::stringify_pretty(&reply.json));
            } else {
                println!("{}", reply.text);
            }
            ExitCode::from(reply.code)
        }
        Err(why) => {
            let message = format!("bee {cmd}: {why}");
            if json {
                println!("{}", jsjson::stringify(&json!({"error": message})));
            } else {
                eprintln!("{message}");
            }
            crate::errors::note_refusal(&message);
            ExitCode::FAILURE
        }
    };
    if !matches!(verb, "range" | "check") {
        record_timing(&places.main, &cmd, t0, ok);
    }
    Some(code)
}
