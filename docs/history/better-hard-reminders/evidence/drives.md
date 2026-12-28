# Drives of the candidate: raw output

Candidate: `85edcb753283b8632a4a19d3d3e763308fe3587e`, base `38dda9ff1`. Date: 2026-12-28. Cell: bhr-7.
The program of this checkout ran in one throwaway onboarded repo below `.bee/tmp/bhr-7-drive`. `<T>` is that folder.
Each `.env` file there holds a dummy value. Each hook got a JSON payload on stdin. The transcripts are written by hand.

## Affected tests

```
Finished `wt-cbca5473` profile [optimized] target(s) in 0.02s
     Running `/mnt/data/omarchy/ai-cache/cargo-target/srv__ai-workspaces__goglbe__beehive__.claude__worktrees__better-hard-reminders/wt-cbca5473/bee test --affected --base main`
scope: full — 2 command(s) for 64 changed file(s) since 38dda9ff1bce55826c13654edfa3eba8bbd9c9d3
full suite because a shared path changed: .bee/config.json
✓ PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" bash scripts/own-profile.sh cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings (0.1s)
✓ PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" bash scripts/own-profile.sh cargo test --release --no-fail-fast --manifest-path packages/bee-rs/Cargo.toml (23.5s)
next: green (record: .bee/logs/test-results.json) — back to what you were doing
[bee] test 23747ms
exit=0
```

## Not driven

- A real `claude -p` session. The guard of the worker pane answered: "bee worker-guard denied this shell command: `claude` is not allowed for a Paseo worker. FIX: stop and report blocked; the leader does this step."
- The cap door. It needs an approved gate, and the guard answered: "bee worker-guard denied this shell command: `bee gate` is not allowed for a Paseo worker. FIX: stop and report blocked; the leader does this step."
- The merge with a changed `.bee/config.json`. The source of the worker guard refuses `bee worktree merge` too, so no run was tried.
- The real send of the memory-note command. It would send a message to a live leader. A stub printed the arguments in its place.

## Deny rules that the onboarding wrote

```
Read(**/.env)
Read(**/.env.local)
Read(**/.env.*.local)
Read(**/.env.development)
Read(**/.env.production)
Read(**/.env.staging)
Read(**/.env.test)
Read(**/*.pem)
Read(**/*.p12)
Read(**/*.key)
Read(**/id_rsa*)
```

## D3 comment guard

### ts-comment

Expected: refused, page fresh.md in the fix

```
$  bee hook write-guard <<< {"hook_event_name": "PreToolUse", "session_id": "s1", "cwd": "<T>/repo", "tool_name": "Edit", "tool_input": {"file_path": "<T>/repo/src/fresh.ts", "old_string": "  const text = input.trim();", "new_string": "  // trim the input first\n  const text = input.trim();"}}
exit 2
stdout: 
stderr: bee comment guard denied this write: src/fresh.ts:2 adds a comment line ("// trim the input first").
FIX: write the same code without it; put the why in docs/knowledge/areas/state/fresh.md or run bee decisions log.
```

### ts-comment-no-page

Expected: refused, no page named

```
$  bee hook write-guard <<< {"hook_event_name": "PreToolUse", "session_id": "s1", "cwd": "<T>/repo", "tool_name": "Edit", "tool_input": {"file_path": "<T>/repo/src/nopage.ts", "old_string": "  const text = input.trim();", "new_string": "  // trim the input first\n  const text = input.trim();"}}
exit 2
stdout: 
stderr: bee comment guard denied this write: src/nopage.ts:2 adds a comment line ("// trim the input first").
FIX: write the same code without it; put the why in a docs/knowledge page that names this file or run bee decisions log.
```

### ts-eslint-directive

Expected: silent

```
$  bee hook write-guard <<< {"hook_event_name": "PreToolUse", "session_id": "s1", "cwd": "<T>/repo", "tool_name": "Edit", "tool_input": {"file_path": "<T>/repo/src/fresh.ts", "old_string": "  const text = input.trim();", "new_string": "  // eslint-disable-next-line no-console\n  const text = input.trim();"}}
exit 0
stdout: 
stderr: 
```

### ts-expect-error

Expected: silent

```
$  bee hook write-guard <<< {"hook_event_name": "PreToolUse", "session_id": "s1", "cwd": "<T>/repo", "tool_name": "Edit", "tool_input": {"file_path": "<T>/repo/src/fresh.ts", "old_string": "  const text = input.trim();", "new_string": "  // @ts-expect-error old types\n  const text = input.trim();"}}
exit 0
stdout: 
stderr: 
```

### ts-no-comment

