# vr-56t — independent check of vr-56 (escaped quote char literals and C raw strings in the product text scan)

Read when: you need to know whether `char_literal_end` and `raw_string_end` in `tests/critical_signatures.rs` cut every test module where rustc ends it after vr-56, or whether vr-52t-F1 and vr-52t-F2 are closed.

Checked commit: 268eac018 (`cell: vr-56`). I read its diff, `reports/vr-56.md` and `reports/vr-52t.md` only. I changed no scan code and no product code. Every cargo command ran with `TMPDIR=/var/tmp TMP=/var/tmp TEMP=/var/tmp`. Scratch tools are in `/var/tmp/vr-56t-tools`.

## vr-56's own claims

| claim | command | exit | result |
|---|---|---|---|
| both `#[ignore]`s removed | `rg -c '#\[ignore' tests/critical_signatures.rs` | 1 | 0 matches |
| no assertion removed | `git diff 268eac018^ 268eac018 -- tests/critical_signatures.rs \| rg -c '^-\s*assert'` | 1 | 0 removed assert lines; the diff changes 2 scan lines and deletes 2 `#[ignore]` lines |
| the two vr-52t regressions pass | cell verify `-- --exact an_escaped_quote_char_followed_tightly_by_a_brace_char_does_not_move_the_cut a_brace_inside_a_c_raw_string_does_not_move_the_cut` | 0 | 2 passed, 0 failed |
| nothing left ignored | cell verify `-- --ignored` | 0 | 0 passed, 0 failed, 0 ignored, 38 filtered out |
| cell verify green at 268eac018 | `PATH=… TMPDIR=/var/tmp cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures` | 0 | 38 passed, 0 failed, 0 ignored |

## Real-tree comparison against proc-macro2

Oracle: `/var/tmp/vr-56t-oracle`, a fresh copy of vr-52t's scratch crate (`proc-macro2` 1.0.107 with `span-locations`, built `--offline` from the cargo cache, so no dependency was added to the repo). It `include!`s the worktree's `tests/critical_signatures.rs` unchanged, so it calls the real `module_end`. I touched `src/main.rs` and rebuilt it so it picks up the vr-56 scan. `/var/tmp/vr-56t-oracle-parent` is the same crate built on `git show 268eac018^:…/critical_signatures.rs`.

| command | exit | result |
|---|---|---|
| `fd -e rs . packages/bee-rs/crates -E target > files.txt` | 0 | 383 files |
| `xargs vr-56t-oracle/…/vr52t_oracle < files.txt` (vr-56 scan) | 0 | 383 files, 198 with an inline test module, **219 modules, 0 mismatched files, 0 parse failures** |
| same with `vr-56t-oracle-parent` (268eac018^ scan) | 0 | 219 modules, 0 mismatched files. The tree has no literal that hits F1 or F2, so this check alone cannot tell the two scans apart. The plants below can |

## Scratch plants (/var/tmp/vr-56t-scratch)

Scratch: `rsync -a` of the worktree at 268eac018 without `target`, `node_modules` and `.git`. Test binary built with `CARGO_TARGET_DIR=/var/tmp/vr-56t-scratch/target cargo test --release … -p bee --test critical_signatures --no-run` (exit 0). The parent-scan binary is vr-52t's, in `/var/tmp/vr-52t-scratch`; its `raw_string_end` and `char_literal_end` are byte-identical to `268eac018^` (checked with `diff`), and its `report.rs` and `sync_door.rs` are identical to the worktree's (`cmp`).

Runner: `/var/tmp/vr-56t-tools/run.sh <scratch> <test binary> [oracle]`, with cases in `cases.txt` and vr-52t's `plant.py`. Each case resets `verbs/report.rs` and `verbs/cells/sync_door.rs` from the worktree. It then applies S1, which renames the only product source of signature `predicted but untouched: \S+`. It plants the case right after `mod tests {` of `report.rs` (line 742, `#[cfg(all(test, unix))]`), runs `--exact every_signature_matches_text_in_non_test_product_source`, and runs the oracle on the planted `report.rs`.

- Family A plants a `}`-carrying token and then `const PLANT: &str = "predicted but untouched: planted";` inside the module. The correct exit is 101. Exit 0 is a false green.
- Family B plants a `{`-carrying token in the module and appends the plant after the module, at end of file. The correct exit is 0. Exit 101 is a false red.

The first 32 cases are vr-52t's. The other 30 cover escaped quote char literals, byte chars, C raw strings with 0 to 3 `#`, and lifetimes.

