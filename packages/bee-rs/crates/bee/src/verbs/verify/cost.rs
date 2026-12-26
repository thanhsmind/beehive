use super::map::Start;
use super::packages::join;
use serde_json::Value;
use std::collections::BTreeSet;

const DEPTH: usize = 5;
const VALUE_FLAGS: [&str; 22] = [
    "-C", "-c", "-f", "-p", "--prefix", "--cwd", "--project-directory", "--file", "--dir", "--filter", "-w", "--workspace", "--env-file", "--profile",
    "--manifest-path", "-j", "--jobs", "--target", "--target-dir", "--features", "--color", "--config",
];
const WRAPPERS: [&str; 13] = ["exec", "time", "env", "nohup", "then", "do", "else", "sudo", "nice", "npx", "bunx", "xargs", "timeout"];

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Sign {
    pub(crate) file: Option<String>,
    pub(crate) line: usize,
    pub(crate) start: Start,
}

impl Sign {
    pub(crate) fn place(&self) -> String {
        match &self.file {
            Some(file) => format!("{file}:{}", self.line),
            None => format!("the command:{}", self.line),
        }
    }
}

pub(crate) struct Project<'a> {
    pub(crate) read: &'a dyn Fn(&str) -> Option<String>,
    pub(crate) package_dir: &'a dyn Fn(&str) -> Option<String>,
}

struct Walk<'a> {
    project: &'a Project<'a>,
    signs: BTreeSet<Sign>,
    seen: BTreeSet<String>,
}

struct Source<'a> {
    file: Option<&'a str>,
    line: usize,
    depth: usize,
}

pub(crate) fn scan(command: &str, project: &Project) -> Vec<Sign> {
    let mut walk = Walk { project, signs: BTreeSet::new(), seen: BTreeSet::new() };
    let mut cwd = String::new();
    for (number, line) in numbered(command) {
        walk.line(&line, &Source { file: None, line: number, depth: 0 }, &mut cwd, "");
    }
    walk.signs.into_iter().collect()
}

fn segments(line: &str, script_dir: &str) -> Vec<Vec<String>> {
    let here = if script_dir.is_empty() { "." } else { script_dir };
    let mut text = line.to_string();
    for own in ["$(dirname \"$0\")", "$(dirname $0)", "$(dirname \"${BASH_SOURCE[0]}\")", "${0%/*}", "${BASH_SOURCE%/*}"] {
        text = text.replace(own, here);
    }
    let text = text.replace("$(", ";").replace("&&", ";").replace("||", ";").replace(['|', '&'], ";");
    text.split(';')
        .map(|part| {
            part.replace(['\'', '"', '`', ',', '[', ']', '(', ')', '{', '}'], " ")
                .split_whitespace()
                .map(str::to_string)
                .collect::<Vec<_>>()
        })
        .filter(|tokens| !tokens.is_empty())
        .collect()
}

fn base_name(token: &str) -> &str {
    token.rsplit('/').next().unwrap_or(token)
}

fn operands(rest: &[String]) -> Vec<&str> {
    let mut out = Vec::new();
    let mut words = rest.iter();
    while let Some(word) = words.next() {
        if VALUE_FLAGS.contains(&word.as_str()) {
            words.next();
        } else if !word.starts_with('-') && !word.contains('=') {
            out.push(word.as_str());
        }
    }
    out
}

fn flag_value<'a>(rest: &'a [String], names: &[&str]) -> Option<&'a str> {
    rest.iter().enumerate().find_map(|(i, word)| {
        if names.contains(&word.as_str()) {
            return rest.get(i + 1).map(String::as_str);
        }
        word.split_once('=').filter(|(name, _)| names.contains(name)).map(|(_, value)| value)
    })
}

fn remote(word: &str) -> bool {
    word.split_once("://").is_some_and(|(_, rest)| !["localhost", "127.0.0.1", "0.0.0.0", "[::1]", "::1"].iter().any(|local| rest.starts_with(local)))
}

