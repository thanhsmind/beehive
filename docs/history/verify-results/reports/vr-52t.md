# vr-52t — independent check of vr-52 (module brace matcher skips comments, strings, chars, raw strings)

Read when: you need to know whether `module_end` in `tests/critical_signatures.rs` ends every test module cut where rustc ends the module, or you are fixing finding vr-52t-F1 or vr-52t-F2.

Checked commit: 31d01d19d (`cell: vr-52`). I read its diff, `reports/vr-52.md` and `reports/vr-51t.md` only. I changed no scan code and no product code. Every cargo command ran with `TMPDIR=/var/tmp TMP=/var/tmp TEMP=/var/tmp`.

## vr-52's own claims

| claim | check | exit | result |
|---|---|---|---|
| the vr-51t regression passes, no assertion changed | `git show 31d01d19d` and the cell verify | 0 | only the `#[ignore]` line was removed from that test; it passes |
| the 18-body token-kind test passes | cell verify | 0 | passes |
| the 7 wrong cuts vr-51t found are fixed | token-aware oracle below | 0 | 0 mismatches with vr-52, 7 with `31d01d19d^` |

## Real-tree check against a token-aware read

Oracle: a scratch crate, `/var/tmp/vr-52t-oracle`. It `include!`s `tests/critical_signatures.rs` unchanged, so it calls the real `module_end` and `cfg_requires_test`. It also tokenizes each file with `proc-macro2` 1.0.107 (`span-locations`, offline from the cargo cache, so no new dependency in the repo). It walks the token trees for `mod <name> { … }` groups that carry a `#[cfg(…)]` requiring `test` and are not inside another test module. For each one it compares the scan's (open line, close line) with the brace group's (open line, close line) from the tokenizer.

| command | exit | result |
|---|---|---|
| `fd -e rs . packages/bee-rs/crates -E target \| xargs vr52t_oracle` (vr-52 scanner) | 0 | 383 files, 198 with an inline test module, 219 modules, **0 mismatched files**, 0 parse failures |
| same with the scanner from `31d01d19d^` (`/var/tmp/vr-52t-oracle-old`) | 0 | 219 modules, **7 mismatched files**: `devtools/prompts.rs`, `herding/notify.rs`, `hooks/session_preamble/supervisor.rs`, `hooks/session_role.rs`, `hooks/worker_guard.rs`, `onboard/hooks_wiring.rs`, `verbs/verdict/evidence.rs`. These are exactly vr-51t's 7, so the oracle can tell a wrong cut from a right one |

There is no mismatch in the real tree today.

## Scratch plants (/var/tmp/vr-52t-scratch)

Scratch: `rsync -a` of the worktree without `target`, `node_modules` and `.git`. Test binary built there with `CARGO_TARGET_DIR=/var/tmp/vr-52t-scratch/target cargo test --release … -p bee --test critical_signatures --no-run` (exit 0). Script: `/var/tmp/vr-52t-tools/run.sh`, with cases in `cases.txt` and the inserter in `plant.py`. Each case resets `verbs/report.rs` and `verbs/cells/sync_door.rs` from the worktree. Then it applies S1: it renames the only product source of signature `predicted but untouched: \S+` to `predicted but unvisited: {}`. Then it plants the case and runs `--exact every_signature_matches_text_in_non_test_product_source`. It also runs the oracle on the planted `report.rs`.

- Family A puts the token right after `mod tests {` of `report.rs` (`#[cfg(all(test, unix))]`, line 742), with `const PLANT: &str = "predicted but untouched: planted";` after the token inside the module. Correct is exit 101. Exit 0 is a false green.
- Family B puts a `{` token there and appends the plant after the module at end of file. Correct is exit 0. Exit 101 is a false red.

| case | token | signature test exit | oracle | correct? |
|---|---|---|---|---|
| S0 | none, tree unmodified | 0 | match | yes |
| S1 | none | 101 | match | yes |
| A line-comment | `// a } in a comment` | 101 | match | yes |
| A doc-comment | `/// a } …` | 101 | match | yes |
| A inner-doc-block | `/*! a } … */` | 101 | match | yes |
| A block-comment | `/* a } … */` | 101 | match | yes |
| A nested-block | `/* a /* nested } */ still } */` | 101 | match | yes |
| A string | `"a } in a string"` | 101 | match | yes |
| A string-escaped-quote | `"a \" and }"` | 101 | match | yes |
| A string-escaped-backslash | `"a \\"; … "}"` | 101 | match | yes |
| A char | `'}'` | 101 | match | yes |
| A byte-char | `b'}'` | 101 | match | yes |
| A char-unicode-escape | `'\u{7d}'` | 101 | match | yes |
| A raw | `r"a } raw"` | 101 | match | yes |
| A raw-hash-quote | `r#"a " and } raw"#` | 101 | match | yes |
| A raw-backslash | `r"a \"; … '}'` | 101 | match | yes |
| A byte-raw | `br#"a } bytes"#` | 101 | match | yes |
| A byte-string | `b"a } bytes"` | 101 | match | yes |
| A c-string | `c"a } cstr"` | 101 | match | yes |
| A c-raw-string | `cr#"a"}"#` | **0** | scan closes at 744, rustc at 1089 | **no: false green, vr-52t-F2** |
| A lifetime-then-char | `fn f<'a>(_: &'a str) -> char { '}' }` | 101 | match | yes |
| A label-then-char | `'l: loop { break 'l '}'; }` | 101 | match | yes |
| A escaped-quote-char-tight | `['\'','}']` | **0** | scan closes at 744, rustc at 1089 | **no: false green, vr-52t-F1** |
| A escaped-quote-char-match | `matches!(c, '\''\|'}')` | **0** | scan 744, rustc 1089 | **no: vr-52t-F1** |
| A escaped-quote-byte-tight | `[b'\'',b'}']` | 101 | match | yes |
| A escaped-quote-char-spaced | `['\'', '}']` | 101 | match | yes |
| B line-comment | `// a { …` | 0 | match | yes |
| B block-comment | `/* a { … */` | 0 | match | yes |
| B string | `"a { …"` | 0 | match | yes |
| B char | `'{'` | 0 | match | yes |
| B raw-hash-quote | `r#"a " and { raw"#` | 0 | match | yes |
| B c-raw-string | `cr#"a"{"#` | 0 | scan closes at 782, rustc at 1088 | the plant survives, but the cut is wrong: test lines 783–1088 leak into product text (vr-52t-F2) |
| B escaped-quote-char-tight | `['\'','{']` | **101** | scan runs to end of file | **no: false red, vr-52t-F1** |
| B escaped-quote-char-match | `matches!(c, '\''\|'{')` | **101** | scan runs to end of file | **no: vr-52t-F1** |

