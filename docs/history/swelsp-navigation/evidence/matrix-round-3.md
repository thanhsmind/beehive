# Matrix N01 to N11: bee nav with the search annotation

Program: commit 7e6d84936 with the real SWELSP. The leader ran it on 2026-12-26 with `run-matrix <built bee> .bee/tmp/nav/matrix/backend <out dir> --quiet --jobs 4`; it ended in 22 s with exit code 3: nothing fails, some parts did not run.

| Case | Result | Parts that pass | Parts that did not run |
|---|---|---|---|
| N01 | not_run | 3 of 4 | entry_from_old_map |
| N02 | pass | 4 of 4 |  |
| N03 | not_run | 4 of 5 | same_id_one_write |
| N04 | pass | 7 of 7 |  |
| N05 | pass | 12 of 12 |  |
| N06 | not_run | 5 of 6 | old_checks_stay |
| N07 | pass | 6 of 6 |  |
| N08 | pass | 5 of 5 |  |
| N09 | pass | 6 of 6 |  |
| N10 | not_run | 1 of 2 | live_application |
| N11 | not_run | 7 of 8 | map_is_readable |

Three parts need the feature map of v3.4, one needs the verification duties of slice 2, and one needs an application with permitted test data.
