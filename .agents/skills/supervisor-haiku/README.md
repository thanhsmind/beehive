# Supervisor Haiku proof
This harness proves that a Haiku session follows the supervisor playbook with
no other context (CONTEXT D10 of supervisor-small-model).

For each scenario, `run.sh` makes an empty git sandbox. The sandbox holds only
`.bee/playbooks/supervisor.md` and a fake `waggledance` first on PATH. The
fake logs each call and prints canned output. No real waggledance is called.

- Scenario A: a new request. Haiku must run `state` before `dispatch` and
  write a task file from the playbook template.
- Scenario B: an ask answer. Haiku must send `task <corr> reply --text`,
  then read the board, and must not dispatch.

Run: `bash .bee/verify/supervisor-haiku/run.sh`. Exit 0 is PASS, 1 is FAIL,
2 is SKIP (no `claude` on PATH). The run calls the paid Haiku model.
