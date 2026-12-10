# Board Own Project — Context

Owner request (2026-12-10, spec-drop sup-20261210-55a7): a supervisor session
in a project other than waggledance must see only its own project's
requests and asks.

## Locked Decisions

- **D1.** The SessionStart `### Supervisor board` block keeps only the
  requests and asks whose `project_id` equals the board's `project_id`.
  The waggledance project is the one exception: its supervisor keeps every
  project's rows. The counts in the block count the kept rows. The filter
  runs where bee reads the board (`hooks/session_role.rs`), so each
  consumer of the board gets the scoped rows.
- **D2.** `packages/bee/playbooks/supervisor.md` tells a supervisor in any
  project other than waggledance to report only the rows of its own
  project when it reads `waggledance board`, and its examples show one
  project only.
- **D3.** The `waggledance board` CLI scope is waggledance code. The
  beehive leader sends it to the waggledance leader
  (run-45dd5c9c532a4495). bee filters on its side as well.

## Reproduction

`waggledance board --json --cwd /mnt/data/Projects/goglbe/beehive`
(waggledance 0.5.7) returns `project_id: "beehive"` with requests of
goglbe-tools and asks of agent-works, resonancecalendar,
haw-2026-imexpharm, haw2026oppo and waggledance.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/patterns/20260710-a-non-exposure-invariant-needs-a-test-on.md | unverified | The scope rule must hold on the rendered preamble, so a test checks the preamble text too. |
| docs/knowledge/areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md | suspect | It holds the supervisor-session-role contract (7a007e77) that D1 narrows. |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/hooks/session_role.rs` | Reads `waggledance board --json` and picks the session role. |
| `packages/bee-rs/crates/bee/src/hooks/session_preamble/supervisor.rs` | Renders the `### Supervisor board` block from the board rows. |
| `packages/bee/playbooks/supervisor.md` | Tells the supervisor how to read and report the board. |

## Outstanding Questions

None.
