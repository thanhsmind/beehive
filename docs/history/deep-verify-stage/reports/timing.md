# Timing of one affected run and one full run

Measured on 2026-12-24 at commit `a71d5fa21`, on the owner machine, with a build that was ready.

| Run | Command | Time |
|---|---|---|
| Affected | `bee test --affected --base dc05e19b8~1` | 11.4 s, 24 commands for 3 changed files |
| Full | `bee test` | 79.2 s |

- Both runs were red at that commit. The affected run found one of the two faults. The full run found both.
- The second fault was in a repo-wide law test that no rule named. Commit `ef265a33f` puts the two law tests in `test_impact.always`. The affected time above does not hold them.
- A run after a code change also pays for the build. This table does not hold that time.
- A change of `.bee/config.json` or of a shared path still takes the full suite.