Expected: silent

```
$  bee hook write-guard <<< {"hook_event_name": "PreToolUse", "session_id": "s1", "cwd": "<T>/repo", "tool_name": "Edit", "tool_input": {"file_path": "<T>/repo/src/fresh.ts", "old_string": "  const text = input.trim();", "new_string": "  const more = 1;\n  const text = input.trim();"}}
exit 0
stdout: 
stderr: 
```

### heredoc-comment

Expected: refused

```
$  bee hook write-guard <<< {"hook_event_name": "PreToolUse", "session_id": "s1", "cwd": "<T>/repo", "tool_name": "Bash", "tool_input": {"command": "cat > src/new.ts <<'EOF'\n// a new comment\nexport const a = 1;\nEOF"}}
exit 2
stdout: 
stderr: bee comment guard denied this write: src/new.ts:1 adds a comment line ("// a new comment").
FIX: write the same code without it; put the why in a docs/knowledge page that names this file or run bee decisions log.
```

### py-comment-write

Expected: refused

```
$  bee hook write-guard <<< {"hook_event_name": "PreToolUse", "session_id": "s1", "cwd": "<T>/repo", "tool_name": "Write", "tool_input": {"file_path": "<T>/repo/tools/x.py", "content": "# why this is here\nprint(1)\n"}}
exit 2
stdout: 
stderr: bee comment guard denied this write: tools/x.py:1 adds a comment line ("# why this is here").
FIX: write the same code without it; put the why in a docs/knowledge page that names this file or run bee decisions log.
```

### herded-worker-comment

Expected: refused under BEE_HERDING_WORKER=1

```
$ BEE_HERDING_WORKER=1 bee hook write-guard <<< {"hook_event_name": "PreToolUse", "session_id": "s1", "cwd": "<T>/repo", "tool_name": "Edit", "tool_input": {"file_path": "<T>/repo/src/fresh.ts", "old_string": "  const text = input.trim();", "new_string": "  // trim the input first\n  const text = input.trim();"}}
exit 2
stdout: 
stderr: bee comment guard denied this write: src/fresh.ts:2 adds a comment line ("// trim the input first").
FIX: write the same code without it; put the why in docs/knowledge/areas/state/fresh.md or run bee decisions log.
```

### herded-worker-plain

Expected: silent under BEE_HERDING_WORKER=1

```
$ BEE_HERDING_WORKER=1 bee hook write-guard <<< {"hook_event_name": "PreToolUse", "session_id": "s1", "cwd": "<T>/repo", "tool_name": "Edit", "tool_input": {"file_path": "<T>/repo/src/fresh.ts", "old_string": "  const text = input.trim();", "new_string": "  const more = 1;\n  const text = input.trim();"}}
exit 0
stdout: 
stderr: 
```

## D5 knowledge reminder

### named-part-changed

Expected: names state.md and readStateBrief

```
$  bee hook write-guard <<< {"hook_event_name": "PreToolUse", "session_id": "kb1", "cwd": "<T>/repo", "tool_name": "Read", "tool_input": {"file_path": "<T>/repo/src/state.ts"}}
exit 0
stdout: {"hookSpecificOutput":{"hookEventName":"PreToolUse","additionalContext":"bee: state.ts is explained in docs/knowledge/areas/state/state.md (verified 2026-12-28). Since then it changed in: readStateBrief. Check these against the code; the rest of the page holds."},"systemMessage":"bee: state.ts is explained in docs/knowledge/areas/state/state.md (verified 2026-12-28). Since then it changed in: readStateBrief. Check these against the code; the rest of the page holds."}
stderr: 
```

### second-read

Expected: silent

```
$  bee hook write-guard <<< {"hook_event_name": "PreToolUse", "session_id": "kb1", "cwd": "<T>/repo", "tool_name": "Read", "tool_input": {"file_path": "<T>/repo/src/state.ts"}}
exit 0
stdout: 
stderr: 
```

### second-read-with-cat

Expected: silent

```
$  bee hook write-guard <<< {"hook_event_name": "PreToolUse", "session_id": "kb1", "cwd": "<T>/repo", "tool_name": "Bash", "tool_input": {"command": "cat src/state.ts"}}
exit 0
stdout: 
stderr: 
```

### middle-state

Expected: names moved.md, no name changed

