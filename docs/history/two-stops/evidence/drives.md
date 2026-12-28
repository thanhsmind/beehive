# Two stops: drives on the candidate

Candidate: `890cc6793a863ed2a3bf954428867c2c257bd5f9`. Base: `abf14e047`. Date: 2026-12-28. Cell: ts-5. The tester did not write the code.

Verdict of round 2: `passed`. The affected tests are green, each case shows what D1 to D7 say, and findings 1 to 6 of round 1 are closed. No finding breaks a criterion of CONTEXT.md. Three limits of this proof are under "What this proof does not show".

## Where each output comes from

| Run | Candidate | Who ran it | Raw output |
|---|---|---|---|
| Affected tests, round 2 | `890cc6793` | the tester | below |
| Cases L1 to L15 | `fe7e7a088` | the leader, with the script of the tester | `.bee/tmp/ts-5/leader.out` |
| Cases L1, L5, L13, L14, L15 again | `92d2cd707` | the leader, with a script of ts-1 | `.bee/tmp/ts-1b/leader.out` |

`git diff 92d2cd707..890cc6793 -- packages/bee-rs` is empty, so the second run holds for the candidate. Between `fe7e7a088` and `92d2cd707` the files that decide the gates (`set_gate.rs`, `scope_stop.rs`, `nudges.rs`, `plan_conflicts.rs`) did not change, so the gate cases of the first run hold too. The door cases that the repair touched ran again.

## Entry points

| Entry point | Result | Evidence |
|---|---|---|
| `bee test --affected --base main` | passed | 20 of 20 commands, exit 0. No red, so there was nothing to compare with main |
| `bee gate --merge`, `--name context`, `shape`, `execution`, `review`, `uat` with `--actor auto` | passed | L1 to L7, L10 to L12 |
| `bee gate` by the owner | passed | L2 to L5 |
| `bee worktree merge` | passed | L1, L2, L9 |
| `bee close --dry-run`, door `tests` | passed | L1, L2, L5, L8, L9, L13, L14, L15 |
| Stop net | passed | P2 to P5 of round 1, L6 |
| `bee cells add`, note and warning | passed | L1, L5, L13 of the second run |

## Cases

"Run 1" is `fe7e7a088`, "run 2" is `92d2cd707`. `auto` stands for `--approved true --actor auto --reason drive`.

