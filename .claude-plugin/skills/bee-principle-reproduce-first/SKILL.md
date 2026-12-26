---
name: bee-principle-reproduce-first
description: "Apply when a bug is reported and you do not yet have it happening on demand. Get the exact command, input and wrong output first — before you read any implementation or form a theory."
---

# Reproduce First

A bug you cannot trigger is a bug you cannot verify fixed. Before you open the
implementation, make the failure happen on purpose, by the cheapest path that
shows it: the exact command, the exact input, the exact wrong output. "Sometimes fails on save" is a report, not
a repro — your first deliverable is a way to make it fail every time.

The repro is also the finish line. "I changed something and the report stopped
coming in" is not a verified fix. "The repro failed before the change and
passes after it" is.

**When it will not fail on demand, stop guessing and instrument.** Add logging
at the suspect value, read the actual error, and vary one input at a time.
An edit made in hope changes the scene without telling you anything; an
observation aimed at one question does. Treat a restart as part of the repro
when the report says it fails after one: stale state is an input.

**Not the same as `bee-principle-red-before-green`.** This one is about getting the
bug to happen at all, by any means — a shell command, a curl, a click path.
That one is about the shape of the proof once you have it: a check that fails
for the reported reason before the fix exists. Reproduce first, then red before
green.

**Check:** can you make it fail now, with a command someone else can run?

**Why:** without a repro every later step is guesswork. You cannot narrow the
search, you cannot tell a fix from a coincidence, and you cannot tell the
report's bug from a different one you happened to find.

**Depth:** `.bee/expertise/debugging.md` § Reproduce first.
