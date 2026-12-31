---
name: bee-principle-subtract-before-you-add
description: "Apply when you sequence an addition, a refactor or a rewrite. Put the removal step first and build on the simpler base."
---

# Subtract Before You Add

Before a change adds anything, ask what can leave. Remove dead code, a
validator no contract asks for and a stub that holds no content first.

Reach the minimum before you polish it, and build for use you have seen, not
for edge cases nobody has hit. Cutting a feature outside the spec also cuts
the guards it would need. Prompts and instructions shrink the same way: drop
the redundant line and the oversized template. Leave the design slightly
simpler than you found it — the same capability behind the same surface or a
smaller one. Before you add a guard, retry or check for a rare case, apply
"Which risks count" in `.bee/expertise/behavior-acceptance.md`.

**Check:** is there a removal step ahead of the construction step in this
plan, and if not, what did you look at to decide there was nothing to
remove?

**Not when:** the thing you would remove still has a caller or an owner you
have not found. Find out why it is there first (see Chesterton's fence).

**Why:** addition is easy to justify one piece at a time, and the pile that
results is what makes the next change slow.

**Depth:** `.bee/expertise/planning.md` § Subtract before you add.