| Case | Command | Key line | Exit | Verdict |
|---|---|---|---|---|
| L1 small, worktree, level off (run 1) | `bee gate --merge auto` | `Gates "shape" and "execution" set to true.` `Ran: preview, cells add. Cells added: 1.` | 0 | passed, no stop |
| | `bee worktree merge` with no record | `[WORKTREE_MERGE_FULL_SUITE_MISSING] ... has no readable bee test record` | 1 | passed |
| | `bee test --affected --base main`, then `bee worktree merge` | `next: green`; `Merged worktree`; the file is on main | 0, 0 | passed, no tester |
| L1 again (run 2) | `bee gate --merge auto` | `NOTE: cell "c1" needs no tester when the feature merges from its worktree with a green bee test record` | 0 | passed, the false warning of run 1 is gone |
| | `bee close --dry-run` before and after the merge | `door tests: open — 1 capped cell(s) all carry a proof line` | 0, 0 | passed |
| L2 standard, level off (run 1) | `bee gate --name context auto`, then `--merge`, `--name shape`, `--name execution` | `GATE_SCOPE_PENDING`, four times; each gate stays `pending` | 1, 1, 1, 1 | passed |
| | `bee gate --name context` by the owner, then `bee gate --merge auto` | `Ran: preview, cells add. Cells added: 2.` `context` has the actor `user` | 0, 0 | passed: one answer, one command |
| | `bee close --dry-run` with no tester | `door tests: BLOCKING — ... no capped dependent tester or checker on the test role (a1)` | 0 | passed |
| | `bee worktree merge` | `[WORKTREE_MERGE_FULL_SUITE_MISSING]` | 1 | refused; round 1 expected `WORKTREE_MERGE_PROOF_DEBT`, but the record door speaks first |
| | `bee gate --name uat auto` | `the uat gate is never bypass-approved` | 1 | passed |
| L3 standard packet with no tester (run 1) | `bee gate --merge` by the owner | `cell "c1" has role "code" with no role "test" cell depending on it` | 1 | passed |
| | the same with a tester cell | `Cells added: 2.` `context` is approved by `user` too | 0 | passed |
| L4 high-risk, level total (run 1) | `bee gate --merge auto --bypass-level total` | `GATE_SCOPE_PENDING`; after the answer `the advisor consult is missing or stale`; after the consult `Cells added: 2.` | 1, 1, 0 | passed |
| | `bee gate --name uat auto --bypass-level total` | `the uat gate is never bypass-approved` | 1 | passed |
| L5 small with `auth`, level total (run 1) | `bee gate --merge auto` | `GATE_SCOPE_PENDING`; after the answer `Cells added: 1.` | 1, 0 | passed |
| | `bee close --dry-run` | `door tests: open` | 0 | finding 6 in run 1 |
| L5 again (run 2) | `bee close --dry-run` | `door tests: BLOCKING — ... (c1)` | 0 | passed, repaired |
| L6 small, then promoted to standard (run 1) | `bee gate --merge auto`, `bee gate --name review auto` | `GATE_SCOPE_PENDING` | 1, 1 | passed |
| | `bee hook session-close`, phase swarming | `"decision":"block"`, `GATE_SCOPE_PENDING` | 0 | passed |
| L7 mode set below the route (run 1) | `bee gate --merge auto` | `GATE_SCOPE_PENDING` | 1 | passed |
| L7b route below the mode (run 1) | `bee gate --merge auto` | `GATE_SCOPE_PENDING` | 1 | passed |
| L7c no route, mode set to small (run 1) | `bee gate --merge auto` | `Cells added: 2.` | 0 | as decided: a record with no route uses `mode`, and `gates.md` now says so |
| L8 small, no worktree (run 1) | `bee close --dry-run` | `door tests: BLOCKING — ... (c1)` | 0 | passed, the tester stays owed |
| L9 small, no `commands.test` (run 1) | `bee gate --merge auto` | gates set, `No cell was added, because the preview failed: ... no role "test" cell` | 0 | passed |
| | `bee close --dry-run`, `bee worktree merge` | `door tests: BLOCKING`; `[WORKTREE_MERGE_PROOF_DEBT]` | 0, 1 | passed, the tester stays owed |
| L10 conflict with no verdict (run 1) | `bee gate --merge auto --lane g` | `1 conflict candidate(s) still carry no verdict (D5)` and one verdict command to copy | 1 | passed |
| | the same after `plan-conflicts verdict` | `Gates "shape" and "execution" set to true.` `Cells added: 0.` | 0 | passed |
| L11 owner-first path (run 1) | `bee gate --merge auto` after the scope answer | `GATE_OWNER_FIRST`; `shape` and `execution` stay `pending` | 1 | passed |
| L12 docs lane, bad packet (run 1) | `bee gate --merge auto` | gates set, `No cell was added, because the preview failed` | 0 | passed |
| L13 small code under `.bee/` (run 1) | `bee close --dry-run`, `bee worktree merge` | `door tests: open`; merged with no test record | 0, 0 | finding 1 in run 1 |
| L13 again (run 2) | `bee close --dry-run` | `door tests: BLOCKING — ... (c1)` | 0 | passed, repaired |
| L14 small code committed on main beside a worktree (run 1) | `bee cells finish` | the setup failed: the cap looks for the commit in the worktree | 1 | no result in run 1 |
| L14 again (run 2) | `bee close --dry-run` | `door tests: BLOCKING — ... (c1)` | 0 | passed, repaired |
| L15 spike cell with code, no worktree (run 1) | `bee close --dry-run` | `door tests: open` | 0 | finding 3 in run 1 |
| L15 again (run 2) | `bee close --dry-run` | `door tests: BLOCKING — ... (c1)` | 0 | passed, repaired |

`bee close --dry-run` has exit 0 also when a door blocks. The word `BLOCKING` is the result.

## Findings of round 1, judged again

