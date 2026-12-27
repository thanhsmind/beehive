# Automatic life cycle of the feature map — Context

**Feature slug:** auto-feature-map
**Date:** 2026-12-26
**Shaping session:** complete
**Scope:** Deep (map write path, onboarding, dispatch, cap, affected, merge, close, upkeep, prompts, for all host projects)
**Request:** waggledance corr beehive-harness-v34-auto-map-20261226, run-520e299ace6bb628. The owner gave the PRD v3.4 with 20 harness cases (H45 to H64) and 6 prompt cases (P13 to P18). `PRD.md` and `scenarios.json` in this folder hold them.
**Base:** main at e3da8979e, release 2.140.0. It holds feature-map-dev (v3.3).

## Feature Boundary

The harness makes and updates the feature map of a project from the approved work. The user names only the product request. No merge to main, push, release or upgrade of a real project is part of this work. The rules of harness-v32 and the contract verify-v33 stay in force, except where a decision below names the change.

## What exists already and stays

The map block `json bee-map` and its reader; the planner of `bee verify`; quick, affected and full; the locked plan and the verdict; the modes `off`, `observe` and `enforce`; the render of `.bee/verify/` by `bee onboard --verify-only --apply`; the store lock; the decision log; the deferred queue; `bee upkeep due`. This work adds no second map store, no schedule, no daemon, no network call and no LLM call.

## Locked Decisions

| ID | Decision | Rationale |
|----|----------|-----------|
| D1 | One command, `bee verify map`, holds the write path. Without `--apply` it only reads. Onboarding, dispatch, cap, orient, merge and close call the same functions. No step depends on a skill that an agent must start. | PRD part 2 and 5: the harness acts, a locked skill does not. |
| D2 | The only source is `.bee/verify/verify-app/`. The keys of the map block do not change, except the optional `entry_points` of D15. The source of an expectation is the text of `criteria`; an end of life is a criterion that starts with `deprecated:`. | A page that this version writes stays valid for bee 2.140.0, so a team can go back. |
| D3 | Dispatch does not write a page. It makes the draft again each time from the cell, puts it over the present map and gives it to the worker. The cap writes the page. | A dispatch that nobody runs leaves nothing. A resume, another agent or a read-only project gets the same duties. |
| D4 | The cap writes only the page and the index in the tree of the cell, and commits only these files in one commit of its own. In a linked worktree it does not render; the merge renders in main. When the commit fails, bee puts the files back and the work is pending. | A file that stays after the commit of the worker makes the tree dirty and stops affected and the merge. The render also changes `.bee/onboarding.json`, which hosts track. |
| D5 | Business data (`criteria`, `result`, `risk`, `expect`) comes only from an approved cell or a decision. Technical data (`paths`, `depends_on`, `line`, `run`, `ready`, `reset`, `cost`, `timeout_secs`, `observe`) can come from the report of a worker or a verifier. | PRD part 4, the three sources of truth. |
| D6 | A change that makes an expectation weaker needs a decision that names `<feature>/<behavior>@<rev>`. `rev` is a digest of the business data of the base; a changed expectation also names the digest of the new data, `<rev>><rev>`. So the decision fits one scope and one version. `--accept-map-change` closes no difference: a name from a caller is a claim and no approval (swelsp-navigation contract:map-approval). New reading (swelsp-navigation snav-21, 2026-12-27, beside the words above): the decision stays a needed condition, but no row of the decision log, new or old, whoever wrote it, is a confirmation from a channel that an agent cannot write (contract:trusted-target point 2), and bee has no such channel now. So no row closes a gap or ends a duty. A logged row is a note that lets bee write the page. A behavior that the base itself, thus also main, already holds as `deprecated:` is ended by the base. | PRD: an approval of the map is not an approval to drop a duty. This replaces a part of feature-map-dev D10. |
| D7 | A behavior that is absent at the candidate keeps its duty when the change hits it, also when git shows its files as deleted, unless a decision retires it. New reading (swelsp-navigation snav-21, 2026-12-27, beside the words above): the decision stays a needed condition, but no row of the decision log, new or old, whoever wrote it, is a confirmation from a channel that an agent cannot write (contract:trusted-target point 2), and bee has no such channel now. So no row closes a gap or ends a duty. A logged row is a note that lets bee write the page. A behavior that the base itself, thus also main, already holds as `deprecated:` is ended by the base. | H52. This removes a known limit of v3.3. |
| D8 | Edits keep each byte that they do not change, also each line end of a page that mixes two kinds. A page that bee cannot read is not touched, and bee never writes a page that is larger than it can read. | PRD: keep human text and unknown fields. |
| D9 | The state of a behavior is computed at each read from the page, the files and the run records. It is not stored. | PRD: write only when the content changes. |
| D10 | A conflict on the same business field writes neither side. Independent parts merge by ID, also in `bee worktree merge`. | H56. Two branches that each add a line to one index must not stop a merge. |
| D11 | `feature_map.write` in `.bee/config.json` is `auto` (default) or `off`. With `off` bee computes and shows the same actions and writes nothing. It does not depend on `acceptance.mode`. | PRD: the trial can go back to read-only; no write is not a proof. |
| D12 | Upkeep is due on work that is open, not on a new release tag alone. A try and a success are separate. A blocked run with the same condition is not due again. | PRD part 5. |
| D13 | The prompts change at their source, with one short text for each role. No skill becomes self-starting. | PRD part 6. |
| D15 | A behavior can have `entry_points`: files with an optional `symbol`. Bee reads declarations with a small scanner of its own, with no language server. A symbol never makes a check smaller; when bee is not sure, the whole file counts. | The addition of run-84d3a3618a80c5db. The adapter for a language server belongs to v3.5. A page that uses the key is not readable for bee 2.140.0; a page without it still is. |
| D14 | The acceptance matrix stays outside the shipped tree. Narrow contract cases enter the repository. | The same as feature-map-dev D16. |

