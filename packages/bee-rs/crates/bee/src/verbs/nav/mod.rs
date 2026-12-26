#[cfg(unix)]
mod backend;
mod config;
#[cfg(unix)]
mod log;
mod model;
#[cfg(unix)]
mod overview;
mod paths;
#[cfg(unix)]
mod process;
mod text;

pub(crate) use config::config_problems;

use std::ffi::OsString;
use std::process::ExitCode;
use std::time::Instant;
#[cfg(unix)]
use config::Loaded;
#[cfg(unix)]
use model::{Answer, BackendId, Document, Mode, Op, Outcome, Reply, SERENA_PIN, SERVER_PIN, TYPESCRIPT_PIN, WORKSPACE_PIN};
#[cfg(unix)]
use model::Reason;
#[cfg(unix)]
use paths::{RepoFile, Root};
#[cfg(unix)]
use serde_json::{json, Value};
#[cfg(unix)]
use std::path::{Path, PathBuf};
#[cfg(unix)]
use std::time::Duration;
#[cfg(unix)]
use text::Unit;

const EXIT_USAGE: u8 = 2;

enum Command {
    Capabilities { file: Option<String> },
    Overview { file: String, cursor: Option<String> },
    Status,
    Stop { all: bool },
}

fn parse(verb: &str, rest: &[OsString]) -> Option<(Command, bool)> {
    let (mut json, mut all, mut file, mut cursor) = (false, false, None, None);
    let mut rest = rest.iter().map(|w| w.to_str());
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
            "--file" if matches!(verb, "capabilities" | "overview") => &mut file,
            "--cursor" if verb == "overview" => &mut cursor,
            _ => return None,
        };
        let value = rest.next()??;
        if value.is_empty() || slot.replace(value.to_string()).is_some() {
            return None;
        }
    }
    let command = match verb {
        "capabilities" => Command::Capabilities { file },
        "overview" => Command::Overview { file: file?, cursor },
        "status" => Command::Status,
        "stop" => Command::Stop { all },
        _ => return None,
    };
    Some((command, json))
}

pub fn try_native(args: &[OsString], t0: Instant) -> Option<ExitCode> {
    let [group, verb, rest @ ..] = args else { return None };
    if group != "nav" {
        return None;
    }
    let verb = verb.to_str().filter(|v| ["capabilities", "overview", "status", "stop"].contains(v))?;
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

    fn overview(&self, argument: &str, cursor: Option<&str>, reply: &mut Reply, cost: &mut log::Cost) -> Result<Answer, Reason> {
        let settings = self.loaded.settings;
        if settings.mode == Mode::Off {
            self.halt_when_off();
            return Err(Reason::ModeOff);
        }
        let (root, file) = self.file(argument)?;
        reply.file = Some(file.relative().to_string());
        if !SUPPORTED_PLATFORM {
            return Err(Reason::Platform);
        }
        if !language(file.relative()) {
            return Err(Reason::Language);
        }
        let content = file.read()?;
        let version = content.version();
        reply.document = Some(Document { file: file.relative().to_string(), version: version.clone() });
        let programs = self.loaded.programs(root.path())?;
        reply.backend = Some(BackendId::pinned());
        let page = overview::Page::of(cursor, file.relative(), &version)?;
        let spec = backend::Spec { root, programs: &programs, settings };
        let request = json!({"op": "symbols", "file": file.relative()});
        let answered = backend::query(&spec, &request, file.relative())?;
        cost.started = answered.started;
        cost.resident_mb = answered.resident_mb;
        let value = answered.value;
        if value["ok"] != true {
            return Err(match value["reason"].as_str() {
                Some("content_changed") => Reason::ContentChanged,
                Some("encoding") => Reason::Encoding,
                _ => Reason::BackendFailed,
            });
        }
        let seen = value["files"][file.relative()].as_str();
        if seen != Some(content.digest.as_str()) || file.read()?.digest != content.digest {
            return Err(Reason::ContentChanged);
        }
        let unit = value["encoding"].as_str().and_then(Unit::parse).ok_or(Reason::BackendIncompatible)?;
        let mut answer = overview::answer(&value["raw"], &content.text, unit, page, settings.page_bytes, file.relative(), &version)?;
        if answered.config_limit {
            answer.gaps.insert(model::Gap::ConfigLimit);
        }
        Ok(answer)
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
        if let Ok(declared) = self.loaded.declared() {
            for (name, path) in declared.named() {
                let problem = config::program_problem(path, root.path());
                let version = match (name, problem) {
                    (_, Some(_)) => None,
                    ("python", None) => {
                        let found = backend::python_versions(path, limit);
                        for (package, pin) in [("serena-agent", SERENA_PIN), ("swelsp-workspace", WORKSPACE_PIN)] {
                            let version = found.as_ref().and_then(|v| v[package].as_str()).map(str::to_string);
                            let ok = version.as_deref() == Some(pin);
                            programs.push(json!({"name": package, "path": path, "version": version, "ok": ok}));
                        }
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
            reply.backend = Some(BackendId::pinned());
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
        let operations: Vec<Value> = ["capabilities", "overview", "status", "stop"]
            .iter()
            .map(|op| {
                let reason = if *op == "overview" { absent } else { None };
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
        elapsed_ms: 0,
    };
    let call = Call { cwd, root, loaded };
    let mut cost = log::Cost::default();
    let result = match command {
        Command::Capabilities { file } => call.capabilities(file.as_deref(), &mut reply),
        Command::Overview { file, cursor } => call.overview(&file, cursor.as_deref(), &mut reply, &mut cost),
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
    reply.elapsed_ms = t0.elapsed().as_millis() as u64;
    let shadowable = !matches!(reply.reason(), Some(Reason::OutsideRoot | Reason::NotListed | Reason::NoGit));
    if reply.mode == Mode::Shadow && reply.op == Op::Overview && shadowable {
        let real = Reply {
            outcome: std::mem::replace(&mut reply.outcome, Outcome::Refused(Reason::Shadow)),
            document: None,
            backend: None,
            notes: Vec::new(),
            file: None,
            ..reply
        };
        cost.shadowed = Some(Box::new(real));
    }
    let output = if as_json { reply.json().to_string() } else { reply.text() };
    println!("{output}");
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
