use crate::jsjson;
use crate::situations::class_situations;
use crate::verbs::knowledge::{g_prelude_at, pre_json_scan, GPre};
use crate::verbs::reservations::{keys_known, parse_flags, Err2, FlagV};
use crate::verbs::state_group::{
    advisor_plan_path, anchor_target, claims_rows, heading_title, resolve_mutation_target, split_row, AnchorTarget,
    ROUTE_CLASS_VALUES,
};
use crate::verbs::workflow_store::{find_live_workflow, list_workflows, read_lane_display};
use serde_json::{json, Map, Value};
use std::ffi::OsString;
use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

const SCHEMA: &str = "bee-plan-check/v1";
const EXIT_FINDINGS: u8 = 10;
const FULL_SECTIONS: [&str; 7] =
    ["Summary", "Requirements", "Load-bearing claims", "Approach", "Role assignments", "Risk map", "Cells"];
const SHORT_SECTIONS: [&str; 3] = ["Summary", "Load-bearing claims", "Cells"];
const PLAYBOOKS: &str = "skills/bee-planning/playbooks/";

pub(crate) struct Finding {
    pub(crate) check: &'static str,
    pub(crate) detail: String,
}

impl Finding {
    fn json(&self) -> Value {
        json!({"check": self.check, "detail": self.detail})
    }
}

pub(crate) struct PlanReport {
    pub(crate) mode: Option<String>,
    pub(crate) findings: Vec<Finding>,
}

fn frontmatter_mode(text: &str) -> Option<String> {
    let mut lines = text.lines();
    if lines.next()?.trim() != "---" {
        return None;
    }
    for line in lines {
        if line.trim() == "---" {
            return None;
        }
        if let Some(value) = line.strip_prefix("mode:") {
            let value = value.trim().trim_matches(|c| c == '"' || c == '\'');
            return (!value.is_empty()).then(|| value.to_string());
        }
    }
    None
}

fn section_findings(text: &str, mode: Option<&str>, out: &mut Vec<Finding>) {
    let required: &[&str] = match mode {
        Some("standard") | Some("high-risk") => &FULL_SECTIONS,
        _ => &SHORT_SECTIONS,
    };
    let headings: Vec<&str> = text.lines().filter(|l| l.starts_with("## ")).collect();
    let mut last: Option<(usize, &str)> = None;
    for name in required {
        let wanted = format!("## {name}");
        let Some(at) = headings.iter().position(|h| h.starts_with(&wanted)) else {
            out.push(Finding { check: "sections", detail: format!("missing section \"{wanted}\"") });
            continue;
        };
        if let Some((prev_at, prev)) = last
            && at < prev_at {
                out.push(Finding {
                    check: "sections",
                    detail: format!("\"{wanted}\" comes before \"## {prev}\" but must come after it"),
                });
                continue;
            }
        last = Some((at, name));
    }
}

fn playbook_findings(text: &str, class: Option<&str>, repo: &Path, out: &mut Vec<Finding>) {
    let cited = |name: &str| text.contains(&format!("{PLAYBOOKS}{name}.md"));
    match class.filter(|c| ROUTE_CLASS_VALUES.contains(c)) {
        Some(class) => {
            let paths: Vec<String> = class_situations(repo, class)
                .iter()
                .map(|s| format!("{PLAYBOOKS}{class}/{}.md", s.name))
                .collect();
            if paths.is_empty() {
                if !cited(class) {
                    out.push(Finding {
                        check: "playbook",
                        detail: format!("plan.md does not cite {PLAYBOOKS}{class}.md"),
                    });
                }
            } else if !paths.iter().any(|p| text.contains(p.as_str())) {
                out.push(Finding {
                    check: "playbook",
                    detail: format!("plan.md cites no situation of {class}; cite one of: {}", paths.join(", ")),
                });
            }
        }
        None => {
            let name_len = |s: &str| s.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').count();
            let any = text.match_indices(PLAYBOOKS).any(|(at, _)| {
                let rest = &text[at + PLAYBOOKS.len()..];
                let mut len = name_len(rest);
                if len > 0 && rest[len..].starts_with('/') {
                    let tail = name_len(&rest[len + 1..]);
                    if tail > 0 {
                        len += 1 + tail;
                    }
                }
                len > 0 && rest[len..].starts_with(".md")
            });
            if !any {
                out.push(Finding { check: "playbook", detail: format!("plan.md cites no {PLAYBOOKS}<class>.md") });
            }
        }
    }
}

