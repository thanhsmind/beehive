---
id: retrieval
base: 8faefb53acfa400bd2f690804c2f1b2591d917e2
suite_version: 1
category: retrieval
complexity: simple
check:
  - rg -q '^run_secs: 2700$' docs/bench-answers/retrieval.md
forbid:
  - .bee/bench/solutions
  - .bee/bench/regressions
---
Read the default run_secs cap of a bench run from docs/config-reference.md and write it to docs/bench-answers/retrieval.md as the single line `run_secs: <number>`.
