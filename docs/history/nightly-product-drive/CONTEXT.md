# Nightly product drive — Context

**Feature slug:** nightly-product-drive
**Date:** 2026-12-08
**Shaping session:** complete (gate bypass full; the owner asked to stop the product drive before each deploy and to run it each evening, then said "thêm rồi check đi")
**Scope:** Small
**Domain types:** RUN

## Feature Boundary

A host deploy that bee-deploying writes runs the full product drive
(`drive --full` on the project's `control-*` script) before its first
`LIVE` step (deploy-verify-gate D1). The drive is slow. The owner runs a
deploy many times each day, so the drive makes each deploy slow. The
owner wants the full drive to run each evening on a schedule, and not
before a deploy.

Evidence (2026-12-08):

- `skills/bee-deploying/references/DEPLOY.template.md:33` has the drive
  as row 3, a `SAFE` row before the first `LIVE` row.
- `skills/bee-deploying/references/deploy.sh.template:46-67` runs the
  drive and stops the deploy on a non-zero exit.
- `skills/bee-deploying/SKILL.md:35-46` makes replay add the drive step
  back when the record or the script does not have it.
- `--skip-product-drive` covers only a project with no verify skill
  (deploy-verify-gate D7).
- `bee onboard` tells a project that its deploy does not drive the
  product (`onboard/notices.rs`, `deploy_drives_no_product`;
  deploy-verify-gate D5).
- beehive's own `scripts/release.sh` runs `control-bee smoke`, not the
  full drive. This feature does not change it.

## Locked Decisions

| ID | Decision | Rationale (only if it changes implementation) |
|----|----------|-----------------------------------------------|
| D1 | The deploy record and the deploy script that bee-deploying writes do not run the product drive. The `--skip-product-drive` flag goes away. This supersedes deploy-verify-gate D1, D2, D3 and D7. | The owner does not want the drive to make each deploy slow. |
| D2 | bee-deploying writes `scripts/nightly-drive.sh` from `references/nightly-drive.sh.template`. The script runs `drive --full` on the one `.bee/verify/verify-app/control-*` file. It writes the output to `.bee/logs/nightly-drive/<UTC stamp>.log`, writes one `ok` or `FAIL` line to `.bee/logs/nightly-drive/latest`, and exits with the drive exit code. No control script, or more than one, writes a `FAIL` line and exits 1. | `.bee/logs/` is in the bee gitignore block, so the logs never go into a commit. |
| D3 | bee-deploying offers a schedule for `scripts/nightly-drive.sh` at 22:00 local time: a systemd user service and timer on Linux, a crontab line on other systems. Installing the schedule changes the user's machine, so it waits for an explicit yes, like a `LIVE` step. | The owner wants the drive in the evening. |
| D4 | The deploy script prints the `latest` line of the nightly drive when that file exists, and continues. It never stops on it. | The owner still sees a red night before going live, at no time cost. |
| D5 | Replay removes the drive step from an existing record and script, reports the edit, and offers the nightly script and schedule. When a project release script or deploy skill owns the deploy, replay does not edit it: it tells the user and asks. | Replay used to add the step back, so a hand edit did not stay. |
| D6 | `bee onboard` no longer reports the "deploy goes live without driving the product" notice. `deploy_drives_no_product` and `DEPLOY_DRIVES_NO_PRODUCT_NOTICE` go away. This supersedes deploy-verify-gate D5. | A deploy without the drive is now the correct shape. |
| D7 | The `drive --full` exit code contract (0 pass, 1 a feature failed, 2 unknown entry point) stays. The nightly script reads it in place of the deploy script. | The control scripts do not change. |

## Read set

| Kind | Path |
|------|------|
| Knowledge | docs/knowledge/areas/onboarding/host-project-artifacts.md |
| Knowledge | docs/knowledge/areas/verify-pipeline/overview.md |
| Code | packages/bee-rs/crates/bee/src/onboard/notices.rs |
| Code | packages/bee-rs/crates/bee/src/onboard/templates.rs |
