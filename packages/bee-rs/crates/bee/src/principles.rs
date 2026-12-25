// Routed craft principles — the ONE reader of the `## Principle homes` index.
//
// expertise-principles D2: `bee orient` selects the principles from the task's
// route class, and the index is never always-loaded. Two surfaces show the
// selection — the session preamble beside its `Route:` line, and `bee orient`'s
// text block — so the class filter is written HERE, once, and both callers push
// the lines this module returns. A filter written twice is the
// rule-living-in-N-places trap the parity fence exists to catch.
//
// The repo's own concept file wins when it exists; otherwise the copy compiled
// from that same file at build time answers, so no row is ever hand-written
// here.
//
// Silence beats an empty header. No recorded route, a class matching zero rows,
// and an absent section all return an EMPTY vector — the
// callers push nothing at all, so a session that triggers no principle pays no
// bytes.

use std::path::Path;

/// The single home of the principle index — the same file `rule_index_parity.rs`
/// pins the AGENTS.md rule rows in, one section further down.
pub(crate) const PRINCIPLE_INDEX: &str =
    "docs/knowledge/areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md";

const BUILT_IN_INDEX: &str = include_str!(
    "../../../../../docs/knowledge/areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md"
);

/// The exact heading the section is found by. Bounded at the next `\n## `, the
/// same way `parse_agents_rule_homes` bounds its own section.
const HEADING: &str = "## Principle homes";

/// One row of the index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Principle {
    /// The skill slug, e.g. `bee-principle-red-before-green`.
    pub(crate) slug: String,
    /// The line a reader can say out loud to redirect the work.
    pub(crate) spoken: String,
    /// Route classes this principle fires for.
    pub(crate) classes: Vec<String>,
    pub(crate) signals: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Hints {
    pub(crate) lane: Option<String>,
    pub(crate) flags: Vec<String>,
    pub(crate) files: Vec<String>,
    pub(crate) role: Option<String>,
}

const ROLE_SIGNAL: &str = "role:";

impl Hints {
    pub(crate) fn from_route(route: &serde_json::Value) -> Self {
        let lane = route.get("lane").and_then(serde_json::Value::as_str).map(str::to_string);
        let flags = match route.get("flags") {
            Some(serde_json::Value::Array(items)) => {
                items.iter().filter_map(|f| f.as_str().map(str::to_string)).collect()
            }
            _ => Vec::new(),
        };
        Hints { lane, flags, files: Vec::new(), role: None }
    }

    fn matches(&self, token: &str) -> bool {
        let token = token.trim();
        if token.is_empty() {
            return false;
        }
        if let Some(role) = token.strip_prefix(ROLE_SIGNAL) {
            return self.role.as_deref().is_some_and(|r| r.eq_ignore_ascii_case(role));
        }
        self.lane.as_deref().is_some_and(|l| l.eq_ignore_ascii_case(token))
            || self.flags.iter().any(|f| f.eq_ignore_ascii_case(token))
            || self.files.iter().any(|f| path_glob(token, f))
    }
}

fn path_glob(pattern: &str, path: &str) -> bool {
    fn go(p: &[u8], s: &[u8]) -> bool {
        match p.first() {
            None => s.is_empty(),
            Some(b'*') if p.get(1) == Some(&b'*') => {
                let rest = p[2..].strip_prefix(b"/").unwrap_or(&p[2..]);
                (0..=s.len()).any(|i| go(rest, &s[i..]))
            }
            Some(b'*') => {
                let mut i = 0;
                loop {
                    if go(&p[1..], &s[i..]) {
                        return true;
                    }
                    if i == s.len() || s[i] == b'/' {
                        return false;
                    }
                    i += 1;
                }
            }
            Some(c) => s.first() == Some(c) && go(&p[1..], &s[1..]),
        }
    }
    let path = path.trim_start_matches("./");
    if pattern.contains('/') {
        go(pattern.as_bytes(), path.as_bytes())
    } else {
        go(pattern.as_bytes(), path.rsplit('/').next().unwrap_or(path).as_bytes())
    }
}

