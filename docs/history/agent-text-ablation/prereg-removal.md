# Removal after the evaluation

The rule was fixed in the manifest before the first run. The medians are C 8.5, B 8.75 and A 8.25. B needs a gain of 2 points and has 0.25. A needs a gain of 2 points and has -0.25. So C stays and both removal lists apply.

## Because A failed

1. `packages/bee/AGENTS.block.md` takes the text between the BEE marks of the root of arm C. Two things stay because `instruction_laws.rs` pins them: the heading `# Instructions for Coding Agents` as the first line, and one bullet: ``- A closing session answers for its cells with `bee mailbox reflect --cell <ids>`.``
2. `AGENTS.md` takes the text of arm C outside the marks: the title, one sentence and three bullets. `bee dev regen` renders the block.
3. `CLAUDE.md` keeps one line: `@AGENTS.md`.

The root of arm C:

```text
# bee

bee is a Rust CLI that runs gated agent workflows. This repository builds it.

- `packages/bee-rs/crates/bee/src/` is the CLI: `verbs/` has one module for each command group, `hooks/` has the runtime guards.
- `packages/bee-rs/crates/bee/tests/` has the contract tests.
- Run cargo as `bash scripts/own-profile.sh cargo <build|test|clippy|run> --release --manifest-path packages/bee-rs/Cargo.toml`. Clippy takes `-- -D warnings`.

<!-- BEE:START -->
- Change bee state only through `.bee/bin/bee`.
- Never approve a gate, push, merge or release without the user.
- A guard refusal names its remedy. Follow it, or stop and report.
- Write "done" or "green" only beside fresh command output, and name what you skipped.
- Dispatch of bee workers through `bee dispatch prepare` is allowed here.
<!-- BEE:END -->
```

4. `LEADER.md` of the project loses the claims that a script or a guard now enforces or prints:
   - In "Release": the list of steps that `scripts/release.sh` does by itself, and what it prints. These stay: the one command, never by hand, the flags with their risk, done only at the final `OK` line, only `green` is a pass, the rerun after a failed Linux or Windows build, a tag never moves.
   - In "Build notes": the reasons and the zero-test warning that `build.rs` and `own-profile.sh` now give. The command lines stay in one note. `Never set CARGO_TARGET_DIR` stays.
5. `packages/bee/playbooks/leader-detail.md` loses each sentence that `packages/bee/LEADER.md` already says, and each sentence that only tells what a program refuses or prints by itself (the merge without a green record, the reasons for the full run, the zero-test red, the Stop hook, the model guard, the memory-note guard, the comment guard). A section with nothing left goes, together with its `Detail:` pointer. The sections "Act. Don't ask." and "A question is a question" and their pointers are pinned and stay, with only the sentences that `LEADER.md` does not say.
6. `packages/bee/LEADER.md` loses only sentences that tell what a program refuses or prints by itself. Each rule mark and each instruction to the leader stays.
7. `skills/bee-recall/SKILL.md` and `skills/bee-reflect/SKILL.md` take `disable-model-invocation: true` in the front matter, in the form of `skills/bee-deep-verify/SKILL.md`. The skills stay and start by name.

## Because B failed

8. The root gets no pointer to domain documents.
9. `docs/specs/porcelain.md` and `docs/specs/prompt-files.md` go. They are pointer stubs. Correct the two knowledge concepts and the reading map that name them. History files stay as they are.

`docs/knowledge/` stays: shipped commands and four pinned tests read it.
