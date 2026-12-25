use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use chrono::{DateTime, SecondsFormat, Utc};
use serde_json::Value;

use super::job_verbs::JobVerbError;
use super::paseo::{self, PaseoCli, PaseoState};
use super::{mailbox, paseo_state, resolve_main_root, run};

pub(crate) enum Source<'a> {
    Job(&'a str),
    Agent(&'a str),
}

#[derive(Debug, PartialEq)]
pub(crate) struct Forked {
    pub agent_id: String,
    pub source_agent_id: String,
    pub session_file: PathBuf,
}

fn refuse(code: &'static str, message: String) -> JobVerbError {
    JobVerbError { code, message: format!("herding fork: {message}") }
}

fn source_agent_id(main_root: &Path, source: Source<'_>) -> Result<String, JobVerbError> {
    let job = match source {
        Source::Agent(id) => return Ok(id.to_string()),
        Source::Job(job) => job,
    };
    let path = mailbox::job_path(&main_root.join(".bee"), job);
    let crate::fsutil::ReadJson::Parsed(raw) = crate::fsutil::read_json(&path) else {
        return Err(refuse(
            "job_not_found",
            format!("job \"{job}\" has no job.json. FIX: check the job id with bee herding status"),
        ));
    };
    raw.get("paseo_agent_id")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(str::to_string)
        .ok_or_else(|| {
            refuse(
                "paseo_agent_missing",
                format!("job \"{job}\" has no recorded paseo_agent_id. FIX: pass --agent <paseo id> instead"),
            )
        })
}

fn uuid_v7(now: DateTime<Utc>) -> String {
    let mut b = [0u8; 16];
    b[..6].copy_from_slice(&(now.timestamp_millis() as u64).to_be_bytes()[2..]);
    b[6..].copy_from_slice(&crate::verbs::feedback::random_bytes(10));
    b[6] = (b[6] & 0x0f) | 0x70;
    b[8] = (b[8] & 0x3f) | 0x80;
    let hex = crate::verbs::feedback::hex_lower(&b);
    format!("{}-{}-{}-{}-{}", &hex[..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..])
}

fn copy_session(source: &Path, now: DateTime<Utc>) -> Result<(String, PathBuf), JobVerbError> {
    let shown = source.display();
    let bytes = std::fs::read(source)
        .map_err(|e| refuse("session_unreadable", format!("cannot read {shown}: {e}. FIX: check the file")))?;
    let split = bytes.iter().position(|&c| c == b'\n').unwrap_or(bytes.len());
    let first = bytes[..split].strip_suffix(b"\r").unwrap_or(&bytes[..split]);
    let header = serde_json::from_slice::<Value>(first)
        .ok()
        .filter(|h| h.get("type").and_then(Value::as_str) == Some("session"));
    let Some(Value::Object(mut header)) = header else {
        return Err(refuse(
            "session_header_missing",
            format!("the first line of {shown} is not a pi session header. FIX: fork only a pi session file"),
        ));
    };
    let id = uuid_v7(now);
    let stamp = now.to_rfc3339_opts(SecondsFormat::Millis, true);
    header.insert("id".into(), Value::String(id.clone()));
    header.insert("timestamp".into(), Value::String(stamp.clone()));
    header.insert("parentSession".into(), Value::String(source.to_string_lossy().into_owned()));
    let dir = source.parent().unwrap_or(Path::new("."));
    let target = dir.join(format!("{}_{id}.jsonl", stamp.replace([':', '.'], "-")));
    let temp = PathBuf::from(format!("{}.tmp-{}", target.display(), std::process::id()));
    let mut out = serde_json::to_vec(&header).unwrap_or_default();
    out.extend_from_slice(&bytes[split..]);
    let written = std::fs::write(&temp, out).and_then(|()| std::fs::rename(&temp, &target));
    if let Err(e) = written {
        let _ = std::fs::remove_file(&temp);
        return Err(refuse(
            "session_write_failed",
            format!("cannot write {}: {e}. FIX: check the sessions directory", target.display()),
        ));
    }
    Ok((id, target))
}

pub(crate) fn import_argv(session_id: &str, cwd: &str, source_id: &str) -> Vec<String> {
    [
        "import",
        session_id,
        "--provider",
        "pi",
        "--cwd",
        cwd,
        "--label",
        &format!("bee_fork_of={source_id}"),
        "--json",
    ]
    .map(str::to_string)
    .to_vec()
}

pub(crate) fn fork_agent(
    main_root: &Path,
    source: Source<'_>,
    force: bool,
    paseo_home: Option<&Path>,
    sessions_root: Option<&Path>,
    cli: &dyn PaseoCli,
    now: DateTime<Utc>,
) -> Result<Forked, JobVerbError> {
    let id = source_agent_id(main_root, source)?;
    let home = paseo_home.ok_or_else(|| {
        refuse(
            "paseo_home_missing",
            "no Paseo home with an agents directory. FIX: set PASEO_HOME or --home in herding.paseo.command".into(),
        )
    })?;
    let record = paseo_state::find_agent(home, &id).ok_or_else(|| {
        refuse(
            "agent_not_found",
            format!("no readable agent file for \"{id}\" under {}. FIX: check the id with paseo ls -a", home.display()),
        )
    })?;
    if record.provider.as_deref() != Some("pi") {
        let provider = record.provider.as_deref().unwrap_or("unknown");
        return Err(refuse(
            "provider_not_pi",
            format!("agent \"{id}\" runs provider {provider}; fork copies pi sessions only. FIX: fork a pi agent"),
        ));
    }
    let handle = record.native_handle.filter(|h| !h.trim().is_empty()).ok_or_else(|| {
        refuse(
            "session_file_missing",
            format!("agent \"{id}\" has no persistence.nativeHandle. FIX: fork on the host where its session lives"),
        )
    })?;
    let session = std::fs::canonicalize(&handle).map_err(|_| {
        refuse(
            "session_file_missing",
            format!("session file {handle} does not exist. FIX: fork on the host where its session lives"),
        )
    })?;
    let root = sessions_root.and_then(|r| std::fs::canonicalize(r).ok());
    if !root.as_ref().is_some_and(|r| session.starts_with(r)) {
        return Err(refuse(
            "session_outside_root",
            format!("session file {handle} is not under the pi sessions root ~/.pi/agent/sessions/. FIX: fork only a default pi session"),
        ));
    }
    let cwd = record.cwd.filter(|c| !c.trim().is_empty()).ok_or_else(|| {
        refuse("cwd_missing", format!("agent \"{id}\" records no cwd. FIX: check the agent file"))
    })?;
    let live = cli.call(&paseo::inspect_argv(&id)).ok();
    if !force && live.as_deref().and_then(paseo::parse_inspect) == Some(PaseoState::Working) {
        return Err(refuse(
            "source_working",
            format!("agent \"{id}\" is Working. FIX: wait until it is idle, or pass --force"),
        ));
    }
    let (session_id, file) = copy_session(&session, now)?;
    let imported = cli
        .call(&import_argv(&session_id, &cwd, &id))
        .and_then(|out| paseo::parse_run_agent_id(&out));
    match imported {
        Ok(agent_id) => Ok(Forked { agent_id, source_agent_id: id, session_file: file }),
        Err(e) => {
            let _ = std::fs::remove_file(&file);
            Err(refuse(
                "import_failed",
                format!("paseo import failed: {e}; removed {}. FIX: check the Paseo daemon, then run the fork again", file.display()),
            ))
        }
    }
}

fn user_home() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .filter(|h| !h.is_empty())
        .map(PathBuf::from)
}

