use crate::fsutil::{read_json, ReadJson};
use crate::hooks::write_guard::{glob_match, glob_tokens};
use crate::jsjson;
use crate::roots::{resolve_store_root_worktree, RootsWt};
use crate::verbs::{emit_no_root_error, emit_unsupported_root, record_timing};
use serde_json::{json, Map, Value};
use std::ffi::{OsStr, OsString};
use std::path::Path;
use std::process::{Command, ExitCode, Stdio};
use std::time::Instant;

const CMD: &str = "design gate";
const PIN: &str = "ease-design@0.6.2";
const OLD_FAMILIES: [&str; 6] = ["a11y", "autofix", "content", "layout", "taste", "tell"];
const NOT_RUN: &str = "design gate: not run — Node 20 or newer is missing";
const BASELINE: &str = ".bee/design/gate-baseline.json";
const SKIP_DIRS: [&str; 3] = ["node_modules", "target", "dist"];

struct Tools {
    node: OsString,
    cli: Option<OsString>,
}

struct Run {
    code: u8,
    status: &'static str,
    lines: Vec<String>,
    pages: Map<String, Value>,
    artifacts: Option<Map<String, Value>>,
}

impl Run {
    fn stop(code: u8, status: &'static str, line: String) -> Run {
        Run { code, status, lines: vec![line], pages: Map::new(), artifacts: None }
    }
}

fn output(run: &Run) -> Value {
    let mut out = json!({"status": run.status, "pages": run.pages, "lines": run.lines});
    if let Some(artifacts) = &run.artifacts {
        out["artifacts"] = Value::Object(artifacts.clone());
    }
    out
}

pub fn try_native(args: &[OsString], t0: Instant) -> Option<ExitCode> {
    if args.first()?.to_str()? != "design" || args.get(1)?.to_str()? != "gate" {
        return None;
    }
    let (mut write, mut use_json) = (false, false);
    for arg in &args[2..] {
        match arg.to_str()? {
            "--write" => write = true,
            "--json" => use_json = true,
            _ => return None,
        }
    }
    let cwd = std::env::current_dir().ok()?;
    let roots = match resolve_store_root_worktree(&cwd) {
        RootsWt::Go(roots) => roots,
        RootsWt::Unsupported(why) => return Some(emit_unsupported_root(&cwd, CMD, use_json, t0, &why)),
        RootsWt::None => return Some(emit_no_root_error(&cwd, CMD, use_json, t0)),
    };
    let tools = Tools {
        node: std::env::var_os("BEE_DESIGN_NODE_BIN").unwrap_or_else(|| OsString::from("node")),
        cli: std::env::var_os("BEE_DESIGN_OS_CLI"),
    };
    let run = gate(&roots.work_root, &roots.root, &roots.main_root(), write, &tools);
    if use_json {
        println!("{}", jsjson::stringify_pretty(&output(&run)));
    } else if run.code == 0 {
        println!("{}", run.lines.join("\n"));
    } else {
        eprintln!("{}", run.lines.join("\n"));
    }
    record_timing(&roots.root, CMD, t0, run.code == 0);
    Some(ExitCode::from(run.code))
}

fn node_ok(node: &OsStr) -> bool {
    let Ok(out) = Command::new(node).arg("--version").stdin(Stdio::null()).stderr(Stdio::null()).output() else {
        return false;
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let major = text.trim().trim_start_matches('v').split('.').next().and_then(|m| m.parse::<u32>().ok());
    out.status.success() && major.is_some_and(|m| m >= 20)
}

fn files(work: &Path) -> Vec<String> {
    let mut found = Vec::new();
    walk(work, "", &mut found);
    found.sort();
    found
}

fn pages(files: &[String], config_root: &Path) -> Vec<String> {
    let config = crate::state::read_config_raw(config_root);
    let globs: Vec<_> = match config.get("design").and_then(|d| d.get("pages")).and_then(Value::as_array) {
        Some(list) => list.iter().filter_map(Value::as_str).map(glob_tokens).collect(),
        None => vec![glob_tokens("**/*.html")],
    };
    files
        .iter()
        .filter(|page| {
            let chars: Vec<char> = page.chars().collect();
            globs.iter().any(|g| glob_match(g, &chars))
        })
        .cloned()
        .collect()
}

fn walk(dir: &Path, prefix: &str, out: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let (Ok(kind), Some(name)) = (entry.file_type(), entry.file_name().to_str().map(str::to_string)) else {
            continue;
        };
        let rel = if prefix.is_empty() { name.clone() } else { format!("{prefix}/{name}") };
        if kind.is_dir() && !name.starts_with('.') && !SKIP_DIRS.contains(&name.as_str()) {
            walk(&entry.path(), &rel, out);
        } else if kind.is_file() {
            out.push(rel);
        }
    }
}

