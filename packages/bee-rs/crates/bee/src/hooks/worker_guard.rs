use super::{deliver, Outcome, Reply};
use super::write_guard::{
    command_basename, outward_segment_head, codex_read_only_exec, gh_read_only_form,
    gh_sub_and_args, fence_heredocs, is_separator, tokenize, tokenize_deep, find_git_invocations,
    quote_end, quoted_text,
};
use serde_json::{Map, Value};
use std::path::{Component, Path, PathBuf};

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
    deliver(Ok(reply(stdin)))
}

pub(crate) fn reply(stdin: &str) -> Reply {
    let herding_worker = std::env::var("BEE_HERDING_WORKER").unwrap_or_default();
    let paseo_agent_id = std::env::var("PASEO_AGENT_ID").unwrap_or_default();
    let supervisor_allowed = std::env::var("BEE_SUPERVISOR_ALLOWED").unwrap_or_default();
    let read_only_job = read_only_job();
    let herded_job = herded_job(&herding_worker);

    let mode_a = !herding_worker.is_empty() && !paseo_agent_id.is_empty();
    let mode_b = !supervisor_allowed.is_empty();

    if !mode_a && !mode_b && read_only_job.is_none() && herded_job.is_none() {
        return Reply::default();
    }

    let Ok(Value::Object(payload)) = serde_json::from_str::<Value>(stdin) else {
        return Reply::default();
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
        return Reply::default();
    }

    let command = payload
        .get("tool_input")
        .and_then(Value::as_object)
        .and_then(|m| m.get("command").or_else(|| m.get("cmd")))
        .and_then(Value::as_str)
        .unwrap_or("");

    if command.is_empty() {
        return Reply::default();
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

    Reply::default()
}

fn deny(payload: &Map<String, Value>, reason: &str) -> Reply {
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
    Reply { stdout: String::new(), stderr: format!("{reason}\n"), code: 2 }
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

pub(crate) fn read_only_job() -> Option<String> {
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
    let cell_runs = bee_test_cell_ids(command);
    if let Some(other) = cell_runs.iter().find(|id| id.as_str() != cell_id) {
        return Some(format!(
            "bee worker-guard denied this shell command: `bee test --cell {other}` runs the verify of another cell, and this job works cell {cell_id}. FIX: bee test --cell {cell_id}"
        ));
    }
    let own_verify = cell.get("verify").and_then(Value::as_str).filter(|_| !cell_runs.is_empty());
    let suite = [Some(command), own_verify]
        .into_iter()
        .flatten()
        .find_map(|run| crate::verbs::cells::full_suite_hit(root, &cell, run).ok().flatten())?;
    let verify = cell.get("verify").and_then(Value::as_str).unwrap_or("the cell verify");
    Some(format!(
        "bee worker-guard denied this shell command: it starts the full suite (`{suite}`). The affected tests run once per feature, before the merge, as `bee test --affected --base <ref>`, not inside a cell. FIX: run the cell verify instead: {verify}"
    ))
}

fn bee_test_cell_ids(command: &str) -> Vec<String> {
    let fenced = fence_heredocs(command);
    tokenize_deep(&fenced)
        .tokens
        .split(|t| is_separator(t))
        .filter_map(|segment| {
            let at = segment.windows(2).position(|pair| command_basename(&pair[0]) == "bee" && pair[1] == "test")?;
            let mut flags = segment[at + 2..].iter();
            flags.find(|flag| *flag == "--cell")?;
            flags.next().cloned()
        })
        .collect()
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
    let entered = entered_folder(command, cwd);
    let cwd = entered.as_deref().or((!moves_cwd).then_some(cwd));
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
    if unquoted(&stripped).map_or(stripped.contains('>'), |bare| bare.contains('>')) {
        return Some(format!("`{stripped}`"));
    }
    prefix_blocked(&tokens, &allowed_prefixes(READ_ONLY_ALLOWED)).map(|blocked| format!("`{blocked}`"))
}

fn unquoted(command: &str) -> Option<String> {
    if command.contains("$'") || command.contains("${") {
        return None;
    }
    let chars: Vec<char> = command.chars().collect();
    let mut bare = String::new();
    let mut i = 0usize;
    while i < chars.len() {
        match chars[i] {
            '"' | '\'' => {
                i = quote_end(&chars, i)? + 1;
                bare.push('q');
                continue;
            }
            '\\' => {
                bare.extend(chars.iter().skip(i).take(2));
                i += 2;
                continue;
            }
            '#' if bare.chars().last().is_none_or(|p| p.is_whitespace() || ";&|()<>".contains(p)) => return None,
            c => bare.push(c),
        }
        i += 1;
    }
    Some(bare)
}

fn entered_folder(command: &str, cwd: &Path) -> Option<PathBuf> {
    let blank = [' ', '\t'];
    let after_cd = command.trim_start().strip_prefix("cd")?;
    let argument: Vec<char> = after_cd.strip_prefix(blank)?.trim_start_matches(blank).chars().collect();
    let (folder, next) = if matches!(argument.first(), Some('"' | '\'')) {
        quoted_text(&argument, 0)
    } else {
        let end = argument.iter().position(|&c| " \t\n\r;&|".contains(c)).unwrap_or(argument.len());
        (argument[..end].iter().collect(), end)
    };
    let rest: String = argument[next..].iter().collect();
    let literal = !folder.is_empty() && !folder.starts_with('-') && !folder.contains([
        '$', '`', '*', '?', '[', '{', '~', '\\', '(', ')', '<', '>', '"', '\'',
    ]);
    if !literal || !rest.trim_start_matches(blank).starts_with("&&") {
        return None;
    }
    let cds = tokenize(command).iter().filter(|t| command_basename(t) == "cd").count();
    let bare = unquoted(&fence_heredocs(command))?.replace("&&", " ").replace(">&", ">");
    if cds != 1 || bare.contains(['&', '\\']) {
        return None;
    }
    let named = cwd.join(folder);
    let settled = settle(&named);
    (named.is_dir() && settled.is_dir()).then_some(settled)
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
            let end = quote_end(&chars, i).map_or(n, |e| e + 1);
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
                let (text, next) = quoted_text(&chars, i);
                target.push_str(&text);
                i = next;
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
        "bee worker-guard denied this call: {blocked} is not allowed — this herded run is read-only. A simpler form of a permitted command is fine. You may still write your ack, report and result files in your job mailbox{zone}. FIX: put a blocker in your result file, or send it with `bee herding notify`."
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
    use crate::verbs::test_inputs::tests::{repo, write};

    #[test]
    fn mode_a_refuses_outward_commands_and_passes_local_ones() {
        for denied in ["git push", "gh pr create", "claude", "bee dispatch prepare", "cargo test && git push"] {
            assert!(super::evaluate_mode_a(denied).is_some(), "expected deny: {denied}");
        }
        for allowed in ["gh pr view", "git commit", "cargo test"] {
            assert_eq!(super::evaluate_mode_a(allowed), None, "{allowed}");
        }
        assert!(super::evaluate_mode_a_tool(true, "mcp__paseo__create_agent").is_some());
        assert_eq!(super::evaluate_mode_a_tool(true, "Read"), None);
    }

    #[test]
    fn mode_b_passes_only_a_plain_command_on_the_allowlist() {
        let allowed = "Bash(.bee/bin/bee status:*)";
        assert_eq!(super::evaluate_mode_b(".bee/bin/bee status --json", allowed), None);
        for denied in ["rm -rf x", ".bee/bin/bee status; rm x", ".bee/bin/bee status > f"] {
            assert!(super::evaluate_mode_b(denied, allowed).is_some(), "expected deny: {denied}");
        }
    }

    #[test]
    fn read_only_job_reads_and_writes_only_its_own_mailbox() {
        let tmp = tempfile::tempdir().unwrap();
        let cwd = tmp.path();
        let mailbox = cwd.join(".bee").join("mailbox").join("job-1");
        let mb = mailbox.display().to_string();
        let judge = |tool: &str, key: &str, value: &str| {
            let input = serde_json::json!({ key: value });
            super::evaluate_read_only(tool, input.as_object(), cwd, Some(&mailbox))
        };
        for allowed in ["rg -n foo src", "git status"] {
            assert_eq!(judge("Bash", "command", allowed), None, "{allowed}");
        }
        assert_eq!(judge("Write", "file_path", &format!("{mb}/result-1.json")), None);
        for denied in ["rm a.rs", "sed -i s/a/b/ src/a.rs", "echo x > src/a.rs", "find . -delete", "git log --output=x"] {
            assert!(judge("Bash", "command", denied).is_some(), "expected deny: {denied}");
        }
        assert!(judge("Edit", "file_path", "src/a.rs").is_some());
        assert!(judge("Write", "file_path", &format!("{mb}/../job-2/result-1.json")).is_some());
    }

    #[test]
    fn cell_run_guard_permits_the_job_cell_and_refuses_the_full_suite() {
        let dir = repo(&[("a.rs", "one")]);
        let root = dir.path();
        write(root, ".bee/config.json", r#"{"commands":{"test":"cargo test"}}"#);
        write(root, ".bee/mailbox/j1/job.json", r#"{"cell_id":"c-1"}"#);
        let guard = |verify: &str, command: &str| {
            let cell = serde_json::json!({"id": "c-1", "verify": verify});
            write(root, ".bee/cells/c-1.json", &cell.to_string());
            super::evaluate_full_suite(command, root, "j1")
        };
        assert_eq!(guard("cargo test one", ".bee/bin/bee test --cell c-1"), None);
        assert!(guard("cargo test one", "bee test --cell c-2").is_some());
        assert!(guard("cargo test one", "bee test").is_some());
        assert!(guard("cargo test", "cd x && /r/.bee/bin/bee test --cell c-1").is_some());
    }
}
