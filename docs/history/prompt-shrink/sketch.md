# Sketch: prompt shrink

No solution is chosen here. The seats read this page, `CONTEXT.md` and the three input files in the scratch folder that the brief names.

## Goal

An agent that uses bee reads less text for the same result. It opens less work that nobody asked for. Each limit, proof, gate and right of the owner acts as before.

## Scope and limits

Decisions D1 to D9 of `CONTEXT.md` are settled. In scope: about 245,000 words in 234 source files, the prompt text that Rust builds, and the parts of `packages/bee/design` that bee owns. Out of scope: runtime logic, the release flow, the principle selector, a new check, a word target.

## Facts

- The inventory was counted again on the base: 234 files, no difference. Skills 45,557 words, references in skills 118,597, expertise 58,928, principles 9,825, playbooks 5,896, prompts 2,373, agent templates 1,720, common text 1,883.
- The trial patch applies to the base without a conflict. It cuts 10 files from 10,773 to 8,569 words. Nobody built it, ran it or checked it against the contract tests.
- `packages/bee/prompts/*.md` and the agent templates are compiled into the binary. `worker-cell.md` goes into each worker prompt.
- `docs/knowledge/areas/doctrine-layer/prompt-writing-standard.md` holds the standard for each instruction line.
- Contract tests read this text: `agent_text_unhobbled.rs` (exact lines on an allowlist), `rule_index_parity.rs` (rule markers), `pointer_integrity.rs` (pointers and quoted headings), `principle_index_parity.rs`, `class_playbook_parity.rs`, `agents_block_render_parity.rs`, `skill_command_refs.rs`, `verb_doctrine_home.rs`, `instruction_laws.rs`.
- `packages/bee/design` has 126 files. A sync script copies most of them from a different repository; `additions/` belongs to bee.
- The owner refused new unit tests and new check layers on 2026-12-27.

## Pass criteria

As in `CONTEXT.md`.

## Open questions

As in `CONTEXT.md`.
