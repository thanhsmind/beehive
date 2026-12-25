// verbs/mailbox_digest — the daily and weekly digest
// (docs/history/letter-digest/CONTEXT.md).
//
// The mailbox is a directory of files a human reads in place (D1). A digest is
// one more file in that same directory: it folds ONE finished period — one UTC
// day, or one ISO week — out of that period's close letters and the
// `.bee/usage/<feature>.json` records closed inside it.
//
//   .bee/human-mailbox/
//     <UTC-timestamp>-<short-run-slug>.md   ← a letter, one per run (D11)
//     digest-2026-08-25.md                  ← one finished UTC day
//     digest-2026-W35.md                    ← one finished ISO week
//
// ── WHO COMPOSES IT, AND WHEN (D3) ──────────────────────────────────────
//
// Nobody schedules this. The next session that starts after a period has ended
// finds the digest missing and composes it — the same recover-on-next-session
// pattern D12 already uses for the run that died at 3am. That is why this
// module owns no verb, no CLI surface and no viewer (D1): it is library code
// with one door, [`compose_due_digests`], which a session-start path calls
// fail-open.
//
// ── DETECTION IS BY NAME, NOTHING IS OPENED TO DECIDE (D3, D12) ─────────
//
// A letter's filename is UTC-stamp-led, so the day a letter belongs to is
// readable off the directory listing. A period is DUE when three things are
// true of the names alone:
//
//   1. it has fully ended in UTC (its last day is before today);
//   2. at least one letter carries a stamp inside it;
//   3. no `digest-<period>.md` file exists yet.
//
// Rule 3 is the whole idempotence story, and it is why this pass NEVER rewrites
// or reopens a digest: the file's existence IS the "already composed" marker
// (CONTEXT.md's Agent's Discretion, constrained to directory/file evidence).
// Once a period is closed it stays closed even if a letter for it arrives late
// — a D12-recovered letter digests under its own `filed_at` day, and if that
// day already has a digest, the letter is simply not in it. A human reading a
// digest must be able to trust the bytes they read yesterday.
//
// ── A RENDERER, NEVER A SUMMARIZER (human-mailbox D8) ───────────────────
//
// The digest may reorder, group, and DROP. It may never state a fact no letter
// and no stored usage field carries. Concretely, and on purpose:
//
//   * letter subjects and their Done / Broken or unfinished / Needs your call
//     bullets are transcribed VERBATIM, exactly as the letter filed them;
//   * usage numbers are the stored fields of the record, printed under the
//     field names the record itself uses;
//   * there are NO counts, NO sums, NO "a busy week" lines. "3 letters" is a
//     number bee computed here, not a number any letter carries — and a reader
//     cannot tell the two apart once they are on the same page.
//
// The only words this pass adds of its own are structural: the two section
// headings and the bullet labels that say which letter section a line came
// from.

use super::mailbox::{
    emit_scalar, emit_string_list, list_letter_files, mailbox_dir, read_letter,
    Letter, LetterItem, DIGEST_PREFIX, SECTION_BROKEN, SECTION_DONE, SECTION_NEEDS_YOU,
};
use crate::fsutil::write_text_atomic;
use chrono::{Datelike, Days, NaiveDate, Weekday};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

// ─── the period ─────────────────────────────────────────────────────────

/// The two periods a digest folds. There is no third: CONTEXT.md's D3 names
/// the daily and the weekly fold, and a period bee cannot name in a filename
/// is a period it cannot detect as already-composed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PeriodKind {
    Day,
    Week,
}

impl PeriodKind {
    /// Daily before weekly when two periods END on the same date, so the
    /// composing order is total and stable rather than map-order.
    fn rank(self) -> u8 {
        match self {
            Self::Day => 0,
            Self::Week => 1,
        }
    }
}

/// One finished stretch of UTC time, with the two dates that bound it.
///
/// `end` is INCLUSIVE — the last day inside the period — because that is the
/// date a human means by "the week ended on Sunday", and an exclusive bound
/// invites the off-by-one that would fold Monday's letters into last week.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Period {
    pub kind: PeriodKind,
    /// `2026-08-25` for a day, `2026-W35` for an ISO week. It is the filename
    /// tail AND the human-readable name of the period — one spelling, so a
    /// person reading the directory and a program checking existence agree.
    pub id: String,
    pub start: NaiveDate,
    pub end: NaiveDate,
}

impl Period {
    pub(crate) fn day(date: NaiveDate) -> Self {
        Self {
            kind: PeriodKind::Day,
            id: format!("{:04}-{:02}-{:02}", date.year(), date.month(), date.day()),
            start: date,
            end: date,
        }
    }

    /// The ISO week that contains `date` — Monday through Sunday, numbered by
    /// the ISO calendar, so a week that straddles New Year keeps ONE number
    /// and one digest instead of splitting into two half weeks.
    pub(crate) fn week(date: NaiveDate) -> Self {
        let iso = date.iso_week();
        let start =
            NaiveDate::from_isoywd_opt(iso.year(), iso.week(), Weekday::Mon).unwrap_or(date);
        let end = start.checked_add_days(Days::new(6)).unwrap_or(start);
        Self { kind: PeriodKind::Week, id: format!("{}-W{:02}", iso.year(), iso.week()), start, end }
    }