pub(crate) const PRINCIPLES_CAP_DEFAULT: usize = 7;

pub(crate) fn principles_cap(root: &Path) -> usize {
    match crate::state::read_config_raw(root).get("principles_cap") {
        Some(serde_json::Value::Number(n)) => n
            .as_u64()
            .filter(|c| *c >= 1)
            .map_or(PRINCIPLES_CAP_DEFAULT, |c| c as usize),
        _ => PRINCIPLES_CAP_DEFAULT,
    }
}

pub(crate) fn all_principles(root: &Path) -> Vec<Principle> {
    parse_principles(&index_body(root))
}

fn index_body(root: &Path) -> String {
    std::fs::read_to_string(root.join(PRINCIPLE_INDEX))
        .unwrap_or_else(|_| BUILT_IN_INDEX.to_string())
}

/// Rows of the `## Principle homes` section, in file order. A row with no
/// `spoken:` line or no `classes:` line is skipped: it can neither be spoken nor
/// routed, so it is not yet a principle.
pub(crate) fn parse_principles(body: &str) -> Vec<Principle> {
    let Some(start) = body.find(HEADING) else {
        return Vec::new();
    };
    let rest = &body[start + HEADING.len()..];
    let section = match rest.find("\n## ") {
        Some(end) => &rest[..end],
        None => rest,
    };

    let mut out: Vec<Principle> = Vec::new();
    let mut slug: Option<String> = None;
    let mut spoken = String::new();
    let mut classes: Vec<String> = Vec::new();
    let mut signals: Vec<String> = Vec::new();

    // A row opens at column 0 (`- \`bee-principle-x\` (...)`); every
    // continuation — `spoken:`, `classes:`, and the `- applied_at:` block — is
    // indented, which is what keeps an applied_at bullet from reading as a new
    // row.
    let mut flush = |slug: &mut Option<String>,
                     spoken: &mut String,
                     classes: &mut Vec<String>,
                     signals: &mut Vec<String>| {
        if let Some(s) = slug.take()
            && !spoken.is_empty() && !classes.is_empty() {
                out.push(Principle {
                    slug: s,
                    spoken: std::mem::take(spoken),
                    classes: std::mem::take(classes),
                    signals: std::mem::take(signals),
                });
            }
        spoken.clear();
        classes.clear();
        signals.clear();
    };

    for line in section.lines() {
        let trimmed = line.trim();
        if line.starts_with("- ") || line.starts_with("* ") {
            flush(&mut slug, &mut spoken, &mut classes, &mut signals);
            slug = backticked(&trimmed[2..]).map(str::to_string);
        } else if let Some(value) = trimmed.strip_prefix("spoken:") {
            spoken = value.trim().to_string();
        } else if let Some(value) = trimmed.strip_prefix("classes:") {
            classes = value
                .split(',')
                .map(|c| c.trim().trim_matches('`').to_string())
                .filter(|c| !c.is_empty())
                .collect();
        } else if let Some(value) = trimmed.strip_prefix("signals:") {
            signals = value
                .split(',')
                .map(|c| c.trim().trim_matches('`').to_string())
                .filter(|c| !c.is_empty())
                .collect();
        }
    }
    flush(&mut slug, &mut spoken, &mut classes, &mut signals);

    out
}

/// The first backtick-quoted token of an index row, which is the skill slug.
fn backticked(item: &str) -> Option<&str> {
    let after = item.split_once('`')?.1;
    let (id, _) = after.split_once('`')?;
    let id = id.trim();
    (!id.is_empty()).then_some(id)
}

include!(concat!(env!("OUT_DIR"), "/principle_texts.rs"));

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PrincipleText {
    pub(crate) body: String,
    pub(crate) apply_when: String,
}

pub(crate) fn principle_text(id: &str) -> Option<PrincipleText> {
    PRINCIPLE_FILES.iter().find(|(known, _)| *known == id).map(|(_, raw)| parse_text(raw))
}

pub(crate) fn principle_ids() -> impl Iterator<Item = &'static str> {
    PRINCIPLE_FILES.iter().map(|(id, _)| *id)
}

