# Attribution that survives rewrites

## Context

When an entry states a claim that came from somewhere else — a document, a
run, a person's answer — and that entry lives in a layer agents rewrite.
The attribution has to survive edits nobody reviews line by line: a source
inserted at the top of a list, two sources merged, a paragraph moved.

## Mechanism

Give every source a **stable key**, and attach claims to the key. Never
attach a claim to a position.

```markdown
---
sources:
  - id: retry-policy
    resource: https://wiki.example/ops/retry-policy
    title: Retry policy
  - id: incident-4417
    resource: reports/incident-4417.md
    title: Incident 4417 postmortem
---

The cap is enforced inside the loop, not by the caller.[^retry-policy]
Three callers were found bypassing it during the outage.[^incident-4417]

[^retry-policy]: Retry policy
[^incident-4417]: Incident 4417 postmortem
```

The label is the join key; a reader resolves attribution through the
matching entry, not by reading the footnote's prose. Prose in the footnote
is a courtesy for humans and carries no meaning for a consumer.

**Why positional references fail silently.** `sources[0]` is correct until
someone prepends an entry; then it points at a real source that does not support
the claim, and nothing errors. A key that no longer resolves is a detectable
broken reference.

## Notes

The same rule governs references between entries: link by a stable identifier or
a path that a check can resolve, never by "the third item under that heading" or
by a title that the next author will reword. When an entry is superseded, keep
its key resolvable rather than deleting the file.

Where a cited source is itself an entry in the layer, point the key into the
layer rather than restating the upstream content inline, so a reader can follow
the signals of the upstream entry.
