#[cfg(unix)]
mod annotate;
#[cfg(unix)]
mod backend;
mod config;
#[cfg(unix)]
mod cursor;
#[cfg(unix)]
mod definition;
#[cfg(unix)]
mod impact;
mod lang;
#[cfg(unix)]
mod log;
mod model;
#[cfg(unix)]
mod overview;
mod paths;
#[cfg(unix)]
mod process;
#[cfg(unix)]
mod references;
#[cfg(unix)]
mod report;
#[cfg(unix)]
mod text;

pub(crate) use config::config_problems;
#[cfg(unix)]
pub(crate) use impact::{impact, Candidate};

use std::ffi::OsString;
#[cfg(unix)]
use std::io::Write;
use std::process::ExitCode;
use std::time::Instant;
#[cfg(unix)]
use config::Loaded;
#[cfg(unix)]
use model::{
    Answer, BackendId, Commits, Document, Gap, Mode, Op, Outcome, Reply, SERENA_COMMIT, SERENA_PIN, UNPROVEN, WORKSPACE_COMMIT,
    WORKSPACE_PIN,
};
#[cfg(unix)]
use lang::{Group, Pin};
#[cfg(unix)]
use config::{Programs, Refused};
#[cfg(unix)]
use model::Reason;
#[cfg(unix)]
use paths::{Content, RepoFile, Root};
#[cfg(unix)]
use backend::{Checker, Client, Reach};
#[cfg(unix)]
use cursor::Cursor;
#[cfg(unix)]
use serde_json::{json, Value};
#[cfg(unix)]
use std::path::{Path, PathBuf};
#[cfg(unix)]
use std::time::Duration;

const EXIT_USAGE: u8 = 2;

pub(crate) struct Hit {
    pub(crate) file: String,
    pub(crate) line: usize,
    pub(crate) text: String,
}

const AGENT_TEXT: &str = include_str!("agent.md");

pub(crate) const OFFER: &str = "offer, not a duty; ";

fn quote(word: &str) -> String {
    format!("'{}'", word.replace('\'', r"'\''"))
}

pub(crate) fn offers(root: &std::path::Path, entries: &[(&str, Option<&str>)]) -> Vec<String> {
    let loaded = config::load(root);
    if !cfg!(unix) || loaded.settings.mode != model::Mode::Auto {
        return Vec::new();
    }
    let available = |file: &str| {
        !file.chars().any(char::is_control)
            && root.join(file).is_file()
            && lang::Group::of(file).is_some_and(|group| reads(group) && loaded.programs(root, group).is_ok())
    };
    let mut lines: Vec<String> = Vec::new();
    for (file, symbol) in entries.iter().filter(|(file, _)| available(file)) {
        let command = match symbol {
            Some(symbol) => format!(".bee/bin/bee nav definition --file {} --symbol {}", quote(file), quote(symbol)),
            None => format!(".bee/bin/bee nav overview --file {}", quote(file)),
        };
        let offer = if lines.is_empty() { OFFER } else { "" };
        lines.push(format!("    - {offer}from the project root: {command}"));
    }
    lines
}

pub(crate) fn agent_text(root: &std::path::Path) -> Option<&'static str> {
    let loaded = config::load(root);
    let ready = |group: lang::Group| reads(group) && loaded.programs(root, group).is_ok();
    let usable = cfg!(unix) && loaded.settings.mode == model::Mode::Auto && lang::Group::ALL.into_iter().any(ready);
    usable.then(|| AGENT_TEXT.trim_end())
}

#[cfg(unix)]
fn reads(group: lang::Group) -> bool {
    group.spec().reader.is_some()
}

#[cfg(not(unix))]
fn reads(_: lang::Group) -> bool {
    false
}

pub(crate) fn hook_wanted(root: &std::path::Path) -> bool {
    config::load(root).settings.mode != model::Mode::Off
}

#[cfg(not(unix))]
pub(crate) fn hook_context(_: &std::path::Path, _: Vec<Hit>) -> Option<String> {
    None
}

