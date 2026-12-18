---
type: bee.pattern
title: A boundary that lists field names will leak the field you forgot
description: "An allowlist of field names at a trust boundary fails open on the field nobody listed; map each field to its validator, derive the list from the map, and test a payload in every field."
tags: [failure, security, allowlist, trust-boundary]
timestamp: 2026-07-10
bee:
  id: pattern-20260710-a-boundary-that-lists-field-names-will-leak
  lifecycle: active
  areas: [hook-runtime]
  sources: ["docs/history/learnings/critical-patterns.md#PAT10", "original feature: evolving-loop"]
  polarity: pitfall
  critical: true
  signature: allowlist-of-field-names-leaked-the-unlisted-field
  signature_sample: "pattern recurrence: allowlist-of-field-names-leaked-the-unlisted-field observed in a capped cell deviation note"
---

# A boundary that lists field names will leak the field you forgot

Read when: you write or change code that copies untrusted input field by field into a record a later reader trusts.

The same defect survived three rounds: a validator covered `title`, then `title`+`layer`+`source`,
and each time the next unremembered field was the next hole (`first_seen` rode in on
`Date.parse("Jan 1 2020 (payload)")` — lenient date parsers treat parenthesised text as a comment).
A list of field NAMES cannot make forgetting a field fail. Map each field to its validator and
**derive the field list from the map**, so an unspecced field is a red test, not a vulnerability.
Then write the table-driven test that feeds a payload into *every* field.

The fix above was the JavaScript `ENTRY_FIELD_SPEC` map. The Rust port does not
carry it: `build_entry` in `packages/bee-rs/crates/bee/src/verbs/feedback.rs`
inserts each field by hand. It serves only the local, trusted path, where the
title is the one field it scans; the foreign path that widened the scan was not
ported. The pitfall is latent there: it returns when a new untrusted field
reaches `build_entry`.

**Full entry:** docs/history/evolving-loop/reports/review-slice-a.md