    /// `digest-<id>.md`, in the mailbox directory beside the letters (D1).
    pub(crate) fn filename(&self) -> String {
        format!("{DIGEST_PREFIX}{}.md", self.id)
    }

    fn contains(&self, date: NaiveDate) -> bool {
        self.start <= date && date <= self.end
    }

    /// Has the whole period gone by, in UTC? A period is folded only once its
    /// last day is BEHIND today — a digest of a day still running would be a
    /// half record that nothing ever completes (rule 3 forbids reopening it).
    fn has_ended(&self, today: NaiveDate) -> bool {
        self.end < today
    }

    /// D2's inbox row for a digest: one plain sentence naming the period, in
    /// words a person who never heard of this harness can read. It states
    /// nothing about WHAT happened — that would be authoring (D8); it names
    /// the stretch of time whose letters are below it.
    fn subject(&self) -> String {
        match self.kind {
            PeriodKind::Day => format!("What happened on {}.", self.id),
            PeriodKind::Week => {
                format!("What happened in the week of {} through {}.", self.start, self.end)
            }
        }
    }
}

// ─── reading the period off a filename ──────────────────────────────────

/// The UTC day a letter's filename stamps, from the NAME alone.
///
/// The name is `<YYYYMMDD>T<HHMMSS>Z-<short-run-slug>.md`, so the first eight
/// characters are the day. `None` for anything else — a digest, a stray
/// markdown file, or a stamp that will not parse as a date. Nothing is opened:
/// this is what makes the whole detection pass one directory read.
pub(crate) fn letter_day_from_name(name: &str) -> Option<NaiveDate> {
    let stem = name.strip_suffix(".md")?;
    if stem.starts_with(DIGEST_PREFIX) {
        return None;
    }
    let stamp = stem.split('-').next()?;
    if stamp.len() < 8 || !stamp[..8].bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let year: i32 = stamp[..4].parse().ok()?;
    let month: u32 = stamp[4..6].parse().ok()?;
    let day: u32 = stamp[6..8].parse().ok()?;
    NaiveDate::from_ymd_opt(year, month, day)
}

/// The UTC date an ISO-8601 stamp falls on: its first ten characters.
/// Tolerant of a fractional part, an offset spelling, or a bare date.
pub(crate) fn utc_date(iso: &str) -> Option<NaiveDate> {
    let s = iso.trim();
    if s.len() < 10 {
        return None;
    }
    NaiveDate::parse_from_str(&s[..10], "%Y-%m-%d").ok()
}

// ─── the usage record (D3's second input) ───────────────────────────────

fn usage_dir(root: &Path) -> PathBuf {
    root.join(".bee").join("usage")
}

/// One `.bee/usage/<feature>.json` record, dated into a period by its stored
/// `closed_at`.
#[derive(Clone, Debug)]
pub(crate) struct UsageRecord {
    pub feature: String,
    pub closed_on: NaiveDate,
    pub value: Value,
}

/// Every readable usage record under `root`, feature-name sorted.
///
/// Fail-open, exactly like the entry read: a record that will not parse, or
/// one with no usable `closed_at`, is skipped with a visible warning rather
/// than sinking the digest. A missing directory is simply no records.
pub(crate) fn read_usage_records(root: &Path) -> Vec<UsageRecord> {
    let dir = usage_dir(root);
    let mut names: Vec<String> = match std::fs::read_dir(&dir) {
        Ok(entries) => entries
            .flatten()
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                name.ends_with(".json").then_some(name)
            })
            .collect(),
        Err(_) => Vec::new(),
    };
    names.sort();
    let mut out = Vec::new();
    for name in names {
        let path = dir.join(&name);
        let Ok(text) = std::fs::read_to_string(&path) else {
            eprintln!("bee: could not read {} — that record is not in the digest.", path.display());
            continue;
        };
        let Ok(value) = serde_json::from_str::<Value>(&text) else {
            eprintln!(
                "bee: could not parse {} — remedy: fix or delete that file; it is not in the digest.",
                path.display()
            );
            continue;
        };
        let Some(closed_on) = value.get("closed_at").and_then(Value::as_str).and_then(utc_date)
        else {
            eprintln!(
                "bee: {} carries no readable closed_at — it cannot be dated into a digest.",
                path.display()
            );
            continue;
        };
        let feature = value
            .get("feature")
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| name.trim_end_matches(".json").to_string());
        out.push(UsageRecord { feature, closed_on, value });
    }
    out
}

/// The stored top-level fields a digest transcribes, in this order.
///
/// `sessions` is DROPPED — a per-session dump is longer than the letters it
/// sits under, and dropping is exactly what D8 leaves a renderer free to do.
/// `schema` is dropped for the same reason: it is a machine contract marker,
/// not something that happened. Everything printed is a stored field under the
/// record's OWN field name, so a reader can go find it.
const USAGE_FIELDS: [&str; 2] = ["closed_at", "totals"];

