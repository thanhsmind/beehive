use super::{Key, Pin, ProjectFiles, Spec};
use std::ffi::OsString;
use std::path::Path;

fn search_path(folder: &Path, _: &[(&'static str, &Path)]) -> OsString {
    folder.join("bin").into_os_string()
}

fn environment(_: &Path) -> Vec<(&'static str, OsString)> {
    [
        ("GOPROXY", "off"),
        ("GOTOOLCHAIN", "local"),
        ("GOENV", "off"),
        ("GOPACKAGESDRIVER", "off"),
        ("CGO_ENABLED", "0"),
        ("GOFLAGS", ""),
    ]
    .into_iter()
    .map(|(key, value)| (key, OsString::from(value)))
    .collect()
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
    outline_search: r"^(func|type|var|const)\b",
    #[cfg(unix)]
    reader: None,
};
