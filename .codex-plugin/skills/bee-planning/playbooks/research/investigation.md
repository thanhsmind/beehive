# investigation

You own the answer. Plan, route, write. The outcome is a cited account or a
recommendation, never a code change.

1. Stay read-only.
2. Route the question through the gathers. Run `bee-how` over the subsystem as
   a gather (`bee dispatch prepare --kind gather`): narrow questions take its
   Explain mode, and "are we sure?" takes its Critique mode. A question about
   motivation also runs `bee-why`.
3. Trace the runtime path, not just the file list. Both this step and the next
   have ONE home: `bee-researching/references/trace.md` for this step,
   `bee-researching/references/provenance.md` for the next.
4. Name every source searched that came up EMPTY.
5. Write the `bee-how`-shaped account: Overview, Key Concepts, How It Works,
   Where Things Live, Gotchas. When the request is a decision between
   alternatives, end in a recommendation and a tradeoffs table.
6. End with anchors a reader can open: `path:line`, or the command that ran.
7. Apply `bee-unslop` to the reply.

An investigation that precedes a code change stops at the account and hands
back to the user; the change itself re-routes to `bugfix` or `feature`. Run
`bee-architect` only for that change, never inside the investigation.

This is the existing `research` class, no new route and no new lane (per D3,
decision `f1ffa7bd`).

Reply: the investigation output. For "are we sure?" answers, include your real
judgment with reasons, and push back when the premise is wrong.

Proof line: the account's anchors, each one opened or run.
