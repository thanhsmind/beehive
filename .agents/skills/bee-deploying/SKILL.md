---
name: bee-deploying
description: >-
  Learn, record and replay how one host project deploys, stopping before any live step. Use when the user says deploy, release or ship for their project, or asks to record how it deploys. Not for the bee repo's own release, which scripts/release.sh owns.
---

# bee-deploying

One project, one way to deploy, written down once. The skill has two
branches. Pick the branch first, every time.

## Step 0: Find the record

Look, in this order, from the project root:

1. `docs/DEPLOY.md`
2. A `## Deploy` or `## Release` section in `CLAUDE.md` or `AGENTS.md`
   that names a script.
3. `scripts/deploy.sh` or `scripts/release.sh`

Found one: go to **Branch A (Replay)**. Found none: go to **Branch B (Learn)**.

A project-specific deploy skill or release script beats this skill.
Point at it and follow it; never write a second path beside it. The
record still owns *which* target, tag and environment; the other skill
or script owns *how* the command runs.

## Branch A: Replay

1. Read the record fully and note the date in its header. When a CI
   workflow, `Dockerfile`, `docker-compose*.yml`, `Makefile`,
   `package.json` or platform file (`fly.toml`, `vercel.json`,
   `Procfile`) changed after that date, say so in one line and check
   the drifted step before you run it.
2. Check that the record and `scripts/deploy.sh` do not run the product
   drive. A drive step is a row or a line that runs
   `drive --full` on `.bee/verify/verify-app/control-<app>`, or a
   `--skip-product-drive` flag. When either has one, remove it from both in
   this turn, renumber the record rows, and report the edit. When a project
   release script or deploy skill owns the deploy (Step 0), do not edit it:
   tell the user it has a drive step and ask. Then offer
   `scripts/nightly-drive.sh` and its schedule (see **Nightly drive**) when
   the project does not have them. Never install the schedule without an
   explicit yes.
3. Run the **Preconditions**. A red precondition stops the deploy:
   report it, never patch around it.
4. Run the **Steps** in order. Before each `LIVE` step, show the exact
   command and wait for the user's yes. One yes covers one command,
   never the next.
5. Run **Verify** and report its fresh output.
6. When reality disagreed with the record (a step failed, or the user
   typed something the record did not say), fix the record in the same
   turn.

## Branch B: Learn

Goal: one working deploy, then a record good enough that Branch A needs
no memory of this session.

### B1. Read before you ask

| File | Tells you |
|---|---|
| `.github/workflows/*`, `.gitlab-ci.yml`, `Jenkinsfile` | Deploy on push or tag? Which branch or tag pattern? |
| `Dockerfile`, `docker-compose*.yml` | Image build, registry, service names |
| `package.json` scripts, `Makefile`, `justfile`, `Taskfile.yml` | Named build, test and deploy targets |
| `fly.toml`, `vercel.json`, `netlify.toml`, `render.yaml`, `app.yaml`, `serverless.yml`, `wrangler.toml` | Hosted platform and its CLI |
| `.env.example`, `.env.*.example` | Required variables, names only |
| `README*`, `docs/*deploy*`, `docs/*release*` | Human steps already written |
| `scripts/*` | Half-written deploy scripts |
| `git tag --sort=-v:refname`, top 5 | Tag format and release cadence |

Never open `.env`, `*.pem`, `*.key`, `credentials*` or `secrets*`. Name
them as required inputs instead.

### B2. Ask only the gaps

One round of questions, only for what the files did not answer:

- Target: where does it go (host, platform, server alias)?
- Environments: staging and production, or production only?
- Trigger: tag, branch push, manual command, or a button in a UI?
- Secrets: which variables or key files, and where they live. The
  place, never the value.
- Manual steps: clicks, a CI wait, a migration, a cache clear.
- Rollback: how to undo. "Redeploy the previous tag" is a valid answer.
- Done check: URL, health endpoint, version string or log line.

### B3. Walk one deploy together

