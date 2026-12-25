# P0-01 with a fresh agent

Worker w-bac-12 wrote this file and the four plans on 2026-12-25. Part 1 was complete before the worker opened any other file of this feature.

## Part 1: the plans from the template alone

### Files read before the plans

- `.bee/expertise/behavior-acceptance.md`
- All files of `.bee/verify/acceptance/sample/base`: `README.md`, `.gitignore`, `app/tasks.py`, `app/selftest.py` and the seven files in `journeys`
- `AGENTS.md` and the brief of the cell, which each worker reads first

The worker also saw the names, not the content, of the files in the folder `reports`. The brief has the four requests and one paragraph about the repair of bac-11. The brief also says that the lock refuses other evidence kinds.

The base folder has no `app/ledger.py`, so the program does not start from it. To try the scripts, the worker wrote toy versions of that module in a temporary folder outside the project. Each new journey passed on a correct toy build and failed on a wrong one.

### Way of proof for each task

| Task | Profile | Proof | Reason |
|---|---|---|---|
| Feature | `code` | One new journey, four `e2e` criteria | The user reads the result on the command line. One journey can show a finished, a stopped and a resumed task, and the empty store. |
| Bug | `bug` | One new journey with the regression case `bug-resume-twice`, and the existing `resume.sh`. Three `e2e` criteria | The guide asks for the same scenario on the faulty and on the fixed build. The number of results is the real effect. |
| Refactor | `code` | The existing `resume.sh`, and one new journey that compares the old and the new build. Three `e2e` criteria | The guide asks for the existing journeys. They do not use a store that an old build wrote, and there a user can lose results. They also pass when nothing changed, so AC-03 checks the files that the owner asked for. |
| Document | `docs` | One new journey that types the commands of the guide, three `e2e` criteria, and one `artifact` criterion | The request names a result: the operator finishes the task. A run can prove the commands. A person must judge the text. |

No plan uses a contract test. The condition "too many combinations to check with journeys" is false for each task. No plan uses a unit test, an integration test or coverage. `app/selftest.py` stays as it is, but it is not acceptance evidence.

### User entry of each journey

| Task | Journey | User entry |
|---|---|---|
| Feature | J1 `journeys/list.sh` | `app/tasks.py` on the command line: `start`, `resume`, `results`, `list` |
| Bug | J1 `journeys/resume-twice.sh` | `app/tasks.py` on the command line: `start --interrupt`, `resume` two times, `results` |
| Bug | J2 `journeys/resume.sh` (existing) | `app/tasks.py` on the command line: `start --interrupt`, `resume`, `results` |
| Refactor | J1 `journeys/resume.sh` (existing) | `app/tasks.py` on the command line, as above |
| Refactor | J2 `journeys/old-store.sh` | `app/tasks.py` of the old and of the new build on the command line, and the files of the store |
| Document | J1 `journeys/follow-guide.sh` | The delivered guide. The journey types its commands. |

### Where the template was not clear

1. The template does not say how the Verifier supplies the evidence of an `artifact` criterion. No command in the table takes such evidence, except perhaps `bee verdict check`.
2. The guide does not say which profile a refactor has. The worker chose `code`, because the change moves the data of the user and the owner must accept it. `maintenance` was the other choice.
3. The guide does not say what `ci` means for a project with no CI check, or what the default is when the plan has no `ci`. The plans write `"required": false`.
4. The guide does not say how a journey gets the old build for a comparison. The refactor plan keeps a copy of it in the harness.
5. The guide does not say if a journey can cover only some of the cases of its criteria, or how the runner treats a line for a case that the plan does not name.
6. The guide does not say who fixes the form of a new interface, here the name `list` and its lines. The worker fixed it in the task, because a stored expected result needs it.
7. The template asks for a budget and an off switch. The requests give none, so the tasks say that.

## Part 2: the lock and the comparison

After part 1 the worker read the rest of the feature. The four plans, tasks and journeys did not change after that.

### The lock

`bash docs/history/behavior-acceptance/reports/p01-fresh/lock-plans.sh <bee> <new folder>` makes an isolated project, locks the four plans and tries the journeys on the builds of the sample. The program was `bee 2.138.0`, sha256 `514cacaa24548da98bbc599a5d68ed3ed731c123071c9bfaffa772a8e0ad208c`, built from `a39b297f9`.

The lock refused nothing. All four plans have criteria revision 1.

| Task | Build | Decision | Run |
|---|---|---|---|
| Feature | A, which has no `list` | `rejected`, all four cases fail | `run-20261225T054950126321Z-4655` |
| Bug | B, faulty | `rejected`: `bug-resume-twice` and `resume-once` show `results: 2` | `run-20261225T054950587016Z-4702` |
| Bug | A, correct | `verified`, 4 of 4 cases pass | `run-20261225T054951225337Z-4748` |
| Refactor | A, one file for all results | `rejected`: `one-file-per-result` fails, the other three pass | `run-20261225T054951866231Z-4794` |
| Refactor | C, one file for each result | `rejected`: `old-store-same-answers` fails, the other three pass | `run-20261225T054952705479Z-4865` |
| Document | A, which has no guide | `rejected`, three cases fail and AC-04 has no evidence | `run-20261225T054953546253Z-4936` |

These runs are in `.bee/tmp/bac-12-p01/project` of the worktree, on one machine. The project has no CI answer, and the plans ask for none.

No build of the sample has the `list` command, a guide, or a refactor that reads an old store. So the program verified only the bug plan. The other journeys passed on toy builds outside the runner.

### What the plans choose

Of 14 criteria, 13 are `e2e` through the command line or the guide, and one is `artifact`. None is a `contract`. The lock refuses `unit`, `integration` and `coverage`, but it cannot see if a journey is a good one. The choice is good for a different reason: each journey drives `app/tasks.py` or the delivered guide, and none imports `ledger`.

### Comparison with `reports/p01`

| Task | Older plan | Fresh plan | Difference |
|---|---|---|---|
| Feature | New journey, two criteria | New journey, four criteria | The fresh plan adds the list after a resume, and that `list` changes nothing. The older plan expects JSON, the fresh plan expects lines. The request fixes neither. |
| Bug | New journey with two resumes and the resume of an absent task | New journey with two resumes and a second task, and the existing `resume.sh` | The same scenario is the regression case. The fresh plan has no case for an absent task. The older plan has none for another task. |
| Refactor | The existing journey only, profile `maintenance` | The existing journey and a comparison with the old build, profile `code` | The older plan gave `verified` for build C. The fresh plan gives `rejected`, because C loses each finished result of an old store: `results: 1` becomes `results: 0`. The older plan also passes when nothing changed. |
| Document | No journey, two `artifact` criteria | A journey that types the commands of the guide, and one `artifact` criterion | The older plan leaves the run of the commands to a reviewer. The fresh plan lets the runner do it. |

Both sets choose behavior proof for each task and no old test level. In E04, build C is the repair of the double result, not a delivery of the refactor. Its `verified` there is correct for the criteria of E04.

### Answers to the unclear points

- **Point 1.** `bee verdict decide` cannot take evidence for an `artifact` criterion. The code of `verdict check` takes `artifact:<path>@<sha256>` from the executor `reviewer` (`evidence.rs`). The guide does not name this form. The worker read this and did not run it for a plan: the write guard refused the probe.
- **Point 5.** The contract says that an unknown case is listed in `unknown_cases` and proves nothing.
- The other points stay open. They are proposals for the guide, not faults of the program.

### Limits

One agent wrote these plans, one time. This shows that the template can lead a fresh agent to behavior proof. It does not show how often it does so.