```
$  bee hook write-guard <<< {"hook_event_name": "PreToolUse", "session_id": "kb1", "cwd": "<T>/repo", "tool_name": "Read", "tool_input": {"file_path": "<T>/repo/src/moved.ts"}}
exit 0
stdout: {"hookSpecificOutput":{"hookEventName":"PreToolUse","additionalContext":"bee: moved.ts is explained in docs/knowledge/areas/state/moved.md (verified 2026-12-28). Since then the file changed, but no name of the page did. Check the page against the code."},"systemMessage":"bee: moved.ts is explained in docs/knowledge/areas/state/moved.md (verified 2026-12-28). Since then the file changed, but no name of the page did. Check the page against the code."}
stderr: 
```

### unchanged

Expected: names fresh.md, up to date

```
$  bee hook write-guard <<< {"hook_event_name": "PreToolUse", "session_id": "kb1", "cwd": "<T>/repo", "tool_name": "Bash", "tool_input": {"command": "cat src/fresh.ts"}}
exit 0
stdout: {"hookSpecificOutput":{"hookEventName":"PreToolUse","additionalContext":"bee: fresh.ts is explained in docs/knowledge/areas/state/fresh.md (verified 2026-12-28). The page is up to date for this file."},"systemMessage":"bee: fresh.ts is explained in docs/knowledge/areas/state/fresh.md (verified 2026-12-28). The page is up to date for this file."}
stderr: 
```

### no-page

Expected: silent

```
$  bee hook write-guard <<< {"hook_event_name": "PreToolUse", "session_id": "kb1", "cwd": "<T>/repo", "tool_name": "Read", "tool_input": {"file_path": "<T>/repo/src/nopage.ts"}}
exit 0
stdout: 
stderr: 
```

### new-session

Expected: reminds again in a new session

```
$  bee hook write-guard <<< {"hook_event_name": "PreToolUse", "session_id": "kb2", "cwd": "<T>/repo", "tool_name": "Read", "tool_input": {"file_path": "<T>/repo/src/state.ts"}}
exit 0
stdout: {"hookSpecificOutput":{"hookEventName":"PreToolUse","additionalContext":"bee: state.ts is explained in docs/knowledge/areas/state/state.md (verified 2026-12-28). Since then it changed in: readStateBrief. Check these against the code; the rest of the page holds."},"systemMessage":"bee: state.ts is explained in docs/knowledge/areas/state/state.md (verified 2026-12-28). Since then it changed in: readStateBrief. Check these against the code; the rest of the page holds."}
stderr: 
```

## D7 read guard

### leader-900-lines

Expected: refused with an outline, limit 400

```
$  bee hook write-guard <<< {"hook_event_name": "PreToolUse", "session_id": "r1", "cwd": "<T>/repo", "tool_name": "Read", "tool_input": {"file_path": "<T>/repo/src/long.ts"}}
exit 2
stdout: 
stderr: bee read guard: "<T>/repo/src/long.ts" is 928 lines (leader_read_max_lines: 400) and this read has no range.
1 export function section0(input: number): number {
33 export function section1(input: number): number {
65 export function section2(input: number): number {
97 export function section3(input: number): number {
129 export function section4(input: number): number {
161 export function section5(input: number): number {
225 export function section7(input: number): number {
257 export function section8(input: number): number {
289 export function section9(input: number): number {
321 export function section10(input: number): number {
353 export function section11(input: number): number {
385 export function section12(input: number): number {
449 export function section14(input: number): number {
481 export function section15(input: number): number {
513 export function section16(input: number): number {
545 export function section17(input: number): number {
577 export function section18(input: number): number {
609 export function section19(input: number): number {
673 export function section21(input: number): number {
705 export function section22(input: number): number {
737 export function section23(input: number): number {
769 export function section24(input: number): number {
801 export function section25(input: number): number {
833 export function section26(input: number): number {
897 export function section28(input: number): number {
(4 more entries left out)
FIX: Read with offset and limit, for example Read "<T>/repo/src/long.ts" offset=897 limit=32
```

### leader-with-range

Expected: silent

```
$  bee hook write-guard <<< {"hook_event_name": "PreToolUse", "session_id": "r1", "cwd": "<T>/repo", "tool_name": "Read", "tool_input": {"file_path": "<T>/repo/src/long.ts", "offset": 1, "limit": 60}}
exit 0
stdout: 
stderr: 
```

### leader-cat

Expected: refused with an outline

