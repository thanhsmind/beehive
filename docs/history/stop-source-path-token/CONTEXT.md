# stop-source-path-token — CONTEXT

## Asked
Spec-drop sup-20261204-5c1a from waggledance (2026-12-04), follow-up to
stop-hook-citation-parse. The owner said: fix it and include this case in
the regression test.

- Defect: the Stop hook refused a `Sources` line written as
  `[16] \`workers/sb-proxy/src/index.ts:36-47\`: ...` with
  "cited source(s) did not check out — [16]
  workers/sb-proxy/src/index.ts:36-47\`:: file not found". The file
  exists.
- Evidence: anphabe-goglbe Claude Code session 72b7ed4f.

## Found
- `hooks/session_close/citations.rs` `find_path_token` takes the first
  whitespace word of the source line: `` `path:36-47`: ``.
- It trims the backticks at both ends, then trims `, . ; )` at the end,
  then trims backticks again. The word ends in `` `: ``. The first trim
  stops at the `:`, the second trim does not cut the `:`, so the third
  trim never reaches the closing backtick.
- `split_line_range` then sees `36-47\`:` after the last `:`, which is
  empty after the split, so it keeps the whole word as the path.
- Runtime repro: the installed `.bee/bin/bee hook session-close`, fed a
  Claude transcript with the line
  `[16] \`packages/bee-rs/crates/bee/src/hooks/session_close/citations.rs:79-90\`: find_path_token`,
  returned `{"decision":"block","reason":"... [16]
  packages/bee-rs/crates/bee/src/hooks/session_close/citations.rs:79-90\`::
  file not found"}`. The file exists in the worktree.

## Will do (locked)
- D1 (decision 53477318, tag contract:stop-source-path-token):
  `find_path_token` strips the trailing set `, . ; ) :` and the backtick
  from the first word, again and again, until the word does not change.
  `` `path:36-47`: `` gives the path and the range (36,47).
  `` `path:N`: `` gives the path and the range (N,N).
- A backticked span that holds whitespace stays a command, not a path.
- A path that does not exist still warns "file not found".
- Tests: a regression test feeds the verbatim `[16]` line shape and a bare
  `` `path:N`: `` line through `citation_source_warning`. It fails on main
  for the reported reason before the fix.

## Out of scope
- Other source line shapes, the command check, and the uncited check
  (decision dbb30e7b).
