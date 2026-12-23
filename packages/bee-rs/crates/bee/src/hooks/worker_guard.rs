use super::Outcome;
use super::write_guard::{
    command_basename, outward_segment_head, codex_read_only_exec, gh_read_only_form,
    gh_sub_and_args, fence_heredocs, is_separator, tokenize, tokenize_deep, find_git_invocations,
};
use serde_json::{Map, Value};
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;

pub(crate) const READ_ONLY_ALLOWED: &str = "Bash(cd:*),Bash(cat:*),Bash(head:*),Bash(tail:*),Bash(wc:*),Bash(date:*),Bash(echo:*),Bash(stat:*),Bash(pwd:*),Bash(ls:*),Bash(rg:*),Bash(grep:*),Bash(fd:*),Bash(jq:*),Bash(git log:*),Bash(git show:*),Bash(git diff:*),Bash(git status:*),Bash(git blame:*),Bash(.bee/bin/bee status:*),Bash(.bee/bin/bee orient:*),Bash(.bee/bin/bee herding status:*),Bash(.bee/bin/bee herding notify:*),Bash(mv:*)";

pub(crate) fn read_only_commands() -> Vec<&'static str> {
    READ_ONLY_ALLOWED
        .split(',')
        .filter_map(|entry| entry.strip_prefix("Bash(")?.strip_suffix(":*)"))
        .collect()
}

const WRITE_TOOLS: [&str; 4] = ["Edit", "Write", "MultiEdit", "NotebookEdit"];

const MV_SAFE_FLAGS: [&str; 8] = ["-f", "-n", "-v", "-i", "--force", "--no-clobber", "--verbose", "--"];

pub fn run(_argv: &[String], stdin: &str) -> Outcome {
    let herding_worker = std::env::var("BEE_HERDING_WORKER").unwrap_or_default();
    let paseo_agent_id = std::env::var("PASEO_AGENT_ID").unwrap_or_default();
    let supervisor_allowed = std::env::var("BEE_SUPERVISOR_ALLOWED").unwrap_or_default();
    let read_only_job = read_only_job();
    let herded_job = herded_job(&herding_worker);

    let mode_a = !herding_worker.is_empty() && !paseo_agent_id.is_empty();
    let mode_b = !supervisor_allowed.is_empty();

    if !mode_a && !mode_b && read_only_job.is_none() && herded_job.is_none() {
        return Outcome::Done(ExitCode::SUCCESS);
    }

    let Ok(Value::Object(payload)) = serde_json::from_str::<Value>(stdin) else {
        return Outcome::Done(ExitCode::SUCCESS);
    };

    let tool_name = payload
        .get("tool_name")
        .or_else(|| payload.get("toolName"))
        .and_then(Value::as_str)
        .unwrap_or("");

    if let Some(job) = &read_only_job {
        let cwd = payload
            .get("cwd")
            .and_then(Value::as_str)
            .filter(|c| !c.is_empty())
            .map(PathBuf::from)
            .or_else(|| std::env::current_dir().ok())
            .unwrap_or_default();
        let mailbox = job_mailbox(&cwd, job);
        let input = payload.get("tool_input").and_then(Value::as_object);
        if let Some(reason) = evaluate_read_only(tool_name, input, &cwd, mailbox.as_deref()) {
            return deny(&payload, &reason);
        }
    }

    if let Some(reason) = evaluate_mode_a_tool(mode_a, tool_name) {
        return deny(&payload, &reason);
    }

    if tool_name != "Bash" {
        return Outcome::Done(ExitCode::SUCCESS);
    }

    let command = payload
        .get("tool_input")
        .and_then(Value::as_object)
        .and_then(|m| m.get("command").or_else(|| m.get("cmd")))
        .and_then(Value::as_str)
        .unwrap_or("");

    if command.is_empty() {
        return Outcome::Done(ExitCode::SUCCESS);
    }

    if let Some(job) = &herded_job {
        let cwd = payload
            .get("cwd")
            .and_then(Value::as_str)
            .filter(|c| !c.is_empty())
            .map(PathBuf::from)
            .or_else(|| std::env::current_dir().ok())
            .unwrap_or_default();
        if let Some(reason) = evaluate_full_suite(command, &cwd, job) {
            return deny(&payload, &reason);
        }
    }

    if mode_a
        && let Some(reason) = evaluate_mode_a(command) {
            return deny(&payload, &reason);
        }

    if mode_b
        && let Some(reason) = evaluate_mode_b(command, &supervisor_allowed) {
            return deny(&payload, &reason);
        }

    Outcome::Done(ExitCode::SUCCESS)
}

