use super::feedback::{has_injection, has_secret};
use super::{emit_no_root_error, emit_unsupported_root, record_timing};
use crate::jsjson;
use crate::roots::{resolve_store_root_worktree, RootsWt};
use serde_json::{json, Value};
use std::ffi::{OsStr, OsString};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::Instant;

const CMD: &str = "report issue";
const DEFAULT_REPO: &str = "thanhsmind/beehive";
const LABEL: &str = "bee-report";
const LABEL_PREFIX: &str = "[bee-report] ";
const TITLE_MAX: usize = 120;
const EVIDENCE_MAX: usize = 2000;
const OUTPUT_MAX: usize = 4000;
const CODE_REMOVED: &str = "[code block removed]";
const VALUE_FLAGS: [&str; 7] =
    ["title", "symptom", "evidence", "root-cause", "command", "output", "exit-code"];
const REQUIRED: [&str; 5] = ["title", "symptom", "evidence", "root-cause", "command"];
const SECRET_FLAGS: [&str; 4] = ["--token", "--password", "--secret", "--api-key"];
const HOME_MARKERS: [&str; 3] = ["/home/", "/Users/", "\\Users\\"];

struct Args {
    fields: Vec<(&'static str, String)>,
    dry_run: bool,
    json: bool,
}

impl Args {
    fn get(&self, name: &str) -> Option<&str> {
        self.fields.iter().find(|(k, _)| *k == name).map(|(_, v)| v.as_str())
    }
}

fn parse(tokens: &[OsString]) -> Option<Args> {
    let toks: Vec<&str> = tokens.iter().map(|t| t.to_str()).collect::<Option<_>>()?;
    let mut fields: Vec<(&'static str, String)> = Vec::new();
    let (mut dry_run, mut json) = (false, false);
    let mut i = 0;
    while i < toks.len() {
        let body = toks[i].strip_prefix("--")?;
        let (name, inline) = match body.split_once('=') {
            Some((n, v)) => (n, Some(v)),
            None => (body, None),
        };
        match (name, inline) {
            ("json", None) => json = true,
            ("dry-run", None) => dry_run = true,
            _ => {
                let key = *VALUE_FLAGS.iter().find(|f| **f == name)?;
                let value = match inline {
                    Some(v) => v.to_string(),
                    None => {
                        i += 1;
                        toks.get(i)?.to_string()
                    }
                };
                fields.retain(|(k, _)| *k != key);
                fields.push((key, value));
            }
        }
        i += 1;
    }
    let args = Args { fields, dry_run, json };
    REQUIRED.iter().all(|r| args.get(r).is_some()).then_some(args)
}

pub fn try_native(args: &[OsString], t0: Instant) -> Option<ExitCode> {
    if args.first()?.to_str()? != "report" || args.get(1)?.to_str()? != "issue" {
        return None;
    }
    let parsed = parse(&args[2..])?;
    let cwd = std::env::current_dir().ok()?;
    let roots = match resolve_store_root_worktree(&cwd) {
        RootsWt::Go(r) => r,
        RootsWt::Unsupported(why) => {
            return Some(emit_unsupported_root(&cwd, CMD, parsed.json, t0, &why))
        }
        RootsWt::None => return Some(emit_no_root_error(&cwd, CMD, parsed.json, t0)),
    };
    let mut names: Vec<String> = [Some(roots.work_root.as_path()), roots.linked.as_ref().map(|l| l.main_root.as_path())]
        .into_iter()
        .flatten()
        .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .collect();
    names.sort_by_key(|n| std::cmp::Reverse(n.len()));
    names.dedup();
    let ctx = Ctx {
        root: roots.root.clone(),
        work_root: roots.work_root.clone(),
        repo_names: names,
        home: std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).ok(),
        gh: std::env::var_os("BEE_GH_BIN").unwrap_or_else(|| OsString::from("gh")),
        repo: configured_repo(&roots.root),
    };
    let guard = if parsed.dry_run {
        None
    } else {
        let resolution = if roots.linked.is_some() { "linked-valid" } else { "ordinary" };
        outward_refusal(&roots.root, &cwd, resolution)
    };
    let result = match guard {
        Some(msg) => Err(Fail::new("worker_outward", None, msg)),
        None => execute(&parsed, &ctx),
    };
    Some(emit(&ctx.root, parsed.json, result, t0))
}

fn configured_repo(root: &Path) -> String {
    crate::state::read_config_value(root)
        .get("bee_report")
        .and_then(|c| c.get("repo")?.as_str().map(str::to_string))
        .unwrap_or_else(|| DEFAULT_REPO.to_string())
}

fn outward_refusal(root: &Path, cwd: &Path, resolution: &str) -> Option<String> {
    use crate::hooks::write_guard::{check_git_bash_command, Emit, WV};
    let mut emit = Emit::default();
    let verdict = check_git_bash_command(
        &root.to_string_lossy(),
        &serde_json::Map::new(),
        "gh issue create",
        &cwd.to_string_lossy(),
        None,
        None,
        resolution,
        &mut emit,
    );
    match verdict {
        Ok(Some(WV::Deny(msg))) => Some(msg),
        Ok(_) => None,
        Err(_) if resolution == "linked-valid" => Some(format!(
            "bee {CMD}: refused — the worker-outward guard could not be read in this linked worktree, and a linked worktree never writes to GitHub. FIX: file the report from the main checkout."
        )),
        Err(_) => None,
    }
}

struct Ctx {
    root: PathBuf,
    work_root: PathBuf,
    repo_names: Vec<String>,
    home: Option<String>,
    gh: OsString,
    repo: String,
}

#[derive(Default, Clone, Copy)]
struct Counts {
    paths: usize,
    contacts: usize,
    code_blocks: usize,
    truncated: usize,
}

struct Fail {
    kind: &'static str,
    field: Option<&'static str>,
    msg: String,
    saved: Option<PathBuf>,
}

impl Fail {
    fn new(kind: &'static str, field: Option<&'static str>, msg: String) -> Self {
        Fail { kind, field, msg, saved: None }
    }
}

struct Done {
    repo: String,
    action: &'static str,
    number: Option<u64>,
    url: Option<String>,
    labeled: Option<bool>,
    counts: Counts,
    title: String,
    body: String,
}

fn refuse(field: &'static str, what: &str) -> Fail {
    Fail::new(
        "report_refused",
        Some(field),
        format!(
            "bee {CMD}: refused — --{field} holds {what}. The report goes to a public issue tracker, so nothing was sent. FIX: remove it from --{field} and run again."
        ),
    )
}

fn execute(args: &Args, ctx: &Ctx) -> Result<Done, Fail> {
    if !valid_repo(&ctx.repo) {
        return Err(Fail::new(
            "bad_repo",
            None,
            format!(
                "bee {CMD}: refused — config bee_report.repo {:?} is not an owner/name pair. FIX: set it to a value like {DEFAULT_REPO}.",
                ctx.repo
            ),
        ));
    }
    let (title, body, counts) = scrub(args, ctx)?;
    if args.dry_run {
        return Ok(Done {
            repo: ctx.repo.clone(),
            action: "dry-run",
            number: None,
            url: None,
            labeled: None,
            counts,
            title,
            body,
        });
    }
    file(ctx, &title, &body, counts)
}

fn title_refusal() -> Fail {
    refuse("title", &format!("no single line of 1 to {TITLE_MAX} characters"))
}

fn valid_repo(repo: &str) -> bool {
    let ok = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c));
    matches!(repo.split_once('/'), Some((o, n)) if ok(o) && ok(n))
}

