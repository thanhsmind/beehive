# visual-parity

You own pixel-exact equivalence. The baseline is the spec; you do not touch
it. Equivalence is verified by image diff, not by eye.

1. Establish the baseline first, before any migration: a visual regression
   harness that screenshots the current component across its states, plus the
   target when matching two implementations. No baseline, no parity claim. It
   is a blocking prerequisite, not a follow-up.
2. State the anti-shortcut clauses and hold them: no harness modifications, no
   baseline tampering, no component restructuring to make a diff pass. If the
   baseline looks wrong, stop and ask; do not edit it.
3. Migrate one component at a time. Parallelize across worktrees with one
   owner per component, each dispatched as its own cell
   (`bee dispatch prepare --kind cell`), per
   `bee-principle-separate-before-serializing-shared-state`. Shared primitives
   migrate first as a blocking phase.
4. Verify each component against its baseline by image diff on the matching
   surface, in an app that runs, by the cheapest action that renders it. A
   nonzero diff is a fail; investigate the pixel delta and do not wave it
   through. Rerun the diff per component until it is zero.
5. Land each component, or each safe batch, capped, with `bee worktree merge`
   (`playbooks/session/opening-a-pr.md` step 6); the `uat` acceptance at
   `bee close` stays the owner's.

Reply: components migrated, the diff result for each, the baseline harness
location, what's left.

Proof line: the image-diff result for each component against its baseline.