```
$  bee hook write-guard <<< {"hook_event_name": "PreToolUse", "session_id": "r1", "cwd": "<T>/repo", "tool_name": "Bash", "tool_input": {"command": "cat src/long.ts"}}
exit 2
stdout: 
stderr: bee read guard: "<T>/repo/src/long.ts" is 928 lines (leader_read_max_lines: 400) and this read has no range.
1 export function section0(input: number): number {
33 export function section1(input: number): number {
65 export function section2(input: number): number {
97 export function section3(input: number): number {
129 export function section4(input: number): number {
161 export function section5(input: number): number {
225 export function section7(input: number): number {
257 export function section8(input: number): number {
289 export function section9(input: number): number {
321 export function section10(input: number): number {
353 export function section11(input: number): number {
385 export function section12(input: number): number {
449 export function section14(input: number): number {
481 export function section15(input: number): number {
513 export function section16(input: number): number {
545 export function section17(input: number): number {
577 export function section18(input: number): number {
609 export function section19(input: number): number {
673 export function section21(input: number): number {
705 export function section22(input: number): number {
737 export function section23(input: number): number {
769 export function section24(input: number): number {
801 export function section25(input: number): number {
833 export function section26(input: number): number {
897 export function section28(input: number): number {
(4 more entries left out)
FIX: Read with offset and limit, for example Read "<T>/repo/src/long.ts" offset=897 limit=32
```

### leader-short-file

Expected: silent

```
$  bee hook write-guard <<< {"hook_event_name": "PreToolUse", "session_id": "r1", "cwd": "<T>/repo", "tool_name": "Read", "tool_input": {"file_path": "<T>/repo/src/nopage.ts"}}
exit 0
stdout: 
stderr: 
```

### worker-900-lines

Expected: refused, limit 800

```
$ PASEO_AGENT_ID=drive-agent bee hook write-guard <<< {"hook_event_name": "PreToolUse", "session_id": "r2", "cwd": "<T>/repo", "tool_name": "Read", "tool_input": {"file_path": "<T>/repo/src/long.ts"}}
exit 2
stdout: 
stderr: bee read guard: "<T>/repo/src/long.ts" is 928 lines (guards.max_read_lines: 800) and this read has no range.
1 export function section0(input: number): number {
33 export function section1(input: number): number {
65 export function section2(input: number): number {
97 export function section3(input: number): number {
129 export function section4(input: number): number {
161 export function section5(input: number): number {
225 export function section7(input: number): number {
257 export function section8(input: number): number {
289 export function section9(input: number): number {
321 export function section10(input: number): number {
353 export function section11(input: number): number {
385 export function section12(input: number): number {
449 export function section14(input: number): number {
481 export function section15(input: number): number {
513 export function section16(input: number): number {
545 export function section17(input: number): number {
577 export function section18(input: number): number {
609 export function section19(input: number): number {
673 export function section21(input: number): number {
705 export function section22(input: number): number {
737 export function section23(input: number): number {
769 export function section24(input: number): number {
801 export function section25(input: number): number {
833 export function section26(input: number): number {
897 export function section28(input: number): number {
(4 more entries left out)
FIX: Read with offset and limit, for example Read "<T>/repo/src/long.ts" offset=897 limit=32
```

### worker-outside-repo

Expected: silent

```
$ PASEO_AGENT_ID=drive-agent bee hook write-guard <<< {"hook_event_name": "PreToolUse", "session_id": "r2", "cwd": "<T>/repo", "tool_name": "Read", "tool_input": {"file_path": "/tmp/bhr-7-outside.CVAR/big.txt"}}
exit 0
stdout: 
stderr: 
```

### secret-long-file

Expected: privacy refusal, no line of the file

```
$  bee hook write-guard <<< {"hook_event_name": "PreToolUse", "session_id": "r1", "cwd": "<T>/repo", "tool_name": "Read", "tool_input": {"file_path": "<T>/repo/.env.local"}}
exit 2
stdout: 
stderr: bee privacy guard: "<T>/repo/.env.local" looks like a secret/credential file. Ask the user before reading it.
@@BEE_PRIVACY@@{"file":"<T>/repo/.env.local","question":"\"<T>/repo/.env.local\" looks like a secret/credential file. Ask the user before reading it."}@@END@@
```

## D10 privacy guard (hook, not the deny rule)

### cat-env

Expected: what the hook alone does

```
$  bee hook write-guard <<< {"hook_event_name": "PreToolUse", "session_id": "p1", "cwd": "<T>/repo", "tool_name": "Bash", "tool_input": {"command": "cat .env"}}
exit 0
stdout: 
stderr: 
```

### read-env

Expected: refused

```
$  bee hook write-guard <<< {"hook_event_name": "PreToolUse", "session_id": "p1", "cwd": "<T>/repo", "tool_name": "Read", "tool_input": {"file_path": "<T>/repo/.env"}}
exit 2
stdout: 
stderr: bee privacy guard: ".env" looks like a secret/credential file. Ask the user before reading it.
@@BEE_PRIVACY@@{"file":".env","question":"\".env\" looks like a secret/credential file. Ask the user before reading it."}@@END@@
```