fn deny(payload: &Map<String, Value>, reason: &str) -> Outcome {
    eprintln!("{reason}");
    let cwd = payload
        .get("cwd")
        .and_then(Value::as_str)
        .filter(|c| !c.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_default();
    let root = store_root(&cwd);
    let session = payload.get("session_id").and_then(Value::as_str);
    crate::errors::record_guard_deny(&root, "worker-guard", None, reason, session);
    Outcome::Done(ExitCode::from(2))
}

pub(crate) fn evaluate_mode_a(command: &str) -> Option<String> {
    let fenced = fence_heredocs(command);
    let deep = tokenize_deep(&fenced);

    if deep.truncated {
        let words: Vec<String> = deep
            .tokens
            .iter()
            .flat_map(|t| t.split_whitespace().map(str::to_string))
            .collect();
        if find_git_invocations(&words)
            .iter()
            .any(|i| i.subcommand.as_deref() == Some("push"))
        {
            return Some(mode_a_denial("`git push`"));
        }
        for word in &words {
            let base = command_basename(word);
            if base == "gh" {
                return Some(mode_a_denial("`gh`"));
            }
            if matches!(base.as_str(), "claude" | "codex" | "pi" | "opencode") {
                return Some(mode_a_denial(&format!("`{base}`")));
            }
            if base == "paseo" {
                return Some(mode_a_denial("`paseo`"));
            }
            if base == "bee" {
                return Some(mode_a_denial("`bee`"));
            }
        }
    }

    for segment in deep.tokens.split(|t| is_separator(t)) {
        if segment.is_empty() {
            continue;
        }

        let invocations = find_git_invocations(segment);
        if invocations
            .iter()
            .any(|i| i.subcommand.as_deref() == Some("push"))
        {
            return Some(mode_a_denial("`git push`"));
        }

        let Some((head_index, head)) = outward_segment_head(segment) else {
            continue;
        };
        let rest = &segment[head_index + 1..];

        if head == "gh" {
            let (sub, args) = gh_sub_and_args(rest);
            if !gh_read_only_form(sub, args) {
                let verb = args.iter().find(|t| !t.starts_with('-'));
                let blocked = match verb {
                    Some(v) => format!("`gh {sub} {v}`"),
                    None => format!("`gh {sub}`"),
                };
                return Some(mode_a_denial(&blocked));
            }
            continue;
        }

        if matches!(head.as_str(), "claude" | "codex" | "pi" | "opencode") {
            if !codex_read_only_exec(&head, rest) {
                return Some(mode_a_denial(&format!("`{head}`")));
            }
            continue;
        }

        if head == "paseo" {
            return Some(mode_a_denial("`paseo`"));
        }

        let raw_head = &segment[head_index];
        if head == "bee" || raw_head == "bee" || raw_head.ends_with("/bee") {
            let non_flag_args: Vec<&str> = rest
                .iter()
                .map(String::as_str)
                .filter(|a| !a.starts_with('-'))
                .collect();
            if let Some(&first_verb) = non_flag_args.first() {
                if first_verb == "dispatch" {
                    return Some(mode_a_denial("`bee dispatch`"));
                }
                if first_verb == "gate" {
                    return Some(mode_a_denial("`bee gate`"));
                }
                if non_flag_args.get(0..2) == Some(&["herding", "run"]) {
                    return Some(mode_a_denial("`bee herding run`"));
                }
                if non_flag_args.get(0..2) == Some(&["worktree", "merge"]) {
                    return Some(mode_a_denial("`bee worktree merge`"));
                }
            }
        }
    }

    None
}

pub(crate) fn evaluate_mode_a_tool(mode_a: bool, tool_name: &str) -> Option<String> {
    (mode_a && tool_name.starts_with("mcp__paseo__")).then(|| mode_a_denial(&format!("`{tool_name}`")))
}

pub(crate) fn evaluate_mode_b(command: &str, supervisor_allowed: &str) -> Option<String> {
    mode_b_blocked(command, supervisor_allowed).map(|blocked| mode_b_denial(&blocked))
}

fn mode_b_blocked(command: &str, supervisor_allowed: &str) -> Option<String> {
    if command.contains("$(") || command.contains('`') || command.contains('>') {
        return Some(command.to_string());
    }

    let allowed_prefixes = allowed_prefixes(supervisor_allowed);

    let fenced = fence_heredocs(command);
    let deep = tokenize_deep(&fenced);
    if deep.truncated {
        return Some(command.to_string());
    }

    prefix_blocked(&deep.tokens, &allowed_prefixes)
}

fn allowed_prefixes(supervisor_allowed: &str) -> Vec<String> {
    let mut allowed_prefixes = Vec::new();
    for entry in supervisor_allowed.split(',') {
        let entry = entry.trim();
        if let Some(rest) = entry.strip_prefix("Bash(")
            && let Some(inner) = rest.strip_suffix(')') {
                let prefix = if let Some(p) = inner.strip_suffix(":*") {
                    p
                } else if let Some(p) = inner.strip_suffix('*') {
                    p
                } else {
                    inner
                };
                allowed_prefixes.push(prefix.trim().to_string());
            }
    }
    allowed_prefixes
}

fn prefix_blocked(tokens: &[String], allowed_prefixes: &[String]) -> Option<String> {
    for segment in tokens.split(|t| is_separator(t)) {
        if segment.is_empty() {
            continue;
        }

        let mut norm_tokens = segment.to_vec();
        let first = &norm_tokens[0];
        if first == "bee"
            || first == "./.bee/bin/bee"
            || (first.starts_with('/') && first.ends_with("/.bee/bin/bee"))
        {
            norm_tokens[0] = ".bee/bin/bee".to_string();
        }

        let norm_segment = norm_tokens.join(" ");
        let trimmed_segment = norm_segment.trim();

        let allowed = allowed_prefixes.iter().any(|prefix| {
            trimmed_segment == prefix || trimmed_segment.starts_with(&format!("{prefix} "))
        });

        if !allowed {
            return Some(trimmed_segment.to_string());
        }
    }

    None
}

fn read_only_job() -> Option<String> {
    let flag = std::env::var("BEE_HERDING_READ_ONLY").unwrap_or_default();
    let job = std::env::var("BEE_HERDING_JOB_ID").unwrap_or_default();
    let job = job.trim();
    (!flag.trim().is_empty() && !job.is_empty()).then(|| job.to_string())
}

fn herded_job(herding_worker: &str) -> Option<String> {
    let job = std::env::var("BEE_HERDING_JOB_ID").unwrap_or_default();
    let job = job.trim();
    (!herding_worker.is_empty() && !job.is_empty()).then(|| job.to_string())
}

fn evaluate_full_suite(command: &str, cwd: &Path, job: &str) -> Option<String> {
    let mailbox = job_mailbox(cwd, job)?;
    let spec = crate::fsutil::read_json(&mailbox.join("job.json"));
    let crate::fsutil::ReadJson::Parsed(Value::Object(spec)) = spec else { return None };
    let cell_id = spec.get("cell_id").and_then(Value::as_str).filter(|id| !id.trim().is_empty())?;
    let root = mailbox.parent()?.parent()?.parent()?;
    let cell = crate::verbs::cells::read_cell(root, cell_id).ok().flatten()?;
    let Value::Object(cell) = cell else { return None };
    let suite = crate::verbs::cells::full_suite_hit(root, &cell, command).ok().flatten()?;
    let verify = cell.get("verify").and_then(Value::as_str).unwrap_or("the cell verify");
    Some(format!(
        "bee worker-guard denied this shell command: it starts the full suite (`{suite}`). The affected tests run once per feature through `bee test --affected --base <ref>`, or the full suite when the project has no test_impact map, not inside a cell. FIX: run the cell verify instead: {verify}"
    ))
}

fn job_mailbox(cwd: &Path, job: &str) -> Option<PathBuf> {
    if job == "." || job == ".." || job.contains(['/', '\\']) {
        return None;
    }
    Some(store_root(cwd).join(".bee").join("mailbox").join(job))
}

fn store_root(cwd: &Path) -> PathBuf {
    match crate::roots::resolve_roots_core(cwd) {
        crate::roots::Resolution::Ordinary { store_root, .. } => store_root,
        crate::roots::Resolution::LinkedValid { main_root, .. } => main_root,
        _ => cwd.to_path_buf(),
    }
}

fn settle(path: &Path) -> PathBuf {
    let mut lexical = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                lexical.pop();
            }
            other => lexical.push(other),
        }
    }
    let mut existing = lexical;
    let mut tail = Vec::new();
    while !existing.exists() {
        let Some(name) = existing.file_name().map(|n| n.to_os_string()) else { break };
        tail.push(name);
        existing.pop();
    }
    let mut out = existing.canonicalize().unwrap_or(existing);
    for name in tail.iter().rev() {
        out.push(name);
    }
    out
}

