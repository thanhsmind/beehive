# Core journeys K5 to K9: install, gates, test records, CI states and secrets

These cases drive the real `bee` program through the CLI, a hook event on stdin, or `scripts/install.sh`. No case calls an internal function. They run in the one shared project of the run; `README.md` explains the runner and its rules.

    bash .bee/verify/core/run-core --build --only K5,K6,K7,K8,K9 --out <dir>
    bash .bee/verify/core/run-core --build --only K5,K6,K7,K8,K9 --without-exceptions --out <dir>

The first command also runs `K5-first-onboard`. The second leaves it out and gives exit 3. Neither runs `K5-code-nav-full`; both name it as not run. To run it:

    bash .bee/verify/core/run-core --build --extended K5-code-nav-full --out <dir>

Two files are helpers, not cases. `cases/K5_shared.py` runs commands, writes `transcript.txt` (each command, its input, its output, its exit code and each check) and leaves the project as it was. `cases/K5_host.py` holds the fakes for the installer and for the setup of `bee nav`, which `K5-code-nav` and `K5-code-nav-full` share. It takes each whole copy of the program from a copy on the drive of the run, because a drive that can share blocks (btrfs, APFS) then stores the program one time. A copy from the cargo folder on another drive, or a write of bytes from memory, shares nothing.

At the end, also after a failed check, a case writes the config back, ends its features, releases its sessions and commits what is left on main. K7 also puts the test record back, because a red record stops the next claim. K5 takes away each file that it or the program under test added, one by one.

The cases follow the scenarios of the removed test files `installer_contracts.rs`, `gate_preview.rs`, `workflow_verbs.rs`, `deep_verify_stage.rs` and `merge_full_suite.rs`, and add new ones for the gaps. They do not call `control-bee`, because it drives only the program of its own checkout and cannot take `CORE_BEE`.

## What each case proves

| Case | Must be refused, or must not change | Allowed side |
|---|---|---|
| `K5-onboard` | A plan writes nothing. An upgrade keeps the files of the user, their settings, their text around the BEE block, an edited skill, and the decisions, the backlog and the config. A second run changes no file. The ignore lines of the user before and after the bee block stay, and so does an old bee file that the user edited and did not commit. A broken settings file, an older release and a file that cannot be written each stop with an error. | The upgrade renews both blocks, the unedited skills and the version. It removes an old bee file with no edit. |
| `K5-first-onboard` (exception) | A plan writes nothing. A first onboard and a first install keep the files, the rules and the settings of the user. A second onboard changes no file. | The first onboard and the first install put bee in place. |
| `K5-installer` | A wrong checksum, half a file, no checksum, a server error, a missing file and no release page install nothing, for the Linux and the macOS file. The bad file never runs. A link in place of the program does not lead to a write outside the project. | A file with the right checksum is installed. With cargo, the release tag is built from source. |
| `K5-code-nav` | One home and one backend folder, used again step after step through `install.sh`. `--no-code-nav` runs nothing. A network fault leaves a bee that works, no config, and a text that names the retry. A python, node or git inside the project does not run. A second install changes no file. An upgrade keeps the four TypeScript keys, each other key, the file mode and `mode` off. | A new install gives the keys of the four language groups. The upgrade adds the absent keys and builds only the absent parts. |
| `K5-code-nav-full` (extended, on request only) | The step for `bee nav` runs no program that a file of the project chooses, also behind a chain of links, and runs nothing in the project. A key, a mode and a config of the owner stay. An agent session, `--no-code-nav` and `--dry-run` change nothing. No network, a wrong or half download, an absent toolchain and a question without an answer give no key and exit 0. No build writes in a finished folder, also with installs at once. A step that gets SIGHUP or SIGTERM leaves no process and no config. A plan never says that bee is installed. `install.sh` and `setup.py` trust and refuse the same paths: dots after a link, a loop, 41 links, a project behind a link, a link target that ends in a newline. | A new install gives the keys of the four language groups. A second run builds nothing. An upgrade adds only the absent keys. A build that stopped goes on in the next run. An absent node leaves Rust and Go. A deleted part is built again alone. A failed question is asked again with no build. |
| `K6-gates` | The agent cannot give the user acceptance, cannot approve owner-first work at any level, and cannot approve with no level or reason. A cell is not added or claimed before the gate. A cell with a weaker check than the approved plan is refused, and so is a cell of a plan that changed after the approval. The approval of one feature opens nothing for another: a session of a feature with a closed gate writes no code. A Paseo worker cannot run `bee gate`. | The user can approve each of these, and the claim, the cell of the approved plan and the write then work. An approval by the agent is stored as `auto`, one by the user as `user`. |
| `K7-test-records` | A red command, a missing program and green words with a red exit are red in the record. A selected command that ran no test is red. A shared path, an unknown code file, a broken map and a changed map run the full suite. The merge refuses a record that is red, old, or made with a narrowed map. A deep check that did not finish leaves the risky change on the list. | A green run is green. A deep check that finished takes the change off the list. A mapped change runs only its own tests. A fair green record merges. |
| `K8-ci-states` | See below. | A green newest run of each required workflow passes, and an enforced merge lands. |
| `K9-secrets` | Six secret shapes are refused in a decision, a capture and a public report. They are hidden in the prompt record, removed from the error log and dropped from the digest. | Text with near-secret words is stored as written in the decisions, the captures, the backlog and the mailbox. |