| Finding | State | Evidence |
|---|---|---|
| 1 small code whose change selects no test | closed | `merge_asks_test_record` in `full_suite.rs` asks the selection of the merge door itself; L13 |
| 2 small code committed on main beside a worktree | closed | `merge_door_holds` in `proof.rs` asks if the commit landed through `bee worktree merge`; L14 |
| 3 spike cell with code | closed | `needs_merge_door` in `proof.rs` now covers each relieved lane; L15 |
| 4 refusal text that recorded an answer of the owner | closed | `handlers_write.rs` and `gate_bookkeeping.rs` now name `--actor auto`; on standard work that command refuses until the owner answered (L2) |
| 5 page `gates.md` on a lowered lane value | closed | the page now says that a record with no route has only `mode` |
| 6 hard-gate flag on small work | closed | `feature_lanes` in `rigor_floor.rs` adds `standard` for a hard-gate flag; L5 |

The repairs do not make standard or high-risk work weaker. In `needs_tester` the feature lane and the cell lane are read before the relief, and the flag can only add `standard`. They do not stop small work that has a worktree and a green record: L1 of run 2 merges and the close door stays open after it. The new `selection` in `full_suite.rs` gives the merge door the same answer as before, by reading: with no `test_impact` map and no code path it asks for nothing, else it calls `select` as before.

No test, limit or check layer is new: the diff against main touches no file under `crates/bee/tests` and adds no `#[test]`.

## Texts of the newest ts-4 commit

No sentence breaks a criterion. `README.md`, `packages/bee/LEADER.md`, the skills and `docs/product-description/` now say two stops, the leader records `shape` and `execution`, no level skips a stop, and hard-gate work owes the tester. These agree with L2, L4, L5 and L11.

Small wording, outside the verdict:

- `docs/product-description/foundations/session.md`: "in at a level other than `off`" has one word too many.
- `docs/product-description/lifecycle/planning.md`: "a `tiny` fix is one cell and one merged question". There is no question now.

## What this proof does not show

- A standard feature with a green test record and no tester was not merged. The close door refuses it (L2), and merge uses the same pair check (L9).
- The refusal of a merge with no record ran on `fe7e7a088` only. After the repair the selection was read, not driven.
- A small cell whose files are all `.md` or under `docs/` owes no second worker, also with no worktree. On main it owed a checker. This was read, not driven: in the pane of the tester `bee cells add` refused before the gate, and the tester did not go around the gate. D1 speaks of the tester, and the rule on main already said that a docs-only cell needs no tester, so it is not a failure here.

## Raw output of round 2: affected tests

```text
    Finished `wt-b39b4c4d` profile [optimized] target(s) in 0.06s
     Running `<cargo-target>/srv__ai-workspaces__goglbe__beehive__.claude__worktrees__two-stops/wt-b39b4c4d/bee test --affected --base main`
scope: affected — 20 command(s) for 161 changed file(s) since abf14e047e62b897e1bad6767cc3463a6d1bd129
✓ PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" bash scripts/own-profile.sh cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings (0.1s)
✓ PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test agent_text_unhobbled (0.4s)
✓ PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test agents_block_render_parity (10.2s)
✓ PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test class_playbook_parity (0.5s)
✓ PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures (1.1s)
✓ PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test instruction_laws (0.1s)
✓ PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test knowledge_ratchet (2.6s)
✓ PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test pointer_integrity (0.1s)
✓ PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test principle_index_parity (0.4s)
✓ PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test repository_text_rules (8.1s)
✓ PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test route_class_parity (0.5s)
✓ PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test rule_index_parity (0.1s)
✓ PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test skill_command_refs (0.1s)
✓ PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test skill_triggers (0.6s)
✓ PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test specs_fence (0.5s)
✓ PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test test_impact_map (0.7s)
✓ PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verb_doctrine_home (0.1s)
✓ PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p fleet --test manifest_boundary (0.0s)
✓ PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- devtools::comment_baseline (12.3s)
✓ PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test integration_queue_contract (3.3s)
next: green (record: .bee/logs/test-results.json) — back to what you were doing
[bee] test 41867ms
exit=0
```

# Round 1, candidate `fe7e7a088`

The text below is the record of round 1. Its verdict was `unverified`, because the leader script had not run.

## Entry points

