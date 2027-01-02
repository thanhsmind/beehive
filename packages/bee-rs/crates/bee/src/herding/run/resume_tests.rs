use super::*;
use serde_json::json;

struct UntouchedPane;

impl PaneTransport for UntouchedPane {
    fn pane_current(&self) -> Result<String, String> {
        panic!("transport touched")
    }
    fn pane_layout(&self, _: &str) -> Option<Vec<PaneGeom>> {
        panic!("transport touched")
    }
    fn pane_split(&self, _: &str, _: &str, _: f64, _: &Path) -> Result<String, String> {
        panic!("transport touched")
    }
    fn tab_create(&self, _: &str, _: &Path, _: &str) -> Result<String, String> {
        panic!("transport touched")
    }
    fn pane_run(&self, _: &str, _: &str) -> Result<(), String> {
        panic!("transport touched")
    }
    fn agent_start(&self, _: &str, _: &str, _: &str, _: &[String]) -> Result<(), String> {
        panic!("transport touched")
    }
    fn agent_status(&self, _: &str) -> Option<String> {
        panic!("transport touched")
    }
    fn pane_close(&self, _: &str) -> Result<(), String> {
        panic!("transport touched")
    }
    fn pane_send_key(&self, _: &str, _: &str) -> Result<(), String> {
        panic!("transport touched")
    }
    fn agent_prompt(&self, _: &str, _: &str, _: &str, _: u64) -> Result<(), String> {
        panic!("transport touched")
    }
    fn agent_wait(&self, _: &str, _: u64) -> Option<String> {
        panic!("transport touched")
    }
    fn pane_alive(&self, _: &str) -> bool {
        panic!("transport touched")
    }
    fn pane_read(&self, _: &str) -> Result<String, String> {
        panic!("transport touched")
    }
    fn process_info(&self, _: &str) -> Liveness {
        panic!("transport touched")
    }
}

struct IdlePaseo;

impl PaseoCli for IdlePaseo {
    fn call(&self, args: &[String]) -> Result<String, String> {
        match args.first().map(String::as_str) {
            Some("--version") => Ok("0.12.0".into()),
            Some("inspect") => Ok(json!({"Status": "idle"}).to_string()),
            _ => panic!("paseo called: {args:?}"),
        }
    }
}

fn dry_resume(job: Value, files: &[&str], execute: impl FnOnce(&Options) -> ExecResult) -> RunOutcome {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().display().to_string();
    let mailbox = tmp.path().join(".bee").join("mailbox").join("j1");
    std::fs::create_dir_all(&mailbox).unwrap();
    std::fs::write(mailbox.join("job.json"), job.to_string()).unwrap();
    for name in files {
        std::fs::write(mailbox.join(name), "{}").unwrap();
    }
    let flags = ["--continue", "j1", "--task", "go on", "--main-root", &root, "--cwd", &root, "--dry-run"];
    execute(&parse_options(&flags).unwrap()).outcome
}

fn resume(job: Value, files: &[&str]) -> RunOutcome {
    dry_resume(job, files, |opts| execute_continue(opts, &UntouchedPane))
}

fn resume_paseo(mut job: Value, files: &[&str]) -> RunOutcome {
    job["transport"] = json!("paseo");
    job["paseo_agent_id"] = json!("a1");
    dry_resume(job, files, |opts| execute_continue_paseo(opts, &IdlePaseo))
}

#[test]
fn a_cancelled_job_is_not_resumed() {
    let outcome = resume(json!({"mark": "cancelled"}), &["result-1.json"]);
    assert!(matches!(outcome, RunOutcome::ContinueRefused(ContinueRefusal::Cancelled { .. })));
}

#[test]
fn a_job_paused_by_a_limit_resumes_the_same_round() {
    let outcome = resume(json!({"paused_limit_at": "2027-01-01T00:00:00Z"}), &["brief-1.txt"]);
    let RunOutcome::DryRun(pointer) = outcome else { panic!("not a dry run") };
    assert!(pointer.contains("result-1.json"), "{pointer}");
}

#[test]
fn a_job_with_a_finished_round_moves_to_the_next_one() {
    let RunOutcome::DryRun(brief) = resume(json!({}), &["result-1.json"]) else { panic!("not a dry run") };
    assert!(brief.contains("result-2.json"), "{brief}");
}

#[test]
fn a_cancelled_paseo_job_is_not_resumed() {
    let outcome = resume_paseo(json!({"mark": "cancelled"}), &["result-1.json"]);
    assert!(matches!(outcome, RunOutcome::ContinueRefused(ContinueRefusal::Cancelled { .. })));
}

#[test]
fn a_paseo_job_with_a_finished_round_moves_to_the_next_one() {
    let RunOutcome::DryRun(brief) = resume_paseo(json!({}), &["result-1.json"]) else { panic!("not a dry run") };
    assert!(brief.contains("result-2.json"), "{brief}");
}