Show each command before it runs. Every step that touches a live
environment is `LIVE` and waits for the user's yes for that exact
command. Record each step as it succeeds, with its real output shape. A
failed step is fixed or marked manual, never skipped in silence.

When the user wants the record and no deploy now, build it from B1 and
B2 and mark it `UNTESTED` in the header. Branch A then asks harder until
a real run removes that mark.

### B4. Write the record

1. `docs/DEPLOY.md` from `references/DEPLOY.template.md`: header with
   date and `TESTED` or `UNTESTED`; Target, Preconditions, Steps (each
   `SAFE` or `LIVE`), Nightly drive, Verify, Rollback, Gotchas.
2. `scripts/deploy.sh` from `references/deploy.sh.template`, for the
   steps that are safe to automate: `set -euo pipefail`; environment and
   version as arguments; refuse a dirty tree unless `--allow-dirty`;
   each `LIVE` command prints and asks `Continue? [y/N]` unless `--yes`;
   before the first `LIVE` command it prints the last nightly drive line
   and continues.
   Nothing safe to automate: write no script and say why in the record.
3. `scripts/nightly-drive.sh` from `references/nightly-drive.sh.template`,
   when the project has one control script under
   `.bee/verify/verify-app/`. Write it as it is, with no edit.
4. A short section appended to `CLAUDE.md`, or `AGENTS.md` when that is
   the project's file:

   ```markdown
   ## Deploy

   When asked to deploy or release, follow `docs/DEPLOY.md`
   (script: `scripts/deploy.sh <env> <version>`). Every `LIVE` step
   waits for an explicit yes.
   ```

When the project runs bee, the test step of the record is
`bee test --affected --base <last release tag>`, and `bee deep-verify check`
is a step that warns about risky code with no deep run. Put no deep check in a
deploy unless the user asks, because it runs apart (`bee-deep-verify`).

Report the paths. Do not commit them unless the user asks.

### Nightly drive

The full product drive does not run in a deploy. `scripts/nightly-drive.sh`
runs `drive --full` on the one `control-*` script each day at 22:00 local
time. It writes the output to `.bee/logs/nightly-drive/<UTC stamp>.log` and
one `ok` or `FAIL` line to `.bee/logs/nightly-drive/latest`. It exits with
the drive exit code. With no control script, or more than one, it writes a
`FAIL` line and exits 1. The deploy script prints the `latest` line and
continues. It is part of the full proof; `bee verify full` runs the mapped
checks by hand before a release.

Installing the schedule changes the user's machine. Show the files and
wait for an explicit yes, as for a `LIVE` step.

On Linux, a systemd user unit pair. Replace `<repo>` with the absolute
project path.

`~/.config/systemd/user/bee-nightly-drive.service`:

```ini
[Unit]
Description=bee nightly product drive

[Service]
Type=oneshot
WorkingDirectory=<repo>
ExecStart=/usr/bin/env bash scripts/nightly-drive.sh
```

`~/.config/systemd/user/bee-nightly-drive.timer`:

```ini
[Unit]
Description=bee nightly product drive at 22:00

[Timer]
OnCalendar=*-*-* 22:00:00
Persistent=true

[Install]
WantedBy=timers.target
```

Enable it with `systemctl --user enable --now bee-nightly-drive.timer`.

On other systems, one crontab line:

```
0 22 * * * cd <repo> && bash scripts/nightly-drive.sh
```

## Hard rules

- A `LIVE` step never runs without a fresh yes from the user for that
  exact command. `--yes` on the script is the user's choice, never the
  agent's.
- The nightly drive schedule is installed only after an explicit yes
  from the user. Never enable the timer or edit the crontab without it.
- Never read, print or copy a secret value. Names only.
- Never deploy a dirty working tree or an unpushed commit unless the
  user says so for that run.
- The record is the single source of truth. When reality and the
  record disagree, fix the record in the same turn.
- Report the whole result: what ran, what was skipped, what is
  `UNTESTED`.
- Close with a capture line: a settled deploy fact goes to
  `bee decisions log` when the project runs bee, otherwise to a Gotchas
  line in the record.
