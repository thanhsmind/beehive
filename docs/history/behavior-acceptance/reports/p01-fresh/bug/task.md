# Bug: two results after two resumes

The request of the owner: "When I resume a stopped task two times, I get two results. I want one."

**User goal and scope.** A stopped task gives one result, and each more resume adds none. Not in scope: two resumes at the same moment, and the repair of double results that a store has already.

**Project, task, request version and budget.** Project `task-runner`, task `p01-fresh-bug`, request version 1. The owner gave no budget.

**Criteria.**

- AC-01: Given a stopped task, when the user resumes it two times, then you can observe state `done` and `results: 1`, and the second resume stops with exit 0.
- AC-02: Given a stopped task, when the user resumes it one time, then you can observe state `done` and `results: 1`.
- AC-03: When one task is resumed two times, the system must keep the result of a different finished task and must not remove it.

**Journeys, test data and how to read the result.** Both journeys drive the command line `app/tasks.py` with `start --interrupt`, `resume` and `results`. J1 is `journeys/resume-twice.sh` (new). Its regression case for this bug is `bug-resume-twice`. J2 is `journeys/resume.sh`, which the project has. The data is the tasks `invoice-7`, `invoice-8` and `invoice-9` in new temporary stores. The journeys read the answer of `results` after each step.

**Repeat of the bug.** Run J1 on the build that has the bug, before the fix. Keep `stopped.json`, `resumed-once.json` and `resumed-twice.json`: they show which step adds the second result. In the source, `start` adds a result before the stop and the first `resume` adds one again. So the first resume can cause the bug, not the second. AC-02 checks that.

**Contract.** Not applicable. A double result is important harm, but the states are few and two journeys show them all.

**Implementer, Verifier, approver.** The coding agent, a Verifier who does not write the code, and the owner.

**Evidence, build, environment and CI.** The failure on the old build and the pass on the fixed commit, from the same journey, with Python 3. The sample project shows no CI check, so the plan names none.

**Off switch, metric, alert threshold, owner and recovery.** Metric: tasks with more than one result. Alert threshold: one. Recovery is a return to the previous build. The release owner names the person.

**Result.** Done / Proof / Left / Where come from `bee verdict report`.
