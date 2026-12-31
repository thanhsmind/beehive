# Checklist examples — bee-writing-skills

Worked examples for the SKILL.md checklist items in the body.

## Description trap

```yaml
# ❌ BAD
description: Use when creating skills — read the guide, write the skill, walk the checklist

# ✅ GOOD
description: Use when creating a new bee skill or editing an existing one
```

## Dependency metadata style

Write `metadata.dependencies` as a mapping keyed by dependency id — never a
YAML array of objects (generic evaluators reject that shape). A skill that
needs no command writes `[]`; one that needs the bee binary writes:

```yaml
metadata:
  dependencies:
    bee-cli:
      kind: command
      command: .bee/bin/bee
      missing_effect: degraded
      reason: Reads bee records through the vendored bee binary.
```

## Stating a rule

State each rule once, at normal volume, with its reason in the same
sentence. A conditional states its condition before its instruction
("When X, do Y"). Never invent evidence ("Teams report...") to make a rule
land.
