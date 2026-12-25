use std::path::Path;
use std::process::ExitCode;
use chrono::{SecondsFormat, Utc};
use serde_json::{json, Value};

use super::mailbox;

pub(crate) trait SupervisorSummarizer {
    fn summarize(&self, main_root: &Path, notes: &[ProgressNote]) -> Result<String, String>;
}

pub(crate) struct RealSupervisor;

impl SupervisorSummarizer for RealSupervisor {
    fn summarize(&self, main_root: &Path, notes: &[ProgressNote]) -> Result<String, String> {
        let rt = crate::session_identity::locate_caller()
            .map(|c| c.runtime)
            .filter(|rt| crate::verbs::drivers::DISPATCH_RUNTIMES.contains(&rt.as_str()))
            .unwrap_or_else(|| "claude".to_string());

        let bee_exe = std::env::current_exe().map_err(|e| format!("cannot get current exe: {e}"))?;
        let output = std::process::Command::new(&bee_exe)
            .current_dir(main_root)
            .args(["dispatch", "prepare", "--runtime", &rt, "--kind", "gather", "--role", "supervisor", "--json"])
            .output()
            .map_err(|e| format!("cannot run dispatch prepare: {e}"))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("dispatch prepare failed: {stderr}"));
        }

        let env_val: Value = serde_json::from_slice(&output.stdout)
            .map_err(|e| format!("dispatch prepare emitted invalid JSON: {e}"))?;

        let tool = env_val.get("tool").and_then(Value::as_str).unwrap_or("");
        if tool != "Bash" {
            return Err("non-bash payload".to_string());
        }

        let cmd_str = env_val
            .get("payload")
            .and_then(|p| p.get("command"))
            .and_then(Value::as_str)
            .ok_or_else(|| "missing payload command".to_string())?;

        let mut task = String::from("Summarize the following worker progress notes into one status line:\n");
        for n in notes {
            if let Some(step) = &n.step {
                task.push_str(&format!("- [{}] {}\n", step, n.note));
            } else {
                task.push_str(&format!("- {}\n", n.note));
            }
        }

        let mut child = std::process::Command::new("sh")
            .arg("-c")
            .arg(cmd_str)
            .current_dir(main_root)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| format!("cannot spawn supervisor command: {e}"))?;

        if let Some(mut stdin) = child.stdin.take() {
            use std::io::Write;
            let _ = stdin.write_all(task.as_bytes());
        }

        let run_output = child.wait_with_output().map_err(|e| format!("error waiting on supervisor: {e}"))?;
        if !run_output.status.success() {
            let stderr = String::from_utf8_lossy(&run_output.stderr);
            return Err(format!("supervisor command failed: {stderr}"));
        }

        let stdout_str = String::from_utf8_lossy(&run_output.stdout);
        let summary = if let Ok(val) = serde_json::from_str::<Value>(&stdout_str) {
            val.get("summary")
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| stdout_str.to_string())
        } else {
            stdout_str.to_string()
        };

        let first_line = summary
            .lines()
            .map(str::trim)
            .find(|l| !l.is_empty())
            .ok_or_else(|| "empty supervisor summary".to_string())?;

        let line_120: String = first_line.chars().take(120).collect();
        Ok(line_120)
    }
}

pub(crate) struct ProgressNote {
    pub(crate) step: Option<String>,
    pub(crate) note: String,
}

fn read_progress_notes(progress_path: &Path) -> Vec<ProgressNote> {
    let Ok(bytes) = std::fs::read(progress_path) else {
        return Vec::new();
    };
    let mut notes = Vec::new();
    let has_trailing_newline = bytes.ends_with(b"\n");
    let mut lines: Vec<&[u8]> = bytes.split(|&b| b == b'\n').collect();
    if !has_trailing_newline {
        lines.pop();
    }
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let Ok(val) = serde_json::from_slice::<Value>(line) else {
            continue;
        };
        let note = match val.get("note").or_else(|| val.get("text")).and_then(Value::as_str) {
            Some(n) if !n.trim().is_empty() => n.trim().to_string(),
            _ => continue,
        };
        let step = val.get("step").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
        notes.push(ProgressNote { step, note });
    }
    notes
}

