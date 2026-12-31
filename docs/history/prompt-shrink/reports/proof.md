# Proof of the prompt shrink (cell ps-13)

Base `9f253eb96`. Committed head `fb14a1537`. The tester wrote none of the text under test.

## Result

| Criterion | Result |
|---|---|
| Each removed duty is still said to the same reader | passed, no blocking loss |
| Each prompt renders for its role and transport with no left placeholder | passed |
| The hats keep their order and their one home, and the gate asks for the consult | passed |
| Only words changed in the Rust sources | passed |
| The affected checks pass on the committed head | **unverified** |

## What stays unverified

`.bee/bin/bee test --affected --base 9f253eb96` did not run. The worker guard refused it in this pane, because it starts the full suite. Its remedy is the cell verify, and that command ran. No record for `fb14a1537` was in `.bee/logs/test-results.json` of this worktree at the end of the round.

Missing evidence:

1. `cargo clippy` with `-D warnings`, on the committed head.
2. The full `cargo test --release --no-fail-fast`, on the committed head.

The dry run of the command selects these two. The leader can run the command one time in this worktree on the committed head.

## What ran

| Command | What it showed |
|---|---|
| `bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test pointer_integrity --test agent_text_unhobbled --test rule_index_parity` | exit 0; 3, 10 and 8 tests passed, 0 failed |
| the same command with `--test repository_text_rules` only | 17 passed, 0 failed; it holds the one pin list that ps-9 changed |
| `git diff 9f253eb96 -- skills packages/bee expertise packages/bee-rs AGENTS.md CLAUDE.md` | read one time, as a word diff |
| `bee onboard`, `dispatch prepare`, `herding run --dry-run` and `state gate`, all in one temporary project | the renders and the gate refusal below |

The program in the temporary project was the build of this worktree. The two files have the same SHA-256. `.bee/bin/bee` of the worktree is a link to the program of the main checkout, so it was not used for the renders. No agent and no pane started.

## Part 1: the removed lines

No duty, limit, right, condition or stop was lost in a way that blocks. Most of the removed text is a reason, an example or a second copy. The items of `report-1.md` and the rows of `report-2.md` have a home that the same reader opens.

These small changes do not block. The leader can keep them or put a line back:

| File | What left | Reader | Effect |
|---|---|---|---|
| `skills/bee-reflect/SKILL.md` | four cases in which the agent starts the skill | leader | Intended. The unchanged front matter lets only the user start it. |
| `expertise/review-author.md` | "Keep the exchange about the code" | author of a change | A rule of tone. The steps to reproduce, prove and record a finding stay. |
| `expertise/static-rules.md` | the names of rule tools for .NET, Java, Kotlin, Ruby, PHP, Swift and Elixir | author of a check | A list of examples. The order of choices and the owner decision on a new tool stay. |
| `expertise/review.md` | the definitions of twelve code smells | reviewer | The names and the repairs stay. |
| `expertise/decisions.md` | "Design for review after the fact" | writer of a decision | A heading idea with no separate duty. |

### The points of the leader

| Point | Answer | Line that keeps it |
|---|---|---|
| (a) verifier on a different model family | kept | `skills/bee-planning/playbooks/session/orchestrate.md:36`. Only the reason "same blind spot" and the second copy left. |
| (b) "a failing brief stops that track" | kept, one of two different texts won | `orchestrate.md:94`: "stops that track's next refill, not the current one". Base said "stops that track" at line 118, and "stops the next refill on failure, not the current one" at line 158. |
| (c) babysit: the other three modes never land | kept | `babysit.md:23-24`: "Only `drive` lands", and `babysit.md:89`. The trigger phrases are at `babysit.md:18-23`. `skills/bee-planning/references/steer-recipes.md:10` sends the phrases there. |
| (d) current slice only | kept | `skills/bee-planning/references/cells.md:100`, `skills/bee-planning/SKILL.md:150-153` and `playbooks/feature/feature.md:52` |
| (e) `project-supervisor.md` | kept | never builds: 21. Relay is not a task: 34. No code of another project: 36. No edit, claim, gate, merge or release: 37. No answer for the human: 158. |
| (e) `supervisor.md` | kept | never builds: 17. No edit, claim, gate, merge or release: 44-45. No answer for the human: 159. No code of another project: 205. |
| (f) the other expertise files | kept | All were read. Rules, limits and checks stay. The four small changes in expertise files are in the table above. |

## Part 2: the renders

No render has a left `{{` or `{{#if`.