fn scrub(args: &Args, ctx: &Ctx) -> Result<(String, String, Counts), Fail> {
    for (field, value) in &args.fields {
        if let Some(what) = refusal_reason(value) {
            return Err(refuse(field, what));
        }
    }
    let raw_title = args.get("title").unwrap_or_default();
    if raw_title.trim().is_empty() || raw_title.contains(['\n', '\r']) {
        return Err(title_refusal());
    }
    let exit_code = args.get("exit-code");
    if exit_code.is_some_and(|c| c.trim().parse::<i64>().is_err()) {
        return Err(refuse("exit-code", "a value that is not an integer"));
    }
    let mut counts = Counts::default();
    let mut clean = |field: &'static str, cap: Option<usize>| -> Result<String, Fail> {
        let mut text = args.get(field).unwrap_or_default().to_string();
        if field == "evidence" {
            text = strip_code_blocks(&text, &mut counts.code_blocks);
        }
        text = rewrite(&text, ctx, &mut counts);
        if let Some(cap) = cap
            && text.chars().count() > cap {
                text = text.chars().take(cap).collect::<String>() + "\n[truncated]";
                counts.truncated += 1;
            }
        if HOME_MARKERS.iter().any(|m| text.contains(m)) {
            return Err(refuse(field, "a home-directory path that survived the scrub"));
        }
        Ok(text)
    };
    let title = clean("title", None)?;
    if title.chars().count() > TITLE_MAX {
        return Err(title_refusal());
    }
    let symptom = clean("symptom", None)?;
    let evidence = clean("evidence", Some(EVIDENCE_MAX))?;
    let output = match args.get("output") {
        Some(_) => Some(clean("output", Some(OUTPUT_MAX))?),
        None => None,
    };
    let root_cause = clean("root-cause", None)?;
    let command = clean("command", None)?;
    let body = render(&symptom, &evidence, output.as_deref(), &root_cause, &command, exit_code);
    Ok((title, body, counts))
}

