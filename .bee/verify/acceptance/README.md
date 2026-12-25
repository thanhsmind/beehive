# Acceptance journeys for bee verdict

These journeys prove E01 to E06, P0-03, P0-04 and P0-05 of `docs/history/behavior-acceptance/PRD.md` on one exact build of bee. The Verifier wrote them from the PRD and `CONTEXT.md` before the code existed (D12). Nobody read the implementation to write them.

    bash .bee/verify/acceptance/run-journeys --build --out <dir>
    bash .bee/verify/acceptance/run-journeys --bee <binary> --old-bee <binary> --out <dir> --only E03,E04

- `--build` builds the program from the checkout that holds this script. It never takes an installed program.
- `--old-bee` names a program with the four known defects. Without it, P04 builds one from commit 54f807260.
- Exit 0 means that each case you asked for ran and matched. Exit 1 means that a case differs or did not run. Exit 2 is a usage error or a failed setup.

## What is not real here

- **CI is a fake.** A small `gh` program comes first on PATH and prints a list of runs that the journey wrote. No case asks GitHub. The journeys prove what bee decides from a CI answer. They do not prove that GitHub gives that answer.
- The user is the script. When a case needs a user approval, the script runs `bee gate` with the default actor.
- The alarm of P05 is a rule in `journeys/cases.py`: a verified verdict on a build where a user sees a wrong result. Bee has no alarm verb.
- P05 makes its wrong verdict with a weak journey, `blind.sh`. This is a deliberate fault of the plan and is not in the figures.
- The P04 replay on the old program uses a second small project, because the old program must onboard its own.

## Files

| Path | Use |
|---|---|
| `run-journeys`, `lib.sh` | the options, the build, the sandbox, the fake `gh` |
| `journeys/expected.json` | each expected result as a literal value; change it only when the PRD or the contract changes |
| `journeys/cases.py` | what each case does and what it reads |
| `journeys/figures.py` | the figures for the labelled builds |
| `sample/` | the task runner that a user drives; builds A and C give one result, B and J give two |
| `sample/check_sample.py` | proves the sample itself, with no bee |

In one run the project, the commits and the store are real. A case uses `verdict plan lock`, `submit`, `run`, `decide`, `check`, `show`, `report`, `revoke` and `worktree merge`. The setup also uses `onboard`, `config set`, `test`, `gate`, `state start-feature` and `worktree new`.

## Output

Each run makes a new folder `<dir>/run-<time>-<pid>`, and `<dir>/latest` names it. The script deletes nothing.

- `cases.jsonl`: one line for each case with `case`, `expected`, `actual`, `pass`, `evidence`, and `did_not_run` when a case stopped.
- `cases/<case>/transcript.txt`: each command with its output and exit code.
- `figures.json`: written on each run, but measured only when all cases are asked for.

When `BEE_ACCEPTANCE_RESULTS` is set, the script is itself a journey of `acceptance-plan.json`: it appends one result line for each case that ran. A case that did not run gets no line, so bee reads it as `not_run`, not as a fault.

## How to read the figures

- Labelled builds: A and C are good, B and J are faulty. One more run of A has a test service that does not answer. It counts as an environment error and is in neither rate.
- Old policy: a green `bee test` record and green CI, judged by `verdict check` with no plan. The self-test of the sample does not test a resume, on purpose. So the old rate shows this kind of gap only, and is not a rate for real projects.
- With two builds in each denominator, a rate is a check, not a statistic. For the same reason p95 is the largest value.
- The time is the time of the machine from submit to verdict on a very small sample.

## Where the contract leaves room

The journeys accept each of these, because the contract does not fix them:

- An evidence path may be relative to the project, to the run folder or to its `evidence` folder. The file must exist and its sha256 must match.
- The headings of the report may be Markdown headings or bold words.
- The text about a result of another build must contain the words `not count`, which are the words of the contract.

## The red run before the code

2026-12-25, bee 2.138.0, on the base commit 508a72df0, with `run-journeys --bee .bee/bin/bee --out <dir>`. Exit code 1.

    run-journeys: missing verb: bee verdict plan lock
    run-journeys: missing verb: bee verdict submit
    run-journeys: missing verb: bee verdict run
    run-journeys: missing verb: bee verdict decide
    run-journeys: missing verb: bee verdict report
    run-journeys: missing verb: bee verdict revoke
    FAIL E01
         did not run: the program has no verb bee verdict plan lock, bee verdict submit, bee verdict run, bee verdict decide, bee verdict report, bee verdict revoke
    (the same for E02, E03, E04, E05, E06, P03, P04 and P05)
    0 of 9 cases pass; 0 not asked for

This red run stops before the first case, so it does not test the cases. The Verifier tested them on a stand-in program that follows the text of the contract. It is not in this repository and proves nothing about bee. On it all nine cases passed, and each of nine seeded faults failed the cases it should fail: a run of any build counts, zero cases pass, an old event replaces the verdict, a plan changes with no approver, the build brings its own journey, a worker names itself, a file passes as proof, the policy stays on when it is off, and a withdrawn verdict stays valid.

## The green run on the code

2026-12-25, on commit 8869b6574, with `run-journeys --build --out <dir>`. Exit code 0, 9 of 9 cases pass. No journey and no expected value was changed. The results, the figures and what did not run are in `docs/history/behavior-acceptance/reports/e01-e06.md`.
