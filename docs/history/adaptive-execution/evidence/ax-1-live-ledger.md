# ax-1 live run, 2027-01-01

One real Paseo worker, started with the program built from wt/adaptive-execution at b39de9bbf (task: reply ALIVE, role read, model haiku).

Rows of `.bee/wave-ledger.jsonl` of the control root, by wave id, as `started_at` and the outcome of each worker:

- job-1798804988900-3606-1 (released 2.144.0 program): 2027-01-01T12:03:10 [None]
- job-1798805016292-4366-1 (released 2.144.0 program): 2027-01-01T12:03:37 [None]
- job-1798804988900-3606-1 (released 2.144.0 program): 2027-01-01T12:06:57 [None]
- job-1798805570434-6138-1 (worktree program (with the fix)): 2027-01-01T12:12:51 [None]
- job-1798805570434-6138-1 (worktree program (with the fix)): 2027-01-01T12:12:51 ['done']

The run of the worktree program has the open row and then a row with `done`. The runs of the released program have open rows only.