fn signs_at(tokens: &[String], at: usize) -> Vec<Start> {
    let rest = &tokens[at + 1..];
    let mut words = operands(rest);
    words.retain(|w| !w.starts_with('+'));
    let first = words.first().copied().unwrap_or("");
    let second = words.get(1).copied().unwrap_or("");
    let has = |flag: &str| rest.iter().any(|w| w == flag);
    let name = base_name(&tokens[at]);
    let mut out = Vec::new();
    match name {
        "npm" | "pnpm" if matches!(first, "ci" | "install" | "i" | "add") => out.push(Start::Install),
        "yarn" if matches!(first, "install" | "add") || (at == 0 && first.is_empty()) => out.push(Start::Install),
        "bun" if matches!(first, "install" | "add" | "i") => out.push(Start::Install),
        "pip" | "pip3" | "brew" | "apt" | "apt-get" | "gem" | "poetry" | "bundle" if first == "install" => out.push(Start::Install),
        "uv" if matches!(first, "sync" | "pip") => out.push(Start::Install),
        "composer" if first == "install" => out.push(Start::Install),
        "cargo" => match first {
            "install" => out.push(Start::Install),
            "build" | "run" | "check" | "clippy" => out.push(Start::Build),
            "test" | "nextest" => {
                out.push(Start::Build);
                let narrowed = ["-p", "--package", "--test", "--bin", "--lib", "--example"].iter().any(|f| has(f));
                if !narrowed && words.iter().all(|w| w.starts_with('+') || matches!(*w, "test" | "nextest" | "run")) {
                    out.push(Start::FullSuite);
                }
            }
            _ => {}
        },
        "go" => match first {
            "build" | "run" => out.push(Start::Build),
            "get" | "install" => out.push(Start::Install),
            "test" if words.contains(&"./...") => out.push(Start::FullSuite),
            _ => {}
        },
        "tsc" | "webpack" | "mvn" | "gradle" | "gradlew" => out.push(Start::Build),
        "vite" | "next" if first == "build" => out.push(Start::Build),
        "git" => match first {
            "clone" => out.push(Start::Clone),
            "worktree" if second == "add" => out.push(Start::Clone),
            "fetch" | "pull" | "push" => out.push(Start::Network),
            _ => {}
        },
        "gh" if first == "repo" && second == "clone" => out.push(Start::Clone),
        "docker" | "podman" | "docker-compose" => {
            let verb = if first == "compose" { second } else { first };
            match verb {
                "up" | "run" | "start" => out.push(Start::Stack),
                "build" => out.push(Start::Build),
                "pull" => out.push(Start::Network),
                _ => {}
            }
        }
        "kubectl" if first == "apply" => out.push(Start::Stack),
        "tilt" | "vagrant" if first == "up" => out.push(Start::Stack),
        "supabase" if first == "start" => out.push(Start::Stack),
        "playwright" if first == "test" => out.push(Start::E2e),
        "cypress" if matches!(first, "run" | "open") => out.push(Start::E2e),
        "wdio" | "testcafe" | "nightwatch" => out.push(Start::E2e),
        "claude" if has("-p") || has("--print") => out.push(Start::Worker),
        "codex" if first == "exec" => out.push(Start::Worker),
        "paseo" if first == "run" => out.push(Start::Worker),
        "pm2" if first == "start" => out.push(Start::Worker),
        "celery" if words.contains(&"worker") => out.push(Start::Worker),
        "bee" => match first {
            "onboard" => out.push(Start::Install),
            "verify" if second == "affected" => out.push(Start::E2e),
            "verdict" if second == "run" => out.push(Start::E2e),
            "herding" | "dispatch" => out.push(Start::Worker),
            "deep-verify" => out.push(Start::FullSuite),
            "test" if !has("--affected") => out.push(Start::FullSuite),
            "verify" if second == "full" => out.push(Start::FullSuite),
            _ => {}
        },
        "pytest" | "jest" | "mocha" if at == 0 && words.is_empty() => out.push(Start::FullSuite),
        "vitest" if at == 0 && words.iter().all(|w| *w == "run") => out.push(Start::FullSuite),
        "curl" | "wget" if rest.iter().any(|w| remote(w)) => out.push(Start::Network),
        "ssh" | "scp" if at == 0 => out.push(Start::Network),
        _ => {}
    }
    if (name.starts_with("drive") || name.starts_with("control-")) && has("--full") {
        out.push(Start::E2e);
    }
    out
}