/// One scalar, as the record spells it. `None` for anything not a scalar, so a
/// nested object is walked rather than printed as JSON at a human.
fn scalar_text(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// Transcribe every scalar leaf under `value` as `- <field path>: <value>`.
/// The path is built out of the record's own key names, so nothing here is a
/// number this pass computed.
fn transcribe(field: &str, value: &Value, out: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            for (key, inner) in map {
                transcribe(&format!("{field}.{key}"), inner, out);
            }
        }
        other => {
            if let Some(text) = scalar_text(other) {
                out.push(format!("- {field}: {text}"));
            }
        }
    }
}

// ─── reading a letter's own sections back ───────────────────────────────

/// A letter body's `## <heading>` blocks, in file order, each with its lines
/// kept VERBATIM (blank lines dropped).
///
/// The letter is composed by `mailbox::compose_body`, which writes exactly
/// this shape; reading it back this way means the digest transcribes the very
/// bytes the human would have read in the letter, with no second opinion about
/// what a bullet means.
pub(crate) fn body_sections(body: &str) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    for line in body.lines() {
        if let Some(heading) = line.strip_prefix("## ") {
            out.push((heading.trim().to_string(), Vec::new()));
            continue;
        }
        let text = line.trim();
        if text.is_empty() {
            continue;
        }
        if let Some(last) = out.last_mut() {
            last.1.push(text.to_string());
        }
    }
    out
}

/// The lines a letter filed under one heading, or empty when it has none.
pub(crate) fn section_lines(body: &str, heading: &str) -> Vec<String> {
    body_sections(body)
        .into_iter()
        .find(|(h, _)| h == heading)
        .map(|(_, lines)| lines)
        .unwrap_or_default()
}

/// The three letter sections a digest carries forward, in the letter's own
/// order (human-mailbox D7). `Where I departed from the plan and why` and
/// `Next` are dropped: the first is a per-run detail the letter itself keeps,
/// the second is never written today.
const FOLDED_SECTIONS: [&str; 3] = [SECTION_DONE, SECTION_BROKEN, SECTION_NEEDS_YOU];

// ─── composing one digest ───────────────────────────────────────────────

/// What one composed digest folded — the path it was written to, the period it
/// covers, and the letters that went into it.
///
/// The letter paths ride along because the weekly fold's next reader (the
/// lesson mining of D4) needs exactly this set, and re-deriving it would give
/// two passes two chances to disagree about which letters a week held.
#[derive(Clone, Debug)]
pub(crate) struct DigestWritten {
    /// Where it landed. Read by tests and by anyone tracing a pass, not by the
    /// pass itself — the period and the letters are what the mining needs.
    #[allow(dead_code)]
    pub path: PathBuf,
    pub period: Period,
    pub letters: Vec<PathBuf>,
}

/// The bytes of one digest: `---`, frontmatter, `---`, blank line, prose.
/// Deterministic, and spelled with the letter's own YAML emitters so the two
/// files in this directory can never drift into two dialects.
pub(crate) fn render_digest(
    period: &Period,
    filed_at: &str,
    letters: &[(PathBuf, Letter)],
    unreadable: &[String],
    usage: &[&UsageRecord],
) -> String {
    let mut out = String::from("---\n");
    emit_scalar(&mut out, 0, "subject", &period.subject());
    // The one field that tells a consumer this file is not a letter. It is
    // here rather than implied by the filename because the filename is a
    // convention and the frontmatter is the contract (human-mailbox D3).
    emit_scalar(&mut out, 0, "type", "digest");
    emit_scalar(
        &mut out,
        0,
        "period",
        match period.kind {
            PeriodKind::Day => "day",
            PeriodKind::Week => "week",
        },
    );
    emit_scalar(&mut out, 0, "period_id", &period.id);
    emit_scalar(&mut out, 0, "filed_at", filed_at);
    // Which files this digest was folded from — names, so a reader can open
    // any of them, and so a later pass citing a letter cites the same name.
    let names: Vec<String> = letters
        .iter()
        .map(|(p, _)| p.file_name().unwrap_or_default().to_string_lossy().into_owned())
        .collect();
    emit_string_list(&mut out, 0, "letters", &names);
    // The letters this period held that could NOT be read. A missing file and
    // an unreadable one must never read alike: this list says "we looked and
    // could not read these", which is a fact about the period, while silence
    // would let a torn letter vanish from the record with only a stderr line
    // nobody kept. It is the same honesty `write_usage_record` follows with
    // its own `skipped` field.
    emit_string_list(&mut out, 0, "unreadable", unreadable);
    out.push_str("---\n");

    let body = digest_body(letters, usage);
    if !body.trim().is_empty() {
        out.push('\n');
        out.push_str(body.trim());
        out.push('\n');
    }
    out
}

