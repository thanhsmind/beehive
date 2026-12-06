# Bee fleet upgrade to 2.129.0 — report (task t-b7c8ad, 2026-12-06)

- Board tracking: **BEEHIVE-355**.
- Corrected: 2026-12-06, task t-66b1a3 (after diagnosis t-2bd996 / #321). See "Pending" for the valid procedure.
- Proof path: this file; code anchors `packages/bee-rs/crates/bee/src/onboard/source.rs:133-160,494`, `onboard/apply.rs:752-768`, `hooks/state_sync.rs:505-514`.

## Target stable release

- Target: **v2.129.0** (`bee 2.129.0`). GitHub release `Latest`, `isPrerelease=false`, `isDraft=false`, published 2026-12-05T13:54:11Z.
- Tag `refs/tags/v2.129.0` on origin = `07a4f16f8dc380006409f6a68742bc4ed354d21a`.
- Assets: 5 platform binaries + `SHA256SUMS`. Linux x86_64 asset SHA256 `6621fdf1ed04dba7dd6d3ee09dc82aff67b0a4859d0bd335352cf8f5f4bed839` (sha256sum -c OK).
- Fleet source `beehive@main b66475470`: the only non-`.bee` diff from v2.129.0 is one history report (`docs/history/release-2-129-0/reports/rel21290-1c.md`). Shipped payload = v2.129.0.

## Updated

| Repo | Old → New | Command | Result |
|---|---|---|---|
| beehive (`.bee/bin/bee`) | 2.128.0 → 2.129.0 | `gh release download v2.129.0 -p bee-x86_64-unknown-linux-gnu -p SHA256SUMS` + `sha256sum -c` + atomic `mv` into `.bee/bin/bee` | `bee version` = 2.129.0; `bee doctor --runtime claude` overall `ready`; `bee status` onboarding bee 2.129.0 / plugin 2.129.0 / drift false; `control-bee smoke` green 9/9 (evidence `~/.local/state/bee-verify/evidence/smoke-20261206-142441-2605980`). Full cargo suite not re-run: no code change, the 2.129.0 release ran it. |

## Already current

- beehive onboarding (`.bee/onboarding.json`) was already 2.129.0 (fleet dry run: `skipped — bee source`, version 2.129.0). Only the binary lagged.
- No user-level bee plugin in Claude or Codex (`claude plugin list --json`, `codex plugin list`: no bee row). Distribution is repo-copy per repo.

## Pending — upgrade per repo (cross-project guard: beehive cannot write other repos)

> **Correction (t-66b1a3, after t-2bd996 / #321).** The first version of this report told the owning leader to run `waggledance bee upgrade` in its own repo (old step 3). That step is wrong. The owning leader is a live bee session in its own repo. Thus the fleet tool skips that repo with "live bee session". Use the procedure below. The old procedure is not valid.

Procedure per repo:

1. **Owning leader — preflight only, in its own repo.** wd steers the existing leader run (`follow_up_of`). wd does not open a new dispatch.
   - `git status`: stop when there are staged changes or edits in the listed bee files.
   - Confirm no `doing` or stuck cell, no herded worker, and no other live session.
   - Mail `READY` or `BLOCKED <reason>` to wd.
   - End the turn, then run `.bee/bin/bee state session release`. This releases only the leader's own maintenance session.
   - The leader does NOT run `waggledance bee upgrade` and does NOT replace the binary.
2. **Operator outside the repo (wd, no session in that repo) — per READY repo.**
   - Stable payload check first: `git -C <beehive> diff --name-only v2.129.0 -- packages skills .claude-plugin .codex-plugin` is empty, and `sha256sum <beehive>/.bee/bin/bee` = `6621fdf1ed04dba7dd6d3ee09dc82aff67b0a4859d0bd335352cf8f5f4bed839`. Stop on any difference.
   - Dry run: `waggledance bee upgrade --project <id> --json`.
   - Apply only when the dry run shows no "live bee session" skip and no guard block: `waggledance bee upgrade --project <id> --apply` (add `--skillstation` only when the repo already uses skillstation hub skills).
   - When the dry run still shows "live bee session", a session is still live there (possibly a business worker). Wait and dry-run again. Never force, override, or change a guard.
3. **Owning leader — follow-up verify.** `.bee/bin/bee version` = 2.129.0; `.bee/bin/bee doctor --runtime claude` is not `blocked`; `.bee/bin/bee status --json` shows onboarding drift false; the repo's own `commands.test` or verify passes when declared.

Own maintenance session vs business session: the owning leader releases only its own session (step 1). Nobody releases or overrides any other live session (business worker, user session). That repo waits.

No business code, no push, no deploy.

### Payload source: not pinned, stable now

- The fleet tool does not pin the payload to a tag or a hash. It uses the beehive working tree (`source_root` head `b66475470`, `source_dirty: true`). `bee onboard` reads templates from the source checkout (`packages/bee-rs/crates/bee/src/onboard/source.rs:133-160`) and copies the running binary (`onboard/apply.rs:752-768`). Its identity check only compares the two plugin manifest versions (`source.rs:494`).
- beehive `main` is dirty with docs and bee state only. The payload is still stable 2.129.0, proved on 2026-12-06 (t-2bd996):
  - `git rev-parse v2.129.0^{commit}` = `07a4f16f8dc380006409f6a68742bc4ed354d21a`.
  - `git diff --name-only v2.129.0 HEAD | rg -v '^(\.bee/|docs/)'` = empty.
  - `sha256sum .bee/bin/bee` = `6621fdf1…bed839` = the published Linux asset.
- This proof holds only while beehive `main` does not change `packages/`, `skills/`, or the plugin manifests. The operator repeats the stable payload check before each apply (step 2).
- Do not checkout, reset, commit, or discard the dirty files in beehive to "clean" the source. The docs-only dirt does not change the payload.

### Known errors and limits

- **Own error (beehive leader, #288).** The old step 3 made each owning leader's own live session block its upgrade. The fleet dry run after #288 showed 30 projects skipped with "live bee session" (28 of the 29 dispatched repos, plus agent-works and waggledance). Before, the same repos showed "files to change". The error is recorded with `bee mailbox reflect`.
- **Unverified waggledance behavior.** No test proves that the released waggledance build honors bee's `released` session mark. It possibly checks only heartbeat age. The cross-project guard blocks a read of waggledance code from beehive. bee's stale window is 900 s; the fallback is to wait 15 minutes after the leader is idle, then dry-run again. The waggledance leader owns this question.
- **Coordination.** wd gave the waggledance leader task t-5b6f7a to coordinate the 4 READY candidates (anphanext-landingpages, haw-2026-imexpharm, haw2026oppo, deployer-tools) through the valid procedure. Do not dispatch a second upgrade for these repos.
- **happinessatwork: not fully verified.** The fleet dry run shows `up_to_date` 2.129.0 (binary 2.129.0). wd reports that `bee doctor` shows no hooks there, and that this condition existed before the upgrade. The owner decision is pending. Do not count this repo as fully verified.

| Project id | Path | Branch | Current | Files to change |
|---|---|---|---|---|
| 360lea | /mnt/data/Projects/anphabe/360lea | main | 2.127.0 | 13 |
| happinessatwork | /mnt/data/Projects/anphabe/happinessatwork | v12.2025 | 2.127.0 | 13 |
| docker-deployer | /mnt/data/Projects/anphabe/docker-deployer | main | 2.123.0 | 27 |
| vnbptw-mapcompany | /mnt/data/Projects/anphabe/vnbptw-mapcompany | main | 2.127.0 | 12 |
| resonancecalendar | /mnt/data/Projects/goglbe/resonanceCalendar | main | 2.111.0 | 97 |
| haw-dashboard | /mnt/data/Projects/anphabe/haw-dashboard | pnj | 2.127.0 | 12 |
| mcp-gateway | /mnt/data/Projects/tools/mcp-gateway | main | 2.127.0 | 12 |
| mcp-go | /mnt/data/Projects/tools/mcp-go | main | 2.127.0 | 13 |
| cafe-videos | /mnt/data/Projects/goglbe/cafe-videos | main | 2.127.0 | 12 |
| beehive-editor | /mnt/data/Projects/tools/beehive-editor | vn-editor | 2.127.0 | 12 |
| anphanext-surveys | /mnt/data/Projects/anphabe/anphanext-surveys | main | 2.127.0 | 12 |
| haw2026oppo | /mnt/data/Projects/anphabe/HAW/haw2026oppo | main | 2.127.0 | 12 |
| obsidian | /mnt/data/Projects/goglbe/obsidian | main | 2.127.0 | 12 |
| haw-2026-imexpharm | /mnt/data/Projects/anphabe/HAW/haw-2026-imexpharm | main | 2.127.0 | 18 |
| deployer-tools | /mnt/data/Projects/anphabe/deployer-tools | main | 2.127.0 | 12 |
| co-hoc-tinh-hoa | /mnt/data/Projects/refs/co-hoc-tinh-hoa | main | 2.127.0 | 12 |
| survey-platform | /mnt/data/Projects/goglbe/survey-platform | main | 2.127.0 | 13 |
| anatomy-goglbe | /mnt/data/Projects/goglbe/anatomy-goglbe | main | 2.127.0 | 12 |
| learning-ideas | /mnt/data/Projects/goglbe/learning-ideas | master | 2.127.0 | 12 |
| cloudflare-proxy | /mnt/data/Projects/anphabe/cloudflare-proxy | main | 2.127.0 | 12 |
| landingpages | /mnt/data/Projects/goglbe/marketing/landingpages | master | 2.108.0 | 104 |
| anphanext-landingpages | /mnt/data/Projects/anphabe/anphanext_landingpages | main | 2.127.0 | 12 |
| anphabe-goglbe | /mnt/data/Projects/anphabe/anphabe-goglbe | main | 2.127.0 | 15 |
| happyfarm | /mnt/data/Projects/goglbe/happyfarm | main | 2.127.0 | 12 |
| goglbe-tools | /home/thanhsmind/Projects/goglbe/goglbe-tools | main | 2.127.0 | 12 |
| anphabe-bi-dashboard | /home/thanhsmind/Projects/anphabe/anphabe-bi-dashboard | main | 2.127.0 | 12 |
| a-blog | /home/thanhsmind/Projects/anphabe/a-blog | main | 2.127.0 | 12 |
| memorypad | /home/thanhsmind/Projects/goglbe/memorypad | main | 2.127.0 | 12 |
| jarvis | /home/thanhsmind/Projects/goglbe/jarvis | main | 2.127.0 | 12 |

## Blocked — live bee session (do not replace binary under live work)

| Project id | Path | Current | Reason |
|---|---|---|---|
| agent-works | /mnt/data/Projects/goglbe/agent-works | 2.127.0 | fleet tool: live bee session — upgrade after that session ends |
| waggledance | /home/thanhsmind/Projects/goglbe/waggledance | 2.112.0 | fleet tool: live bee session — upgrade after that session ends |

## Blocked — unregistered repos not scanned

- A scan of `/mnt/data/Projects` and `/home/thanhsmind/Projects` for `.bee/onboarding.json` was refused by the cross-project guard (root contains `/mnt/data/Projects/PKM`). Not bypassed. Needs wd (or a session allowed there) to run the path scan, or the owner adds the roots to `guards.cross_project_allow`.

## Not using bee (registered, no bee install)

Evidence: fleet dry run reports `no bee` (no bee onboarding in the repo root). Registry presence or last_seen not counted as usage.

| Project id | Path |
|---|---|
| luka-loop | /mnt/data/Projects/tools/Luka-Loop |
| pibot | /mnt/data/Projects/refs/PiBot |
| haw-client-dashboard | /mnt/data/Projects/anphabe/haw-client-dashboard |
| v-artex | /mnt/data/Projects/refs/V-ARTEX |
| forgent | /mnt/data/Projects/refs/forgent |
| openmausbot | /mnt/data/Projects/refs/OpenMausBot |
| kittentts | /mnt/data/Projects/tools/KittenTTS |
| skillstation | /mnt/data/Projects/tools/skillstation |
| paperclip | /mnt/data/Projects/refs/paperclip |
| webform-behaviour | /mnt/data/Projects/anphabe/survey-module/webform-behaviour |
| design-os | /mnt/data/Projects/goglbe/design-os |
| llm-wiki | /mnt/data/Projects/goglbe/llm-wiki |
| pkm | /mnt/data/Projects/PKM |
| piggery | /mnt/data/Projects/refs/slp/piggery |

Counts (first dry run, #288): registered 46; pending 29; live-blocked 2; no bee 14; bee source 1.

Counts (dry run after #288, t-2bd996): live bee session 30; no bee 14; up_to_date 1 (happinessatwork, not fully verified); bee source 1. The 30 skips come from the old step 3 (see "Known errors and limits").