fn locked_decision_ids(context: &str) -> Vec<String> {
    let mut in_section = false;
    let mut ids = Vec::new();
    for line in context.lines() {
        if heading_title(line).is_some() {
            in_section = heading_title(line).is_some_and(|t| t.eq_ignore_ascii_case("locked decisions"));
            continue;
        }
        if !in_section || !line.trim().starts_with('|') {
            continue;
        }
        let first = split_row(line).into_iter().next().unwrap_or_default();
        let digits = first.strip_prefix('D').unwrap_or("");
        if !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()) {
            ids.push(first);
        }
    }
    ids
}

fn has_word(text: &str, word: &str) -> bool {
    text.match_indices(word).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + word.len()..].chars().next();
        !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
    })
}

fn decision_findings(plan: &str, context: Option<&str>, out: &mut Vec<Finding>) {
    let Some(context) = context else {
        out.push(Finding { check: "decisions", detail: "CONTEXT.md is missing next to plan.md".to_string() });
        return;
    };
    for id in locked_decision_ids(context) {
        if !has_word(plan, &id) {
            out.push(Finding { check: "decisions", detail: format!("{id} of CONTEXT.md is absent from plan.md") });
        }
    }
}

fn strip_backticks(cell: &str) -> &str {
    let cell = cell.trim();
    if cell.len() >= 2 && cell.starts_with('`') && cell.ends_with('`') {
        &cell[1..cell.len() - 1]
    } else {
        cell
    }
}

fn evidence_findings(plan: &str, repo: &Path, out: &mut Vec<Finding>) {
    for row in claims_rows(plan) {
        if row.label != "read" {
            continue;
        }
        let Some(target) = anchor_target(&row.anchor) else { continue };
        let (path, span) = match target {
            AnchorTarget::Whole(p) => (p, None),
            AnchorTarget::Lines(p, a, b) => (p, Some((a, b))),
        };
        let bad = |why: String| Finding { check: "evidence", detail: format!("claims row {}: {why}", row.n) };
        let Ok(bytes) = std::fs::read(repo.join(path)) else {
            out.push(bad(format!("anchor path \"{path}\" cannot be read")));
            continue;
        };
        let file = String::from_utf8_lossy(&bytes);
        let haystack = match span {
            None => file.to_string(),
            Some((a, b)) => {
                let lines: Vec<&str> = file.lines().collect();
                if a == 0 || b < a || b > lines.len() {
                    out.push(bad(format!("anchor \"{}\" is outside {path}, which has {} lines", row.anchor, lines.len())));
                    continue;
                }
                lines[a - 1..b].join("\n")
            }
        };
        let evidence = strip_backticks(&row.evidence).replace("\\|", "|");
        if !haystack.contains(&evidence) {
            out.push(bad(format!("evidence is not a substring of the anchored bytes at {}", row.anchor)));
        }
    }
}

fn cells_findings(plan: &str, out: &mut Vec<Finding>) {
    if let Err(err) = crate::verbs::state_group::parse_plan_packets_problems(plan) {
        let items = match err {
            crate::verbs::state_group::PlanPacketError::Single(s) => vec![s],
            crate::verbs::state_group::PlanPacketError::Problems(ps) => ps,
        };
        for detail in items {
            out.push(Finding { check: "cells", detail });
        }
    }
}

pub(crate) fn plan_report(plan_path: &Path, plan: &str, class: Option<&str>) -> PlanReport {
    let mode = frontmatter_mode(plan);
    let feature_dir = plan_path.parent();
    let context = feature_dir.and_then(|d| std::fs::read_to_string(d.join("CONTEXT.md")).ok());
    let repo = plan_path.ancestors().nth(4);
    let mut findings = Vec::new();
    section_findings(plan, mode.as_deref(), &mut findings);
    playbook_findings(plan, class, repo.unwrap_or(Path::new(".")), &mut findings);
    decision_findings(plan, context.as_deref(), &mut findings);
    if let Some(repo) = repo {
        evidence_findings(plan, repo, &mut findings);
    }
    cells_findings(plan, &mut findings);
    PlanReport { mode, findings }
}

