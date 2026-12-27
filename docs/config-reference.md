# `.bee/config.json` — configuration reference

Every onboarded repo has a `.bee/config.json`. Any key you leave out uses a built-in default, so the file can be short — but the values below are the ones worth setting per repo. **`.bee/config.json` is strict JSON: no comments, no trailing commas.** The annotated block here is for reading; copy the clean block at the bottom into the real file.

## Config layers and precedence

`bee` reads configuration from four files on top of the built-in default. Precedence, lowest to highest:

1. Built-in default
2. User-global config: `$BEEHIVE_CONFIG_DIR/config.json` when `BEEHIVE_CONFIG_DIR` is set and non-empty, else `$XDG_CONFIG_HOME/beehive/config.json`, else `~/.config/beehive/config.json`
3. `.bee/config.json` (tracked per-project config)
4. `.bee/team.json` (tracked per-project team table)
5. `.bee/config.local.json` (gitignored per-machine overlay)

The highest layer that sets a key wins. An absent file reads as an empty layer.

- **User-global config (read-only in `bee`):** Sets defaults shared across every project. Only `waggledance` writes this file (D12). `bee` reads it and never writes it, and the write guard refuses any agent write to it or any shell command that assigns `BEEHIVE_CONFIG_DIR` or `XDG_CONFIG_HOME`. The global file may set any key except `guards`, `gate_bypass`, and `hooks`, because one global setting would open guards, auto-approve gates, or turn off hooks in every project. `bee` drops those three keys at read time, and `bee config validate` reports each one present as a problem.
- **`.bee/team.json`:** Holds only `team`, `herding.agents`, and `herding.agent_command`, at the same key paths they have in `.bee/config.json`. Any other key in `.bee/team.json` is ignored at read time and reported by `bee config validate`. A key set in both `.bee/config.json` and `.bee/team.json` is a `validate` duplicate problem, and `.bee/team.json` wins.

## Setting values — `bee config`

Change a value through the CLI, not by hand. Every verb takes `--json`.