| case | token | vr-56 exit | vr-56 oracle | parent exit | parent oracle |
|---|---|---|---|---|---|
| S0 | none, tree unmodified | 0 | match | 0 | match |
| S1 | none | 101 | match | 101 | match |
| A line-comment | `// a } …` | 101 | match | 101 | match |
| A doc-comment | `/// a } …` | 101 | match | 101 | match |
| A inner-doc-block | `/*! a } … */` | 101 | match | 101 | match |
| A block-comment | `/* a } … */` | 101 | match | 101 | match |
| A nested-block | `/* a /* nested } */ still } */` | 101 | match | 101 | match |
| A string | `"a } in a string"` | 101 | match | 101 | match |
| A string-escaped-quote | `"a \" and }"` | 101 | match | 101 | match |
| A string-escaped-backslash | `"a \\"; … "}"` | 101 | match | 101 | match |
| A char | `'}'` | 101 | match | 101 | match |
| A byte-char | `b'}'` | 101 | match | 101 | match |
| A char-unicode-escape | `'\u{7d}'` | 101 | match | 101 | match |
| A raw | `r"a } raw"` | 101 | match | 101 | match |
| A raw-hash-quote | `r#"a " and } raw"#` | 101 | match | 101 | match |
| A raw-backslash | `r"a \"; … '}'` | 101 | match | 101 | match |
| A byte-raw | `br#"a } bytes"#` | 101 | match | 101 | match |
| A byte-string | `b"a } bytes"` | 101 | match | 101 | match |
| A c-string | `c"a } cstr"` | 101 | match | 101 | match |
| A c-raw-string | `cr#"a"}"#` | 101 | match | **0** | 744 vs 1089 |
| A lifetime-then-char | `fn f<'a>(_: &'a str) -> char { '}' }` | 101 | match | 101 | match |
| A label-then-char | `'l: loop { break 'l '}'; }` | 101 | match | 101 | match |
| A escaped-quote-char-tight | `['\'','}']` | 101 | match | **0** | 744 vs 1089 |
| A escaped-quote-char-match | `matches!(c, '\''\|'}')` | 101 | match | **0** | 744 vs 1089 |
| A escaped-quote-byte-tight | `[b'\'',b'}']` | 101 | match | 101 | match |
| A escaped-quote-char-spaced | `['\'', '}']` | 101 | match | 101 | match |
| B line-comment | `// a { …` | 0 | match | 0 | match |
| B block-comment | `/* a { … */` | 0 | match | 0 | match |
| B string | `"a { …"` | 0 | match | 0 | match |
| B char | `'{'` | 0 | match | 0 | match |
| B raw-hash-quote | `r#"a " and { raw"#` | 0 | match | 0 | match |
| B c-raw-string | `cr#"a"{"#` | 0 | match | 0 | 782 vs 1088 (wrong cut) |
| B escaped-quote-char-tight | `['\'','{']` | 0 | match | **101** | runs to EOF |
| B escaped-quote-char-match | `matches!(c, '\''\|'{')` | 0 | match | **101** | runs to EOF |
| A esc-backslash-char-tight | `['\\','}']` | 101 | match | 101 | match |
| A esc-n-char-tight | `['\n','}']` | 101 | match | 101 | match |
| A esc-quote-char-twice-tight | `['\'','\'','}']` | 101 | match | **0** | 744 vs 1089 |
| A esc-quote-char-eq-tight | `c=='\''\|\|c=='}'` | 101 | match | 101 | match |
| A esc-unicode-quote-tight | `['\u{27}','}']` | 101 | match | 101 | match |
| A multibyte-char-tight | `['é','}']` | 101 | match | 101 | match |
| A byte-esc-quote-then-char-tight | `(b'\'','}')` | 101 | match | **0** | 744 vs 1089 |
| A byte-esc-backslash-tight | `[b'\\',b'}']` | 101 | match | 101 | match |
| A byte-string-escaped-quote | `b"a \" }"` | 101 | match | 101 | match |
| A c-raw-no-hash | `cr"a}"` | 101 | match | 101 | match |
| A c-raw-2hash | `cr##"a"#}"##` | 101 | match | **0** | 744 vs 1089 |
| A c-raw-3hash | `cr###"a"##"#}"###` | 101 | match | 101 | match |
| A c-raw-2hash-quote-brace | `cr##"a"}"##` | 101 | match | **0** | 744 vs 1089 |
| A byte-raw-2hash | `br##"a"#}"##` | 101 | match | 101 | match |
| A ident-cr-then-char | `fn cr() -> char { '}' }` | 101 | match | 101 | match |
| A lifetime-static-tight | `fn f(_: &'static str)->char{'}'}` | 101 | match | 101 | match |
| A lifetime-two-tight | `struct L<'a,'b>(&'a str,&'b str); … '}'` | 101 | match | 101 | match |
| A lifetime-deref-eq-tight | `fn f<'a>(x:&'a char)->bool{*x=='}'}` | 101 | match | 101 | match |
| B esc-backslash-char-tight | `['\\','{']` | 0 | match | 0 | match |
| B esc-quote-char-twice-tight | `['\'','\'','{']` | 0 | match | **101** | runs to EOF |
| B esc-quote-char-eq-tight | `c=='\''\|\|c=='{'` | 0 | match | 0 | match |
| B byte-esc-quote-tight | `[b'\'',b'{']` | 0 | match | 0 | match |
| B byte-esc-quote-then-char-tight | `(b'\'','{')` | 0 | match | **101** | runs to EOF |
| B byte-char | `b'{'` | 0 | match | 0 | match |
| B c-raw-no-hash | `cr"a{"` | 0 | match | 0 | match |
| B c-raw-2hash | `cr##"a"#{"##` | 0 | match | 0 | 782 vs 1088 (wrong cut) |
| B c-raw-3hash | `cr###"a"##"#{"###` | 0 | match | 0 | match |
| B lifetime-then-char | `fn f<'a>(_: &'a str) -> char { '{' }` | 0 | match | 0 | match |
| B lifetime-static-tight | `fn f(_: &'static str)->char{'{'}` | 0 | match | 0 | match |
| B label-then-char | `'l: loop { break 'l '{'; }` | 0 | match | 0 | match |

