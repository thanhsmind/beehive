# CONTEXT: ship-host-standard

## Ask

The owner, 2026-11-29: "đóng gói tất cả thành tiêu chuẩn để có thể triển
khai rộng khắp, không lưu riêng" — package everything as the shipped bee
standard, so every host project runs the same workflow as beehive. Nothing
may live only in a private agent memory note or a beehive-only file.

Three proposed PBIs carry it: p-00400ce7 (CLAUDE.md dispatch section),
p-0433a76f (verb know-how out of private memory), p-d0618630 (generic
rules out of beehive LEADER.md). They run as one feature with three
disjoint cells, each with its own tester.

## Red

- The "Dispatch is asked for here" section lives only in beehive
  `CLAUDE.md` (commit ebc57c1a7). The shipped template
  `CLAUDE_MD_IMPORT_SECTION` in `onboard/templates.rs` carries only the
  `@AGENTS.md` import, and `plan.rs` step 5b appends nothing to a host
  CLAUDE.md that already imports AGENTS.md.
- Verb shapes that cost leaders retries (cap report shape, leader-check
  payload, worktree-session control verbs, release lane steps, governed
  config keys, the close impact door) live only in two private memory
  notes of one machine.
- beehive `LEADER.md` holds generic leader rules (Act. Don't ask., A
  question is a question, Speed, Short responses) that no other host
  receives.

## Locked decisions

- **D1** (f01969bc): the shipped host CLAUDE.md template carries a
  `## Dispatch is asked for here` section after the bee import section.
  `bee onboard` writes it into a new CLAUDE.md and appends it to an
  existing CLAUDE.md that lacks that heading, changing no other byte.
- **D2** (055bff00): generic bee verb know-how lives in the refusing
  verb's own FIX line; what no single refusal can carry lives in the
  shipped playbook `packages/bee/playbooks/verb-shapes.md`, indexed from
  `.bee/LEADER.md`. A private memory note holds only a pointer.
- **D3** (3fc05d7b): the generic leader rules move into the shipped
  `packages/bee/LEADER.md`; beehive `LEADER.md` keeps Release, Report
  back to waggledance, ASD-STE100, and the beehive-only build notes.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/doctrine-layer/placement-and-anchoring.md | suspect | doctrine reaches hosts by copy; anchors pin rules |
| docs/knowledge/areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md | suspect | what may be duplicated between AGENTS.md, CLAUDE.md and LEADER.md |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/onboard/templates.rs` | the CLAUDE.md template text |
| `packages/bee-rs/crates/bee/src/onboard/plan.rs` | which CLAUDE.md action onboard plans |
| `packages/bee-rs/crates/bee/src/onboard/apply.rs` | how the CLAUDE.md action writes |
| `packages/bee/LEADER.md` | the shipped leader doctrine |
| `packages/bee/playbooks/` | the shipped on-demand playbooks |

## Proof

Each cell's related tests, then `bee test` once in the worktree before
merge.

## Out of scope

Rewriting the memory notes themselves: the leader shrinks them to
pointers after merge, outside the repo.
