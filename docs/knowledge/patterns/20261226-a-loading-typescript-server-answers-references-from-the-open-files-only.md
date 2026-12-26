---
type: bee.pattern
title: A loading TypeScript server answers references from the open files only
description: "A cold references query gives fewer uses than a warm one with no error, a page has another total than the next, or a slow start gives backend_failed instead of timeout"
tags: [failure, code-navigation, typescript, language-server]
timestamp: 2026-12-26
bee:
  id: pattern-20261226-a-loading-typescript-server-answers-references-from-the-open-files-only
  lifecycle: active
  areas: [code-navigation]
  sources: ["swelsp-navigation cell snav-2, typescript-language-server 5.1.3, typescript 5.9.3, serena-agent 1.1.2"]
  polarity: pitfall
  anchors: [packages/bee-rs/crates/bee/src/verbs/nav/program.py, packages/bee-rs/crates/bee/tests/nav_contract.rs]
---

# A loading TypeScript server answers references from the open files only

Read when: you change how the adapter of `bee nav` starts the language server,
raise a pin, or a cold `references` query gives fewer uses than a warm one.

The language server runs a second, syntax-only `tsserver` by default. While the
project loads, it sends `references` and `definition` to that one, which knows
only the open documents. The answer looks complete. It gave 78 of 90 uses. So the
adapter sets `tsserver.useSyntaxServer` to `never`: one server takes the requests
in order, after the load.

Rejected: a wait for the progress tokens of upstream. It returns at once when the
notice of the start has not arrived yet, so it cannot tell a loaded project from
one that did not begin to load.

The cost, as snav-2 saw it: in a project without a TypeScript config, with the
open limit full, a warm query took near one second, because each open and close
now waits for the one server.

Upstream builds its language server manager in a background task and its getter
does not wait. The adapter waits for it, so the start limit of Bee ends a slow
start as `timeout`. It records the child processes during that wait, because a
kill at the limit otherwise leaves a grandchild that no record names.

Condition: true at the pins above. After a new pin, run a cold `references` query
on a project with more files than the question names.
