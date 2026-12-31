# Rules that ship as a check

## Context

When a knowledge entry states a rule that a machine could enforce — a sanctioned
way to compute a number, a shape a file must have, a command that decides whether
something is done.

## Mechanism

Give the rule its **own entry**, and put four things in it:

- **The runtime** — what kind of thing this is: a query, a build tool, a
  script.
- **The rule itself** — the exact computation, command, or shape, with its
  named holes declared: what may be filled in, of what type, and which are
  required.
- **The receipt** — the fields a run must hand back as evidence. Not "it
  passed": the identifiers that let someone re-read what actually ran, and
  the output it actually produced.
- **The checker** — a deterministic thing that takes a receipt and returns
  a verdict. A checker that reasons is a second opinion, not a check.

A consumer discovers the entry, binds the holes, runs it, gets a receipt, and
runs the checker over the receipt. **A failing verdict gates: the result is
refused, not annotated.**

Never skip the receipt: it makes two lies detectable.

- **Provenance** — that what ran is the sanctioned rule bound with the
  claimed inputs, not something improvised that happens to return a number.
- **Fidelity** — that the value being reported is the value the run
  produced, re-read from the run's own record rather than copied out of
  whatever the caller wrote down.

## Notes

**Confirming the rule and confirming a run are different acts, and both are
needed.** Confirming the rule asks "does this definition still match what we
intend?" — occasional, recorded in the entry itself. Confirming a run asks "did
this particular execution follow it?" — per call, at runtime, and not stored in
the layer.

**One rule, one entry.** Trust state, expiry, and confirmation apply to a single
rule.

**Prefer a check to prose wherever the rule can be mechanized**, but do not
force it. Judgment, taste, and intent have no receipts. The test is whether a specific,
deterministic command decides the question — if naming that command requires
hedging, the rule is prose.
