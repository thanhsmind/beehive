# Better hard reminders: delivery

Feature: `better-hard-reminders`. Branch: `wt/better-hard-reminders`. Request: sup-20261228-0fcd.
All reminders stay on (D1). The feature has no release.

## What behaves differently

| Change | Commit |
|--------|--------|
| The comment guard reads the language of each file in each project folder, allows tool directives, and is on in this repo. A merge or a close does not commit `.bee/config.json` (D3). | a0f232bd4 |
| The trust grade is computed for each page and file pair. The knowledge reminder names the pages and their state. The cap door asks only for a changed named part (D4, D5, D6). | cb4f2ecd7 |
| One read guard holds both limits, and its refusal carries an outline. The comment guard also runs in herded worker panes (D7). | cfd83cc8a, 6250aa5ea |
| The stop checks accept plain evidence and print all findings in one message (D8). | a39bf6514 |
| The handoff verb fills fields from state, the mark line shows one time for each 20,000 tokens, secret files get deny rules, and the memory-note refusal prints a command that runs (D2, D9, D10). | 06a600bf8 |

## Changed knowledge pages

All paths are below `docs/knowledge/areas/`.

| Page | Why it changed |
|------|----------------|
| `doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md` | The spoken text of two rules says what the hooks do: evidence in the sentence counts, and the hook names the pages. |
| `hook-runtime/advisories-and-turn-control.md` | The knowledge reminder does the lookup, and the stop findings go in one message. |
| `hook-runtime/governed-paths-and-the-intake-gate.md` | The reduced guard of a herded worker also runs the comment arm. |
| `hook-runtime/index.md` | The title and description of the read guard page changed. |
| `hook-runtime/overview.md` | The page holds the evidence that the stop checks accept, and why. |
| `hook-runtime/the-read-size-guard-on-inbound-file-reads.md` | Two read guards became one, with both limits and an outline. Confirmed against the code. |
| `hook-runtime/token-economy-of-injected-context.md` | The mark line repeats in steps, and the read refusal function has a new name. |
| `hook-runtime/write-guard-request-shapes.md` | It holds the comment guard scope, what passes, and the memory-note command. |
| `okf-profile/freshness-and-document-homes.md` | It holds the pair grade, the `moved` state and the narrower cap door. |
| `onboarding/host-project-artifacts.md` | The settings baseline has deny rules for secret files. |
| `project/overview.md` | A comment that a tool reads is an exception to the comment ban. |
| `workflow-state/sessions-lanes-and-identity.md` | The handoff write verb fills fields from state. |
| `worktree-parallelism/returning-and-the-merge-gate.md` | The bookkeeping commit never holds `.bee/config.json`. |

## Proven after the build

`evidence/drives.md` holds the raw output. The narrower cap door refused a change of a named part and passed a change of another line. A real `claude -p` session refused `cat .env` and a Read of `.env`.

## Known limits

- The cap door reads the last commit only. A cell with two commits can hide a named change.
- The privacy guard also refuses `.env.example`, as before this feature.
- Codex has no deny rules for secret files.
- Only the read guard page was read in full against the code and confirmed. The other pages have no new confirm stamp.
