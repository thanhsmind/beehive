---
name: supervisor-haiku
description: "Prove a small model (Haiku) follows the supervisor playbook alone, against a fake waggledance. Use when a change touches packages/bee/playbooks/supervisor.md or the AGENTS block role bullet."
---

# Live check: a Haiku supervisor follows the playbook

A supervisor session must act from `.bee/playbooks/supervisor.md` alone.
This check runs Haiku in an empty git sandbox. The sandbox holds only the
playbook and a fake `waggledance` first on PATH. The fake logs each call.
No real waggledance is called.

## What it proves

- Scenario A, a new request: Haiku runs `state` before `dispatch`, sends
  the right dispatch flags, and writes the task file from the playbook
  template (provenance line, the owner words verbatim, the EXECUTE
  contract).
- Scenario B, an ask answer: Haiku sends `task <corr> reply --text` with
  the owner answer, then reads the board, and does not dispatch.

## Run it

From the repo root of the checkout or of a worktree:

```bash
bash .bee/verify/supervisor-haiku/run.sh
```

The run needs the `claude` CLI and calls the paid Haiku model. Haiku is
not deterministic: one PASS is one sample. Run it three times after a
playbook change and record each result in `RESULTS.md`.

Exit 0: both scenarios pass. Exit 1: a scenario fails; the output names
the failed check, the logged calls and the Haiku reply. Exit 2: skip,
because `claude` is not on PATH.
