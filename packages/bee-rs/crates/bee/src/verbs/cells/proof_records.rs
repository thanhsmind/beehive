use super::{live_proof_path, parse_tests_proof_for, LIVE_PROOF_FIX, RECORD_LIMIT};
use crate::verbs::verify::{conclusion_of, self_approved, SCHEMA};
use serde_json::Value;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

const PASSING: [&str; 2] = ["local_pass", "verified"];
const RECORD: &str = "record.json";
const RUN: &str = "run.json";
const HEAD: u64 = 64 * 1024;

pub(crate) enum Fault {
    Gone(&'static str),
    Broken(String),
    NotGreen { conclusion: String, claimed: bool },
}

pub(crate) struct NamedFault {
    pub(crate) path: String,
    pub(crate) fault: Fault,
}

impl NamedFault {
    pub(crate) fn gone(&self) -> bool {
        matches!(self.fault, Fault::Gone(_))
    }

    pub(crate) fn said(&self) -> String {
        let path = &self.path;
        match &self.fault {
            Fault::Gone(why) => format!("the green:live evidence \"{path}\" {why}"),
            Fault::Broken(why) => format!("the green:live evidence \"{path}\" {why}"),
            Fault::NotGreen { conclusion, .. } => format!("the green:live evidence \"{path}\" is a {SCHEMA} record with the conclusion {conclusion}, so it does not show green"),
        }
    }

    fn fix(&self) -> &'static str {
        match self.fault {
            Fault::Gone(_) | Fault::Broken(_) => LIVE_PROOF_FIX,
            Fault::NotGreen { claimed: true, .. } => "It rests on a self-given approval of a map change, and a name is a claim and no approval. FIX: run one new `bee verify affected --base <ref>` and name its record. When the map change is not in the base yet, a new run cannot help: state the proof result that the change really supports.",
            Fault::NotGreen { claimed: false, .. } => "FIX: make the run pass and name its record, or state the proof result it really supports.",
        }
    }

    pub(crate) fn redo(&self, id: &str) -> String {
        format!("{} Then: bee cells reopen --id {id} --reason <why>, prove it, and cap it again.", self.fix())
    }

    pub(crate) fn refusal(&self, id: &str) -> String {
        format!("capCell: cell \"{id}\" refused — {}. {}", self.said(), self.fix())
    }
}

fn run_depth(path: &Path) -> Option<usize> {
    let parts: Vec<Component> = path.components().filter(|c| !matches!(c, Component::CurDir)).collect();
    let at = parts.windows(2).position(|w| w[0].as_os_str() == ".bee" && w[1].as_os_str() == "verdict-runs")?;
    Some(parts.len() - at - 2).filter(|depth| *depth > 0)
}

fn depth_of(path: &Path) -> Option<usize> {
    let real = std::fs::canonicalize(path).or_else(|_| std::fs::read_link(path));
    real.ok().and_then(|real| run_depth(&real)).or_else(|| run_depth(path))
}

fn starts_as_record(path: &Path) -> bool {
    let mut head = Vec::new();
    let read = std::fs::File::open(path).and_then(|file| file.take(HEAD).read_to_end(&mut head));
    if read.is_err() || !head.trim_ascii_start().starts_with(b"{") {
        return false;
    }
    let text = String::from_utf8_lossy(&head);
    text.split("\"schema\"").skip(1).any(|after| {
        let value = after.trim_start().strip_prefix(':').map(str::trim_start);
        value.and_then(|v| v.strip_prefix('"')?.strip_prefix(SCHEMA)).is_some_and(|rest| rest.starts_with('"'))
    })
}

fn file_fault(path: &Path) -> Option<Fault> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() {
        return None;
    }
    let depth = depth_of(path);
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
    let own = depth == Some(2) && (name == RECORD || name == RUN);
    if meta.len() > RECORD_LIMIT {
        let looks = own || starts_as_record(path);
        return looks.then(|| Fault::Broken("is over the size limit of a record (8 MiB)".to_string()));
    }
    let Ok(bytes) = std::fs::read(path) else { return own.then(|| Fault::Broken("cannot be read".to_string())) };
    let Ok(value) = serde_json::from_slice::<Value>(&bytes) else {
        let looks = own || starts_as_record(path);
        return looks.then(|| Fault::Broken(format!("does not parse, so it is not a {SCHEMA} record that can be read")));
    };
    let schema = value.get("schema").and_then(Value::as_str);
    if schema != Some(SCHEMA) {
        let wrong = own && (name == RECORD || schema.is_none());
        return wrong.then(|| Fault::Broken(format!("is not a {SCHEMA} record")));
    }
    let conclusion = conclusion_of(&value).unwrap_or("none");
    let claimed = self_approved(&value) && value.get("conclusion").and_then(Value::as_str) != Some(conclusion);
    (!PASSING.contains(&conclusion)).then(|| Fault::NotGreen { conclusion: conclusion.to_string(), claimed })
}

