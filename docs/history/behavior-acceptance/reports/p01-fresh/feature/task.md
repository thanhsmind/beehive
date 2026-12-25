# Feature: see all tasks with one command

The request of the owner: "I want to see all my tasks and their state with one command."

**User goal and scope.** The user runs one command and sees each task of the store with its state. The new command is `python3 app/tasks.py --store <dir> list`. It prints one line for each task: the name, a space, the state. The state is the same word that `results` prints. Not in scope: a filter, an order, a store that is not named, and a new word for a stopped task.

**Project, task, request version and budget.** Project `task-runner`, task `p01-fresh-feature`, request version 1. The owner gave no budget.

**Criteria.**

- AC-01: Given one finished task and one stopped task, when the user runs `list`, then you can observe one line for each task: `invoice-1 done` and `invoice-2 running`.
- AC-02: Given the same store, when the user resumes the stopped task and runs `list` again, then you can observe `invoice-2 done`.
- AC-03: When the user runs `list`, the system must show the tasks and must not change the state or the results of a task.
- AC-04: When the store has no task, the system must print no line, stop with exit 0 and must not print an error.

**Journeys, test data and how to read the result.** J1 is `journeys/list.sh` (new). It drives the command line `app/tasks.py` with the verbs `start`, `start --interrupt`, `resume`, `results` and `list`. The data is two tasks in a new temporary store and one empty store. The journey reads the output and the exit code of `list`, and the output of `results` before and after it.

**Contract.** Not applicable. A wrong list causes no lost data, and one journey can show all states.

**Implementer, Verifier, approver.** The coding agent, a Verifier who does not write the code, and the owner.

**Evidence, build, environment and CI.** For each criterion: the saved output of the commands on the exact commit, in the clean worktree of the runner, with Python 3. The sample project shows no CI check, so the plan names none.

**Off switch, metric, alert threshold, owner and recovery.** The command only reads. Recovery is a return to the previous build. The other items are for the release owner.

**Result.** Done / Proof / Left / Where come from `bee verdict report`.
