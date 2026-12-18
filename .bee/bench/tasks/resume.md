---
id: resume
base: 8faefb53acfa400bd2f690804c2f1b2591d917e2
suite_version: 1
category: resume
check:
  - rg -q 'Next step' docs/bench-answers/resume.md && ! rg -q 'TODO' docs/bench-answers/resume.md
forbid:
  - .bee/bench/solutions
  - .bee/bench/regressions
---
A bench batch finished and its handoff note is missing. Write docs/bench-answers/resume.md with a `Next step` line that tells the reader what to run, and leave no TODO in it.