| Entry point | Result | Evidence |
|---|---|---|
| `bee test --affected --base main` | passed | 20 of 20 commands, exit 0, below. No red, so there was nothing to compare with main |
| `bee cells add` before the gate | passed (refused) | P1 |
| `bee cells claim` before the gate | passed (refused) | P1. Its text still sends the plan gate to the user |
| Stop net, standard, scope open | passed (silent) | P2 |
| Stop net, mode set below the route | passed (silent) | P2 |
| Stop net, small, level `full` and level off | passed (speaks, then silent) | P3 |
| Stop net and banner, small with a hard-gate flag, level `total` | passed (silent, banner names the two stops) | P4 |
| Mode lowered when the feature has no route | failed against the page `gates.md` ("lowering one value lifts nothing") | P5 |
| `bee gate`, `bee worktree merge`, `bee close` on capped cells | skipped here | cases L1 to L15 of the leader script |

## Cases that wait for the leader script

- L1 small, linked worktree, gate_bypass off: start to merge, no tester, no stop
- L2 standard, gate_bypass off: refused before the answer, one answer, one merged command, no tester at merge
- L3 standard packet with no tester; then an owner approval of --merge
- L4 high-risk, level total: scope stop, then the advisor door
- L5 small with the hard-gate flag auth, level total
- L6 small approved by auto, then promoted to standard
- L7 the mode set below the route, and the route set below the mode
- L7b mode standard, route lane small
- L7c no route, mode standard, then the mode set to small
- L8 small, no worktree: the tester pair stays owed
- L9 small, worktree, no commands.test
- L10 conflict with no verdict
- L11 owner-first path with the merged command by auto
- L12 docs lane with a preview that fails
- L13 small code under .bee/: the change selects no test
- L14 small code committed on main while a worktree is granted
- L15 spike cell with code in a small feature, no worktree

## Raw output: affected tests

```text
    Finished `wt-b39b4c4d` profile [optimized] target(s) in 0.02s
     Running `<cargo-target>/srv__ai-workspaces__goglbe__beehive__.claude__worktrees__two-stops/wt-b39b4c4d/bee test --affected --base main`
warning: CARGO_TARGET_DIR <cargo-target>/srv__ai-workspaces__goglbe__beehive__.claude__worktrees__two-stops is shared, and the wave ledger counts a live worker in <main checkout>/.claude/worktrees/better-hard-reminders; a build there can replace binaries under this suite, so a red here may be false. FIX: wait for those workers, or re-run with a private CARGO_TARGET_DIR.
scope: affected — 20 command(s) for 142 changed file(s) since abf14e047e62b897e1bad6767cc3463a6d1bd129
✓ PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" bash scripts/own-profile.sh cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings (0.1s)
✓ PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test agent_text_unhobbled (0.4s)
✓ PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test agents_block_render_parity (10.2s)
✓ PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test class_playbook_parity (0.5s)
✓ PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures (1.1s)
✓ PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test instruction_laws (0.1s)
✓ PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test knowledge_ratchet (2.6s)
✓ PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test pointer_integrity (0.1s)
✓ PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test principle_index_parity (0.4s)
✓ PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test repository_text_rules (7.9s)
✓ PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test route_class_parity (0.5s)
✓ PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test rule_index_parity (0.1s)
✓ PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test skill_command_refs (0.1s)
✓ PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test skill_triggers (0.6s)
✓ PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test specs_fence (0.5s)
✓ PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test test_impact_map (0.7s)
✓ PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verb_doctrine_home (0.1s)
✓ PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p fleet --test manifest_boundary (2.3s)
✓ PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- devtools::comment_baseline (12.3s)
✓ PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test integration_queue_contract (3.3s)
next: green (record: .bee/logs/test-results.json) — back to what you were doing
[bee] test 43813ms
exit=0
```

## Raw output: drives that need no gate

Script: `.bee/tmp/ts-5/drive.sh`, program of this checkout, throwaway onboarded repos.

