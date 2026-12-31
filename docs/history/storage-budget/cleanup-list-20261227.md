# Cleanup list of test data, 2026-12-27

This is a list only. Nothing was deleted, moved, compressed or truncated. No older list gives permission, and this list does not use one. The owner approves the list, and the owner removes the data on the host. An agent does not remove it (decision D13).

The safe group is `cleanup-list-20261227.tsv`, SHA-256 `578f8bf0f190dec589519a39917ecb931fb4937e8ede586247990fdc74da6087`. If the hash is different, stop.

## The limit

- The limit is 1 GB of test data for each feature, all runs together (decision D1). This list does not change it.
- Bee compares two values with 1 GB, each alone: the `.bee/test-runs` of the feature, and the growth of all `.bee/tmp` and `.bee/spikes` above the baseline. This list adds the two values. The sum is the strict reading of D1 that the leaders used until now, and bee does not calculate it.
- At 18:42 local time, swelsp-navigation uses 28 MB of test runs and 548 MB of growth. Bee refuses nothing at these values. The sum is 576 MB. It is not above the limit, and 424 MB is free.
- An earlier count was 1,110 MB. It included 533 MB in the private `/tmp` of session 333348ea. That session is now closed. Its `/tmp` is not visible from here, so the owner can confirm on the host that it is gone.
- An earlier full run held 788 MB of test runs, and later runs held about 640 MB. With the reserve of 788 MB, the full affected run does not fit in 424 MB. The shortfall is 364 MB by the sum. By the check of bee, there is no shortfall.

## Safe group: 4 folders, 827 MB, 3,316 files

All four are in `.claude/worktrees/agent-text-ablation/.bee/tmp/lab/`.

| Folder | Size | Files | Last change (local) |
|---|---|---|---|
| `drop-t2/A/target` | 195.5 MB | 793 | 2026-12-26 06:40 |
| `drop-t2/B/target` | 195.5 MB | 793 | 2026-12-26 06:40 |
| `drop-t2/C/target` | 195.5 MB | 793 | 2026-12-26 06:40 |
| `fresh-A-target` | 240.4 MB | 937 | 2026-12-26 06:44 |

- **What they hold:** cargo build output: libraries, build metadata and the built `bee` program. The three `drop-t2` folders have the same digest.
- **Who made them:** feature agent-text-ablation, run-b057c4c640907d1e. The folders come from the setup of the experiment, before the graded runs. `eval/warm.py` made `fresh-A-target` as a copy of `warm`, and `eval/droptests.py` made the three `drop-t2` folders.
- **Why they are not necessary:** the run is done, and its branch is in main. The lane still waits for the acceptance of the owner, but nothing in that step names these folders. Cargo can build them again from the `work` folders and from `fresh-A`, which stay.
- **Checks:** no symbolic link, no special file, no mount, and no hard link to a place outside. No cell, lane, decision, verdict, mailbox message, document or script of main or of the worktree names them. Only the two scripts that made them and the scan scripts of this list refer to them. The two scripts do not read an old folder.
- **Not checked:** processes outside this sandbox. The owner must run `lsof +D` on each folder first.

After the cleanup, the growth is 0 and the use is about 28 MB. About 972 MB is free. Bee lowers the baseline, so removal of more scratch data gives no more room. The disk can get back less than 827 MB, because the copies can share blocks.

**This group is sufficient to start each step, but not for all steps without a second cleanup.** The recommended sequence:

1. The owner removes the safe group.
2. `bee verify affected` runs alone: 28 + 788 = 816 MB.
3. The owner removes the passed runs of step 2 with the commands that `bee storage status` prints. The data of a failed run stays for 24 hours.
4. The live reruns and the A/B test (about 408 MB) run. P06 needs about 39 MB. The other live reruns have no measured size, so measure the first one before the next.

## Keep or ask: about 95.8 GB, 3.53 million files

Do not clean these. "Again" tells if the data can be made again.

| Data | Size | Files | Reason | Again |
|---|---|---|---|---|
| agent-text-ablation `lab/r2` | 32.9 GB | 1,330,880 | transcripts and grades of round 2 | no |
| agent-text-ablation `lab/runs` | 3.5 GB | 101,914 | `report.md` cites the transcripts | no |
| agent-text-ablation `lab/grade`, `lab/grdry` | 5.8 GB | 144,702 | work of the grader behind the scores | not proven |
| agent-text-ablation `packaged-*`, `smoke1`, `smoke2`, `refs`, `refs2`, `warm` | 6.0 GB | 103,657 | mostly build output, but with results and transcripts beside it; next candidate | in part |
| agent-text-ablation, other | 1.4 GB | 72,806 | sources and records of the experiment | in part |
| code-nav-installer | 16.0 GB | 418,875 | the earlier list was withdrawn; 17,883 links | not proven |
| swelsp-navigation scratch | 15.7 GB | 831,577 | evidence, A/B data, live samples, failed runs, 132 special files | samples: no |
| behavior-acceptance | 4.5 GB | 311,404 | references not checked | not proven |
| remove-old-tests | 4.3 GB | 145,661 | the feature has an open handoff or worktree | not proven |
| auto-feature-map | 3.0 GB | 36,394 | references not checked | not proven |
| main `.bee/tmp` | 0.9 GB | 4,683 | release downloads and working files of sessions | in part |
| core-journeys test runs | 0.9 GB | 6,436 | a run of the core cases on main also counts here, so this data stops `bee verify affected` on main (found on 2026-12-27, 19:01 local time); six passed runs are due, and two failed runs wait 24 hours | yes, by a new run |
| other worktrees | 1.0 GB | about 21,000 | references not checked | not proven |
| test runs of storage-budget and swelsp-navigation | 0.07 GB | 1,807 | one failed run waits until 2026-12-28 13:12 local time | yes, by a new run |

The size is the charge that bee uses: disk blocks, each inode one time, at least 4 KB for each entry. The digest covers type, permission bits, size, content hash and relative path of each entry.

## Independent check

A session that did not write the list accepted the TSV with this SHA-256 on 2026-12-27 (job-1798371841107-21405-1). It found four errors in the text of this file. The text is corrected, and the TSV did not change.
