---
type: bee.pattern
title: tsserver answers a definition or reference query from an import line with the import line itself
description: "A definition stops at the import binding, or references miss the line they were asked from, in a project without a TypeScript config"
tags: [failure, code-navigation, typescript, language-server]
timestamp: 2026-12-26
bee:
  id: pattern-20261226-tsserver-answers-an-import-use-with-the-import-line
  lifecycle: active
  areas: [code-navigation]
  sources: ["swelsp-navigation cell snav-2, typescript-language-server 5.1.3, typescript 5.9.3"]
  polarity: pitfall
  anchors: [packages/bee-rs/crates/bee/src/verbs/nav/definition.rs, packages/bee-rs/crates/bee/src/verbs/nav/references.rs, packages/bee-rs/crates/bee/src/verbs/nav/program.py]
---

# tsserver answers a definition or reference query from an import line with the import line itself

Read when: you change how `bee nav` follows a use or asks for references, or a
definition ends at an `import` statement.

Without a project config the server knows only the open documents. A definition
query on an imported name then returns the import binding in the same file. With
the target file open it returns the declaration. So the candidate files are open
for a definition query too, and a target that is an import binding counts as not
resolved.

A reference query asked at an import binding leaves that binding out of its
answer, because the server takes it for the declaration. So the query is asked at
the declaration, in whatever file holds it. Rejected: asking at the first use in
the file of the question, which lost one of the uses without any coverage reason
other than a text match.

Condition: seen at the two pins above.