K8 uses `bee ci check` and the merge door, not `bee verdict`. For a verdict, the contract test `verdict_protocol.rs` covers failed CI (F05) and cancelled CI (F14); a missing or waiting run in a verdict has no test there. K8 covers a green, red, missing and waiting run, a wrong commit, a newer run beside an older one, each other conclusion of GitHub, each waiting status, an answer of `gh` that cannot be read, `gh` with no login, and the modes `enforce`, `observe`, `off` and a misspelled one.

## Seeded faults

Each fault was put in a scratch clone, at most one fault per case in each of three builds. `run-core` of that clone then ran the case against that build, or against the script of that clone for the installer. All 17 cases ended with the outcome `fail`.

| Case | Seeded fault | Wrong checks | The check that names the fault | What it saw |
|---|---|---|---|---|
| `K5-onboard` | `onboard/unmarked.rs`: an upgrade writes over a skill that the user edited | 5 of 23 | no file of the user and no edit of the user changes | the edited `bee-why/SKILL.md` changed and `K5-MINE.md` was gone |
| `K5-onboard` | `onboard/merge.rs`, `merge_agents_content`: the text after the BEE block is dropped | 1 of 23 | the rules of the user after the block stay | `AGENTS.md` ended at the END marker |
| `K5-first-onboard` | `onboard/merge.rs`, `merge_agents_content`: a first onboard drops the text of the user | 6 of 20 | AGENTS.md still starts with the bytes of the user | `AGENTS.md` began with the BEE block |
| `K5-installer` | `scripts/install.sh`: the checksum is not compared | 14 of 93 | Linux with a wrong checksum: the bad file never ran | the bad file ran, after the words "checksum verified"; the same for macOS |
| `K5-installer` | `scripts/install.sh`: the program is written through a link in its place | 3 of 93 | a link: the file behind it stays | the file outside the project held the new program; the same for a hard link |
| `K6-gates` | `state_group/set_gate.rs`: the agent can give the user acceptance | 8 of 52 | an agent for the user acceptance at level off is refused | exit 0 and `uat` true; the same at the other levels |
| `K6-gates` | `state_group/set_gate.rs`: an approval by the agent is recorded as `user` | 3 of 52 | the shape gate says that auto approved it | `user` instead of `auto`; the same for the execution gate |
| `K6-gates` | `cells/handlers_write.rs`: a claim does not wait for the gate | 4 of 52 | claim before the gate leaves the cell open | the cell was claimed by `k6-worker` |
| `K7-test-records` | `verbs/test_runner.rs`: a red exit code counts as green | 24 of 67 | one red command: green in the record | true instead of false, and `bee test` ended with exit 0 |
| `K7-test-records` | `worktree/full_suite.rs`: the merge accepts a record that misses a selected test | 4 of 64 | a record from a map that the branch narrowed: the merge is refused with WORKTREE_MERGE_FULL_SUITE_STALE | the merge landed |
| `K7-test-records` | `verbs/test_impact.rs`: a change of the test map does not run the full suite | 4 of 78 | a change that rewrites the map runs the full suite | only the affected tests ran |
| `K8-ci-states` | `verbs/ci_group.rs`: a skipped or neutral run counts as green | 6 of 103 | a finished run with the conclusion 'skipped': the verdict | `pass` instead of `fail`; the same for 'neutral' |
| `K8-ci-states` | `verbs/ci_group.rs`: an old green run hides a newer one | 6 of 103 | a green run before a red one: the verdict | `pass` instead of `fail` |
| `K8-ci-states` | `worktree/ci_door.rs`: an enforced merge lands when `gh` gives no answer | 4 of 103 | merge mode enforce with CI broken: the merge is refused | the merge landed and main moved |
| `K9-secrets` | `decisions/verbs_read.rs`: the rationale of a decision is not checked | 36 of 153 | an AWS key in rationale is refused | exit 0 and the key was stored |
| `K9-secrets` | `hooks/activity.rs`: a prompt with a secret is not hidden | 17 of 153 | an AWS key in a prompt: the prompt is hidden | the prompt stood in `.bee/sessions/` as typed |
| `K9-secrets` | `src/errors.rs`: a secret word is not removed from a tool error | 6 of 153 | an AWS key in a tool error: no file holds it | `.bee/logs/errors.jsonl` held it |