fn in_mailbox(target: &str, cwd: Option<&Path>, mailbox: Option<&Path>) -> bool {
    let Some(mailbox) = mailbox else { return false };
    if target.is_empty() || target.starts_with('~') || target.contains(['$', '*', '?', '[']) {
        return false;
    }
    let raw = Path::new(target);
    let absolute = match (raw.is_absolute(), cwd) {
        (true, _) => raw.to_path_buf(),
        (false, Some(cwd)) => cwd.join(raw),
        (false, None) => return false,
    };
    let target = settle(&absolute);
    let zone = settle(mailbox);
    target != zone && target.starts_with(&zone)
}

pub(crate) fn evaluate_read_only(
    tool_name: &str,
    input: Option<&Map<String, Value>>,
    cwd: &Path,
    mailbox: Option<&Path>,
) -> Option<String> {
    let field = |keys: &[&str]| {
        input
            .and_then(|m| keys.iter().find_map(|k| m.get(*k).and_then(Value::as_str)))
            .unwrap_or("")
            .to_string()
    };
    if WRITE_TOOLS.contains(&tool_name) {
        let target = field(&["file_path", "notebook_path", "path"]);
        if in_mailbox(&target, Some(cwd), mailbox) {
            return None;
        }
        return Some(read_only_denial(&format!("`{tool_name}` on `{target}`"), mailbox));
    }
    if matches!(tool_name, "EnterWorktree" | "ExitWorktree") || tool_name.starts_with("mcp__") {
        return Some(read_only_denial(&format!("`{tool_name}`"), mailbox));
    }
    if matches!(tool_name, "Bash" | "Monitor") {
        return read_only_bash_blocked(&field(&["command", "cmd"]), cwd, mailbox)
            .map(|blocked| read_only_denial(&blocked, mailbox));
    }
    None
}

fn read_only_bash_blocked(command: &str, cwd: &Path, mailbox: Option<&Path>) -> Option<String> {
    let moves_cwd = tokenize(command)
        .split(|t| is_separator(t))
        .any(|segment| segment.first().is_some_and(|head| command_basename(head) == "cd"));
    let cwd = (!moves_cwd).then_some(cwd);
    if ["$(", "`", "<(", ">("].iter().any(|s| command.contains(s)) {
        return Some("command substitution".to_string());
    }
    let stripped = match strip_redirects(&fence_heredocs(command), cwd, mailbox) {
        Ok(s) => s,
        Err(target) => return Some(format!("a redirect to {target} outside the job mailbox")),
    };
    let deep = tokenize_deep(&stripped);
    if deep.truncated {
        return Some("a command nested too deep to read".to_string());
    }
    if deep.tokens != tokenize(&stripped) {
        return Some("`sh -c` or `eval`".to_string());
    }
    let tokens = match strip_for_loops(&deep.tokens) {
        Ok(tokens) => tokens,
        Err(shape) => return Some(shape),
    };
    for segment in tokens.split(|t| is_separator(t)) {
        if let Some(blocked) = read_only_segment_blocked(segment, cwd, mailbox) {
            return Some(blocked);
        }
    }
    if stripped.contains('>') {
        return Some(format!("`{stripped}`"));
    }
    prefix_blocked(&tokens, &allowed_prefixes(READ_ONLY_ALLOWED)).map(|blocked| format!("`{blocked}`"))
}

fn strip_for_loops(tokens: &[String]) -> Result<Vec<String>, String> {
    let mut out = Vec::with_capacity(tokens.len());
    let mut depth = 0usize;
    let mut expect_do = false;
    let mut segments = tokens.split(|t| is_separator(t)).peekable();
    let mut separators = tokens.iter().filter(|t| is_separator(t));
    while let Some(mut segment) = segments.next() {
        let loop_shape = || "a `for` loop that is not `for NAME in WORDS; do COMMANDS; done`".to_string();
        if segment.first().map(String::as_str) == Some("do") {
            if !expect_do {
                return Err(loop_shape());
            }
            expect_do = false;
            segment = &segment[1..];
        } else if expect_do && !segment.is_empty() {
            return Err(loop_shape());
        }
        let kept: &[String] = match segment.first().map(String::as_str) {
            Some("for") => {
                let named = segment.get(1).is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'));
                if !named || segment.get(2).map(String::as_str) != Some("in") {
                    return Err(loop_shape());
                }
                depth += 1;
                expect_do = true;
                &[]
            }
            Some("done") => {
                if depth == 0 || segment.len() != 1 {
                    return Err(loop_shape());
                }
                depth -= 1;
                &[]
            }
            _ => segment,
        };
        out.extend(kept.iter().cloned());
        if segments.peek().is_some()
            && let Some(sep) = separators.next() {
                out.push(sep.clone());
            }
    }
    if depth != 0 || expect_do {
        return Err("a `for` loop that is not `for NAME in WORDS; do COMMANDS; done`".to_string());
    }
    Ok(out)
}

