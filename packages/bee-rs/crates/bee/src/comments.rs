#![allow(dead_code)]

use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Lang {
    Rust,
    Shell,
    Python,
    Ruby,
    Js,
    Go,
    Jvm,
    Swift,
    C,
    CSharp,
    Php,
    Dart,
}

const CODE_ROOTS: [&str; 4] = [
    "packages/bee/hooks/",
    "packages/bee/lib/",
    "scripts/",
    ".bee/verify/",
];

const VENDORED_DIRS: [&str; 7] =
    ["node_modules", "dist", "build", "vendor", "target", ".next", "coverage"];

const CRATE_ROOT: &str = "packages/bee-rs/crates/";

const LICENSE_MARKERS: [&str; 3] = ["Copyright", "SPDX-License-Identifier", "Licensed under"];

pub(crate) fn under_code_root(rel: &str) -> bool {
    if let Some(rest) = rel.strip_prefix(CRATE_ROOT)
        && let Some((krate, tail)) = rest.split_once('/')
            && !krate.is_empty() && tail.starts_with("src/") {
                return true;
            }
    CODE_ROOTS.iter().any(|root| rel.starts_with(root))
}

pub(crate) fn code_lang(rel: &str, first_line: &str) -> Option<Lang> {
    let name = rel.rsplit('/').next().unwrap_or(rel);
    match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => match ext {
            "rs" => Some(Lang::Rust),
            "sh" | "bash" => Some(Lang::Shell),
            "py" => Some(Lang::Python),
            _ => None,
        },
        _ => shebang_lang(first_line),
    }
}

fn shebang_lang(first_line: &str) -> Option<Lang> {
    let line = first_line.trim();
    if !line.starts_with("#!") {
        return None;
    }
    if line.contains("python") {
        return Some(Lang::Python);
    }
    if line.contains("bash") || line.contains("sh") {
        return Some(Lang::Shell);
    }
    None
}

pub(crate) fn guard_lang(rel: &str, first_line: &str) -> Option<Lang> {
    let name = rel.rsplit('/').next().unwrap_or(rel);
    match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => match ext {
            "rs" => Some(Lang::Rust),
            "js" | "jsx" | "mjs" | "cjs" | "ts" | "tsx" | "mts" | "cts" => Some(Lang::Js),
            "go" => Some(Lang::Go),
            "java" | "kt" | "scala" => Some(Lang::Jvm),
            "swift" => Some(Lang::Swift),
            "c" | "h" | "cc" | "cpp" | "hpp" => Some(Lang::C),
            "cs" => Some(Lang::CSharp),
            "php" => Some(Lang::Php),
            "dart" => Some(Lang::Dart),
            "sh" | "bash" => Some(Lang::Shell),
            "py" => Some(Lang::Python),
            "rb" => Some(Lang::Ruby),
            _ => None,
        },
        _ if first_line.starts_with("#!") && first_line.contains("ruby") => Some(Lang::Ruby),
        _ => shebang_lang(first_line),
    }
}

pub(crate) fn in_guard_scope(rel: &str) -> bool {
    let inner = match rel.strip_prefix(".bee/verify/") {
        Some(rest) => rest,
        None if rel.starts_with("docs/") || rel.starts_with(".bee/") => return false,
        None => rel,
    };
    let dirs = inner.rsplit_once('/').map_or("", |(dirs, _)| dirs);
    !dirs.split('/').any(|dir| VENDORED_DIRS.contains(&dir))
}

pub(crate) fn is_comment_line(lang: Lang, line: &str, in_block: &mut bool) -> bool {
    let trimmed = line.trim();
    match lang {
        Lang::Rust
        | Lang::Js
        | Lang::Go
        | Lang::Jvm
        | Lang::Swift
        | Lang::C
        | Lang::CSharp
        | Lang::Php
        | Lang::Dart => {
            if *in_block {
                if trimmed.contains("*/") {
                    *in_block = false;
                }
                return true;
            }
            if trimmed.starts_with("//") {
                return true;
            }
            let jsx_open = if lang == Lang::Js { trimmed.strip_prefix("{/*") } else { None };
            if let Some(rest) = trimmed.strip_prefix("/*").or(jsx_open) {
                *in_block = !rest.contains("*/");
                return true;
            }
            false
        }
        Lang::Shell | Lang::Python | Lang::Ruby => trimmed.starts_with('#'),
    }
}

pub(crate) fn is_exception(lang: Lang, line: &str, in_leading_block: bool) -> bool {
    let trimmed = line.trim();
    if trimmed.starts_with("#!") {
        return true;
    }
    if in_leading_block {
        return true;
    }
    lang == Lang::Rust && comment_text(trimmed).starts_with("SAFETY:")
}

pub(crate) fn guard_allows(lang: Lang, line: &str) -> bool {
    is_exception(lang, line, false) || is_tool_directive(lang, line)
}

