use super::{fence_heredocs, is_separator, match_redirect, tokenize, WRAPPER_MAX_DEPTH};
use crate::storage::growth::{self, Growth};
use crate::storage::Store;
use std::path::Path;

const SHELLS: [&str; 5] = ["sh", "bash", "dash", "zsh", "ksh"];
const PREFIXES: [&str; 6] = ["env", "sudo", "nice", "time", "command", "nohup"];
const READS: [&str; 33] = [
    "[", "awk", "basename", "cat", "cmp", "column", "cut", "df", "diff", "dirname", "du", "echo", "egrep", "fgrep", "file", "grep",
    "head", "jq", "less", "ls", "md5sum", "more", "nl", "od", "printf", "readlink", "realpath", "rg", "sha256sum", "stat", "tail",
    "test", "wc",
];
const REMOVALS: [&str; 3] = ["rm", "rmdir", "unlink"];

fn base(token: &str) -> &str {
    token.rsplit(['/', '\\']).next().unwrap_or("")
}

fn names_scratch(token: &str) -> bool {
    let text = token.trim_end_matches(')').replace('\\', "/");
    if text.contains('\n') || (text.contains(' ') && !text.starts_with(['.', '/', '~', '$'])) {
        return false;
    }
    let parts: Vec<&str> = text.split(['/', '=', ':']).filter(|part| !part.is_empty() && *part != ".").collect();
    parts.windows(2).any(|pair| pair[0] == ".bee" && growth::SCRATCH.contains(&pair[1]))
}

fn lines_as_segments(command: &str) -> String {
    let mut out = String::with_capacity(command.len());
    let (mut quote, mut escaped) = (None, false);
    for c in command.chars() {
        if escaped {
            escaped = false;
            if c == '\n' {
                out.pop();
                continue;
            }
        } else if c == '\\' && quote != Some('\'') {
            escaped = true;
        } else if quote == Some(c) {
            quote = None;
        } else if quote.is_none() && (c == '"' || c == '\'') {
            quote = Some(c);
        } else if quote.is_none() && c == '\n' {
            out.push_str(" ; ");
            continue;
        }
        out.push(c);
    }
    out
}

