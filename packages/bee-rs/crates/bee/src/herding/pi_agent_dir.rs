use serde_json::json;
use std::path::{Path, PathBuf};

#[cfg(unix)]
fn create_symlink(source: &Path, target: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(source, target)
}

#[cfg(windows)]
fn create_symlink(source: &Path, target: &Path) -> std::io::Result<()> {
    if source.is_dir() {
        std::os::windows::fs::symlink_dir(source, target)
    } else {
        std::os::windows::fs::symlink_file(source, target)
    }
}

fn unlink_symlink(path: &Path) {
    if std::fs::remove_file(path).is_err() {
        let _ = std::fs::remove_dir(path);
    }
}

fn ensure_symlink(src: &Path, dst: &Path, notes: &mut Vec<String>) -> Result<(), String> {
    match std::fs::symlink_metadata(dst) {
        Ok(meta) => {
            if meta.file_type().is_symlink() {
                let matches = std::fs::read_link(dst)
                    .map(|target| target == src)
                    .unwrap_or(false);
                if !matches {
                    unlink_symlink(dst);
                    create_symlink(src, dst).map_err(|e| {
                        format!("could not create symlink at {}: {e}", dst.display())
                    })?;
                }
            } else {
                notes.push(format!(
                    "existing real {} at {} was not replaced with symlink to {}",
                    if meta.is_dir() { "directory" } else { "file" },
                    dst.display(),
                    src.display()
                ));
            }
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            create_symlink(src, dst).map_err(|e| {
                format!("could not create symlink at {}: {e}", dst.display())
            })?;
        }
        Err(err) => {
            return Err(format!("could not inspect {}: {err}", dst.display()));
        }
    }
    Ok(())
}

pub fn ensure_pi_agent_dir(
    main_root: &Path,
    agent: &str,
    home: &Path,
) -> Result<(PathBuf, Vec<String>), String> {
    let agent_dir = main_root.join(".bee").join("runtime").join("pi-agent").join(agent);
    std::fs::create_dir_all(&agent_dir)
        .map_err(|e| format!("could not create {}: {e}", agent_dir.display()))?;

    let skills_dir = agent_dir.join("skills");
    if !skills_dir.exists() {
        std::fs::create_dir_all(&skills_dir)
            .map_err(|e| format!("could not create {}: {e}", skills_dir.display()))?;
    }

    let extensions_dir = agent_dir.join("extensions");
    if !extensions_dir.exists() {
        std::fs::create_dir_all(&extensions_dir)
            .map_err(|e| format!("could not create {}: {e}", extensions_dir.display()))?;
    }

    let desired_settings = json!({
        "defaultProjectTrust": "always",
        "quietStartup": true
    });
    let settings_file = agent_dir.join("settings.json");
    let needs_settings_write = match std::fs::read_to_string(&settings_file) {
        Ok(raw) => match serde_json::from_str::<serde_json::Value>(&raw) {
            Ok(val) => val != desired_settings,
            Err(_) => true,
        },
        Err(_) => true,
    };
    if needs_settings_write {
        crate::fsutil::write_json_atomic(&settings_file, &desired_settings)
            .map_err(|e| format!("could not write {}: {e}", settings_file.display()))?;
    }

    let mut notes = Vec::new();
    let pi_agent_home = home.join(".pi").join("agent");
    let auth_src = pi_agent_home.join("auth.json");
    if !auth_src.exists() {
        return Err(format!(
            "missing auth.json at {} — FIX: log in with pi once",
            auth_src.display()
        ));
    }
    ensure_symlink(&auth_src, &agent_dir.join("auth.json"), &mut notes)?;

    for name in ["models.json", "models-store.json", "npm"] {
        let src = pi_agent_home.join(name);
        if src.exists() {
            ensure_symlink(&src, &agent_dir.join(name), &mut notes)?;
        }
    }

    Ok((agent_dir, notes))
}
