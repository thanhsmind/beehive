---
name: bee-principle-the-rebuild-test
description: "Apply when you write or judge a spec. Ask whether a competent stranger could rebuild the behavior on a different stack from the spec alone."
---

# The Rebuild Test

A good spec passes one test: a competent stranger, given only the spec, could
rebuild the behavior on a different stack — different language, different
framework, different storage — and users could not tell the difference.

That test picks the content for you. It rules out code tours and rules in
behavior and rules: what comes in, what goes out, what is guaranteed, what is
rejected, what happens on failure.

Run the test explicitly when you finish a spec: pick a behavior, cover the
code, and ask whether the spec alone pins it down. Every question the imagined
rebuilder would have to ask you is a hole.

**Why:** a spec of behavior survives a rewrite; a code tour is dead the day a
directory is renamed.

**Depth:** `.bee/expertise/documentation.md` § The rebuild test.