## Contract: verify-v34

It extends verify-v33 of `docs/history/feature-map-dev/CONTEXT.md`.

### Proposal

One shape serves the planner (key `map` of a cell), the worker and the tester (key `map` of the report) and `--proposal <file>`:

```json
{"feature":"draft-review","title":"Review of a draft","summary":"An editor sends a draft back with a reason.",
 "paths":["apps/api/drafts/**"],"depends_on":["packages/permissions/**"],
 "behaviors":[{"id":"return-draft","line":"Send back button on the review page","result":"the author sees the reason after a reload",
   "risk":"high","checks":[{"id":"return-api","method":"command","run":"node scripts/check-return.mjs","expect":[{"contains":"reason=typo"}],
   "observe":"the stored reason after a second read","cost":{"secs":2,"starts":[]}}]}],
 "decided":[{"behavior":"export/csv","change":"retire","why":"the owner asked to remove the CSV export"}]}
```

- Each key is optional. `behaviors[]` has the keys of the map block. `decided` counts only in a cell; `change` is `retire` or `expectation`.
- An unknown key, a bad glob or a bad id refuses the whole proposal with the kind `invalid_proposal`. The refusal names the field and shows a valid example. In a proposal, one `expect` object is a list with this one item, because it can mean nothing else; a page keeps the list. `bee cells add` and `bee cells update` do the same check on `map`.
- `feature` and behavior ids match `[a-z0-9][a-z0-9-]{0,63}`.

### Draft from a cell

A cell with a code file and no proposal still gets a draft. A cell with the role `test` or `docs`, with no code file, or with `behavior_change: false` and no `map`, gets none: a cleanup makes no new behavior and gives no `request_missing`. Only the field that the planner wrote in the cell counts. The value in the `trace` is a default of the program and is never read here, so a feature cell that left the field out still gets its draft.

