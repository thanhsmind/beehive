# bee verification map

This directory is the maintained source for verifying the user-facing behavior of
the `bee` CLI. Read this index before driving, then use the matching feature file
as the recipe.

## Baseline preconditions

- Build the binary once: `control-bee build`. Never hardcode
  `packages/bee-rs/target/release/bee` — `CARGO_TARGET_DIR` may move it. Ask
  `control-bee bin`.
- Create a disposable sandbox: `control-bee launch`. It prints
  `$VERIFY_HOME/run/<run-id>/repo`, on branch `main`, with `.bee/bin/bee` linked
  to the built binary. `control-bee` strips every `PASEO_*` variable from the
  environment of the commands it runs, and isolates the user-global config by
  default (`BEEHIVE_CONFIG_DIR` set to an empty `<run dir>/global-config` unless
  the caller already exported `BEEHIVE_CONFIG_DIR`).
- Run `control-bee drive --fast` (six core features) or `control-bee drive --full`
  (the thirteen features that have a drive function) for the automated deploy-facing suite; both
  print one `ok` or `FAIL` line per feature and exit `0` when all pass or `1`
  when any fails.
- Set `VERIFY_HOME` to give concurrent runs separate roots. Each run already gets
  its own id, sandbox and evidence dir.
- Run `control-bee doctor` and require every line to read `ok`.
- Never drive a checkout this run did not create. `control-bee` refuses any tree
  outside `$VERIFY_HOME/run`.

## Driving conventions

- `control-bee` below is short for `bash .bee/verify/verify-app/control-bee`.
  Invoke it by that literal path, with the `bash` prefix, from the repo root:
  bee renders `0644` copies of this tree into every runtime skill home, so a
  bare path fails there with `Permission denied`. A shell variable in command
  position is refused by bee's write guard.
- Every recipe starts from a freshly launched sandbox unless it says otherwise.
- Run bee commands through `control-bee cli -- <args>`; run git and other tools
  through `control-bee sh -- <cmd>`; create files with `control-bee put <path>`.
- `bee onboard` is the exception: drive it with `control-bee host -- <binary>
  onboard --repo-root <target> ...`, because it needs cwd set to the real
  checkout. Make its target with `control-bee newrepo <name>`.
- Drive a worktree bee created by setting `VERIFY_CWD=repo--wt--<feature>` on the
  same call.
- Pass `--json` to every bee command and assert on payload keys, on `error`, and
  on `kind` — never on human wording, and never on the `[bee] <verb> Nms` timing
  line bee writes to stderr.
- Treat every command as literal. Keep quoted flag values unchanged.
- Do not hand-edit `.bee/*.json` to reach a state. Reaching it through the verbs
  is the thing being verified.

## Proof and skip reporting

- Capture the user action and the resulting state, not only the last command.
- Success proof is the `--json` payload plus a `control-bee snapshot <label>`
  showing the state bee wrote (`state.json` gates, `cells/<id>.json` status, a
  git log entry, a file on disk).
- Refusal proof is the `error` and `kind` strings **and** a non-zero `.exit`
  file. bee prints its refusal to stdout when `--json` is passed, so the exit
  code is the only half the JSON does not carry.
- Record the feature ID and the entry point used with every artifact.
- Report an unreachable path with the attempted command and the unmet
  precondition. Do not report a skipped entry point as verified through another.

## Feature entry contract

Each feature file starts with an H1 title and one paragraph describing the
user-visible behavior. It then uses exactly four H2 sections in this order.

1. `Sub-features` lists short IDs with one line for each behavior.
2. `How to get to it (user POV)` lists every user entry point.
3. `Driving it with control-bee` starts with `Preconditions:` and uses labeled
   bullets that pair each user action with an exact command and observable
   result.
4. `Gotchas` lists traps that can waste or invalidate a verification run.

Keep implementation details out of the map. Name only user paths, stable handles,
required state, commands, and observable proof. The one exception is the block
below, which names source paths.

The third section can end with one fence with the info string `json bee-map`.
`bee verify` reads it to select checks for a change: the source `paths` of the
page and, for each behavior, its `line` (text of an entry point of section 2),
`criteria`, `result`, `risk` and `checks`. A check states its `run`, its
`expect` and its declared `cost`.

Bee writes the block from the approved work: at the cap, at the merge and with
`bee verify map`. An edit by hand is the exception, for what bee cannot write,
such as a drive recipe or a gotcha. Put only expectations that you saw on the
built program into a block. After an edit, `bee verify upkeep` names each gap
that stays. A page without a block is a `no_data` gap.

## Features

- [Verify a change](./verify.md) covers `bee verify impact`, `quick`,
  `affected`, `full` and `upkeep`.
- [Read code with bee nav](./code-navigation.md) covers `bee nav`, its hint
  hook, its link to the feature map and its setup in the install command.
- [Storage limits](./storage.md) covers `bee storage`, the turn of event logs and
  the limit in `bee test`, the write guard and a session start.
