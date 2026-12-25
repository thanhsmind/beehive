# Task: BUG-17, a resumed task creates two results

- **User goal and scope.** A person who resumes an interrupted task gets one result, not two. Scope: the resume of a task. The start of a task does not change.
- **Project, task, request version and budget.** Project `sample`, task `p01-bug`, request version 1, one work day.
- **AC-01 (BUG-17).** Given a task that the machine stopped, when the person resumes it two times, then the person can observe exactly one result.
- **AC-02.** When the person resumes a task that does not exist, the system must say so and end with exit code 3, and must not create a result.
- **Journeys, test data and how to read the result.** `journeys/bug-17.sh` repeats the bug through `app/tasks.py` with a new store. It reads the number of results with the `results` command. First it runs on the faulty build, and that failure is kept. Then the same journey runs on the fixed build.
- **Contract to check.** Not applicable. One path has the fault and the journey covers it. The case id `bug-17-one-result` stays as the regression case.
- **People.** Implementer: `coder-1`. Verifier: `verifier-1`, who does not write the code. Approver: the sample owner.
- **Necessary evidence.** For AC-01, the failed run on the faulty commit and the good run on the fixed commit. For AC-02, the good run on the fixed commit. All runs come from the registered runner in a clean checkout. The sample project has no CI job, so the plan names none.
- **Off switch, metric, alert, owner and recovery.** Off: go back to the previous build. Metric: tasks with more than one result. Alert: one such task. Owner: the sample owner. Recovery: go back to the previous build and remove the second result by hand; the build does not repair old data.
- **Result.** As Done / Proof / Left / Where.