pub(crate) fn process_starts(argv: &[String]) -> Vec<Start> {
    let titled;
    let argv = match argv {
        [one] if one.contains(' ') => {
            titled = one.split_whitespace().map(str::to_string).collect::<Vec<_>>();
            &titled
        }
        _ => argv,
    };
    let interpreted = argv.first().is_some_and(|w| matches!(base_name(w), "sh" | "bash" | "dash" | "zsh" | "node" | "python" | "python3" | "ruby" | "env"));
    (0..argv.len().min(if interpreted { 2 } else { 1 })).flat_map(|at| signs_at(argv, at)).collect()
}

fn comment(line: &str) -> bool {
    let line = line.trim_start();
    line.starts_with('#') || line.starts_with("//") || line.starts_with("/*") || line.starts_with("* ")
}

fn assignment(word: &str) -> bool {
    word.split_once('=').is_some_and(|(name, _)| !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
}

fn runner_pair(first: &str, second: &str) -> bool {
    matches!(
        (first, second),
        ("uv" | "poetry" | "pipenv", "run") | ("bundle" | "pnpm" | "yarn" | "npm", "exec") | ("pnpm" | "yarn", "dlx") | ("python" | "python3", "-m")
    )
}

fn command_at(tokens: &[String]) -> usize {
    let mut at = 0;
    let mut wrapped = false;
    while let Some(word) = tokens.get(at) {
        let name = base_name(word);
        if tokens.get(at + 1).is_some_and(|next| runner_pair(name, next)) {
            at += 2;
            wrapped = true;
        } else if assignment(word) || WRAPPERS.contains(&name) {
            at += 1;
            wrapped = true;
        } else if wrapped && (word.starts_with('-') || word.starts_with(|c: char| c.is_ascii_digit())) {
            at += 1;
        } else {
            return at;
        }
    }
    0
}

fn logical_lines<'a>(lines: impl Iterator<Item = (usize, &'a str)>) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut open: Option<(usize, String)> = None;
    for (number, line) in lines {
        let (number, mut text) = open.take().unwrap_or((number, String::new()));
        match line.strip_suffix('\\') {
            Some(head) if !comment(line) => {
                text.push_str(head);
                text.push(' ');
                open = Some((number, text));
            }
            _ => {
                text.push_str(line);
                out.push((number, text));
            }
        }
    }
    out.extend(open);
    out
}

fn numbered(text: &str) -> Vec<(usize, String)> {
    logical_lines(text.lines().enumerate().map(|(i, line)| (i + 1, line)))
}