- [Onboard a project](./onboard.md) covers the read-only plan, apply, idempotent
  re-run, and what lands on disk.
- [Orient and status](./orient-and-status.md) covers the two "where am I" verbs
  and the version answer that needs no repo.
- [Feature start and gates](./feature-gates.md) covers starting a feature,
  recording its route, and approving the merged and named gates.
- [Cells and the proof line](./cells-and-proof.md) covers adding, claiming and
  capping a cell, and the red-proof refusal that is bee's core promise.
- [Comment guard and ratchet](./comment-guard.md) covers the write refusal that
  stops a comment reaching a code file, the `no_code_comments` key that switches
  it on, and the baseline verb that only ever lowers a count.
- [Config layers and split-team](./config-layers.md) covers the user-global config
  layer and its precedence, the keys it may not set, `.bee/team.json` at first onboard, and
  moving an old team table with `bee config split-team` and `--drop-global`.
- [Worktree and close](./worktree-and-close.md) covers creating a feature
  worktree, merging it back, and the close doors.
- [Worker outward guard](./worker-outward-guard.md) covers the push, the GitHub
  write and the nested agent launch refused inside a linked worktree, and the
  `guards.worker_outward` key that turns them off.
- [Semantic role routing](./semantic-role-routing.md) covers plan-time role
  assignment, dispatch stage and role enforcement, structured cell rerouting,
  and release deploy authorization.
- [Codex runtime](./codex-runtime.md) covers installed hook guards, deny and
  allow paths, model-guard enforcement, read-only CLI sandbox fallback, and turn
  completion tracking.
- [Pi runtime](./pi-runtime.md) covers installed extension health, fail-closed
  doctor checks, write protection, turn completion tracking, and herding transport
  readiness.
- [Pi harness dispatch](./pi-harness-dispatch.md) (`pi-harness-dispatch`) covers a Pi leader on a cell lane that cannot write source and starts workers with `bee_dispatch`.
- [Pi hat wave](./pi-hat-wave.md) (`pi-hat-wave`) covers a live Pi leader in a
  feature worktree: it prepares hat seats, launches them detached with
  `$PI_SESSION_ID`, gets seat-named injected results, reads `report_path`, and
  records the advisor synthesis.

Runtime parity across supported runtimes (Claude, Codex, Pi, and agy) is
exercised through CLI driving recipes and the core journeys. `K1-pi-and-agy`
checks the refusals of the Pi extension and the agy adapter
(`bash .bee/verify/core/run-core --build --only K1-pi-and-agy --out <dir>`).
No automatic check drives the Pi lifecycle, the Pi gate preview, Pi proof lines
or concurrent herding allocations.

## Fixtures

`../fixtures/` holds the runnable inputs for the recipes that need an approved
plan.

- `demo-note-plan.md` is a plan with two packets: cell `demo-note-1` (verify
  `test -f NOTE.md`) and tester cell `demo-note-2` (role `test`, deps
  `demo-note-1`, verify `grep -q note NOTE.md`); `demo-note-1.json` and
  `demo-note-2.json` are the exact packets `cells add` must receive.
- `context-no-read-set.md` is a CONTEXT.md carrying the no-read-set marker.
- `role-plan-v2.md` is a `bee-plan/v2` plan with a role block carrying the code
  cell `demo-note-2` and its tester `demo-note-3`; its `roster_sha256` is
  `REPLACE_FROM_ROSTER_STALE_ERROR`.

Put the context and the plan with
`control-bee put docs/history/<f>/CONTEXT.md < .bee/verify/verify-app/fixtures/context-no-read-set.md`
and
`control-bee put docs/history/<f>/plan.md < .bee/verify/verify-app/fixtures/demo-note-plan.md`,
then `gate --preview`, then `gate --merge`. For v2, preview once, copy the
expected digest out of the `role_plan_roster_stale` error into `roster_sha256`,
and put the plan again.

## Upkeep log

- 2026-12-01, run drive-full 20261201: the feature files were audited against source and driven live; the corrections shipped in verify-map-upkeep-5.
- 2026-11-29, run `20261129-113631-2537176`: the feature files were audited
  against source and driven live; the corrections shipped in
  `verify-map-upkeep-4`.
- 2026-11-25, run `20261125-225437-3171768`: the feature files were audited
  against source and driven live; `control-bee` gained global-config isolation
  and `drive --fast|--full`; the corrections shipped in `verify-map-upkeep-3`.
- 2026-11-12, run `20261112-123209-529324`: the feature files were audited
  against source and driven live; the corrections shipped in
  `verify-map-upkeep-2`.

## Not yet mapped

Real user surfaces with no feature file yet. Bee adds a page from the work that
touches one; until then, claim no coverage of them: `decisions` (log, search, supersede), `capture` and `knowledge`,
`backlog` / `pbi`, `reservations`, `reviews`, `staging`, `dispatch prepare`,
`mailbox` (reflect and the run digests — used by the close recipe but not mapped
on its own), the `hook` handlers, and the `herding` cockpit (which needs live
agent panes — see the `bee-herdr` skill instead).