### read-env-example

Expected: silent

```
$  bee hook write-guard <<< {"hook_event_name": "PreToolUse", "session_id": "p1", "cwd": "<T>/repo", "tool_name": "Read", "tool_input": {"file_path": "<T>/repo/.env.example"}}
exit 2
stdout: 
stderr: bee privacy guard: ".env.example" looks like a secret/credential file. Ask the user before reading it.
@@BEE_PRIVACY@@{"file":".env.example","question":"\".env.example\" looks like a secret/credential file. Ask the user before reading it."}@@END@@
```

## Memory note rule

### note-no-home

Expected: refused with a full command

```
$  bee hook write-guard <<< {"hook_event_name": "PreToolUse", "session_id": "m1", "cwd": "<T>/repo", "tool_name": "Write", "tool_input": {"file_path": "<T>/home/.claude/projects/<project>/memory/rule.md", "content": "The owner's rule: don't restart it; run `make x` first.\n"}}
exit 2
stdout: 
stderr: bee memory guard denied this write: <T>/home/.claude/projects/<project>/memory/rule.md is a memory note with no Home: line. Every memory note holds only a pointer with a Home: line naming where the rule lives; a rule about how agents work does not live in private memory.
FIX: send the rule to the beehive leader:
waggledance dispatch --project beehive --leader --request-id note-3efbc8ea --task 'The owner'\''s rule: don'\''t restart it; run `make x` first.'
A rule for this project only goes in this project's LEADER.md through the bee chain instead.
Then keep only this pointer in the note:
Home: <where>
```

### note-with-home

Expected: silent

```
$  bee hook write-guard <<< {"hook_event_name": "PreToolUse", "session_id": "m1", "cwd": "<T>/repo", "tool_name": "Write", "tool_input": {"file_path": "<T>/home/.claude/projects/<project>/memory/rule.md", "content": "Home: LEADER.md of beehive\n"}}
exit 0
stdout: 
stderr: 
```

## D8 stop checks

### no-evidence

Expected: blocked, uncited

```
$  bee hook session-close <<< {"hook_event_name": "Stop", "session_id": "st-no-evidence", "cwd": "<T>/repo", "stop_hook_active": false, "transcript_path": "<T>/home/.claude/projects/<project>/st-no-evidence.jsonl"}
exit 0
stdout: {"decision":"block","reason":"bee: fix these findings from this turn.\n- this reply reports checked results from tool calls but shows no evidence — rule agents-verify-before-agreeing: name a `path:line` or a command that ran beside each checked fact, or mark it [unverified].\nReply with only the fix; the human already has the answer, so do not repeat it."}
stderr: 
```

### path-line-evidence

Expected: silent

```
$  bee hook session-close <<< {"hook_event_name": "Stop", "session_id": "st-path-line-evidence", "cwd": "<T>/repo", "stop_hook_active": false, "transcript_path": "<T>/home/.claude/projects/<project>/st-path-line-evidence.jsonl"}
exit 0
stdout: 
stderr: 
```

### command-evidence

Expected: silent

```
$  bee hook session-close <<< {"hook_event_name": "Stop", "session_id": "st-command-evidence", "cwd": "<T>/repo", "stop_hook_active": false, "transcript_path": "<T>/home/.claude/projects/<project>/st-command-evidence.jsonl"}
exit 0
stdout: 
stderr: 
```

### missing-file

Expected: blocked, file not found

```
$  bee hook session-close <<< {"hook_event_name": "Stop", "session_id": "st-missing-file", "cwd": "<T>/repo", "stop_hook_active": false, "transcript_path": "<T>/home/.claude/projects/<project>/st-missing-file.jsonl"}
exit 0
stdout: {"decision":"block","reason":"bee: fix these findings from this turn.\n- src/gone.ts:3: file not found — rule agents-verify-before-agreeing: give the path from the repo root of a file that exists, or mark the claim [unverified].\nReply with only the fix; the human already has the answer, so do not repeat it."}
stderr: 
```

### line-past-end

Expected: blocked, past end

```
$  bee hook session-close <<< {"hook_event_name": "Stop", "session_id": "st-line-past-end", "cwd": "<T>/repo", "stop_hook_active": false, "transcript_path": "<T>/home/.claude/projects/<project>/st-line-past-end.jsonl"}
exit 0
stdout: {"decision":"block","reason":"bee: fix these findings from this turn.\n- this reply reports checked results from tool calls but shows no evidence — rule agents-verify-before-agreeing: name a `path:line` or a command that ran beside each checked fact, or mark it [unverified].\n- src/state.ts:900: line 900 past end (file has 15 lines) — rule agents-verify-before-agreeing: cite a line that is in the file, or mark the claim [unverified].\nReply with only the fix; the human already has the answer, so do not repeat it."}
stderr: 
```

