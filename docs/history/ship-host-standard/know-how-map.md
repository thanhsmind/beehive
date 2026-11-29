# Know-how classification map

One row per bullet/item in `docs/history/ship-host-standard/memory-source.md`:

| Source line(s) | Item summary | Classification | Target |
|---|---|---|---|
| L13 | `dispatch prepare` refuses in worktree; run from main; herding `--cwd <wt>` needs no worktree cwd | playbook | `worktree session vs main control plane` |
| L14 | Test-writing cell must cite `contract:<name>` decision (`CONTRACT_UNCITED`) | fix-line | `verbs/cells/handlers_write.rs` (already in refusal; dropped) |
| L15 | `bee cells cap` needs `--report`/`--report-file`, `--files`, proof result, exact `verify` command | fix-line + playbook | `verbs/cells/handlers_close.rs` + `cap and finish` |
| L16 | `bee cells leader-check --file` payload: answers per must_have/file, bare path in `files_changed`, exists on disk | fix-line + playbook | `verbs/cells/leader_check.rs` + `leader-check` |
| L17 | Main write guard refuses `/tmp` and other worktrees; use `--stdin` or `.bee/workers/` | playbook | `worktree session vs main control plane` |
| L18 | Background `cd <wt> && ... 2>/file` refused / exit 144; run long verifies in foreground | playbook | `worktree session vs main control plane` |
| L20a | After `bee worktree new`, run `bee state start-feature --feature <f> --as-lane` from worktree before `route`/`gate` | playbook | `plan and gate` |
| L20b | Settle uncapped herding worker with `bee cells finish --from-job` | playbook | `cap and finish` |
| L21 | Main write guard refuses `$VAR` targets, `cd X && write`, `/tmp`; use `.bee/tmp/<dir>/<file>` | playbook | `worktree session vs main control plane` |
| L22a | Scoped cargo test verify uses `--bin bee` / `--test <file>`, not `--lib` | beehive-only | `docs/history/ship-host-standard/beehive-only.md` |
| L22b | Run `bee test` once in worktree before `bee worktree merge` | playbook | `merge and close` |
| L23 | Never run cargo cell workers while `scripts/release.sh` runs | beehive-only | `docs/history/ship-host-standard/beehive-only.md` |
| L24 | Clear stale reservation with `bee reservations release` | playbook | `worktree session vs main control plane` |
| L25 | Git guard in main refuses merge/checkout while sessions live; `.bee/onboarding.json` conflict + `bee dev regen` | playbook | `merge and close` |
| L26 | Release cell dispatch flags (`--kind gather --role deploy --stage deployment`); `.bee/tmp/oc11816/bin` | playbook + stale | `release lane` (oc11816 PATH note dropped as stale) |
| L28a | Reinstall `.bee/bin/bee` from `$CARGO_TARGET_DIR/release/bee`, grep binary | beehive-only | `docs/history/ship-host-standard/beehive-only.md` |
| L28b | `bee feature finish` from worktree refuses; exit worktree then merge/finish from main | playbook | `merge and close` |
| L28c | Judge dispatch (`--kind reviewer --role review`) + `bee cells judge-record --from-text` | playbook | `cap and finish` |
| L30a | `leader-check` answers for file paths; release cap `--report-file` with URL in `tests` | playbook | `leader-check` + `release lane` |
| L30b | Run `bee test` and `scripts/release.sh` with private `CARGO_TARGET_DIR` | beehive-only | `docs/history/ship-host-standard/beehive-only.md` |
| L30c | Start release lane on main with `bee state start-feature --feature release-X --mode tiny --as-lane` | playbook | `release lane` |
| L30d | Team role models (`team.*`) in `config.local.json` are guard-locked | fix-line | `verbs/config.rs` (already in refusal) |
| L32a | Shared `CARGO_TARGET_DIR` `PI_GUARD_FILES` stale cache; `bee test` dirties `timings.jsonl` | beehive-only | `docs/history/ship-host-standard/beehive-only.md` |
| L32b | `leader-check` refuses globs in `--files`; `bee audit log --kind leader-check-deferral`; `requirement` = must_have text | fix-line + playbook | `verbs/cells/leader_check.rs` + `leader-check` |
| L34a | Run `leader-check` from worktree when artifacts not in main; build payloads in `.bee/workers/lc/<id>.json` | fix-line + playbook | `verbs/cells/leader_check.rs` + `leader-check` |
| L34b | Dirty tracked file in main blocks merge: stash, `bee worktree merge --detached`, pop | playbook | `merge and close` |
| L36a | Cell ids collide with archived cells; pick fresh prefix before gate | playbook | `plan and gate` |
| L36b | Advisor/hat dispatch needs `--stage <role>` with v2 role plan | playbook | `worktree session vs main control plane` |
| L36c | Settle uncapped herded worker with `cells finish --from-job ... --sync-ack` | playbook | `cap and finish` |
| L36d | After ExitWorktree, run `bee state session bind` alone first | playbook | `worktree session vs main control plane` |
| L38a | Backticked bee commands in `plan.md` must pass CLI-shape guard | playbook | `plan and gate` |
| L38b | From worktree, control verbs run as `cd <main> && ...`; multi-command scripts in `.bee/tmp/` | playbook | `worktree session vs main control plane` |
| L38c | Herded worker stops on any `dispatch` verb (even `--help`); name allowed verbs in brief | playbook | `worktree session vs main control plane` |
| L38d | Judge `NEEDS_REVISION` minor fix cap uses `--override-judge` | fix-line | `verbs/cells/handlers_close.rs` (already in refusal; dropped) |
| L38e | `feature finish` from worktree only stamps | stale | dropped (`feature_group.rs` now refuses from worktree) |
| L38f | Close `doc-deferral` flags "deferred", "until", "later" in `CONTEXT.md` and concepts | playbook | `merge and close` |
| L38g | Host CLI-shape guard scans heredoc text for bee commands | playbook | `worktree session vs main control plane` |
| L40a | `bee gate --merge` door order (`plan-conflicts` -> `## Read set` -> `gate --preview` with `roster_sha256`) | playbook | `plan and gate` |
| L40b | `cells add` refuses before gate; requires `verify` and `must_haves.truths` | playbook | `plan and gate` |
| L40c | `bee decisions log` refuses "later" without `--trigger` | fix-line | `verbs/decisions/verbs_read.rs` (already in refusal; dropped) |
| L40d | Write scratch JSON with Write tool; inline heredocs refused by worktree guard | playbook | `worktree session vs main control plane` |
| L42a | Nested `git clone` under `.bee/tmp/` blocks `feature start`; copy as plain files | playbook | `worktree session vs main control plane` |
| L42b | Switch between two worktrees: ExitWorktree keep, then EnterWorktree path | playbook | `worktree session vs main control plane` |
| L42c | `bee dispatch wave --run` runs herded workers with `--cwd` from any checkout | playbook | `worktree session vs main control plane` |
| L42d | Leader's fix on reopened cell needs `dispatch prepare --claim` worker to cap | playbook | `cap and finish` |
| L42e | Capped cell holding reservations blocks next claim on same file | playbook | `cap and finish` |
| L42f | `registry_payload.json` / `.bee/onboarding.json` merge; `bee dev regen` | beehive-only | `docs/history/ship-host-standard/beehive-only.md` |
| L42g | Prompt template change needs `supported_vars_for` in `prompt.rs` | beehive-only | `docs/history/ship-host-standard/beehive-only.md` |
| L44a | Path-scoped `git commit -- .claude/skills`; `bash scripts/install.sh` | beehive-only | `docs/history/ship-host-standard/beehive-only.md` |
| L44b | Worktree guard refuses `alias`; run `bee skillstation alias` from main | beehive-only | `docs/history/ship-host-standard/beehive-only.md` |
| L46a | `scripts/release.sh` needs `BEE_DISPATCH_ID`; commit release docs before deploy prepare; `leader-check-deferral` + `feature-local` D1 | beehive-only + playbook | `beehive-only.md` + `release lane` |
| L46b | Hub republish (`skillstation skill commit`), `skillstation alias`, parallel `claude -p` evals | beehive-only | `docs/history/ship-host-standard/beehive-only.md` |
| L48a | Herded worker stops on `bee dispatch --help`; put allowed commands in brief | playbook | `worktree session vs main control plane` |
| L48b | `bee dev regen` in worktree re-renders `.claude/skills`; restore before commit | beehive-only | `docs/history/ship-host-standard/beehive-only.md` |
| L48c | New slice of frozen plan: unapprove, rewrite preview packet, `plan-rev bump`, conflicts, preview, commit, re-approve, `cells add` | playbook | `plan and gate` |
| L48d | Checker cells need non-empty `files` and `contract:` decision | playbook | `plan and gate` |
| L48e | `worktree merge` auto-commits `.bee/config.json`; stray `plan.md` in main blocks merge | playbook | `merge and close` |
| L50a | Release cell registration via `bee state worker add` and `cells finish --proof-result green:live` | playbook | `release lane` |
| L50b | Cap after principles-arm prepare needs `--principle-used` or `--no-principle-used` | fix-line | `verbs/cells/handlers_close.rs` (already in refusal; dropped) |
| L50c | Add `--cwd <main>` for main-checkout checker | playbook | `worktree session vs main control plane` |
| L50d | Write `<feature> D<n>` on one line in concepts | playbook | `merge and close` |
| L50e | Brief herded worker to run only cell filter, not full suite | playbook | `worktree session vs main control plane` |
| L52a | `gate --name uat --actor auto` refused; use `bee audit log --kind uat-deferral` | playbook | `merge and close` |
| L52b | `gate --merge --actor auto` needs `--bypass-level full --reason` | playbook | `plan and gate` |
| L52c | Release lane `plan-conflicts` derive/verdict with `--lane` | playbook | `release lane` |
| L67-71 | Worktree guard refuses `$X`, `$(...)`, heredocs, loops, `git`, `bind`, `/tmp` | playbook | `worktree session vs main control plane` |
| L73-79 | Worktree vs main verb table (`dispatch`, `claim`, `session bind` vs `add`, `finish`, `leader-check`, `gate`, `close`) | playbook | `worktree session vs main control plane` |
| L81-87 | `judge-verdict/1` `checks[].id`; `leader-check/1` requirements; commit frozen `plan.md` via `git -C`; `worktree merge` refuses dirty tree | playbook | `cap and finish` / `leader-check` / `merge and close` |
| L89-94 | `gate --preview` hashes worktree `plan.md`; one anchor per claims row; herding wave from main with `--cwd` | playbook | `plan and gate` |
| L96-100a | `pwsh` / `.sh` + `&&` in `cells cap --report` refused by worktree guard | playbook | `worktree session vs main control plane` |
| L99 | `cells cap --report-file` refused by CLI-shape guard | stale | dropped (`cli_shape.rs` now accepts `--report-file`) |
| L111-118 | Cheapest leader loop: stay in main, EnterWorktree only for `docs/history`, `dispatch prepare --json`, `herding run --task-file` | playbook | `worktree session vs main control plane` |
| L120-129 | Worktree carries committed `.bee/config.json`; change role models in main before `feature start` or use `--kind advisor` | playbook | `worktree session vs main control plane` |
| L140-144a | `bee close` impact door blocks on raw decision ids outside `docs/history/<feature>/`; cite `CONTEXT.md` D-numbers | fix-line | `verbs/drivers/close.rs` |
| L144b | Timed-out paseo-run worker: strip comments, re-run proof, commit with `cell: <id>`, `cells finish --report-file` | playbook | `cap and finish` |
| L155 | `guards.cross_project_allow` is governed (`bee config set` refuses; user hand-edits `.bee/config.json`) | fix-line | `verbs/config.rs` |
| L157 | `~/Projects/refs/cursor-plugins/pstack` path no longer exists | stale | dropped |
| L168-172 | Authoring skillstation hub skill from beehive (`.bee/tmp/<id>/`, `skillstation skill commit`) | beehive-only | `docs/history/ship-host-standard/beehive-only.md` |