fn fenced(text: &str, info: &str) -> String {
    let mut run = 0usize;
    let mut longest = 0usize;
    for c in text.chars() {
        run = if c == '`' { run + 1 } else { 0 };
        longest = longest.max(run);
    }
    let fence = "`".repeat(longest.max(2) + 1);
    format!("{fence}{info}\n{text}\n{fence}")
}

fn render(
    symptom: &str,
    evidence: &str,
    output: Option<&str>,
    root_cause: &str,
    command: &str,
    exit_code: Option<&str>,
) -> String {
    let output = output.map(|o| fenced(o, "text")).unwrap_or_else(|| "not given".to_string());
    let exit_code = exit_code.map(str::trim).unwrap_or("not given");
    format!(
        "## Symptom\n\n{symptom}\n\n## Evidence\n\n{evidence}\n\n## Output\n\n{output}\n\n## Suspected root cause\n\n{root_cause}\n\n## Command\n\n{}\n\n## Exit code\n\n{exit_code}\n\n## Environment\n\n- bee version: {}\n- OS: {} {}\n",
        fenced(command, "sh"),
        crate::version::BEE_VERSION,
        std::env::consts::OS,
        std::env::consts::ARCH,
    )
}

fn refusal_reason(text: &str) -> Option<&'static str> {
    if has_secret(text) {
        return Some("a secret");
    }
    if has_injection(text) {
        return Some("instruction-shaped text");
    }
    if has_email(text) {
        return Some("an email address");
    }
    if has_ipv4(text) {
        return Some("an IPv4 address");
    }
    if has_foreign_url(text) {
        return Some("a URL whose host is not github.com");
    }
    if has_secret_flag(text) {
        return Some("a --token, --password, --secret or --api-key value");
    }
    None
}

fn has_email(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    chars.iter().enumerate().any(|(i, c)| {
        if *c != '@' || i == 0 || !is_local_char(chars[i - 1]) {
            return false;
        }
        let domain: String =
            chars[i + 1..].iter().take_while(|c| c.is_ascii_alphanumeric() || **c == '.' || **c == '-').collect();
        let domain = domain.trim_end_matches(['.', '-']);
        matches!(domain.rsplit_once('.'), Some((head, tld)) if !head.is_empty() && tld.len() >= 2 && tld.chars().all(|c| c.is_ascii_alphabetic()))
    })
}

fn is_local_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || "._%+-".contains(c)
}

fn has_ipv4(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if !chars[i].is_ascii_digit() || (i > 0 && (chars[i - 1].is_ascii_digit() || chars[i - 1] == '.')) {
            i += 1;
            continue;
        }
        let mut j = i;
        while j < chars.len() && (chars[j].is_ascii_digit() || chars[j] == '.') {
            j += 1;
        }
        let run: String = chars[i..j].iter().collect();
        let run = run.trim_end_matches('.');
        let parts: Vec<&str> = run.split('.').collect();
        if parts.len() == 4 && parts.iter().all(|p| (1..=3).contains(&p.len()) && p.parse::<u16>().is_ok_and(|n| n <= 255)) {
            return true;
        }
        i = j;
    }
    false
}