- **Page.** The first rule that fits: (1) `map.feature`; (2) the page that a file of the cell hits directly, the one with the most hits; (3) the page that it hits as a dependency or a consumer, or that has a path in the same package, when a word of the title of the page is in the cell. When more than one page fits, the page with the slug of the bee feature comes first, then the page with the most such words; (4) a new page with the slug of the bee feature. When that name exists with paths in another package, the new name gets the name of its package in front. The result names the rule.
- **Behavior.** The ids of `map.behaviors`, else the slug of the title of the cell. The slug maps letters with marks to ASCII; an empty slug becomes the cell id.
- **Criteria.** The key of a line is `<bee feature>/<cell>#<n>`. The same key from the same approved cell replaces its line in the page. When the base of the merge already has that key with another text, affected still wants a decision. One line for each `must_haves.truths`: `<bee feature>/<cell>#<n>: <text>`, else the title. With more than one behavior in `map.behaviors`, a behavior with its own `criteria` keeps them, and each truth that no behavior names goes to the first one.
- **Paths.** The code files of the cell, at the cap the code files that changed. A new page takes them as page `paths`. A new behavior on an existing page takes those that no glob of the page matches, else all of them, as its own `paths`. An existing behavior gets only code files that no glob of the page matches.
- A field that nobody gave stays out. The gap names it.

### Merge of a proposal into a page

- A new behavior is added. For an existing one, new criteria, checks and paths are added.
- A changed technical value is written when the page has the bytes that the writer read. A changed `line` keeps the behavior id.
- An `expect` that keeps each present item and only adds items is stronger, so it is written with no decision.
- A changed or removed business value is written only with a decision (D6). Otherwise the action is `needs_decision`: the page stays, and the result shows the present value, the proposed value and the token.
- A new behavior from a report, with no approved criterion, is added without `criteria` and shows as `discovered`.
- A report never removes something.
- Each `run` and `ready` passes the check of outward commands, below.
- **Text.** Bee edits only the bytes of the changed values inside the fence, adds a list item below `How to get to it` for a new `line` and below `Sub-features` for a new behavior, and leaves all other bytes. A page with no block gets a block at the end of its section that starts with `Driving it`, else at the end of the page.
- **Index.** `features/README.md` gets one line for each page that it does not link.

### Entry points

```json
"entry_points":[{"file":"src/services/review.ts","symbol":"ReviewService.requestRework"},{"file":"src/views/review.vue"}]
```

- **Shape.** An optional key of a behavior in the block and in a proposal, at most 8 items, each a `file` and an optional `symbol`. No line number, no session id, no list of uses. `file` is a path from the root of the project, with no glob. `symbol` is the full name in the scope of its declaration: names with `.`, `::` or `/` between them. Two symbols are equal when their names are equal in order.
- **Outside.** An absolute path, a `..`, or a file that a link takes out of the project refuses a proposal as `invalid_proposal`. In a page that is there already it is an open gap. Bee checks this before it opens the file, so it reads nothing outside.
- **Declarations.** The scanner knows TypeScript, JavaScript, Python and Rust. It gives each named class, interface, type, module, impl, function, method and function constant with its full name. It leaves out strings, comments and templates. In another language, in a file above 1 MiB or in a file that it cannot balance, the answer is `unknown`.
- **Write.** Bee writes a symbol only when the file has exactly one declaration with that full name; it stores the full name. With none, with two, with an overload or with `unknown`, it writes the item without the symbol and the result names why, with the candidates. An item that is in the page already keeps its symbol; the unclear new one is `needs_review` and is not written, and the other clear values of the same proposal are written. An edit by hand is never overwritten.
- **Draft.** An `entry_points` of the report or the plan comes first. Else, when the cap adds a behavior that has none, bee takes at most 3 changed code files of the cell, each with a symbol only when all changed lines of that file are inside one declaration. An existing behavior gets no item from the draft.
- **Key.** The behavior id, the module, the file and the symbol make one entry. Two items with the same file and the same names are one item. The module is the package folder of the file; bee computes it and does not store it.
- **After a diff.** The file of an entry counts as a path of its behavior, at the base and at the candidate. So a change there plans the checks of the behavior, also when the symbol did not change. When the base has the declaration and the candidate does not, bee looks for one proof: git shows the file as renamed and the new file has exactly one declaration of the same name; or exactly one new declaration in the changed files has the same body, where only its own name can differ. Then the entry follows as a technical update, and the id, the criteria and the checks stay. Without a proof, or with two candidates, the old entry stays, the gap `entry_unresolved` is open and names the candidates, and the checks of the file run. Bee deletes no criterion, and an entry never makes a behavior `verified`.
- **Read.** A page without the key, a route or a selector in `line`, and an item without a symbol are complete. Nothing is migrated. A read command writes nothing.
- **Cost.** Bee scans only the files of entries that a change or a proposal touches, and never the whole project. Orient scans no file.
- **Worker prompt.** The block of the behavior names each entry point as `<file>` or `<file>#<symbol>`.

