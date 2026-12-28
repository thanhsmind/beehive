use super::{check_read, is_secret_path, resolve_max_read_lines, ReadVerdict};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

const DEFAULT_LIMIT: u64 = 400;
const MAX_BYTES: u64 = 25 * 1024 * 1024;
const OUTLINE_MAX: usize = 25;
const ENTRY_CHARS: usize = 80;
const DISPATCH_OVER_LINES: usize = 2000;

pub(crate) fn resolve_leader_read_max_lines(config: &Map<String, Value>) -> u64 {
    match config.get("leader_read_max_lines") {
        Some(Value::Number(n)) => n.as_u64().unwrap_or(DEFAULT_LIMIT),
        _ => DEFAULT_LIMIT,
    }
}

pub(crate) fn is_worker_session() -> bool {
    crate::hooks::herding_worker_marker_set()
        || std::env::var("PASEO_AGENT_ID").is_ok_and(|v| !v.is_empty())
}

fn unquote(token: &str) -> Option<&str> {
    let bytes = token.as_bytes();
    let inner = match (bytes.first(), bytes.last()) {
        (Some(b'"'), Some(b'"')) | (Some(b'\''), Some(b'\'')) if bytes.len() >= 2 => {
            &token[1..token.len() - 1]
        }
        _ => token,
    };
    if inner.is_empty() || inner.contains(['"', '\'', '\\']) {
        return None;
    }
    Some(inner)
}

fn plain_command(text: &str) -> bool {
    !text.contains(['|', ';', '&', '<', '>', '$', '`', '(', ')', '\n', '*', '?', '[', '{', '~'])
}

fn cat_operands(command: &str) -> Option<(Option<String>, Vec<String>)> {
    let command = command.trim();
    let (cd_dir, rest) = match command.strip_prefix("cd ") {
        Some(after) => {
            let (dir, rest) = after.split_once("&&")?;
            if !plain_command(dir) {
                return None;
            }
            let dir = unquote(dir.trim())?;
            (Some(dir.to_string()), rest.trim())
        }
        None => (None, command),
    };
    if !plain_command(rest) {
        return None;
    }
    let mut parts = rest.split_whitespace();
    if parts.next()? != "cat" {
        return None;
    }
    let files = parts
        .map(|file| {
            if file.starts_with('-') {
                return None;
            }
            Some(unquote(file)?.to_string())
        })
        .collect::<Option<Vec<_>>>()?;
    if files.is_empty() {
        return None;
    }
    Some((cd_dir, files))
}

pub(crate) fn unranged_target(
    tool_name: &str,
    tool_input: &Map<String, Value>,
    cwd: &Path,
) -> Option<Vec<PathBuf>> {
    match tool_name {
        "Read" => {
            if tool_input.contains_key("offset") || tool_input.contains_key("limit") {
                return None;
            }
            let raw = ["file_path", "path"]
                .iter()
                .filter_map(|k| tool_input.get(*k).and_then(Value::as_str))
                .find(|s| !s.is_empty())?;
            Some(vec![cwd.join(raw)])
        }
        "Bash" | "exec" => {
            let command = ["command", "cmd"]
                .iter()
                .filter_map(|k| tool_input.get(*k).and_then(Value::as_str))
                .find(|s| !s.is_empty())?;
            let (dir, files) = cat_operands(command)?;
            let base = match dir {
                Some(d) => cwd.join(d),
                None => cwd.to_path_buf(),
            };
            Some(files.iter().map(|file| base.join(file)).collect())
        }
        _ => None,
    }
}

