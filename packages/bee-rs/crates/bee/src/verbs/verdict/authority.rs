use super::decide::Trust;
use super::fields as f;
use super::request::{same_sha, Decision, Scope};
use serde_json::Value;
use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub struct Claim<'a> {
    pub project: &'a str,
    pub request_id: &'a str,
    pub scope: &'a Scope,
    pub decision: Decision,
}

pub struct Places<'a> {
    pub project_root: &'a Path,
    pub store_root: &'a Path,
}

pub struct Authority {
    allowed_signers: PathBuf,
}

fn configured_path() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os(f::ENV_ALLOWED_SIGNERS).filter(|p| !p.is_empty()) {
        return Some(PathBuf::from(p));
    }
    let home: OsString = std::env::var_os("HOME").filter(|h| !h.is_empty())?;
    Some(PathBuf::from(home).join(".config").join("bee").join("uat_allowed_signers"))
}

fn inside(path: &Path, root: &Path) -> bool {
    root.canonicalize().is_ok_and(|r| path.starts_with(r))
}

#[cfg(unix)]
fn protected(meta: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    // SAFETY: geteuid takes no arguments, touches no memory and cannot fail.
    let euid = unsafe { libc::geteuid() };
    let mode = meta.mode();
    meta.is_file() && mode & 0o022 == 0 && !(meta.uid() == euid && mode & 0o200 != 0)
}

#[cfg(not(unix))]
fn protected(_meta: &std::fs::Metadata) -> bool {
    false
}

impl Authority {
    pub fn resolve(places: &Places) -> Option<Authority> {
        let allowed_signers = configured_path()?.canonicalize().ok()?;
        let meta = std::fs::metadata(&allowed_signers).ok()?;
        if !protected(&meta) || inside(&allowed_signers, places.project_root) || inside(&allowed_signers, places.store_root) {
            return None;
        }
        Some(Authority { allowed_signers })
    }

    fn signed_by(&self, identity: &str, signature: &Path, message: &[u8]) -> bool {
        let Ok(mut child) = Command::new("ssh-keygen")
            .args(["-Y", "verify", "-n", f::UAT_NAMESPACE, "-f"])
            .arg(&self.allowed_signers)
            .args(["-I", identity, "-s"])
            .arg(signature)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        else {
            return false;
        };
        let wrote = child.stdin.take().is_some_and(|mut stdin| stdin.write_all(message).is_ok());
        let status = child.wait();
        wrote && status.is_ok_and(|s| s.success())
    }
}

fn field<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty())
}

fn is_full_sha(s: &str) -> bool {
    s.len() == 40 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

fn binds(att: &Value, claim: &Claim) -> bool {
    let decision = match claim.decision {
        Decision::Approved => "approved",
        Decision::Declined => "declined",
    };
    let (Some(goal), Some(task), Some(revision)) = (claim.scope.goal_id.as_deref(), claim.scope.task_id.as_deref(), claim.scope.revision.as_deref()) else {
        return false;
    };
    field(att, f::SCHEMA) == Some(f::ATTESTATION_SCHEMA)
        && field(att, f::PROJECT) == Some(claim.project)
        && field(att, f::REQUEST_ID) == Some(claim.request_id)
        && field(att, f::GOAL_ID) == Some(goal)
        && field(att, f::TASK_ID) == Some(task)
        && field(att, f::REVISION).is_some_and(|r| is_full_sha(r) && is_full_sha(revision) && same_sha(r, revision))
        && field(att, f::DECISION) == Some(decision)
        && field(att, f::SIGNED_AT).is_some()
}

pub fn trust(places: &Places, claim: &Claim, reference: &str) -> Trust {
    let Some(rel) = reference.strip_prefix(f::REF_UAT_SIG).filter(|p| !p.is_empty()) else {
        return Trust::Unverified;
    };
    let Some(authority) = Authority::resolve(places) else {
        return Trust::Unconfigured;
    };
    let file = if Path::new(rel).is_absolute() { PathBuf::from(rel) } else { places.store_root.join(rel) };
    let mut signature = file.clone().into_os_string();
    signature.push(".sig");
    let signature = PathBuf::from(signature);
    let Ok(bytes) = std::fs::read(&file) else {
        return Trust::Dangling;
    };
    if !signature.is_file() {
        return Trust::Dangling;
    }
    let Ok(att) = serde_json::from_slice::<Value>(&bytes) else {
        return Trust::Unverified;
    };
    let Some(identity) = field(&att, f::IDENTITY).filter(|i| !i.starts_with('-')) else {
        return Trust::Unverified;
    };
    if !authority.signed_by(identity, &signature, &bytes) {
        return Trust::Unconfigured;
    }
    if binds(&att, claim) {
        Trust::Verified
    } else {
        Trust::Unverified
    }
}
