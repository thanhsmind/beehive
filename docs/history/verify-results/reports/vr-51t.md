# vr-51t — independent check of vr-51 (test module files and nested test modules in the product text scan)

Read when: you need to know whether `without_test_module` / `module_end` in `tests/critical_signatures.rs` cuts exactly the test module and nothing else, or you are fixing finding vr-51t-F1.

Checked commit: 9689c9f63 (`cell: vr-51`). I read its diff, `reports/vr-51.md` and `reports/vr-50t.md` only. I did not change the scan or any product code. Every cargo command ran with `TMPDIR=/var/tmp TMP=/var/tmp TEMP=/var/tmp`.

## vr-51's own claims

| claim | check | exit | result |
|---|---|---|---|
| the three vr-50t regressions pass | `cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures -- a_doubly_negated a_test_support product_items_after` | 0 | 3 passed, 0 failed |
| the `#[ignore]` marks are gone, no assertion changed | `git show 9689c9f63` | 0 | only the three `#[ignore = …]` lines removed from the tests; assertions unchanged |
| cell verify | `cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures` (after this cell's tests) | 0 | 30 passed, 0 failed, 1 ignored (vr-51t-F1). The 29 tests vr-51 reported all pass in this run |

## Scratch experiments (/var/tmp/vr-51t-scratch)

The scratch copy is `rsync -a` of the worktree without `target`, `node_modules` and `.git`. I built two test binaries there with `CARGO_TARGET_DIR=/var/tmp/vr-51t-scratch/target cargo test --release … -p bee --test critical_signatures --no-run` (exit 0 both): `new-bin` from the vr-51 test file, `old-bin` from `9689c9f63^`. The binary reads the source at run time. Each case resets the scratch crates from the worktree, applies the edit, and runs each binary with `--exact every_signature_matches_text_in_non_test_product_source`. Script: `/var/tmp/vr-51t-tools/cases.sh` (F1b was run by hand with the same steps).

Plant: `"predicted but untouched: planted"` for signature `predicted but untouched: \S+` (pattern `20260825-a-guard-that-cannot-pass-teaches-agents-to-ack-it.md`). S1 renames its only product source, `verbs/cells/sync_door.rs:112`, to `predicted but unvisited: {}`. Every case below except S0 starts from S1. A pass means the scan counted the plant as product text.

| case | plant | new (vr-51) exit / result | old (vr-51^) exit / result | correct? |
|---|---|---|---|---|
| S0 | none, tree unmodified | 0 / 1 passed | 0 / 1 passed | yes |
| S1 | none | 101 / failed | 101 / failed | yes |
| F2a | top-level const in `devtools/mod.rs` after the nested `#[cfg(test)] mod tests` (line 284) | 0 / passed | 101 / failed | yes: vr-51 fixed F2 |
| F2b | const inside `mod` before the nested test module | 0 / passed | 0 / passed | yes |
| F1a | const appended to the end of `fleet/src/backend/fake.rs` | 101 / failed | 101 / failed | yes. The old scan failed for another reason: it cut from the `#[cfg(test)]` at `fake.rs:322` to end of file, which took the plant with it |
| F1b | const in `fake.rs` at line 322, before its test module | 101 / failed | 0 / passed | yes: vr-51 fixed F1 |
| F1 `cfg(test)` | `#[cfg(test)] #[allow(dead_code)] pub(crate) mod planted_t;` in `verbs/report.rs`, with the plant in `verbs/planted_t.rs` | 101 / failed | 101 / failed | yes |
| F1 `cfg(all(test, unix))` | same, this cfg | 101 / failed | 0 / passed | yes: vr-51 fixed it |
| F1 `cfg(any(test, feature = "x"))` | same | 101 / failed | 0 / passed | yes: vr-51 fixed it |
| F1 `cfg(not(not(test)))` | same | 101 / failed | 0 / passed | yes: vr-51 fixed it |
| F1 `cfg(not(any(unix, not(test))))` | same | 101 / failed | 0 / passed | yes: vr-51 fixed it |
| NT-file | `#[cfg(not(test))] mod planted_nt;` plus the file | 0 / passed | 0 / passed | yes: kept |
| NT-inline | `#[cfg(not(test))] mod planted_nt { … }` after the test module of `verbs/report.rs` | 0 / passed | 101 / failed | yes: kept |
| NT-item | `#[cfg(not(test))] const …` after that test module | 0 / passed | 101 / failed | yes: kept |
| NT-all | `#[cfg(all(unix, not(test)))] mod …` after that test module | 0 / passed | 101 / failed | yes: kept |
| G1-supervisor | const inside the `#[cfg(test)] mod tests` of `hooks/session_preamble/supervisor.rs`, before its last line | **0 / passed** | 101 / failed | **no: false green, vr-51t-F1** |
| G1-prompts | same, `devtools/prompts.rs` | **0 / passed** | 101 / failed | **no** |
| G1-hooks_wiring | same, `onboard/hooks_wiring.rs` | **0 / passed** | 101 / failed | **no** |
| G1-session_role | same, `hooks/session_role.rs` | **0 / passed** | 101 / failed | **no** |

## Where the real-tree cuts end

A scratch probe test applied the vr-51 cut to every `.rs` file in the scanned roots. For each cut, it checked that the cut ends on a line that is exactly the module's own indentation plus `}`. Result: 218 cuts, 7 wrong.

| file | test module starts at line | cut ends | effect |
|---|---|---|---|
| `hooks/session_preamble/supervisor.rs` | 101 | line 175, inside a raw JSON string with `\"` | lines 176–218 of test code kept as product text |
| `hooks/session_role.rs` | 266 | line 793, inside a raw string | lines 794–943 kept |
| `onboard/hooks_wiring.rs` | 873 | line 1024, inside a raw string | lines 1025–1760 kept |
| `devtools/prompts.rs` | 240 | line 360, at a `}}` in a `//` comment | lines 361–434 kept |
| `verbs/verdict/evidence.rs` | 308 | end of file (raw strings) | none today: the module is last in the file |
| `hooks/worker_guard.rs` | 597 | end of file (raw strings, `'"'`) | none today |
| `herding/notify.rs` | 214 | end of file (raw strings) | none today |

Counted with `without_test_module(text).matches("#[test]")`, the four leaking files keep 4 of 9, 2 of 5, 26 of 34 and 14 of 52 `#[test]` attributes. 46 test functions in all are read as product text.

## Findings (recorded as an ignored regression, not fixed)

- **vr-51t-F1** (false green, introduced by vr-51; also false red where a test module is not last): `module_end` skips `"…"` strings and `'{'`/`'}'` chars only. A brace in a `//` comment closes the cut early. A raw string such as `r#"…\"…"#`, or a `'"'` char, flips the string parity. Then the cut either ends early, so the rest of the test module counts as product text, or runs to end of file, so any product item after the module is dropped. The scan before vr-51 cut from the first test module to end of file, so these four last-in-file modules were cut whole. vr-51's switch to brace matching made their tail product text. G1 above shows a signature planted there satisfying the check. Test: `a_test_module_cut_ends_at_its_own_closing_brace_past_comments_raw_strings_and_quote_chars`, `#[ignore]`d. With `--ignored` it fails at the first real-tree assertion: `hooks/session_preamble/supervisor.rs: part of its test module stayed in the product text`, left 4, right 0. The scratch probe gave the unit inputs these outputs: a comment brace keeps `` "` in a comment\n    fn b() {}\n}\nfn after() {}" ``, and the raw-string and `'"'` cases give `""`, so `fn after` is dropped.

## Tests added (`tests/critical_signatures.rs`)

- `not_test_code_between_and_after_cut_test_modules_stays_in_the_product_text`: two sibling test modules (one `all(test, unix)` with a nested inner module), a `not(test)` module and a `not(test)` item between them, and a product fn after. Only the test modules are cut. Also checks that a `"}"` string and a `'{'` char inside a test module do not end its cut. Green.
- `a_test_module_cut_ends_at_its_own_closing_brace_past_comments_raw_strings_and_quote_chars`: ignored, vr-51t-F1, red under `--ignored`.

No existing assertion was changed or removed.

## Commands and results

| command | exit | counts |
|---|---|---|
| cell verify: `PATH=… TMPDIR=/var/tmp cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures` | 0 | 30 passed, 0 failed, 1 ignored |
| same with `-- --ignored` | 101 | 0 passed, 1 failed (vr-51t-F1) |
| `cargo clippy --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures -- -D warnings` | 101 | 3 `collapsible_if` errors at lines 60, 61 and 922. They predate this cell (vr-50t reported the same three) and none is in this cell's lines (381–402) |
| round proof: workspace `cargo clippy -- -D warnings` and full `cargo test --release --no-fail-fast` | not run | the worker guard refused it: "The full suite runs once per feature through `bee test`, not inside a cell" |

## Also seen, not filed

- `product_text` keys test-only module files by bare module name (`tests`, `test_support`, `fake`). A product file with one of those stems anywhere in the tree would be dropped. That is the safe direction, and `fd` finds no such product file today.