fn strip_redirects(command: &str, cwd: Option<&Path>, mailbox: Option<&Path>) -> Result<String, String> {
    let chars: Vec<char> = command.chars().collect();
    let n = chars.len();
    let mut out = String::with_capacity(command.len());
    let mut i = 0usize;
    while i < n {
        let ch = chars[i];
        if ch == '"' || ch == '\'' {
            let end = chars[i + 1..].iter().position(|&c| c == ch).map_or(n, |p| p + i + 2);
            out.extend(&chars[i..end]);
            i = end;
            continue;
        }
        if ch == '\\' && i + 1 < n {
            out.push(ch);
            out.push(chars[i + 1]);
            i += 2;
            continue;
        }
        if ch == '\n' || ch == '\r' {
            out.push(';');
            i += 1;
            continue;
        }
        if ch != '>' {
            out.push(ch);
            i += 1;
            continue;
        }
        i += 1;
        if i < n && (chars[i] == '>' || chars[i] == '|') {
            i += 1;
        }
        while i < n && (chars[i] == ' ' || chars[i] == '\t') {
            i += 1;
        }
        let duplicate = i < n && chars[i] == '&';
        if duplicate {
            i += 1;
        }
        let mut target = String::new();
        while i < n && !chars[i].is_whitespace() && !matches!(chars[i], ';' | '&' | '|' | '<' | '>' | '(' | ')') {
            let c = chars[i];
            if c == '"' || c == '\'' {
                let close = chars[i + 1..].iter().position(|&q| q == c).map_or(n, |p| p + i + 1);
                target.extend(&chars[i + 1..close]);
                i = (close + 1).min(n);
                continue;
            }
            target.push(c);
            i += 1;
        }
        let fd_copy = duplicate && (target == "-" || (!target.is_empty() && target.chars().all(|c| c.is_ascii_digit())));
        if !fd_copy && target != "/dev/null" && !in_mailbox(&target, cwd, mailbox) {
            return Err(format!("`{target}`"));
        }
        out.push(' ');
    }
    Ok(out)
}

fn read_only_segment_blocked(segment: &[String], cwd: Option<&Path>, mailbox: Option<&Path>) -> Option<String> {
    let (head, args) = segment.split_first()?;
    match command_basename(head).as_str() {
        "rg" if args.iter().any(|a| a == "--pre" || a.starts_with("--pre=")) => Some("`rg --pre`".to_string()),
        "fd" if args.iter().any(|a| fd_exec_flag(a)) => Some("`fd --exec`".to_string()),
        "git" if args.iter().any(|a| a == "--output" || a.starts_with("--output=")) => {
            Some("`git --output`".to_string())
        }
        "mv" => {
            let unsafe_flag = args.iter().any(|a| a.starts_with('-') && !MV_SAFE_FLAGS.contains(&a.as_str()));
            let paths: Vec<&String> = args.iter().filter(|a| !a.starts_with('-')).collect();
            let outside = paths.len() < 2 || paths.iter().any(|p| !in_mailbox(p, cwd, mailbox));
            (unsafe_flag || outside).then(|| "`mv` outside the job mailbox".to_string())
        }
        _ => None,
    }
}

fn fd_exec_flag(arg: &str) -> bool {
    matches!(arg, "--exec" | "--exec-batch")
        || arg.starts_with("--exec=")
        || arg.starts_with("--exec-batch=")
        || (arg.starts_with('-') && !arg.starts_with("--") && arg.contains(['x', 'X']))
}

fn read_only_denial(blocked: &str, mailbox: Option<&Path>) -> String {
    let zone = mailbox.map(|m| format!(" ({})", m.display())).unwrap_or_default();
    format!(
        "bee worker-guard denied this call: {blocked} is not allowed — this herded run is read-only. You may still write your ack, report and result files in your job mailbox{zone}. FIX: put a blocker in your result file, or send it with `bee herding notify`."
    )
}

fn mode_a_denial(blocked: &str) -> String {
    format!(
        "bee worker-guard denied this shell command: {blocked} is not allowed for a Paseo worker. FIX: stop and report blocked; the leader does this step."
    )
}