#[cfg(unix)]
pub(crate) fn hook_context(cwd: &Path, hits: Vec<Hit>) -> Option<String> {
    let t0 = Instant::now();
    let root = Root::of(cwd).ok()?;
    let loaded = config::load(root.path());
    let mode = loaded.settings.mode;
    if mode == Mode::Off || !SUPPORTED_PLATFORM || backend::status(&root)["running"] != true {
        return None;
    }
    let mut rows = annotate::Rows::default();
    let mut commits = None;
    for group in backend::live(&root) {
        let Ok(programs) = loaded.programs(root.path(), group) else { continue };
        let spec = backend::Spec { root: &root, programs: &programs, settings: loaded.settings, reach: Reach::Attach, leave: None };
        let Ok(mut client) = Client::new(spec) else { continue };
        let places = annotate::confirmed(&mut client, cwd, &hits, rows.room());
        if places.is_empty() {
            continue;
        }
        match annotate::around(&mut client, places, &mut rows) {
            Ok(()) => commits = client.commits.as_ref().map(|held| BackendId::of(held, group)),
            Err(reason) => rows.refused = Some(reason),
        }
    }
    let (context, outcome) = rows.finish()?;
    let reply = Reply {
        op: Op::Annotate,
        mode,
        outcome,
        document: None,
        backend: commits,
        notes: Vec::new(),
        file: None,
        symbol: None,
        way_up: String::new(),
        search_tracked: false,
        elapsed_ms: t0.elapsed().as_millis() as u64,
    };
    log::append(&root, &reply, &log::Cost::default(), context.as_ref().map_or(0, String::len));
    context.filter(|_| mode == Mode::Auto)
}

struct Target {
    file: String,
    symbol: String,
    position: Option<(usize, usize)>,
    cursor: Option<String>,
}

enum Command {
    Capabilities { file: Option<String> },
    Overview { file: String, cursor: Option<String> },
    Definition(Target),
    References { target: Target, save: bool },
    Annotate,
    Status,
    Stop { all: bool },
    Report { since: Option<String> },
}

const VERBS: [&str; 8] = ["capabilities", "overview", "definition", "references", "annotate", "status", "stop", "report"];

fn parse(verb: &str, rest: &[OsString]) -> Option<(Command, bool)> {
    let (mut json, mut all, mut save) = (false, false, false);
    let (mut file, mut cursor, mut symbol, mut line, mut column, mut since) = (None, None, None, None, None, None);
    let mut rest = rest.iter().map(|w| w.to_str());
    let asks = matches!(verb, "definition" | "references");
    while let Some(word) = rest.next() {
        let slot = match word? {
            "--json" => {
                json = true;
                continue;
            }
            "--all" if verb == "stop" => {
                all = true;
                continue;
            }
            "--save" if verb == "references" => {
                save = true;
                continue;
            }
            "--file" if asks || matches!(verb, "capabilities" | "overview") => &mut file,
            "--cursor" if asks || verb == "overview" => &mut cursor,
            "--symbol" if asks => &mut symbol,
            "--line" if asks => &mut line,
            "--column" if asks => &mut column,
            "--since" if verb == "report" => &mut since,
            _ => return None,
        };
        let value = rest.next()??;
        if value.is_empty() || slot.replace(value.to_string()).is_some() {
            return None;
        }
    }
    let number = |text: String| text.parse::<usize>().ok().filter(|n| *n > 0);
    let position = match (line, column) {
        (None, None) => None,
        (Some(line), Some(column)) => Some((number(line)?, number(column)?)),
        _ => return None,
    };
    if since.as_deref().is_some_and(|t| chrono::DateTime::parse_from_rfc3339(t).is_err()) {
        return None;
    }
    let target = |file: Option<String>, symbol: Option<String>, cursor| {
        let symbol = symbol.filter(|s| s.split(['.', '/', ':']).any(|part| !part.is_empty()))?;
        Some(Target { file: file?, symbol, position, cursor })
    };
    let command = match verb {
        "capabilities" => Command::Capabilities { file },
        "overview" => Command::Overview { file: file?, cursor },
        "definition" => Command::Definition(target(file, symbol, cursor)?),
        "references" => Command::References { target: target(file, symbol, cursor)?, save },
        "annotate" => Command::Annotate,
        "status" => Command::Status,
        "stop" => Command::Stop { all },
        "report" => Command::Report { since },
        _ => return None,
    };
    Some((command, json))
}

pub fn try_native(args: &[OsString], t0: Instant) -> Option<ExitCode> {
    let [group, verb, rest @ ..] = args else { return None };
    if group != "nav" {
        return None;
    }
    let verb = verb.to_str().filter(|v| VERBS.contains(v))?;
    let Some((command, json)) = parse(verb, rest) else {
        let message = format!("bee nav {verb}: wrong or missing flags; see bee nav {verb} --help");
        if rest.iter().any(|w| w == "--json") {
            println!("{}", serde_json::json!({ "error": message }));
        } else {
            eprintln!("{message}");
        }
        return Some(ExitCode::from(EXIT_USAGE));
    };
    Some(serve(command, json, t0))
}

