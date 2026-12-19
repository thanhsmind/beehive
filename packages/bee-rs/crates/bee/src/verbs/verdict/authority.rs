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

const VERIFIER_CANDIDATES: [&str; 3] = ["/usr/bin/ssh-keygen", "/bin/ssh-keygen", "/usr/local/bin/ssh-keygen"];

pub struct Authority {
    allowed_signers: PathBuf,
    verifier: PathBuf,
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
fn foreign_and_unwritable(path: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::MetadataExt;
    let Ok(meta) = std::fs::metadata(path) else { return false };
    let Ok(c_path) = std::ffi::CString::new(path.as_os_str().as_bytes()) else { return false };
    // SAFETY: geteuid takes no arguments, touches no memory and cannot fail.
    let euid = unsafe { libc::geteuid() };
    // SAFETY: c_path is a valid NUL-terminated string that outlives the call.
    let writable = unsafe { libc::faccessat(libc::AT_FDCWD, c_path.as_ptr(), libc::W_OK, libc::AT_EACCESS) } == 0;
    meta.uid() != euid && !writable
}

#[cfg(unix)]
fn chain_protected(file: &Path) -> bool {
    file.is_file() && file.ancestors().all(foreign_and_unwritable)
}

#[cfg(not(unix))]
fn chain_protected(_file: &Path) -> bool {
    false
}

fn protected_verifier(candidates: &[&str], protected: fn(&Path) -> bool) -> Option<PathBuf> {
    candidates.iter().map(Path::new).filter(|c| c.is_absolute()).find_map(|c| c.canonicalize().ok().filter(|resolved| protected(resolved)))
}

impl Authority {
    fn resolve(places: &Places, protected: fn(&Path) -> bool, candidates: &[&str]) -> Option<Authority> {
        let allowed_signers = configured_path()?.canonicalize().ok()?;
        if !protected(&allowed_signers) || inside(&allowed_signers, places.project_root) || inside(&allowed_signers, places.store_root) {
            return None;
        }
        let verifier = protected_verifier(candidates, protected)?;
        Some(Authority { allowed_signers, verifier })
    }

