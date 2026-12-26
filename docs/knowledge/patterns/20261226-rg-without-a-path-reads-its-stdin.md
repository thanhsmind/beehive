---
type: bee.pattern
title: rg without a path reads its stdin when that is a pipe or a socket
description: "A search command hangs in the shell of an agent with no output, or ends with exit 1 and no match for a name that the files hold"
tags: [failure, code-navigation, ripgrep, shell]
timestamp: 2026-12-26
bee:
  id: pattern-20261226-rg-without-a-path-reads-its-stdin
  lifecycle: active
  areas: [code-navigation]
  sources: ["swelsp-navigation cell snav-2, docs/history/swelsp-navigation/evidence/verification.md fault 1"]
  polarity: pitfall
  anchors: [packages/bee-rs/crates/bee/src/verbs/nav/model.rs, packages/bee-rs/crates/bee/tests/nav_contract.rs]
---

# rg without a path reads its stdin

Read when: you write a command that another process or an agent will run, or a
search gives no output, never ends, or reports no match for a name that is there.

`rg pattern` searches the working folder only when its stdin is a terminal or
`/dev/null`. When stdin is a pipe or a socket, as in the Bash tool of an agent,
it searches that stream. A socket that stays open makes it wait; a closed empty
pipe makes it exit 1, which reads as "no use". So each `rg` command that Bee
prints ends with a path.

A test that runs the printed command with `/dev/null` as stdin cannot see this.
Give the command an open pipe.

A second trap sits beside it. `rg` with a path still skips a file that
`.gitignore` matches, also when git tracks the file, and `git grep --untracked`
skips it too. A search that must cover what `git ls-files -co --exclude-standard`
lists needs a tracked search beside the untracked one.

A third one: `rg` also skips what `.ignore` and `.rgignore` name, which git does
not read. A search that must cover the files that git lists passes
`--no-ignore-dot`.