fn has_foreign_url(text: &str) -> bool {
    let mut from = 0;
    while let Some(p) = text[from..].find("://") {
        let at = from + p;
        let scheme_ok = text[..at].chars().next_back().is_some_and(|c| c.is_ascii_alphabetic());
        let rest = &text[at + 3..];
        let end = rest.find(|c: char| c.is_whitespace() || "/?#)]>\"'`".contains(c)).unwrap_or(rest.len());
        let authority = &rest[..end];
        let host = authority.rsplit('@').next().unwrap_or("");
        let host = host.split(':').next().unwrap_or("");
        if scheme_ok && !host.eq_ignore_ascii_case("github.com") {
            return true;
        }
        from = at + 3;
    }
    false
}

fn has_secret_flag(text: &str) -> bool {
    let words: Vec<&str> = text
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| "\"'`(),;".contains(c)))
        .collect();
    words.iter().enumerate().any(|(i, w)| {
        SECRET_FLAGS.iter().any(|f| {
            if *w == *f {
                return words.get(i + 1).is_some_and(|v| !v.is_empty() && !v.starts_with("--"));
            }
            w.strip_prefix(f).and_then(|r| r.strip_prefix('=')).is_some_and(|v| !v.is_empty())
        })
    })
}

fn strip_code_blocks(text: &str, removed: &mut usize) -> String {
    let mut out: Vec<&str> = Vec::new();
    let mut fence: Option<(char, usize)> = None;
    let mut in_indent = false;
    for line in text.lines() {
        if let Some((ch, len)) = fence {
            let t = line.trim_start();
            if t.chars().take_while(|c| *c == ch).count() >= len && t.trim_start_matches(ch).trim().is_empty() {
                fence = None;
            }
            continue;
        }
        let t = line.trim_start();
        let opener = t.chars().next().filter(|c| *c == '`' || *c == '~');
        if let Some(ch) = opener {
            let len = t.chars().take_while(|c| *c == ch).count();
            if len >= 3 {
                fence = Some((ch, len));
                in_indent = false;
                out.push(CODE_REMOVED);
                *removed += 1;
                continue;
            }
        }
        let indented = !line.trim().is_empty() && (line.starts_with("    ") || line.starts_with('\t'));
        if indented {
            if !in_indent {
                out.push(CODE_REMOVED);
                *removed += 1;
                in_indent = true;
            }
            continue;
        }
        in_indent = false;
        out.push(line);
    }
    out.join("\n")
}

fn rewrite(text: &str, ctx: &Ctx, counts: &mut Counts) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = path_start(rest) {
        out.push_str(&rest[..start]);
        let run = &rest[start..];
        let end = run.find(|c: char| c.is_whitespace() || PATH_END.contains(c)).unwrap_or(run.len());
        let path = run[..end].trim_end_matches(['.', ':']);
        counts.paths += 1;
        if path.starts_with('~') {
            out.push_str("<home>");
        } else {
            out.push_str(&crate::hooks::activity::scrub_abs_paths(path, &ctx.work_root));
        }
        rest = &run[path.len()..];
    }
    out.push_str(rest);
    if let Some(home) = ctx.home.as_deref().filter(|h| h.len() > 1) {
        let n = out.matches(home).count();
        if n > 0 {
            counts.contacts += n;
            out = out.replace(home, "<home>");
        }
    }
    for name in &ctx.repo_names {
        out = replace_word(&out, name, "<host-repo>", &mut counts.contacts);
    }
    out
}

const PATH_END: &str = "\"'`(),;[]<>{}=|";

fn path_start(text: &str) -> Option<usize> {
    let mut skip_to = 0;
    for (i, c) in text.char_indices() {
        if i < skip_to {
            continue;
        }
        let before = &text[..i];
        let tail = &text[i..];
        if c == '/' && tail.starts_with("//") && url_scheme(before) {
            skip_to = i + tail.find(|u: char| !u.is_ascii_alphanumeric() && !URL_CHARS.contains(u)).unwrap_or(tail.len());
            continue;
        }
        let led = i == skip_to
            || before.chars().next_back().is_none_or(|p| !p.is_ascii_alphanumeric())
            || (c == '/' && short_flag(before));
        if !led {
            continue;
        }
        let next = tail[c.len_utf8()..].chars().next();
        let starts = match c {
            '/' => true,
            '\\' => tail.starts_with("\\\\"),
            '~' => next.is_none_or(|n| n == '/' || n == '\\' || n.is_whitespace() || PATH_END.contains(n)),
            c if c.is_ascii_alphabetic() => {
                let b = tail.as_bytes();
                b.len() >= 3 && b[1] == b':' && (b[2] == b'/' || b[2] == b'\\')
            }
            _ => false,
        };
        if starts {
            return Some(i);
        }
    }
    None
}