#[cfg(unix)]
const SUPPORTED_PLATFORM: bool = cfg!(any(target_os = "linux", target_os = "macos"));

#[cfg(unix)]
fn unread(group: Group, reply: &mut Reply) -> Reason {
    reply.notes.push(format!("bee nav does not answer {} questions yet", group.word()));
    Reason::Language
}

#[cfg(unix)]
struct Call {
    cwd: PathBuf,
    root: Result<Root, Reason>,
    loaded: Loaded,
    leave: Option<Instant>,
}

#[cfg(unix)]
impl Call {
    fn root(&self) -> Result<&Root, Reason> {
        self.root.as_ref().map_err(|reason| *reason)
    }

    fn file(&self, argument: &str) -> Result<(&Root, RepoFile), Reason> {
        let root = self.root()?;
        Ok((root, paths::question(root, &self.cwd, argument)?))
    }

    fn halt_when_off(&self) {
        if self.loaded.settings.mode == Mode::Off
            && !self.loaded.session_off
            && let Ok(root) = &self.root
        {
            backend::stop(Some(root));
        }
    }

    fn gate(&self) -> Result<(), Reason> {
        if self.loaded.settings.mode == Mode::Off {
            self.halt_when_off();
            return Err(Reason::ModeOff);
        }
        Ok(())
    }

    fn source_file(&self, argument: &str, reply: &mut Reply) -> Result<(&Root, Group, RepoFile, Content), Reason> {
        reply.file = self.root().ok().and_then(|root| paths::readable(root, &self.cwd, argument));
        self.gate()?;
        let (root, file) = self.file(argument)?;
        reply.file = Some(file.relative().to_string());
        if !SUPPORTED_PLATFORM {
            return Err(Reason::Platform);
        }
        let group = Group::of(file.relative()).ok_or(Reason::Language)?;
        if !reads(group) {
            return Err(unread(group, reply));
        }
        let content = file.read()?;
        reply.document = Some(Document { file: file.relative().to_string(), version: content.version() });
        Ok((root, group, file, content))
    }

    fn programs(&self, root: &Root, group: Group, reply: &mut Reply) -> Result<Programs, Reason> {
        let refused = |held: Refused, reply: &mut Reply| {
            reply.notes.extend(held.note(group));
            held.reason
        };
        let programs = self.loaded.programs(root.path(), group).map_err(|held| refused(held, reply))?;
        if self.leave.is_some_and(|at| Instant::now() >= at) {
            return Err(Reason::Busy);
        }
        for key in group.spec().keys {
            let Pin::Printed(pin) = key.pin else { continue };
            let limit = Duration::from_secs(self.loaded.settings.start_secs);
            let checker = Checker::new(root, &programs, limit)?;
            let path = programs.own.iter().find(|(name, _)| *name == key.name).map(|(_, path)| path);
            if path.and_then(|path| checker.printed(path, key.asks)).as_deref() != Some(pin) {
                return Err(refused(Refused { reason: Reason::BackendVersion, key: Some(key.name) }, reply));
            }
        }
        Ok(programs)
    }

    fn run<T>(
        &self,
        (root, group, reach): (&Root, Group, Reach),
        reply: &mut Reply,
        cost: &mut log::Cost,
        work: impl FnOnce(&mut Client) -> Result<T, Reason>,
    ) -> Result<T, Reason> {
        let programs = self.programs(root, group, reply)?;
        reply.backend = Some(BackendId::of(&Commits::default(), group));
        let mut client = Client::new(backend::Spec { root, programs: &programs, settings: self.loaded.settings, reach, leave: self.leave })?;
        let result = work(&mut client).and_then(|value| client.unchanged().map(|()| value));
        client.settle(result.as_ref().err().copied());
        cost.started |= client.started;
        cost.resident_mb += client.resident_mb;
        if let Some(commits) = &client.commits {
            reply.backend = Some(BackendId::of(commits, group));
            if !commits.proven() && !reply.notes.iter().any(|note| note == UNPROVEN) {
                reply.notes.push(UNPROVEN.to_string());
            }
        }
        reply.notes.append(&mut client.notes);
        result
    }

