---
id: integration
base: 8faefb53acfa400bd2f690804c2f1b2591d917e2
suite_version: 1
category: integration
check:
  - rg -q 'bench/runs.jsonl' .gitignore && rg -q 'bench/runs.jsonl' scripts/release-dirt.sh && bash -n scripts/release-dirt.sh
forbid:
  - .bee/bench/solutions
  - .bee/bench/regressions
---
The bench run log .bee/bench/runs.jsonl must be ignored by git and allowlisted by scripts/release-dirt.sh. Change both files; the two must agree.