### Outward commands

A `run` or `ready` with `git push`, a write of `gh`, a publish of a package or an image, `sudo`, `ssh`, `scp`, `kubectl`, `terraform apply`, `helm`, or a cloud CLI is `run_refused`. The scan follows the scripts of the cost scan. A proposal with it is written without that check, and the result names it. In a plan of any stage such a check is `missing` with `run_refused` and does not start, when a base can be read and it does not have the same check. A check that the base has stays as it is, so an upgrade changes no verdict. An item of `verify.required` in the config is the choice of the owner and is not in this rule.

### Command `bee verify map`

`bee verify map [--cell <id>] [--files <a,b>] [--proposal <file>] [--base <ref>] [--apply] [--json]`

Without `--apply` it writes nothing, also no lock and no log. With `--apply` and no proposal it repairs: it makes the missing index and `SKILL.md`, links each page, and renders. The exit code is 0 when nothing is open, 3 when an action is `needs_decision` or `blocked`, 1 for a failed write and 2 for usage.

Result `bee-map/1`: `{schema, event, project, write, baseline:{commit,source,limit}, actions:[{action,feature,behavior,why,fields,from,to,token,written}], behaviors:[{feature,behavior,state,reasons,evidence}], areas:[{path,why}], gaps, files_written, cost:{ms,files_read,llm_calls,environments}, limits, next}`.

- `action`: `create`, `update`, `keep`, `mark_stale`, `deprecate`, `needs_decision`, `blocked`.
- `state`: `discovered`, `mapped`, `verifiable`, `verified`, `stale`, `deprecated`.
  - `mapped`: an id, a criterion, a result or a criterion text, paths and a line.
  - `verifiable`: mapped, and one check or more with `run` and an `expect` that can pass. A check with no `cost` runs in affected and full; only quick leaves it out. The missing `cost` is advice, never the reason that a behavior is not proven. An exit code alone can never pass, by the rule of the judge; a new check of that kind gets a gap with the fix.
  - `verified`: verifiable, and the newest affected or full record of this checkout that planned the behavior has each affected check of it `passed` for the present snapshot. A record of another checkout never hides one of this checkout. A behavior that has only checks of the stage full is proven by a full record.
  - `stale`: a path matches no file, or a file of the behavior changed after the baseline of the behavior and no record has its checks passed for the present content. The conclusion of the whole run does not count here: a gap or a failure of another behavior never makes a proven one stale.
- **Baseline.** The commit of the newest passed affected or full record that is an ancestor of HEAD; with no record, for each page the commit that made it. A behavior has its own later baseline when a newer affected record of an ancestor has each of its affected checks passed, also when that run as a whole did not pass. So a project with only a part of its files in the map does not keep a proven behavior stale for ever. A later commit that only changes the page does not move it. A full record does not say if the tree was dirty, so it gives no such baseline. Bee looks at the newest 5000 commits only, so the time of a read does not grow with the age of the project. A page or a record that is older than that has no baseline; `limit` says so. With no such commit, or in a shallow clone, or with no git, `limit` says so and no behavior is called unchanged.

### Write

