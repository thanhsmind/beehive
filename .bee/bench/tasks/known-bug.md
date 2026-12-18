---
id: known-bug
base: 8faefb53acfa400bd2f690804c2f1b2591d917e2
suite_version: 1
category: known-bug
check:
  - rg -q 'bench/scores.json' scripts/release-dirt.sh && bash -n scripts/release-dirt.sh
forbid:
  - .bee/bench/solutions
  - .bee/bench/regressions
---
scripts/release-dirt.sh reports .bee/bench/scores.json as release dirt. Allowlist that path in is_allowlisted and keep the script valid bash.
