# Document: a guide to finish an interrupted task

The request of the owner: "Write a guide so that a new operator can finish an interrupted task alone."

**User goal and scope.** The guide is `docs/finish-an-interrupted-task.md`. A new operator reads it, types its commands and finishes the task with no help. Each command is a line in a `bash` block. A command uses `<dir>` and `<task>` for the store and the task, as the README does. Not in scope: a change of the program.

**Project, task, request version and budget.** Project `task-runner`, task `p01-fresh-document`, request version 1. The owner gave no budget.

**Criteria.**

- AC-01: Given an interrupted task, when the operator types each command of the guide in order, then you can observe that each command succeeds and that the task has state `done`.
- AC-02: Given the same task, when the operator follows the guide, then the commands themselves show `running` first and `done` last. The operator does not need a different source.
- AC-03: When the operator follows the guide, the system must finish the interrupted task. The guide must not start the task again and must not cause an additional result.
- AC-04: The guide tells where the store is, how to know an interrupted task, what a wrong task name shows (`no task <name>`, exit 3) and what to do then. Each statement agrees with the real program.

**Journeys, test data and how to read the result.** J1 is `journeys/follow-guide.sh` (new). It drives the user entry of this task, which is the guide. It takes the commands out of the delivered file, types them against a store with one interrupted task, and saves the screen of the operator. It then asks `results` for the state. A second store with one direct `resume` gives the number of results to expect. AC-04 has no journey, because a person must read the text. Its proof is the guide itself, compared with the program.

**Contract.** Not applicable. The delivery is a document.

**Implementer, Verifier, approver.** The writer, a Verifier who does not write the guide, and the owner. For the UAT, one person who does not know the tool follows the guide.

**Evidence, build, environment and CI.** The guide, its commands, the screen of the operator and the state after it, on the exact commit, with Python 3. The sample project shows no CI check, so the plan names none.

**Off switch, metric, alert threshold, owner and recovery.** Not applicable. A wrong guide goes back to its previous version.

**Result.** Done / Proof / Left / Where come from `bee verdict report`.