/// The prose: the period's letters grouped by project, then the usage records
/// closed inside it. A section with nothing to report is dropped, the way a
/// letter drops one (D7).
fn digest_body(letters: &[(PathBuf, Letter)], usage: &[&UsageRecord]) -> String {
    let mut out = String::new();

    // Grouped by the letter's own `project` field — grouping is reordering,
    // which is what a renderer is allowed to do. The map is ordered, so two
    // runs of this pass over the same letters render the same bytes.
    let mut by_project: BTreeMap<String, Vec<&Letter>> = BTreeMap::new();
    for (_, letter) in letters {
        by_project.entry(letter.project.clone()).or_default().push(letter);
    }
    if !by_project.is_empty() {
        out.push_str("## Letters\n");
        for (project, group) in &by_project {
            out.push_str(&format!("\n### {project}\n"));
            for letter in group {
                out.push_str(&format!("\n#### {}\n", letter.subject.trim()));
                for heading in FOLDED_SECTIONS {
                    let lines = section_lines(&letter.body, heading);
                    if lines.is_empty() {
                        continue;
                    }
                    out.push_str(&format!("\n**{heading}**\n\n"));
                    for line in lines {
                        out.push_str(&line);
                        out.push('\n');
                    }
                }
            }
        }
    }

    let mut usage_out = String::new();
    for record in usage {
        let mut lines: Vec<String> = Vec::new();
        for field in USAGE_FIELDS {
            if let Some(value) = record.value.get(field) {
                transcribe(field, value, &mut lines);
            }
        }
        if lines.is_empty() {
            continue;
        }
        usage_out.push_str(&format!("\n### {}\n\n", record.feature));
        for line in lines {
            usage_out.push_str(&line);
            usage_out.push('\n');
        }
    }
    if !usage_out.is_empty() {
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str("## Token usage\n");
        out.push_str(&usage_out);
    }

    out
}

// ─── the one door (D3) ──────────────────────────────────────────────────

/// Compose every digest that is due at `now`, oldest period first, and answer
/// what was written.
///
/// `now` is an ISO-8601 stamp rather than a clock read inside, so the caller —
/// and a test — pins the one input that decides which periods have ended.
///
/// Fail-open throughout: an unreadable letter is skipped with a warning and
/// the digest still composes from the rest; a write that fails names itself
/// and the pass carries on to the next period. This runs beside somebody
/// else's work (a session start), and it must never turn their ask into a
/// refusal.
///
/// Idempotent by file existence: a period whose digest is already on disk is
/// skipped without opening it. Nothing here ever rewrites a digest.
pub(crate) fn compose_due_digests(root: &Path, now: &str) -> Vec<DigestWritten> {
    let Some(today) = utc_date(now) else {
        eprintln!(
            "bee: could not read the current date from {now:?} — no digest was composed this time."
        );
        return Vec::new();
    };

    // ONE directory listing, names only (D12's bounded-read pattern).
    let mut dated: Vec<(NaiveDate, PathBuf)> = Vec::new();
    for path in list_letter_files(root) {
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else { continue };
        if let Some(day) = letter_day_from_name(name) {
            dated.push((day, path));
        }
    }
    if dated.is_empty() {
        return Vec::new();
    }

    // Every period some letter falls in, that has fully ended. Keyed so the
    // order is total: OLDEST FIRST means the period that finished first is
    // folded first, so the key leads with the end date — a week starts before
    // the days inside it but finishes after them, and a reader watching the
    // directory should see Tuesday's digest appear before the week's.
    let mut periods: BTreeMap<(NaiveDate, u8, String), Period> = BTreeMap::new();
    for (day, _) in &dated {
        for period in [Period::day(*day), Period::week(*day)] {
            if period.has_ended(today) {
                periods.insert((period.end, period.kind.rank(), period.id.clone()), period);
            }
        }
    }
    if periods.is_empty() {
        return Vec::new();
    }

    let usage = read_usage_records(root);
    let dir = mailbox_dir(root);
    let mut written = Vec::new();
    for period in periods.into_values() {
        let path = dir.join(period.filename());
        if path.exists() {
            // Already composed. Never reopened, never rewritten — the file IS
            // the marker (see this module's header).
            continue;
        }
        let paths: Vec<PathBuf> =
            dated.iter().filter(|(d, _)| period.contains(*d)).map(|(_, p)| p.clone()).collect();
        let mut letters: Vec<(PathBuf, Letter)> = Vec::new();
        let mut unreadable: Vec<String> = Vec::new();
        for p in &paths {
            match read_letter(p) {
                Ok(letter) => letters.push((p.clone(), letter)),
                Err(why) => {
                    eprintln!(
                        "bee: skipping {} while folding the {} digest ({}) — the rest of the period is still in it.",
                        p.display(),
                        period.id,
                        why.message()
                    );
                    unreadable
                        .push(p.file_name().unwrap_or_default().to_string_lossy().into_owned());
                }
            }
        }
        let in_period: Vec<&UsageRecord> =
            usage.iter().filter(|r| period.contains(r.closed_on)).collect();
        let text = render_digest(&period, now, &letters, &unreadable, &in_period);
        match write_text_atomic(&path, &text) {
            Ok(()) => written.push(DigestWritten {
                path,
                period,
                letters: letters.into_iter().map(|(p, _)| p).collect(),
            }),
            Err(e) => eprintln!(
                "bee: could not write the {} digest to {} ({e}) — that period has no digest to read.",
                period.id,
                path.display()
            ),
        }
    }
    written
}