`K5-code-nav` has no row here. The rule "Prove the case: seed a fault" of `README.md` is not met for it, by order of the owner on 2026-12-26: nobody has seen this small case fail for a seeded fault.

A fault can stop a case early, so the number of checks can be lower than in a run that passes. For two faults of K7 the runner also names a worktree that stayed, because the merge that takes it away was refused or the case stopped.

## Faults of list 1

An old test caught each of these faults, and the removal of the old tests on 2026-12-25 lost that check. The list is in `docs/history/remove-old-tests/reports/faults-before.md`, and the patches are in `.bee/spikes/remove-old-tests/faults/`. Each patch was built alone in a clone, and `run-core --bee` of this checkout ran the case against that program.

| Fault | Red check |
|---|---|
| O1 | `K5-onboard.py`, "an ignore line of the user after the bee block stays" |
| O3 | `K5-onboard.py`, "an old bee file that the user edited and did not commit stays" |
| G1 | `K6-gates.py`, "a session of a feature with a closed gate writes no code" |
| G3 | `K6-gates.py`, "a cell of a plan that changed after the approval is refused" |
| G4 | `K6-gates.py`, "a cell with a weaker check than the approved plan is refused" |
| T2 | `K7-test-records.py`, "a deep check that did not finish leaves the risky change on the list" |
| E05 | `verdict_acceptance_contract.rs`, `a_gap_with_no_failure_beside_it_is_unverified` |

E05 is not in list 1. It is the case of the acceptance journeys that `reports/acceptance-removal.md` calls the most serious gap. Its two faults were made by hand and are not stored: a skipped case counts as a pass, and a case that did not run counts as a pass.

## The exception

`exceptions/K5-first-onboard.py` makes one git project and one plain folder, about 390 files and folders and 75 MB.

- **Scenario:** bee is installed for the first time in a project of a user, by `bee onboard` and by the installer.
- **Reason:** it needs a folder that never had bee. The shared project has bee before the first case. A worktree of its first commit does not help: `bee worktree new` puts the skills and a store of bee in it.
- **Harm when it is not checked:** the first install could drop the rules, the settings or the hooks of a user, and no other case would see it.

