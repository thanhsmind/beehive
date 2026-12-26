# Verb shapes

Read when: a bee verb refused a shape, or you cap, leader-check, merge or release from a worktree or main.

## Worktree session vs main control plane

- Control-plane verbs (`bee cells claim`, `bee dispatch wave`, `bee dispatch prepare`, `bee state session bind`) refuse inside a feature worktree; run them from the main checkout, or as one `cd <main> && .bee/bin/bee ...` call.
- Verbs that work inside a feature worktree: `bee cells add`, `bee cells finish`, `bee cells leader-check`, `bee cells judge`, `bee cells judge-record`, `bee capture add`, `bee gate --preview`, `bee gate --merge`, `bee state plan-conflicts`, `bee state advisor-ref record`, `bee close --dry-run`.
- `bee decisions log` works from a worktree, but the close routing door reads the main checkout's decision store; log `feature-local` decisions from main.
- Inside a worktree-isolated session, the shell guard refuses `$X`, `$(...)`, heredocs, loops, pipes with computed args, writes to `/tmp`, and the literal words `git`, `bind`, or `pwsh` in arguments. Write scratch JSON with the file-write tool into `.bee/tmp/` or `.bee/workers/`, and put multi-command scripts in a `.bee/tmp/` file run with `bash` or `python3 -I`.
- Run `bee dispatch wave --run` from main: herded workers take `--cwd <worktree>`, so the leader session does not need to enter the worktree to dispatch herding cells.
- A herded worker stops if it runs any `bee dispatch` verb (including `--help`); name the exact allowed `bee` commands and verify filters in the worker brief, and add `--cwd <main>` for a main-checkout checker.
- Clear a stale reservation blocking `dispatch prepare --claim` with `bee reservations release --agent <agent> --cell <id>`.
- After exiting a worktree, run `bee state session bind --lane <feature> --session-id <id>` alone before the next command so the idle gate sees the bound lane.
- To switch between two bee worktrees, exit the current worktree (keeping it) before entering the other; never nest a `git clone` under `.bee/tmp/` (copy external repos as plain files).
- Advisor and hat dispatches require `--stage <role>` once the plan carries a v2 role plan.
- Role models (`team.<runtime>.<role>`) and `guards.*` keys in `.bee/config.json` / `.bee/config.local.json` are governed: update role models in main and commit before `bee feature start`, or ask the owner to hand-edit the file.

## Cap and finish

- `bee cells cap` requires `--report '<json>'` or `--report-file <path>`, `--files <a,b,c>`, a proof result in `green:unit | green:static | green:live | green:red-first`, and a proof command segment (before ` — `) matching the cell's approved `verify` string byte for byte.
- A cell whose latest prepare has the principles arm `full` or `summary` (or the old value `principles`) requires `--principle-used "<slug> — <decision>"` or `--no-principle-used` (or `principles_used` in the report JSON).
- A capped cell still holding reservations blocks the next claim on those files; finish or release it before claiming the next cell.
- When a herded worker finishes without capping, settle it from main with `bee cells finish --id <id> --from-job <job> --proof-result green:unit --no-mistakes --sync-ack "<reason>"` (add `--commit-pending "<reason>"` when the commit has no `cell: <id>` trailer).
- When a herded worker times out leaving uncommitted edits, strip any code comments, re-run the cell's verify command, commit with trailer `cell: <id>`, and run `bee cells finish --id <id> --report-file <path>`.
- A leader's own fix on a reopened cell still needs a registered worker to cap: claim through `bee dispatch prepare --claim` and instruct the worker to verify and cap the commit.
- A semantic-judge dispatch (`--kind reviewer --role review`) emits fenced `json <cell-id>` blocks (`judge-verdict/1` with `checks[].id` and verdict `PASS` or `NEEDS_REVISION`); record them with `bee cells judge-record --from-text <path>`. After a minor fix on `NEEDS_REVISION`, cap with `--override-judge "<reason>"`.

## Feature map

- The `map` key of a cell or of a report takes `feature`, `title`, `summary`, `paths`, `depends_on` and `behaviors[]` with the keys of the map block, also `entry_points` (`file`, optional `symbol`). A cell also takes `decided[]` (`behavior`, `change` `retire` or `expectation`, `why`). An unknown key, a bad glob or a bad id is `invalid_proposal`. One `expect` object is a list of one here; a page keeps the list.
- `bee verify map` reads only; `--apply` writes. It exits 3 on `needs_decision` or `blocked`. A weaker expectation is written only when a row of the decision log names the printed token. That row is a note and no approval: the gap and the duty stay, and only the owner confirms, for which bee has no channel now.
- A good cap writes the map, in a commit of its own when the work is committed, or keeps the cause in `trace.map.pending`; the cap stays good. Repair with `bee verify map --apply`.
- `bee worktree merge` merges map pages by ID. Two values for one business field stop the merge and print both.
- `bee upkeep record --kind verify --outcome <clean|changed|blocked>` records a map upkeep run; `clean` with open gaps in its scope is refused.