impl Walk<'_> {
    fn line(&mut self, line: &str, source: &Source, cwd: &mut String, script_dir: &str) {
        if comment(line) {
            return;
        }
        for segment in segments(line, script_dir) {
            let tokens = &segment[command_at(&segment)..];
            if tokens.first().is_some_and(|w| w == "cd") {
                if let Some(to) = tokens.get(1) {
                    *cwd = if to.starts_with('$') || to == "." { cwd.clone() } else { join(cwd, to) };
                }
                continue;
            }
            for at in 0..tokens.len() {
                for start in signs_at(tokens, at) {
                    self.signs.insert(Sign { file: source.file.map(str::to_string), line: source.line, start });
                }
                self.follow(tokens, at, source, cwd, script_dir);
            }
        }
    }

    fn follow(&mut self, tokens: &[String], at: usize, source: &Source, cwd: &str, script_dir: &str) {
        if source.depth >= DEPTH {
            return;
        }
        let rest = &tokens[at + 1..];
        let depth = source.depth + 1;
        match base_name(&tokens[at]) {
            "npm" | "pnpm" | "yarn" | "bun" => self.package_script(base_name(&tokens[at]), rest, depth, cwd),
            "make" => self.make(rest, depth, cwd),
            "sh" | "bash" | "zsh" | "source" => self.first_file(rest, depth, cwd, script_dir),
            "." if at == 0 => self.first_file(rest, depth, cwd, script_dir),
            "node" | "python" | "python3" | "ruby" | "deno" | "tsx" | "ts-node" => self.first_file(rest, depth, cwd, script_dir),
            _ if at == 0 && (tokens[0].contains('/') || tokens[0].ends_with(".sh")) => self.script(&tokens[0], depth, cwd, script_dir),
            _ => {}
        }
    }

    fn first_file(&mut self, rest: &[String], depth: usize, cwd: &str, script_dir: &str) {
        if let Some(path) = operands(rest).into_iter().find(|w| *w != "run") {
            self.script(path, depth, cwd, script_dir);
        }
    }

    fn resolve(&self, path: &str, cwd: &str, script_dir: &str) -> Option<(String, String)> {
        let path = match path.strip_prefix('$') {
            Some(variable) => variable.split_once('/')?.1,
            None => path,
        };
        if path.starts_with('/') {
            return None;
        }
        [cwd, script_dir, ""].iter().find_map(|from| {
            let at = join(from, path);
            (self.project.read)(&at).map(|text| (at, text))
        })
    }

    fn script(&mut self, path: &str, depth: usize, cwd: &str, script_dir: &str) {
        let Some((file, text)) = self.resolve(path, cwd, script_dir) else { return };
        if !self.seen.insert(format!("{file}\n{cwd}")) {
            return;
        }
        let own = file.rsplit_once('/').map_or("", |(dir, _)| dir).to_string();
        let mut at = cwd.to_string();
        for (number, line) in numbered(&text) {
            self.line(&line, &Source { file: Some(&file), line: number, depth }, &mut at, &own);
        }
    }

    fn package_script(&mut self, tool: &str, rest: &[String], depth: usize, cwd: &str) {
        let words = operands(rest);
        let script = match words.as_slice() {
            ["run" | "run-script", name, ..] => *name,
            ["workspace", _, "run", name, ..] | ["workspace", _, name, ..] => *name,
            ["t", ..] if tool == "npm" => "test",
            [name, ..] if tool != "npm" || matches!(*name, "test" | "start") => *name,
            _ => return,
        };
        let workspace = flag_value(rest, &["-w", "--workspace", "--filter"]).or(match words.as_slice() {
            ["workspace", name, ..] => Some(*name),
            _ => None,
        });
        let dir = match (flag_value(rest, &["--prefix", "-C", "--cwd", "--dir"]), workspace) {
            (Some(prefix), _) => join(cwd, prefix),
            (None, Some(name)) => (self.project.package_dir)(name).unwrap_or_else(|| join(cwd, name)),
            (None, None) => cwd.to_string(),
        };
        let every = rest.iter().any(|w| matches!(w.as_str(), "--workspaces" | "-r" | "--recursive"));
        let mut at = dir.as_str();
        let found = loop {
            let file = join(at, "package.json");
            if let Some(text) = (self.project.read)(&file) {
                break Some((at.to_string(), file, text));
            }
            if at.is_empty() {
                break None;
            }
            at = at.rsplit_once('/').map_or("", |(parent, _)| parent);
        };
        let Some((dir, file, text)) = found else { return };
        if every && script == "test" {
            self.signs.insert(Sign { file: Some(file.clone()), line: 1, start: Start::FullSuite });
        }
        let Ok(json) = serde_json::from_str::<Value>(&text) else { return };
        let section = text.lines().position(|l| l.contains("\"scripts\"")).unwrap_or(0);
        for name in [format!("pre{script}"), script.to_string(), format!("post{script}")] {
            let Some(body) = json["scripts"][&name].as_str() else { continue };
            if !self.seen.insert(format!("{file}\n{name}")) {
                continue;
            }
            let needle = format!("\"{name}\"");
            let line = text.lines().enumerate().skip(section).find(|(_, l)| l.contains(&needle)).map_or(1, |(i, _)| i + 1);
            let mut at = dir.clone();
            for part in body.lines() {
                self.line(part, &Source { file: Some(&file), line, depth }, &mut at, &dir);
            }
        }
    }

    fn make(&mut self, rest: &[String], depth: usize, cwd: &str) {
        let call = make_call(rest);
        let dir = call.dir.map_or_else(|| cwd.to_string(), |d| join(cwd, d));
        let mut book = MakeBook::default();
        if call.files.is_empty() {
            let found = ["GNUmakefile", "makefile", "Makefile"].iter().map(|name| join(&dir, name)).find(|file| (self.project.read)(file).is_some());
            if let Some(file) = found {
                self.makefile(&file, &dir, &mut book);
            }
        }
        for name in &call.files {
            self.makefile(&join(&dir, name), &dir, &mut book);
        }
        let mut wanted: Vec<String> = call.targets.iter().map(|w| w.to_string()).collect();
        if wanted.is_empty() {
            wanted.extend(book.rules.first().map(|r| r.target.clone()));
        }
        while let Some(target) = wanted.pop() {
            if !self.seen.insert(format!("{dir}\n{}\n:{target}", book.read.iter().cloned().collect::<Vec<_>>().join("\n"))) {
                continue;
            }
            for rule in book.rules.iter().filter(|r| r.target == target) {
                wanted.extend(rule.needs.iter().cloned());
                let mut at = dir.clone();
                for (number, line) in logical_lines(rule.recipe.iter().map(|(number, line)| (*number, line.as_str()))) {
                    let line = line.trim_start().trim_start_matches(['@', '-', '+']).replace("$(MAKE)", "make");
                    self.line(&line, &Source { file: Some(&rule.file), line: number, depth }, &mut at, &dir);
                }
            }
        }
    }

    fn makefile(&self, file: &str, dir: &str, book: &mut MakeBook) {
        if !book.read.insert(file.to_string()) {
            return;
        }
        let Some(text) = (self.project.read)(file) else { return };
        let mut open = 0;
        for (index, line) in text.lines().enumerate() {
            if line.starts_with('\t') {
                let from = book.rules.len() - open;
                for rule in &mut book.rules[from..] {
                    rule.recipe.push((index + 1, line.to_string()));
                }
                continue;
            }
            let mut words = line.split('#').next().unwrap_or("").split_whitespace();
            if matches!(words.next(), Some("include" | "-include" | "sinclude")) {
                open = 0;
                for name in words {
                    let name = name.replace("$(CURDIR)/", "").replace("${CURDIR}/", "");
                    self.makefile(&join(dir, &name), dir, book);
                }
                continue;
            }
            let Some((targets, needs)) = line.split_once(':') else {
                if !line.trim().is_empty() && !comment(line) {
                    open = 0;
                }
                continue;
            };
            if comment(line) || needs.starts_with('=') || targets.contains('=') || targets.starts_with('.') {
                open = 0;
                continue;
            }
            let needs: Vec<String> = needs.split(';').next().unwrap_or("").split_whitespace().map(str::to_string).collect();
            open = 0;
            for target in targets.split_whitespace() {
                book.rules.push(MakeRule { file: file.to_string(), target: target.to_string(), needs: needs.clone(), recipe: Vec::new() });
                open += 1;
            }
        }
    }
}

