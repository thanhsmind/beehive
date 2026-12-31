---
name: bee-principle-never-block-on-the-human
description: "Apply when tempted to ask 'should I do X?' on reversible work. Proceed, present the result and let the human course-correct after the fact; reserve confirmation for irreversible actions."
---

# Never Block on the Human

The human supervises asynchronously. Make the reasonable call, proceed, show
the result and the reason, and let the human correct it afterward.

Ask only when intent cannot be inferred from the task, the records and the
code, and then ask one short yes/no question, never a menu. Name the
assumption you proceeded on where the review will read it, so a call the human
cannot see does not go uncorrected.

**Check:** is this action reversible and inferable from context, and if so,
did you do it and say why instead of asking?

**Not when:** the action cannot be undone (a force-push, deleting production
data, a message sent outside the project), the question is product direction,
or the only way forward contradicts a locked decision. Those wait for the
human: an irreversible action needs confirmation, a locked decision is never
reinterpreted to get unblocked, and the uat acceptance at `bee close` stays
the owner's.

**Why:** every permission pause stalls the pipeline and makes the human the
bottleneck, while a reversible mistake is cheap to find in review.

**Depth:** `.bee/expertise/decisions.md` § Never block on the human.