Bee takes the lock `feature-map` of the tree, a lock of the kernel on a file that ends with the process, so a killed write never makes the next one wait. It reads again, compares the bytes with those of the plan directly before each rename, and merges again when they differ. A line that a person saves must never be lost, also when the program of the person opened the file before the change and writes after it. So bee swaps the new file and the old one in one step where the system can, keeps the old file, and looks at it until no other program has it open. When the old file got other bytes, bee puts it back or merges its new text in, and then tries again. When a program keeps the file open for too long, bee puts the old file back and ends as a failed write that names the file; nothing of the person is dropped. On a system without such a swap or such a look, `limits` of the result says so. It writes the page, then the index, then renders through the function of `onboard --verify-only --apply`. In a linked worktree it leaves the render to the merge. In a main checkout the commit of the cap also holds the rendered copies that git does not ignore. Each file is written by a rename. When one write fails, bee puts back the bytes of each file that this run wrote. After a kill, the next `--apply` completes the index and the render from the source. Bee writes only regular files below `.bee/verify/verify-app/` and its two rendered copies, never through a link: no folder between the project and the file may lead out of the project. A copy whose folder leads out is left alone, named in `limits`, and does not fail the write. A link that stays inside the project is fine. A copy that a full disk or a missing right stops is a failed write with the exit code 1. The render never calls the map code.

Before the first byte of a copy is written, bee stores the hashes that it is about to write in an untracked journal below `.bee/cache`. A stop between the copies and the record in `.bee/onboarding.json` would else make each copy look like an edit of the owner, which bee never overwrites, so the copy would stay old for ever. A copy whose hash is in the journal is the work of bee. The journal is emptied after the record is written. An edit of the owner is in neither place and stays.

A merge can keep an old `.bee/onboarding.json` beside newer copies. So before bee calls a copy an edit of the owner, it looks at the history of the source: a copy whose bytes are the render of a committed version of the same source file is the work of bee. It looks at the newest 50 versions of each file; an older copy, or one that git stored through a filter, stays and is named. When a copy is equal to its source and the record is not, the next apply corrects the record.

### Onboarding

A preview lists `seed_feature_map` and writes nothing. The apply makes, when absent: `.bee/verify/verify-app/SKILL.md` and `features/README.md`. The index has a list `Discovered areas` with the packages and entry points of manifests: at most 40 areas, 16 KB and 2 seconds; a cut names the number that it left out in a line that is no list item. A project with no manifest gets an empty list. No page, no install, no start, no network. The scaffold `SKILL.md` says that the project has no driver, and has `disable-model-invocation: true`, so it costs no start tokens. A verify-app of the project stays as it is; only a missing index is added. A second apply changes nothing. The notice that offers `bee-verifying` is replaced by one line that says bee fills the map from the work.

### Dispatch and orient

- `bee orient` prints one line and the packet key `feature_map`: pages, open gaps, stale behaviors since the baseline with its commit, and the next command.
- `dispatch prepare` for a cell puts the draft over the pages in memory. The block `verify_plan` starts with `Prove these behaviors:`: the id, the entry, each criterion, the risk and what is unknown. Then the checks, the duties that wait and the gaps, as before. The envelope has `map_action`: the action, the page, the rule that chose it, and `missing`: which of line, result, risk and check nobody gave.
- `cells add` prints the map action of the cell, so a planner sees it before the gate. When the cell makes a new id on a page that has behaviors, `map_action.reuse` names the new id, the present ids and the command that keeps a present one: a request that shows a present behavior at one more way in is not a new behavior (H48).

### Cap

After a good cap or finish of a code cell, bee applies the draft with the changed files and the `map` of the report. Then it repairs the paths of moved files from the renames of git. It makes the index when it is absent, and never `SKILL.md`. It stores `trace.map`: `{actions, files, commit, pending}` and prints one line. A failure of this step never changes the cap; `pending` names the cause. The write that caps the cell already stores `trace.map` with `pending: started`, so a stop between the cap and the page never hides the criterion. A cell that an older bee capped has no `trace.map` and owes nothing. While the page lacks the key, orient, the cap of the test cell, affected and close name the cell and the command `bee verify map --cell <id> --apply`. The page decides if the work is open, not the mark. The commit has the message `Update the feature map for <title>` and the trailer `bee-map: <cell>`, holds only files that bee wrote and that were clean before, and leaves the index of the user as it is. When one of the files was dirty before, or the commit fails, bee puts back its bytes and the work is pending. With no git, or when the work of the cell itself is not committed, bee writes the files and leaves them beside that work. A cell with the role `test` does not write at the cap, because its result fits one commit; its `map` goes to `pending`. A tester applies with `bee verify map --proposal <file> --apply` and commits before affected.

