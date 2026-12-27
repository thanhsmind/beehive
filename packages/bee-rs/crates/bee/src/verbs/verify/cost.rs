use super::map::Start;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

const DEPTH: usize = 5;
const OUTWARD_PROGRAMS: [&str; 18] = ["sudo", "ssh", "scp", "kubectl", "helm", "aws", "gcloud", "gsutil", "bq", "az", "doctl", "fly", "flyctl", "heroku", "vercel", "netlify", "wrangler", "firebase"];
const GH_GROUPS: [&str; 13] = ["pr", "issue", "release", "repo", "workflow", "run", "gist", "secret", "variable", "label", "cache", "ruleset", "project"];
const GH_WRITES: [&str; 25] = [
    "create", "edit", "delete", "merge", "close", "comment", "review", "upload", "reopen", "ready", "lock", "unlock", "set", "rename", "archive", "unarchive", "fork", "sync", "run", "enable",
    "disable", "cancel", "rerun", "remove", "revert",
];
const EXPANSION_LIMIT: usize = 65536;
const COMBINATION_LIMIT: usize = 64;
const CONDITIONALS: [&str; 6] = ["ifdef", "ifndef", "ifeq", "ifneq", "else", "endif"];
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
    pub(crate) real: &'a dyn Fn(&str) -> String,
    pub(crate) matching: &'a dyn Fn(&str) -> Vec<String>,
}

struct Walk<'a> {
    project: &'a Project<'a>,
    signs: BTreeSet<Sign>,
    outward: BTreeSet<&'static str>,
    seen: BTreeSet<String>,
}

struct Source<'a> {
    file: Option<&'a str>,
    line: usize,
    depth: usize,
}

fn walked<'a>(command: &str, project: &'a Project<'a>) -> Walk<'a> {
    let mut walk = Walk { project, signs: BTreeSet::new(), outward: BTreeSet::new(), seen: BTreeSet::new() };
    let mut cwd = String::new();
    for (number, line) in numbered(command) {
        walk.line(&line, &Source { file: None, line: number, depth: 0 }, &mut cwd, "");
    }
    walk
}

pub(crate) fn scan(command: &str, project: &Project) -> Vec<Sign> {
    walked(command, project).signs.into_iter().collect()
}

pub(crate) fn outward(command: &str, project: &Project) -> Option<&'static str> {
    walked(command, project).outward.into_iter().next()
}

fn gh_writes(group: &str, verb: &str, rest: &[String]) -> bool {
    if group == "api" {
        let method = flag_value(rest, &["-X", "--method"]);
        let fields = rest.iter().any(|w| matches!(w.split('=').next(), Some("-f" | "-F" | "--field" | "--raw-field" | "--input")));
        return method.map_or(fields, |m| !m.eq_ignore_ascii_case("get"));
    }
    GH_GROUPS.contains(&group) && GH_WRITES.contains(&verb)
}

