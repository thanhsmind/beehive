use std::collections::BTreeSet;
use std::path::Path;

use serde_json::Value;

const FEATURES_DIR: &str = ".bee/verify/verify-app/features";
const ENTRY_HEADING: &str = "## How to get to it";

struct Page {
    file: String,
    text: String,
}

fn listed_files(readme: &str) -> Vec<String> {
    readme
        .lines()
        .filter_map(|line| line.strip_prefix("- [")?.split_once("](./")?.1.split_once(')'))
        .map(|(file, _)| file.to_string())
        .filter(|file| file.ends_with(".md") && !file.contains('/'))
        .collect()
}

fn command_word(word: &str) -> bool {
    word.starts_with(|c: char| c.is_ascii_lowercase())
        && word.chars().all(|c| c.is_ascii_lowercase() || c == '-')
}

fn page_commands(page: &str) -> BTreeSet<String> {
    page.lines()
        .skip_while(|line| !line.starts_with(ENTRY_HEADING))
        .skip(1)
        .take_while(|line| !line.starts_with("## "))
        .flat_map(|line| line.split("`bee ").skip(1))
        .filter_map(|rest| {
            let mut words = rest.split('`').next()?.split_whitespace();
            let (first, second) = (words.next()?, words.next()?);
            (command_word(first) && command_word(second)).then(|| format!("{first} {second}"))
        })
        .collect()
}

fn names_command(text: &str, command: &str) -> bool {
    let needle = format!("bee {command}");
    let joins = |c: char| c.is_ascii_alphanumeric() || c == '-';
    text.match_indices(&needle).any(|(at, _)| {
        !text[..at].chars().next_back().is_some_and(joins)
            && !text[at + needle.len()..].chars().next().is_some_and(joins)
    })
}

fn page_paths(page: &str) -> BTreeSet<&str> {
    page.split(|c: char| !(c.is_ascii_alphanumeric() || "._-/".contains(c)))
        .map(|token| token.trim_start_matches("./").trim_end_matches('.'))
        .filter(|token| {
            token.rsplit_once('/').is_some_and(|(_, name)| name.contains('.'))
        })
        .collect()
}

fn score(page: &str, cell_text: &str, cell_files: &[&str]) -> usize {
    let commands = page_commands(page)
        .iter()
        .filter(|command| names_command(cell_text, command))
        .count();
    let paths = page_paths(page);
    let files = cell_files
        .iter()
        .filter(|file| {
            paths.iter().any(|path| {
                file.strip_suffix(path).is_some_and(|head| head.is_empty() || head.ends_with('/'))
            })
        })
        .count();
    commands + files
}

fn pick<'a>(pages: &'a [Page], cell_text: &str, cell_files: &[&str]) -> Option<&'a str> {
    let mut best: Option<(usize, &str)> = None;
    let mut tied = false;
    for page in pages {
        let found = score(&page.text, cell_text, cell_files);
        match best {
            Some((top, _)) if found < top => {}
            Some((top, _)) if found == top => tied = true,
            _ if found > 0 => {
                best = Some((found, &page.file));
                tied = false;
            }
            _ => {}
        }
    }
    best.filter(|_| !tied).map(|(_, file)| file)
}

pub(super) fn page_for(root: &Path, cell: &Value) -> Option<String> {
    let dir = root.join(FEATURES_DIR);
    let readme = std::fs::read_to_string(dir.join("README.md")).ok()?;
    let pages: Vec<Page> = listed_files(&readme)
        .into_iter()
        .filter_map(|file| {
            let text = std::fs::read_to_string(dir.join(&file)).ok()?;
            Some(Page { file, text })
        })
        .collect();
    let files: Vec<&str> = cell
        .get("files")
        .and_then(Value::as_array)
        .map(|items| items.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let text = ["title", "action", "verify"]
        .iter()
        .filter_map(|key| cell.get(*key).and_then(Value::as_str))
        .chain(files.iter().copied())
        .collect::<Vec<_>>()
        .join("\n");
    pick(&pages, &text, &files).map(|file| format!("{FEATURES_DIR}/{file}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pages() -> Vec<Page> {
        let page = |file: &str, body: &str| Page { file: file.to_string(), text: body.to_string() };
        vec![
            page(
                "worktree.md",
                "## How to get to it (user POV)\n\n- Run `bee worktree merge --id <id>`.\n\n## Driving\n\n`bee cells cap`, `verbs/worktree/prune.rs`\n",
            ),
            page(
                "guard.md",
                "## How to get to it (user POV)\n\n- Run `bee worktree merge` or `bee config set`.\n",
            ),
        ]
    }

    #[test]
    fn feature_page_of_a_worktree_cell_is_the_worktree_page() {
        let files = ["crate/src/verbs/worktree/prune.rs"];
        assert_eq!(pick(&pages(), "`bee worktree merge`", &files), Some("worktree.md"));
    }

    #[test]
    fn feature_page_is_absent_on_a_tie_or_without_a_match() {
        assert_eq!(pick(&pages(), "run bee worktree merge", &[]), None);
        assert_eq!(pick(&pages(), "bee cells cap", &["src/old_verbs/worktree/prune.rs.bak"]), None);
    }

    #[test]
    fn feature_page_index_lists_only_its_own_pages() {
        let readme = "- [Worktree and close](./worktree.md) covers it.\n- [Out](./../x.md)\n- plain\n";
        assert_eq!(listed_files(readme), ["worktree.md"]);
    }
}
