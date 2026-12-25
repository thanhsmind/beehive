use crate::principles::{principle_ids, principle_text, PrincipleText};
use crate::verbs::knowledge::{control_root_of, g_prelude, pre_json_scan, GPre};
use serde_json::json;
use std::ffi::OsString;
use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

const PREFIX: &str = "bee-principle-";
const NO_ID: &str = "no principle id. Give one form: `bee principle show <id>` or `bee principle show --id <id>`.";

struct Show<'a> {
    id: &'a str,
    cell: Option<&'a str>,
    json: bool,
}

fn parse<'a>(toks: &[&'a str]) -> Option<Show<'a>> {
    let (mut id, mut cell, mut json) = (None, None, false);
    let mut rest = toks.iter().copied();
    while let Some(tok) = rest.next() {
        match tok {
            "--json" => json = true,
            "--cell" => cell = Some(rest.next().filter(|v| !v.starts_with("--"))?),
            "--id" if id.is_none() => id = Some(rest.next().filter(|v| !v.starts_with("--"))?),
            _ if tok.starts_with("--id=") && id.is_none() => id = tok.strip_prefix("--id="),
            _ if tok.starts_with("--cell=") => cell = tok.strip_prefix("--cell="),
            _ if !tok.starts_with('-') && id.is_none() => id = Some(tok),
            _ => return None,
        }
    }
    Some(Show { id: id?, cell, json })
}

fn lacks_only_the_id(toks: &[&str]) -> bool {
    parse(toks).is_none() && parse(&[toks, &["any-id"]].concat()).is_some()
}

pub(crate) fn closest(id: &str) -> Vec<&'static str> {
    let typed = id.strip_prefix(PREFIX).unwrap_or(id);
    let mut ranked: Vec<_> = principle_ids()
        .map(|known| (crate::catalog::distance(typed, known.strip_prefix(PREFIX).unwrap_or(known)), known))
        .collect();
    ranked.sort();
    ranked.into_iter().take(3).map(|(_, known)| known).collect()
}

fn load(root: &Path, id: &str, cell: Option<&str>) -> Result<PrincipleText, String> {
    let text = principle_text(id)
        .ok_or_else(|| format!("unknown principle id {id}. Closest ids: {}.", closest(id).join(", ")))?;
    let row = json!({
        "ts": chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string(),
        "source": "load",
        "kind": "principle",
        "skill": id,
        "cell": cell,
    });
    let log = control_root_of(root).join(".bee").join("logs").join("dispatch.jsonl");
    let _ = crate::fsutil::append_jsonl(&log, &row);
    Ok(text)
}

pub fn try_native(args: &[OsString], t0: Instant) -> Option<ExitCode> {
    if args.first()?.to_str()? != "principle" || args.get(1)?.to_str()? != "show" {
        return None;
    }
    let toks: Vec<&str> = args[2..].iter().map(|a| a.to_str()).collect::<Option<Vec<_>>>()?;
    let show = parse(&toks);
    if show.is_none() && !lacks_only_the_id(&toks) {
        return None;
    }
    let json = pre_json_scan(&toks);
    let ctx = match g_prelude("principle show", show.as_ref().map_or(json, |s| s.json), json, t0)? {
        GPre::Go(c) => c,
        GPre::Emitted(code) => return Some(code),
    };
    let Some(show) = show else {
        return Some(ctx.fail(NO_ID));
    };
    Some(match load(&ctx.root, show.id, show.cell) {
        Ok(text) => {
            let result = json!({ "id": show.id, "apply_when": text.apply_when, "text": text.body });
            ctx.emit(&result, &text.body, 0)
        }
        Err(why) => ctx.fail(&why),
    })
}
