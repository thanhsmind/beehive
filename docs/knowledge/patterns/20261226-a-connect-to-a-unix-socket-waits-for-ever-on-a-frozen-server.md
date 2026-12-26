---
type: bee.pattern
title: A connect to a Unix socket waits for ever when a frozen server has a full line
description: "A client and its stop command never end, with no output, after a server process was suspended or hung; connect() on a Unix stream socket has no time limit and returns EAGAIN on Linux only when the socket does not block"
tags: [failure, code-navigation, socket, process]
timestamp: 2026-12-26
bee:
  id: pattern-20261226-a-connect-to-a-unix-socket-waits-for-ever-on-a-frozen-server
  lifecycle: active
  areas: [code-navigation]
  sources: ["swelsp-navigation cell snav-2, docs/history/swelsp-navigation/evidence/verification.md faults 8 and 9"]
  polarity: pitfall
  anchors: [packages/bee-rs/crates/bee/src/verbs/nav/backend.rs, packages/bee-rs/crates/bee/src/verbs/nav/program.py]
---

# A connect to a frozen server has no end

Read when: a command that talks to a local backend hangs without output, also
its stop command, or you connect to a Unix socket with a standard library.

A connection stays in the line of a listener after its client is gone. A
suspended server takes none out, so the line fills, and the next blocking
`connect` waits without end. A read limit does not help, because the wait comes
before the first read. With a socket that does not block, Linux returns
`EAGAIN` for a full line. The code expects `ECONNREFUSED` on macOS; that branch
has not been run.

A client that gives up quickly, such as a hook, fills the line of a frozen
server one search at a time. It therefore asks only when the accept loop wrote
its heartbeat file in the last second. A record of the client's own failed
attempt was rejected: a hook that is killed for being slow cannot clean it up.

The process that starts a backend writes the record that names it, and only then
lets it run through a pipe on its stdin. A record that the backend writes itself
leaves a time in which it holds its lock and no `stop` can find it. The backend
also releases its lock before it removes its record, for the same reason.

A short time remains between the start of the process and the write of the
record. A process that is suspended exactly there, with its caller killed, has
the lock and no record.