fn read_text(path: &Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_BYTES {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    if bytes.iter().take(8000).any(|&b| b == 0) {
        return None;
    }
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

struct ReadLimit {
    first_refused: f64,
    name: String,
}

fn read_limit(
    worker: bool,
    config: &Map<String, Value>,
    general_reaches: bool,
    lines: usize,
) -> Option<ReadLimit> {
    let general = resolve_max_read_lines(config);
    let leader = resolve_leader_read_max_lines(config);
    let by_leader = (!worker && leader != 0).then(|| ReadLimit {
        first_refused: leader as f64 + 1.0,
        name: format!("leader_read_max_lines: {leader}"),
    });
    let by_general = general_reaches.then(|| ReadLimit {
        first_refused: general,
        name: format!("guards.max_read_lines: {general}"),
    });
    by_leader
        .into_iter()
        .chain(by_general)
        .filter(|limit| lines as f64 >= limit.first_refused)
        .min_by(|a, b| a.first_refused.total_cmp(&b.first_refused))
}

fn opens_item(line: &str) -> bool {
    const ITEMS: [&str; 10] =
        ["fn", "func", "struct", "enum", "impl", "trait", "class", "def", "function", "interface"];
    const MODIFIERS: [&str; 9] =
        ["pub", "default", "async", "unsafe", "abstract", "declare", "public", "static", "final"];
    if line.starts_with(char::is_whitespace) {
        return false;
    }
    if line.starts_with("export ") {
        return true;
    }
    let mut words = line
        .split(|c: char| c.is_whitespace() || c == '<')
        .skip_while(|word| MODIFIERS.contains(word) || word.starts_with("pub("));
    match words.next() {
        Some("const") => line.trim_end().ends_with(['{', '[', '(']) || words.next() == Some("fn"),
        Some("type") => true,
        Some(word) => ITEMS.contains(&word),
        None => false,
    }
}

fn outline(path: &Path, text: &str) -> Vec<(usize, String)> {
    let name = path.to_string_lossy();
    let markdown = [".md", ".mdx", ".markdown"].iter().any(|ext| name.ends_with(ext));
    let code = crate::comments::guard_lang(&name, text.lines().next().unwrap_or("")).is_some();
    let mut fenced = false;
    text.lines()
        .enumerate()
        .filter(|(_, line)| {
            if markdown {
                if line.starts_with("```") || line.starts_with("~~~") {
                    fenced = !fenced;
                }
                return !fenced
                    && line.starts_with('#')
                    && line.trim_start_matches('#').starts_with(' ');
            }
            code && opens_item(line)
        })
        .map(|(index, line)| (index + 1, line.trim_end().chars().take(ENTRY_CHARS).collect()))
        .collect()
}

fn sections(entries: Vec<(usize, String)>, lines: usize) -> Vec<(usize, usize, String)> {
    let starts: Vec<usize> = entries.iter().map(|(start, _)| *start).collect();
    entries
        .into_iter()
        .enumerate()
        .map(|(index, (start, text))| {
            let end = starts.get(index + 1).copied().unwrap_or(lines + 1);
            (start, end - start, text)
        })
        .collect()
}

fn largest_spread(all: &[(usize, usize, String)]) -> Vec<&(usize, usize, String)> {
    let slots = all.len().min(OUTLINE_MAX);
    (0..slots)
        .filter_map(|slot| {
            all[slot * all.len() / slots..(slot + 1) * all.len() / slots]
                .iter()
                .max_by_key(|section| section.1)
        })
        .collect()
}

fn secret_refusal(targets: &[PathBuf]) -> Option<String> {
    targets.iter().find_map(|target| {
        let real = std::fs::canonicalize(target).unwrap_or_else(|_| target.clone());
        let secret = [target, &real]
            .into_iter()
            .map(|path| path.to_string_lossy().into_owned())
            .find(|path| is_secret_path(path))?;
        match check_read(&secret) {
            ReadVerdict::Deny { reason, marker } => {
                Some(std::iter::once(reason).chain(marker).collect::<Vec<_>>().join("\n"))
            }
            ReadVerdict::Allow => None,
        }
    })
}

pub(crate) fn read_refusal(
    tool_name: &str,
    tool_input: &Map<String, Value>,
    cwd: &Path,
    root: &Path,
    worker: bool,
    config: &Map<String, Value>,
) -> Option<String> {
    let targets = unranged_target(tool_name, tool_input, cwd)?;
    let texts = targets.iter().map(|t| read_text(t)).collect::<Option<Vec<_>>>()?;
    let counts: Vec<usize> = texts.iter().map(|text| text.lines().count()).collect();
    let lines: usize = counts.iter().sum();
    let real = |path: &Path| std::fs::canonicalize(path).ok();
    let inside = || real(root).is_some_and(|root| targets.iter().all(|t| real(t).is_some_and(|t| t.starts_with(&root))));
    let limit = read_limit(worker, config, tool_name == "Read" && inside(), lines)?;
    if let Some(refusal) = secret_refusal(&targets) {
        return Some(refusal);
    }

    let longest = (limit.first_refused.ceil() as usize).saturating_sub(1).max(1);
    let shown_path = targets.first()?.display();
    let mut out = Vec::new();
    let mut example = (1, lines.min(longest));
    if let [one] = targets.as_slice() {
        out.push(format!(
            "bee read guard: \"{}\" is {lines} lines ({}) and this read has no range.",
            one.display(),
            limit.name
        ));
        let all = sections(outline(one, &texts[0]), lines);
        let shown = largest_spread(&all);
        if let Some(largest) = shown.iter().max_by_key(|section| section.1) {
            example = (largest.0, largest.1.min(longest));
        }
        out.extend(shown.iter().map(|(start, _, text)| format!("{start} {text}")));
        if all.len() > shown.len() {
            out.push(format!("({} more entries left out)", all.len() - shown.len()));
        }
    } else {
        out.push(format!(
            "bee read guard: these files are {lines} lines together ({}) and this read has no range.",
            limit.name
        ));
        out.extend(
            targets.iter().zip(&counts).map(|(t, n)| format!("\"{}\": {n} lines", t.display())),
        );
        example = (1, counts[0].min(longest));
    }
    let dispatch = if !worker && counts.iter().any(|&n| n > DISPATCH_OVER_LINES) {
        "; or dispatch a read gather: .bee/bin/bee dispatch prepare --runtime claude --kind gather --role read --json"
    } else {
        ""
    };
    out.push(format!(
        "FIX: Read with offset and limit, for example Read \"{shown_path}\" offset={} limit={}{dispatch}",
        example.0, example.1
    ));
    Some(out.join("\n"))
}
