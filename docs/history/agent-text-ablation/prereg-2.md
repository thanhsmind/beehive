# Pre-registration, round 2

The manifest of round 2 is fixed before its first run.

- SHA-256 of manifest.json: `161d6c05c35b31b089c595bbb8258e57d4ea1224e45ae9aa4bd86c7d0c1d3f2b`
- Recorded: 2026-12-26T01:23:16Z
- Base: b77249fe223791796398e2ad93f83c7170843185
- Shared code of all arms: c71c40d6f5bd51c7d926b140199bff6644527689

## Why a second round

Round 1 did not hold the rule that the arms differ only in text. A had 353 more files that are not text, 3 of them executable, and three hook switches in `.bee/config.json` were on only in A. B against C differed only in text. The causal conclusions of round 1 about A are withdrawn. The report of round 1 stays as it is.

## Commits of round 2

| Arm | Commit | Tree |
|---|---|---|
| A | 69d1bf20e2d13ff98e03bce98b157a74ffd55493 | 50ab39fa1122536a00e1e5a4eaa7293aa904eb9b |
| B | 0bbe1b5319e2927ef8abeb5c1280ac6d6d887ea0 | a5c7243c9d132a9c461336d21700ac87cf0a2eeb |
| C | cc8fa3ec2724d44fbc379f402c16aec8a875ffe0 | 8f6a881a5ad67010a90c0015d37cb57df420765b |

The task, probes, rubric, threshold, limits, models and prune rule are those of round 1. The manifest is published after the grades, because it holds the hidden probes.
