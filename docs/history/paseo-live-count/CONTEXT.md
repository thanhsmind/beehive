# paseo-live-count — CONTEXT

## Problem

`bee herding run` refuses each worker with `limits.unverifiable` on a host that has Paseo and no herdr or tmux server. Observed twice on 2026-12-23 with live 1 and limit 12 (request sup-20261223-5b96).

`bee herding occupancy --json` gives `{"count":1,"source":"fallback"}` on the same host while the Paseo daemon answers.

## Cause

- `ls_label_argv("bee_job")` (`herding/paseo.rs`) builds `paseo ls --global --label bee_job --json`. Paseo 0.22.4 refuses a label with no value: `INVALID_LABEL`, exit 1.
- `paseo_live_ids` (`herding/wave.rs`) changes that error into `None`. With no herdr or tmux list, the count uses the timer fallback, and `limits_refusal` refuses a fallback count when `herding.limits.concurrency` is set.
- `mark_orphans_with_paseo` (`herding/mailbox.rs`) and the untracked-agent list of `bee herding status` (`herding.rs`) make the same call. `FailFastPaseoCli` then refuses every subsequent call of the same command, so the error also stops `paseo inspect`.
- A second fault: `bee herding occupancy` adds the Paseo ids only when a herdr or tmux list exists. On a host with Paseo only, it shows the fallback even when the Paseo list is readable.

## Decisions

- D1. bee lists all Paseo agents with `paseo ls -a --global --json` and sends no label filter. Each caller already selects by agent id or by the label in the row. Contract `paseo-live-count`.
- D2. `-a` is necessary: without it, 0.22.4 leaves out background agents, and a live background worker would look missing. `-a` also gives archived agents, so each caller drops the rows with an archive date.
- D3. `bee herding occupancy` and the limit check of `bee herding run` use the same merge of pane ids and Paseo ids. When no list is readable, the answer stays `fallback`.
- D4. The orphan sweep keeps its condition: it runs only when a pane list is readable.
- D6. An agent with status `closed` or `error` is not a live worker. bee already reads these two words as dead in `paseo inspect`. On 2026-12-23 this host had 3 unresolved ledger workers and Paseo showed all 3 as `closed`, so the count was 3 and the true number was 0. An agent with no known status still counts, so the limit errs to fewer workers.
- D5. The label form `key=value` stays for the search of one job after a failed spawn. 0.22.4 accepts it.

## Read set

| Kind | Path |
|---|---|
| Knowledge | `docs/knowledge/areas/bee-herding/the-paseo-channel.md` |
| Code | `packages/bee-rs/crates/bee/src/herding/paseo.rs` |
| Code | `packages/bee-rs/crates/bee/src/herding/wave.rs` |
| Code | `packages/bee-rs/crates/bee/src/herding/mailbox.rs` |
| Code | `packages/bee-rs/crates/bee/src/herding.rs` |