pub(super) fn fork(args: &[&str]) -> ExitCode {
    let (mut job, mut agent, mut main_root, mut force, mut json) = (None, None, None, false, false);
    let mut it = args.iter().copied();
    while let Some(arg) = it.next() {
        match arg {
            "--job" => job = it.next(),
            "--agent" => agent = it.next(),
            "--main-root" => main_root = it.next(),
            "--force" => force = true,
            "--json" => json = true,
            _ => {}
        }
    }
    let source = match (job, agent) {
        (Some(j), None) => Source::Job(j),
        (None, Some(a)) => Source::Agent(a),
        _ => {
            eprintln!("herding fork: pass exactly one of --job <id> or --agent <paseo id>. FIX: run bee herding fork --agent <id>");
            return ExitCode::FAILURE;
        }
    };
    let root = resolve_main_root(main_root);
    if root.is_none() && matches!(source, Source::Job(_)) {
        eprintln!("herding fork: could not resolve main checkout root. FIX: pass --main-root <path>");
        return ExitCode::FAILURE;
    }
    let root = root.unwrap_or_default();
    let cmd = paseo::paseo_command(&run::read_main_config(&root));
    let cli = paseo::RealPaseoCli::new(cmd.as_str()).with_timeout(Duration::from_secs(60));
    let home = paseo_state::resolve_home(&cmd);
    let sessions = user_home().map(|h| h.join(".pi").join("agent").join("sessions"));
    match fork_agent(&root, source, force, home.as_deref(), sessions.as_deref(), &cli, Utc::now()) {
        Ok(f) => {
            let file = f.session_file.display().to_string();
            let undo = format!("paseo archive {}; rm {file}", f.agent_id);
            let model = "provider default (not copied)";
            let next = format!("paseo send {} --prompt <text>", f.agent_id);
            if json {
                let out = serde_json::json!({
                    "agent_id": f.agent_id,
                    "source_agent_id": f.source_agent_id,
                    "session_file": file,
                    "undo": undo,
                    "model": model,
                    "next": next,
                });
                println!("{out}");
            } else {
                println!("herding: forked agent {} into {}", f.source_agent_id, f.agent_id);
                println!("session file: {file}");
                println!("undo: {undo}");
                println!("model: {model}");
                println!("next: {next}");
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            if json {
                println!("{}", serde_json::json!({"error": e.code, "message": e.message}));
            } else {
                eprintln!("{}", e.message);
            }
            ExitCode::FAILURE
        }
    }
}
