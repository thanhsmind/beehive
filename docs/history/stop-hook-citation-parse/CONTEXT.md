# stop-hook-citation-parse — CONTEXT

## Asked
Spec-drop sup-20261204-5c1a from waggledance (2026-12-04). The owner said
"điều tra nguyên nhân bị lỗi stop hook problem trên giao cho leader khác
làm việc này". Find the root cause with a failing regression test built
from the real reply texts, then fix it.

- Defect: the Stop hook rule agents-verify-before-agreeing blocked two
  replies as "reports checked results from tool calls but cites no
  source". Both replies carried a `[n]` citation and a matching `Nguồn:`
  line.
- Evidence: anphabe-goglbe Claude Code session
  72b7ed4f-97b1-4fbe-afc6-ded0f9d502fa, assistant replies at transcript
  events 406 and 437.

## Found
- `hooks/session_close/claims.rs` `uncited_checked_reply_warning` drops
  each line that holds `[unverified` before it calls `is_cited`.
- `is_cited` collects inline `[n]` numbers only from the lines that stay.
- Reply at event 406: the only inline citation `[13]` sits in the first
  paragraph. That paragraph also holds `[unverified, theo tài liệu
  Cloudflare]`. A markdown paragraph is one line, so the hook drops `[13]`.
  The `Nguồn:` line `[13]` then matches no inline number.
- Reply at event 437: the only inline citation `[14]` sits inside
  `[unverified, docs ... [14]]` on the first line. The hook drops it the
  same way.
- The passing rewrites cite at least one `[n]` on a line with no
  `[unverified` marker.
- Candidates ruled out by reading the code: one matched number is enough
  (`listed.iter().any`), numbers need not start at 1, `Nguồn:` is a
  recognised heading (`is_sources_heading`), and `[unverified, <text>]`
  is recognised as a marker (prefix match).
- Origin: decision e0b43ca2 (2026-12-01) scoped the marker to its own
  line so that one marker does not switch the whole check off. Contract
  5780ca6e states the test form. The line drop was meant for the
  uncited-text size, not for the citation numbers.

## Will do (locked)
- D1: `uncited_checked_reply_warning` reads citations from the whole
  reply. A `[n]` on a line with an `[unverified` marker counts when a
  Sources or Nguồn line lists the same number. Lines with the marker
  still drop out of the 400-character size measure. This supersedes the
  test form in contract 5780ca6e.
- Tests: a regression test feeds the two real reply texts, verbatim,
  through `uncited_checked_reply_warning` and through the Stop hook entry
  (`run_stop_transcript`). It fails on main for the reported reason
  before the fix. The existing tests for the marker scope stay green.

## Out of scope
- The other Stop checks (`unverified_agreement_warning`,
  `citation_source_warning`).
