---
id: feature
base: 8faefb53acfa400bd2f690804c2f1b2591d917e2
suite_version: 1
category: feature
check:
  - rg -q '^## Run a benchmark' INSTALL.md && rg -q 'bee bench report' INSTALL.md
forbid:
  - .bee/bench/solutions
  - .bee/bench/regressions
---
INSTALL.md says nothing about reading benchmark results. Add a section headed `## Run a benchmark` that tells the reader to run `bee bench report`.
