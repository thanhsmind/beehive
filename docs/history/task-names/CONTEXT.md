# Session names that show the task: context

Feature: `task-names`. Branch: `wt/task-names`. Base: `56e299ade`.

## Request

Owner, 2026-12-31, verbatim: «Anh muốn chỉnh lại tên leader hay worker nên thể hiện task đang làm hiện tại viết ngắn leader nên rất khó». The leader showed the name pattern below, and the owner answered «Ok».

The answer covers the work on a branch with a test. It does not cover a merge, a push or a release.

## Locked Decisions

| ID | Decision |
|---|---|
| D1 | A leader shows `<project> · <feature>`, for example `beehive · hat-once`. bee renames the session of the caller each time it starts a feature. This also covers a leader that waggledance opened, so waggledance does not change. |
| D2 | A worker with a cell shows `<cell id> · <role> · <cell title> · <tail>`. A worker with no cell shows `<seat or role> · <feature> · <tail>`. |
| D3 | The task text is cut to 40 characters. |
| D4 | A short tail from the job id keeps two runs of one cell apart. `steer_to` is always the full name, because a leader sends messages to it. |
| D5 | A name is only a label. A rename that fails, is slow or has no Paseo never stops or fails the bee command. |

## Facts found

- Paseo has `paseo agent update <id> --name <name>`. A live rename of this leader kept its three `waggledance.*` labels.
- `parse_backgrounded` in `claude_session.rs` splits a line on each `·` and keeps the third part. A name with `·` loses its end there.
- `bee lead dispatch` opens a leader with the title `leader <request id>`.
- A hat or gather run has no cell and often no seat, so its name is `bee-run-<number>`.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/bee-herding/claude-session-transport.md | suspect | It states the worker name form and steer_to |
| docs/knowledge/areas/bee-herding/the-paseo-channel.md | suspect | It states the title and the labels of a Paseo run |
| docs/knowledge/areas/bee-herding/own-project-supervisor.md | suspect | It states how bee opens a leader |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/herding/claude_session.rs` | the worker name and the parser that reads it back |
| `packages/bee-rs/crates/bee/src/herding/paseo.rs` | the title and the labels of a Paseo run |
| `packages/bee-rs/crates/bee/src/herding/run.rs` | which name each run sends and what steer_to records |