### command-not-run

Expected: blocked, command not run

```
$  bee hook session-close <<< {"hook_event_name": "Stop", "session_id": "st-command-not-run", "cwd": "<T>/repo", "stop_hook_active": false, "transcript_path": "<T>/home/.claude/projects/<project>/st-command-not-run.jsonl"}
exit 0
stdout: {"decision":"block","reason":"bee: fix these findings from this turn.\n- [1] npm test: command not run — rule agents-verify-before-agreeing: run the command, or cite one that ran, or mark the claim [unverified].\nReply with only the fix; the human already has the answer, so do not repeat it."}
stderr: 
```

### bare-name-in-prose

Expected: silent

```
$  bee hook session-close <<< {"hook_event_name": "Stop", "session_id": "st-bare-name-in-prose", "cwd": "<T>/repo", "stop_hook_active": false, "transcript_path": "<T>/home/.claude/projects/<project>/st-bare-name-in-prose.jsonl"}
exit 0
stdout: 
stderr: 
```

### bare-name-in-backticks

Expected: silent

```
$  bee hook session-close <<< {"hook_event_name": "Stop", "session_id": "st-bare-name-in-backticks", "cwd": "<T>/repo", "stop_hook_active": false, "transcript_path": "<T>/home/.claude/projects/<project>/st-bare-name-in-backticks.jsonl"}
exit 0
stdout: 
stderr: 
```

### agreement-alone

Expected: blocked, agreement

```
$  bee hook session-close <<< {"hook_event_name": "Stop", "session_id": "st-agreement-alone", "cwd": "<T>/repo", "stop_hook_active": false, "transcript_path": "<T>/home/.claude/projects/<project>/st-agreement-alone.jsonl"}
exit 0
stdout: {"decision":"block","reason":"bee: fix these findings from this turn.\n- this reply agrees with a proposal but shows no evidence — rule agents-verify-before-agreeing: check the key assumption, then name the `path:line` or the command that ran, or say \"checking first\".\nReply with only the fix; the human already has the answer, so do not repeat it."}
stderr: 
```

### agreement-with-evidence

Expected: silent

```
$  bee hook session-close <<< {"hook_event_name": "Stop", "session_id": "st-agreement-with-evidence", "cwd": "<T>/repo", "stop_hook_active": false, "transcript_path": "<T>/home/.claude/projects/<project>/st-agreement-with-evidence.jsonl"}
exit 0
stdout: 
stderr: 
```

### several-findings

Expected: one message with all findings

```
$  bee hook session-close <<< {"hook_event_name": "Stop", "session_id": "st-several-findings", "cwd": "<T>/repo", "stop_hook_active": false, "transcript_path": "<T>/home/.claude/projects/<project>/st-several-findings.jsonl"}
exit 0
stdout: {"decision":"block","reason":"bee: fix these findings from this turn.\n- this reply agrees with a proposal but shows no evidence — rule agents-verify-before-agreeing: check the key assumption, then name the `path:line` or the command that ran, or say \"checking first\".\n- this reply reports checked results from tool calls but shows no evidence — rule agents-verify-before-agreeing: name a `path:line` or a command that ran beside each checked fact, or mark it [unverified].\n- src/gone.ts:3: file not found — rule agents-verify-before-agreeing: give the path from the repo root of a file that exists, or mark the claim [unverified].\n- src/state.ts:900: line 900 past end (file has 15 lines) — rule agents-verify-before-agreeing: cite a line that is in the file, or mark the claim [unverified].\n- the reply asks the owner to open a new session. The owner never opens sessions; write the handoff with bee state handoff write and continue in this session.\nReply with only the fix; the human already has the answer, so do not repeat it."}
stderr: 
```

## D9 mark line

### below-mark

Expected: no mark line

```
$  bee hook prompt-context <<< {"hook_event_name": "UserPromptSubmit", "session_id": "hb1", "cwd": "<T>/repo", "prompt": "go on", "transcript_path": "<T>/home/.claude/projects/<project>/hb1.jsonl"}
exit 0
stdout: bee: phase=idle
next: Invoke bee-hive.
stderr: 
```

### first-past-mark

Expected: mark line