fn ui<T>(work: &Path, tools: &Tools, verb: &str, args: &[&str], subject: &str, read: impl FnOnce(&Value) -> Option<T>) -> Result<T, String> {
    let mut cmd = match &tools.cli {
        Some(cli) => {
            let mut c = Command::new(&tools.node);
            c.arg(cli);
            c
        }
        None => {
            let mut c = Command::new("npx");
            c.args(["--yes", PIN]);
            c
        }
    };
    let out = cmd
        .args(verb.split(' '))
        .args(args)
        .current_dir(work)
        .stdin(Stdio::null())
        .stderr(Stdio::inherit())
        .output()
        .map_err(|e| format!("design gate: {subject} — ui {verb} did not start: {e}"))?;
    serde_json::from_slice::<Value>(&out.stdout)
        .ok()
        .as_ref()
        .and_then(|parsed| parsed.get("data"))
        .and_then(read)
        .ok_or_else(|| format!("design gate: {subject} — ui {verb} output was not the expected JSON"))
}

fn score(work: &Path, tools: &Tools, page: &str, counted: Option<&[String]>) -> Result<(Value, Vec<String>), String> {
    ui(work, tools, "gate", &[page, "--dir", ".", "--json"], page, |data| {
        let total = data.get("errorCount")?.as_u64()?;
        let warnings = data.get("warningCount")?.as_u64()?;
        let coverage = data.pointer("/tokenCoverage/overall/coverage").and_then(Value::as_f64).unwrap_or(0.0);
        let families = data.get("families").and_then(Value::as_object);
        let errors = match families {
            Some(families) => families
                .iter()
                .filter(|(name, _)| counted.is_none_or(|c| c.contains(name)))
                .map(|(_, family)| family.get("errorCount")?.as_u64())
                .sum::<Option<u64>>()?,
            None => total,
        };
        let names = families.map(|f| f.keys().cloned().collect()).unwrap_or_default();
        Some((json!({"errors": errors, "warnings": warnings, "coverage": (coverage * 10000.0).round() / 10000.0}), names))
    })
}

