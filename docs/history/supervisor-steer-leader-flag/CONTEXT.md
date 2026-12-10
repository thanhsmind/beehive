# Supervisor Steer Leader Flag — Context

Owner request (2026-12-10, spec-drop sup-20261210-55a7:r2, verbatim):
"ok gửi fix lỗi luôn"

The supervisor playbook tells a NEARBY steer to run
`waggledance dispatch --project <project> --follow-up-of <its run_id> --steer`
without `--leader`. waggledance 0.5.7 refuses that command.

## Locked Decisions

- **D1.** Every steer command in `packages/bee/playbooks/supervisor.md`
  carries `--leader`: the rule block line and Part 2 step 9.
- **D2.** A test in `hooks/session_init.rs` reads the playbook source and
  fails when a `waggledance dispatch` command span or a `--steer` span
  names `--follow-up-of` without `--leader`.

## Reproduction

`waggledance dispatch --project beehive --follow-up-of run-00000000 --steer --task "repro probe"`
(waggledance 0.5.7) prints:
`error: "follow_up_of" goes only with "leader": true — it names the run whose leader takes the follow-up, never a preset or pane_id`.
The supervisor note records that the same command with `--leader` ran
(run-a0679d34631532bc).

## Read set

| Path | What it decides |
|------|-----------------|
| `packages/bee/playbooks/supervisor.md` | Lines 27 and 98 hold the two steer commands without `--leader`. |
| `packages/bee-rs/crates/bee/src/hooks/session_init.rs` | Holds the playbook text tests (line 1607). |

## Outstanding Questions

None.