| Verb | What it does |
|---|---|
| `bee config get --key <k> [--local \| --global]` | Prints `k = <json>`, or `config get: "k" is not set.` (exit 0 both ways). Reads `.bee/config.json` by default; `--local` reads `.bee/config.local.json`; `--global` reads only the user-global config file (`--global` with `--local` is refused). |
| `bee config set --key <k> --value <v> [--string] [--local]` | Writes the value. Missing parent objects are created. Has no `--global` flag. |
| `bee config unset --key <k> [--local]` | Removes the key and prunes the parent objects it leaves empty. An absent key is a no-op. Has no `--global` flag. |
| `bee config explain --key <k>` | Shows the effective value and where it comes from: `local`, `team`, `tracked`, `global`, or `unset` (no file sets it, so the built-in default in [Other keys](#other-keys) applies). Prints each layer's value. |
| `bee config validate` | Checks all four files: JSON object syntax, foreign keys in `.bee/team.json`, duplicates between `.bee/config.json` and `.bee/team.json`, forbidden keys in the global file, and team-config problems on the merged view. Lists the keys the global layer supplies. Exits non-zero on any problem. |
| `bee config split-team [--drop-global]` | Moves `team`, `herding.agents`, and `herding.agent_command` from `.bee/config.json` into `.bee/team.json` verbatim, writing `.bee/team.json` first and `.bee/config.json` second. Refuses with zero change if `.bee/team.json` holds a different value for a moved key or if the merged view changes. Idempotent (a second run exits 0 with no change). With `--drop-global`, also removes each team-table leaf equal to the global layer's value from both files, keeping the effective merged view equal. Commit `.bee/config.json` and `.bee/team.json` together after running it. |

- **Keys use dot-notation:** `--key herding.enabled` reaches `{"herding": {"enabled": …}}`.
- **Values are parsed as JSON** when they parse: `false` is a boolean, `12` a number, `{"a":1}` an
  object. Anything else is kept as a string. `--string` forces a string (`--value false --string`
  stores `"false"`).
- **`--local` targets `.bee/config.local.json`** — the gitignored, per-machine overlay. It wins
  over the tracked files at read time. `get`, `set` and `unset` with `--local` warn when a lower
  project layer also sets the key. Put machine-local toggles (`guards.*`) there.
- **A broken file is never overwritten.** If the target file is not valid JSON or not a JSON
  object, `set` and `unset` refuse and change nothing. Repair the file, then run the verb again.
- **`set` refuses a write that adds a team-config problem** — the same problems `validate` reports.
- **Governed keys are the user's.** `set` and `unset` refuse, and change nothing, for any key that
  is, sits inside, or holds a key the config write guard protects: `team`, `herding.agents`,
  `herding.agent_command`, and `hooks`. The user edits those mappings directly in `.bee/team.json`,
  `.bee/config.json`, or `.bee/config.local.json`; re-read
  [Which model each role uses](#which-model-each-role-uses) after changing `team`.

## Which model each role uses

bee picks a worker model by **the job the work is**, never by how expensive the model is. A cell declares a `role`; the dispatch asks for that role; `team.<runtime>` answers with a model. **`role` is a cell's sole model selector** — the old three-value cost enum (`extraction` / `generation` / `ceiling`) is retired as a selector (model-role-split D4, store `97ce5225`).

**The strongest model is still never configured.** It is always the model you run the session on (decision `0015`). Work that needs it is *escalated*, which is a flag and a budget, not a role — see [Escalation](#escalation--the-cost-lever-not-a-role) below.

> **Was `models` until 2026-09-09 (team-config-rename D1/D2).** The block is the leader's *roster* — which agent does which job — not a list of model ids, and the old name made agents read it as one. The old key is still read as an **alias**: when `team` is absent, `models` is folded into it at load; when both are present, `team` wins and `models` is ignored. A config that still says `models` gets one `note legacy_models_key` line from `bee doctor --runtime <rt>` and one line in the session preamble's *Dispatch door* section. `bee models show` still works and prints one notice on stderr; `bee team show` is the verb. The alias is removed only by a separate release with its own decision (firing condition: trigger `every-host-bee-dogfoods-or-onboards-has-m__0b1c2a7a`).

`team` is keyed by runtime first (Claude Code and Codex name models differently; Pi names no model at all — it names a herding agent, see [Pi](#pi--teampi-is-herding-only)), then by role name:

```jsonc
{
  "team": {
    "claude": {
      "code": "sonnet",        // the work WRITES: implementation, wiring, tests
      "read": "haiku",         // the work only READS: retrieval, tracing a call path, mining
      "extraction": "haiku",   // historical tail — every ordered role list ends here
      "generation": "sonnet",  // historical tail — leave both set
      "review": "opus",        // OPTIONAL, not seeded; null → falls through to generation
      "advisor": "opus"        // OPTIONAL, not seeded; null/unset → no advisor
    },
    "codex": {
      "code": null,            // Codex has no per-agent model switch today →
      "read": null,            //   null means "enforce the role via read budget + output cap in the prompt"
      "extraction": null,
      "generation": null
    }
  }
}
```

### What a fresh config seeds

`bee onboard` writes exactly **four** role keys per runtime: **`code` · `read` · `extraction` · `generation`**.

- **`code`** and **`read`** are the names bee's own dispatch sites ask for.
- **`extraction`** and **`generation`** are the **historical tail**: every ordered role list ends in one of them, so upgrading bee moves no existing host's model. Leave them set.
- **`review` and `advisor` are deliberately NOT seeded.** Both already resolve with no config key at all — an unset `review` falls through to `generation`'s model, and an unset `advisor` reads as "no advisor" (decision `4faf1de9`; the advisor has no fall-through of its own). Publishing a default would silently decide that product question for every new host. Copy either key in only when you mean to override that behavior.
- **`ceiling` is not a key and is not a role name.** It never was configurable and it still is not; it is the escalation flag's wire word, nothing a config carries.

To change the worker models, edit `team.claude.code` / `read` (or add your own role key). To change the escalated model, run the session on a different model — there is no config for it.

### Any non-empty role name is legal

bee holds **no fixed list of roles.** Validation checks a role's *presence and shape*, never its membership (D2/D7, store `06e49368` / `4eaf1b71`):

- **`role` is required on a cell**, exactly as `lane` is — `bee cells add` refuses a cell without it.
- **Any non-empty name passes.** Add `"test": "opus"` or `"migrate": "sonnet"` under `team.claude`, declare that role on a cell, and the cell gets that model. A new job role needs no new bee code.
- `code` · `read` · `test` · `docs` · `review` · `design` are the **recommended vocabulary** (D8, store `4eaf1b71`) — authoring guidance, carried on the planning surface and in `bee cells add --help`, and printed in the missing-`role` refusal so an author has somewhere to start. Nothing ever matches against it. It is guidance, never an enum.

### An unconfigured role falls through — it never fails

A dispatch does not ask for one name. It asks for an **ordered list**, headed by the cell's own role and ending in a name every host has configured for years:

| The cell's role | The list the dispatch asks for |
|---|---|
| `read` | `[read, extraction, generation]` |
| anything else | `[<the cell's role>, code, generation]` |

The walk takes the **first name that resolves**; an unset or unresolvable name yields to the next. The last entry always resolves, so a walk can never dead-end. That tail is why a bee upgrade moves no host's model: a config that names only `extraction` and `generation` keeps answering every dispatch exactly as it did before roles existed.

Two rules keep the fall-through honest:

- **A name nothing configures WARNS on stderr**, naming what it fell through to — e.g. `bee: model role "tset" is not configured in team.claude of .bee/config.json — falling through to "code"`. It is never silently accepted, and it never hands back another role's model as if the config had named it.
- **One silent case, and it closes itself — the pre-roles window.** `code` and `read`, the two names bee's own ordered lists ask for, do not warn on a runtime whose `team.<runtime>` configures **NEITHER** of them. That is a host from before roles shipped: falling through to `generation` is the intended no-op, there is no better-fitting model it could have picked, and a warning that fires on every single dispatch is one nobody reads. Configure **either** key — `team.claude.code` is enough — and the window shuts for that runtime: from then on the sibling you left out warns like any other name, so a half-migrated config is loud about what it missed instead of silent about it forever. The window is per runtime, because the table is. An operator-invented name like `test` or `desgin` warns loudly from the start, migrated or not.
- **A present-but-`null` slot is a slot you turned OFF**, not an absent one. It yields without a word, and the built-in default is never consulted for it — answering a cleared slot with a built-in would resurrect the very model you just cleared.

One path deliberately does **not** fall through: `bee dispatch prepare --role <name>` names the slot **outright** — the kind's default slot is not consulted, and neither is a cell's own recorded value. A name that runtime cannot resolve is a typed refusal (`role_not_configured`) whose FIX lists the roles it can, because an operator who typed a flag made a typo, not a policy choice.

Under `bee-plan/v2`, role assignments are planned and approved in Gate 2 (`## Role assignments`). Cell dispatches derive the planned role; an explicit `--role` cannot mismatch the cell role (`planned_role_mismatch`). Non-cell dispatches require an approved `--stage` matching its configured role (`stage_required`, `stage_unknown`, `stage_not_applicable`). Changing an open or blocked cell's role requires `bee cells reroute --id <id> --role <role> --decision <id>` citing a decision tagged `role-reroute`. Releasing a version requires dispatch authorization (`bee dispatch authorize`) for stage `deployment` and role `deploy`.

### Escalation — the cost lever, not a role

Cost is a separate axis from job. Work that must run on your strongest model — integration, architecture, a security call, an ambiguous spec — is **escalated** (D5, store `97ce5225`):

```bash
bee cells escalate --id <cell-id>                       # run on the session model
bee cells escalate --id <cell-id> --reason "<why>"      # ...past the ration
bee cells escalate --id <cell-id> --off                 # back to the cell's own role model
```

- It sets a boolean flag on the cell. The dispatch reads that flag and runs the cell on the **session model** with no `model` parameter at all.
- **The 40% ration**: escalating when it would put MORE than 40% of the feature's cells on the session model refuses — exactly 40% passes — unless `--reason` names why. The reason is recorded on the cell trace as `escalation_reason`.
- `--off` clears the flag and is never budget-checked.
- `bee status` reports the `role_mix` — which is what `tier_mix` became — with that escalated share. The point is unchanged: keep the strongest model scarce.

### What a slot's value may be

Every role slot — a seeded one, `review`, `advisor`, or a name you invented — takes the same value shapes.

- **The shapes** each slot accepts (decisions 0019/0021; native override D2, codex-native-transport):

  | shape | means |
  |---|---|
  | `"sonnet"` | the runtime's per-agent model switch |
  | `{ "model": "sonnet", "effort": "medium" }` | model + reasoning effort (`low` · `medium` · `high` · `xhigh` · `max`); the effort is applied where the runtime has a per-agent effort switch, recorded and ignored where it does not |
  | `{ "kind": "cli", "command": "codex exec -m … -s read-only -", "promptVia": "stdin" }` | an **external executor** — a separate CLI process dispatched under the same worker contract (effort rides inside the command); `promptVia` declares how the prompt reaches it, never sniffed from the command string |
  | `{ "kind": "native", "model": "gpt-5.5", "effort": "high", "fork_turns": "none", "agent_type": "worker" }` | a **native V2 model override** (codex runtime) — a stronger model applied per-agent on the codex `spawn_agent` metadata, no separate process. `model` is the exact catalog model id. `fork_turns` must be `"none"` (a full-history fork rejects overrides) and defaults to `"none"`; `agent_type` defaults to `"worker"`. `effort` is optional. The route is inert until a capability probe confirms the host build accepts it (D3) |
  | `{ "kind": "herding" }` (optional `"agent": "<name>"`) | routes **cell execution** for this slot through `bee herding run` automatically — no per-cell request, no other fields required. A gather/review/advisor purpose against the same slot is unaffected: it keeps that runtime's own default model for the slot, never `herding`. The agent that runs is the single global `herding.agent_command` by default; the optional `agent` field names an entry in `herding.agents` instead (herd-registry D1/D2), overriding the global default for this slot alone — an unknown name refuses, listing every registry key. Full `herding.*` contract, the `herding.agents` map shape, and all three reference spellings (tier slot, `bee herding run --agent`, string `herding.agent_command`): [bee-herding/references/operational-invariants.md](../skills/bee-herding/references/operational-invariants.md) |
  | `{ "primary": { "kind": "native", "model": "gpt-5.5" }, "fallback": { "kind": "cli", "command": "codex exec … -s read-only -", "promptVia": "stdin" }, "fallback_policy": "explicit-only" }` | a **native primary with an opt-in cli fallback**. The fallback is taken **only** when `fallback_policy` is exactly `"explicit-only"`; without that string the fallback is dropped and never used — silent native→cli fallback is forbidden (D1) |
  | `null` | no per-agent switch: the role is enforced via read budget + output cap in the prompt (for `review`: fall back to generation; for `advisor`: no advisor) |

  Invalid shapes are ignored — the slot's default stands, nothing throws. A native override missing its `model`, a `fork_turns` other than `"none"`, or a composite missing `fallback_policy` is flagged by config validation (`bee status`), never silently trusted.
- **What the short names mean (important).** For Claude Code these are **family aliases**, not exact version strings. The value must be one of exactly `haiku` · `sonnet` · `opus` · `fable` — the Claude Code Agent tool accepts only these four. Each alias is resolved **by Claude Code (not by bee)** to the current model of that family on your account. So `"sonnet"` isn't "some random Sonnet" — it means "the Sonnet tier", and the harness uses the latest. Today they resolve to:

  | alias | resolves to (current) | model id |
  |---|---|---|
  | `haiku` | Haiku 4.5 | `claude-haiku-4-5` |
  | `sonnet` | Sonnet 5 | `claude-sonnet-5` |
  | `opus` | Opus 4.8 | `claude-opus-4-8` |
  | `fable` | Fable 5 | `claude-fable-5` |

- `bee status` prints the active map — every role the runtime configures, bee's own dispatch roles first and the rest in config order, e.g. `Models (claude): generation=… review=… extraction=… test=…` — plus the `role_mix` and its escalated share, and warns when too many cells run escalated — the cost lever erodes when the strongest model touches most dispatches.
- **Dispatch economics status vocabulary (`effective_model_status`).** Every dispatch records its economic status in `.bee/logs/dispatch.jsonl`:

  | status | meaning |
  |---|---|
  | `pinned` | structural `model` parameter passed to the runtime (Claude Code Agent/Task) |
  | `declared` | model named in the argv of a herding agent or cli command, read back by bee |
  | `unverified` | prompt-budget dispatch (marker only) or external command with no model flag |
  | `inherited-or-unknown` | session model (escalated cell) or runtime without per-agent selection (Codex default) |
  | `native-requested` | capability probe confirmed the runtime accepted the native model override |

### Runtimes: Claude Code, Codex, Pi, and agy — and everything else

`team` accepts **four runtime keys: `claude`, `codex`, `pi`, and `agy`** — the runtimes bee ships hooks or a guard belt, rendered skills, and a dispatch door for (pi-support D5 added `pi`; agy-runtime D1 added `agy`). Any other top-level runtime key (e.g. `"gemini"`) is still **silently ignored**: not an error, just dead config that never resolves.

That does *not* mean other CLIs are unusable — they plug in through the **external-executor slot shape** on whichever runtime you actually run the session in. Example, routing the review slot of a Claude Code session through the Codex CLI:

```json
{
  "team": {
    "claude": {
      "code": { "model": "sonnet", "effort": "medium" },
      "read": "haiku",
      "extraction": "haiku",
      "generation": "sonnet",
      "review": {
        "kind": "cli",
        "command": "codex exec --sandbox read-only --ephemeral -",
        "promptVia": "stdin"
      }
    }
  }
}
```

Two rules travel with every cli-shaped slot: it is **gather/review/advisor-only** — cell *execution* against a cli slot is refused (`cli_tier_gather_only`), so implementation work never rides an executor bee cannot supervise — and `promptVia` must state how the prompt reaches the process (`"stdin"`, or the `"$(cat)"` wrapper for CLIs that only take argv), never guessed from the command string. A ready-to-run demo with **agy** (generation) and a herding agent (review) lives at [`.bee/config-sample-cli-executors.json`](../.bee/config-sample-cli-executors.json); per-flag reasoning and more presets: [`docs/model-presets.md`](model-presets.md).

### OpenCode support ended

bee does not support OpenCode. It is not a runtime key, has no belt and no rendered skills.

- **The old key.** A `team.opencode` or `models.opencode` key can stay. bee does not edit it, does not seed it and does not fail on it. No dispatch resolves it. `bee team show` lists a configured table as an extra runtime with no built-in defaults.
- **The cleanup.** An upgrade removes a bee file in `.opencode/` only when bee can prove that it is unchanged and the `HEAD` commit holds the same bytes. It follows no link. A skill is one unit: when one of its files fails a check, the whole skill folder stays. After an upgrade that ends with no error, a second upgrade changes nothing. Commit the removal: until then, a file that you restore from git goes again on the next upgrade.
- **The guards.** OpenCode sessions in the project run without bee guards after the upgrade.
- **Kept files.** Each kept unit is named in `skills.skipped` with target `retired-opencode` and one of the reasons below. When bee cannot read `.opencode`, `skills`, `agent` or `plugins`, or one of them is a file, that one path is named and nothing under it goes. A folder in the place of a bee file, and a file in the place of a bee skill folder, stay and are named. The sidecar and the version stamp that stay only because a bee skill stays have no row.

| Slug | Reason as printed, after the file names | What to do |
|---|---|---|
| `not-committed` | `not in the last commit - it stays untouched; commit it and upgrade again, or delete it` | Commit it, or delete it. |
| `edited` | `edited, or bee cannot prove that it is unchanged - it stays untouched; keep it as your own file, or delete it` | Keep it, or delete it. |
| `linked` | `behind a link - it stays untouched; remove the link yourself` | Remove the link. |
| `no-git` | `no git commit to restore it from - it stays untouched; delete it by hand` | Delete it. |

- **Limit.** A checkout that git gives other line ends does not hold the `HEAD` bytes on disk, so it keeps its files.
- **The external program.** A `herding.agents` entry or a `cli` slot can still start any external program, `opencode` too. bee does not look inside it: no bee hook or belt guards that session. A `cli` slot stays gather, review and advisor only. The worker guards still refuse a worker that starts `opencode` itself.

### Pi — `team.pi` is herding-only

> **Results come back — know which path you are on** (`pi-result-mailbox` D1/D2/D6, the feature pi-support D7 split out; `herding-cockpit-completeness` c943feb9, 7172010b, 1ef811f7, e0f6b8b5, afec9446). The **synchronous** path is the primary contract and it works on every runtime: `bee herding run` blocks, then prints the validated result envelope, which carries **`report_path`** (a path, never the report body) when the worker wrote a report, and `report_note` when a report was expected but is missing or stale. Both are **additive keys** — a result with no report keeps the exact envelope it always had. On completion or termination, `bee herding run` returns typed outcome words: `done`, `blocked`, `died`, `paused_limit`, `timed_out_idle`, `interrupted` (after `bee herding interrupt <job-id>`), or `cancelled` (after `bee herding cancel <job-id>`). Non-result envelopes carry the **`retryable`** boolean (`true` only for `spawn_failed`; `false` for others); result envelopes on git checkouts add the **`git`** handoff block (`branch`, `head_sha`, `base_sha`, `ahead`, `dirty`, `changed_paths`). In-flight jobs project status words `working`, `idle`, `stalled` (activity stale past 120 s while alive), and `recovered` (first activity resume after a stall).
>
> On Pi you may **additionally** opt a job nothing is waiting on into async delivery: `bee herding run --inbox-session <session-token>` is the detached fact, it returns at once with outcome `detached` while a runner in its own process group finishes the job — so a wait on the command no longer blocks the leader, and a Pi bash timeout no longer kills the run — it writes a pending marker under `.bee/result-inbox/<token>/` before the pane spawns, and `.pi/extensions/bee-guard/` (`result-inbox.ts`, entry `index.ts`) injects that job's finished **header** (`job_id`, `cell_id`, `status`, `summary`, `proof`, `report_path`) into the session — steered when busy, a fresh turn when idle. The token is `"$PI_SESSION_ID"`, the variable Pi's bash tool exports; when it is empty, run the job in the foreground with no flag. Its limits are real: delivery is **at-least-once**, so the injected `job_id` is the **dedupe key** and a `job_id` you already handled is a replay, not a second result; the drain only runs while that Pi session is **live** (a job finishing with no session up waits in its marker); and the report body never rides the injection — read `report_path` yourself. Control verbs `bee herding interrupt <job-id>` and `bee herding cancel <job-id>` manage running jobs directly.

`pi` is a legal runtime at both dispatch doors — `bee dispatch prepare --runtime pi` and `bee dispatch wave --runtime pi` — and resolves `team.pi` in the **same one config home** every other runtime reads (pi-support D5). Pi's guard belt is not configured here at all: it is the checked-in extension folder `.pi/extensions/bee-guard/` (entry `index.ts`), which `bee onboard` copies into the host repo.

**The law: every slot resolves herding, or the door refuses by name.** Pi ships **no Agent/subagent tool surface** (store `7f9c8518`), so an Agent payload, a `spawn_agent` payload, a bare `model` parameter, or a cli command emitted for `pi` would dispatch **nothing** while the envelope read as a successful dispatch. So on `pi` every slot must be `{ "kind": "herding" }` (optionally `"agent": "<herding.agents name>"`), and every other resolution is a typed refusal carrying the one reason word **`pi_requires_herding`**, plus the `slot`, the `resolution` word, and a `fix`:

| what `team.pi.<slot>` resolved | `resolution` | what happens |
|---|---|---|
| `{ "kind": "herding", … }` | — | the herding-exec payload — the one transport Pi can take |
| `"opus"` (plain string) | `model` | refused: set the slot to `{"kind":"herding","agent":"<name>"}` |
| `{ "kind": "native", … }` | `native` | refused, same fix |
| `{ "kind": "cli", … }` | `cli` | refused, same fix |
| `null` / unset-and-nothing-falls-through | `budget` | refused, same fix — a prompt-budget slot needs a subagent to inherit the session model, and there is none |
| an escalated cell, or `--role ceiling` | `escalation` | refused with its **own** remedy: *Pi has no subagent surface — run the escalated cell inline in the session* |

The refusals fire at both doors (`prepare` and `wave`), and **seat roles ride along** under the same law: a `lane-*` or `hat-*` slot must be herding too, and an unconfigured seat falls through to `advisor` — so keep `advisor` herding as well.

**Seat name and hat ceiling (pi-stage-dispatch D3).** `bee herding run --seat <name>` is optional; it writes `seat` into the result-inbox marker and the JSON result envelope, and the Pi drain shows a `seat:` row right after `job_id`. Without the flag both stay byte-identical. On `--runtime pi` only, `prepare` appends `--seat "<role>"` to every non-cell herding command that names a role, and a `hat-*` command caps `--ceiling` at `min(herding.ceiling_seconds, 600)` — 600 when the key is absent — so each seat fits the 10-minute hat-wave budget. Claude and Codex herding commands carry neither.

**The values (the settled table, pi-support D6).** Herding constrains the **transport**, not the model vendor, so the agents named here are ordinary `herding.agents` entries:

```jsonc
{
  "team": {
    "pi": {
      "code":       { "kind": "herding", "agent": "claude-opus" },   // heavy roles:
      "test":       { "kind": "herding", "agent": "claude-opus" },   //   claude --model opus
      "docs":       { "kind": "herding", "agent": "claude-opus" },
      "review":     { "kind": "herding", "agent": "claude-opus" },
      "advisor":    { "kind": "herding", "agent": "claude-fable" },  // claude --model fable
      "read":       { "kind": "herding", "agent": "agy-flash" },     // cheap roles: agy-flash
      "extraction": { "kind": "herding", "agent": "agy-flash" },
      "generation": { "kind": "herding", "agent": "agy-flash" },
      "supervisor": { "kind": "herding", "agent": "agy-flash" }
    }
  },
  "herding": {
    "agents": {
      "claude-opus":  ["claude", "--model", "opus",  "--permission-mode", "bypassPermissions"],
      "claude-fable": ["claude", "--model", "fable", "--permission-mode", "bypassPermissions"],
      "agy-flash":    { "argv": ["agy", "--dangerously-skip-permissions"] }
    }
  }
}
```

An `agent` name that is not in `herding.agents` refuses and lists every registry key — the same rule every herding slot follows. The full block, annotated, is in [`.bee/config-sample.json`](../.bee/config-sample.json); the `herding.*` contract is [bee-herding/references/operational-invariants.md](../skills/bee-herding/references/operational-invariants.md). Every dispatch this table serves returns its result through `bee herding run`'s own output — that is the path to plan on; add `--inbox-session <token>` only for a job you have detached, and take the async limits with it: at-least-once delivery with `job_id` as the dedupe key, and a drain that needs a live Pi session.

#### Pi guard belt (`.pi/extensions/bee-guard/`)

Pi enforces bee rules through the extension folder [`.pi/extensions/bee-guard/`](../.pi/extensions/bee-guard/) (entry `index.ts`), which `bee onboard` copies into the project. The extension uses two failure policies:
- **Blocking (fail closed):** `write-guard` on `tool_call`. If the check fails, the binary is missing, or the hook returns exit code 2 (`DENY`), `ask`, or invalid JSON, tool execution is blocked.
- **Advisory (fail open):** All other lifecycle events. Errors, crashes, or missing binaries are logged to stderr and swallowed so the session continues.

##### Wired rules

| Rule | Pi Event | Policy | Description |
|---|---|---|---|
| `write-guard` | `tool_call` | Blocking | Validates tool executions (`bash`, `powershell`, `write`, `edit`, `read`, `grep`, `find`, `ls`, and custom tools). |
| `worker-guard` | `tool_call` | Blocking | Judges shell commands for Paseo workers (refuses git push, gh writes, agent launches, paseo commands, bee verbs) and supervisor allowlist mode when `BEE_SUPERVISOR_ALLOWED` is set (paseo-pi-hardening D5, D9). |
| `session-init` | `session_start` | Advisory | Runs at every real session boundary — a fresh start, a new session, a resume, or a fork — and caches the session preamble. A `/reload` does not run it a second time: the session keeps the preamble it already has. A reload that arrives before it has ever run does run it once, because Pi can hand the extension a fresh copy of itself. It reports a new session as a clear; a resume, a fork, or a reload as a resume; and anything else as a startup. |
| `prompt-context` | `before_agent_start` | Advisory | Generates the per-turn context delta appended to the system prompt. |
| `activity` | `before_agent_start` (`UserPromptSubmit`), `tool_execution_start` (`PreToolUse`), `tool_result` (`PostToolUse` / `PostToolUseFailure`), `ui_prompt_start` (`Notification:agent_needs_input`), `ui_prompt_end` (`UserPromptSubmit`), `agent_settled` (`Stop`), `session_shutdown` (`SessionEnd`) | Advisory | Records session state transitions across prompt submission, tool execution, extension UI prompts, turn completion, and session shutdown. |
| `state-sync` | `tool_result` (`PostToolUse`), `agent_settled` (`Stop`) | Advisory | Synchronizes session state after tool execution and on turn completion. |
| `tools-logger` | `tool_result` (`PostToolUse`) | Advisory | Appends one line per tool call to the tools log, carrying the timestamp and the tool name. Tool arguments and results are never logged. The agent-identity fields the rule can carry on other runtimes stay empty on Pi, because Pi's tool result does not carry them. |
| `session-close` | `agent_settled` (`Stop`), `session_before_compact` (`PreCompact`), `session_shutdown` (`SessionEnd`) | Advisory | Manages turn-end marks and continuation nudges on settle; the `PreCompact` arm returns undecidable (fail-open) today so the belt is ready when native `PreCompact` becomes real; and marks the session record closed on shutdown for every reason except `reload`, which keeps the same session running. A shutdown that carries no reason at all also closes the record. |

The extension also runs an advisory result inbox drain on `session_start` to poll for detached `bee herding run` background job results under `.bee/result-inbox/<token>/` and inject them into the session via `pi.sendUserMessage`. The drain (`renderResultInjection` in `result-inbox.ts`) extracts only result header fields (`job_id`, `seat` when the marker carries one, `cell_id`, `status`, `summary`, `proof`, `report_path`) from `result-N.json`, safely ignoring the run verb's outer envelope keys (`retryable`, `git`).

##### Excluded rules

The following rules from the bee catalog are not wired on Pi:

- **`model-guard`:** Pi has no built-in subagent tool surface (`Agent` or `Task` tools). Worker dispatches and lifecycle controls run via external herding commands (`bee herding run`, `bee herding interrupt`, `bee herding cancel`) through `bash`, which `write-guard` intercepts.
- **`chain-nudge`:** Requires in-process subagent lifecycle events (such as `SubagentStop`) that Pi does not provide.
- **`codex-subagent-audit`:** Codex-specific audit hook for OpenAI subagent lifecycle events (`SubagentStart` / `SubagentStop`); not applicable to Pi.

##### Rules on the Claude belt without a Pi carrier

The Claude hook manifest (`packages/bee/hooks/claude-hooks.json`) fires some rules on lifecycle events that have no equivalent in Pi:

- **`activity` on `PermissionRequest`:** Pi 0.84–0.85 provides no interactive permission request event.
- **`state-sync` on `SubagentStop`:** Pi has no `SubagentStop` event (state synchronization runs on `tool_result` and `agent_settled`).

### agy — `team.agy` is herding-only

`agy` (Antigravity CLI 1.5.17+) is a legal runtime at both dispatch doors — `bee dispatch prepare --runtime agy` and `bee dispatch wave --runtime agy` — and resolves `team.agy` in `.bee/config.json` (agy-runtime D1, D5). Its guard belt is `.agents/hooks.json` (under the `"bee"` key), which runs `bee hook agy-belt` and denies `invoke_subagent` with a reason naming `bee dispatch prepare --runtime agy` (agy-runtime D2–D5).

Like `team.pi`, `team.agy` is herding-only: every slot must resolve to `{ "kind": "herding", "agent": "<name>" }`, and any native, model, cli, or budget slot refuses with the herding remedy. The onboarding template derives `team.agy` from `team.claude` role for role (every `team.claude` role is present, including `plan`, `design`, `lane-1`–`lane-3`, and `hat-*`), with every slot pointing at `"agy"` and `herding.agents` carrying `"agy": ["agy"]`:

```jsonc
{
  "team": {
    "agy": {
      "code":   { "kind": "herding", "agent": "agy", "description": "write the cell's code and its tests" },
      "read":   { "kind": "herding", "agent": "agy", "description": "read-only lookups from known locations; a bare --kind gather also runs here" },
      "plan":   { "kind": "herding", "agent": "agy", "description": "planning-shaped work — shaping, drafting cells, plan checks" },
      "design": { "kind": "herding", "agent": "agy", "description": "build and critique rendered UI with the bee-design taste; proves with the design gate" },
      "lane-1": { "kind": "herding", "agent": "agy", "description": "blind-lane seat 1 — isolated design proposal" }
      // ...every other team.claude role with { "kind": "herding", "agent": "agy", "description": ... }
    }
  },
  "herding": {
    "agents": {
      "agy": ["agy"]
    }
  }
}
```

## `retry.fallbackChains` — a chain bee PUBLISHES, never one it runs

A fallback chain is an ordered list of model selectors a dispatch **may** move along after a *transient* provider failure (D10/D11, store `50808d48`).

**Read this part first, because it is the part that is easy to get wrong.** bee never executes a dispatch. `bee dispatch prepare` builds a payload and returns; the orchestrator or the worker runs it. So bee cannot see the quota wall, the 5xx, or the stream stall a chain step answers — and **none of this is a retry loop bee runs** (decision `51341f84`). What bee owns is the **contract**: it parses the config, resolves the chain that applies to this dispatch, and publishes it — with the gate saying when a step is earned — beside the model on the payload. **Advancing a step, and recording the step taken, belong to whoever actually executes the dispatch.**

**Explicit-only.** There is no built-in chain for any role and no role inherits one. With no `retry` key configured, every dispatch payload is byte-identical to a bee that had never heard of chains, and a failure stays exactly as loud as it is today. A chain exists only because you typed it.

```jsonc
{
  "retry": {
    "fallbackChains": {
      "code": ["sonnet", "haiku"],        // keyed by ROLE
      "opus": ["sonnet"],                 // keyed by a concrete MODEL — follows that model into any role
      "anthropic/*": ["local/qwen"]       // keyed by a provider WILDCARD
    }
  }
}
```

- **Which chain applies**, most specific key first: the concrete model selector this dispatch carries → the `provider/*` wildcard it falls under → the role the dispatch travels under. A model-keyed chain outranks a role-keyed one because it is keyed on the thing that actually failed.
- **A `default` key is refused out loud.** No role inherits a chain; keying one by role, by concrete model, or by `provider/*` is the whole of it. (Inheriting a default would change the advisor behavior decision `4faf1de9` settled on live evidence, without the owner asking for it.)
- **Junk drops loudly, never silently.** A chain that is not an array, one that names no usable step, a step repeating the key's own model, or a `default` key each produces a `bee: retry.fallbackChains["<key>"] … is ignored — <why>` line on stderr. A mistyped chain is not a slot somebody turned off; it is a safety net the operator believes is under them.

**The error gate travels with the chain**, on the payload, so no caller re-derives it:

| Field | What it carries |
|---|---|
| `advance_on` | `quota_or_rate_limit` · `provider_auth_or_policy_rejection` · `empty_response` · `malformed_tool_call_replay_safe` · `stream_stall_or_connection_reset` · `server_error_5xx` |
| `never_advance_on` | `tool_error` · `wrong_or_unwanted_result` · `failed_proof` · `red_test` |
| `fallback_when` | the condition in one line |

Every class in `advance_on` is transient or infrastructural: the failure happened **before** the model got to be wrong. Every class in `never_advance_on` is **semantic** — the model was reached, answered, and answered badly. Falling to another model there would hide the defect, which is the one thing bee's loud posture exists to refuse. **No result failure is ever absorbed by a chain.** The negative list is published in full rather than left as "everything not in `advance_on`", because the negative is the half a caller gets wrong.

## `commands` — the host project's lifecycle commands

Captured at onboarding (or the first natural moment in exploring), three standard keys — all plain runnable shell commands, never descriptions:

| Key | Meaning | Who runs it, when |
|---|---|---|
| `setup` | install dependencies from scratch | onboarding checks, fresh-clone bootstrap |
| `start` | run the app/dev server | on demand (`/run`-style checks) |
| `test` | **the project's ONE declared test command** | the same command each time, run at the boundary: the green base check before the first claim, `bee close` for the feature when it has no worktree, the `bee worktree merge` semantic gate when it has one (run against the staged merge), and CI on the host's own cadence. `bee finish` is commit-only proof and records `tests: boundary` — it does not run `test` |

**`commands.verify` is retired.** It used to sit above `test` as a second, full-suite, CI-owned command. Two repo-wide commands meant every surface had to say which door ran which — and they disagreed: this reference called `verify` "never a local obligation" while the green base check told agents to run it locally before their first claim. One command ends the question. A host that wants a slower full sweep runs it in CI on its own schedule; bee needs no config key to know about it.

Below `commands.test` there is a second, narrower layer that is **not** config: each work cell's own `verify` field, authored per change (one test file / one test function, seconds). Config carries the one repo-wide command; the cell carries the per-change one.

### Projects without tests

A project that deliberately runs no tests declares that in config instead of leaving the key absent: set `commands.test` to the exact sentinel string `"none"` (no-test-repos D1, decision `55b951e1`). Absence keeps its existing meaning — not-captured-yet, the normal onboarding nag — the sentinel means "this repo will never have one." With the sentinel set: the session preamble skips the CI-status-gate paragraph and prints one loud `Test gates disabled by repo declaration` line instead; cells may carry `verify: "none"` (refused everywhere else, exactly like a prose description would be) and cap on that cell records the diff-backed outcome with an auto waiver note rather than a passing verify result; wave-close, session-finish, and worktree-merge all skip with the same loud line, never silently. Nothing here is permanent — re-enable at any time by recording a real `test` command, which restores every gate above on the next session.

### Per-language recipes

`commands.test` runs at the boundary (`bee close`/`bee worktree merge`), so pick something you are willing to pay for that often. A changed-only mode is ideal where the runner has one; a whole-suite command is fine when the suite is fast.

| Language | `commands.test` |
|---|---|
| **Node** | `npx jest --onlyChanged` (jest) · `npx vitest related --run <files>` (vitest) |
| **Go** | `go test ./internal/<changed-pkg>/...` — derive the package set from the diff (`go list ./... \| grep …`, or reverse-deps via `go list -deps`) |
| **Rust** | `cargo test -p <changed-crate>` (workspace: one crate) · `cargo test <module>::` (one module path) |
| **Python** | `pytest tests/test_<area>.py` (by path) · `pytest -k <expr>` (by name) · `pytest --testmon` (coverage-map impacted, needs pytest-testmon) |
| **PHP** | `vendor/bin/phpunit --filter <TestClass>` · `vendor/bin/phpunit tests/<Area>/` (by dir) · Laravel: `php artisan test --filter <name>` |
| **No tests** | `"none"` (sentinel — declares the repo deliberately test-free) |

bee's own repo is a Rust project since the port (plans/rust-port.md): the key is
`PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" cargo test --release --manifest-path packages/bee-rs/Cargo.toml`.
The `PATH` prefix is deliberate and portable — rustup installs to `$CARGO_HOME`/`~/.cargo/bin`, and an
agent session started before rustup (or before a PATH change) otherwise fails the cap door with
`cargo: command not found` rather than a real red — a failure mode worth knowing, because it reads
as tooling noise and is in fact the door never having run at all.

Notes:
- A command that takes the changed-file list from git itself (jest `--onlyChanged`, testmon) is the best `test` value — it stays correct with zero per-change editing. Where the runner has no such mode (Go, Rust, PHP), record the *narrow invocation shape* and let the session substitute the changed package/crate/class per change — the doctrine cares that the door stays cheap enough to run at the boundary, not which selector you use.
- CI should run `commands.test` verbatim (bee's own `ci.yml` does exactly that with `cargo test --release`; its `ci-result` workflow files a deduped `verify-red` issue for a red tag, nightly or manual run).
- Where the "which tests relate to this file" answer needs a lookup, use the language's native graph (Go: `go list -deps` reversed; Rust: the crate graph; Python: testmon's coverage map). bee's own repo used to ship a derived impact registry for this; it was retired at the R6 Node cutover, because its subject was the `.mjs` suite graph and the Rust suite that replaced it runs whole in ~20s.

## `verify` — budgets and project checks of `bee verify`

`bee verify` reads this key from the merged config layers. All of it is optional.
The checks of one feature live in the `json bee-map` block of its page under
`.bee/verify/verify-app/features/`; this key holds what applies to the whole
project.

```json
{
  "verify": {
    "budget": { "quick_secs": 30, "affected_secs": 180 },
    "required": [
      {
        "id": "lint",
        "stage": "quick",
        "run": "npm run lint",
        "expect": [{ "exit": 0 }],
        "cost": { "secs": 5, "starts": [] },
        "timeout_secs": 60,
        "when": ["src/**"]
      }
    ]
  }
}
```

| Key | Meaning | Default |
|---|---|---|
| `budget.quick_secs` | the seconds that `bee verify quick` may spend. It takes direct hits first, then the lowest declared cost. A check that does not fit is deferred as `over_budget`; a check that declares more than the whole budget is deferred as `cost_high`. A running quick check is stopped when the budget is used up | `30` |
| `budget.affected_secs` | `bee verify affected` never drops a duty for its cost. When the planned seconds are above this value, it runs and prints `over_affected_budget` with both numbers | `180` |
| `required` | a list of project checks that join the plan | `[]` |
| `required[].id` | a name that is not empty and appears once | required |
| `required[].stage` | `quick`: runs in `quick` also when its cost would defer it, and is a duty of `affected`. `affected`: a duty of `affected`; `quick` runs it only when its cost allows. `full`: runs only in `full` | required |
| `required[].run` | the command | required |
| `required[].expect` | the same items as in a map check: `exit`, `json` with `equals`, `contains`, `absent`, `same_as`. Here `{"exit":0}` alone is enough, because the project says so. Without `expect` the result is `unjudged`, never a pass | none |
| `required[].cost` | `secs` and `starts`. Without both, the cost is unknown | unknown |
| `required[].timeout_secs` | the time limit of one run. An item of the stage `quick` keeps this limit also when the quick budget is used up | `900` |
| `required[].when` | globs of changed files. Without it the item applies to each change with a code file. `full` runs each item | each code change |

The words of `cost.starts` are `install`, `clone`, `build`, `stack`, `worker`,
`e2e`, `full_suite` and `network`.

An unknown key, stage or word, a repeated `id` or a bad glob is
`invalid_config`: the verb exits `2`, and `bee config validate` reports it.

An edit that removes or changes a `required` item does not lower the duty of the
same change: `bee verify` keeps the item of the base and reports
`map_weakened`, until the change is in the base. No flag drops the kept duty.
`bee verify affected` and `full` also keep each duty of the trusted base: the
merge base of the build and HEAD of the main checkout, which is the branch a
merge goes to, joined with the merge base of the build and the default branch
(`origin/HEAD`, else main, else master), whatever branch the main checkout
stands on. `--base` only adds to it. Without a base of the default branch the
conclusion is `unverified` with `target_unreadable`; `full` on a commit that
the default branch already holds is the exception, because it accepts nothing.
With no `origin/HEAD` and both main and master, the one that `origin` tracks
alone is the default; else bee holds both and needs a base of each, so a name
that gives none leaves the conclusion `unverified` with `target_unreadable`.
For an unused branch a person records the default with `git remote set-head
origin --auto`, which also records a default branch with another name, or
removes or renames that branch; a rename needs the remote-tracking name gone
too. `bee verify full` and each
other run without `--base` compare with the same default branch. When a part of
a commit is there and unclear (git cannot read it, it is no UTF-8, it does not
parse, it is a link or a folder where a file belongs, or a page has a file name
that is no text, or a `Cargo.toml` or `package.json` whose name or dependencies
bee cannot read reliably), or git cannot say where the project stands, the conclusion is
`unverified` with `commit_unreadable`, the commit, the path and why. A script
that the cost scan opens is followed through a link inside the commit and read
also when it is no UTF-8; a name that is not there, or a link that leaves the
commit, is not scanned and refuses nothing. An unclear part of the default branch blocks each
branch until a person repairs it on the default branch; a plan locked before the
repair stays `unverified`, so then make a new plan with a new request id. Each dependency
that a manifest names is a package folder of the commit, or surely outside the
commit (a registry or git source, a path that leaves the repository, a folder
with no tracked file, a submodule), or unclear. A Cargo `path` to a folder with
no tracked file is outside only when git ignores it or it is a submodule. A
dependency on an npm name needs each folder with that name; a `workspace:` name
that bee finds in no `package.json` is unclear. A `Cargo.toml` with no
`[package]` and no `[workspace]`, one with dependency tables and no package, a
workspace dependency with no workspace root or entry, and a path to a folder
with no package that bee reads are unclear, except a `link:` to a folder with no
`package.json`. A `[patch]` or `[replace]` path makes each package of that
workspace need the folder, and a local path in `overrides`, `resolutions` or
`pnpm.overrides` of a `package.json` does the same for each npm package at or
below it. A source of a `package.json` that is a tracked file, such as a
vendored tarball, needs the folder of the file. That folder, a `link:` folder
with no `package.json` and a folder with an unnamed one are needed also by the
nearest package above them, and need what it needs. A file that must stay
broken, such as a template or a fixture, needs another name on the default
branch, for example `Cargo.toml.in`. Bee does not read `.cargo/config.toml`, or
a source file of another folder that a target, a build script or an include
names. The `enforce` door and
the other modes refuse a merge while the global config, `.bee/config.json` or
`.bee/config.local.json` of the main checkout is there and is no JSON object.
A verdict is `unverified` with `store_unreadable` while a store file that it
rests on is there and cannot be read or parsed; the map gaps name the file. A
byte order mark is not a fault. `bee verify affected` and `full` do not judge
the store.
`--accept-map-change` of `bee verify affected`, with the `--approved-by` name
that only the owner gives, records a claim in the reasons of the report and approves nothing, because a
name from a caller proves no person. So also a right change of a check command
stays `unverified` until the change is in the base or a real approval exists;
bee has no real approval yet. A pure rename can be `rejected`, when the old check
cannot run on the new name; this alone is no fault of the code.

A stored record that an older bee wrote with such a name reads as `unverified`
at `bee verify map`, at the cap and in upkeep. The file does not change, a failed
check in it still counts, and one new `bee verify affected --base <ref>` replaces
it.

## `feature_map` — the automatic feature map

Bee writes the pages under `.bee/verify/verify-app/` from the approved work: at
onboarding, at the cap, at the merge and with `bee verify map --apply`.

```json
{ "feature_map": { "write": "auto" } }
```

| Key | Meaning | Default |
|---|---|---|
| `write` | `auto`: bee writes the map. `off`: bee computes and shows the same actions and writes nothing, also at onboarding. The key does not depend on `acceptance.mode`, and no write is not a proof | `auto` |

Another value, or a `feature_map` that is no object, is `invalid_config`: `bee
verify map` exits `2`, and `bee config validate` reports it.

## `test_impact` — which tests a change needs

`bee test --affected --base <ref>` reads this key to pick commands for the changed files. Without the key it runs the full `commands.test`.

```json
{
  "test_impact": {
    "always": ["cargo clippy"],
    "shared": ["Cargo.toml", "Cargo.lock"],
    "rules": [{ "paths": ["src/billing/**"], "commands": ["cargo test billing"] }]
  }
}
```

| Key | Meaning |
|---|---|
| `always` | commands that join each affected run |
| `shared` | a changed path that matches runs the full suite. `.bee/config.json` is always shared, because it holds this map |
| `rules` | each rule has `paths` (globs) and `commands`, both non-empty. The run is `always`, then the commands of each matching rule in config order, with no repeat |

- The changed files are the diff from the merge base of `<ref>` and HEAD to HEAD, plus uncommitted and untracked files. `--committed` leaves those two out. A rename counts both paths.
- A path under `.bee/` or `docs/`, or a `.md` path, that matches no rule and no shared glob selects nothing. Each other path is a code path. A code path that matches no rule runs the full suite.
- The full suite also runs when the map is malformed (an unknown key counts; a key that starts with `_` is a note) or the base cannot be read. The record says why in `full_reason`.
- A selected command that runs zero tests is red. Give each command one test target, because the count is the total of one command.
- When no code path changed and no rule matches, nothing runs and no record is written.
- `--dry-run` prints the files, the commands and the reason, and runs and writes nothing.

## `code_nav` — code navigation with `bee nav`

`bee nav` gives an agent the outline of a file, one definition and the uses of a
symbol, in TypeScript, JavaScript, Python, Rust and Go. The owner page is
[handbook/code-navigation.md](handbook/code-navigation.md), with the limits of
each language.

```json
{ "code_nav": { "mode": "off", "idle_secs": 300 } }
```

All keys are optional.

| Key | Meaning | Default |
|---|---|---|
| `code_nav.mode` | `off`: each query is `unsupported` with `mode_off`, starts nothing and writes nothing in the project. `auto`: queries run. `shadow`: queries run and go to the log, and the caller gets `unsupported` with `shadow`. The environment variable `BEE_NAV=off` turns it off for one session. No variable turns it on | `off` |
| `code_nav.start_secs` | time limit for the start of the backend, 1 to 120 | `8` |
| `code_nav.query_secs` | time limit for one query, 1 to 60 | `10` |
| `code_nav.max_groups` | groups in one page, 1 to 500 | `30` |
| `code_nav.page_bytes` | bytes in one page, 512 to 65536 | `8192` |
| `code_nav.idle_secs` | idle time before the backend ends, 1 to 3600 | `300` |
| `code_nav.max_open` | files that Bee opens for one reference query, 1 to 500 | `40` |
| `code_nav.load_secs` | time limit for the load of a project by the language server, 1 to 3600 | `180` |
| `code_nav.backend.kind` | the backend. Only `swelsp`. **Global config only** | none |
| `code_nav.backend.python` | absolute path of the Python of the SWELSP environment. **Global config only** | none |
| `code_nav.backend.node` | absolute path of `node`, for the groups `script` and `python`. **Global config only** | none |
| `code_nav.backend.typescript_language_server` | group `script`: absolute path of `lib/cli.mjs` of `typescript-language-server` 5.1.3. **Global config only** | none |
| `code_nav.backend.tsserver` | group `script`: absolute path of `lib/tsserver.js` of `typescript` 5.9.3. **Global config only** | none |
| `code_nav.backend.pyright` | group `python`: absolute path of `pyright/dist/langserver.index.js` of Pyright 1.1.403. **Global config only** | none |
| `code_nav.backend.rust_analyzer` | group `rust`: absolute path of `rust-analyzer` `0.3.3162-standalone`. **Global config only** | none |
| `code_nav.backend.cargo` | group `rust`: absolute path of `cargo`. **Global config only** | none |
| `code_nav.backend.rustc` | group `rust`: absolute path of `rustc`. **Global config only** | none |
| `code_nav.backend.gopls` | group `go`: absolute path of `gopls` `v0.25.0`. **Global config only** | none |
| `code_nav.backend.go` | group `go`: absolute path of `go`. **Global config only** | none |

There are four language groups: `script` (TypeScript and JavaScript), `python`,
`rust` and `go`. Each group has its own backend in each worktree. A group works
when `kind`, `python` and its own keys pass. An absent key makes a question on a
file of that group `unsupported` with `backend_not_configured`; a refused path or
a wrong version gives its own reason. Where `kind` is set, a note names the key.
The other groups still answer, and `bee nav capabilities` lists the missing keys
of each language.
`rust_analyzer`, `cargo` and `rustc` are the real programs: a rustup proxy is
refused with `backend_untrusted`.

A `code_nav.backend` in `.bee/config.json`, `.bee/team.json` or
`.bee/config.local.json` is ignored, and `bee config validate` reports it: a file
of a project must not choose a program that runs. Each path is absolute and
outside the project, and after links are resolved it is a regular file outside
the project. A number outside its range is reported by `bee config validate`, and
`bee nav` uses the default with a line in `notes`.

## Removed keys

**`commands.verify`** was retired in **2.1.0**. `commands.test` is now the one declared test command and every door runs it. If your `.bee/config.json` still has a `verify`, onboarding warns and it is ignored — delete it. Two migrations matter:

- **You recorded both.** Nothing to do beyond deleting `verify` — `test` already governed the dev loop, and it now governs merge and CI too. If your `verify` was materially broader, decide whether that breadth belongs in `test` (paid at the boundary) or in your CI workflow (paid on push).
- **You recorded ONLY `verify`.** You currently have **no test gate at all** — onboarding says so loudly. Move the command to `commands.test`, or set `commands.test` to `"none"` if the repo is deliberately test-free. `"none"` on `verify` no longer declares a no-test repo.

The **top-level** `advisor` key (old "advisor mode") was removed in v0.1.23 (decision fanout-delegation D1). If your `.bee/config.json` still has one, onboarding warns about the stale key and ignores it — delete it. This is **not** the same thing as the `team.<runtime>.advisor` slot above, which is current and valid.

## Other keys

| Key | What it does | Default |
|---|---|---|
| `team` | runtime-keyed role→model map — the job a piece of work is picks the model that runs it; full section above | `code` · `read` · `extraction` · `generation` seeded into `.bee/team.json` per runtime at onboarding when the global config does not set `team` |
| `retry.fallbackChains` | the ordered model chain bee **publishes** on a dispatch for its executor to follow after a *transient* provider failure — explicit-only, no built-in chain, never a retry loop bee runs; full section above | unset — no chain, every payload unchanged |
| `commands` | the host project's `setup` / `start` / `test` commands — full section above | none — captured at onboarding |
| `gate_bypass` | opt-in autopilot with levels `false` · `"normal"` · `"full"` · `"total"` (legacy `true` = normal); set via `bee-hive`'s "Gates" section (gate-bypass levels) | `false` |
| `hooks` | per-hook kill switch — nine hooks: `session-init`, `prompt-context`, `write-guard`, `model-guard`, `state-sync`, `chain-nudge`, `session-close`, `tools-logger`, `codex-subagent-audit` | all `true` (an absent key also reads `true`) |
| `guards` | `idle_gate` (`false` disables the idle intake gate) · `worker_outward` (`false` disables the worker-outward guard — see the section below) · `max_read_lines` (line cap a single inbound file read may pull before the read guard trims it; number > 0) · `memory_root` (one absolute path the write guard will let the agent write — see below) · `cross_project_allow` (list of paths the guard lets this session read although another project owns them — see below) · `supervises` (`"waggledance"` lets this session read the bee store and knowledge of the projects waggledance manages — see below) · `supply_chain` · `supply_chain_allow` · `role_brief_guard` (all three — see the section below) | idle gate on · worker-outward guard on · `800` · no memory root · empty list · off · supply-chain check on · empty list · role-brief check on |
| `bench` | the bounds `bee bench run` holds, one object of numbers — see [`bench`](#bench--the-bounds-bee-bench-run-holds) | the owner's defaults below |
| `cells_archive_on_close` | whether a green `bee close` retires the feature's cells into `.bee/cells/archive/<feature>/`, out of the scan path `status`/`orient` parse on every call. Only fires when every one of the feature's cells is capped or dropped; reverse with `bee cells unarchive --feature <f>`. Set `false` for a repo whose own tooling reads `.bee/cells/*.json` by path | `true` |
| `ship_visibility` | how finished work is surfaced — `"off"` or `"draft-pr"`. An unrecognized value normalizes to `"off"` and says so once, by name | `"off"` |
| `worktree_first` | code-touching feature work lives in its own worktree and the write guard refuses feature edits made in the main checkout; the exact string `"off"` disables that refusal — see [specs/worktree-first.md](specs/worktree-first.md) | on |
| `worktree_cleanup_on_merge` | `bee worktree merge` removes the worktree directory, deletes its branch, and drops its grant by default on a merge that merged something (per-merge opt-out: `--no-cleanup`). Set `false` to opt the whole repo out; a non-boolean value is refused rather than read as either outcome | `true` |
| `uat_stop` | where the `uat` acceptance stop sits — `"merge"` blocks `bee worktree merge` until the gate is approved; `"close"` (the default, i.e. absent) lets the merge land so the product is testable on main, then blocks `bee close` instead. Under `"close"`, exactly what changes: the merge lands the code so the product can be reloaded and tested, the worktree is HELD while `uat` is pending (`--cleanup` and `worktree_cleanup_on_merge: true` are both ignored — the merge result reports `WORKTREE_MERGE_CLEANUP_SUPPRESSED_UAT_PENDING` instead of tearing it down, because a failed uat is fixed in that same worktree and merged again), and `bee close` blocks until the user approves `uat`. `"off"` removes the stop everywhere. Any other value refuses rather than guessing. The legacy `uat_before_merge` boolean is read only as this key's back-compat alias (`true`→`"merge"`, `false`→`"off"`) when `uat_stop` itself is absent — but with BOTH keys absent, the default is `"close"`, not this alias's own true/false shape | absent means `"close"` |
| `staging_before_merge` | whether the repo uses the staging mixing ground; explicit `true` turns it on repo-wide so `bee staging add`/`bee staging rebuild` work. Leaving the key absent or setting it `false` makes both refuse `STAGING_DISABLED` — staging is opt-in — so the repo runs feature worktree -> `uat` gate -> main with no staging step. A non-boolean value refuses `STAGING_CONFIG_INVALID`. This key does not touch the `uat` gate itself — the `uat` gate stays exactly as `uat_stop` configures it | absent means OFF |
| `acceptance.mode` | behavior acceptance — `"off"`, `"observe"` or `"enforce"`. With `off`, `bee verdict plan lock`, `bee verdict submit` and `bee verdict run` exit 2 with kind `acceptance_off` and write nothing. `observe` and `enforce` turn those verbs on. `bee worktree merge` reads it too: `observe` writes one `acceptance observe:` audit row and prints `would pass` or `would block` without stopping the merge; `enforce` refuses with `WORKTREE_MERGE_ACCEPTANCE` unless the current verdict is verified on the worktree head. Set it with `bee config set --key acceptance.mode --value observe`; the value is read from the main checkout, also from a feature worktree. Any other value is refused with the three words | `"off"` |
| `dogfood_repos` | foreign repos whose feedback digest `bee feedback collect`/`rank` (and the [handbook/evolving.md](handbook/evolving.md) loop) fold in — see below | `null` (local digest only) |
| `product_root` | where the project's PRODUCT docs live (`docs/backlog.md`, `docs/specs/`, the product README) when they are NOT beside `.bee/` — a path relative to the bee root, or absolute. For the "workshop + nested product repo" (repo-divorce) topology where `.bee/` sits one level above the product's own git repo. Unset ⇒ the bee root (every ordinary single-root repo is unaffected). A set-but-missing path warns loudly to stderr rather than silently reading nothing. `.bee/*` runtime state and `docs/history/` (bee's own workshop trail) are never affected — only the product's own docs. | unset ⇒ bee root |
| `skillstation.principles` | where the Claude Code runtime gets the `bee-principle-*` skills: `"local"` keeps them in `.claude/skills`; `"hub"` serves them from the Skillstation hub through the MCP tool `skill_get`. Claude Code only: Codex and the plugin trees keep their local copies. One `scripts/install.sh --skillstation` (or `bee onboard --skillstation --apply`) switches a project: it sets this key to `"hub"` in `.bee/config.json`, publishes the principles and removes the local copies in the same run; a failed publish keeps them and reports one skipped entry. Without the flag install leaves the mode as it is. `bee orient` names principles in every project from an index built into bee (skillstation-principles D1-D3, D8-D10) | `"local"` (also when absent) |
| `principles_cap` | whole number, 1 or more. The maximum number of principles that a worker prompt has in full text. Principles that the leader names in the cell field `skills` count, but bee never cuts them. `bee orient` also uses this number as the maximum of principle rows that it prints with their one-line rule. A missing or invalid value reads as the default | `7` |
| `principles_holdout_percent` | whole number, 0 to 100. The share of cells in the `summary` arm: bee puts no ranked principle in full, and each one has a one-line entry. The other cells are in the `full` arm. Skills that the leader names are in full text in both arms. A `test` cell takes the arm of its first dependency. `bee knowledge report` compares the two arms. A missing or invalid value reads as the default | `50` |
| `doc_viewer` | opt-in URL prefix for a local doc viewer (e.g. mdview) — `base_url` + `project` join as `<base_url>/p/<project>/<repo-relative-path>`, so the agent gives a clickable URL instead of a bare path — see below | unset ⇒ bare paths |
| `herding` | `agent_command` / `control_command` — the runtime adapter for `bee herding run`/`--continue` (one external agent as a cell-execution worker), `bee herding interrupt`, `bee herding cancel`, `bee herding wave`, and `bee herding control-loop`; both keys are optional and independent. Canonical doc, not duplicated here: [skills/bee-herding/references/operational-invariants.md](../skills/bee-herding/references/operational-invariants.md) | absent ⇒ today's `claude` spawn, unchanged |
| `herding.supervisor_runtime` | selects the supervisor observer runtime: `"claude"` (default) or `"pi"` (paseo-pi-hardening D9). With `"pi"`, runs `team.pi.supervisor` under `worker-guard` with `BEE_SUPERVISOR_ALLOWED`. | `"claude"` |
| `herding.paseo.broker_tick_secs` | interval in seconds for the Pi leader's internal broker timer (paseo-pi-hardening D8). Runs `bee herding broker tick --json` and sends news to the leader. | `30` |
| `herding.paseo.heartbeat_cron` | cron schedule for the Paseo heartbeat backstop (paseo-pi-hardening D8). Replaces the previous 5-minute default (`*/5 * * * *`). | `"*/30 * * * *"` |
| `herding.budget.tokens_per_job` | token budget per herded job for the Detector's `budget-80` rule (slp-detector D3). A positive whole number. Read by `bee detector tick`. | unset ⇒ the token rule is off |
| `herding.limits.concurrency` / `herding.limits.depth` | non-negative integers (piggery-borrow D3). `concurrency` caps live herding workers: a fresh `bee herding run`, and a `bee dispatch prepare` whose role resolves to a herding agent, counts live workers (wave ledger rows crossed against the live pane list, Paseo agents counted even with no pane list) and refuses at the limit with `{ok:false, reason:"limits.concurrency", live, limit, retryable:true, fix}`, or with `limits.unverifiable` when no live list can be read. `depth` caps nested runs: a run whose `BEE_HERDING_DEPTH` (absent = 0) reaches the limit refuses with `limits.depth`, and with a depth limit set the worker gets `BEE_HERDING_DEPTH` one above its caller. `bee dispatch prepare --explain` prints each check (role, claim, limits) as pass, refuse or skip and writes nothing. The cockpit spawn path (`herdr agent start` + `record-worker`) is not checked. | absent ⇒ no limit; payloads and pane exports byte-identical |
| `herding.agents.<name>.paseo.isolated_config` | boolean flag for a Pi Paseo agent (herding-leader-toil D5). When true, creates an isolated Pi folder at `.bee/runtime/pi-agent/<name>/` and sets `PI_CODING_AGENT_DIR`. | `false` |
| `lead.provider` | the Paseo provider of a leader that `bee lead dispatch` opens for the project supervisor (own-project-supervisor D3). A string such as `"claude"` or `"codex/<model>"`. `"none"` gives the default. | `"claude"` |
| `lead.model` | the model of that leader. A string. `"none"` clears it. | unset ⇒ the provider's own default |
| `lead.mode` | the permission mode of that leader. With `"bypassPermissions"` the leader never asks for a permission. With any other mode, `bee lead board` shows each pending permission as an ask. `"none"` clears it. | `"bypassPermissions"` |
| `lead.thinking` | the thinking level of that leader. A string. `"none"` clears it. | unset ⇒ the provider's own default |
| `curator.enabled` | boolean (scheduled-curator D1). Turns the project's curator on: `bee upkeep due` then reports a `curator` item (skill `bee-curating`), due when a debt count reaches its threshold and `curator.cadence_hours` has passed since the newest `curator-run` audit row. Set it with `bee config set curator.enabled true`; a scheduler (the waggledance daemon tick) dispatches the item's `/bee-curating`. Bee runs no scheduler of its own. A missing or non-boolean value reads as `false` | `false` ⇒ the item is not present and never due |
| `curator.cadence_hours` | whole number of hours, 1 to 720 (scheduled-curator D1, D2). The least time between two curator runs. Debt inside the window shows under `info` as `cadence_not_elapsed` and does not set due. A value out of range or not a whole number falls back to the default | `24` |
| `curator.kinds` | list drawn from `capture`, `promote`, `scribing` (scheduled-curator D1). Which debt the curator counts: `capture` ⇒ `capture_queue` (pending capture stubs), `promote` ⇒ `promote_unsettled` (unapplied promote proposals), `scribing` ⇒ `scribing_orphaned` (cells that ended with no scribing run). A kind left out raises no reason. A value that is not a list, or a list naming anything else, falls back to the default | all three |
| `curator.thresholds.capture` / `.promote` / `.scribing` | whole numbers, 1 or more (scheduled-curator D1). The debt count a kind needs before it raises its reason. A value below 1 or not a whole number falls back to the default for that key alone | `1` each |
| `eval.enabled` | boolean (factory-p1-eval-upkeep D2). Turns the project's eval upkeep on: `bee upkeep due` then reports an `eval` item (skill `bee-eval-upkeep`), due when an error or closed-feature count reaches its threshold and `eval.cadence_hours` has passed since the newest `eval-upkeep` audit row. A scheduler dispatches the item's `/bee-eval-upkeep`. `bee eval run` works with this off; the flag gates the schedule only. A missing or non-boolean value reads as `false` | `false` ⇒ the item is not present and never due |
| `eval.cadence_hours` | whole number of hours, 1 to 720 (factory-p1-eval-upkeep D2, D3). The least time between two eval runs. Debt inside the window shows under `info` as `cadence_not_elapsed` and does not set due. A value out of range or not a whole number falls back to the default | `24` |
| `eval.l1_min_hours` | whole number of hours (factory-p1-eval-upkeep D2, D4, D5). The least time between two L1 steps, read from the newest `eval-l1` audit row and shown as `l1.allowed` on the `eval` item. A value below 24 reads as 24; `bee config set` refuses a value below 24, or not a whole number, with `refused, nothing changed.` and the floor in the text | `24` |
| `eval.thresholds.new_errors` / `.unscored_closed_features` | whole numbers, 1 or more (factory-p1-eval-upkeep D2, D3). `new_errors` ⇒ reason `new_errors`: the error events after the last `eval-upkeep` row reach it. `unscored_closed_features` ⇒ reason `unscored_closed_features`: the features closed after that row reach it. A value below 1 or not a whole number falls back to the default for that key alone | `25` and `3` |
| `eval.candidate_min_count` | whole number, 1 or more (factory-p1-eval-upkeep D2, D6). The event count a fingerprint needs inside the run's window to become a candidate in `bee eval run`; an L0 check key (`check:<id>`) needs the same count of failed score rows (factory-p4-close-loop D3), so there is one threshold, not two. A value below 1 or not a whole number falls back to the default | `10` |
| `eval.after_merge_min_runs` | whole number, 1 or more (factory-p4-close-loop D5). The timing-log rows that must exist after a `bee eval proposal merged` record before `bee eval run` writes a verdict for that key. Under it the report shows `too_few_runs` and writes no event. A value below 1 or not a whole number falls back to the default | `500` |
| `eval.moved_ratio` | number above 0 and at most 1 (factory-p4-close-loop D5). A verdict is `moved` when the rate after the merge is at most this ratio of the baseline, `not_moved` otherwise. A value out of range falls back to the default | `0.5` |
| `eval.thresholds.min_scored_after_merge` | whole number, 1 or more (eval-check-key-fixes D1). The scored rows of its own check that must exist after a `bee eval proposal merged` record before a `check:` key gets a verdict, on top of `eval.after_merge_min_runs`; under it the key stays `too_few_runs`. Calibration and `insufficient_evidence` rows do not count. Fingerprint keys ignore it. A value below 1 or not a whole number falls back to the default | `20` |
| `eval.thresholds.clusters_at_threshold` / `.after_merge_checks_due` | whole numbers, 1 or more (factory-p4-close-loop D6). `clusters_at_threshold` ⇒ reason `clusters_at_threshold`: the keys in `proposals_due` reach it. `after_merge_checks_due` ⇒ reason `after_merge_checks_due`: the merged keys that have `eval.after_merge_min_runs` rows and no verdict reach it. A value below 1 or not a whole number falls back to the default for that key alone | `1` and `1` |
| `deep_verify.enabled` | boolean (deep-verify-stage D5). `bee upkeep due --kind deep` then reports a `deep` item (skill `bee-deep-verify`). The plain `bee upkeep due` never lists it. The `bee deep-verify` verbs work with this off; the flag gates the schedule only. A missing or non-boolean value reads as `false` | `false` ⇒ the item is not present and never due |
| `deep_verify.cadence_hours` | whole number of hours, 1 to 720. The least time after the newest finished `all` run in `.bee/deep-verify.jsonl` before the item is due again. A risk run or a blocked run delays nothing. A value out of range falls back to the default | `24` |
| `deep_verify.risk_paths` | array of globs for the risky code: data loss, security, migration, writes into other projects, install, upgrade and release code. `bee deep-verify range` lists the changed matches as `risk_first` and `bee deep-verify check` reports them. The globs of the commit at the mark, the commit at HEAD and the config on disk add up, so a commit cannot drop a path from the check by removing its glob. A value that is not a list of strings never passes silently: `check` warns, or exits 2 under `before_release`, and `range` and `bee upkeep due --kind deep` warn | none ⇒ no path is risky |
| `deep_verify.release_gate` | `after_release` or `before_release` (deep-verify-stage D6). `after_release`: `bee deep-verify check` warns and exits 0. `before_release`: it exits 1 for risky paths with no deep run, and 2 when the range or the store cannot be read. Any other value reads as `after_release` with a warning | `after_release` |
| `dispatch.thin_peer_boot` | boolean (thin-worker-boot D6). On unless it is exactly `false` (owner choice 2026-11-07, thin-boot-default). `bee herding run` and the hook read it from the main checkout's merged layered config view (global, `.bee/config.json`, `.bee/team.json`, `.bee/config.local.json`), so an explicit `false` in that merged view turns both layers off, also for a worker in a linked worktree. When on AND the session env carries `BEE_HERDING_WORKER=1`, only `bee hook session-init` runs among the boot hooks (every other hook except `activity`, `worker-guard` and `write-guard` still exits 0 silently for a herded worker; the guard hooks stay on) and prints ONLY the embedded `packages/bee/prompts/peer-boot.md` — no handoff, phase, gates, counts, principles or project map, and no handoff adoption or reminder-cache write. No session is registered and `bee hook prompt-context` stays silent, so there is no heartbeat. Only an explicit `false` keeps the full boot: session-init behaves as before, and herded Claude panes and sub-sessions launch without the trimming env. | absent ⇒ on |
| `code_nav` | code navigation with `bee nav`: `mode`, the limits and, in the global config only, `backend` — full section [above](#code_nav--code-navigation-with-bee-nav) | `mode` is `off` |

### `guards.worker_outward` — the three commands a worktree never runs

Inside any linked git worktree — one `bee worktree new` created, granted or not — the write guard
refuses three outward-facing shell commands, in every phase. The location decides, not the caller:
a human working in their own worktree is refused exactly as an execution worker is.

1. **`git push`**, in every spelling the guard resolves a git invocation from (`git -C <path> push`,
   a wrapper, a compound line). `--dry-run` is a push too.
2. **Every `gh` command** except these reads: `pr view|list|status|checks|diff`,
   `run list|view|watch|download`, `issue view|list`, `release view|list|download`, `repo view`,
   `workflow list|view`, `search <anything>`, `cache list`, `label list`, `status`, `auth status`,
   `api` with an explicit GET (`-f`/`-F` fields are allowed then), and `api graphql` with no
   `mutation` in the query. A verb that is not on this list is refused, and so is a `gh` alias —
   the guard cannot read what an alias expands to.
3. **A nested agent launch** — `claude`, `codex`, `pi` or `opencode` (a safety rule, not support) as the command word, through
   `env`, `npx`, `bunx`, `sudo`, `nohup` or `timeout` too. The one exemption is the command
   `bee dispatch prepare` itself returns: a line starting with a configured
   `models.<runtime>.<name>.command`, or `codex exec` carrying `--sandbox read-only` / `-s read-only`.
   `bee` is never judged, so `bee herding run` still opens its pane agent.

Every refusal leads with the remedy for its own form: land through `bee worktree merge` from the
main checkout, push and write to GitHub through `scripts/release.sh` from main, and start a helper
through `bee dispatch prepare`. A cell worker stops and reports the command as blocked.

```jsonc
// .bee/config.json in the MAIN checkout — the worktree's own tracked copy is NOT read
{ "guards": { "worker_outward": false } }
```

The key is read from the main checkout because the worktree is the place being guarded. Setting it
inside the worktree changes nothing, and every refusal says so.

The guard judges command lines, not files. A script that contains a push runs; the line that ran the
script is what the guard saw.

### `guards.memory_root` (GH #71) — letting the agent keep its own memory

The write guard contains every write to the worktree, so the agent's persistent memory at
`~/.claude/projects/<slug>/memory/` is unreachable and durable learnings are lost. Declaring a
memory root is the one escape hatch — and **it takes two steps, on purpose**, because an agent can
edit `.bee/config.local.json` by itself but cannot create the marker file:

```bash
mkdir -p ~/.claude/projects/<slug>/memory
touch ~/.claude/projects/<slug>/memory/.bee-write-root
```

```jsonc
// .bee/config.local.json  (gitignored — never the tracked .bee/config.json)
{ "guards": { "memory_root": "~/.claude/projects/<slug>/memory" } }
```

**Understand what you are granting.** A declared root is a place bee will let the agent write **at
any phase, with no gate, no reservation and no hold** — writes there skip those checks entirely,
which is the point: a learning must be recordable even at phase `idle`, when the intake gate is
shut. Declare a directory that holds nothing but memory.

The root is honored only while the `.bee-write-root` file is there — delete it and the grant is off
immediately, with no config edit. Everything else stays denied exactly as before: traversal out of
the root, a symlink inside it that resolves outside it, and `~/…`/`$HOME/…` *target* spellings (only
absolute target paths are honored; the leading `~` is expanded in the **config value** alone). A
root is refused outright — after resolving symlinks — if it is the filesystem root, a bare home
directory, a directory that contains this worktree, anything inside or containing a `.git`/`.bee`
directory, or not an existing directory. Refused, malformed, or unset means today's behavior,
unchanged. The `apply_patch` tool path never honors a memory root.

### `guards.cross_project_allow` — reading another project on purpose

The write guard refuses every read, search or shell command that touches the tree of another
project, and the refusal names the remedy: hand the work to that project's leader through
waggledance (`waggledance state <project-id>`, then `waggledance dispatch --project <project-id> --leader`; the fallback is `waggledance_ask_state`, then `waggledance_dispatch` with `leader: true`). This key is
the one exception for a user who wants a research read of another repo from this session.

```jsonc
// .bee/config.json
{ "guards": { "cross_project_allow": ["/home/me/work/other-repo", "~/work/shared"] } }
```

- The value is a list of absolute or `~` path prefixes. A path under one of them is not refused.
- The key is governed: `bee config set` and agent edits are refused. Only the user edits it.
- A path under a `permissions.additionalDirectories` entry in the user, project or project-local
  Claude settings is also allowed. Those entries need no copy in this key.

### `guards.supervises` — reading the projects waggledance manages

A repo that supervises other projects through waggledance sets this key so its session can measure
them. Only the exact string `"waggledance"` grants anything; any other value grants nothing.

```jsonc
// .bee/config.json
{ "guards": { "supervises": "waggledance" } }
```

- Only the user sets it, by hand-editing `.bee/config.json` or `.bee/config.local.json`. The key is
  governed: `bee config set` and agent edits that add or change it are refused, while the other
  `guards.*` keys stay settable. (D1 of `docs/history/supervisor-read-scope/CONTEXT.md`)
- The guard asks `waggledance list --json` for the registry only when a path already belongs to
  another project. It finds `waggledance` on the hook `PATH`, never one inside this project, and
  stops it after 2 seconds. A failing, slow or unparseable answer grants nothing and the refusal
  says the registry was not readable. (D2)
- A project is managed when its root equals a registry `root_path` after resolving symlinks, or
  shares that root's git common dir, so a `<repo>--wt--<slug>` worktree counts. (D3)
- The readable surface of a managed project is `.bee/**` and `docs/knowledge/**`, minus secret-shaped
  files and any `config.local.json`. A Grep over a surface directory that holds such a file is
  refused. (D4)
- Read, Grep and Glob must stay inside the surface; Glob also refuses `..` in its pattern. A shell
  command is granted only when it has no newline, `$`, backtick, glob, brace or redirect (except
  `2>/dev/null` and `2>&1`), no `cd`, runs with its cwd inside this project, and every segment starts
  with `cat`, `head`, `tail`, `wc`, `ls`, `jq`, `bee knowledge report` or `bee report outcomes`. Any
  other command, including `git`, `rg` and `sqlite3`, stays refused. (D5)
- Without the key every refusal text is unchanged. With it, a refusal adds one sentence naming the
  rule that tripped and the readable surface, that the registry was not readable, or that the
  project is not in the registry. (D7)

### `guards.supply_chain`, `guards.supply_chain_allow` and `guards.role_brief_guard`

- `guards.supply_chain` — the supply-chain hook checks a package-manager install in a Bash command
  against known-malware advisories before it runs. `"off"` disables it; any other value, or no key,
  leaves it on. **The hook sends package names and versions to `api.osv.dev`.** An answer is cached
  in `.bee/cache/supply-chain-osv.json`. When OSV is unreachable the install is allowed with a
  warning that it was not checked. After a package-manager command, the same hook reports files that
  can outlive the session and changed during it.
- `guards.supply_chain_allow` — a list of `<ecosystem>:<name>` entries (for example `"npm:left-pad"`)
  whose install the hook lets through without a verdict.
- `guards.role_brief_guard` — the model guard refuses an Agent call whose prompt holds a bee role
  brief but carries no `bee dispatch prepare` marker. `"off"` disables that one check; the guard's
  other checks stay on.

```jsonc
// .bee/config.local.json
{ "guards": { "supply_chain": "off", "supply_chain_allow": ["npm:left-pad"], "role_brief_guard": "off" } }
```

### `bench` — the bounds `bee bench run` holds

The owner's bounds on a benchmark batch (decision `40f1da30`). Every key is a whole number; an absent or non-numeric key reads as its default. Both setups of a batch get the same caps.

```jsonc
{
  "bench": {
    "run_output": 100000,
    "run_cache_read": 8500000,
    "run_secs": 2700,
    "idle_secs": 900,
    "batch_output": 1500000,
    "batch_cache_read": 125000000,
    "max_capped": 3
  }
}
```

| Key | What it bounds | Default |
|---|---|---|
| `run_output` | output tokens one run may spend; past it the run is cancelled and recorded `capped` with this key's name | `100000` |
| `run_cache_read` | cache-read tokens one run may spend; same refusal | `8500000` |
| `run_secs` | seconds one run may last; passed to `bee herding run` as `--ceiling` and checked by the runner | `2700` |
| `idle_secs` | seconds without worker activity before the run ends; passed as `--idle-timeout` | `900` |
| `batch_output` | output tokens a whole batch may spend; the batch stops before a launch when the remainder is below `run_output` | `1500000` |
| `batch_cache_read` | cache-read tokens a whole batch may spend; the batch stops before a launch when the remainder is below `run_cache_read` | `125000000` |
| `max_capped` | capped runs after which the batch stops for the owner | `3` |

Tokens are counted from the live transcript, one usage per message id. A capped run counts as not correct.

### `dogfood_repos` (P18, evolving loop)

Other repos running bee whose collected friction should feed into ranking here. Accepts a bare path
array or `{path,label}` objects (both normalize to objects); each entry is `realpath`-contained and
must have its own `.bee/feedback-digest.json` already written (`.bee/bin/bee feedback
digest` in that repo). A configured repo that is missing, unreadable, or dead is **skipped with a
warning**, never thrown:

```jsonc
{
  "dogfood_repos": [
    { "path": "../anphabe-gogl", "label": "anphabe-gogl" }
  ]
}
```

Every field pulled from a listed repo's digest is **revalidated and datamark-wrapped** by
`mergeDigests` before it is used (decision D2b) — this repo never trusts a foreign digest's bytes as
written. `null` (the default) means `collect`/`rank` return the local digest only, and
`corroboration` is 1 for every cluster (see `docs/07-contracts.md`'s evolving contract).

### `doc_viewer` (decision `4205835b`) — clickable doc links in agent prose

Two fields, no template to get wrong:

```jsonc
{
  "doc_viewer": {
    "base_url": "http://10.255.255.254:7700",
    "project": "beedashboard"
  }
}
```

bee joins them as `<base_url>/p/<project>/<repo-relative-path>` — mdview's own URL layout — and
reads the result into the session preamble and the compaction capsule, so every doc reference the
agent writes for the rest of the session is that URL instead of a bare path (e.g.
`docs/history/<feature>/plan.md`). This is opt-in and scoped to agent prose only: `bee orient`,
`bee status`, and every other CLI surface keep printing bare paths regardless of the key.

**Unset** is today's behavior, unchanged and silent — every doc reference stays a bare path.

**Half-set is loud, not silent.** `base_url` without `project` (or either one empty, or `doc_viewer`
set to something that is not an object) produces no URL, plus one stderr line naming the key. A key
that looks configured but quietly does nothing is worse than one left unset, so bee warns instead of
staying quiet.

**The one limit.** bee joins the URL; it does not encode it. A repo-relative path that contains a
space (or another character a URL cannot carry as-is) has to be percent-escaped by whoever writes the
link — bee will not do it for you.

### `herding.supervisor_runtime` and `herding.paseo` — supervisor and Paseo controls

Three keys configure supervisor execution and the Paseo channel (paseo-pi-hardening D8, D9):

#### `herding.supervisor_runtime`

Selects the runtime for the supervisor observer tick: `"claude"` (default) or `"pi"`.

When set to `"claude"`, the supervisor runs through Claude with model `team.claude.supervisor`.

When set to `"pi"`, the supervisor runs through Pi (paseo-pi-hardening D9, store `e2af1dab`):
- `team.pi.supervisor` must resolve to a herding agent with provider `pi`, or a plain model slot.
- Other providers (such as `claude`) refuse before spawn with a `FIX:` message.
- Refuses before spawn if `.pi/extensions/bee-guard` is missing from the main repository root.
- Spawns in the main repository root with:
  ```text
  pi --print <prompt> --model <model> [--thinking <level>] --no-session --no-extensions -e <main root>/.pi/extensions/bee-guard --tools read,grep,find,ls,bash
  ```
- Sets `BEE_SUPERVISOR_ALLOWED` so `worker-guard` enforces the supervisor allowlist on all shell commands.

#### `herding.paseo.broker_tick_secs`

Sets the interval in seconds for the Pi leader's internal broker timer (paseo-pi-hardening D8, store `f26723a1`).
The default value is `30` (positive integer).
Every interval, the extension runs `bee herding broker tick --json`.
When the tick reports news, it starts a model turn or delivers a steer message.

#### `herding.paseo.heartbeat_cron`

Sets the cron schedule for the Paseo heartbeat backstop (paseo-pi-hardening D8, store `f26723a1`).
The default value is `"*/30 * * * *"` (superseding the previous 5-minute default).
If the marker file contains a different cron, `ensureHeartbeat` updates the heartbeat schedule on session start.
On session shutdown (except reload), the extension stops the broker timer and awaits heartbeat deletion (`paseo heartbeat delete <id>`).

#### `herding.budget.tokens_per_job`

Sets the token budget per herded job for the Detector's `budget-80` rule (slp-detector D3, store `936eb9a8`).
The value is a positive whole number of tokens.
The default is unset, and an unset key turns the token rule off.
`bee detector tick` reads the key and fires one `budget-80` event when a live job's `usage.total_tokens` reaches 80% of it.

#### `herding.agents.<name>.paseo.isolated_config`

Configures an isolated Pi directory for a Paseo agent (herding-leader-toil D5, store `8fa9692a`, contract store `db780128`).
This key applies only when `provider` is `"pi"`.
The default value is `false`.

When set to `true`:
- bee keeps an isolated Pi directory at `.bee/runtime/pi-agent/<name>/`.
- The directory links `auth.json` to `~/.pi/agent/auth.json`.
- The directory links `models.json`, `models-store.json`, and `npm` when those sources exist in `~/.pi/agent/`.
- The directory writes `settings.json` with `{"defaultProjectTrust": "always", "quietStartup": true}`.
- The directory creates empty `skills/` and `extensions/` subdirectories.
- bee passes `PI_CODING_AGENT_DIR=<path>` in the environment of the worker process.
- bee never replaces an existing real file or directory where a link belongs; it reports the item.
- A missing `~/.pi/agent/auth.json` refuses the worker spawn with a `FIX:` message.

### `lead` — the leader that the project supervisor opens

The human session of a bee project is the supervisor of that project when the Paseo daemon is reachable (own-project-supervisor D1). It gives each request to a leader through `bee lead dispatch`. Four keys under `lead` set that leader:

```json
{ "lead": { "provider": "claude", "mode": "bypassPermissions" } }
```

- `lead.provider` is the Paseo provider. The default is `claude`.
- `lead.model` is the model. The default is unset, so the provider picks.
- `lead.mode` is the permission mode. The default is `bypassPermissions`. Permission asks show on `bee lead board` only when this key is another mode. A session outside Paseo sees the open asks at each prompt.
- `lead.thinking` is the thinking level. The default is unset.

The value `"none"` clears a key, so no flag reaches Paseo. `bee lead dispatch` has no provider, model or mode flag: these keys are the only control. The config keys `human_session_role = "leader"` still make the human session a leader.

## Full sample to copy

Clean JSON — paste into `.bee/config.json` and edit values (keep any existing `commands` you already have):

```json
{
  "commands": { "setup": "npm install", "start": "npm run dev", "test": "npx jest --onlyChanged" },
  "gate_bypass": false,
  "guards": { "idle_gate": true, "max_read_lines": 800 },
  "team": {
    "claude": {
      "code": { "model": "sonnet", "effort": "medium" },
      "read": "haiku",
      "extraction": "haiku",
      "generation": "sonnet",
      "review": "opus",
      "advisor": "opus"
    },
    "codex": { "code": null, "read": null, "extraction": null, "generation": null }
  }
}
```

The full, copyable version of this file lives at [`.bee/config-sample.json`](../.bee/config-sample.json) — it carries every key bee actually reads, each with a `_doc` note, plus a `dogfood_repos` example. `product_root` is documented there but deliberately left unset: a set-but-missing path warns on every read, so it is the one key you add only when the topology needs it.

A second, ready-to-run demo lives at [`.bee/config-sample-cli-executors.json`](../.bee/config-sample-cli-executors.json): the same file with the `generation` slot dispatched to **agy** (Antigravity, `Gemini 3.5 Flash (High)`) wrapped in `bash -lc '… "$(cat)"'` because that CLI does not read the worker prompt from stdin, and the `review` slot sent to the `claude-sonnet` herding agent. Copy it only if those CLIs are installed — otherwise every worker dispatch fails. Presets and the per-flag reasoning: [`docs/model-presets.md`](model-presets.md).

> **`ceiling` has no entry** — it is not a role name and never was configurable. The strongest model is always the one you run the session on, and a cell reaches it through `bee cells escalate`, not through this file.
>
> `review` and `advisor` appear in the sample above to show their shapes. A fresh `bee onboard` writes neither on purpose — both already resolve with no key at all.
>
> **`team.pi` is not in this copy sample on purpose** — the pi runtime is herding-only, so every slot needs a `herding.agents` entry standing behind it (pi-support D5/D6). Copy its block out of [`.bee/config-sample.json`](../.bee/config-sample.json) when you mean to run Pi, and read the delivery paths with it — sync `bee herding run` output is the contract to plan on, and the opt-in async drain is at-least-once with `job_id` as the dedupe key: [Pi](#pi--teampi-is-herding-only).
