---
name: bee-principle-attack-the-premise
description: "Apply when a second fix fails the same check the first fix failed. Stop patching: write the premise both fixes share in one sentence and attack it before you try a third fix."
---

# Attack the Premise

Two fixes failed the same gate — the same test, the same reviewer objection,
the same refusal.

Stop before the third attempt. Write the premise both fixes share in one
sentence: "both assume the cache owns the expiry time." Then count which
parts of the system hold the imbalance that sentence describes — two writers
of one value, a duty assigned to the wrong component, a check living on the
wrong side of a boundary. Remove that assignment instead of compensating for
it.

Only then start the next fix.

**Why:** each failed fix built on a wrong premise reads as a near miss, so
the next attempt looks reasonable too.

**Depth:** `.bee/expertise/debugging.md` § Attack the premise.