fn markers(work: &Path, page: &str) -> Vec<(&'static str, &'static str)> {
    let text = String::from_utf8_lossy(&std::fs::read(work.join(page)).unwrap_or_default()).into_owned();
    let scrub = text.match_indices("class=").any(|(at, m)| {
        let rest = &text[at + m.len()..];
        let Some(quote) = rest.chars().next().filter(|q| *q == '"' || *q == '\'') else { return false };
        text[..at].ends_with(char::is_whitespace) && rest[1..].split(quote).next().is_some_and(|v| v.split_whitespace().any(|t| t == "scrub"))
    });
    [
        (text.contains(r#"data-chart-owned="true""#), ("chart", "chart lint")),
        (text.contains(r#"data-diagram-owned="true""#), ("diagram", "diagram lint")),
        (scrub, ("motion", "tenant-lint")),
    ]
    .into_iter()
    .filter_map(|(hit, kind)| hit.then_some(kind))
    .collect()
}

fn lint(work: &Path, tools: &Tools, kind: &str, verb: &str, path: &str) -> Result<Value, String> {
    ui(work, tools, verb, &[path, "--json"], &format!("{kind} {path}"), |data| {
        let errors = data.get("errorCount")?.as_u64()?;
        let warnings = data.get("warningCount").map_or(Some(0), Value::as_u64)?;
        Some(json!({"errors": errors, "warnings": warnings}))
    })
}

fn regression(page: &str, now: &Value, base: Option<&Value>) -> Option<String> {
    let errors = now["errors"].as_u64().unwrap_or(0);
    let Some((was, base)) = base.and_then(|b| Some((b["errors"].as_u64()?, b))) else {
        return (errors > 0).then(|| format!("design gate: {page} — new page has {errors} errors, must have 0"));
    };
    let coverage = now["coverage"].as_f64().unwrap_or(0.0);
    let was_coverage = base["coverage"].as_f64().unwrap_or(0.0);
    let mut found = Vec::new();
    if errors > was {
        found.push(format!("errors rose {was} -> {errors}"));
    }
    if coverage < was_coverage {
        found.push(format!("token coverage fell {was_coverage} -> {coverage}"));
    }
    (!found.is_empty()).then(|| format!("design gate: {page} — {}", found.join("; ")))
}

fn claimed(cells_root: &Path) -> Result<Vec<String>, String> {
    let cells = crate::verbs::cells::list_cells(cells_root, None, Some("claimed"))
        .map_err(|_| "design gate: --write refused, nothing written — the cell store could not be read".to_string())?;
    Ok(cells.iter().map(|c| jsjson::js_to_string(&c["id"])).collect())
}

fn record(path: &Path, value: &Value) -> Result<(), String> {
    let text = format!("{}\n", jsjson::stringify_pretty(value));
    std::fs::create_dir_all(path.parent().unwrap_or(path))
        .and_then(|_| std::fs::write(path, text))
        .map_err(|e| format!("design gate: could not write {}: {e}", path.display()))
}

fn gate(work: &Path, config_root: &Path, cells_root: &Path, write: bool, tools: &Tools) -> Run {
    if write {
        match claimed(cells_root) {
            Err(line) => return Run::stop(1, "refused", line),
            Ok(ids) if !ids.is_empty() => {
                let line = format!(
                    "design gate: --write refused, nothing written — claimed cells: {}. FIX: the baseline is a person's act; record it when no cell is claimed.",
                    ids.join(", ")
                );
                return Run::stop(1, "refused", line);
            }
            Ok(_) => {}
        }
    }
    let last_run = work.join(".bee/design/last-run.json");
    if !node_ok(&tools.node) {
        return match record(&last_run, &json!({"status": "not-run", "reason": "node-missing"})) {
            Ok(()) => Run::stop(0, "not-run", NOT_RUN.to_string()),
            Err(line) => Run::stop(1, "not-run", line),
        };
    }
    let base = match read_json(&work.join(BASELINE)) {
        ReadJson::Missing => Value::Null,
        ReadJson::Parsed(v) => v,
        ReadJson::Corrupt => return Run::stop(1, "ran", format!("design gate: {BASELINE} is not valid JSON")),
    };
    let known: Option<Vec<String>> = (!base.is_null()).then(|| match base["families"].as_array() {
        Some(list) => list.iter().filter_map(Value::as_str).map(str::to_string).collect(),
        None => OLD_FAMILIES.map(str::to_string).to_vec(),
    });
    let lenient = !base.is_null() && base.get("artifacts").is_none();
    let all = files(work);
    let found = pages(&all, config_root);
    let mut run = Run { code: 0, status: "ran", lines: Vec::new(), pages: Map::new(), artifacts: None };
    let mut families = std::collections::BTreeSet::new();
    for page in &found {
        match score(work, tools, page, known.as_deref().filter(|_| !write)) {
            Err(line) => run.lines.push(line),
            Ok((now, names)) => {
                families.extend(names);
                if !write {
                    run.lines.extend(regression(page, &now, base["pages"].get(page.as_str())));
                }
                run.pages.insert(page.clone(), now);
            }
        }
    }
    let flows = all.iter().filter(|f| f.rsplit('/').next().is_some_and(|n| n == "flow.json" || n.ends_with(".flow.json")));
    let targets: Vec<(&str, &str, &str)> = found
        .iter()
        .flat_map(|page| markers(work, page).into_iter().map(move |(kind, verb)| (kind, verb, page.as_str())))
        .chain(flows.map(|f| ("flow", "flow lint", f.as_str())))
        .collect();
    let (mut artifacts, mut uncounted) = (Map::new(), Vec::new());
    for &(kind, verb, path) in &targets {
        match lint(work, tools, kind, verb, path) {
            Err(line) => run.lines.push(line),
            Ok(now) => {
                let errors = now["errors"].as_u64().unwrap_or(0);
                if lenient && errors > 0 {
                    uncounted.push(format!("{kind} {path}"));
                } else if !lenient && !write {
                    run.lines.extend(match base["artifacts"][kind][path]["errors"].as_u64() {
                        Some(was) => (errors > was).then(|| format!("design gate: {kind} {path} — errors rose {was} -> {errors}")),
                        None => (errors > 0).then(|| format!("design gate: {kind} {path} — new {kind} has {errors} errors, must have 0")),
                    });
                }
                if let Value::Object(by_path) = artifacts.entry(kind).or_insert_with(|| json!({})) {
                    by_path.insert(path.to_string(), now);
                }
            }
        }
    }
    let new_families: Vec<&String> = families.iter().filter(|f| known.as_ref().is_some_and(|k| !k.contains(f))).collect();
    let advisory: Vec<String> = [
        (!new_families.is_empty()).then(|| format!("new families {}", new_families.iter().map(|f| f.as_str()).collect::<Vec<_>>().join(", "))),
        (!uncounted.is_empty()).then(|| format!("artifacts with errors {}", uncounted.join(", "))),
    ]
    .into_iter()
    .flatten()
    .collect();
    let (failed, total, linted) = (run.lines.len(), found.len(), targets.len());
    let written = if write && failed == 0 {
        record(&work.join(BASELINE), &json!({"version": PIN, "families": families, "pages": run.pages, "artifacts": artifacts}))
    } else {
        Ok(())
    };
    if linted > 0 {
        run.artifacts = Some(artifacts);
    }
    let tracked = record(&last_run, &json!({"status": "ran", "pages": total, "regressions": failed}));
    let s = |n: usize| if n == 1 { "" } else { "s" };
    let (scope, unit) = match linted {
        0 => (format!("{total} page{}", s(total)), "page"),
        _ => (format!("{total} page{} and {linted} artifact{}", s(total), s(linted)), "check"),
    };
    let summary = match (write, failed) {
        (true, 0) => written.is_ok().then(|| format!("design gate: baseline written for {scope} to {BASELINE}")),
        (true, _) => Some(format!("design gate: baseline not written — {failed} {unit}{} failed", s(failed))),
        (false, 0) => Some(format!("design gate: no regressions on {scope}")),
        (false, _) => None,
    };
    let broken: Vec<String> = [written.err(), tracked.err()].into_iter().flatten().collect();
    run.code = u8::from(failed > 0 || !broken.is_empty());
    if !advisory.is_empty() {
        run.lines.push(format!("design gate: {} — not counted until a person re-records with bee design gate --write", advisory.join("; ")));
    }
    run.lines.extend(summary);
    run.lines.extend(broken);
    run
}
