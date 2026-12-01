# Pi harness dispatch

On Pi, a leader in an approved swarming phase on lane `small`, `standard` or
`high-risk` cannot write source. bee's write guard refuses the write, and the
stage tool set removes `edit` and `write` and adds `bee_dispatch`,
`bee_advisor`, and `bee_steer`. The leader starts a worker with one `bee_dispatch` call. The
worker's result comes back to the session through the result drain.

## Sub-features

- `pi-leader-tool-set` narrows the leader's tools in an approved swarming phase on lane `small`, `standard` or `high-risk`: no `edit` or `write`, plus `bee_dispatch`, `bee_advisor` and `bee_steer`.
- `pi-leader-write-lock` refuses a leader write through `bee hook write-guard` (exit 2, `bee Pi leader lock`).
- `pi-tools-reopen` gives the leader all tools and lets it write until the stage changes (`/bee-tools-reopen`).
- `pi-harness-workflow-off` turns the whole mechanism off with config `pi_harness_workflow: false`.
- `pi-bee-dispatch` starts a worker with one `bee_dispatch` call and returns the result through the drain.
- `pi-settle-obligations` gives the leader one extra turn when bee work is still owed at settle.
- `pi-bee-steer` relays mid-run text to a running job with `bee_steer` (`bee herding steer`).

## How to get to it (user POV)

- Open a Pi session in a feature worktree whose feature is in phase `swarming`,
  with the execution gate approved and a route lane of `small`, `standard` or `high-risk`.
- Ask the leader to get an open cell done. Its tool list has `bee_dispatch`
  and no `edit` or `write`.
- Escape hatch: `/bee-tools-reopen` gives the leader all tools and lets it
  write until the stage changes. Config `pi_harness_workflow: false` turns
  the whole mechanism off.

## Driving it with control-bee

Preconditions:

- `control-bee build`, `launch`. `launch` already links `.bee/bin/bee` to the
  candidate binary, so there is nothing to vendor.
- In the sandbox: start a feature at `planning`, set route lane `small`, write
  `docs/history/<f>/plan.md` with a one-cell packet, `gate --preview`,
  `gate --name context`, `gate --merge`, `cells add`, set phase `swarming`,
  `worktree new`.
- Register a session first with `hook session-init`, and put its `session_id` in
  every hook payload below: without the id of a registered session the stage
  reads `idle` and the intake gate answers instead.
- Probe the hooks from the worktree: `bee hook stage-tools` returns
  `allowed_tools` without `edit`/`write` and with `bee_dispatch` and `bee_steer`; a
  `bee hook write-guard` Write with `"bee_runtime":"pi"` exits 2 with
  `bee Pi leader lock: writing "<file>" is refused`.
- Drive a Pi leader in RPC mode with cwd = the worktree and ask it to get the
  cell done. Drive from a session rooted in main or the sandbox; the
  worker-outward guard refuses `pi` from a feature-worktree session.

### Evidence (run 20261002-153242-3268921, 2026-10-02, Pi 1.0.0, leader deepseek/deepseek-flash)

Evidence dir: `/home/thanhsmind/.local/state/bee-verify/evidence/20261002-153242-3268921/`
(`rpc-events.jsonl`, `drive-summary.txt`).

- Hook probe: `allowed_tools` = read, bash, find, grep, ls, powershell,
  codemode, tool_search, bee_dispatch, bee_advisor, bee_steer. The write-guard probe was
  refused with the bee_dispatch hint (exit 2).
- The leader called `bee_dispatch {"kind":"cell","cell":"greet-1","worker":"greet-worker-1"}`
  and got `Worker started (job job-1790930000557-3270322-1)` at once.
- About 60 s later the drain delivered the worker result into the session.
  The worker wrote `hello.txt` (`hi`), committed `759201f` and capped the
  cell. The leader read the report and recorded a leader check.
- The leader wrote no source itself.

The first run (20261002-151421-3214679, before the p1u-5/p1u-6 fixes) found
three defects: the belt dropped the hook's notice sentences, narrowing removed
non-bee tools, and the leader set carried `verdict`. All three are fixed.

### Settle obligations (slice 3)

When a Pi leader tries to stop with bee work still owed, it gets one extra
turn. bee's `session-close` hook decides what is owed (`obligations_only`
payload) and returns each item once; the belt's `agent_before_settle`
handler shows the notice and asks Pi for one continuation. `/bee-obligation-skip
<key>` dismisses an item. The older agent_settled nudge does not fire for the
same settle.

Drive it: a sandbox feature with a claimed, uncapped cell (kind `cap`), or a
`high-risk` mode feature in `planning` with a gate preview and no advisor_ref
(kind `advisor`). Delete `.bee/runtime/settle-obligations.json` after any
probe of the hook, because a probe marks the item served.