```text
=== CASE P1 cells add and claim before the gate

$ bee cells add --stdin   (small)
addCells: 1 of 1 cell(s) failed validation — s1 (addCells: feature "f" is gated (phase "exploring") and its execution gate is not approved — D3: no cells before the gate. FIX: get the merged shape+execution gate approved (`bee state gate --merge --approved true`) for feature "f", then retry.). Nothing written.
exit=1

$ bee cells claim --id s1 --worker w-s1
WARNING: .bee/logs/test-results.json is missing or not a recognized test-results record — cannot know whether the base is green or red; claim proceeding.
claim: CLAIM_CELL_FAILED — claimCell: gate "execution" is not approved — cells cannot be claimed before execution is approved. Surface Gate 2 to the user ("Work shape is ready. Approve before current-work preparation?" — the merged shape+execution question) and set approved_gates.execution once approved. tiny and small work with no hard-gate flag records it with bee gate --actor auto at every gate_bypass level; standard and high-risk work needs the answer of the owner on the scope first.
exit=1


=== CASE P2 stop net, standard, gates open, level full, then the mode set below the route

$ bee hook session-close   (session a, phase planning, gate_bypass "full")
(no gate text)
exit=0

$ bee state set --mode small --owner planning
Updated state: mode=small.
exit=0

$ record: mode, route lane, gates with actor
{"mode":"small","route":"standard","flags":[]}
{"feature":"f","gates":{"context":{"state":"pending","actor":null},"shape":{"state":"pending","actor":null},"execution":{"state":"pending","actor":null},"review":{"state":"pending","actor":null},"uat":{"state":"pending","actor":null}}}
cells:

$ bee hook session-close   (session b, phase planning, gate_bypass "full")
(no gate text)
exit=0


=== CASE P3 stop net, small, gates open, level full, then off

$ bee hook session-close   (session a, phase planning, gate_bypass "full")
{"decision":"block","reason":"⚡ GATE BYPASS (full): you are stopping mid-planning with Gate 2 (shape+execution) still pending, and nothing here waits for the owner: the scope is answered or not owed — do NOT ask the human. Set the gate yourself now: bee gate --merge --approved true --actor auto --reason \"<why>\" (it writes the audit row itself); post the short \"⚡ auto-approved Gate 2 (bypass)\" line; then CONTINUE to the next phase. Do not re-emit the gate question. (If you genuinely need information only the human holds — not a rubber-stamp — ask that specific question instead; this net blocks once, then steps aside.)"}
exit=0

$ bee hook session-close   (session b, phase planning, gate_bypass false)
(no gate text)
exit=0


=== CASE P4 stop net, small route with the flag audit-security, level total

$ record: mode, route lane, gates with actor
{"mode":"small","route":"small","flags":["audit-security"]}
{"feature":"f","gates":{"context":{"state":"pending","actor":null},"shape":{"state":"pending","actor":null},"execution":{"state":"pending","actor":null},"review":{"state":"pending","actor":null},"uat":{"state":"pending","actor":null}}}
cells:

$ bee hook session-close   (session a, phase planning, gate_bypass "total")
(no gate text)
exit=0

$ bee status   (lines that match: BYPASS)
⚡⚡⚡ GATE BYPASS: TOTAL — the owner still answers one time on the scope of standard and high-risk work and gives the acceptance; tiny and small work runs with no stop. Secret-file reads and review P1 findings auto-proceed. Turn off: bee-hive bypass off
exit=0


=== CASE P5 no route: the mode alone decides, and it can be lowered

$ bee hook session-close   (session a, phase planning, gate_bypass "full")
(no gate text)
exit=0

$ bee state set --mode small --owner planning
Updated state: mode=small.
exit=0

$ bee hook session-close   (session b, phase planning, gate_bypass "full")
{"decision":"block","reason":"⚡ GATE BYPASS (full): you are stopping mid-planning with Gate 2 (shape+execution) still pending, and nothing here waits for the owner: the scope is answered or not owed — do NOT ask the human. Set the gate yourself now: bee gate --merge --approved true --actor auto --reason \"<why>\" (it writes the audit row itself); post the short \"⚡ auto-approved Gate 2 (bypass)\" line; then CONTINUE to the next phase. Do not re-emit the gate question. (If you genuinely need information only the human holds — not a rubber-stamp — ask that specific question instead; this net blocks once, then steps aside.)"}
exit=0
```
