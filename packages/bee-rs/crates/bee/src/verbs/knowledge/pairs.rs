use super::*;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const NAME_MIN: usize = 5;

pub(crate) struct Changed {
    pub(crate) anchor: String,
    pub(crate) names: Vec<String>,
}

pub(crate) type Words = BTreeMap<String, BTreeSet<String>>;

fn identifiers(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '-'))
        .map(|t| t.trim_matches('-'))
        .filter(|t| !t.is_empty())
}

fn is_name(token: &str) -> bool {
    token.chars().count() >= NAME_MIN
        && (token.contains(['_', '-'])
            || (token.chars().any(char::is_lowercase) && token.chars().skip(1).any(char::is_uppercase)))
}

pub(crate) fn page_names(body: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut fenced = false;
    for line in body.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        let mut parts = line.split('`');
        parts.next();
        while let Some(span) = parts.next() {
            if parts.next().is_none() {
                break;
            }
            if !span.contains('/') {
                out.extend(identifiers(span).filter(|t| is_name(t)).map(str::to_string));
            }
        }
    }
    out
}

fn parse_diff(stdout: &str) -> Words {
    let mut out = Words::new();
    let mut file: Option<String> = None;
    let mut in_hunk = false;
    for line in stdout.lines() {
        if let Some(rest) = line.strip_prefix("diff --git ") {
            in_hunk = false;
            let len = rest.len().saturating_sub(5) / 2;
            file = rest.get(2..2 + len).map(str::to_string);
            if let Some(file) = &file {
                out.entry(file.clone()).or_default();
            }
        } else if line.starts_with("@@") {
            in_hunk = true;
        } else if in_hunk
            && let Some(changed) = line.strip_prefix('+').or_else(|| line.strip_prefix('-'))
            && let Some(words) = file.as_ref().and_then(|f| out.get_mut(f))
        {
            words.extend(identifiers(changed).filter(|t| is_name(t)).map(str::to_string));
        }
    }
    out
}

pub(crate) fn diff_words(checkout: &Path, run: GitRunner, revs: &[&str], paths: &BTreeSet<String>) -> Option<Words> {
    if paths.is_empty() {
        return Some(Words::new());
    }
    let mut args = vec![
        "-c", "core.quotepath=false", "diff", "-U0", "--no-color", "--no-ext-diff", "--no-textconv",
        "--no-renames", "--src-prefix=a/", "--dst-prefix=b/",
    ];
    args.extend_from_slice(revs);
    args.push("--");
    args.extend(paths.iter().map(String::as_str));
    let result = run(checkout, &args);
    (result.status == Some(0)).then(|| parse_diff(result.stdout.as_deref().unwrap_or("")))
}

pub(crate) fn in_parallel<T: Sync, K: Send + Ord, V: Send>(
    jobs: &[T],
    work: impl Fn(&[T]) -> Vec<(K, V)> + Sync,
) -> BTreeMap<K, V> {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let size = jobs.len().div_ceil(threads).max(1);
    let work = &work;
    std::thread::scope(|scope| {
        let handles: Vec<_> = jobs.chunks(size).map(|chunk| scope.spawn(move || work(chunk))).collect();
        handles.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
    })
}

pub(crate) fn diff_words_each(
    checkout: &Path,
    run: GitRunner,
    jobs: &[(String, BTreeSet<String>)],
) -> BTreeMap<String, Option<Words>> {
    in_parallel(jobs, |chunk| {
        chunk.iter().map(|(rev, paths)| (rev.clone(), diff_words(checkout, run, &[rev], paths))).collect()
    })
}

pub(crate) fn commit_words(
    checkout: &Path,
    run: GitRunner,
    commits: &BTreeSet<String>,
    paths: &BTreeSet<String>,
) -> BTreeMap<String, Words> {
    let commits: Vec<&str> = commits.iter().map(String::as_str).collect();
    in_parallel(&commits, |chunk| {
        let mut args = vec![
            "-c", "core.quotepath=false", "log", "--no-walk", "--diff-merges=first-parent", "-p", "-U0", "--no-color",
            "--no-ext-diff", "--no-textconv", "--no-renames", "--src-prefix=a/", "--dst-prefix=b/", "--format=%x01%H",
        ];
        args.extend_from_slice(chunk);
        args.push("--");
        args.extend(paths.iter().map(String::as_str));
        let result = run(checkout, &args);
        if result.status != Some(0) {
            return Vec::new();
        }
        result
            .stdout
            .as_deref()
            .unwrap_or("")
            .split('\u{1}')
            .filter_map(|block| block.split_once('\n'))
            .map(|(hash, patch)| (hash.trim().to_string(), parse_diff(patch)))
            .collect()
    })
}

pub(crate) fn words_under<'a>(words: &'a Words, anchor: &str) -> Option<BTreeSet<&'a str>> {
    let mut found = false;
    let mut out = BTreeSet::new();
    for (file, set) in words {
        if anchor_covers(anchor, file) {
            found = true;
            out.extend(set.iter().map(String::as_str));
        }
    }
    found.then_some(out)
}