fn path_fault(path: &Path) -> Option<Fault> {
    if !path.is_dir() {
        return file_fault(path);
    }
    let held: Vec<PathBuf> = [RECORD, RUN].iter().map(|name| path.join(name)).filter(|file| file.exists()).collect();
    if held.is_empty() {
        return (depth_of(path) == Some(1)).then_some(Fault::Gone("holds no record.json and no run.json"));
    }
    held.iter().find_map(|file| file_fault(file))
}

fn clean(piece: &str) -> &str {
    let path_start = |c: char| c.is_alphanumeric() || matches!(c, '/' | '.' | '_' | '~' | '-');
    let path_end = |c: char| c.is_alphanumeric() || matches!(c, '/' | '_');
    let mut out = piece.trim_start_matches(|c| !path_start(c)).trim_end_matches(|c| !path_end(c));
    while let Some((head, tail)) = out.rsplit_once(':') {
        if tail.is_empty() || !tail.bytes().all(|b| b.is_ascii_digit() || b == b'-') {
            break;
        }
        out = head.trim_end_matches(|c| !path_end(c));
    }
    out.strip_prefix("file://").unwrap_or(out)
}

fn pieces(token: &str) -> impl Iterator<Item = &str> {
    let signs = |c: char| "()[]<>{}\"'`,;|=#!?*—→".contains(c);
    token.split(signs).flat_map(|part| {
        let url = part.contains("http://") || part.contains("https://");
        let part = part.strip_prefix("file://").unwrap_or(part);
        part.split(':').filter(move |_| !url)
    })
}

fn found(bases: &[PathBuf; 2], name: &str) -> Option<PathBuf> {
    let home = name.strip_prefix("~/").and_then(|rest| Some(PathBuf::from(std::env::var_os("HOME")?).join(rest)));
    let asked = home.unwrap_or_else(|| PathBuf::from(name));
    bases.iter().map(|base| base.join(&asked)).find(|full| full.exists())
}

fn candidates<'a>(bases: &[PathBuf; 2], reason: &'a str) -> Vec<&'a str> {
    let labelled = live_proof_path(reason).map(clean).filter(|path| found(bases, path).is_some());
    let mut out: Vec<&str> = labelled.into_iter().collect();
    for token in reason.split_whitespace() {
        let whole = clean(token);
        if found(bases, whole).is_some() {
            out.push(whole);
        } else {
            out.extend(pieces(token).map(clean));
        }
    }
    out.retain(|path| !path.is_empty());
    out
}

pub(crate) fn record_faults(bases: &[PathBuf; 2], reason: &str) -> Vec<NamedFault> {
    let mut seen: Vec<&str> = Vec::new();
    let mut out = Vec::new();
    for name in candidates(bases, reason) {
        if seen.contains(&name) {
            continue;
        }
        seen.push(name);
        let fault = match found(bases, name) {
            Some(full) => path_fault(&full),
            None => depth_of(&bases[0].join(name)).map(|_| Fault::Gone("does not exist")),
        };
        out.extend(fault.map(|fault| NamedFault { path: name.to_string(), fault }));
    }
    out
}

pub(crate) fn named_faults(bases: &[PathBuf; 2], cell: &Value) -> Vec<NamedFault> {
    let proof = cell.get("trace").and_then(|t| t.get("report")).and_then(|r| r.get("tests")).and_then(Value::as_str);
    let verify = cell.get("verify").and_then(Value::as_str).unwrap_or_default();
    match proof.and_then(|proof| parse_tests_proof_for(proof, verify)) {
        Some((_, result, reason)) if result == "green:live" => record_faults(bases, &reason),
        _ => Vec::new(),
    }
}

pub(crate) fn false_record_refusal(root: &Path, id: &str, feature: Option<&str>, reason: &str) -> Option<String> {
    record_faults(&super::evidence_bases(root, feature), reason).first().map(|named| named.refusal(id))
}
