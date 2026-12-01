# verify-map-upkeep-5 — context

The 2026-12-01 `bee-verify-upkeep` pass over `.bee/verify/verify-app/`. The
pass was due with reason `release_since_last_run` (tag v2.125.0 is newer than
the 2026-11-29 run). Scope is the verification skill's own source tree and its
rendered runtime copies. No product code changes.

`drive --full` passed all 13 mapped features before any edit
(`.bee/tmp/drive-full.log` in the main checkout). Thirteen read-only source
digests were collected, one per feature file.

## Locked Decisions

| # | Decision | Why |
|---|---|---|
| D1 | Map corrections fix only claims proven wrong by a live drive or a cited source line, plus the feature entry contract. Omitted sub-behaviours stay out unless a recipe needs them. | Same rule as verify-map-upkeep-4 D2: the unit of rigor is the feature, not every bullet. |
| D2 | Five digest findings were rejected after a check: the second-start refusal offers `--as-lane` (live run), `doctor attest --runtime pi` emits `kind: "not_applicable"` (live run), the tracked sandbox config sets `gate_bypass` (live run), the merge `verify` field can be `"skipped"` (`verbs/worktree/phases.rs`), and the role-plan refusals carry the `gate preview:` prefix (live run). The map keeps those lines. | A wrong finding buries the real ones; the rejected ones are named so the next pass does not chase them. |
| D3 | `pi-harness-dispatch.md` gets the four H2 sections of the feature entry contract. Its evidence, settle and mid-run sections become H3 sections under `Driving it with control-bee`. | The README contract names exactly four H2 sections in order; the file had no `Sub-features` section and no `Preconditions:` line. |

## Product gaps found (reported, not fixed here)

- The herded read-only worker guard refused read-only `rg` and `Read` calls whose text held the words `finish` or `dispatch prepare`. Four source digests (cells-and-proof, feature-gates, pi-runtime, pi-hat-wave) stopped short of full coverage for that reason.
- A freshly onboarded sandbox prints `model role "design" is not configured in team.opencode of .bee/config.json` on `bee orient`.

<!-- bee:no-read-set: harness and doc upkeep; the read set is the feature map itself -->