    fn overview(&self, argument: &str, cursor: Option<&str>, reply: &mut Reply, cost: &mut log::Cost) -> Result<Answer, Reason> {
        let (root, group, file, content) = self.source_file(argument, reply)?;
        let version = content.version();
        let page = Cursor::of(Op::Overview, &[file.relative()], cursor)?;
        let name = file.relative().to_string();
        self.run((root, group, Reach::Start), reply, cost, |client| {
            client.hold(&name, content);
            let outline = client.outlines(std::slice::from_ref(&name))?.remove(&name).ok_or(Reason::BackendFailed)?;
            let mut answer = overview::answer(outline, page, client.spec.settings.page_bytes, &version)?;
            if client.config_limit {
                answer.gaps.insert(model::Gap::ConfigLimit);
            }
            Ok(answer)
        })
    }

    fn symbol(
        &self,
        target: &Target,
        op: Op,
        save: bool,
        reply: &mut Reply,
        cost: &mut log::Cost,
    ) -> Result<Answer, Reason> {
        reply.symbol = Some(target.symbol.clone());
        let (root, group, file, content) = self.source_file(&target.file, reply)?;
        let ask = definition::Question { file: file.relative(), symbol: &target.symbol, position: target.position };
        let parts = ask.parts();
        let page = Cursor::of(op, &parts.each_ref().map(String::as_str), target.cursor.as_deref())?;
        let saving = (save && self.loaded.settings.mode == Mode::Auto)
            .then(|| references::Saving { session: crate::session_identity::env_session_id(), document: json!(reply.document) });
        let answer = self.run((root, group, Reach::Start), reply, cost, |client| {
            client.hold(ask.file, content);
            match op {
                Op::References => references::answer(client, &ask, &page, saving.as_ref()),
                _ => {
                    let mut answer = definition::answer(client, &ask, &page)?;
                    if client.config_limit {
                        answer.gaps.insert(model::Gap::ConfigLimit);
                    }
                    Ok(answer)
                }
            }
        })?;
        cost.groups = answer.data["groups"].as_array().map_or(0, Vec::len);
        Ok(answer)
    }

    fn annotate(&self, reply: &mut Reply, cost: &mut log::Cost) -> Result<Answer, Reason> {
        self.gate()?;
        let root = self.root()?;
        if !SUPPORTED_PLATFORM {
            return Err(Reason::Platform);
        }
        let (bytes, closed) = paths::input(annotate::INPUT_LIMIT, paths::INPUT_SILENCE);
        if !closed {
            reply.notes.push("stdin stayed open without input; only the lines read so far were used".to_string());
        }
        let input = annotate::Input::parse(&String::from_utf8_lossy(&bytes));
        let mut plan = annotate::Plan::of(root, &self.cwd, input, closed, self.loaded.settings.max_open);
        let mut groups = plan.groups();
        if groups.is_empty() {
            let ready = |group: &Group| reads(*group) && self.loaded.programs(root.path(), *group).is_ok();
            groups.push(Group::ALL.into_iter().find(ready).unwrap_or_default());
        }
        let live = backend::live(root);
        let alone = groups.len() == 1;
        let mut outlines = std::collections::BTreeMap::new();
        for group in groups {
            let starts = group == Group::Script;
            if !reads(group) || !(starts || live.contains(&group)) {
                reply.notes.push(format!("{}: no backend runs, and annotate starts none", group.word()));
                plan.gaps.insert(Gap::NotLoaded);
                continue;
            }
            let reach = if starts { Reach::Start } else { Reach::Attach };
            let files = plan.files(group);
            match self.run((root, group, reach), reply, cost, |client| annotate::outlines(client, &files)) {
                Ok(found) => outlines.extend(found),
                Err(reason) if alone => return Err(reason),
                Err(reason) => {
                    reply.notes.push(format!("{}: {}", group.word(), reason.word()));
                    plan.gaps.insert(Gap::NotLoaded);
                }
            }
        }
        Ok(plan.answer(&outlines))
    }

