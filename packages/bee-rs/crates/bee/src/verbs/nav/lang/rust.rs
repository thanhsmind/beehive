use super::{Key, Pin, ProjectFiles, Spec};
use std::ffi::OsString;
use std::path::Path;

fn search_path(folder: &Path, _: &[(&'static str, &Path)]) -> OsString {
    folder.join("bin").into_os_string()
}

fn environment(folder: &Path) -> Vec<(&'static str, OsString)> {
    let cargo_home = std::env::var_os("CARGO_HOME")
        .unwrap_or_else(|| Path::new(&std::env::var_os("HOME").unwrap_or_default()).join(".cargo").into_os_string());
    vec![("HOME", folder.join("home").into_os_string()), ("CARGO_HOME", cargo_home)]
}

pub(super) const SPEC: Spec = Spec {
    word: "rust",
    languages: &[("rust", &["rs"])],
    keys: &[
        Key {
            name: "rust_analyzer",
            pin: Pin::Printed("0.3.3162-standalone"),
            asks: &["--version"],
            linked: false,
            rustup_refused: true,
        },
        Key { name: "cargo", pin: Pin::Any, asks: &["--version"], linked: true, rustup_refused: true },
        Key { name: "rustc", pin: Pin::Any, asks: &["--version"], linked: true, rustup_refused: true },
    ],
    server: "rust-analyzer 0.3.3162",
    project_files: ProjectFiles::OnDisk(&[
        "Cargo.toml",
        "Cargo.lock",
        "rust-toolchain",
        "rust-toolchain.toml",
        "rust-analyzer.toml",
        "rust-project.json",
        ".cargo/config",
        ".cargo/config.toml",
    ]),
    search_path,
    private_path: true,
    environment,
    home_files: &[],
    outline_search: r"^\s*(pub(\([^)]*\))?\s+)?(async\s+)?(unsafe\s+)?(fn|struct|enum|trait|impl|type|const|static|mod)\b",
    #[cfg(unix)]
    reader: Some(&reading::Rust),
};

#[cfg(unix)]
mod reading;
