# expertise/

Craft guides for doing software work well — how to think, plan, decide,
test, review, document, and debug — and domain guides for the things
software is usually made of: stored data, interfaces between systems,
security, operations, performance, and the surfaces people use. Skills
reference these files; the files never reference skills, tooling, or
workflow state. Every guide is written in universal terms and must read
as sound guidance dropped into any software repo.

One file per discipline. Voice: direct, rule-stating, judgment-teaching,
with concrete micro-examples where a bare rule would be ambiguous. Every
rule carries a citable name (its heading, or a bolded handle in prose),
and each guide opens with a routing table — situation → entry — so a
reader jumps straight to the rule they need.

Domain guides carry one extra constraint: they teach **judgment that outlives
the tooling**. No framework choices, no version-dated claims, no statistics
without a source, no code sample unless the rule is ambiguous without one.

## Distribution

The authoring home for these guides is the bee source repo's
`expertise/` directory. Onboarding vendors every `*.md` there to
`.bee/expertise/` in each host repo — exactly like the engine is
vendored to `.bee/bin/` — so if you are reading this under
`.bee/expertise/`, you are reading managed output: onboarding refreshes
drifted files and removes stale ones on every apply; edits belong in the
bee source repo. Skills always reference the vendored path
(`.bee/expertise/<name>.md`), never the source directory, so the
pointers resolve identically in a host repo and in the bee checkout.

## Guides

[INDEX.md](INDEX.md) is the router: one row per guide — what it covers
and when to load it. Pick by task; never load all the guides at once.