const URL_CHARS: &str = "-._:/?#@!$&*+=%";

fn url_scheme(before: &str) -> bool {
    before.strip_suffix(':').and_then(|b| b.chars().next_back()).is_some_and(|c| c.is_ascii_alphabetic())
}

fn short_flag(before: &str) -> bool {
    let b = before.as_bytes();
    let n = b.len();
    n >= 2 && b[n - 1].is_ascii_alphabetic() && b[n - 2] == b'-' && (n == 2 || !b[n - 3].is_ascii_alphanumeric())
}

fn replace_word(text: &str, word: &str, with: &str, hits: &mut usize) -> String {
    if word.is_empty() {
        return text.to_string();
    }
    let is_word = |c: char| c.is_alphanumeric() || c == '_' || c == '-';
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(p) = rest.find(word) {
        let before = rest[..p].chars().next_back().or_else(|| out.chars().next_back());
        let after = rest[p + word.len()..].chars().next();
        out.push_str(&rest[..p]);
        if before.is_some_and(is_word) || after.is_some_and(is_word) {
            out.push_str(word);
        } else {
            out.push_str(with);
            *hits += 1;
        }
        rest = &rest[p + word.len()..];
    }
    out.push_str(rest);
    out
}

enum Gh {
    Ok(String),
    LabelMissing,
    Failed,
}

fn gh(program: &OsStr, args: &[&str], stdin: Option<&str>) -> Gh {
    let child = crate::fsutil::retry_executable_busy(|| {
        Command::new(program)
            .args(args)
            .stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
    });
    let Ok(mut child) = child else {
        return Gh::Failed;
    };
    if let (Some(text), Some(mut pipe)) = (stdin, child.stdin.take()) {
        let _ = pipe.write_all(text.as_bytes());
    }
    match child.wait_with_output() {
        Ok(out) if out.status.success() => Gh::Ok(String::from_utf8_lossy(&out.stdout).into_owned()),
        Ok(out) if String::from_utf8_lossy(&out.stderr).to_ascii_lowercase().contains("label") => Gh::LabelMissing,
        _ => Gh::Failed,
    }
}

fn issue_url(stdout: &str) -> Option<String> {
    stdout.lines().map(str::trim).rev().find(|l| l.starts_with("https://github.com/")).map(str::to_string)
}

fn issue_number(url: &str) -> Option<u64> {
    let tail = url.rsplit("/issues/").next()?;
    tail.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()
}

fn existing_issue(ctx: &Ctx, title: &str) -> Option<u64> {
    let Gh::Ok(listed) = gh(
        &ctx.gh,
        &["issue", "list", "-R", ctx.repo.as_str(), "--label", LABEL, "--state", "open", "--limit", "100", "--json", "number,title"],
        None,
    ) else {
        return None;
    };
    let wanted = title_key(title);
    let json = listed.lines().skip_while(|l| !l.trim_start().starts_with('[')).collect::<Vec<_>>().join("\n");
    serde_json::from_str::<Value>(&json).ok()?.as_array()?.iter().find_map(|issue| {
        let same = issue.get("title")?.as_str().is_some_and(|t| title_key(t) == wanted);
        if same { issue.get("number")?.as_u64() } else { None }
    })
}

fn title_key(title: &str) -> String {
    super::feedback::normalize_title(&Value::String(title.to_string()))
}