```
$  bee hook prompt-context <<< {"hook_event_name": "UserPromptSubmit", "session_id": "hb1", "cwd": "<T>/repo", "prompt": "go on", "transcript_path": "<T>/home/.claude/projects/<project>/hb1.jsonl"}
exit 0
stdout: context 400k tokens (mark 120k): hand off at the next clean stop (a capped cell or a merged worktree), then continue in this session. Run `.bee/bin/bee state handoff write --kind pause --next-action "<next step>"`; it fills the rest from state. Only you can give --next-action, --gotchas, --ruled-out and --standing-orders.
stderr: 
```

### second-past-mark

Expected: no mark line

```
$  bee hook prompt-context <<< {"hook_event_name": "UserPromptSubmit", "session_id": "hb1", "cwd": "<T>/repo", "prompt": "go on", "transcript_path": "<T>/home/.claude/projects/<project>/hb1.jsonl"}
exit 0
stdout: 
stderr: 
```

### 20k-later

Expected: mark line again

```
$  bee hook prompt-context <<< {"hook_event_name": "UserPromptSubmit", "session_id": "hb1", "cwd": "<T>/repo", "prompt": "go on", "transcript_path": "<T>/home/.claude/projects/<project>/hb1.jsonl"}
exit 0
stdout: context 421k tokens (mark 120k): hand off at the next clean stop (a capped cell or a merged worktree), then continue in this session. Run `.bee/bin/bee state handoff write --kind pause --next-action "<next step>"`; it fills the rest from state. Only you can give --next-action, --gotchas, --ruled-out and --standing-orders.
stderr: 
```


## Grades of `bee knowledge check`

One page has an unchanged file, one has a changed named part, and one has another changed line.

```
WARN [stale_anchor] areas/state/moved.md: anchor(s) src/moved.ts changed after verified_commit 74b5c21 — if the concept still holds run `bee knowledge confirm --id state-moved`, otherwise edit it
WARN [stale_anchor] areas/state/state.md: anchor(s) src/state.ts (names: readStateBrief) changed after verified_commit 74b5c21 — if the concept still holds run `bee knowledge confirm --id state-state`, otherwise edit it
freshness: 1 confirmed, 1 suspect, 1 moved, 0 orphan, 0 unverified
```

## Handoff with only `--kind pause` and `--next-action`

```
{
  "id": "wf-9f267a25-0001",
  "workflow_id": "wf-9f267a25",
  "target_role": null,
  "status": "open",
  "written_at": "2026-12-28T02:38:48.858Z",
  "next_action": "Finish demo-1",
  "feature": "demo",
  "phase": "exploring",
  "mode": "small",
  "kind": "pause",
  "tree": "branch main, 7da2fc0, 0 changed file(s)",
  "key_files": [
    "docs/history/demo/CONTEXT.md",
    "docs/history/demo/plan.md"
  ],
  "from_session": null,
  "seq": 1,
  "filled": [
    "feature",
    "phase",
    "mode",
    "tree",
    "key-files"
  ],
  "still_empty": [
    "gotchas",
    "ruled-out",
    "standing-orders"
  ]
}
[bee] state handoff write 26ms
```

## Memory-note command as printed, with a stub `waggledance`

```
$ waggledance dispatch --project beehive --leader --request-id note-3efbc8ea --task 'The owner'\''s rule: don'\''t restart it; run `make x` first.'
[dispatch]
[--project]
[beehive]
[--leader]
[--request-id]
[note-3efbc8ea]
[--task]
[The owner's rule: don't restart it; run `make x` first.]
```

## Comparison with the program of main, and the weak spots

### prose comment `// global state is kept here`: candidate

```
$ BEE_HERDING_WORKER=1 bee hook write-guard <<< {"hook_event_name": "PreToolUse", "session_id": "x9", "cwd": "<T>/repo", "tool_name": "Edit", "tool_input": {"file_path": "<T>/repo/src/fresh.ts", "old_string": "  const text = input.trim();", "new_string": "  // global state is kept here\n  const text = input.trim();"}}
exit 0
stdout: 
stderr: 
```

### prose comment `// the state is kept here`: candidate

```
$ BEE_HERDING_WORKER=1 bee hook write-guard <<< {"hook_event_name": "PreToolUse", "session_id": "x9", "cwd": "<T>/repo", "tool_name": "Edit", "tool_input": {"file_path": "<T>/repo/src/fresh.ts", "old_string": "  const text = input.trim();", "new_string": "  // the state is kept here\n  const text = input.trim();"}}
exit 2
stdout: 
stderr: bee comment guard denied this write: src/fresh.ts:2 adds a comment line ("// the state is kept here").
FIX: write the same code without it; put the why in docs/knowledge/areas/state/fresh.md or run bee decisions log.
```

### a new comment in a clone of this repo at the candidate: candidate

