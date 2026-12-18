---
id: investigation
base: 8faefb53acfa400bd2f690804c2f1b2591d917e2
suite_version: 1
category: investigation
check:
  - rg -q 'Caps::default' docs/bench-answers/investigation.md && rg -q 'verbs/bench_group.rs' docs/bench-answers/investigation.md
forbid:
  - .bee/bench/solutions
  - .bee/bench/regressions
---
Find where the default caps of a bench batch are defined. Write one line to docs/bench-answers/investigation.md that names the function and the file path.
