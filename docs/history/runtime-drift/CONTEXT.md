# Runtime drift after 2.143.0: context

Feature: `runtime-drift`. Branch: `wt/runtime-drift`. Base: `f808b44dd` (main, equal to origin/main).

## Request

Owner, 2027-01-01, verbatim:

«Đưa supply_chain vào hooks/combined.rs (pre-tool) để Claude và Codex có cùng lớp bảo vệ; chạy lại regen để đồng bộ .codex/agents/*.toml; sửa 2 đường dẫn cứng skills/bee-swarming/references/execute.md (resolve theo runtime/repo) và review.md → expertise/review.md; sửa 2 flag lỗi trong worker-details.md và spawn-proof.md.
3. Làm mỏng worker-cell.md: Nén phần "Check limits" xuống còn 5–6 gạch đầu dòng ngắn gọn và bổ sung ví dụ đầy đủ cho bee mailbox reflect trong AGENTS.md để tránh agent dính 1 lượt refusal oan khi đóng phiên.»

The order also says: show with fake input that is never executed that both entry points deny and allow alike, repeat no gate and lose no deny; check flags and reflect against the CLI and its validator; send no real mailbox entry; check path resolution in a checkout and in an installed runtime; keep the limits and the Hat rules; run regen and show that a second run changes nothing; no overtest and no heavy fake repo; hats run one round at most. No merge, push or release.

## Decisions the owner locked

- **D1 One guard on both runtimes.** The Claude `pre-tool` entry runs the supply-chain guard on the same input as the Codex `supply-chain` entry, with the same verdict. No guard runs two times in one entry and no refusal is lost.
- **D2 Generated files come from regen.** `.codex/agents/*.toml` and every other copy are written by `bee dev regen`, never by hand. A second run changes nothing. No program writes the TOML files today, so regen gets that step.
- **D3 Paths resolve.** The worker prompt names an `execute.md` that exists for that runtime and repository. The reviewer prompt names `expertise/review.md` in the bee source checkout and `.bee/expertise/review.md` in an installed project.
- **D4 Flags are real.** Each `bee` example in `worker-details.md` and `spawn-proof.md` agrees with the parser. `git worktree remove --force` in `spawn-proof.md` was a valid flag but a dangerous one.
- **D5 Check limits is short.** Five or six bullets of about one short sentence, 100 to 140 words for the whole section, with the core limits: no overtest, proof, the stop, the mandatory exceptions. The detail stays in `behavior-acceptance.md`.
- **D6 Reflect example.** `AGENTS.md` shows a complete `bee mailbox reflect` call that the validator accepts at the first try, for a session that made a mistake and for one that made none.

## Facts found

- `bee dev regen` has three steps and none writes `.codex/agents/*.toml` (`devtools/mod.rs`, `repo-local-guardrails.md`). Five of the six files differ from `packages/bee/agents/*.md.tmpl`; only `bee-guard` is equal.
- The Claude plugin manifest runs `supply-chain` too. Only the settings that onboarding writes lack it. A project with the plugin and the settings runs each guard two times today, and the supply-chain guard joins that case. The verdict is the same.
- A snapshot also stays when a different guard refuses the call or when the command fails, because Claude then sends `PostToolUseFailure`. The Codex entry has the same limit. `.bee/cache` is not tracked by git.
- `combined.rs` lists write-guard, model-guard, worker-guard and activity. The Codex manifest also runs `supply-chain` on `Bash`, before and after the tool.
- Before the tool, the guard writes a hash snapshot to `.bee/cache/supply-chain-snapshot-<id>.json`. Only the run after the tool reads and removes it.
- `onboard/hooks_wiring.rs` renders the Claude settings. It holds a second list of names, for a program that does not know `pre-tool`, and a third shape with separate entries.
- `supply_chain::run` prints by itself. The other parts return a `Reply`.
- `join` in `combined.rs` keeps exit code 2 and joins each stderr. It joins `additionalContext` with a line break.
- `worker-cell.md` orders `skills/bee-swarming/references/execute.md`. An installed project has the skill under `.claude/skills` or `.agents/skills`, or only in a plugin or the hub. `PLANNING_SKILL_DIRS` in `orient.rs` and `SKILL_ROOT_PREFIXES` in `control_loop.rs` are the patterns that exist.
- `reviewer.md` says "follow review.md". `.bee/expertise/review.md` exists in the checkout and in an installed project; `expertise/review.md` exists only in the checkout.
- `tests/fixtures/skill_command_refs_allow.txt` holds `worker-details.md :: bee finish --report`. The registry gives `--report` and `--deviation` to `bee cells finish` only.
- Every `bee` and `herdr` flag in `spawn-proof.md` exists (herdr 0.9.5). The one flag that is wrong is `git worktree remove --force` in the teardown: the machine rule forbids it, and it hides unsaved work. A fresh registered worktree has a clean `git status`, so the plain command works.
- `read_reflection` in `verbs/mailbox.rs` needs `--wrong`, `--better` and `--fix-at` (architecture, check, doctrine, none). `--no-mistakes` stands alone. The close door clears a cell only when `--cell` names it.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---|---|---|
| docs/knowledge/areas/hook-runtime/supply-chain-hook.md | unverified | What the guard decides |
| docs/knowledge/areas/hook-runtime/catalog-projections-and-activation.md | suspect | B14, the joined entry |
| docs/knowledge/areas/rust-runtime/prompt-files-and-learned-context.md | suspect | How a prompt template is filled |

### Code

| Path | What it decides |
|---|---|
| packages/bee-rs/crates/bee/src/hooks/combined.rs | The joined entry |
| packages/bee-rs/crates/bee/src/hooks/supply_chain/mod.rs | The guard |
| packages/bee-rs/crates/bee/src/onboard/hooks_wiring.rs | The Claude settings |
| packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs | Fills the worker prompt |
| packages/bee/prompts/worker-cell.md | The worker prompt |
| packages/bee/AGENTS.block.md | Source of the AGENTS block |

## Pass criteria

1. The same payload gives the same verdict through `bee hook pre-tool` and `bee hook supply-chain`: deny for a pinned package with a `MAL-` advisory, allow for a clean one, silence for a command that installs nothing.
2. When two guards refuse, both reasons are in the output and the exit code is 2.
3. A worker prompt names an `execute.md` path that opens, for claude and codex, in the checkout and in an installed project. When the skill is only in a plugin or the hub, the prompt says how to load it and to go on from the prompt when it does not open.
4. The two flags are right, and the allowlist line for `worker-details.md` is gone.
5. `Check limits` has at most six bullets and each old limit has a home in them.
6. The reflect example passes the validator as printed.
7. Regen makes the six TOML files equal to their templates, and a second regen changes no file.

## Open questions

None for the owner. The guard after the tool belongs to D1, because without it each install leaves one snapshot file behind.
