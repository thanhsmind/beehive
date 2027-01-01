# CONTEXT: rbv-windows-fixtures

Three unit tests of risk-based-verification fail on Windows, because their fixtures use Linux paths.

## Owner words (verbatim)

> Xử lý blocker thuộc phạm vi, bảo toàn thay đổi khác, không lách guard.

## Facts

Windows run 53169937932 on `bc793ffb4`: 33 passed and 3 failed in the unit tests of the program, all other test files green. CI run 53169937889 is green on Linux.

| Test | Cause |
|---|---|
| `cell_check_command_is_allowed_in_the_brief_of_a_cell_job` | expects `/r/.bee/bin/bee`; Windows joins with a backslash |
| `verification_upkeep_a_failed_turn_moves_no_mark_and_nothing_runs_twice` | compares shown paths with a slash prefix |
| `build_caches_only_a_provably_closed_owner_is_gone` | `/repo/...` has no drive, so it is not an absolute path on Windows |

## Locked decision

D1: Repair the fixtures. No test is skipped and no assertion is weaker.

D3 of windows-runtime-tests (`97d1bf11`) says that path code uses `dunce::canonicalize`. The new code used the one of std, so it changes too. On Linux both give the same path.

## Read set

<!-- bee:no-read-set: three test modules that the failed run names -->