#### Evidence (2026-10-02, Pi 1.0.0, leader deepseek/deepseek-flash)

- **Cap, run 20261002-181622-3758076** (evidence
  `/home/thanhsmind/.local/state/bee-verify/evidence/20261002-181622-3758076/`, `drive-cap.txt`, `rpc-cap.jsonl`):
  after "ready" the notice `bee: work is still owed: cell demo-1 is claimed but
  not capped. One extra turn starts now to cap it.` fired; in the extra turn the
  leader found the work undone, called `bee_dispatch`, the worker wrote and
  capped the cell. A second prompt settled with no repeat.
- **Advisor, run 20261002-184508-3853826** (evidence
  `/home/thanhsmind/.local/state/bee-verify/evidence/20261002-184508-3853826/`, `drive-advisor.txt`, `rpc-advisor.jsonl`):
  the planning tool set was `read, bash, bee_advisor`; the notice named
  `5 runs, one bee_advisor call each: hat-facts-gaps, hat-risks, hat-value,
  hat-alternatives, hat-user-impact`; the leader called `bee_advisor` five
  times and read the reports. It did not approve the gate. A second prompt
  settled with no repeat.
- The first advisor run (20261002-182003-3768157, before the p1u-5 rework)
  had only `read, bash` in planning; the leader started the seats through
  bash and recorded the advisor_ref itself.

### Mid-run input (slice 4)

- `bee herding steer <job-id> --text "<text>"` writes `steer-<n>.json` into a
  running job's mailbox (temp file + rename) only for a job whose transport is
  not `paseo`; a paseo job is steered through the paseo daemon and no file is
  written. A Pi worker's belt reads it at
  its next turn boundary and delivers it once as a steer that starts with
  `Steer from your leader (relayed mid-run; context only, the cell and its
  gates are unchanged):`, then renames the file to `.delivered`. On Pi the
  leader reaches it through the `bee_steer` tool. A refused steer carries one of
  `job_not_found`, `cell_capped`, `result_already_written`,
  `mailbox_read_failed`, `paseo_steer_unsupported`, `paseo_steer_failed`,
  `json_serialize_failed`, `write_steer_failed` or `rename_steer_failed`.
- Text the user types while the leader is busy (steer or follow-up) passes
  through unchanged; bee records it when it matches a scope phrase
  (`pi_scope_words`), and owes one log-or-ask turn at the next settle.

#### Evidence (run 20261002-201522-52484, 2026-10-02, Pi 1.0.0, deepseek/deepseek-flash)

Evidence dir: `/home/thanhsmind/.local/state/bee-verify/evidence/20261002-201522-52484/`
(`steer-run.txt`, `drive-scope.txt`, `rpc-scope.jsonl`).

- **Steer reaches a running worker.** A no-pane Pi worker on a small cell
  (cwd = the feature worktree) was told to sleep 45 s first. At 16 s,
  `bee herding steer` printed `herding: steered job … (steer #1)`. The
  worker's report quotes the steer and declines it, because it tried to
  change locked D1 and the prefix says the cell and its gates are unchanged.
  The file became `steer-1.json.delivered`.
- **A worktree worker records its verdict.** The same worker wrote
  `result-1.json` in the main checkout's mailbox (the old "No job mailbox
  directory found" bug).
- **A late steer is refused.** After the result: `job … already has a result
  for round 1 — cannot steer`.
- **A typed scope change gets one forced turn.** The follow-up `Instead of
  that, also add a goodbye.txt file to the demo plan.` was recorded; at settle
  the notice `bee: typed input reads as a scope change to an approved plan.
  One extra turn starts now to log it or ask the user.` fired once. Before
  that, the model's own `bee cells add` for `demo-2` was refused (not in the
  approved packet). Gates were not changed by the model.

## Gotchas

- In the scope run the small model answered the forced turn with an empty
  message: it neither logged a decision nor asked the user. Filed as a
  backlog finding.
- A steer gives context only. A steer that contradicts a locked decision is
  declined by the worker, by design.

- In the advisor run on the fixed build, the leader stopped before
  `bee state advisor-ref record`; the obligation fires once per plan, so it was
  not pushed again. Filed as a backlog finding.

- The small model still ran `dispatch prepare` through bash once before it
  called `bee_dispatch`. The tool call is what started the worker.
- A worker whose cwd is a feature worktree cannot record `verdict` ("No job
  mailbox directory found"); the drain still delivers the result. Filed as a
  backlog finding.
- A leader write was never attempted by the model in the live run; the refusal
  is proven by the hook probe above.