fn format_verbatim_note(note: &ProgressNote) -> String {
    if let Some(step) = &note.step
        && !step.trim().is_empty() {
            return format!("{}: {}", step.trim(), note.note);
        }
    note.note.clone()
}

pub(crate) fn status_digest_with_summarizer(
    main_root: &Path,
    job_id: &str,
    _json_out: bool,
    summarizer: &dyn SupervisorSummarizer,
) -> (ExitCode, Value, String) {
    let bee_dir = main_root.join(".bee");
    let job_dir = mailbox::mailbox_dir(&bee_dir, job_id);
    let progress_file = mailbox::progress_path(&bee_dir, job_id);
    let notes = read_progress_notes(&progress_file);

    let mut entry_names = Vec::new();
    if let Ok(rd) = std::fs::read_dir(&job_dir) {
        for entry in rd.flatten() {
            if let Ok(name) = entry.file_name().into_string() {
                entry_names.push(name);
            }
        }
    }

    if let Some(round) = mailbox::latest_result_round(&entry_names) {
        let res_path = mailbox::result_path(&bee_dir, job_id, round);
        if let Ok(text) = std::fs::read_to_string(&res_path)
            && let Ok(res) = mailbox::parse_result_text(round, &text) {
                let status_str = match res.status {
                    mailbox::MailboxStatus::Done => "done",
                    mailbox::MailboxStatus::Blocked => "blocked",
                    mailbox::MailboxStatus::Question => "question",
                };
                let line = format!("{status_str}: {}", res.summary);
                let val = json!({
                    "job": job_id,
                    "line": line,
                    "source": "result",
                    "notes": notes.len(),
                });
                return (ExitCode::SUCCESS, val, line);
            }
    }

    if notes.is_empty() {
        let line = "no progress notes yet".to_string();
        let val = json!({
            "job": job_id,
            "line": line,
            "source": "none",
            "notes": 0,
        });
        return (ExitCode::SUCCESS, val, line);
    }

    if notes.len() <= 3 {
        let last_note = notes.last().unwrap();
        let line = format_verbatim_note(last_note);
        let val = json!({
            "job": job_id,
            "line": line,
            "source": "verbatim",
            "notes": notes.len(),
        });
        return (ExitCode::SUCCESS, val, line);
    }

    let digest_path = job_dir.join("status-digest.json");
    if let Ok(raw) = std::fs::read_to_string(&digest_path)
        && let Ok(cached) = serde_json::from_str::<Value>(&raw)
            && cached.get("notes").and_then(Value::as_u64) == Some(notes.len() as u64)
                && let Some(cached_line) = cached.get("line").and_then(Value::as_str) {
                    let line = cached_line.to_string();
                    let val = json!({
                        "job": job_id,
                        "line": line,
                        "source": "cached",
                        "notes": notes.len(),
                    });
                    return (ExitCode::SUCCESS, val, line);
                }

    match summarizer.summarize(main_root, &notes) {
        Ok(line) => {
            let cache_obj = json!({
                "notes": notes.len(),
                "line": line,
                "at": Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true),
            });
            let _ = crate::fsutil::write_json_atomic(&digest_path, &cache_obj);
            let val = json!({
                "job": job_id,
                "line": line,
                "source": "supervisor",
                "notes": notes.len(),
            });
            (ExitCode::SUCCESS, val, line)
        }
        Err(reason) => {
            let last_note = notes.last().unwrap();
            let line = format_verbatim_note(last_note);
            let val = json!({
                "job": job_id,
                "line": line,
                "source": "verbatim",
                "notes": notes.len(),
                "fallback": reason,
            });
            (ExitCode::SUCCESS, val, line)
        }
    }
}

pub(crate) fn status_job(main_root: &Path, job_id: &str, json_out: bool) -> ExitCode {
    let (code, val, line) = status_digest_with_summarizer(main_root, job_id, json_out, &RealSupervisor);
    if json_out {
        println!("{val}");
    } else {
        println!("{line}");
    }
    code
}