// ─── the weekly fold's lessons (D4) ─────────────────────────────────────
//
// D4: "when the weekly fold finds the same error shape in two or more letters,
// bee logs it as a decision tagged `lesson`, citing the letters as evidence."
// The human retires a wrong lesson by superseding it; there is no approval step
// in front of the write. That trade only holds if the pass is HARD TO FIRE and
// EASY TO AUDIT, so every rule below is a brake:
//
//   * ONLY trouble is mined. A letter's `Broken or unfinished` bullets, the
//     departures whose kind reports trouble, and — since
//     reflection-becomes-lesson D3 — the reflections a run wrote about its own
//     mistakes. A "found a better route" departure is a good outcome, a
//     "followed the plan" statement is the absence of an event, and D2's
//     clean-run answer says nothing went wrong at all — none of the three is a
//     lesson, and mining them would fill the decision log with rows nobody can
//     act on.
//   * TWO DISTINCT RUNS. One run repeating itself is one event, however many
//     bullets it wrote about it; D4's "two or more letters" means two or more
//     RUNS, which is what makes a shape a pattern rather than a bad night.
//   * FOUR WORDS. "it broke" matches everything. A shape short enough to
//     collide by accident is a shape that will. A reflection is braked on its
//     own sentence, BEFORE its key is built, because the key is a word longer
//     than the sentence and would carry a three-word complaint straight past.
//   * THE KEY IS NOT ALWAYS THE LINE (mistake-fix-at D3). A broken bullet and
//     a departure key on the whole line. A reflection keys on its fix-at layer
//     plus the first four normalized words of what went wrong — a letter filed
//     before that layer existed keys as `none` (D4), and nothing is
//     backfilled. Whole-sentence keys matched ZERO times in a year of
//     letters: two runs never type the same sentence, and the four words they
//     start with are the part that recurs. The lesson row pays for it by
//     saying what it matched on and quoting every run's own sentence, so a
//     human can still audit a match they did not type.
//   * ONCE, EVER. Every mined row carries a `shape:<sha-12>` token, and the
//     pass refuses to log a token that appears in ANY earlier lesson row —
//     including one the human already superseded. A retired lesson that comes
//     back next week is the one failure that would make the human stop trusting
//     the whole log, so a token is spent the first time it is used.
//
// And the row itself states only what the letters carry (D8): the line is
// transcribed, the citation is filenames, and no count, score, or diagnosis is
// added on top.

use crate::verbs::cells::{decisions_path, log_decision_from, Fail, DECISION_SOURCE_AGENT};
use crate::verbs::feedback::{hex_lower, read_jsonl};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

/// The tag a mined lesson carries — D4's own word, and the handle the human
/// filters and supersedes by.
pub(crate) const LESSON_TAG: &str = "lesson";

/// The prefix of the stable per-shape id in a lesson's rationale. It is in the
/// PROSE rather than a structured field because the dedupe has to survive a
/// decisions store whose rows are written by several builds and hand-edited by
/// a human; the rationale is the one part of a decision that is never rewritten
/// by a later pass.
pub(crate) const SHAPE_TOKEN_PREFIX: &str = "shape:";

/// How many hex characters of the shape digest the token carries. Twelve is
/// long enough that two different shapes colliding is not a thing that happens,
/// and short enough that a human can compare two rows by eye.
const SHAPE_TOKEN_HEX: usize = 12;

/// A shape must be at least this many words. See the "FOUR WORDS" brake above.
pub(crate) const MIN_SHAPE_WORDS: usize = 4;

/// The layer a reflection filed before `fix_at` existed keys under —
/// `mailbox::FIX_AT_VALUES`' own word for "no layer worth naming"
/// (mistake-fix-at D4: old reflections are read as `none`, never backfilled).
const FIX_AT_ABSENT: &str = "none";

/// A shape must appear in the letters of at least this many DISTINCT runs.
const MIN_DISTINCT_RUNS: usize = 2;

/// The departure kinds that report TROUBLE, out of `mailbox::DEPARTURE_KINDS`.
///
/// `found a better route` is deliberately absent: it is the one kind that
/// records a good outcome, and a repeated good outcome is not a lesson to log
/// against the work. Spelled out rather than derived as "all but one" so that a
/// fifth kind added later is opted IN by a person who thought about it, never
/// swept in by a filter — `the_mined_kinds_are_real_departure_kinds` holds the
/// list against its source.
const MINED_DEPARTURE_KINDS: [&str; 3] = [
    "hit an unforeseen obstacle",
    "the plan was wrong about a fact",
    "something else had to be fixed first",
];

