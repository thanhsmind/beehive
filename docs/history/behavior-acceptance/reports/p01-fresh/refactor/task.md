# Refactor: one file for each result

The request of the owner: "Store each result in its own file. Nobody who uses the tool may see a difference."

**User goal and scope.** Each result is in its own file in the store. All commands give the same answers, errors and exit codes as before, also on a store that the old build wrote. Not in scope: a new command and a repair of the resume behavior.

**Project, task, request version and budget.** Project `task-runner`, task `p01-fresh-refactor`, request version 1. The owner gave no budget.

**Criteria.**

- AC-01: Given a stopped task, when the user resumes it, then you can observe state `done` and `results: 1`, as before.
- AC-02: Given a store that the old build wrote, when the user runs the same commands with the new build, then you can observe the same answers, errors and exit codes. The system must not lose an old result.
- AC-03: Given one finished task, when a second task finishes, then you can observe one more result file in the store, and the first result file does not change.

**Journeys, test data and how to read the result.** Both journeys drive the command line `app/tasks.py`. J1 is `journeys/resume.sh`, which the project has, with no change. J2 is `journeys/old-store.sh` (new). It writes two equal stores with the old build. It then gives the same five commands to the old build and to the new build and compares all that a user sees. It also lists the files of a new store after one result and after two results. There is no journey for a class or a function.

**Before the lock.** Copy the folder `app` of the build before the change to `journeys/old-app`. J2 needs this copy as the old build. The plan names it in `harness`, so the runner keeps it. J1 must pass on the old build. If it fails there, the bug of the double result is still open: repair it first.

**Contract.** Not applicable. A lost result is important harm, but two journeys show the few states. A contract test on the storage format would check the inside of the program.

**Implementer, Verifier, approver.** The coding agent, a Verifier who does not write the code, and the owner.

**Evidence, build, environment and CI.** The answers of both builds and the two file lists, on the exact commit, with Python 3. The sample project shows no CI check, so the plan names none.

**Off switch, metric, alert threshold, owner and recovery.** Alert: one task that loses its result after the change. A return to the old build does not read results that the new build wrote. The release owner needs a tested recovery for the data before the release.

**Result.** Done / Proof / Left / Where come from `bee verdict report`.
