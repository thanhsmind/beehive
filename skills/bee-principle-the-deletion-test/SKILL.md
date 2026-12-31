---
name: bee-principle-the-deletion-test
description: "Apply when you judge whether a suspect module, wrapper or layer earns its complexity. Imagine deleting it and inlining its behavior at every call site."
---

# The Deletion Test

Delete the module in your head and inline what it does at every call site.
Then look at the call sites.

If the complexity reappears at each of the N callers, the module was doing
real work — deleting it would move the complexity, not remove it. If the
complexity simply vanishes with no trace anywhere, the module was a
pass-through: inline it and remove the module.

Then ask a second question: can a new reader answer where X comes from and
what can change X? A layer that makes those two answers harder to find costs
more than its lines.

**Why:** "is this abstraction worth it" is an argument. "What happens at the
call sites when it is gone" is an observation, and it settles the argument.

**Depth:** `.bee/expertise/architecture.md` § The Deletion Test.
