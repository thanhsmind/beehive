# Matrix N01 to N11: bee nav after the second round of snav-2

Program: commit 20eeae8a5 with the real SWELSP. The leader ran it on 2026-12-26 with `run-matrix <built bee> .bee/tmp/nav/matrix/backend <out dir> --quiet --jobs 4`; it ended in 31 s.

The run before it, on commit 30bf973ca, failed in N02, N03, N04, N05, N06, N07, N08, N09 and N11.

| Case | Result | Parts that pass | Parts that do not pass |
|---|---|---|---|
| N01 | not_run | 3 of 4 | entry_from_old_map not_run |
| N02 | pass | 4 of 4 |  |
| N03 | not_run | 4 of 5 | same_id_one_write not_run |
| N04 | pass | 7 of 7 |  |
| N05 | pass | 12 of 12 |  |
| N06 | not_run | 5 of 6 | old_checks_stay not_run |
| N07 | fail | 1 of 6 | context_names_symbol fail, shell_result_is_equal fail, no_wrong_symbol fail, limits fail, silent_when_it_must fail |
| N08 | pass | 5 of 5 |  |
| N09 | pass | 6 of 6 |  |
| N10 | not_run | 1 of 2 | live_application not_run |
| N11 | fail | 6 of 8 | task_with_off fail, map_is_readable not_run |

N07 and the part task_with_off of N11 need the hook nav-annotate of cell snav-3. The parts with `not_run` need the map of v3.4 or a permitted application.