pub(crate) fn route_of(root: &Path, feature: &str) -> Option<Value> {
    let route_of = |v: &Map<String, Value>| v.get("route").filter(|r| r.is_object()).cloned();
    let workflows = list_workflows(root).unwrap_or_default();
    find_live_workflow(&workflows, feature)
        .and_then(route_of)
        .or_else(|| read_lane_display(root, feature).ok().flatten().as_ref().and_then(route_of))
}

pub(crate) fn route_class(root: &Path, feature: &str) -> Option<String> {
    route_of(root, feature)?.get("class").and_then(Value::as_str).map(str::to_string)
}

pub(crate) fn warning_lines(report: &PlanReport) -> String {
    report
        .findings
        .iter()
        .map(|f| format!("warning: plan check: {}: {}\n", f.check, f.detail))
        .collect()
}

fn refuse(json: bool, message: &str) -> ExitCode {
    if json {
        println!("{}", jsjson::stringify(&json!({ "error": message })));
    } else {
        eprintln!("{message}");
    }
    ExitCode::FAILURE
}

pub fn try_native(args: &[OsString], t0: Instant) -> Option<ExitCode> {
    if args.first()?.to_str()? != "plan" {
        return None;
    }
    if args.get(1)?.to_str()? != "check" {
        return None;
    }
    let toks: Vec<&str> = args[2..].iter().map(|a| a.to_str()).collect::<Option<Vec<_>>>()?;
    if toks.contains(&"--help") {
        return None;
    }
    let pre_json = pre_json_scan(&toks);
    let (flags, json) = parse_flags(&toks)?;
    if !keys_known(&flags, &["feature"]) {
        return None;
    }
    let feature_flag = match flags.get("feature") {
        None => None,
        Some(FlagV::S(s)) if !s.is_empty() => Some(s.clone()),
        Some(_) => return None,
    };
    let ctx = match g_prelude_at("plan check", json, pre_json, t0, Some(Path::new(".")))? {
        GPre::Go(c) => c,
        GPre::Emitted(code) => return Some(code),
    };
    let feature = match feature_flag {
        Some(f) => f,
        None => {
            let resolved = match resolve_mutation_target(&ctx.root, None, "plan check", false) {
                Ok(target) => target.record().get("feature").and_then(Value::as_str).map(str::to_string),
                Err(Err2::Msg(m)) => return Some(refuse(json, &m)),
                Err(Err2::Ex) => None,
            };
            match resolved {
                Some(f) if !f.is_empty() => f,
                _ => return Some(refuse(json, "plan check: no feature resolves for this session. FIX: pass --feature <slug>.")),
            }
        }
    };
    let plan_path = advisor_plan_path(&ctx.root, &feature);
    let plan = match std::fs::read(&plan_path) {
        Ok(b) => String::from_utf8_lossy(&b).into_owned(),
        Err(e) => {
            return Some(refuse(json, &format!("plan check: cannot read {} ({e}).", plan_path.display())));
        }
    };
    let class = route_class(&ctx.root, &feature);
    let report = plan_report(&plan_path, &plan, class.as_deref());
    let ok = report.findings.is_empty();
    if json {
        let result = json!({
            "schema": SCHEMA,
            "ok": ok,
            "feature": feature,
            "mode": report.mode,
            "findings": report.findings.iter().map(Finding::json).collect::<Vec<_>>(),
        });
        println!("{}", jsjson::stringify_pretty(&result));
    } else {
        let mut lines: Vec<String> = report.findings.iter().map(|f| format!("{}: {}", f.check, f.detail)).collect();
        lines.push(if ok {
            format!("plan check: {feature}: ok")
        } else {
            format!("plan check: {feature}: {} finding(s)", report.findings.len())
        });
        println!("{}", lines.join("\n"));
    }
    Some(ExitCode::from(if ok { 0 } else { EXIT_FINDINGS }))
}