    fn signed_by(&self, identity: &str, signature: &Path, message: &[u8]) -> bool {
        let Ok(mut child) = Command::new(&self.verifier)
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
    trust_with(places, claim, reference, chain_protected, &VERIFIER_CANDIDATES)
}

fn trust_with(places: &Places, claim: &Claim, reference: &str, protected: fn(&Path) -> bool, candidates: &[&str]) -> Trust {
    let Some(rel) = reference.strip_prefix(f::REF_UAT_SIG).filter(|p| !p.is_empty()) else {
        return Trust::Unverified;
    };
    let Some(authority) = Authority::resolve(places, protected, candidates) else {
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

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::Mutex;

    static ENV: Mutex<()> = Mutex::new(());
    use std::process::Command as Proc;

    const KEYGEN: &str = "/usr/bin/ssh-keygen";

    const REVISION: &str = "1111111111111111111111111111111111111111";

    fn have_ssh_keygen() -> bool {
        let present = Proc::new(KEYGEN).arg("-?").stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok();
        if !present {
            println!("SKIPPED: ssh-keygen is not installed, so no test key can be made or verified");
        }
        present
    }

    fn keygen(args: &[&str]) {
        let status = Proc::new(KEYGEN).args(args).stdout(Stdio::null()).stderr(Stdio::null()).status().unwrap();
        assert!(status.success(), "ssh-keygen {args:?}");
    }

    fn always(_: &Path) -> bool {
        true
    }

    struct Rig {
        project: tempfile::TempDir,
        outside: tempfile::TempDir,
        private: PathBuf,
    }

    impl Rig {
        fn new() -> Rig {
            let project = tempfile::tempdir().unwrap();
            let outside = tempfile::tempdir().unwrap();
            let private = outside.path().join("human_key");
            keygen(&["-q", "-t", "ed25519", "-N", "", "-C", "test", "-f", private.to_str().unwrap()]);
            let public = std::fs::read_to_string(format!("{}.pub", private.display())).unwrap();
            let key = public.split_whitespace().take(2).collect::<Vec<_>>().join(" ");
            std::fs::write(outside.path().join("allowed_signers"), format!("tester namespaces=\"bee-uat\" {key}\n")).unwrap();
            Rig { project, outside, private }
        }

        fn signers(&self) -> PathBuf {
            self.outside.path().join("allowed_signers")
        }

        fn signed(&self, name: &str, edit: impl Fn(&mut Value)) -> String {
            let mut att = json!({
                "schema": "bee-uat-attestation/1", "identity": "tester", "project": "beehive", "request_id": "req-1",
                "goal_id": "g-1", "task_id": "t-1", "revision": REVISION, "decision": "approved", "signed_at": "2026-12-18T10:30:00Z"
            });
            edit(&mut att);
            let path = self.outside.path().join(name);
            std::fs::write(&path, att.to_string()).unwrap();
            keygen(&["-Y", "sign", "-f", self.private.to_str().unwrap(), "-n", "bee-uat", path.to_str().unwrap()]);
            format!("bee-uat-sig:{}", path.display())
        }

        fn trust(&self, decision: Decision, reference: &str, protected: fn(&Path) -> bool) -> Trust {
            self.trust_via(decision, reference, protected, &VERIFIER_CANDIDATES)
        }

        fn trust_via(&self, decision: Decision, reference: &str, protected: fn(&Path) -> bool, candidates: &[&str]) -> Trust {
            self.trust_with_path(decision, reference, protected, candidates, None)
        }

        fn trust_with_path(&self, decision: Decision, reference: &str, protected: fn(&Path) -> bool, candidates: &[&str], path: Option<&OsString>) -> Trust {
            let _guard = ENV.lock().unwrap_or_else(|e| e.into_inner());
            let original = std::env::var_os("PATH");
            if let Some(path) = path {
                // SAFETY: every test that touches this variable holds the ENV lock.
                unsafe { std::env::set_var("PATH", path) };
            }
            // SAFETY: every test that touches this variable holds the ENV lock.
            unsafe { std::env::set_var(f::ENV_ALLOWED_SIGNERS, self.signers()) };
            let scope = Scope { goal_id: Some("g-1".into()), task_id: Some("t-1".into()), revision: Some(REVISION.into()) };
            let places = Places { project_root: self.project.path(), store_root: self.project.path() };
            let claim = Claim { project: "beehive", request_id: "req-1", scope: &scope, decision };
            let outcome = trust_with(&places, &claim, reference, protected, candidates);
            if let Some(original) = original {
                // SAFETY: every test that touches this variable holds the ENV lock.
                unsafe { std::env::set_var("PATH", original) };
            }
            outcome
        }
    }

    #[test]
    fn a_trusted_source_through_the_test_seam_accepts_exactly_the_bound_scope() {
        if !have_ssh_keygen() {
            return;
        }
        let rig = Rig::new();
        let ok = rig.signed("ok.json", |_| {});
        assert_eq!(rig.trust(Decision::Approved, &ok, always), Trust::Verified);
        assert_eq!(rig.trust(Decision::Declined, &ok, always), Trust::Unverified);
        let declined = rig.signed("declined.json", |a| a["decision"] = Value::from("declined"));
        assert_eq!(rig.trust(Decision::Declined, &declined, always), Trust::Verified);
        assert_eq!(rig.trust(Decision::Approved, &declined, always), Trust::Unverified);
        let upper = rig.signed("upper.json", |a| a["revision"] = Value::from(REVISION.to_ascii_uppercase()));
        assert_eq!(rig.trust(Decision::Approved, &upper, always), Trust::Verified);
        let unbound: Vec<(&str, Box<dyn Fn(&mut Value)>)> = vec![
            ("wrong-goal", Box::new(|a| a["goal_id"] = Value::from("g-other"))),
            ("wrong-task", Box::new(|a| a["task_id"] = Value::from("t-other"))),
            ("swapped", Box::new(|a| {
                a["goal_id"] = Value::from("t-1");
                a["task_id"] = Value::from("g-1");
            })),
            ("wrong-revision", Box::new(|a| a["revision"] = Value::from("2222222222222222222222222222222222222222"))),
            ("short-sha", Box::new(|a| a["revision"] = Value::from(&REVISION[..7]))),
            ("wrong-request", Box::new(|a| a["request_id"] = Value::from("req-other"))),
            ("wrong-project", Box::new(|a| a["project"] = Value::from("other"))),
            ("wrong-schema", Box::new(|a| a["schema"] = Value::from("bee-uat-attestation/2"))),
        ];
        for (name, edit) in unbound {
            let reference = rig.signed(&format!("{name}.json"), edit);
            assert_eq!(rig.trust(Decision::Approved, &reference, always), Trust::Unverified, "{name}");
        }
        assert_eq!(rig.trust(Decision::Approved, "bee-uat-signed:whatever", always), Trust::Unverified);
        assert_eq!(rig.trust(Decision::Approved, "bee-uat-sig:", always), Trust::Unverified);
        let missing = format!("bee-uat-sig:{}", rig.outside.path().join("nope.json").display());
        assert_eq!(rig.trust(Decision::Approved, &missing, always), Trust::Dangling);
    }

    #[test]
    fn a_source_the_user_owns_or_can_reach_is_refused_even_with_valid_signatures() {
        if !have_ssh_keygen() {
            return;
        }
        let rig = Rig::new();
        let ok = rig.signed("ok.json", |_| {});
        let signers = rig.signers();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&signers, std::fs::Permissions::from_mode(0o444)).unwrap();
        assert_eq!(rig.trust(Decision::Approved, &ok, chain_protected), Trust::Unconfigured);
        std::fs::set_permissions(rig.outside.path(), std::fs::Permissions::from_mode(0o555)).unwrap();
        assert_eq!(rig.trust(Decision::Approved, &ok, chain_protected), Trust::Unconfigured);
        std::fs::set_permissions(rig.outside.path(), std::fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(rig.trust(Decision::Approved, &ok, chain_protected), Trust::Unconfigured);
    }

    #[test]
    fn the_ownership_rule_needs_the_file_and_every_ancestor_foreign_and_unwritable() {
        let root_owned = Path::new("/etc/passwd");
        let mine = tempfile::tempdir().unwrap();
        let own_file = mine.path().join("signers");
        std::fs::write(&own_file, "x").unwrap();
        assert!(!chain_protected(&own_file));
        let link = mine.path().join("link_to_own");
        std::os::unix::fs::symlink(&own_file, &link).unwrap();
        assert!(!chain_protected(&link.canonicalize().unwrap()));
        assert!(!chain_protected(mine.path()));
        // SAFETY: geteuid takes no arguments, touches no memory and cannot fail.
        let euid = unsafe { libc::geteuid() };
        if !root_owned.is_file() || euid == 0 {
            println!("SKIPPED: no root-owned file to stand in for another account's file, or the tests run as root");
            return;
        }
        assert!(chain_protected(root_owned));
        let link = mine.path().join("link_to_root_owned");
        std::os::unix::fs::symlink(root_owned, &link).unwrap();
        assert!(chain_protected(&link.canonicalize().unwrap()));
    }

    fn fake_verifier_dir() -> tempfile::TempDir {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let fake = dir.path().join("ssh-keygen");
        std::fs::write(&fake, "#!/bin/sh\nexit 0\n").unwrap();
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut attempts = 0;
        while let Err(e) = Proc::new(&fake).status() {
            attempts += 1;
            assert!(e.raw_os_error() == Some(libc::ETXTBSY) && attempts < 500, "the fake verifier never became executable: {e}");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        dir
    }

    #[test]
    fn a_fake_verifier_first_on_path_that_exits_zero_never_gives_a_verified_attestation() {
        if !have_ssh_keygen() {
            return;
        }
        let rig = Rig::new();
        let tampered = rig.signed("tampered.json", |_| {});
        let file = tampered.strip_prefix(f::REF_UAT_SIG).unwrap();
        let mut bytes = std::fs::read(file).unwrap();
        bytes.push(b' ');
        std::fs::write(file, bytes).unwrap();
        assert_eq!(rig.trust(Decision::Approved, &tampered, always), Trust::Unconfigured);
        let fake = fake_verifier_dir();
        let fake_exits_zero = Proc::new(fake.path().join("ssh-keygen")).status().unwrap().success();
        assert!(fake_exits_zero);
        let original = std::env::var_os("PATH").unwrap_or_default();
        let mut shadowed = OsString::from(fake.path());
        shadowed.push(":");
        shadowed.push(&original);
        let outcome = rig.trust_with_path(Decision::Approved, &tampered, always, &VERIFIER_CANDIDATES, Some(&shadowed));
        assert_eq!(outcome, Trust::Unconfigured);
    }

    #[test]
    fn a_verifier_the_user_owns_or_that_is_not_an_absolute_path_is_never_chosen() {
        if !have_ssh_keygen() {
            return;
        }
        let rig = Rig::new();
        let ok = rig.signed("ok.json", |_| {});
        let mine = fake_verifier_dir();
        let owned = mine.path().join("ssh-keygen");
        let owned_str = owned.to_str().unwrap();
        assert_eq!(protected_verifier(&[owned_str], chain_protected), None);
        assert_eq!(protected_verifier(&["ssh-keygen"], always), None);
        assert_eq!(protected_verifier(&["./ssh-keygen", "/nonexistent/ssh-keygen"], always), None);
        assert_eq!(rig.trust_via(Decision::Approved, &ok, always, &["ssh-keygen"]), Trust::Unconfigured);
        assert_eq!(rig.trust_via(Decision::Approved, &ok, always, &[owned_str]), Trust::Verified);
        assert_eq!(rig.trust_via(Decision::Approved, &ok, chain_protected, &[owned_str]), Trust::Unconfigured);
    }

    #[test]
    fn the_root_owned_verifier_is_chosen_and_still_verifies_a_good_signature() {
        if !have_ssh_keygen() {
            return;
        }
        // SAFETY: geteuid takes no arguments, touches no memory and cannot fail.
        let euid = unsafe { libc::geteuid() };
        if euid == 0 {
            println!("SKIPPED: the tests run as root, so no root-owned verifier is foreign");
            return;
        }
        let chosen = protected_verifier(&VERIFIER_CANDIDATES, chain_protected).expect("a root-owned ssh-keygen under root-owned directories");
        assert!(chosen.is_absolute() && chosen.is_file());
        let rig = Rig::new();
        let ok = rig.signed("ok.json", |_| {});
        assert_eq!(rig.trust(Decision::Approved, &ok, always), Trust::Verified);
    }
}