fn mode_b_denial(blocked: &str) -> String {
    format!(
        "bee worker-guard denied this shell command: `{blocked}` is outside the supervisor allowlist. FIX: run only commands permitted by the supervisor allowlist."
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_a_denies_table() {
        assert!(evaluate_mode_a("git push").is_some());
        assert!(evaluate_mode_a("gh pr create").is_some());
        assert!(evaluate_mode_a("pi -p x").is_some());
        assert!(evaluate_mode_a("claude").is_some());
        assert!(evaluate_mode_a("paseo ls").is_some());
        assert!(evaluate_mode_a("bee dispatch prepare").is_some());
        assert!(evaluate_mode_a(".bee/bin/bee herding run").is_some());
        assert!(evaluate_mode_a("bee gate").is_some());
        assert!(evaluate_mode_a("cargo test && git push").is_some());
    }

    #[test]
    fn mode_a_allows_table() {
        assert!(evaluate_mode_a("gh pr view").is_none());
        assert!(evaluate_mode_a("cargo test").is_none());
        assert!(evaluate_mode_a("git commit").is_none());
        assert!(evaluate_mode_a("git status").is_none());
        assert!(evaluate_mode_a("bee cells list").is_none());
    }

    #[test]
    fn mode_a_tool_table() {
        assert!(evaluate_mode_a_tool(true, "mcp__paseo__create_agent").is_some_and(|r| r.contains("mcp__paseo__create_agent")));
        assert!(evaluate_mode_a_tool(true, "mcp__paseo__kill_agent").is_some());
        assert!(evaluate_mode_a_tool(true, "mcp__other__x").is_none());
        assert!(evaluate_mode_a_tool(true, "Read").is_none());
        assert!(evaluate_mode_a_tool(false, "mcp__paseo__create_agent").is_none());
    }

    #[test]
    fn mode_b_table() {
        let allowed = "Bash(.bee/bin/bee status:*),Read";
        assert!(evaluate_mode_b(".bee/bin/bee status --json", allowed).is_none());
        assert!(evaluate_mode_b("rm -rf x", allowed).is_some());
        assert!(evaluate_mode_b(".bee/bin/bee status; rm x", allowed).is_some());
        assert!(evaluate_mode_b(".bee/bin/bee status > f", allowed).is_some());
    }

    fn nested_wrapper(depth: usize) -> String {
        let mut command = "rg x".to_string();
        for _ in 0..depth {
            let escaped: String = command
                .chars()
                .flat_map(|c| if matches!(c, ' ' | '\\' | '\'' | '"' | ';' | '&' | '|') { vec!['\\', c] } else { vec![c] })
                .collect();
            command = format!("sh -c {escaped}");
        }
        command
    }

    #[test]
    fn read_only_table() {
        let tmp = tempfile::tempdir().unwrap();
        let cwd = tmp.path();
        let mailbox = cwd.join(".bee").join("mailbox").join("job-1");
        let mb = mailbox.display().to_string();
        let bash = |command: &str| {
            let input = serde_json::json!({ "command": command });
            evaluate_read_only("Bash", input.as_object(), cwd, Some(&mailbox))
        };
        let write = |tool: &str, path: &str| {
            let input = serde_json::json!({ "file_path": path, "content": "x" });
            evaluate_read_only(tool, input.as_object(), cwd, Some(&mailbox))
        };

        for allowed in [
            "rg -n foo src".to_string(),
            "git log --oneline -5".to_string(),
            "git status 2>&1".to_string(),
            ".bee/bin/bee herding notify --kind progress --text hi".to_string(),
            format!("mv '{mb}/result-1.json.tmp' '{mb}/result-1.json'"),
            format!("cat src/a.rs > '{mb}/report.md'"),
            format!("cat > '{mb}/ack-1.json' <<'EOF'\n{{\"ok\": true}}\nEOF"),
            "cd x && rg y".to_string(),
            format!("cd src && cat a.rs > '{mb}/report.md'"),
            "rg foo 2>/dev/null".to_string(),
            "rg foo >/dev/null 2>&1".to_string(),
            "rg foo 2> '/dev/null'".to_string(),
        ] {
            assert!(bash(&allowed).is_none(), "expected allow: {allowed} -> {:?}", bash(&allowed));
        }
        assert!(write("Write", &format!("{mb}/result-1.json")).is_none());
        assert!(write("Write", ".bee/mailbox/job-1/result-1.json").is_none());
        assert!(write("MultiEdit", &format!("{mb}/report.md")).is_none());
        assert!(evaluate_read_only("Read", None, cwd, Some(&mailbox)).is_none());
        let monitor = |command: &str| {
            let input = serde_json::json!({ "command": command, "description": "watch" });
            evaluate_read_only("Monitor", input.as_object(), cwd, Some(&mailbox))
        };
        assert!(monitor("rg -n foo src").is_none());
        assert!(monitor("echo x > src/a.rs").is_some());
        for tool in ["EnterWorktree", "ExitWorktree", "mcp__fs__write_file"] {
            let input = serde_json::json!({ "path": format!("{mb}/r"), "content": "x" });
            let reason = evaluate_read_only(tool, input.as_object(), cwd, Some(&mailbox))
                .unwrap_or_else(|| panic!("expected deny: {tool}"));
            assert!(reason.contains(&format!("`{tool}`")) && reason.contains("read-only"), "{reason}");
        }

        for denied in [
            "cat $(echo src/a.rs)".to_string(),
            "cat `echo src/a.rs`".to_string(),
            nested_wrapper(6),
            "cat a.rs > src/b.rs".to_string(),
            "cat a.rs >> /tmp/out.txt".to_string(),
            format!("cat a.rs > '{mb}/../../x'"),
            "rg foo | sed s/a/b/".to_string(),
            "rg --pre cat foo".to_string(),
            "rg --pre=cat foo".to_string(),
            "fd -x rm".to_string(),
            "fd -X rm".to_string(),
            "fd --exec rm".to_string(),
            "fd --exec-batch rm".to_string(),
            "git log --output=/tmp/x".to_string(),
            "git diff --output /tmp/x".to_string(),
            "sed -i s/a/b/ src/a.rs".to_string(),
            "find . -delete".to_string(),
            "rg -l foo | xargs rm".to_string(),
            "cat a.rs | tee src/b.rs".to_string(),
            "env rm a.rs".to_string(),
            "sh -c 'cat a.rs'".to_string(),
            "eval cat a.rs".to_string(),
            "rg foo\nrm a.rs".to_string(),
            "rm a.rs".to_string(),
            format!("mv '{mb}/a' src/a.rs"),
            format!("mv --target-directory=src '{mb}/a'"),
            "cd src && cat a.rs > .bee/mailbox/job-1/x".to_string(),
            "cd src && mv .bee/mailbox/job-1/a .bee/mailbox/job-1/b".to_string(),
            "rg foo > /dev/sda".to_string(),
            "rg foo 2>/dev/null2".to_string(),
            "rg foo > ./dev/null".to_string(),
            "rg foo > /dev/../dev/null".to_string(),
        ] {
            let reason = bash(&denied).unwrap_or_else(|| panic!("expected deny: {denied}"));
            assert!(reason.contains("read-only") && reason.contains("bee herding notify"), "{reason}");
        }
        assert!(bash(&nested_wrapper(6)).unwrap().contains("nested too deep"));
        assert!(bash("sh -c 'cat a.rs'").unwrap().contains("`sh -c` or `eval`"));
        assert!(write("Write", "src/a.rs").is_some());
        assert!(write("Edit", &format!("{mb}/../job-2/result-1.json")).is_some());
        assert!(write("Write", "").is_some());
        assert!(evaluate_read_only("Write", serde_json::json!({ "file_path": format!("{mb}/r") }).as_object(), cwd, None).is_some());
    }

    #[test]
    fn read_only_allows_grep_and_a_for_loop_of_read_only_commands() {
        let tmp = tempfile::tempdir().unwrap();
        let cwd = tmp.path();
        let mailbox = cwd.join(".bee").join("mailbox").join("job-1");
        let mb = mailbox.display().to_string();
        let bash = |command: &str| {
            let input = serde_json::json!({ "command": command });
            evaluate_read_only("Bash", input.as_object(), cwd, Some(&mailbox))
        };
        for allowed in [
            "grep -rn \"waiting-on\" src | head".to_string(),
            "for k in a b; do rg -c \"$k\" src; done".to_string(),
            "for k in a b\ndo\n  rg -c \"$k\" src\ndone".to_string(),
            "for k in a b; do rg -c \"$k\" src; done | head".to_string(),
            "for k in a b; do for j in c d; do grep -c \"$k$j\" src/a.rs; done; done".to_string(),
            format!("for k in a b; do rg -c \"$k\" src; done > '{mb}/counts.txt'"),
        ] {
            assert!(bash(&allowed).is_none(), "expected allow: {allowed} -> {:?}", bash(&allowed));
        }
        for denied in [
            "for k in a b; do echo \"$k\" > src/out.txt; done".to_string(),
            "for k in a b; do touch \"$k\"; done".to_string(),
            "for k in a b; do rg -c \"$k\" src; done > src/out.txt".to_string(),
            "for k in a b; do rg --pre cat \"$k\"; done".to_string(),
            "for k in a b; do rg -c \"$k\" src".to_string(),
            "for k in a b; do rg -c \"$k\" src; done; done".to_string(),
            "for k in a b; rg -c \"$k\" src; done".to_string(),
            "for k a b; do rg -c \"$k\" src; done".to_string(),
            "do rg x; done".to_string(),
            "while true; do rg x; done".to_string(),
            "for k in a b; do rm \"$k\"; done".to_string(),
            "grep foo src > src/out.txt".to_string(),
        ] {
            let reason = bash(&denied).unwrap_or_else(|| panic!("expected deny: {denied}"));
            assert!(reason.contains("read-only"), "{reason}");
        }
    }

    #[test]
    fn read_only_allows_date_echo_stat_and_pwd() {
        let tmp = tempfile::tempdir().unwrap();
        let cwd = tmp.path();
        let mailbox = cwd.join(".bee").join("mailbox").join("job-1");
        let mb = mailbox.display().to_string();
        let bash = |command: &str| {
            let input = serde_json::json!({ "command": command });
            evaluate_read_only("Bash", input.as_object(), cwd, Some(&mailbox))
        };
        for allowed in [
            "date -u".to_string(),
            "echo ok".to_string(),
            "stat src/a.rs".to_string(),
            "pwd".to_string(),
            "date -u && pwd".to_string(),
            format!("echo ok > '{mb}/progress.jsonl'"),
        ] {
            assert!(bash(&allowed).is_none(), "expected allow: {allowed} -> {:?}", bash(&allowed));
        }
        for denied in [
            "echo x > src/a.rs",
            "echo $(date -u)",
            "echo `date -u`",
            "sh -c 'echo ok'",
            "eval echo ok",
            "date -u | tee src/a.rs",
        ] {
            assert!(bash(denied).is_some(), "expected deny: {denied}");
        }
    }

    #[test]
    fn read_only_echo_and_date_redirect_edges() {
        let tmp = tempfile::tempdir().unwrap();
        let cwd = tmp.path();
        let mailbox = cwd.join(".bee").join("mailbox").join("job-1");
        let mb = mailbox.display().to_string();
        let bash = |command: &str| {
            let input = serde_json::json!({ "command": command });
            evaluate_read_only("Bash", input.as_object(), cwd, Some(&mailbox))
        };
        for allowed in [
            format!("date -u +%FT%TZ >> '{mb}/progress.jsonl'"),
            format!("echo '{{\"step\":\"ack\"}}' >> {mb}/progress.jsonl"),
            "stat -c %s src/a.rs 2>/dev/null".to_string(),
            "pwd; echo ok".to_string(),
        ] {
            assert!(bash(&allowed).is_none(), "expected allow: {allowed} -> {:?}", bash(&allowed));
        }
        for denied in [
            "echo ok >> src/a.rs".to_string(),
            "echo ok >| src/a.rs".to_string(),
            "pwd > /tmp/where".to_string(),
            format!("echo ok > '{mb}/../escape'"),
            format!("date -u 2>&1 > '{mb}/../../x'"),
        ] {
            let reason = bash(&denied).unwrap_or_else(|| panic!("expected deny: {denied}"));
            assert!(reason.contains("outside the job mailbox"), "{denied} -> {reason}");
        }
        for denied in ["echo \"$(date -u)\"", "echo <(stat a)", "stat $(pwd)/a"] {
            let reason = bash(denied).unwrap_or_else(|| panic!("expected deny: {denied}"));
            assert!(reason.contains("command substitution"), "{denied} -> {reason}");
        }
    }

    #[test]
    fn read_only_judges_a_middle_tilde_mailbox_path_by_where_it_points() {
        let tmp = tempfile::tempdir().unwrap();
        let cwd = tmp.path();
        let short = cwd.join("RUN~1");
        std::fs::create_dir_all(&short).unwrap();
        let mailbox = short.join(".bee").join("mailbox").join("job-1");
        let mb = mailbox.display().to_string();
        let bash = |command: &str| {
            let input = serde_json::json!({ "command": command });
            evaluate_read_only("Bash", input.as_object(), cwd, Some(&mailbox))
        };
        let write = |tool: &str, path: &str| {
            let input = serde_json::json!({ "file_path": path, "content": "x" });
            evaluate_read_only(tool, input.as_object(), cwd, Some(&mailbox))
        };

        let moved = format!("mv '{mb}/result-1.json.tmp' '{mb}/result-1.json'");
        assert!(bash(&moved).is_none(), "expected allow: {moved} -> {:?}", bash(&moved));
        assert!(write("Write", &format!("{mb}/report-1.md")).is_none());

        let home_move = format!("mv ~/a '{mb}/b'");
        assert!(bash(&home_move).is_some(), "expected deny: {home_move}");
    }

    fn worker_full_suite_fixture(root: &Path, job: &str, cell_id: Option<&str>, full_suite_reason: Option<&str>) {
        std::fs::create_dir_all(root.join(".bee").join("cells")).unwrap();
        std::fs::write(root.join(".bee").join("onboarding.json"), "{}").unwrap();
        std::fs::write(
            root.join(".bee").join("config.json"),
            serde_json::json!({"commands": {"test": "cargo test --release"}}).to_string(),
        )
        .unwrap();
        let mut cell = serde_json::json!({
            "id": "wf-1", "title": "t", "status": "claimed", "lane": "tiny", "feature": "f",
            "verify": "cargo test --release wf_filter"
        });
        if let Some(reason) = full_suite_reason {
            cell["full_suite_reason"] = serde_json::json!(reason);
        }
        std::fs::write(root.join(".bee").join("cells").join("wf-1.json"), cell.to_string()).unwrap();
        let mailbox = root.join(".bee").join("mailbox").join(job);
        std::fs::create_dir_all(&mailbox).unwrap();
        let spec = match cell_id {
            Some(id) => serde_json::json!({"job_id": job, "cell_id": id}),
            None => serde_json::json!({"job_id": job}),
        };
        std::fs::write(mailbox.join("job.json"), spec.to_string()).unwrap();
    }

    #[test]
    fn worker_full_suite_refuses_the_declared_suite_bee_test_and_env_prefixed_suite() {
        let tmp = tempfile::tempdir().unwrap();
        let cwd = tmp.path();
        worker_full_suite_fixture(cwd, "job-1", Some("wf-1"), None);
        for command in [
            "cargo test --release",
            "bee test",
            ".bee/bin/bee test",
            "RUST_LOG=debug cargo test --release",
            "cd packages && cargo test --release",
            "bee test --affected --base main",
            ".bee/bin/bee test --affected --base abc --committed",
        ] {
            let reason = evaluate_full_suite(command, cwd, "job-1")
                .unwrap_or_else(|| panic!("expected refusal: {command}"));
            assert!(reason.contains("starts the full suite"), "{reason}");
            assert!(reason.contains("cargo test --release wf_filter"), "the refusal names the cell verify: {reason}");
        }
    }

    #[test]
    fn worker_full_suite_allows_a_filtered_test_and_a_cell_with_a_full_suite_reason() {
        let tmp = tempfile::tempdir().unwrap();
        let cwd = tmp.path();
        worker_full_suite_fixture(cwd, "job-1", Some("wf-1"), None);
        for command in [
            "cargo test --release wf_filter",
            "cargo test --release -- --exact a::b",
            "rg -n foo src",
            "bee test --affected --base main --dry-run",
        ] {
            assert!(evaluate_full_suite(command, cwd, "job-1").is_none(), "expected allow: {command}");
        }
        worker_full_suite_fixture(cwd, "job-1", Some("wf-1"), Some("cross-cutting rename"));
        for command in ["cargo test --release", "bee test"] {
            assert!(evaluate_full_suite(command, cwd, "job-1").is_none(), "full_suite_reason allows: {command}");
        }
    }

    #[test]
    fn worker_full_suite_does_not_refuse_a_job_with_no_cell_id() {
        let tmp = tempfile::tempdir().unwrap();
        let cwd = tmp.path();
        worker_full_suite_fixture(cwd, "job-1", None, None);
        assert!(evaluate_full_suite("cargo test --release", cwd, "job-1").is_none());
        assert!(evaluate_full_suite("bee test", cwd, "job-1").is_none());
    }

    #[test]
    fn worker_full_suite_exits_two_through_the_hook_only_for_a_herded_job() {
        let _guard = crate::hooks::herding_env_lock();
        let keys = ["BEE_HERDING_WORKER", "PASEO_AGENT_ID", "BEE_SUPERVISOR_ALLOWED", "BEE_HERDING_READ_ONLY", "BEE_HERDING_JOB_ID"];
        let prior: Vec<_> = keys.iter().map(|k| std::env::var_os(k)).collect();
        let tmp = tempfile::tempdir().unwrap();
        worker_full_suite_fixture(tmp.path(), "job-1", Some("wf-1"), None);
        let run_bash = |command: &str| {
            let payload = serde_json::json!({
                "tool_name": "Bash",
                "cwd": tmp.path().display().to_string(),
                "tool_input": { "command": command }
            });
            match run(&[], &payload.to_string()) {
                Outcome::Done(code) => format!("{code:?}"),
                Outcome::Delegate => "delegate".to_string(),
            }
        };
        for k in keys {
            unsafe { std::env::remove_var(k) };
        }
        let outside_a_herd = run_bash("cargo test --release");
        unsafe { std::env::set_var("BEE_HERDING_WORKER", "1") };
        unsafe { std::env::set_var("BEE_HERDING_JOB_ID", "job-1") };
        let refused = run_bash("cargo test --release");
        let filtered = run_bash("cargo test --release wf_filter");
        for (k, v) in keys.iter().zip(prior) {
            match v {
                Some(v) => unsafe { std::env::set_var(k, v) },
                None => unsafe { std::env::remove_var(k) },
            }
        }
        let expected_two = format!("{:?}", std::process::ExitCode::from(2));
        assert_ne!(outside_a_herd, expected_two);
        assert_eq!(refused, expected_two);
        assert_ne!(filtered, expected_two);
    }

    #[test]
    fn read_only_env_gates_non_bash_tools() {
        let _guard = crate::hooks::herding_env_lock();
        let keys = ["BEE_HERDING_WORKER", "PASEO_AGENT_ID", "BEE_SUPERVISOR_ALLOWED", "BEE_HERDING_READ_ONLY", "BEE_HERDING_JOB_ID"];
        let prior: Vec<_> = keys.iter().map(|k| std::env::var_os(k)).collect();
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join(".bee")).unwrap();
        std::fs::write(tmp.path().join(".bee").join("onboarding.json"), "{}").unwrap();
        let code = |path: &str| {
            let payload = serde_json::json!({
                "tool_name": "Write",
                "cwd": tmp.path().display().to_string(),
                "tool_input": { "file_path": path, "content": "x" }
            });
            match run(&[], &payload.to_string()) {
                Outcome::Done(code) => format!("{code:?}"),
                Outcome::Delegate => "delegate".to_string(),
            }
        };

        for k in keys {
            unsafe { std::env::remove_var(k) };
        }
        unsafe { std::env::set_var("BEE_HERDING_JOB_ID", "job-1") };
        let free = code("src/a.rs");
        unsafe { std::env::set_var("BEE_HERDING_READ_ONLY", "1") };
        let outside = code("src/a.rs");
        let inside = code(".bee/mailbox/job-1/result-1.json");

        for (k, v) in keys.iter().zip(prior) {
            match v {
                Some(v) => unsafe { std::env::set_var(k, v) },
                None => unsafe { std::env::remove_var(k) },
            }
        }
        let ok = format!("{:?}", ExitCode::SUCCESS);
        assert_eq!(free, ok);
        assert_eq!(outside, format!("{:?}", ExitCode::from(2)));
        assert_eq!(inside, ok);
    }

    #[test]
    fn pane_only_marker_allows_git_push() {
        let _guard = crate::hooks::herding_env_lock();
        let prior_worker = std::env::var_os("BEE_HERDING_WORKER");
        let prior_paseo = std::env::var_os("PASEO_AGENT_ID");
        let prior_sup = std::env::var_os("BEE_SUPERVISOR_ALLOWED");

        unsafe {
            std::env::set_var("BEE_HERDING_WORKER", "1");
            std::env::remove_var("PASEO_AGENT_ID");
            std::env::remove_var("BEE_SUPERVISOR_ALLOWED");
        }

        let payload = serde_json::json!({
            "tool_name": "Bash",
            "tool_input": {
                "command": "git push"
            }
        });
        let outcome = run(&[], &payload.to_string());
        match outcome {
            Outcome::Done(code) => assert_eq!(format!("{code:?}"), format!("{:?}", ExitCode::SUCCESS)),
            Outcome::Delegate => panic!("expected ExitCode::SUCCESS"),
        }

        match prior_worker {
            Some(v) => unsafe { std::env::set_var("BEE_HERDING_WORKER", v) },
            None => unsafe { std::env::remove_var("BEE_HERDING_WORKER") },
        }
        match prior_paseo {
            Some(v) => unsafe { std::env::set_var("PASEO_AGENT_ID", v) },
            None => unsafe { std::env::remove_var("PASEO_AGENT_ID") },
        }
        match prior_sup {
            Some(v) => unsafe { std::env::set_var("BEE_SUPERVISOR_ALLOWED", v) },
            None => unsafe { std::env::remove_var("BEE_SUPERVISOR_ALLOWED") },
        }
    }

    #[test]
    fn errors_a_worker_guard_deny_writes_one_guard_deny_row_and_an_allow_writes_none() {
        let _guard = crate::hooks::herding_env_lock();
        let keys = ["BEE_HERDING_WORKER", "PASEO_AGENT_ID", "BEE_SUPERVISOR_ALLOWED", "BEE_HERDING_READ_ONLY", "BEE_HERDING_JOB_ID"];
        let prior: Vec<_> = keys.iter().map(|k| std::env::var_os(k)).collect();
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join(".bee")).unwrap();
        for k in keys {
            unsafe { std::env::remove_var(k) };
        }
        unsafe { std::env::set_var("BEE_HERDING_WORKER", "1") };
        unsafe { std::env::set_var("PASEO_AGENT_ID", "agent-1") };
        let fire = |command: &str| {
            let payload = serde_json::json!({
                "session_id": "s-9",
                "tool_name": "Bash",
                "cwd": tmp.path().display().to_string(),
                "tool_input": { "command": command }
            });
            match run(&[], &payload.to_string()) {
                Outcome::Done(code) => format!("{code:?}"),
                Outcome::Delegate => "delegate".to_string(),
            }
        };
        let allowed = fire("ls");
        let log = tmp.path().join(".bee").join("logs").join("errors.jsonl");
        let after_allow = log.exists();
        let denied = fire("git push origin main");
        for (k, v) in keys.iter().zip(prior) {
            match v {
                Some(v) => unsafe { std::env::set_var(k, v) },
                None => unsafe { std::env::remove_var(k) },
            }
        }
        let expected_two = format!("{:?}", std::process::ExitCode::from(2));
        assert_ne!(allowed, expected_two);
        assert!(!after_allow);
        assert_eq!(denied, expected_two);
        let raw = std::fs::read_to_string(&log).unwrap();
        let rows: Vec<Value> = raw.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
        assert_eq!(rows.len(), 1, "{raw}");
        assert_eq!(rows[0]["source"], "guard-deny");
        assert_eq!(rows[0]["surface"], "worker-guard");
        assert_eq!(rows[0]["session"], "s-9");
        assert_ne!(rows[0]["code"], crate::errors::UNCLASSIFIED);
    }

    #[test]
    fn mode_a_run_denies_git_push_for_paseo_worker() {
        let _guard = crate::hooks::herding_env_lock();
        let prior_worker = std::env::var_os("BEE_HERDING_WORKER");
        let prior_paseo = std::env::var_os("PASEO_AGENT_ID");
        let prior_sup = std::env::var_os("BEE_SUPERVISOR_ALLOWED");

        unsafe {
            std::env::set_var("BEE_HERDING_WORKER", "1");
            std::env::set_var("PASEO_AGENT_ID", "agent-1");
            std::env::remove_var("BEE_SUPERVISOR_ALLOWED");
        }

        let claude_payload = serde_json::json!({
            "session_id": "s-1",
            "hook_event_name": "PreToolUse",
            "cwd": "/tmp",
            "tool_name": "Bash",
            "tool_input": { "command": "git push origin main", "description": "push" }
        });
        let bare_payload = serde_json::json!({
            "tool_name": "Bash",
            "tool_input": {
                "command": "git push"
            }
        });
        for payload in [bare_payload, claude_payload] {
            match run(&[], &payload.to_string()) {
                Outcome::Done(code) => assert_eq!(format!("{code:?}"), format!("{:?}", ExitCode::from(2)), "{payload}"),
                Outcome::Delegate => panic!("expected ExitCode 2"),
            }
        }

        match prior_worker {
            Some(v) => unsafe { std::env::set_var("BEE_HERDING_WORKER", v) },
            None => unsafe { std::env::remove_var("BEE_HERDING_WORKER") },
        }
        match prior_paseo {
            Some(v) => unsafe { std::env::set_var("PASEO_AGENT_ID", v) },
            None => unsafe { std::env::remove_var("PASEO_AGENT_ID") },
        }
        match prior_sup {
            Some(v) => unsafe { std::env::set_var("BEE_SUPERVISOR_ALLOWED", v) },
            None => unsafe { std::env::remove_var("BEE_SUPERVISOR_ALLOWED") },
        }
    }
}