| Reader | Transport | Parts that were seen |
|---|---|---|
| worker, code | native | Implementer block, check limits, `execute.md`, status tokens, finish command, commit trailer |
| worker, test | native | Tester block, check limits, `execute.md`, status tokens, finish command, commit trailer |
| worker, code | herding, write brief | Implementer block, check limits, ack, proof command, files, report first, result last, proof field; no native finish command |
| worker, test | herding, write brief | Tester block and the same parts; no native finish command |
| advisor, seat `hat-risks` | herding, read-only brief | seat line, pointer to "Hat wave", one answer only, read-only shell rules, digest contract |
| reviewer | herding | frozen head, `REVIEW_HEAD_MISMATCH`, ack, report first |
| gather | herding, read-only brief | read-only contract, digest contract, read-only shell rules |

The native renders use the `codex` runtime, because this project resolved the `claude` runtime to herding. The advisor, the reviewer and the gather prompts were rendered for herding only. Their templates have no transport condition. The advisor and gather bodies were also read in full.

## Part 3: the hats

- The section "Hat wave" in `skills/bee-hive/references/gates-and-delegation.md` is the same as at the base, byte for byte.
- These texts lead to it: `skills/bee-planning/SKILL.md:92`, `skills/bee-shaping/SKILL.md:81`, `packages/bee/LEADER.md:31`, `packages/bee/prompts/advisor.md:5`, the gate text (`set_gate.rs:647`) and the Stop text (`nudges.rs:458`).
- The order is the same: a sketch, the seats in parallel with one answer each, then the leader decides.
- In the temporary project, `state gate --name execution` and `state gate --merge` on `high-risk` work with no consult both ended with exit 1. The text was: "execution approval refused for high-risk work — the advisor consult is missing or stale", then "run the five hats one time (bee-hive, "Hat wave"), then record" and "No gate was changed."

## Part 4: no runtime change

The Rust diff has four files. In `herding/mailbox.rs`, `hooks/prompt_context.rs` and `hooks/session_close/nudges.rs` only string literals differ. In `tests/agent_context_surface/mod.rs` one listed pair was added for the rendered description of `bee-evolving`. The diff of `scripts/`, `principles.rs`, `AGENTS.md` and `CLAUDE.md` is empty.

## Part 5: the affected checks

Unverified. See "What stays unverified".

## Judge blocks

Each block judges the text of one cell. No block covers the affected run.

```json ps-1
{
  "schema": "judge-verdict/1",
  "verdict": "PASS",
  "checks": [
    {
      "id": "duties-kept",
      "status": "PASS",
      "evidence": "Removed lines of prompts/worker-cell.md, the five agent templates and execute.md read; each row of report-2.md for these files has a line in worker-cell.md (check limits, stops, protect data, no approval for the owner)."
    },
    {
      "id": "renders",
      "status": "PASS",
      "evidence": "Worker code and test prompts render native and herding with no left placeholder; native has the finish command, herding has the proof field only."
    }
  ],
  "fixability": "automatic",
  "confidence": "high"
}
```

```json ps-2
{
  "schema": "judge-verdict/1",
  "verdict": "PASS",
  "checks": [
    {
      "id": "duties-kept",
      "status": "PASS",
      "evidence": "Removed lines of bee-hive, its references and both supervisor playbooks read; project-supervisor.md:21,34,36,37,158 and supervisor.md:17,44-45,159,205 keep the limits."
    },
    {
      "id": "hats",
      "status": "PASS",
      "evidence": "Hat wave section is byte-identical to 9f253eb96."
    }
  ],
  "fixability": "automatic",
  "confidence": "high"
}
```

```json ps-3
{
  "schema": "judge-verdict/1",
  "verdict": "PASS",
  "checks": [
    {
      "id": "words-only",
      "status": "PASS",
      "evidence": "Diff of mailbox.rs, prompt_context.rs and nudges.rs changes string literals only."
    },
    {
      "id": "renders",
      "status": "PASS",
      "evidence": "Write and read-only herding briefs render; ack, atomic rename, report first, result last and shell rules are present."
    },
    {
      "id": "gate",
      "status": "PASS",
      "evidence": "High-risk execution gate refuses without a consult and names the five hats, exit 1."
    }
  ],
  "fixability": "automatic",
  "confidence": "high"
}
```

```json ps-4
{
  "schema": "judge-verdict/1",
  "verdict": "PASS",
  "checks": [
    {
      "id": "duties-kept",
      "status": "PASS",
      "evidence": "Removed lines of bee-swarming, bee-tdd and bee-capturing read; the spawn, transcript, role and supersede rules keep a line in the skill or its reference."
    },
    {
      "id": "pointers",
      "status": "PASS",
      "evidence": "pointer_integrity passed 3 of 3 after the doctrine_ref moved to line 72."
    }
  ],
  "fixability": "automatic",
  "confidence": "high"
}
```