```
$ BEE_HERDING_WORKER=1 bee hook write-guard <<< {"hook_event_name": "PreToolUse", "session_id": "x9", "cwd": "<T>/clone", "tool_name": "Edit", "tool_input": {"file_path": "<T>/clone/packages/bee-rs/crates/bee/src/comments.rs", "old_string": "const CRATE_ROOT: &str = \"packages/bee-rs/crates/\";", "new_string": "// a new comment\nconst CRATE_ROOT: &str = \"packages/bee-rs/crates/\";"}}
exit 2
stdout: 
stderr: bee comment guard denied this write: packages/bee-rs/crates/bee/src/comments.rs:32 adds a comment line ("// a new comment").
FIX: write the same code without it; put the why in docs/knowledge/areas/hook-runtime/write-guard-request-shapes.md or run bee decisions log.
```

### Read of .env.example: program of main

```
$  bee hook write-guard <<< {"hook_event_name": "PreToolUse", "session_id": "x9", "cwd": "<T>/repo", "tool_name": "Read", "tool_input": {"file_path": "<T>/repo/.env.example"}}
exit 2
stdout: 
stderr: bee privacy guard: ".env.example" looks like a secret/credential file. Ask the user before reading it.
@@BEE_PRIVACY@@{"file":".env.example","question":"\".env.example\" looks like a secret/credential file. Ask the user before reading it."}@@END@@
```

### Read of .env.example: candidate

```
$  bee hook write-guard <<< {"hook_event_name": "PreToolUse", "session_id": "x9", "cwd": "<T>/repo", "tool_name": "Read", "tool_input": {"file_path": "<T>/repo/.env.example"}}
exit 2
stdout: 
stderr: bee privacy guard: ".env.example" looks like a secret/credential file. Ask the user before reading it.
@@BEE_PRIVACY@@{"file":".env.example","question":"\".env.example\" looks like a secret/credential file. Ask the user before reading it."}@@END@@
```

### cat .env: program of main

```
$  bee hook write-guard <<< {"hook_event_name": "PreToolUse", "session_id": "x9", "cwd": "<T>/repo", "tool_name": "Bash", "tool_input": {"command": "cat .env"}}
exit 0
stdout: 
stderr: 
```

### cat .env: candidate

```
$  bee hook write-guard <<< {"hook_event_name": "PreToolUse", "session_id": "x9", "cwd": "<T>/repo", "tool_name": "Bash", "tool_input": {"command": "cat .env"}}
exit 0
stdout: 
stderr: 
```

### leader_read_max_lines 850, cat of a 928-line file: program of main

```
$  bee hook write-guard <<< {"hook_event_name": "PreToolUse", "session_id": "x9", "cwd": "<T>/repo", "tool_name": "Bash", "tool_input": {"command": "cat src/long.ts"}}
exit 2
stdout: 
stderr: bee leader read guard: "<T>/repo/src/long.ts" is 928 lines (leader_read_max_lines: 850) and this read has no range, so the whole content would enter the leader context and be re-read on every later call. FIX: read a range with offset and limit; or dispatch a read gather: .bee/bin/bee dispatch prepare --runtime claude --kind gather --role read --json
```

### leader_read_max_lines 850, cat of a 928-line file: candidate

```
$  bee hook write-guard <<< {"hook_event_name": "PreToolUse", "session_id": "x9", "cwd": "<T>/repo", "tool_name": "Bash", "tool_input": {"command": "cat src/long.ts"}}
exit 0
stdout: 
stderr: 
```

### leader_read_max_lines 850, Read of a 900-line file outside the repo: program of main

```
$  bee hook write-guard <<< {"hook_event_name": "PreToolUse", "session_id": "x9", "cwd": "<T>/repo", "tool_name": "Read", "tool_input": {"file_path": "/tmp/bhr-7-outside.CVAR/big.txt"}}
exit 2
stdout: 
stderr: bee leader read guard: "/tmp/bhr-7-outside.CVAR/big.txt" is 900 lines (leader_read_max_lines: 850) and this read has no range, so the whole content would enter the leader context and be re-read on every later call. FIX: read a range with offset and limit; or dispatch a read gather: .bee/bin/bee dispatch prepare --runtime claude --kind gather --role read --json
```

### leader_read_max_lines 850, Read of a 900-line file outside the repo: candidate

```
$  bee hook write-guard <<< {"hook_event_name": "PreToolUse", "session_id": "x9", "cwd": "<T>/repo", "tool_name": "Read", "tool_input": {"file_path": "/tmp/bhr-7-outside.CVAR/big.txt"}}
exit 0
stdout: 
stderr: 
```
