# Matrix N01 to N11: baseline on the present bee

Command: `bash .bee/tmp/nav/matrix/run-matrix .bee/bin/bee .bee/tmp/nav/matrix/backend <out dir> --jobs 5 --quiet`

Date: 2026-12-26. Program: bee 2.140.0, which has no `bee nav`. Exit code: 1.

| Case | Result | Parts |
|---|---|---|
| N01 | fail | 3 fail, 1 not_run |
| N02 | fail | 4 fail |
| N03 | fail | 4 fail, 1 not_run |
| N04 | fail | 7 fail |
| N05 | fail | 12 fail |
| N06 | fail | 5 fail, 1 not_run |
| N07 | fail | 6 fail |
| N08 | fail | 5 fail |
| N09 | fail | 6 fail |
| N10 | fail | 1 fail, 1 not_run |
| N11 | fail | 7 fail, 1 not_run |

## Test of the matrix itself

Command: `bash .bee/tmp/nav/matrix/standin/prove-matrix <out dir> 4`

The leader ran it again on 2026-12-26. It ended in 128 s with `0 wrong verdicts`: each deliberate fault was caught and each control on the correct stand-in was right. The stand-in is a test program, not the product.