    fn capabilities(&self, argument: Option<&str>, reply: &mut Reply) -> Result<Answer, Reason> {
        let settings = self.loaded.settings;
        let root = self.root()?;
        let file = argument.map(|a| self.file(a).map(|(_, f)| f)).transpose()?;
        let limit = Duration::from_secs(settings.start_secs);
        let python = self.loaded.path("python");
        let mut programs: Vec<Value> = Vec::new();
        let mut packages_ok = false;
        let mut commits = Commits::default();
        let mut python_checked = false;
        let mut languages = Vec::new();
        let mut reasons = std::collections::BTreeMap::new();
        for group in Group::ALL {
            let spec = group.spec();
            let held: Vec<_> = spec.keys.iter().filter_map(|key| Some((key, self.loaded.path(key.name)?))).collect();
            let trusted = held.iter().filter(|(key, path)| config::program_problem(key, path, root.path()).is_none());
            let partial = Programs {
                group,
                python: python.clone().unwrap_or_default(),
                own: trusted.map(|(key, path)| (key.name, path.clone())).collect(),
            };
            let checker = (!held.is_empty() || python.is_some()).then(|| Checker::new(root, &partial, limit)).transpose()?;
            if !python_checked
                && let (Some(path), Some(checker)) = (&python, &checker)
            {
                python_checked = true;
                let mut version = None;
                if config::program_problem(&config::PYTHON_KEY, path, root.path()).is_none() {
                    let found = checker.python_versions(path);
                    for (package, pin, commit) in
                        [("serena-agent", SERENA_PIN, SERENA_COMMIT), ("swelsp-workspace", WORKSPACE_PIN, WORKSPACE_COMMIT)]
                    {
                        let version = found.as_ref().and_then(|v| v[package].as_str()).map(str::to_string);
                        let seen = found.as_ref().and_then(|v| v["commits"][package].as_str()).map(str::to_string);
                        let ok = version.as_deref() == Some(pin) && seen.as_deref().is_none_or(|seen| seen == commit);
                        programs.push(json!({"name": package, "path": path, "version": version, "commit": seen, "ok": ok}));
                    }
                    commits = found.as_ref().map(|v| Commits::of(&v["commits"])).unwrap_or_default();
                    packages_ok = programs.iter().all(|p| p["ok"] == true);
                    version = found.and_then(|v| v["python"].as_str().map(str::to_string));
                }
                programs.push(json!({"name": "python", "path": path, "version": version, "ok": version.is_some()}));
            }
            let mut versions_ok = true;
            for (key, path) in &held {
                if let Some(row) = programs.iter().find(|row| row["name"] == key.name) {
                    versions_ok &= row["ok"] == true;
                    continue;
                }
                let trusted = config::program_problem(key, path, root.path()).is_none();
                let version = checker.as_ref().filter(|_| trusted).and_then(|checker| match key.pin {
                    Pin::Package(_) | Pin::Beside(_) => config::package_version(&key.pin, path),
                    Pin::Printed(_) => checker.printed(path, key.asks),
                    Pin::Any => checker.output(path, key.asks).and_then(|out| out.lines().next().map(str::to_string)),
                });
                let ok = match key.pin {
                    Pin::Package(pin) | Pin::Beside(pin) | Pin::Printed(pin) => version.as_deref() == Some(pin),
                    Pin::Any => version.is_some(),
                };
                versions_ok &= ok;
                programs.push(json!({"name": key.name, "path": path, "version": version, "ok": ok}));
            }
            let missing = self.loaded.absent(group);
            let reason = match self.loaded.programs(root.path(), group) {
                Err(refused) => {
                    reply.notes.extend(refused.note(group));
                    Some(refused.reason)
                }
                Ok(_) if !packages_ok || !versions_ok => Some(Reason::BackendVersion),
                Ok(_) if !reads(group) => Some(unread(group, reply)),
                Ok(_) => None,
            };
            reasons.insert(group, reason);
            for (id, ends) in spec.languages {
                languages.push(json!({
                    "id": id, "extensions": ends, "available": reason.is_none(),
                    "reason": reason.map(Reason::word), "missing": missing,
                }));
            }
        }
        let available = reasons.iter().find(|(_, reason)| reason.is_none()).map(|(group, _)| *group);
        if let Some(group) = available {
            reply.backend = Some(BackendId::of(&commits, group));
            if !commits.proven() {
                reply.notes.push(UNPROVEN.to_string());
            }
        }
        let asked = match &file {
            Some(file) => Group::of(file.relative()).map_or(Some(Reason::Language), |group| reasons[&group]),
            None if available.is_some() => None,
            None => reasons[&Group::Script],
        };
        let absent = if settings.mode == Mode::Off {
            Some(Reason::ModeOff)
        } else if !SUPPORTED_PLATFORM {
            Some(Reason::Platform)
        } else if asked.is_some() {
            asked
        } else if settings.mode == Mode::Shadow {
            Some(Reason::Shadow)
        } else {
            None
        };
        let operations: Vec<Value> = VERBS
            .iter()
            .map(|op| {
                let queries = matches!(*op, "overview" | "definition" | "references" | "annotate");
                let reason = if queries { absent } else { None };
                json!({"op": op, "supported": reason.is_none(), "reason": reason.map(Reason::word)})
            })
            .collect();
        let running = backend::status(root)["running"].clone();
        Ok(Answer::complete(json!({"languages": languages, "operations": operations, "programs": programs, "running": running})))
    }
}

