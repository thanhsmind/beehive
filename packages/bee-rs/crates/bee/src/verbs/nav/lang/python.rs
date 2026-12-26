use super::{Key, Pin, ProjectFiles, Spec};
use std::ffi::OsString;
use std::path::Path;

fn search_path(folder: &Path, _: &[(&'static str, &Path)]) -> OsString {
    folder.join("bin").into_os_string()
}

fn environment(_: &Path) -> Vec<(&'static str, OsString)> {
    Vec::new()
}

pub(super) const SPEC: Spec = Spec {
    word: "python",
    languages: &[("python", &["py", "pyi"])],
    keys: &[
        Key { name: "node", pin: Pin::Any, asks: &["--version"], linked: false, rustup_refused: false },
        Key { name: "pyright", pin: Pin::Beside("1.1.403"), asks: &[], linked: false, rustup_refused: false },
    ],
    server: "pyright 1.1.403",
    project_files: ProjectFiles::OnDisk(&["pyproject.toml", "pyrightconfig.json", "setup.cfg", "setup.py"]),
    search_path,
    private_path: true,
    environment,
    home_files: &[],
    outline_search: r"^\s*(async\s+)?(def|class)\b",
    #[cfg(unix)]
    reader: Some(&reading::Python),
};

#[cfg(unix)]
mod reading;
