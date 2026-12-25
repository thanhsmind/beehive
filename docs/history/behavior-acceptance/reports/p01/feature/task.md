# Task: list all tasks

- **User goal and scope.** A person who runs the task runner can see all tasks and the state of each one with one command. Scope: one new command, `list`. The other commands do not change.
- **Project, task, request version and budget.** Project `sample`, task `p01-feature`, request version 1, one work day.
- **AC-01.** Given two finished tasks and one interrupted task, when the person runs `list`, then the person can observe three rows, each with the task name and its state.
- **AC-02.** When the store holds no task, the system must show an empty list and end with exit code 0, and must not show an error.
- **Journeys, test data and how to read the result.** `journeys/list.sh` drives `app/tasks.py` as a person does, with a new store for each case. It reads the printed list after the commands end.
- **Contract to check.** Not applicable. The rules are few, so the journey can check all of them.
- **People.** Implementer: `coder-1`. Verifier: `verifier-1`, who does not write the code. Approver: the sample owner.
- **Necessary evidence.** For each AC, the printed list from the registered runner on the exact commit, in a clean checkout. The sample project has no CI job, so the plan names none.
- **Off switch, metric, alert, owner and recovery.** Off: go back to the previous build. Metric: `list` commands that end with an error. Alert: one error. Owner: the sample owner. Recovery: go back to the previous build; `list` writes no data.
- **Result.** As Done / Proof / Left / Where.