pub(crate) fn split_front_matter(text: &str) -> (&str, &str) {
    text.strip_prefix("---\n").and_then(|rest| rest.split_once("\n---\n")).unwrap_or(("", text))
}

fn parse_text(raw: &str) -> PrincipleText {
    let text = raw.replace("\r\n", "\n");
    let (front, body) = split_front_matter(&text);
    let description = front
        .lines()
        .find_map(|l| l.strip_prefix("description:"))
        .map(|d| d.trim().trim_start_matches('"'))
        .map(|d| d.strip_suffix('"').unwrap_or(d).replace("\\\"", "\""))
        .unwrap_or_default();
    let apply_when = match description.split_once(". ") {
        Some((first, _)) => format!("{first}."),
        None => description,
    };
    PrincipleText { body: body.trim().to_string(), apply_when }
}

pub(crate) fn route_is_session_owned(session_bound: bool, lane_records: usize) -> bool {
    session_bound || lane_records == 0
}

/// The block every surface shows, or nothing at all.
///
/// `class` is the recorded route class. `None`, an empty class, a missing section, and zero matching rows all return an empty vector —
/// an empty header is worse than silence. Rows rank by signal matches against `hints`, then fewer classes, then file order, and at most `principles_cap` print.
pub(crate) fn principle_lines(root: &Path, class: Option<&str>, hints: &Hints) -> Vec<String> {
    let class = class.map(str::trim).filter(|c| !c.is_empty());
    let Some(class) = class else {
        return Vec::new();
    };
    render_lines(
        &index_body(root),
        class,
        crate::verbs::skillstation_group::principles_on_hub(root),
        hints,
        principles_cap(root),
    )
}

/// `principle_lines` with the index text already in hand — the seam the unit
/// tests drive, so they never need a repo tree on disk.
fn ranked_rows(body: &str, class: &str, hints: &Hints) -> Vec<Principle> {
    let mut matched: Vec<((bool, usize), Principle)> = parse_principles(body)
        .into_iter()
        .filter(|p| p.classes.iter().any(|c| c.eq_ignore_ascii_case(class)))
        .map(|p| {
            let role = p.signals.iter().any(|t| t.starts_with(ROLE_SIGNAL) && hints.matches(t));
            ((role, p.signals.iter().filter(|t| hints.matches(t)).count()), p)
        })
        .collect();
    matched.sort_by(|(a, pa), (b, pb)| b.cmp(a).then(pa.classes.len().cmp(&pb.classes.len())));
    matched.into_iter().map(|(_, p)| p).collect()
}

pub(crate) fn ranked_principles(root: &Path, class: Option<&str>, hints: &Hints) -> Vec<Principle> {
    let Some(class) = class.map(str::trim).filter(|c| !c.is_empty()) else {
        return Vec::new();
    };
    ranked_rows(&index_body(root), class, hints)
}

pub(crate) fn routed_slugs(root: &Path, class: Option<&str>, hints: &Hints) -> Vec<String> {
    ranked_principles(root, class, hints).into_iter().map(|p| p.slug).collect()
}

fn render_lines(body: &str, class: &str, hub: bool, hints: &Hints, cap: usize) -> Vec<String> {
    let matched = ranked_rows(body, class, hints);
    if matched.is_empty() {
        return Vec::new();
    }
    let mut header =
        format!("- Principles (class={class}) — name each one you apply and the decision it changed:");
    if hub {
        header.push_str(" Load each one with skillstation skill show <slug> --json (its content field); the skillstation MCP tool skill_get, the slug as skill_id, is the fallback.");
    }
    let mut lines = vec![header];
    let shown = matched.len().min(cap.max(1));
    lines.extend(
        matched[..shown].iter().map(|p| format!("  - `{}` — {}", p.slug, p.spoken)),
    );
    if shown < matched.len() {
        let rest: Vec<String> = matched[shown..].iter().map(|p| format!("`{}`", p.slug)).collect();
        lines.push(format!(
            "  - {} more of this class, ranked lower and still yours to apply by name: {}",
            rest.len(),
            rest.join(", ")
        ));
    }
    lines
}
