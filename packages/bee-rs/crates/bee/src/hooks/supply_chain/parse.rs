#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ecosystem {
    Npm,
    PyPi,
    CratesIo,
    Go,
    RubyGems,
}

impl Ecosystem {
    pub fn osv_name(self) -> &'static str {
        match self {
            Ecosystem::Npm => "npm",
            Ecosystem::PyPi => "PyPI",
            Ecosystem::CratesIo => "crates.io",
            Ecosystem::Go => "Go",
            Ecosystem::RubyGems => "RubyGems",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpecKind {
    Registry,
    Git,
    Url,
    Path,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstallSpec {
    pub ecosystem: Ecosystem,
    pub name: String,
    pub version: Option<String>,
    pub kind: SpecKind,
    pub raw: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Parsed {
    pub package_manager: bool,
    pub private_index: bool,
    pub specs: Vec<InstallSpec>,
}

const INDEX_FLAGS: [&str; 4] = ["--registry", "--index-url", "--extra-index-url", "-i"];

const VALUE_FLAGS: [&str; 26] = [
    "-r",
    "--requirement",
    "-c",
    "--constraint",
    "-e",
    "--editable",
    "-t",
    "--target",
    "--prefix",
    "--cache-dir",
    "--python",
    "-p",
    "--package",
    "--registry",
    "--index-url",
    "--extra-index-url",
    "-i",
    "--git",
    "--branch",
    "--tag",
    "--rev",
    "--path",
    "-F",
    "--features",
    "--root",
    "--bin",
];

const WRAPPERS: [&str; 6] = ["sudo", "env", "time", "nohup", "command", "exec"];

pub fn parse_command(command: &str) -> Parsed {
    let mut parsed = Parsed::default();
    for segment in split_segments(command) {
        parse_segment(&segment, &mut parsed);
    }
    parsed
}

fn split_segments(command: &str) -> Vec<Vec<String>> {
    let mut segments: Vec<Vec<String>> = Vec::new();
    let mut tokens: Vec<String> = Vec::new();
    let mut word = String::new();
    let mut in_word = false;
    let mut quote: Option<char> = None;
    let mut chars = command.chars().peekable();
    let flush_word = |word: &mut String, in_word: &mut bool, tokens: &mut Vec<String>| {
        if *in_word {
            tokens.push(std::mem::take(word));
            *in_word = false;
        }
    };
    while let Some(c) = chars.next() {
        if let Some(q) = quote {
            if c == q {
                quote = None;
            } else if c == '\\' && q == '"' {
                if let Some(next) = chars.next() {
                    word.push(next);
                }
            } else {
                word.push(c);
            }
            continue;
        }
        match c {
            '\'' | '"' => {
                quote = Some(c);
                in_word = true;
            }
            '\\' => {
                if let Some(next) = chars.next() {
                    word.push(next);
                    in_word = true;
                }
            }
            ' ' | '\t' | '\r' => flush_word(&mut word, &mut in_word, &mut tokens),
            '\n' | ';' | '|' | '&' => {
                flush_word(&mut word, &mut in_word, &mut tokens);
                if matches!(c, '|' | '&') && chars.peek() == Some(&c) {
                    chars.next();
                }
                if !tokens.is_empty() {
                    segments.push(std::mem::take(&mut tokens));
                }
            }
            _ => {
                word.push(c);
                in_word = true;
            }
        }
    }
    flush_word(&mut word, &mut in_word, &mut tokens);
    if !tokens.is_empty() {
        segments.push(tokens);
    }
    segments
}

fn basename(token: &str) -> &str {
    token.rsplit('/').next().unwrap_or(token)
}

fn is_env_assignment(token: &str) -> bool {
    match token.split_once('=') {
        Some((key, _)) => {
            !key.is_empty()
                && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                && !key.starts_with(|c: char| c.is_ascii_digit())
        }
        None => false,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Shape {
    Install,
    Runner,
}

struct Matched {
    ecosystem: Ecosystem,
    shape: Shape,
    rest_from: usize,
}

fn match_manager(tokens: &[String]) -> Option<Matched> {
    let head = basename(tokens.first()?);
    let sub = |i: usize| tokens.get(i).map(String::as_str);
    let make = |ecosystem, shape, rest_from| Some(Matched { ecosystem, shape, rest_from });
    match head {
        "npm" | "pnpm" | "yarn" | "bun" => match sub(1)? {
            "install" | "add" | "i" => make(Ecosystem::Npm, Shape::Install, 2),
            "dlx" if head == "pnpm" || head == "yarn" => make(Ecosystem::Npm, Shape::Runner, 2),
            _ => None,
        },
        "npx" | "bunx" => make(Ecosystem::Npm, Shape::Runner, 1),
        "pip" | "pip3" => match sub(1)? {
            "install" => make(Ecosystem::PyPi, Shape::Install, 2),
            _ => None,
        },
        "python" | "python3" => match (sub(1)?, sub(2)?, sub(3)?) {
            ("-m", "pip", "install") => make(Ecosystem::PyPi, Shape::Install, 4),
            _ => None,
        },
        "uv" => match (sub(1)?, sub(2)) {
            ("add", _) => make(Ecosystem::PyPi, Shape::Install, 2),
            ("pip", Some("install")) => make(Ecosystem::PyPi, Shape::Install, 3),
            _ => None,
        },
        "uvx" => make(Ecosystem::PyPi, Shape::Runner, 1),
        "pipx" => match sub(1)? {
            "install" => make(Ecosystem::PyPi, Shape::Install, 2),
            "run" => make(Ecosystem::PyPi, Shape::Runner, 2),
            _ => None,
        },
        "cargo" => match sub(1)? {
            "add" | "install" => make(Ecosystem::CratesIo, Shape::Install, 2),
            _ => None,
        },
        "go" => match sub(1)? {
            "get" | "install" => make(Ecosystem::Go, Shape::Install, 2),
            _ => None,
        },
        "gem" => match sub(1)? {
            "install" => make(Ecosystem::RubyGems, Shape::Install, 2),
            _ => None,
        },
        _ => None,
    }
}

fn parse_segment(tokens: &[String], parsed: &mut Parsed) {
    let mut start = 0;
    while start < tokens.len()
        && (is_env_assignment(&tokens[start]) || WRAPPERS.contains(&basename(&tokens[start])))
    {
        start += 1;
    }
    let tokens = &tokens[start..];
    let Some(matched) = match_manager(tokens) else {
        return;
    };
    parsed.package_manager = true;
    let rest = &tokens[matched.rest_from..];
    if rest.iter().any(|t| is_index_flag(t)) {
        parsed.private_index = true;
    }
    let mut flag_version: Option<String> = None;
    let mut source_override: Option<SpecKind> = None;
    let mut positional: Vec<&str> = Vec::new();
    let mut i = 0;
    while i < rest.len() {
        let token = rest[i].as_str();
        if token == "--" {
            positional.extend(rest[i + 1..].iter().map(String::as_str));
            break;
        }
        if token.starts_with('-') && token.len() > 1 {
            if let Some((name, value)) = token.split_once('=')
                && name.starts_with("--")
            {
                capture_flag(matched.ecosystem, name, value, &mut flag_version, &mut source_override);
            } else if takes_value(matched.ecosystem, token) {
                if let Some(value) = rest.get(i + 1) {
                    capture_flag(matched.ecosystem, token, value, &mut flag_version, &mut source_override);
                }
                i += 1;
            }
            i += 1;
            continue;
        }
        positional.push(token);
        i += 1;
    }
    if matched.shape == Shape::Runner {
        positional.truncate(1);
    }
    for raw in positional {
        let mut spec = parse_spec(matched.ecosystem, raw);
        if spec.version.is_none()
            && spec.kind == SpecKind::Registry
            && let Some(v) = &flag_version
            && is_exact(matched.ecosystem, v)
        {
            spec.version = Some(normalize_version(matched.ecosystem, v));
        }
        if spec.kind == SpecKind::Registry
            && let Some(kind) = source_override
        {
            spec.kind = kind;
        }
        parsed.specs.push(spec);
    }
}

fn is_index_flag(token: &str) -> bool {
    INDEX_FLAGS.iter().any(|flag| {
        token == *flag || (flag.starts_with("--") && token.starts_with(&format!("{flag}=")))
    })
}

fn takes_value(ecosystem: Ecosystem, flag: &str) -> bool {
    if VALUE_FLAGS.contains(&flag) {
        return true;
    }
    match ecosystem {
        Ecosystem::RubyGems => matches!(flag, "-v" | "--version" | "-i" | "-n" | "--source" | "-s"),
        Ecosystem::CratesIo => matches!(flag, "--version" | "--vers"),
        _ => false,
    }
}

fn capture_flag(
    ecosystem: Ecosystem,
    flag: &str,
    value: &str,
    version: &mut Option<String>,
    source: &mut Option<SpecKind>,
) {
    match (ecosystem, flag) {
        (Ecosystem::RubyGems, "-v" | "--version") | (Ecosystem::CratesIo, "--version" | "--vers") => {
            *version = Some(value.to_string());
        }
        (_, "--git") => *source = Some(SpecKind::Git),
        (_, "--path") => *source = Some(SpecKind::Path),
        _ => {}
    }
}

fn parse_spec(ecosystem: Ecosystem, raw: &str) -> InstallSpec {
    let make = |name: &str, version: Option<String>, kind: SpecKind| InstallSpec {
        ecosystem,
        name: name.to_string(),
        version,
        kind,
        raw: raw.to_string(),
    };
    if let Some(kind) = non_registry_kind(ecosystem, raw) {
        return make(raw, None, kind);
    }
    let (name, version) = match ecosystem {
        Ecosystem::Npm => split_at_version(raw, true),
        Ecosystem::CratesIo => split_at_version(raw, false),
        Ecosystem::Go => split_at_version(raw, false),
        Ecosystem::RubyGems => split_gem(raw),
        Ecosystem::PyPi => split_pypi(raw),
    };
    if name.is_empty() {
        return make(raw, None, SpecKind::Path);
    }
    let version = version
        .filter(|v| is_exact(ecosystem, v))
        .map(|v| normalize_version(ecosystem, &v));
    make(&name, version, SpecKind::Registry)
}

fn non_registry_kind(ecosystem: Ecosystem, raw: &str) -> Option<SpecKind> {
    const GIT_PREFIXES: [&str; 9] = [
        "git+", "git://", "git@", "github:", "gitlab:", "bitbucket:", "ssh://", "gist:", "git:",
    ];
    if GIT_PREFIXES.iter().any(|p| raw.starts_with(p)) {
        return Some(SpecKind::Git);
    }
    if raw.starts_with("http://") || raw.starts_with("https://") {
        return Some(SpecKind::Url);
    }
    if raw.starts_with("file:")
        || raw.starts_with("link:")
        || raw.starts_with("workspace:")
        || raw.starts_with('.')
        || raw.starts_with('/')
        || raw.starts_with('~')
    {
        return Some(SpecKind::Path);
    }
    let archive = [".tgz", ".tar.gz", ".whl", ".zip", ".tar", ".gem", ".crate"];
    if archive.iter().any(|ext| raw.ends_with(ext)) {
        return Some(SpecKind::Path);
    }
    if ecosystem == Ecosystem::Npm && !raw.starts_with('@') && raw.contains('/') {
        return Some(SpecKind::Git);
    }
    None
}

fn split_at_version(raw: &str, scoped_ok: bool) -> (String, Option<String>) {
    let search_from = if scoped_ok && raw.starts_with('@') { 1 } else { 0 };
    match raw[search_from..].find('@') {
        Some(pos) => {
            let at = search_from + pos;
            (raw[..at].to_string(), Some(raw[at + 1..].to_string()))
        }
        None => (raw.to_string(), None),
    }
}

fn split_gem(raw: &str) -> (String, Option<String>) {
    match raw.split_once(':') {
        Some((name, version)) => (name.to_string(), Some(version.to_string())),
        None => (raw.to_string(), None),
    }
}

fn split_pypi(raw: &str) -> (String, Option<String>) {
    let name_end = raw
        .find(['=', '<', '>', '~', '!', '@', '[', ';', ' '])
        .unwrap_or(raw.len());
    let name = raw[..name_end].to_string();
    let rest = &raw[name_end..];
    let rest = match rest.find(']') {
        Some(close) if rest.starts_with('[') => &rest[close + 1..],
        _ => rest,
    };
    let version = if let Some(v) = rest.strip_prefix("===").or_else(|| rest.strip_prefix("==")) {
        Some(v.split([',', ';', ' ']).next().unwrap_or("").to_string())
    } else {
        rest.strip_prefix('@').map(|v| v.to_string())
    };
    (name, version)
}

fn normalize_version(ecosystem: Ecosystem, version: &str) -> String {
    let trimmed = version.trim_start_matches('=');
    match ecosystem {
        Ecosystem::Go | Ecosystem::Npm | Ecosystem::CratesIo => {
            trimmed.strip_prefix('v').unwrap_or(trimmed).to_string()
        }
        _ => trimmed.to_string(),
    }
}

fn is_exact(ecosystem: Ecosystem, version: &str) -> bool {
    let v = version.trim_start_matches('=');
    let v = match ecosystem {
        Ecosystem::PyPi => return !v.is_empty() && !v.contains('*') && v.starts_with(|c: char| c.is_ascii_digit()),
        Ecosystem::Go | Ecosystem::Npm | Ecosystem::CratesIo => v.strip_prefix('v').unwrap_or(v),
        Ecosystem::RubyGems => v,
    };
    let core = v.split(['-', '+']).next().unwrap_or("");
    let parts: Vec<&str> = core.split('.').collect();
    let numeric = parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()));
    if ecosystem == Ecosystem::RubyGems {
        return numeric;
    }
    numeric && parts.len() == 3
}