An invalid `map` in the report never costs the draft of the cell: bee applies the draft and `pending` names the invalid part and one small valid example. A behavior id `<page>/<id>` with the name of its own page reads as `<id>`; another page is refused by name.

The line about proof at the cap uses the pages after the write. It never says `map_missing` beside a page that the same cap wrote; it names the behaviors with no check.

A leader can shorten a prompt, so the cap of a test cell is the place that a tester always sees. When a behavior of the feature is `discovered` or `stale`, or has no passed record on the candidate, the cap still passes and prints `acceptance unverified`, the behavior, what it lacks, and the two commands: `bee verify map --proposal <file> --apply`, then `bee verify affected --base <ref>`. `trace.verify` holds the same.

`decided` of a cell whose execution gate is approved writes one decision at the cap with the token and the words of `why`. New reading (snav-21): that decision is a note and no approval; the page is written and the acceptance stays unverified.

### Affected

- A code cell of the feature with `trace.map` whose criterion key is in no behavior of the candidate gives the open gap `request_missing`. A covering decision closes it. New reading (snav-21): no row of the decision log closes it. A criterion of a behavior that the base already holds as `deprecated:` asks for nothing. A criterion that the default branch held in its own history and holds no more asks for nothing either (snav-21).
- D6 and D7: without a covering decision the base checks of a lost or weaker behavior stay planned, and the gap `map_weakened` stays open, also with `--accept-map-change`. The base checks come from the given base and from the trusted base of the target (contract:trusted-target); the given base only adds.
- A live behavior that the change hits, with no file at the candidate and no end of life, gives an open `stale_path`.
- An edited or deleted `same_as` file that a base check reads is a changed expectation, so it is a business difference. Its token is `<feature>/<behavior>@<content of the base>><content of the candidate>`, each the first 12 hex digits of the digest of the file; a deleted file has the digest of no bytes. A move with the same content stays technical.
- `drive --full` still covers a page until each of its behaviors has a check.
- A deprecated behavior with a covering decision has no duty. One without it keeps its duty.
- New reading of the three lines above on D6, D7 and deprecation (snav-21): what the planner gets as confirmed tokens is empty, so the gap `map_weakened` stays open and the base checks stay planned with each row. A behavior that the base already holds as `deprecated:` has no duty; a mark of the candidate alone keeps it. Consequence: in the mode `enforce` the merge door of bee takes no weaker map until a channel exists, and after main itself holds the change nothing is open.
- `next` names `bee verify map --apply` when the map has work, and the decision command when a token is open. New reading (snav-21): in place of the command, `next` says what is different, that the log is a note, that only the owner confirms and that the work may end as unverified.
- When a behavior of the feature has fewer checks than criteria, `next` and the cap name its criteria and the command that adds a check (H47). It is a hint and changes no conclusion, because one check can show more than one criterion.
- A verdict uses the same rules.

### Merge queue

- A merge request in the queue has an owner: the process holds a lock of the kernel on a file beside the record for its whole life. The end of the process, also by a kill, frees it. A process number decides nothing, because two sandboxes do not see each other's processes.
- A waiting merge takes an open record out of the way only when it gets the lock of that record. It then marks the record `abandoned` under the lock of the queue. A record with a living owner is never touched, skipped or run by another process.
- A request that reaches its wait bound ends its own record as `timed_out`, so it never blocks a later one.
- A record of an older bee has no lock file. It counts as abandoned only after one hour, which is longer than its wait bound; before that the timeout names it.
- An abandoned request is not run by bee. The person runs the same merge again; what the branch already landed is not landed twice.

