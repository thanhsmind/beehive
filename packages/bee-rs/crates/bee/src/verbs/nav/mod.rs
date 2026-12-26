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

use std::ffi::OsString;
#[cfg(unix)]
use std::io::Write;
use std::process::ExitCode;
use std::time::Instant;
#[cfg(unix)]
use config::Loaded;
#[cfg(unix)]
use model::{
    Answer, BackendId, Commits, Document, Mode, Op, Outcome, Reply, SERENA_COMMIT, SERENA_PIN, SERVER_PIN, TYPESCRIPT_PIN, UNPROVEN,
    WORKSPACE_COMMIT, WORKSPACE_PIN,
};
#[cfg(unix)]
use model::Reason;
#[cfg(unix)]
use paths::{Content, RepoFile, Root};
#[cfg(unix)]
use backend::{Client, Reach};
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

pub(crate) fn agent_text(root: &std::path::Path) -> Option<&'static str> {
    let loaded = config::load(root);
    let usable = cfg!(unix) && loaded.settings.mode == model::Mode::Auto && loaded.programs(root).is_ok();
    usable.then(|| AGENT_TEXT.trim_end())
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
    let root = Root::of(cwd)?;
    let loaded = config::load(root.path());
    let mode = loaded.settings.mode;
    if mode == Mode::Off || !SUPPORTED_PLATFORM || backend::status(&root)["running"] != true {
        return None;
    }
    let programs = loaded.programs(root.path()).ok()?;
    let spec = backend::Spec { root: &root, programs: &programs, settings: loaded.settings, reach: Reach::Attach };
    let mut client = Client::new(spec);
    let places = annotate::confirmed(&mut client, cwd, hits);
    if places.is_empty() {
        return None;
    }
    let (context, outcome) = match annotate::around(&mut client, places) {
        Ok((context, answer)) => (context, Outcome::Answered(answer)),
        Err(reason) => (None, Outcome::Refused(reason)),
    };
    let reply = Reply {
        op: Op::Annotate,
        mode,
        outcome,
        document: None,
        backend: client.commits.as_ref().map(BackendId::of),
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
const LANGUAGES: [(&str, &[&str]); 2] = [("typescript", &["ts", "tsx", "mts", "cts"]), ("javascript", &["js", "jsx", "mjs", "cjs"])];
#[cfg(unix)]
const SUPPORTED_PLATFORM: bool = cfg!(any(target_os = "linux", target_os = "macos"));

#[cfg(unix)]
fn language(file: &str) -> bool {
    let ending = Path::new(file).extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase);
    ending.is_some_and(|e| LANGUAGES.iter().any(|(_, list)| list.contains(&e.as_str())))
}

#[cfg(unix)]
struct Call {
    cwd: PathBuf,
    root: Option<Root>,
    loaded: Loaded,
}

#[cfg(unix)]
impl Call {
    fn file(&self, argument: &str) -> Result<(&Root, RepoFile), Reason> {
        let root = self.root.as_ref().ok_or(Reason::NoGit)?;
        Ok((root, paths::question(root, &self.cwd, argument)?))
    }