Totals: 34 planted runs (S0, S1, 24 family A, 8 family B). 28 were correct. 4 were wrong in the signature test: 2 false greens and 2 false reds. The B c-raw-string run gave the right signature result from a wrong cut.

## Findings (recorded as ignored regressions, not fixed)

- **vr-52t-F1**: `char_literal_end` on an escaped char starts its search for the closing `'` at `at + 2`, which is the escaped char itself. For `'\''` it returns the escaped `'` as the end, so the real closing `'` is read as the start of a new char literal. When exactly one byte and then a `'` follow, as in `'\'','}'` or `'\''|'}'`, the scanner eats that byte and the next literal's opening quote. Then the brace inside the next literal counts. A `}` ends the cut early, which is a false green. A `{` runs the cut to end of file, which is a false red. rustfmt puts a space after `,` and around `|`, so formatted code does not hit this today (the oracle found 0 in the tree). A byte char `b'}'` after it is safe, because the `b` breaks the pattern. Test: `an_escaped_quote_char_followed_tightly_by_a_brace_char_does_not_move_the_cut`, `#[ignore]`d. Red under `--ignored`: left `"'];\n    fn b() {}\n}\nfn after() {}"`, right `"\nfn after() {}"`.
- **vr-52t-F2**: `raw_string_end` treats an `r` as a raw-string start only after a non-identifier byte or a lone `b`. In `cr#"…"#` (C raw string, valid in edition 2024, which this workspace uses), the `c` blocks it. The literal is then read as a plain `"…"` string, so a `"` inside it ends the string early and the brace after it counts. Result: a false green with `}`, and a wrong early cut with `{`. The tree has no `cr"`/`cr#"` literal today. Test: `a_brace_inside_a_c_raw_string_does_not_move_the_cut`, `#[ignore]`d. Red under `--ignored`: left `"\"#;\n    fn b() {}\n}\nfn after() {}"`.

## Tests added (`tests/critical_signatures.rs`)

- `the_module_brace_matcher_skips_braces_in_doc_comments_byte_and_c_literals_and_spaced_escaped_quote_chars`: 13 bodies vr-52 did not cover. Doc and inner-doc comments, a string ending in `\\`, a byte char, a byte string, a raw string ending in `\`, a C string, a loop label before a char, a spaced `'\''`, a tight `b'\''`, and `{` in a block comment, a string and a raw string. Green.
- `every_test_module_cut_in_the_tree_ends_at_the_closing_brace_at_its_own_indentation`: walks every `.rs` under `packages/bee-rs/crates` (not `target`). It builds the expected output from rustfmt layout. A test module runs from its `#[cfg(…test…)]` line to the first line that is exactly its indentation plus `}` and is followed by an item, a `}`, an attribute, a comment or end of file. It then requires `without_test_module` to produce exactly that text for every file, with at least 200 modules found. Green on the real tree. In the scratch copy it fails (exit 101) on each of the plants A escaped-quote-char-tight, A c-raw-string and B escaped-quote-char-tight, and passes (exit 0) on the clean tree and on A line-comment. The first version of this test stopped at a `}` line inside a raw JSON string in `onboard/hooks_wiring.rs` and in a Markdown raw string in `verbs/state_group/plan_packets.rs`. The oracle showed the scan was right there, so I tightened the test, not the scan.
- `an_escaped_quote_char_followed_tightly_by_a_brace_char_does_not_move_the_cut`: ignored, vr-52t-F1.
- `a_brace_inside_a_c_raw_string_does_not_move_the_cut`: ignored, vr-52t-F2.

No existing assertion was changed or removed.

## Commands and results

| command | exit | counts |
|---|---|---|
| cell verify: `PATH=… TMPDIR=/var/tmp cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures` | 0 | 34 passed, 0 failed, 2 ignored |
| same with `-- --ignored` | 101 | 0 passed, 2 failed (vr-52t-F1, vr-52t-F2) |
| `cargo clippy --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures -- -D warnings` | 101 | 3 `collapsible_if` errors at lines 60, 61 and 1132 (vr-51t's line 922, moved by the insert). They predate this cell. A `disallowed_methods` hit on `Path::strip_prefix` in my new test was fixed before commit |
| round proof: workspace `cargo clippy -- -D warnings` and full `cargo test --release --no-fail-fast` | not run | the worker guard refused it: "The full suite runs once per feature through `bee test`, not inside a cell" |