/// Whitespace collapsed onto one line — `mailbox::one_line`'s rule, applied to
/// a line that is being compared rather than printed.
fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The comparable form of one trouble line.
///
/// Four edits, each closing one way the SAME complaint gets typed differently
/// on two different nights:
///
///   1. whitespace collapsed — a wrapped bullet and a flat one are one line;
///   2. lowercased — a sentence that starts a bullet and one that ends a clause
///      are the same words;
///   3. runs of digits folded to `#` — "3 of 12 tests failed" and "4 of 12
///      tests failed" are one shape, and the counts are exactly the part that
///      changes between two runs of the same problem;
///   4. trailing sentence punctuation dropped — a period is not a difference.
///
/// Nothing else. No stemming, no stop-word removal, no fuzzy distance: a match
/// a human cannot reproduce by reading the two lines is a match they cannot
/// argue with, and this row gets logged without their approval.
pub(crate) fn normalize_shape(line: &str) -> String {
    let flat = one_line(line).to_lowercase();
    let mut out = String::with_capacity(flat.len());
    let mut in_digits = false;
    for ch in flat.chars() {
        if ch.is_ascii_digit() {
            if !in_digits {
                out.push('#');
                in_digits = true;
            }
            continue;
        }
        in_digits = false;
        out.push(ch);
    }
    out.trim_end_matches(['.', '!', '?', ',', ';', ':']).trim().to_string()
}

/// `shape:<first 12 hex of sha256(normalized)>` — the token a lesson cites and
/// the dedupe searches for. Stable across builds and machines because it is a
/// digest of the normalized text and nothing else.
pub(crate) fn shape_token(normalized: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(normalized.as_bytes());
    let digest = hex_lower(&hasher.finalize());
    format!("{SHAPE_TOKEN_PREFIX}{}", &digest[..SHAPE_TOKEN_HEX])
}

/// A bullet's text without its `- ` marker. The body stores bullets; the shape
/// is the sentence inside one.
fn debullet(line: &str) -> &str {
    line.strip_prefix("- ").unwrap_or(line).trim()
}

/// The mistake a letter item reports, by the item's own `what` — `None` for
/// every item that is not a reflection (reflection-becomes-lesson D3).
///
/// The discriminator is `better`, the field ONLY a `KIND_REFLECTION` entry ever
/// fills (`mailbox::LetterItem::better` says so, and `Entry::reflection` is the
/// one constructor that sets it). That is this pass's spelling of the same
/// predicate family the letter composer uses — a structural test on what the
/// store wrote, never a match on a sentence.
///
/// It is also what keeps D2's clean-run answer out: that entry carries no
/// `better`, because a run with nothing to regret has nothing it would have
/// done better. So "the cell was asked about mistakes and reported none" is
/// excluded by its SHAPE, exactly as a "followed the plan" statement already
/// is — not by its wording, which one edit would slip past.
fn reflection_what(item: &LetterItem) -> Option<&str> {
    let better = item.better.as_deref()?;
    if better.trim().is_empty() {
        return None;
    }
    let what = item.what.trim();
    (!what.is_empty()).then_some(what)
}

/// The layer a reflection keys under: its own, or [`FIX_AT_ABSENT`] when the
/// letter was filed before the field existed.
fn fix_at_or_none(fix_at: Option<&str>) -> &str {
    match fix_at.map(str::trim) {
        Some(layer) if !layer.is_empty() => layer,
        _ => FIX_AT_ABSENT,
    }
}

/// What a reflection folds under (mistake-fix-at D3): its fix-at layer, then
/// the first [`MIN_SHAPE_WORDS`] normalized words of what went wrong.
///
/// `None` when the sentence is shorter than the brake — taken HERE, on the
/// sentence, never on the key: the key is a word longer than the sentence it
/// describes, so a key-side brake would pass exactly the three-word complaints
/// the brake exists to stop.
///
/// The layer is part of the key rather than a filter beside it because two
/// mistakes that start with the same four words but end at different layers
/// are two mistakes: one a test can catch, one only prose can carry.
fn reflection_key(fix_at: Option<&str>, what: &str) -> Option<String> {
    let normalized = normalize_shape(what);
    let head: Vec<&str> = normalized.split_whitespace().take(MIN_SHAPE_WORDS).collect();
    if head.len() < MIN_SHAPE_WORDS {
        return None;
    }
    Some(format!("{} {}", fix_at_or_none(fix_at), head.join(" ")))
}

/// One line of trouble, ready to fold: the KEY two runs must both produce for
/// it to be one shape, and the run's own words a lesson would quote.
///
/// The two are the same text for a broken bullet and a departure — the whole
/// line is the key. They differ for a reflection, and `fix_at` is what says
/// which of the two a shape came from, so the lesson can name the layer it
/// matched on rather than guess at one.
struct TroubleLine {
    key: String,
    verbatim: String,
    fix_at: Option<String>,
}

impl TroubleLine {
    /// A line whose key is itself.
    fn whole_line(text: &str) -> Self {
        Self { key: text.to_string(), verbatim: text.to_string(), fix_at: None }
    }
}