fn outward_at(tokens: &[String], at: usize) -> Option<&'static str> {
    let rest = &tokens[at + 1..];
    let mut words = operands(rest);
    words.retain(|w| !w.starts_with('+'));
    let first = words.first().copied().unwrap_or("");
    let second = words.get(1).copied().unwrap_or("");
    let has = |flag: &str| rest.iter().any(|w| w == flag);
    let name = base_name(&tokens[at]);
    let commanded = at == 0 || matches!(tokens[at - 1].as_str(), "-c" | "-lc" | "-ec" | "-exec");
    match name {
        "git" if first == "push" => Some("git push"),
        "gh" if gh_writes(first, second, rest) => Some("a gh write"),
        "npm" | "pnpm" | "yarn" | "bun" | "cargo" | "poetry" | "uv" | "flit" if first == "publish" || (first == "npm" && second == "publish") => Some("a package publish"),
        "twine" if first == "upload" => Some("a package publish"),
        "gem" if first == "push" => Some("a package publish"),
        "dotnet" if first == "nuget" && second == "push" => Some("a package publish"),
        "mvn" if words.contains(&"deploy") => Some("a package publish"),
        "docker" | "podman" | "docker-compose" | "buildah" if first == "push" || second == "push" || has("--push") => Some("an image publish"),
        "terraform" | "tofu" if matches!(first, "apply" | "destroy") => Some("terraform apply"),
        _ if commanded => OUTWARD_PROGRAMS.iter().copied().find(|program| *program == name),
        _ => None,
    }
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
            let command = command_at(&segment);
            if segment[..command].iter().any(|w| base_name(w) == "sudo") {
                self.outward.insert("sudo");
            }
            let tokens = &segment[command..];
            if tokens.first().is_some_and(|w| w == "cd") {
                if let Some(to) = tokens.get(1) {
                    *cwd = if to.starts_with('$') || to == "." { cwd.clone() } else { self.at(cwd, to) };
                }
                continue;
            }
            for at in 0..tokens.len() {
                self.outward.extend(outward_at(tokens, at));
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

    fn at(&self, dir: &str, rel: &str) -> String {
        let parts: Vec<&str> = dir.split('/').chain(rel.split('/')).filter(|part| !matches!(*part, "" | ".")).collect();
        (self.project.real)(&parts.join("/"))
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
            let at = self.at(from, path);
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
            (Some(prefix), _) => self.at(cwd, prefix),
            (None, Some(name)) => (self.project.package_dir)(name).unwrap_or_else(|| self.at(cwd, name)),
            (None, None) => cwd.to_string(),
        };
        let every = rest.iter().any(|w| matches!(w.as_str(), "--workspaces" | "-r" | "--recursive"));
        let mut at = dir.as_str();
        let found = loop {
            let file = self.at(at, "package.json");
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
        let dir = call.dir.map_or_else(|| cwd.to_string(), |d| self.at(cwd, d));
        let mut book = MakeBook::default();
        if call.files.is_empty() {
            let found = ["GNUmakefile", "makefile", "Makefile"].iter().map(|name| self.at(&dir, name)).find(|file| (self.project.read)(file).is_some());
            if let Some(file) = found {
                self.makefile(&file, &dir, &mut book);
            }
        }
        for name in &call.files {
            self.makefile(&self.at(&dir, name), &dir, &mut book);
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
                for (number, line) in &rule.recipe {
                    for line in book.expand(line) {
                        let line = line.trim_start().trim_start_matches(['@', '-', '+']).replace("$(MAKE)", "make");
                        self.line(&line, &Source { file: Some(&rule.file), line: *number, depth }, &mut at, &dir);
                    }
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
        for (number, line) in numbered(&text) {
            if line.starts_with('\t') {
                let from = book.rules.len() - open;
                for rule in &mut book.rules[from..] {
                    rule.recipe.push((number, line.clone()));
                }
                continue;
            }
            let code = line.split('#').next().unwrap_or("").trim();
            let Some(first) = code.split_whitespace().next() else { continue };
            if CONDITIONALS.contains(&first) {
                continue;
            }
            if matches!(first, "include" | "-include" | "sinclude") {
                open = 0;
                self.include(&code[first.len()..], dir, book);
                continue;
            }
            if let Some((name, value, append)) = variable(code) {
                open = 0;
                book.assign(name, value, append);
                continue;
            }
            let Some((targets, rest)) = line.split_once(':') else {
                open = 0;
                continue;
            };
            open = 0;
            if targets.contains('=') || rest.starts_with('=') || targets.starts_with('.') {
                continue;
            }
            let (needs, inline) = match rest.split_once(';') {
                Some((needs, inline)) if !needs.contains('#') => (needs, Some(inline)),
                _ => (rest.split('#').next().unwrap_or(""), None),
            };
            let needs: Vec<String> = book.words(needs);
            for target in book.words(targets) {
                let recipe = inline.map(|inline| (number, inline.to_string())).into_iter().collect();
                book.rules.push(MakeRule { file: file.to_string(), target, needs: needs.clone(), recipe });
                open += 1;
            }
        }
    }

    fn include(&self, names: &str, dir: &str, book: &mut MakeBook) {
        for names in book.expand(names) {
            let names = names.replace("$(CURDIR)/", "").replace("${CURDIR}/", "").replace("$(wildcard", " ").replace(')', " ");
            for name in names.split_whitespace() {
                let path = self.at(dir, name);
                let found = if name.contains('*') { (self.project.matching)(&path) } else { vec![path] };
                for file in found {
                    self.makefile(&file, dir, book);
                }
            }
        }
    }
}

fn variable(code: &str) -> Option<(&str, &str, bool)> {
    let (head, value) = code.split_once('=')?;
    let append = head.ends_with('+');
    let head = head.trim_end_matches([':', '?', '+']).trim();
    let name = ["export ", "override "].iter().fold(head, |name, word| name.strip_prefix(word).unwrap_or(name).trim_start());
    (!name.is_empty() && !name.contains([':', ' ', '\t', '$'])).then(|| (name, value.trim(), append))
}

#[derive(Default)]
struct MakeBook {
    read: BTreeSet<String>,
    rules: Vec<MakeRule>,
    values: BTreeMap<String, Vec<String>>,
}

impl MakeBook {
    fn assign(&mut self, name: &str, value: &str, append: bool) {
        let values = self.values.entry(name.to_string()).or_default();
        if append && !values.is_empty() {
            for held in values {
                held.push(' ');
                held.push_str(value);
            }
        } else {
            values.push(value.to_string());
        }
    }

    fn expand(&self, text: &str) -> BTreeSet<String> {
        let used = self.used(text);
        let total = used.iter().try_fold(1usize, |total, (_, values)| total.checked_mul(values.len()));
        let first: Vec<usize> = vec![0; used.len()];
        match total.filter(|total| *total <= COMBINATION_LIMIT) {
            Some(total) => (0..total)
                .map(|mut number| {
                    let picks: Vec<usize> = used
                        .iter()
                        .map(|(_, values)| {
                            let pick = number % values.len();
                            number /= values.len();
                            pick
                        })
                        .collect();
                    substitute(text, &used, &picks)
                })
                .collect(),
            None => used
                .iter()
                .enumerate()
                .flat_map(|(at, (_, values))| (0..values.len()).map(move |pick| (at, pick)))
                .flat_map(|(at, pick)| {
                    let mut picks = first.clone();
                    picks[at] = pick;
                    [substitute(text, &used, &picks), substitute(&used[at].1[pick], &used, &first)]
                })
                .collect(),
        }
    }

    fn used(&self, text: &str) -> Vec<(&str, &[String])> {
        let mut used: BTreeMap<&str, &[String]> = BTreeMap::new();
        let mut open = vec![text];
        while let Some(text) = open.pop() {
            for (name, values) in &self.values {
                if forms(name).iter().any(|form| text.contains(form)) && used.insert(name, values).is_none() {
                    open.extend(values.iter().map(String::as_str));
                }
            }
        }
        used.into_iter().collect()
    }

    fn words(&self, text: &str) -> Vec<String> {
        let words: BTreeSet<String> = self.expand(text).iter().flat_map(|t| t.split_whitespace().map(str::to_string)).collect();
        words.into_iter().collect()
    }
}

fn forms(name: &str) -> [String; 2] {
    [format!("$({name})"), format!("${{{name}}}")]
}

fn substitute(text: &str, used: &[(&str, &[String])], picks: &[usize]) -> String {
    let mut out = text.to_string();
    for _ in 0..DEPTH {
        let before = out.clone();
        for ((name, values), pick) in used.iter().zip(picks) {
            for form in forms(name) {
                if out.len() < EXPANSION_LIMIT {
                    out = out.replace(&form, &values[*pick]);
                }
            }
        }
        if out == before {
            break;
        }
    }
    out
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