fn file(ctx: &Ctx, title: &str, body: &str, counts: Counts) -> Result<Done, Fail> {
    let done = |action, url: Option<String>, labeled| Done {
        repo: ctx.repo.clone(),
        action,
        number: url.as_deref().and_then(issue_number),
        url,
        labeled,
        counts,
        title: title.to_string(),
        body: body.to_string(),
    };
    if let Some(n) = existing_issue(ctx, title) {
        let n_s = n.to_string();
        return match gh(&ctx.gh, &["issue", "comment", n_s.as_str(), "-R", ctx.repo.as_str(), "--body-file", "-"], Some(body)) {
            Gh::Ok(out) => {
                let mut d = done("commented", issue_url(&out), Some(true));
                d.number = Some(n);
                Ok(d)
            }
            _ => Err(gh_failed(ctx, title, body)),
        };
    }
    let create = |t: &str, labeled: bool| {
        let mut argv = vec!["issue", "create", "-R", ctx.repo.as_str(), "--title", t];
        if labeled {
            argv.extend(["--label", LABEL]);
        }
        argv.extend(["--body-file", "-"]);
        gh(&ctx.gh, &argv, Some(body))
    };
    match create(title, true) {
        Gh::Ok(out) => Ok(done("created", issue_url(&out), Some(true))),
        Gh::LabelMissing => match create(&format!("{LABEL_PREFIX}{title}"), false) {
            Gh::Ok(out) => Ok(done("created", issue_url(&out), Some(false))),
            _ => Err(gh_failed(ctx, title, body)),
        },
        Gh::Failed => Err(gh_failed(ctx, title, body)),
    }
}

fn gh_failed(ctx: &Ctx, title: &str, body: &str) -> Fail {
    let slug: String = title
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-")
        .chars()
        .take(40)
        .collect();
    let stamp = chrono::Utc::now().format("%Y%m%dT%H%M%S%3fZ");
    let dir = ctx.root.join(".bee").join("reports");
    let path = dir.join(format!("{stamp}-{slug}.md"));
    let saved = std::fs::create_dir_all(&dir)
        .and_then(|_| std::fs::write(&path, format!("# {title}\n\n{body}")))
        .is_ok()
        .then_some(path);
    let where_ = saved.as_ref().map(|p| format!(" The scrubbed report is saved at {}.", p.display())).unwrap_or_default();
    Fail {
        kind: "gh_failed",
        field: None,
        msg: format!(
            "bee {CMD}: gh could not file the report on {}.{where_} FIX: run `gh auth login` (and check that gh is installed), then run the same command again.",
            ctx.repo
        ),
        saved,
    }
}

fn counts_value(c: Counts) -> Value {
    json!({"paths": c.paths, "contacts": c.contacts, "code_blocks": c.code_blocks, "truncated": c.truncated})
}

fn counts_line(c: Counts) -> String {
    format!(
        "Scrubbed: {} paths, {} contacts, {} code blocks, {} truncated fields.",
        c.paths, c.contacts, c.code_blocks, c.truncated
    )
}

fn emit(root: &Path, use_json: bool, result: Result<Done, Fail>, t0: Instant) -> ExitCode {
    match result {
        Ok(d) => {
            if use_json {
                let mut v = json!({
                    "repo": d.repo,
                    "action": d.action,
                    "number": d.number,
                    "url": d.url,
                    "labeled": d.labeled,
                    "scrubbed": counts_value(d.counts),
                    "saved_body": Value::Null,
                });
                if d.action == "dry-run" {
                    v["title"] = Value::String(d.title.clone());
                    v["body"] = Value::String(d.body.clone());
                }
                println!("{}", jsjson::stringify_pretty(&v));
            } else {
                println!("{}", plain(&d));
            }
            record_timing(root, CMD, t0, true);
            ExitCode::SUCCESS
        }
        Err(f) => {
            if use_json {
                let saved = f.saved.as_ref().map(|p| Value::String(p.display().to_string()));
                println!(
                    "{}",
                    jsjson::stringify(&json!({"error": f.msg, "kind": f.kind, "field": f.field, "saved_body": saved}))
                );
            } else {
                eprintln!("{}", f.msg);
            }
            record_timing(root, CMD, t0, false);
            ExitCode::FAILURE
        }
    }
}

fn plain(d: &Done) -> String {
    let counts = counts_line(d.counts);
    if d.action == "dry-run" {
        return format!(
            "Dry run: nothing was sent. Target: {} (action: dry-run, URL: none).\n{counts}\n\nTitle: {}\n\n{}",
            d.repo, d.title, d.body
        );
    }
    let url = d.url.as_deref().unwrap_or("unknown");
    let mut text = format!("Bee report {} on {}: {url}\n{counts}", d.action, d.repo);
    if d.labeled == Some(false) {
        text.push_str(&format!(
            "\nThe {LABEL} label does not exist on {}, so the issue was filed without it and its title starts with `{LABEL_PREFIX}`. A maintainer must add the label.",
            d.repo
        ));
    }
    text
}
