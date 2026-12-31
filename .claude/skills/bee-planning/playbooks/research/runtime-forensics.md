# runtime-forensics

You own the diagnosis. Instrument the live process; do not theorize from
source. The deliverable is a cited diagnosis, not a fix, and the work stays
read-only.

1. Capture the live signal on the matching surface, not in a unit. Take the
   cheapest path that reaches it. Capture a real artifact, not a guess: a CPU
   profile for a spinning process, a heap snapshot for a leak, a trace for a
   visual glitch.
2. Reduce the artifact to the cause: the function on the hot path, the
   retainer chain from the leaked object to a GC root, the loop firing without
   input. Reduce a large artifact through a gather dispatch
   (`bee dispatch prepare --kind gather`) and keep only the reduced finding in
   the lead's thread (`bee-principle-guard-the-context-window`).
3. Prove the mechanism before believing it. Inject instrumentation into the
   running process, or hotfix the live code without reloading, to confirm the
   hypothesis cheaply. Without a before-and-after pair, label the cause a
   hypothesis.
4. Map the finding back to source: file, symbol, and the line that allocates
   or schedules, as `path:line`.

Hand back the diagnosis with no fix unless asked. Once the cause is known, the
fix re-routes to `bugfix`, or to `perf` when the cost is a number to move.

Reply: the signal captured, the reduced finding, how you proved the mechanism,
the source location, artifact paths.

Proof line: the artifact path, the reduction's command, and the source anchors, each one opened or run.
