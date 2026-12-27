---
name: bee-verifying
description: >-
  Generate a project-local verify-app skill that drives the real product like a user and prove it end to end. Use ONCE per repo with no way to prove behavior: no test command, or a request for a drive harness or a way to run the app. Not for auditing one (bee-verify-upkeep).
disable-model-invocation: true
metadata:
  version: '0.1'
  ecosystem: bee
  dependencies:
    bee-cli:
      kind: command
      command: .bee/bin/bee
      missing_effect: degraded
      reason: The generated skill is source under `.bee/verify/`; the vendored bee binary is what renders it into every runtime skill home. Absent, the generated skill still exists and still runs, but only the runtime whose home was written by hand can see it.
---

# Verifying — generate the skill that drives the real app

Every serious project needs a scripted way to drive the real app and prove
behavior: launch it, exercise a feature the way a user would, and capture
evidence. This skill generates that as a project-local skill, once per repo.
You write the generator's output for the next agent, not for a human: it will
be read cold, mid-task, by an agent that has never seen the app.

## Where the generated skill lives

The generated skill is **source** under `.bee/verify/verify-app/`. That path is
a constant. The name is `verify-app` in every repo — never a per-project name,
and never `bee-` prefixed, because bee prunes any `bee-*` skill it does not own
itself. Content differs per project; the name never does, and the app's identity
lives in the skill's `description`, which is what routing reads. bee renders the
source into every runtime skill home — `.claude/skills/` and `.agents/skills/` — the
same way the `bee-*` skills are rendered. One
generation serves every runtime.

Onboarding seeds a scaffold there: a `SKILL.md` that says the project has no
driver, and `features/README.md`. Bee then fills the map from the work. Start
from that scaffold and keep its map: the index and each page that bee wrote.
The scaffold has `disable-model-invocation: true`. When the generated
`SKILL.md` has a driver, remove that line from it.

Two rules follow from that, and both hold for the rest of this skill's life:

- Write and edit only the source under `.bee/verify/verify-app/`. The rendered
  copies are bee's output; a hand edit there is lost at the next
  `bee onboard --verify-only --apply`.
- After any edit to the source, run `bee onboard --verify-only --apply` to
  re-render (it needs no bee checkout), so every runtime sees the same bytes.

## 1. Interview the repo, not the user

Answer these from the codebase and only ask the user what you cannot observe:

- **Surface:** what does a user actually touch? A web UI, a CLI/TUI, a desktop
  app, an API, a mobile app, a library? A repo can have several; pick the
  primary one and note the rest.
- **Run:** how does the app start locally? Prefer the repo's own documented dev
  command (package scripts, Makefile, README quickstart). Note ports, env vars,
  seed data, auth.
- **Drive:** how can an agent interact with it programmatically? Existing
  harnesses first — Playwright/Cypress specs, expect scripts, PTY helpers,
  curl-able endpoints, a debug port. Only then pick a generic recipe: browser/CDP
  for web and Electron, a tmux/PTY harness for CLI/TUI, plain HTTP for services.
- **Observe:** what evidence can be captured? Screenshots, terminal transcripts,
  response bodies, logs, exit codes, DB state.
- **Isolate:** can two instances run side by side (ports, data dirs, profiles)?
  If not, say so in the generated skill: refusing to double-drive a shared
  instance beats corrupting the user's session.

If the checkout doesn't build or start as-is, fix that first (or report it
precisely) before generating; a skill written against a broken base teaches wrong
steps. When an irrelevant missing asset blocks startup (a static dir the API
never serves, a sample config), the generated skill may create it, clearly marked
as verification scaffolding, and remove it in cleanup.

## 2. Generate the skill

Replace the scaffold in `.bee/verify/verify-app/SKILL.md` with YAML frontmatter (`name:
verify-app`, the constant, plus a `description` that names the app, the surface,
and when to reach for it — the description carries the identity the name no
longer does, and without frontmatter the skill never registers) and these
sections, each grounded in what the interview actually found (no placeholders
left):

- **Launch:** the exact command that starts the app for verification, and how to
  tell it's ready (a log line, a port answering, a prompt). Include teardown. For
  a short-lived CLI or TUI there is no server to keep alive: launch means build
  the binary (or install deps) once, then start each drive in its own isolated
  PTY or tmux session.
- **Doctor:** one read-only check that answers "is this instance worth driving?"
  — process up, right version/build, port owned by us, auth valid. An agent runs
  this first whenever anything looks off.
- **Drive:** the harness recipe with real selectors/commands from this repo, not
  examples. Prefer stable handles (ARIA labels, data attributes, prompt strings,
  route paths) over coordinates and tab order. The drive comes in two scopes — a
  selectable one and a full sweep. Step 5 states that contract; build both
  entry points here.
