# leader-waggledance-hold — brief

Lane: docs. Class: docs. PBI: p-19dda20f.

## Asked

The owner gave this rule on 2026-12-01 and again on 2026-12-08, both times
through `/bee-knowledge-upkeep`: before a leader ends a turn while work it
handed out still runs, it runs `waggledance hold --why "<what it waits for>"`;
when that work reports, it mails its result or runs `waggledance hold --release`.

## Found

- Decision 33348f86 records the rule and names p-19dda20f as its doctrine
  build. The PBI is still `proposed`.
- No shipped doctrine carries it: `rg "hold --release"` finds only
  `docs/decisions/index.md:2751`.
- The waggledance CLI has the verb: `waggledance hold [--why] [--minutes]
  [--release]` and `waggledance mail send --to --corr --kind`.
- `packages/bee/LEADER.md` § Communication already holds the human-wait rule:
  "A turn that ends waiting on the human … marks the wait before it ends". The
  hold rule is its twin for handed-out work.
- A new rule id needs one `<!-- rule: <id> -->` marker in `packages/bee/LEADER.md`
  and one row in `## AGENTS.md rule homes` of
  `docs/knowledge/areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md`
  (`tests/rule_index_parity.rs`).

## Decisions

- D1: The rule ships as `agents-hold-handed-out-work` in
  `packages/bee/LEADER.md` § Communication, right after the human-wait
  paragraph.
- D2: The rule applies only when the `waggledance` CLI is on PATH. A host with
  no waggledance has nothing to tell.
- D3: "Work the leader handed out" means a dispatched worker, a background job
  or a waggledance run.
- D4: A Stop-hook check stays out of scope; the PBI names it as optional.

## Rule text

```
<!-- rule: agents-hold-handed-out-work -->
A turn that ends while work the leader handed out still runs — a
dispatched worker, a background job, a waggledance run — marks that
wait before it ends when the `waggledance` CLI is on PATH:
`waggledance hold --why "<what it waits for>"`. When that work
reports, mail the result (`waggledance mail send`) or run
`waggledance hold --release`.
<!-- /rule -->
```

Index row spoken line: before a turn ends while handed-out work still runs,
run `waggledance hold --why "<what it waits for>"`; when the work reports, mail
the result or run `waggledance hold --release` (leader-waggledance-hold D1, D2,
D3; decision 33348f86).

## Will write

- `packages/bee/LEADER.md`: the marked rule block.
- `.bee/LEADER.md`, `.bee/onboarding.json` and the release manifest: the
  `bee dev regen` output.
- The rule-homes row with its `spoken:` line and an empty `applied_at:`.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md | suspect | the rule index that must gain the row |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee/LEADER.md` | the shipped leader doctrine |
| `packages/bee-rs/crates/bee/tests/rule_index_parity.rs` | marker and index parity |

## Proof

`cargo test --release --manifest-path packages/bee-rs/Cargo.toml --test rule_index_parity --test pointer_integrity --test verb_doctrine_home` and `bee knowledge index --check`.