fn is_tool_directive(lang: Lang, line: &str) -> bool {
    let trimmed = line.trim();
    let raw = trimmed.strip_prefix('{').unwrap_or(trimmed).trim_start();
    let text = comment_text(raw);
    let body = raw.trim_start_matches(['/', '*']).trim_start();
    let starts = |directives: &[&str]| directives.iter().any(|d| text.starts_with(d));
    let coding = || {
        let rest = text.trim_start_matches("-*-").trim_start();
        ["coding:", "coding=", "encoding:"].iter().any(|d| rest.starts_with(d))
    };
    match lang {
        Lang::Rust => false,
        Lang::Js => {
            raw.starts_with("/// <reference")
                || body.starts_with("#__PURE__")
                || body.starts_with("# sourceMappingURL")
                || (raw.starts_with("/*") && starts(&["global ", "globals "]))
                || text
                    .strip_prefix("webpack")
                    .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_uppercase()))
                || starts(&[
                    "eslint-",
                    "@ts-",
                    "biome-ignore",
                    "prettier-ignore",
                    "@jsx",
                    "istanbul ignore",
                    "c8 ignore",
                    "v8 ignore",
                    "noinspection",
                    "@flow",
                    "@__PURE__",
                    "@vite-ignore",
                ])
        }
        Lang::Go => {
            raw.starts_with("//go:")
                || raw.starts_with("// +build")
                || body.starts_with("#cgo")
                || starts(&["nolint", "noinspection"])
        }
        Lang::Jvm => starts(&["noinspection", "ktlint-disable"]),
        Lang::Swift => starts(&["swiftlint:"]),
        Lang::C => starts(&["clang-format", "NOLINT", "noinspection"]),
        Lang::CSharp => starts(&["noinspection"]),
        Lang::Php => starts(&["phpcs:", "@phpstan-", "noinspection"]),
        Lang::Dart => starts(&["ignore:", "ignore_for_file:"]),
        Lang::Shell => starts(&["shellcheck"]),
        Lang::Python => {
            coding()
                || starts(&[
                    "type:", "noqa", "pylint:", "mypy:", "ruff:", "fmt:", "isort:", "pragma:",
                ])
        }
        Lang::Ruby => coding() || starts(&["frozen_string_literal", "rubocop:"]),
    }
}

fn comment_text(trimmed: &str) -> &str {
    trimmed.trim_start_matches(['/', '*', '!', '#']).trim()
}

fn leading_license_lines(lang: Lang, text: &str) -> usize {
    let mut in_block = false;
    let mut started = false;
    let mut last = 0usize;
    let mut body = String::new();
    for (index, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        let comment = is_comment_line(lang, line, &mut in_block);
        if !started {
            if trimmed.is_empty() || trimmed.starts_with("#!") {
                continue;
            }
            if !comment {
                return 0;
            }
            started = true;
        } else if !comment {
            break;
        }
        body.push_str(trimmed);
        body.push('\n');
        last = index + 1;
    }
    if LICENSE_MARKERS.iter().any(|marker| body.contains(marker)) {
        last
    } else {
        0
    }
}

pub(crate) fn count_comment_lines(lang: Lang, text: &str) -> usize {
    comment_lines(lang, text).len()
}

pub(crate) fn comment_lines(lang: Lang, text: &str) -> Vec<(usize, String)> {
    let license_lines = leading_license_lines(lang, text);
    let mut in_block = false;
    let mut out = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let number = index + 1;
        if !is_comment_line(lang, line, &mut in_block) {
            continue;
        }
        if is_exception(lang, line, number <= license_lines) {
            continue;
        }
        out.push((number, line.trim().to_string()));
    }
    out
}

pub(crate) fn added_comment_lines(lang: Lang, old: &str, new: &str) -> Vec<(usize, String)> {
    let mut held: HashMap<String, usize> = HashMap::new();
    for (_, text) in comment_lines(lang, old) {
        *held.entry(text).or_insert(0) += 1;
    }
    let mut out = Vec::new();
    for (number, text) in comment_lines(lang, new) {
        match held.get_mut(&text) {
            Some(count) if *count > 0 => *count -= 1,
            _ if is_tool_directive(lang, &text) => {}
            _ => out.push((number, text)),
        }
    }
    out
}

pub(crate) fn walk_code_files(root: &Path) -> Vec<(String, Lang)> {
    let mut paths = Vec::new();
    for start in CODE_ROOTS.iter().chain(std::iter::once(&CRATE_ROOT)) {
        walk(&root.join(start.trim_end_matches('/')), &mut paths);
    }
    let mut out: Vec<(String, Lang)> = Vec::new();
    for path in paths {
        let rel = crate::path_identity::strip_root_lexical(&path, root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        if !under_code_root(&rel) {
            continue;
        }
        if let Some(lang) = file_lang(&rel, &path) {
            out.push((rel, lang));
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out.dedup_by(|a, b| a.0 == b.0);
    out
}

fn file_lang(rel: &str, path: &Path) -> Option<Lang> {
    if let Some(lang) = code_lang(rel, "") {
        return Some(lang);
    }
    code_lang(rel, &first_line(path))
}

fn first_line(path: &Path) -> String {
    let Ok(bytes) = std::fs::read(path) else {
        return String::new();
    };
    let head = &bytes[..bytes.len().min(256)];
    String::from_utf8_lossy(head).lines().next().unwrap_or("").to_string()
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = entries.filter_map(Result::ok).collect();
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else { continue };
        if kind.is_dir() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if matches!(name.as_ref(), "target" | "node_modules" | ".git") {
                continue;
            }
            walk(&path, out);
        } else if kind.is_file() {
            out.push(path);
        }
    }
}