- **Evidence:** what to capture for a proof and where it goes. State the proof
  standards: exercise the real user path, not internal setters or test-only
  endpoints; capture the action and the resulting state, not just the final
  screen; verify side effects (files written, rows inserted, messages sent)
  alongside what's visible; mocks only where a production boundary already
  isolates the external system. When the safe path is a dry-run or test mode,
  verify what it actually skips by observing (files, network, git refs) rather
  than trusting its name: some dry-runs still touch the network or open a
  browser.
- **Cleanup:** how to tear down instances the run created. Never kill by process
  name; kill what you started. Cleanup removes instances and scratch state, never
  the evidence: proof artifacts survive the teardown, in a location the skill
  names.
- **Helpers:** any script the skill ships is executable in the source tree under
  `.bee/verify/verify-app/`, and its invocation is shown in the skill body as
  `bash <path> …`, never a bare path. A helper the reader has to
  reverse-engineer is not a helper. The reason for the `bash` prefix, stated
  here so a later reader does not "fix" it back: bee's render does not carry the
  executable bit into the copies it writes into the runtime skill homes (source
  `0755`, every rendered copy `0644`), so a bare path fails with
  `Permission denied` the first time a host onboards. The prefix is what makes
  one written line run from either copy — the drive line a cap proof invokes
  included.

## 3. Fill the feature map

Keep `.bee/verify/verify-app/features/README.md` and each page that bee wrote.
`bee verify map` shows the open gaps. Add one page for each user-facing feature
that has none (aim for the top 3-5 to start, from routes, commands, menus, or
docs). Follow the shape in
[`references/feature-map-example/`](references/feature-map-example/), with a
README index and one file per feature. Each file answers, from the user's point
of view: what the feature is, how to reach it, how to drive it with the harness,
and what observable end state proves it works. The four H2s are `Sub-features`,
`How to get to it (user POV)`, `Driving it with <harness>`, and `Gotchas`. The
map is the repo's maintained verification source; an acceptance covers the
entry points that the change touches and names the others as not observed.

Each file carries one fence `json bee-map` inside its driving section: the
behaviors, their paths, cheap checks, expected values and costs, in the form of
`.bee/expertise/behavior-acceptance.md` ("The map in the feature page"). Write
what you observed; a field you do not know stays out and bee names the gap.

## 4. Prove the generated skill before handing it over

Run its own instructions end to end once: launch, doctor, drive ONE mapped
feature (one is enough; the map exists so later runs can cover the rest), capture
evidence, clean up. After cleanup, confirm the evidence still exists at the named
location — a cleanup that eats the proof fails this step. Fix what fails, and run
the generated cleanup after every failed iteration too, so broken attempts don't
strand processes and ports. A generated skill that was never executed is a draft,
not a deliverable.

Then run `bee onboard --verify-only --apply` once (it needs no bee checkout), so
the proven source reaches every runtime skill home.

## 5. Fast and full: the contract the control script must satisfy

The generated control script exposes TWO drive scopes. This is a contract on the
generated skill, not a suggestion:

- **Fast drive** — a selection. It runs the launch, the doctor check and the
  mapped features a change touches, with a floor of one smoke path when nothing
  is named. It takes a feature selector, and it needs no secret or network a
  fresh clone lacks.
- **Full drive** — every feature in the map, top to bottom. Its literal entry
  point is `drive --full`, beside `drive --fast`.

Both entry points keep one exit-code contract. A drive
prints one `ok` or `FAIL` line per mapped feature. It exits 0 when every feature
passes, 1 when any feature fails, and 2 when the entry point is unknown. A
nightly drive script reads that exit code each evening, so a control script
that exits 0 on a failed feature hides a broken product.

**A drive scope named fast is only a selection of features.** It is not cheap
by name and it is not the per-change proof. The per-change proof is the quick
check with a known cost, `bee verify quick` or the real command:

```
node bin/app.js list --json — green:live — <feature-id>@<entry-point> — <evidence path>
```

`green:live` says the real product was observed and its result inspected; the
label names which feature, through which entry point, and where the evidence
sits. A mutation proof adds a second, read-only view that shows the change
took. An entry point that was not observed is named as skipped, never covered
by another. `drive --fast` and `drive --full` stay for the scripts that call
them. The FULL drive is the periodic sweep over the whole map, run on a
release or an audit.

Neither scope is written into the project's declared test command, and this
skill never edits `commands.test`. A test asks whether the code stayed correct;
a drive asks whether the product works for a user. One command for both makes a
red result ambiguous — a broken function and an app that failed to launch report
identically — and forces CI to carry a live app harness.

What "fast" selects is decided per repo, at generation time — a route group, a
command surface, one screen — but the two entry points and the selector are
fixed. A control script offering only one scope has not met this step.

## 6. Offer the maintenance loop

Point the user at `bee-verify-upkeep` for keeping the map honest as the app
changes. Suggest a cadence only if they ask.
