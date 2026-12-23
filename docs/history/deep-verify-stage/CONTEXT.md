# Deep verify stage — Context (draft)

**Feature slug:** deep-verify-stage
**Date:** 2026-12-23
**Status:** draft. Three questions wait for the owner (mail 002 of sup-20261223-2b1e). No gate is approved.
**Scope:** High-risk (changes the proof rule of bee for every project)

## Owner words (verbatim)

1. "tôi muốn tách việc này ra stage khác, để tăng việc release sản phẩm vì bản chất việc này sẽ nặng và nhiều góc nhìn, nên có thể tách riêng không nên luôn luôn chạy rất nặng"
2. "tôi muốn chỉ test dựa trên những gì lượng code bị ảnh hưởng thôi. tách ra để tôi có thể setup schedule co bot khác chạy eval review sau"

## Feature boundary

Before a release, bee tests only the code that a change affects. Deep verification is a separate job. A different bot runs it on a schedule that the owner sets.

## Settled by the owner

| ID | Rule |
|----|------|
| O1 | Tests before a release cover the affected code only. Q3 asks if CI is an exception. |
| O2 | Deep verification is separate, so that a different bot can run it on a schedule. |

## Design by the leader (not locked)

| ID | Rule |
|----|------|
| P1 | The changed files are the diff from an explicit base to HEAD, plus uncommitted files. The base is the merge base for a feature and the last release tag for a release. |
| P2 | A project maps path patterns to test commands in its config. Each changed code file must match a rule. |
| P3 | bee runs the full `commands.test` when: the project has no map, a code file matches no rule, a shared file changed, or the base cannot be read. The record names the reason. |
| P4 | A selection of zero tests for a code change is never green. |
| P5 | One independent tester checks each feature, on the affected code only. It does not break the code on purpose. |
| P6 | Deep verification is one skill that any bot can call. It breaks the contracts and looks from many angles. It does not start by itself after a release. |
| P7 | The bot reads a range: from the last commit that a finished run covered, to HEAD of main. Only a finished run moves that mark. A blocked run leaves it. |
| P8 | The first mark is the release that turns the feature on. Older history is not in the range. |
| P9 | `bee upkeep due --kind deep` says when unchecked code exists. It starts nothing. |
| P10 | A run writes one report and one audit row. Each fault becomes one backlog item, with no copy of an item that is already filed. |

## Waiting for the owner

| ID | Question | Advice |
|----|----------|--------|
| Q1 | Do these groups still need deep verification before the release: data loss, security, migrations, writes into other projects, and install, upgrade and release code? | Yes |
| Q2 | Does the project leader fix a fault from the bot before new work, and does the owner decide on a patch release for a serious fault? | Yes |
| Q3 | Does GitHub CI keep the full suite and still block the release? | Yes |

## Measured on 2026-12-23

- 148 tester cells since 2026-11-23: median 4.9 minutes, slowest tenth from 17.3 minutes, 21.2 hours in total.
- Median share of tester time in the cell time of a feature: 49% (98 features).
- Full local suite: 1.2 to 3.4 minutes for each green run.
- Release 2.136.0: 28 minutes from the push of main to the binaries. The Windows run took 15 of them.
- The records do not show how many testers found a real fault.