#[derive(Default)]
struct MakeBook {
    read: BTreeSet<String>,
    rules: Vec<MakeRule>,
}

struct MakeRule {
    file: String,
    target: String,
    needs: Vec<String>,
    recipe: Vec<(usize, String)>,
}

#[derive(Default)]
struct MakeCall<'a> {
    dir: Option<&'a str>,
    files: Vec<&'a str>,
    targets: Vec<&'a str>,
}

fn make_call(rest: &[String]) -> MakeCall<'_> {
    let mut call = MakeCall::default();
    let mut words = rest.iter().map(String::as_str);
    while let Some(word) = words.next() {
        if matches!(word, "-f" | "--file" | "--makefile") {
            call.files.extend(words.next());
        } else if matches!(word, "-C" | "--directory") {
            call.dir = words.next();
        } else if let Some(file) = word.strip_prefix("--file=").or_else(|| word.strip_prefix("--makefile=")).or_else(|| word.strip_prefix("-f")) {
            call.files.push(file);
        } else if let Some(dir) = word.strip_prefix("--directory=").or_else(|| word.strip_prefix("-C")) {
            call.dir = Some(dir);
        } else if VALUE_FLAGS.contains(&word) || matches!(word, "-I" | "-o" | "-W") {
            words.next();
        } else if !word.starts_with('-') && !word.contains('=') {
            call.targets.push(word);
        }
    }
    call
}
