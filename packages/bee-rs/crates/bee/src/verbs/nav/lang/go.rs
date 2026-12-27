use super::{Key, Pin, ProjectFiles, Spec};
use std::ffi::OsString;
use std::path::Path;

fn search_path(folder: &Path, _: &[(&'static str, &Path)]) -> OsString {
    folder.join("bin").into_os_string()
}

fn environment(folder: &Path) -> Vec<(&'static str, OsString)> {
    let user_path = std::env::var_os("GOPATH")
        .filter(|held| !held.is_empty())
        .unwrap_or_else(|| Path::new(&std::env::var_os("HOME").unwrap_or_default()).join("go").into_os_string());
    let user_modules = std::env::var_os("GOMODCACHE").filter(|held| !held.is_empty()).unwrap_or_else(|| {
        let first = std::env::split_paths(&user_path).next().unwrap_or_default();
        first.join("pkg/mod").into_os_string()
    });
    let filled = std::fs::read_dir(&user_modules).is_ok_and(|mut held| held.next().is_some());
    let user_modules = if filled { user_modules } else { folder.join("modules").into_os_string() };
    let mut found: Vec<(&'static str, OsString)> = [
        ("GOPROXY", "off"),
        ("GOTOOLCHAIN", "local"),
        ("GOENV", "off"),
        ("GOPACKAGESDRIVER", "off"),
        ("CGO_ENABLED", "0"),
        ("GOFLAGS", ""),
    ]
    .into_iter()
    .map(|(key, value)| (key, OsString::from(value)))
    .collect();
    found.extend([
        ("HOME", folder.join("home").into_os_string()),
        ("GOCACHE", folder.join("gocache").into_os_string()),
        ("GOPLSCACHE", folder.join("gopls").into_os_string()),
        ("GOPATH", user_path),
        ("GOMODCACHE", user_modules),
    ]);
    found
}

pub(super) const SPEC: Spec = Spec {
    word: "go",
    languages: &[("go", &["go"])],
    keys: &[
        Key { name: "gopls", pin: Pin::Printed("v0.25.0"), asks: &["version"], linked: true, rustup_refused: false },
        Key { name: "go", pin: Pin::Any, asks: &["version"], linked: true, rustup_refused: false },
    ],
    server: "gopls v0.25.0",
    project_files: ProjectFiles::OnDisk(&["go.mod", "go.sum", "go.work", "go.work.sum"]),
    search_path,
    private_path: true,
    environment,
    home_files: &[(".config/go/telemetry/mode", "off\n"), ("Library/Application Support/go/telemetry/mode", "off\n")],
    outline_search: r"^(func|type|var|const)\b",
    #[cfg(unix)]
    reader: Some(&reading::Go),
};

#[cfg(unix)]
mod reading;