```json ps-5
{
  "schema": "judge-verdict/1",
  "verdict": "PASS",
  "checks": [
    {
      "id": "duties-kept",
      "status": "PASS",
      "evidence": "Removed lines of bee-planning and bee-shaping read; current slice only stays at cells.md:100 and SKILL.md:150-153, the question stop rule at bee-shaping SKILL.md:76-78."
    },
    {
      "id": "hats",
      "status": "PASS",
      "evidence": "bee-planning SKILL.md:92 and bee-shaping SKILL.md:81 lead to Hat wave."
    }
  ],
  "fixability": "automatic",
  "confidence": "high"
}
```

```json ps-6
{
  "schema": "judge-verdict/1",
  "verdict": "PASS",
  "checks": [
    {
      "id": "duties-kept",
      "status": "PASS",
      "evidence": "Removed lines of the playbooks read; orchestrate.md:36 and 94, babysit.md:23-24 and 89 and feature.md:52 keep the rules that the leader asked about."
    }
  ],
  "fixability": "automatic",
  "confidence": "medium"
}
```

```json ps-7
{
  "schema": "judge-verdict/1",
  "verdict": "PASS",
  "checks": [
    {
      "id": "duties-kept",
      "status": "PASS",
      "evidence": "Removed lines of the herding skills read; each row of the removed role-merge table and each red flag has its rule in the body; the stop-file rule stays in operational-invariants.md and SKILL.md."
    },
    {
      "id": "facts",
      "status": "PASS",
      "evidence": "The corrected token error and the count of nine signals match herding/wave.rs and the listed signals."
    }
  ],
  "fixability": "automatic",
  "confidence": "medium"
}
```

```json ps-8
{
  "schema": "judge-verdict/1",
  "verdict": "PASS",
  "checks": [
    {
      "id": "duties-kept",
      "status": "PASS",
      "evidence": "Removed lines of the craft skills read; severities, dispatch order and stop rules keep a line in the skill body or its references."
    }
  ],
  "fixability": "automatic",
  "confidence": "medium"
}
```

```json ps-9
{
  "schema": "judge-verdict/1",
  "verdict": "PASS",
  "checks": [
    {
      "id": "duties-kept",
      "status": "PASS",
      "evidence": "Removed lines of the upkeep, review and research skills read; Gate A and B, no push, issue text as data and the UAT rules stay. The four self-start cases of bee-reflect left on purpose, in line with its front matter."
    },
    {
      "id": "pin",
      "status": "PASS",
      "evidence": "repository_text_rules passed 17 of 17 with the added bee-evolving pair."
    }
  ],
  "fixability": "automatic",
  "confidence": "high"
}
```

```json ps-10
{
  "schema": "judge-verdict/1",
  "verdict": "PASS",
  "checks": [
    {
      "id": "duties-kept",
      "status": "PASS",
      "evidence": "Removed lines of the principles and their cited guides read; rules, thresholds and headings stay, reasons and examples left."
    },
    {
      "id": "selector",
      "status": "PASS",
      "evidence": "Diff of principles.rs is empty; rule_index_parity passed 8 of 8."
    }
  ],
  "fixability": "automatic",
  "confidence": "high"
}
```

```json ps-11
{
  "schema": "judge-verdict/1",
  "verdict": "PASS",
  "checks": [
    {
      "id": "duties-kept",
      "status": "PASS",
      "evidence": "Removed lines of the other guides and the design text read; the small changes that do not block are in the table of part 1, and no limit or stop was lost."
    }
  ],
  "fixability": "automatic",
  "confidence": "medium"
}
```

```json ps-12
{
  "schema": "judge-verdict/1",
  "verdict": "PASS",
  "checks": [
    {
      "id": "copies",
      "status": "PASS",
      "evidence": "A fresh onboard from this worktree gives the same files for each full skill in .claude/skills; the other files there are hub alias stubs, and the set of skill folders is the same as at the base. 74 of the .agents skill folders equal their source; five files in three more differ only by removed runtime blocks."
    },
    {
      "id": "pins",
      "status": "PASS",
      "evidence": "pointer_integrity, agent_text_unhobbled, rule_index_parity and repository_text_rules passed on fb14a1537."
    }
  ],
  "fixability": "automatic",
  "confidence": "medium"
}
```