/// Every line of ONE letter that reports trouble, in the letter's own words.
///
/// Three sources, and no fourth:
///
///   * the `Broken or unfinished` section, bullet by bullet — the letter's
///     stated list of what did not work;
///   * each stored item's departure, when its kind is one of
///     [`MINED_DEPARTURE_KINDS`], by its `what` — the sentence naming what the
///     run did differently, which is the part that recurs across runs. The
///     `why` is that one run's circumstances and the `kind` is a label from a
///     closed set, so neither is a shape.
///   * each stored item's reflection, by its `what` (D3) — the sentence naming
///     what went wrong — folded under [`reflection_key`], never under the
///     whole sentence. NOT the rendered `<what> — better: <better>` bullet:
///     the counterfactual is that one run's idea of the fix, so joining it in
///     would make the same mistake with a differently worded better fail to
///     match, which is the whole thing this source exists to catch.
///
/// Both item sources are read from the STORED items rather than parsed back out
/// of the rendered prose: the items carry their parts apart, so this pass never
/// has to re-derive a kind or split a bullet on a connective, and can never
/// disagree with the letter about what it is reading.
fn trouble_lines(letter: &Letter) -> Vec<TroubleLine> {
    let mut out: Vec<TroubleLine> = Vec::new();
    for line in section_lines(&letter.body, SECTION_BROKEN) {
        let text = debullet(&line);
        if !text.is_empty() {
            out.push(TroubleLine::whole_line(text));
        }
    }
    for item in &letter.items {
        if let Some(what) = reflection_what(item)
            && let Some(key) = reflection_key(item.fix_at.as_deref(), what) {
                out.push(TroubleLine {
                    key,
                    verbatim: what.to_string(),
                    fix_at: Some(fix_at_or_none(item.fix_at.as_deref()).to_string()),
                });
            }
        let Some(departure) = &item.departure else { continue };
        if !MINED_DEPARTURE_KINDS.iter().any(|k| *k == departure.kind.trim()) {
            continue;
        }
        let what = departure.what.trim();
        if !what.is_empty() {
            out.push(TroubleLine::whole_line(what));
        }
    }
    out
}

/// One repeated trouble line, with the evidence that makes it one.
#[derive(Clone, Debug)]
pub(crate) struct Shape {
    /// The comparable form of the KEY — what the token is computed over. Kept
    /// beside the token so a person debugging a surprising lesson can see the
    /// text the digest actually matched on, not only its hash.
    pub normalized: String,
    /// The line as a letter actually typed it, first occurrence in filename
    /// order. This is what the decision quotes: the human reads the words their
    /// own run wrote, not bee's flattened copy of them.
    pub verbatim: String,
    /// What every OTHER run typed for the same key, one per run, in letter
    /// order. A key shorter than the sentences it matched is only auditable if
    /// the row shows the sentences: the human reads both runs and judges the
    /// match themselves (mistake-fix-at D3).
    pub others: Vec<String>,
    /// The fix-at layer this shape keyed under, or `None` for a whole-line key
    /// — a broken bullet or a departure, which name no layer.
    pub fix_at: Option<String>,
    pub token: String,
    /// The runs whose letters carry it — the threshold is counted on THIS.
    pub runs: BTreeSet<String>,
    /// The letter filenames the decision cites as evidence (D4).
    pub letters: BTreeSet<String>,
}

impl Shape {
    /// The four words this shape matched on — its key without the leading
    /// layer word. Read only where `fix_at` is `Some`: a whole-line key has no
    /// head, and this would hand back the rest of the line.
    fn head(&self) -> &str {
        self.normalized.split_once(' ').map_or("", |(_, head)| head)
    }
}

/// The repeated trouble shapes across one period's letters, oldest letter
/// first, deterministic in content and order.
///
/// `letters` is the period's letter paths — the very set the digest folded, so
/// a lesson can never cite a letter the digest left out.
pub(crate) fn mine_shapes(letters: &[PathBuf]) -> Vec<Shape> {
    let mut by_shape: BTreeMap<String, Shape> = BTreeMap::new();
    let mut paths: Vec<&PathBuf> = letters.iter().collect();
    paths.sort();
    for path in paths {
        let Ok(letter) = read_letter(path) else { continue };
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        for trouble in trouble_lines(&letter) {
            let normalized = normalize_shape(&trouble.key);
            if normalized.split_whitespace().count() < MIN_SHAPE_WORDS {
                continue;
            }
            let verbatim = one_line(&trouble.verbatim);
            let shape = by_shape.entry(normalized.clone()).or_insert_with(|| Shape {
                token: shape_token(&normalized),
                normalized,
                verbatim: verbatim.clone(),
                others: Vec::new(),
                fix_at: trouble.fix_at.clone(),
                runs: BTreeSet::new(),
                letters: BTreeSet::new(),
            });
            // One sentence per RUN, the first one that run typed: a run that
            // wrote the same key twice is still one run saying it once.
            if shape.runs.insert(letter.run.clone()) && shape.runs.len() > 1 {
                shape.others.push(verbatim);
            }
            shape.letters.insert(name.clone());
        }
    }
    by_shape.into_values().filter(|s| s.runs.len() >= MIN_DISTINCT_RUNS).collect()
}