"match" means the oracle printed `mismatched_files=0`. "744 vs 1089" means the scan closed the module at line 744 and rustc closes it at 1089. The parse-failure count was 0 on every plant.

Totals: 64 runs (S0, S1, 42 family A, 20 family B).
- vr-56 scan: all 64 signature exits are correct, and the oracle gives 0 mismatches on all 64. No false green and no false red.
- Parent scan: 11 signature exits are wrong (7 false greens, 4 false reds), and the oracle finds 13 wrong cuts. Two of the wrong cuts (B c-raw-string and B c-raw-2hash) still gave the right signature result.

The parent scan is wrong on two new plant shapes that vr-52t did not plant, and vr-56 fixes both:
- a byte char `b'\''` followed tightly by a char literal;
- a C raw string with `##`.

## Test added (`tests/critical_signatures.rs`)

`repeated_escaped_quotes_a_byte_escaped_quote_before_a_char_and_c_raw_strings_with_several_hashes_do_not_move_the_cut` runs `assert_cut_ends_after_body` on 8 bodies: `['\'','\'','}']`, `(b'\'','}')`, `cr##"a"#}"##`, `cr##"a"}"##`, and the `{` forms `['\'','\'','{']`, `(b'\'','{')`, `cr##"a"#{"##` and `cr###"a"##"#{"###`. No existing assertion was changed or removed.

| command | exit | result |
|---|---|---|
| in the scratch, with `raw_string_end` and `char_literal_end` reverted by `sed` to `268eac018^` (confirmed with `diff` against `git show 268eac018^`), `cargo test --release … --test critical_signatures -- --exact <new test>` | 101 | red: `left: "'];\n    fn b() {}\n}\nfn after() {}"`, `right: "\nfn after() {}"` on `['\'','\'','}']` |
| same with the HEAD scan | 0 | 1 passed |

The oracle shows that the body `cr###"a"##"#{"###` was already cut correctly by the parent scan. I keep it as coverage for 3 `#`.

## Commands and results

| command | exit | counts |
|---|---|---|
| cell verify at 268eac018 | 0 | 38 passed, 0 failed, 0 ignored |
| cell verify with the added test | 0 | 39 passed, 0 failed, 0 ignored |
| round proof part 1: `cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` | 0 | clean |
| round proof part 2: `cargo test --release --no-fail-fast --manifest-path packages/bee-rs/Cargo.toml` (run on 268eac018, before the added test was compiled) | 101 | 7533 passed, 4 failed, 51 ignored over 66 result lines. The 4 failures are `hooks::write_guard::tests::bash_cd_absolute_target_bee_state_refused_with_direct_edit_wording`, `bash_cd_absolute_target_in_root_is_allowed`, `bash_cd_then_write_denies_naming_cd_opacity` and `bash_write_before_cd_keeps_its_own_denial_wording`. Each one fails with `bee cross-project guard: "/tmp" belongs to another project (/tmp/pwg-ro-…)`. These are the same 4 that vr-52 and vr-56 recorded. They depend on the machine's guard config, and this cell touches none of that code |
| `cargo clippy --release … -p bee --test critical_signatures -- -D warnings` | 101 | 3 `collapsible_if` errors at lines 60, 61 and 1197. These are the same 3 that vr-52t recorded at 60, 61 and 1132; the last one moved down with the inserted tests. None of them is in the added test (lines 548–563) |

## Findings

None against vr-56. vr-52t-F1 and vr-52t-F2 are closed: both regressions pass with no ignore, the real tree has 219 modules and 0 mismatches, and all 64 plants are correct with the vr-56 scan.
