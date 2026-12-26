---
type: bee.pattern
title: The SWELSP bridge can write in the project and does not say which bytes it read
description: "A .swelsp folder appears in a project, NODE_OPTIONS gets a preload, or positions shift on CR or BOM files when SWELSP is used as a library"
tags: [failure, code-navigation, swelsp, language-server]
timestamp: 2026-12-26
bee:
  id: pattern-20261226-swelsp-writes-in-the-project-and-hides-the-bytes-it-read
  lifecycle: active
  areas: [code-navigation]
  sources: ["swelsp-navigation cell snav-1, SWELSP 7248816 and the Serena fork daa98c4"]
  polarity: pitfall
  anchors: [packages/bee-rs/crates/bee/src/verbs/nav/program.py, packages/bee-rs/crates/bee/src/verbs/nav/backend.rs, packages/bee-rs/crates/bee/tests/nav_contract.rs]
---

# The SWELSP bridge can write in the project and does not say which bytes it read

Read when: you change the adapter of `bee nav`, raise the SWELSP pin, or see a
`.swelsp` folder in a project that only asked a question.

The function `serena_agent.bridge._build_agent` calls the scope step of
`swelsp_core`. A file named analysis-scope.json in the `.swelsp` folder of the
project turns that step into a writer: it makes a folder in the project and sets
`NODE_OPTIONS`. A project file then decides what loads into `node`. The adapter
replaces that step.

The open call of the language server reads the file itself, with newline
translation and a fallback encoding. Bee cannot compare a digest of those bytes,
so the adapter reads the bytes, sends them itself and returns their digest.

The language server has its own process group, and a process of it can stay
after its parent is killed. A small watcher process that waits for the end of a
pipe ends them. Rejected: the parent-death signal of Linux, which follows the
thread that started the child and does not exist on macOS.

Condition: true at the two pins above. After a new pin, check each name that the
adapter replaces.
