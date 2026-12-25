# Task: store each result in its own file

- **User goal and scope.** The team can change how results are stored, and a person who uses the task runner sees no difference. Scope: `app/ledger.py`. No command and no output changes.
- **Project, task, request version and budget.** Project `sample`, task `p01-refactor`, request version 1, one work day.
- **AC-01.** Given a task that the machine stopped, when the person resumes it, then the person can observe exactly one result, as before.
- **AC-02.** When a task was interrupted, the system must end it after the resume, as before, and must not leave it in the state `running`.
- **Journeys, test data and how to read the result.** The existing journey `journeys/resume.sh` runs with no change. It uses a new store and reads the result and the state after the resume. This task adds no new journey, because no behavior changes.
- **Contract to check.** Not applicable. The existing journey covers the affected behavior.
- **People.** Implementer: `coder-1`. Verifier: `verifier-1`, who does not write the code. Approver: not necessary, because no behavior changes.
- **Necessary evidence.** For each AC, a run of the existing journey on the exact commit, in a clean checkout. The sample project has no CI job, so the plan names none.
- **Off switch, metric, alert, owner and recovery.** Off: go back to the previous build. Metric: tasks with a number of results other than one. Alert: one such task. Owner: the sample owner. Recovery: go back to the previous build. Results that the new build stored are not read by the old build, so the owner copies them by hand.
- **Result.** As Done / Proof / Left / Where.
