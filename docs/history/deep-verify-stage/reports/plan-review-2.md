# Second plan consult, 2026-12-24

The worker could not write its result file. This text is from its session log.

## Digest (hat-risks)

Read: `CONTEXT.md`, `plan.md`, `plan-review.md`, `scripts/release.sh`, `release-binaries.yml`, `scripts/install.sh:205-444`, `full_suite.rs:58,88`, `.bee/config.json:13-14`.

**HIGH**
1. **Old tag becomes Latest.** `plan.md:635` says "publish with --latest", and `release-binaries.yml:26-30` allows a manual run for any tag. `install.sh:322` then serves the old version. Change: "`--latest` only when the tag is the highest `v*` tag; a public release keeps its flag."
2. **Rerun breaks every Linux and Windows install.** `plan.md:635` "only uploads again" contradicts `CONTEXT.md:82`. A rebuilt binary has a new hash, and `install.sh:340-352` refuses it. Change: "Three states: none, make a draft; draft, reuse it; public, upload only a missing file and never `SHA256SUMS`."
3. **Resume stays red forever.** Pushing an existing tag starts no run (`release.sh:400`), and `--branch "$TAG"` (`release.sh:407`) does not see a manual run. Change: "The tail reads the release first; public with the four names skips the poll. The red message names `gh run rerun <id> --failed`; the poll reads the newest attempt."
4. **The feature may not merge.** dvs-10 changes `commands.test` in the branch, but the merge door reads it from main (`full_suite.rs:88`) and refuses a different record (`:58`). Change `plan.md:56`: state the waiver, or land `commands.test` on main first. I did not check which config `bee test` reads in a worktree.

**MEDIUM**
5. **Mac rerun dies between the two uploads.** New checksum with old binary is a lasting mismatch. Change: "When both exist and agree, upload nothing; else delete the binary, upload the checksum, then the binary. The checksum line holds the bare asset name."
6. **Poll.** Add: "publish `skipped`, `cancelled` or `timed_out` is red; publish absent from the job list means wait; a test pins the job names against the workflow."
7. **Old copies of `install.sh`.** They find no Mac line in `SHA256SUMS`, print "CHECKSUM MISMATCH" and build from source forever (`install.sh:337-352`). No wrong file is installed. dvs-9: say so in `INSTALL.md`.
8. **Profile key and `--dir`.** Change: "The key is the real path of the parent of the script's folder; the test copies the script into each temp checkout. `--dir` reads `target_directory` from `cargo metadata`."
9. **No delete half.** Each new worktree is a cold build and about 1 GB that nothing prunes. dvs-10: write the checkout path into the profile folder. dvs-7: name the growth for the owner.

**LOW**
10. clippy moves to the release profile (`config.json:13`), so debug-only code is not linted locally. State it.
11. `release.sh:420` `grep -c '^bee-'` would count `.sha256` files. Match exact names.

**Recommendation:** put changes 1 to 4 into the dvs-8, dvs-4 and dvs-10 text before any worker starts; 5 to 9 can go in the same edit.
**Confidence:** 72. Items 2, 3 and 7 are read in the repo; 1, 5 and 6 rest on unchecked gh and GitHub behaviour; 4 is at 60.
**Falsifier (not run):** in a throwaway repo, dispatch `release-binaries` for an older tag and read `gh release view --json isLatest`. If the newer release stays Latest, item 1 is wrong.

NO-GO

## Answer of the leader

All eleven points are in revision 2 of CONTEXT.md and plan.md. Point 4 uses the merge waiver, only with a green full record.