fn assignment(token: &str) -> bool {
    token.split_once('=').is_some_and(|(name, _)| !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
}

fn head_at(segment: &[String]) -> Option<usize> {
    let mut wrapped = false;
    let mut duration = false;
    for (at, token) in segment.iter().enumerate() {
        let name = base(token.trim_start_matches(['(', '{']));
        if name.is_empty() || assignment(token) || (wrapped && token.starts_with('-')) {
            continue;
        }
        if duration {
            duration = false;
        } else if name == "timeout" {
            (wrapped, duration) = (true, true);
        } else if PREFIXES.contains(&name) {
            wrapped = true;
        } else {
            return Some(at);
        }
    }
    None
}

fn only_reads(name: &str, args: &[String]) -> bool {
    let has = |wanted: &[&str]| args.iter().any(|a| wanted.iter().any(|w| a.starts_with(w)));
    match name {
        "find" => !has(&["-delete", "-exec", "-ok", "-fprint", "-fls"]),
        "sed" => !has(&["-i", "--in-place"]),
        "sort" => !has(&["-o", "--output"]),
        "tree" => !has(&["-o"]),
        _ => READS.contains(&name),
    }
}

fn writes(command: &str, depth: usize, inside: &mut bool) -> bool {
    let tokens = tokenize(&lines_as_segments(&fence_heredocs(command)));
    for segment in tokens.split(|token| is_separator(token)) {
        let head = head_at(segment);
        let name = head.map_or("", |at| base(segment[at].trim_start_matches(['(', '{'])));
        let args = head.map_or(&segment[..0], |at| &segment[at + 1..]);
        if name == "bee" && args.first().is_some_and(|a| a == "storage") {
            continue;
        }
        if SHELLS.contains(&name) && depth < WRAPPER_MAX_DEPTH {
            let flag = args.iter().position(|a| a.starts_with('-') && !a.starts_with("--") && a.ends_with('c'));
            if let Some(payload) = flag.and_then(|at| args.get(at + 1)) {
                if writes(payload, depth + 1, inside) {
                    return true;
                }
                continue;
            }
        }
        if name == "eval" && depth < WRAPPER_MAX_DEPTH {
            if writes(&args.join(" "), depth + 1, inside) {
                return true;
            }
            continue;
        }
        let redirected = segment.iter().enumerate().any(|(at, token)| {
            let Some(inline) = match_redirect(token) else { return false };
            let target = if inline.is_empty() { segment.get(at + 1).map_or("", String::as_str) } else { inline.as_str() };
            names_scratch(target) || (*inside && !target.is_empty() && !target.starts_with(['/', '&']))
        });
        if redirected {
            return true;
        }
        let named = segment.iter().any(|token| names_scratch(token));
        if name == "cd" || name == "pushd" {
            *inside = named;
            continue;
        }
        if (named || (*inside && head.is_some())) && !REMOVALS.contains(&name) && !only_reads(name, args) {
            return true;
        }
    }
    false
}

pub(crate) enum ScratchGrowth {
    Pass,
    Note(String),
    Refuse(String),
}

pub(crate) fn scratch_growth(checkout: &Path, command: &str) -> ScratchGrowth {
    if !writes(command, 0, &mut false) {
        return ScratchGrowth::Pass;
    }
    match growth::check(&Store::of(checkout)) {
        Growth::Within { stored_secs_ago: None } => ScratchGrowth::Pass,
        Growth::Within { stored_secs_ago: Some(secs) } => ScratchGrowth::Note(format!(
            "bee storage guard: the measurement of .bee/tmp and .bee/spikes passed its time limit. The stored measurement of {secs} seconds ago is under the limit, and this command is allowed. `bee storage status` measures again."
        )),
        Growth::Unmeasured => ScratchGrowth::Note(
            "bee storage guard: the growth of .bee/tmp and .bee/spikes is unmeasured, because the measurement passed its time limit and no measurement is stored. This command is allowed. `bee storage status` stores one.".to_string(),
        ),
        Growth::BaselineLost(file) => ScratchGrowth::Note(format!(
            "bee storage guard: baseline_lost: {} is missing or unreadable, and bee does not set a new baseline by itself. The growth of .bee/tmp and .bee/spikes is not checked. A person can set a new one: `bee storage clean --new-baseline --apply`.",
            file.display()
        )),
        Growth::Over { grown, limit, incomplete, stored_secs_ago } => ScratchGrowth::Refuse(format!(
            "bee storage guard: storage_limit: .bee/tmp and .bee/spikes grew by {grown} bytes since the baseline{}{}, and the limit is {limit} bytes. \
This command names a path there. FIX: run `bee storage status` to see the data that bee holds, and run a test that makes data as `bee storage run --feature <feature> -- <command>`. \
A plain read, `rm` and each `bee storage` command still pass. bee removes none of this data by itself.",
            if incomplete { " (incomplete: bee cannot read each entry)" } else { "" },
            stored_secs_ago.map_or_else(String::new, |secs| format!(" (stored measurement of {secs} seconds ago, because a new one passed its time limit)")),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::writes;

    #[test]
    fn a_read_a_removal_and_bee_storage_pass_and_a_write_does_not() {
        for passes in [
            "ls -la .bee/tmp",
            "cat .bee/tmp/a/log | grep -c error",
            "rg -n x .bee/spikes > out.txt",
            "rm -rf .bee/tmp/a",
            "cd .bee/tmp && ls && rm a",
            "bee storage run --feature f -- sh -c 'echo x > .bee/tmp/x'",
            ".bee/bin/bee storage status && ls .bee/tmp",
            "git commit -m 'why .bee/tmp grows'",
            "cargo test",
            "sh -c 'wc -l .bee/tmp/x'",
        ] {
            assert!(!writes(passes, 0, &mut false), "{passes}");
        }
        for refused in [
            "mkdir -p .bee/tmp/a",
            "echo x > .bee/tmp/x",
            "ls\ncp -r src .bee/spikes/copy",
            "TMPDIR=$PWD/.bee/tmp/t cargo test",
            "cargo build --target-dir=.bee/tmp/target",
            "cd .bee/tmp && git init repo",
            "cd .bee/tmp; echo x > file",
            "timeout 60 env A=1 python3 make.py ./.bee/tmp/out",
            "bash -lc 'touch .bee/tmp/x'",
            "ls x && tee .bee/tmp/x",
            "find .bee/tmp -exec cp {} {}.bak ;",
        ] {
            assert!(writes(refused, 0, &mut false), "{refused}");
        }
    }
}
