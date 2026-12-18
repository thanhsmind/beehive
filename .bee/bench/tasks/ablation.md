---
id: ablation
base: 8faefb53acfa400bd2f690804c2f1b2591d917e2
suite_version: 1
category: ablation
complexity: simple
check:
  - rg -q '^ablated: forbid$' docs/bench-answers/ablation.md && rg -q '^kept: id base check$' docs/bench-answers/ablation.md
forbid:
  - .bee/bench/solutions
  - .bee/bench/regressions
---
Write docs/bench-answers/ablation.md for an ablation of the task frontmatter: one line `ablated: forbid` and one line `kept: id base check`.