## Leader-check

- Run `bee cells leader-check --id <id> --verdict ok --file <path>` from the feature worktree when new artifact files do not exist in main yet.
- Each entry in `answers[]` must use the exact derived requirement text (`must_haves.truths`, or `files_changed` when `truths` is empty) as `requirement`, and at least one `artifact` must be a bare repo-relative path that exists on disk and matches `trace.files_changed`.
- Build payloads with one literal path per file under `.bee/workers/lc/<id>.json`.
- When `files_changed` cannot match concrete commit paths (for example a trailerless release commit or a generated tree), record `bee audit log --kind leader-check-deferral --feature <feature> --note "<why>"`.

## Plan and gate

- After `bee worktree new`, run `bee state start-feature --feature <feature> --as-lane` from the worktree before `bee route --set` and `bee gate --lane <feature> --merge`.
- `bee gate --merge` checks `bee state plan-conflicts` first, then `CONTEXT.md` `## Read set` (Knowledge and Code tables), then `bee gate --preview`.
- `bee gate --preview` hashes `plan.md` in the feature's worktree and requires `## Cells — current slice (preview)` (fenced JSON array of cells) and `## Role assignments` (JSON listing every configured role with the current `roster_sha256`).
- Pick a fresh cell id prefix before the gate: cell ids also collide with archived cells.
- Claims-table rows take one anchor (`path:line` or `path:a-b`), never comma-separated ranges.
- Checker cells require a non-empty `files` list and a cited `contract:<name>` decision.
- `bee cells add` refuses before the gate is approved and requires both `verify` and `must_haves.truths`.
- To add a new slice to a frozen plan: unapprove shape and execution, rewrite `## Cells — current slice (preview)`, run `bee state plan-rev bump`, derive and verdict every conflict candidate, preview, commit, re-approve, then run `bee cells add`.
- `bee gate --merge --actor auto` requires `--bypass-level full --reason "<why>"`.

## Merge and close

- Run `bee verify affected --base <ref>` once in the worktree before merging; it runs `bee test --affected` and writes the record the merge door reads. Add `--with-full-tests <reason>` when it reports `full_suite_not_requested` (rule: agents-proof-at-cap).
- `bee worktree merge` refuses a dirty worktree (commit `.bee/*.jsonl` and `plan.md` first) and refuses a stray untracked `plan.md` in main; if a dirty tracked file in main blocks merge, stash it (`git stash push -- <file>`), run `bee worktree merge --id <wt> --detached`, then pop.
- `bee feature finish` refuses inside a worktree: exit the worktree (keeping it), then run `bee feature finish --feature <feature> --areas <areas>` or `bee worktree merge --id <wt>` from main.
- Avoid deferral words ("deferred", "until", "later") in `CONTEXT.md` and knowledge concepts unless paired with a trigger; `bee close` flags them on the `doc-deferral` door.
- Write `<feature> D<n>` on a single line in knowledge concepts (never wrap `D1,\nD2` across lines) so the close routing door matches each citation.
- `bee gate --name uat --actor auto` is refused even under full bypass; record `bee audit log --kind uat-deferral --feature <feature> --note "<why>"` to clear the UAT door.

## Release lane

- Start a release lane from main with `bee state start-feature --feature release-<version> --mode tiny --as-lane`, then copy the previous release `plan.md`.
- Derive and verdict release-lane `plan-conflicts` with `--lane release-<version>` and `--verdict compatible`.
- Commit release lane docs (`CONTEXT.md`, `plan.md`) and `.bee/audit.jsonl` before `bee dispatch prepare --kind gather --role deploy` (the permit pins `HEAD`).
- A release cell claimed with `bee cells claim` is registered with `bee state worker add --nickname <worker> --cell <id> --tier deploy --status running`, then finished with `bee cells finish --id <id> --proof-result green:live --files <manifests> --report-file <path> --commit-pending "<why>" --sync-ack "<why>"` (with `tests` carrying the `https://` run URL).
- Because release commits carry no `cell:` trailer, record `bee audit log --kind leader-check-deferral --feature release-<version> --note "<why>"` and log a `feature-local` decision for the release `D1`.