## What is not proved

| Case | Not covered | Windows |
|---|---|---|
| `K5-onboard`, `K5-first-onboard` | `--skillstation`, design packs, global skills, plugin-first. The next release is this checkout with a higher version and small changes, not a real release. | `K5-onboard`: able by design, never run there. `K5-first-onboard`: no, its installer part needs bash |
| `K5-installer` | `install.ps1`, and a real download: `curl`, `uname`, `git clone` and `cargo` are fakes. The target is the shared project, which already has bee; the first install is in the exception. | No: it needs bash and shell fakes |
| `K5-code-nav` | All that only `K5-code-nav-full` proves, and no default run does: links to and through the project, two installs at once, stop signals, half and wrong downloads, other accounts, broken backends and configs, failed questions, builds that stop, absent toolchains, agent signs, plans and older pins. A real download and a real SWELSP: the fakes stand for bee nav, Python packages, npm, go, rustc and the download server. `git init` is the real one; `setup.py` makes 10 scratch repositories in one run, and none stays. No fault was seeded. Needs `openssl` and Python 3.12 to 3.14. | No: it needs bash and shell fakes |
| `K5-code-nav-full` | A real download and a real SWELSP: the fakes stand for bee nav, Python packages, npm, git, go, rustc and the download server. The fake git checks the arguments of `git init` and leaves only an empty `.git` file, because a real one for each step made more than 200 repositories in one run. A scenario with the flag `real-git` runs the real one: a new install, an upgrade, a run through `install.sh`, and the two that choose between a git of the user and a git of the project. `sudo`, and a write for another account; only the refusals are here. `install.ps1`. Needs `openssl` and Python 3.12 to 3.14. | No: it needs bash and process groups. Git Bash is only a fake `uname` |
| `K6-gates` | An agent that says it is the user. `bee gate` has no way to know who types, so only the worker guard stops a Paseo worker. The merge that waits for a user acceptance is in K2. | Able by design, never run there |
| `K7-test-records` | `deep-verify check`, a deep check with a serious fault, and the test counts of pytest, go, node and jest. | Able by design when `bash` is there, never run there |
| `K8-ci-states` | GitHub itself: `gh` is a fake. | No: the fake `gh` is a shell script |
| `K9-secrets` | The redaction of journey logs in `verdict run`, the notes of a worker, and the three gaps below. | Able by design, never run there |

## Gaps of the present program

The cases do not assert these, because the present program does not do them. No case turns red for them. Run the commands in a throwaway project. `<aws-key>` stands for a text with the shape of an AWS key and `<word>` for any password; never use a real one.

1. The backlog and the mailbox store a secret as typed. The plan expected both to remove it. K9 proves only that an ordinary row comes back as written, and that the digest drops a row with a secret in its title.

       bee backlog add --type friction --title "leak <aws-key> here" --severity P2 --layer cli --detail "detail password=<word> tail" --json
       bee mailbox reflect --wrong "I pasted <aws-key> into README.md" --better "keep token=<word> out" --fix-at check --json

   Both end with exit 0. The text is then in `.bee/backlog.jsonl`, which git tracks, so it can reach a commit, and in `.bee/human-mailbox/entries/<session>.jsonl`, which git ignores.

2. The error log hides a secret only when it is one word. A password after a space and the first line of a private key stay.

       echo '{"session_id":"s","cwd":"<project>","hook_event_name":"PostToolUseFailure","tool_name":"Bash","tool_use_id":"t","error":"failed with password: <word> end"}' | bee hook activity

   It ends with exit 0, and the word is in `.bee/logs/errors.jsonl`, which git ignores.

3. The agent can open the gate by itself while the config has `gate_bypass` off.

       bee config get --key gate_bypass --json
       bee gate --merge --approved true --actor auto --bypass-level normal --reason "agent says so" --json

   The first shows `false`. The second ends with exit 0 and opens shape and execution. The record says `auto`, so it does not read as an approval of the user.