    fn halt_when_off(&self) {
        if self.loaded.settings.mode == Mode::Off
            && !self.loaded.session_off
            && let Some(root) = &self.root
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

    fn source_file(&self, argument: &str, reply: &mut Reply) -> Result<(&Root, RepoFile, Content), Reason> {
        reply.file = self.root.as_ref().and_then(|root| paths::readable(root, &self.cwd, argument));
        self.gate()?;
        let (root, file) = self.file(argument)?;
        reply.file = Some(file.relative().to_string());
        if !SUPPORTED_PLATFORM {
            return Err(Reason::Platform);
        }
        if !language(file.relative()) {
            return Err(Reason::Language);
        }
        let content = file.read()?;
        reply.document = Some(Document { file: file.relative().to_string(), version: content.version() });
        Ok((root, file, content))
    }

    fn run<T>(
        &self,
        root: &Root,
        reply: &mut Reply,
        cost: &mut log::Cost,
        work: impl FnOnce(&mut Client) -> Result<T, Reason>,
    ) -> Result<T, Reason> {
        let programs = self.loaded.programs(root.path())?;
        reply.backend = Some(BackendId::of(&Commits::default()));
        let mut client = Client::new(backend::Spec { root, programs: &programs, settings: self.loaded.settings, reach: Reach::Start });
        let result = work(&mut client).and_then(|value| client.unchanged().map(|()| value));
        client.settle(result.as_ref().err().copied());
        cost.started = client.started;
        cost.resident_mb = client.resident_mb;
        if let Some(commits) = &client.commits {
            reply.backend = Some(BackendId::of(commits));
            if !commits.proven() {
                reply.notes.push(UNPROVEN.to_string());
            }
        }
        reply.notes.append(&mut client.notes);
        result
    }

    fn overview(&self, argument: &str, cursor: Option<&str>, reply: &mut Reply, cost: &mut log::Cost) -> Result<Answer, Reason> {
        let (root, file, content) = self.source_file(argument, reply)?;
        let version = content.version();
        let page = Cursor::of(Op::Overview, &[file.relative()], cursor)?;
        let name = file.relative().to_string();
        self.run(root, reply, cost, |client| {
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
        let (root, file, content) = self.source_file(&target.file, reply)?;
        let ask = definition::Question { file: file.relative(), symbol: &target.symbol, position: target.position };
        let parts = ask.parts();
        let page = Cursor::of(op, &parts.each_ref().map(String::as_str), target.cursor.as_deref())?;
        let saving = (save && self.loaded.settings.mode == Mode::Auto)
            .then(|| references::Saving { session: crate::session_identity::env_session_id() });
        let answer = self.run(root, reply, cost, |client| {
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
        let root = self.root.as_ref().ok_or(Reason::NoGit)?;
        if !SUPPORTED_PLATFORM {
            return Err(Reason::Platform);
        }
        let (bytes, closed) = paths::input(annotate::INPUT_LIMIT, paths::INPUT_SILENCE);
        if !closed {
            reply.notes.push("stdin stayed open without input; only the lines read so far were used".to_string());
        }
        let input = annotate::Input::parse(&String::from_utf8_lossy(&bytes));
        self.run(root, reply, cost, |client| annotate::answer(client, &self.cwd, input))
    }

    fn capabilities(&self, argument: Option<&str>, reply: &mut Reply) -> Result<Answer, Reason> {
        let settings = self.loaded.settings;
        self.halt_when_off();
        let root = self.root.as_ref().ok_or(Reason::NoGit)?;
        let file = argument.map(|a| self.file(a).map(|(_, f)| f)).transpose()?;
        let limit = Duration::from_secs(settings.start_secs);
        let ready = self.loaded.programs(root.path());
        let mut programs = Vec::new();
        let mut packages_ok = false;
        let mut commits = Commits::default();
        if let Ok(declared) = self.loaded.declared() {
            for (name, path) in declared.named() {
                let problem = config::program_problem(path, root.path());
                let version = match (name, problem) {
                    (_, Some(_)) => None,
                    ("python", None) => {
                        let found = backend::python_versions(path, limit);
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
                        found.and_then(|v| v["python"].as_str().map(str::to_string))
                    }
                    ("node", None) => backend::node_version(path, limit),
                    (_, None) => config::package_version(path),
                };
                let ok = match name {
                    "typescript_language_server" => version.as_deref() == Some(SERVER_PIN),
                    "tsserver" => version.as_deref() == Some(TYPESCRIPT_PIN),
                    _ => version.is_some(),
                };
                programs.push(json!({"name": name, "path": path, "version": version, "ok": ok}));
            }
        }
        if ready.is_ok() {
            reply.backend = Some(BackendId::of(&commits));
            if packages_ok && !commits.proven() {
                reply.notes.push(UNPROVEN.to_string());
            }
        }
        let absent = if settings.mode == Mode::Off {
            Some(Reason::ModeOff)
        } else if !SUPPORTED_PLATFORM {
            Some(Reason::Platform)
        } else if file.as_ref().is_some_and(|f| !language(f.relative())) {
            Some(Reason::Language)
        } else if let Err(reason) = &ready {
            Some(*reason)
        } else if !packages_ok {
            Some(Reason::BackendVersion)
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
        let languages: Vec<Value> = LANGUAGES.iter().map(|(id, ends)| json!({"id": id, "extensions": ends})).collect();
        let running = backend::status(root)["running"].clone();
        Ok(Answer::complete(json!({"languages": languages, "operations": operations, "programs": programs, "running": running})))
    }
}

#[cfg(unix)]
fn serve(command: Command, as_json: bool, t0: Instant) -> ExitCode {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let root = Root::of(&cwd);
    let loaded = config::load(root.as_ref().map_or(cwd.as_path(), Root::path));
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
        way_up: root.as_ref().map_or_else(String::new, |root| paths::way_up(root, &cwd)),
        search_tracked: false,
        elapsed_ms: 0,
    };
    let call = Call { cwd, root, loaded };
    let mut cost = log::Cost::default();
    let result = match command {
        Command::Capabilities { file } => call.capabilities(file.as_deref(), &mut reply),
        Command::Overview { file, cursor } => call.overview(&file, cursor.as_deref(), &mut reply, &mut cost),
        Command::Definition(target) => call.symbol(&target, Op::Definition, false, &mut reply, &mut cost),
        Command::References { target, save } => call.symbol(&target, Op::References, save, &mut reply, &mut cost),
        Command::Annotate => call.annotate(&mut reply, &mut cost),
        Command::Report { since } => call.root.as_ref().ok_or(Reason::NoGit).and_then(|root| report::answer(root, since.as_deref())),
        Command::Status => call.root.as_ref().ok_or(Reason::NoGit).map(|root| Answer::complete(backend::status(root))),
        Command::Stop { all } => match (&call.root, all) {
            (_, true) => Ok(Answer::complete(json!({"stopped": backend::stop(None)}))),
            (Some(root), false) => Ok(Answer::complete(json!({"stopped": backend::stop(Some(root))}))),
            (None, false) => Err(Reason::NoGit),
        },
    };
    reply.outcome = match result {
        Ok(answer) => Outcome::Answered(answer),
        Err(reason) => Outcome::Refused(reason),
    };
    reply.search_tracked = reply.needs_fallback()
        && call.root.as_ref().zip(reply.sought()).is_some_and(|(root, name)| root.tracked_but_ignored_holds(name));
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
    if let Some(root) = &call.root {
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