#[cfg(unix)]
fn serve(command: Command, as_json: bool, t0: Instant) -> ExitCode {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let root = Root::of(&cwd);
    let loaded = config::load(root.as_ref().map_or(cwd.as_path(), |root| root.path()));
    let op = match &command {
        Command::Capabilities { .. } => Op::Capabilities,
        Command::Overview { .. } => Op::Overview,
        Command::Definition(_) => Op::Definition,
        Command::References { .. } => Op::References,
        Command::Annotate => Op::Annotate,
        Command::Report { .. } => Op::Report,
        Command::Status => Op::Status,
        Command::Stop { .. } => Op::Stop,
    };
    let mut reply = Reply {
        op,
        mode: loaded.settings.mode,
        outcome: Outcome::Refused(Reason::BackendFailed),
        document: None,
        backend: None,
        notes: loaded.notes.clone(),
        file: None,
        symbol: None,
        way_up: root.as_ref().map_or_else(|_| String::new(), |root| paths::way_up(root, &cwd)),
        search_tracked: false,
        elapsed_ms: 0,
    };
    let call = Call { cwd, root, loaded, leave: None };
    let mut cost = log::Cost::default();
    let result = match command {
        Command::Capabilities { file } => call.capabilities(file.as_deref(), &mut reply),
        Command::Overview { file, cursor } => call.overview(&file, cursor.as_deref(), &mut reply, &mut cost),
        Command::Definition(target) => call.symbol(&target, Op::Definition, false, &mut reply, &mut cost),
        Command::References { target, save } => call.symbol(&target, Op::References, save, &mut reply, &mut cost),
        Command::Annotate => call.annotate(&mut reply, &mut cost),
        Command::Report { since } => call.root().and_then(|root| report::answer(root, since.as_deref())),
        Command::Status => call.root().map(|root| Answer::complete(backend::status(root))),
        Command::Stop { all } => match (&call.root, all) {
            (_, true) => Ok(Answer::complete(json!({"stopped": backend::stop(None)}))),
            (Ok(root), false) => Ok(Answer::complete(json!({"stopped": backend::stop(Some(root))}))),
            (Err(reason), false) => Err(*reason),
        },
    };
    reply.outcome = match result {
        Ok(answer) => Outcome::Answered(answer),
        Err(reason) => Outcome::Refused(reason),
    };
    reply.search_tracked = reply.needs_fallback()
        && call.root().ok().zip(reply.sought()).is_some_and(|(root, name)| root.tracked_but_ignored_holds(name));
    reply.elapsed_ms = t0.elapsed().as_millis() as u64;
    let shadowable = !matches!(reply.reason(), Some(Reason::OutsideRoot | Reason::NotListed | Reason::NoGit));
    if reply.mode == Mode::Shadow && reply.op.queries() && shadowable {
        let real = Reply {
            outcome: std::mem::replace(&mut reply.outcome, Outcome::Refused(Reason::Shadow)),
            document: None,
            backend: None,
            notes: Vec::new(),
            file: None,
            symbol: None,
            way_up: String::new(),
            search_tracked: false,
            ..reply
        };
        cost.shadowed = Some(Box::new(real));
    }
    let output = if as_json { reply.json().to_string() } else { reply.text() };
    let _ = writeln!(std::io::stdout(), "{output}");
    if let Ok(root) = &call.root {
        log::append(root, &reply, &cost, output.len() + 1);
    }
    ExitCode::from(reply.state().exit())
}

#[cfg(not(unix))]
fn serve(_: Command, json: bool, _: Instant) -> ExitCode {
    let reason = model::Reason::Platform;
    if json {
        println!("{}", serde_json::json!({"schema": model::SCHEMA, "status": reason.state().word(), "reason": reason.word()}));
    } else {
        println!("nav {} {}", reason.state().word(), reason.word());
    }
    ExitCode::from(reason.state().exit())
}
