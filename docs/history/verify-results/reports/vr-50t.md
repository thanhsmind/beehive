# vr-50t — independent check of vr-50 (cfg test module forms in the product text scan)

Read when: you need to know whether `without_test_module` in `tests/critical_signatures.rs` really drops every cfg test module form the tree uses, or you are fixing findings vr-50t-F1, vr-50t-F2 or vr-50t-F3.

Checked commit: a2dd66169 (`cell: vr-50`). I read its diff and `reports/vr-50.md` only. I did not change the scan or any product code. Every cargo command ran with `TMPDIR=/var/tmp TMP=/var/tmp TEMP=/var/tmp`.

## cfg forms with `test` in the scanned roots

Command: `rg --no-filename -o '#!?\[cfg[_a-z]*\([^\]]*\btest\b[^\]]*\)\]' packages/bee-rs/crates/*/src scripts | sort | uniq -c`, exit 0.

| count | form | on what | handled by vr-50? |
|---|---|---|---|
| 340 | `#[cfg(test)]` | inline `mod x {` (~215), `mod x;` (17), and fn, static, impl, thread_local items | inline: cut. `mod x;`: file skip. Items: kept, by design (pinned by an existing case) |
| 8 | `#[cfg(not(test))]` | fn, type, block | kept: correct |
| 4 | `#[cfg_attr(not(test), allow(dead_code))]` | items | not a cfg gate, ignored: correct |
| 3 | `#[cfg(all(test, unix))]` | inline `mod tests {` in `verbs/report.rs`, `verbs/design_group.rs`, `verbs/verdict/authority.rs` | cut: correct |
| 1 | `#[cfg(any(test, feature = "test-support"))]` | `pub mod fake;` in `fleet/src/backend.rs` | **not handled**: see F1 |

`rg -n -A1 '^\s+#\[cfg\(test\)\]' packages/bee-rs/crates/*/src | rg 'mod \w+ \{'` found one nested inline test module, at `bee/src/devtools/mod.rs:231`, followed by product items from line 285 on. See F2.

A cfg attribute, then a `//` comment line, then `mod`: none in the tree (multiline `rg -U` found nothing).

## Scratch experiments (/var/tmp/vr-50t-scratch)

I made the copy with `rsync -a` of the worktree, leaving out `target`, `node_modules` and `.git`, and built it with `CARGO_TARGET_DIR=/var/tmp/vr-50t-scratch/target cargo test --release ... -p bee --test critical_signatures --no-run` (exit 0). The test binary reads the source files at run time, so each case edits the scratch tree and reruns the built binary with `--exact every_signature_matches_text_in_non_test_product_source`.

The plant uses the signature `predicted but untouched: \S+` (pattern `20260825-a-guard-that-cannot-pass-teaches-agents-to-ack-it.md`). Its only product source is `verbs/cells/sync_door.rs:112`.

| case | setup | exit | result |
|---|---|---|---|
| S0 | scratch unmodified | 0 | 1 passed |
| S1 | product source renamed to `predicted but unvisited: {}`, nothing planted | 101 | FAILED, names the 20260825 pattern |
| S2 | S1 plus `const PLANTED: &str = "predicted but untouched: planted";` inside the `#[cfg(all(test, unix))] mod tests` of `verbs/report.rs` | 101 | FAILED: the plant is not counted as product text |
| S3 | S1 plus the same const in a `#[cfg(not(test))] mod planted` placed before that test module | 0 | 1 passed: not(test) code is kept |
| S4a | S2 setup, run with the pre-vr-50 scan (`a2dd66169^` test file, rebuilt) | 0 | 1 passed: the false green vr-50 fixed |
| S4b | S2 setup, run with the vr-50 scan binary | 101 | FAILED |

S4a against S4b shows that vr-50's change is what turns the planted false green red.

## Tests added (`tests/critical_signatures.rs`)

- `the_product_text_scan_reads_nested_cfg_predicates_by_their_negation`. Cuts `all(unix, any(windows, test))` and a spaced `cfg( all( test , unix ) )`. Keeps `not(any(test, unix))`, `all(unix, not(test))`, `not(all(test, unix))`, `feature = "testing"`, `unix`, and a `cfg_attr(test, …)` module. Green.
- `every_inline_cfg_test_module_form_in_the_tree_is_cut_and_not_test_items_are_kept`. Runs on the real files: the three `all(test, unix)` files lose their test module, and in each of the six `not(test)` files every `#[cfg(not(test))]` survives the cut. Green.
- Three ignored regressions, one for each finding below. Each one is red when run with `--ignored`.

No existing assertion was changed or removed.

## Findings (recorded as ignored regressions, not fixed)

- **vr-50t-F1** (false green, minor): `product_text` finds test-only module files with the literal `#[cfg(test)]` only. `fleet/src/backend.rs:12` declares `#[cfg(any(test, feature = "test-support"))] pub mod fake;`, so `fleet/src/backend/fake.rs` is scanned as product text. This is the very `any(test, feature)` form that vr-50 cuts when the module is inline. Test: `a_test_support_module_declared_under_cfg_any_test_is_not_product_text`, which fails with "fleet/src/backend/fake.rs is test-support code and must not satisfy a signature".
- **vr-50t-F2** (false red, minor): the cut happens at the first matching module, and the regex is not anchored to the top level. The nested `    #[cfg(test)]\n    mod tests {` at `devtools/mod.rs:231` therefore drops every later product item in that file, such as `release_manifest_roots`, `bee_source_root` and `locale_compare`. A signature whose only source is there would fail even though it is product code. vr-50.md names this "test module is last" assumption, and the tree breaks it. Test: `product_items_after_a_nested_test_module_stay_in_the_product_text`. Its real-tree assertion fails ("devtools/mod.rs items after its nested test module were cut"), and so does the unit assertion (`fn after()` is cut).
- **vr-50t-F3** (false green, not in the tree today): `cfg_requires_test` treats `test` as negated when any enclosing level is negated, instead of looking at the innermost level's parity. So `cfg(not(not(test)))` and `cfg(not(any(unix, not(test))))`, which both require test, are kept as product text. Test: `a_doubly_negated_test_predicate_is_cut_as_test_code`. Its first assertion fails, with left equal to the uncut text.

Also seen, not filed: a quoted `feature = "test"` would read as the `test` word and be cut. That direction is safe, and the tree does not use it.

## Commands and results on the real tree

| command | exit | counts |
|---|---|---|
| `cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures` (cell verify) | 0 | 26 passed, 0 failed, 3 ignored |
| same with `-- --ignored` | 101 | 0 passed, 3 failed (F1, F2, F3) |
| `cargo clippy --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures -- -D warnings` | 101 | 3 `collapsible_if` errors, all in code older than this cell (lines 60–66 in `criticals()` and 865–869 in `behavioral_patterns_name_an_existing_regression_test`), none in the lines this cell added |

## Not done

- The round's wide proof (workspace `cargo clippy -- -D warnings` and the full `cargo test --no-fail-fast`) was not run. The cell's `verify_owner` puts the full suite once per feature, before merge. Note that workspace clippy without `--tests` does not lint `tests/critical_signatures.rs`, which is why its three pre-existing `collapsible_if` errors pass that gate.
- During the run, the worktree held uncommitted changes from another session in `verbs/verdict/authority.rs`, `tests/verdict_authority.rs` and a knowledge file. The real-tree runs above include them. This commit does not.
- No knowledge concept was updated, because the cell's files list grants only this report and the test file.