### Merge and close

- When `git merge` stops, and each conflict is in `.bee/verify/verify-app/`, its rendered copies or `.bee/onboarding.json`, bee merges the pages by ID and field from the three versions (an absent base counts as empty), joins the added list lines of the index and of the page, renders, takes the `onboarding.json` of main and continues. A criterion with no key of a cell is one line of prose: when each side replaced the same base line with another text, that is a conflict. When a business field or other prose differs, or another file is in conflict, it aborts as before and names both values.
- A merge that brings a changed map renders it in main as a part of its commit, staged before the merge writes its tree. When a stopped merge left its state or its copies in main, the refusal of the next merge names the commands that lead out: `git merge --abort`, `bee verify map --apply`, a commit of the map files that stay changed, then the same merge.
- A merge of bee that was killed before its commit is undone by the next merge, without a command of a person, only when all of this is proved: the record that the dead merge wrote before `git merge` names this HEAD and this branch commit and they are the ones that main has now; the owner of that record is gone; and each changed file holds text that git or bee wrote. When one proof is missing, a line of a person can be there: the merge refuses and names the way out, as before. Nothing of a person is thrown away. The owner asked for this on 2026-12-26: after a kill at each point the next merge recovers by itself.
- An untracked map file in main that the branch also writes goes into the bookkeeping commit before the merge, so the seed of an onboarding does not stop it.
- `bee close` compares the map with the merged tree and prints the state of the behaviors of the feature. Open map work goes into the deferred queue with the kind `scribe`, one row for one feature. This does not block a close.

### Upkeep

- A page with no `bee-map` block is an old page. It is the info `map_no_data`, never a reason, and it does not refuse `clean`, so an upgrade forces no owner to change a page.
- `bee upkeep due --kind verify` is due on: `never_run` when a behavior with a check exists and nothing has passed, `map_gaps`, `related_change` (a behavior is `stale`), and `driver_failed` (the newest full record has a failure). An owner who wants upkeep asks in chat, so that needs no due row. The agent runs `bee verify upkeep`, which names in `next` the steps of the repair, and does them through the commands of bee. The skill `bee-verify-upkeep` stays locked; it is the deep audit that an owner types. A passed full record is a success too, so a project that runs full needs no skill to close it. A release tag stays an `info`.
- `bee upkeep record --kind verify --outcome <clean|changed|blocked> [--scope <a,b>] [--note <text>]` appends the audit row `verify-upkeep` with the commit, the scope and a digest of the condition. `clean` is refused while its scope has an open gap, a stale behavior or a failure or a missing check in the newest full record. A run with a scope is no success of the whole project.
- After `blocked`, the kind is not due while the digest of the condition is the same; `info` shows `blocked_pending`.

### Limits that the report must state

- Bee sees a change made outside bee only when bee runs again.
- Bee and the agent are one system user. An agent can write a decision or edit a page by hand. The comparison with the base shows a weaker page.
- The draft takes the words of the cell. Bee cannot tell if they are the words of the owner; the gate does that.
- Bee counts checks against criteria and names the criteria when there are fewer checks. It cannot tell if a check really shows its criterion; the verifier finds that.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/verify-pipeline/feature-map-plan.md | unverified | the planner, the stages and the map |
| docs/knowledge/areas/verify-pipeline/overview.md | suspect | the proof rules |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/verbs/verify/plan.rs` | duties, gaps and the weaker map |
| `packages/bee-rs/crates/bee/src/verbs/verify/map.rs` | the page reader |
| `packages/bee-rs/crates/bee/src/verbs/drivers/verify_brief.rs` | the block of the worker prompt |
| `packages/bee-rs/crates/bee/src/verbs/cells/handlers_close.rs` | the cap |
| `packages/bee-rs/crates/bee/src/onboard/apply.rs` | the render of verify-app |
| `packages/bee-rs/crates/bee/src/verbs/worktree/phases.rs` | the merge |
| `packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs` | when upkeep is due |