/// Every `shape:` token any lesson row in the decisions store already spent.
///
/// ALL rows are read, not the active ones: a lesson the human superseded is a
/// lesson they judged and retired, and re-logging it next week would argue with
/// them in a file they cannot win. A superseded event stays in
/// `.bee/decisions.jsonl` (it is filtered out of the active VIEW, never
/// removed), so one read of that file sees the retired rows too.
fn spent_tokens(root: &Path) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for row in read_jsonl(&decisions_path(root)).rows {
        let tagged = row
            .get("tags")
            .and_then(Value::as_array)
            .is_some_and(|tags| tags.iter().any(|t| t.as_str() == Some(LESSON_TAG)));
        if !tagged {
            continue;
        }
        let Some(rationale) = row.get("rationale").and_then(Value::as_str) else { continue };
        for word in rationale.split_whitespace() {
            let word = word.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != ':');
            if word.starts_with(SHAPE_TOKEN_PREFIX) {
                out.insert(word.to_string());
            }
        }
    }
    out
}

/// The decision text: the repeated line, quoted, with the one structural
/// sentence that says why it is here. Nothing is diagnosed and nothing is
/// counted — the words inside the quotes belong to the runs that wrote them.
fn lesson_decision(shape: &Shape) -> String {
    match shape.fix_at.as_deref() {
        // A reflection matched on four words, not on the sentence — so the row
        // says so, in front of the sentence it quotes.
        Some(layer) => format!(
            "Separate runs reported the same mistake shape (fix-at {layer}, \"{}…\"): \"{}\"",
            shape.head(),
            shape.verbatim
        ),
        None => format!("Separate runs reported the same thing: \"{}\"", shape.verbatim),
    }
}

/// The rationale: what the shape MATCHED on with every other run's own words
/// beside it (mistake-fix-at D3), WHICH letters said it (D4's evidence
/// citation), and the stable token that keeps this shape from ever being
/// logged twice.
fn lesson_rationale(period: &Period, shape: &Shape) -> String {
    let mut out = String::new();
    if let Some(layer) = shape.fix_at.as_deref() {
        out.push_str(&format!(
            "Matched on fix-at {layer} + the first four words \"{}\"",
            shape.head()
        ));
        if !shape.others.is_empty() {
            let quoted: Vec<String> = shape.others.iter().map(|o| format!("\"{o}\"")).collect();
            out.push_str(&format!("; the other letter(s) said: {}", quoted.join(", ")));
        }
        out.push_str(". ");
    }
    out.push_str(&format!(
        "Read out of the letters folded by the {} digest: {}. Stable id for this wording: {}",
        period.id,
        shape.letters.iter().cloned().collect::<Vec<_>>().join(", "),
        shape.token
    ));
    out
}

/// D4's pass over ONE composed weekly digest.
///
/// Fail-open in both directions, and that is the whole reason it is a separate
/// function: the digest is already on disk before this runs, so a decisions
/// store that is locked, corrupt, or refuses the text costs the human a lesson
/// row and never the digest they came to read.
fn mine_lessons_for(root: &Path, digest: &DigestWritten) -> Vec<String> {
    let mut logged = Vec::new();
    let spent = spent_tokens(root);
    for shape in mine_shapes(&digest.letters) {
        if spent.contains(&shape.token) {
            // Logged once already — active, or retired by the human. Either
            // way the token is spent (see this section's header).
            continue;
        }
        let decision = lesson_decision(&shape);
        let rationale = lesson_rationale(&digest.period, &shape);
        match log_decision_from(
            root,
            &decision,
            &rationale,
            &[LESSON_TAG],
            DECISION_SOURCE_AGENT,
        ) {
            Ok(()) => logged.push(shape.token),
            Err(why) => {
                let reason = match why {
                    Fail::Thrown(message) => message,
                    Fail::Delegate => "the decisions store could not be read".to_string(),
                };
                eprintln!(
                    "bee: the {} digest is filed, but its repeat note could not be written down ({reason}) — nothing else was affected.",
                    digest.period.id
                );
            }
        }
    }
    logged
}

/// The door a session-start path calls: compose every due digest (D3), then
/// mine the WEEKLY ones for repeats (D4).
///
/// Weekly only. A day is one sitting — a line repeated inside it is one run
/// having a bad afternoon, which D4's "two or more letters" was never about.
///
/// Answers what it wrote so a caller (and a test) can see the pass fired
/// without re-reading the store.
pub(crate) fn compose_and_mine(root: &Path, now: &str) -> (Vec<DigestWritten>, Vec<String>) {
    let written = compose_due_digests(root, now);
    let mut lessons = Vec::new();
    for digest in &written {
        if digest.period.kind == PeriodKind::Week {
            lessons.extend(mine_lessons_for(root, digest));
        }
    }
    (written, lessons)
}
