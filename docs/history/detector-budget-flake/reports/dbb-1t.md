# dbb-1t: detector budget test no longer depends on the clock tick

Read-only check of dbb-1 (commit 2699529e6). The only file written is this report.

## Code read

Command: `sed -n 1037,1053p packages/bee-rs/crates/bee/src/verbs/detector.rs`

```rust
    fn ago(secs: i64) -> String {
        (chrono::Utc::now() - chrono::Duration::seconds(secs)).to_rfc3339()
    }

    #[test]
    fn budget_rule_fires_the_ceiling_once_it_reaches_eighty_percent() {
        let hot = snapshot(json!({"ceiling_secs": 100, "created_at": ago(80)}), None, &[]);
        let now = chrono::Utc::now().timestamp_millis();
        let events = rule_budget(&hot, None, now);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].signal, "budget-80");
        assert_eq!(events[0].point_key, "budget-80-ceiling-job-1");
        assert!(events[0].excerpt.contains("ceiling"), "{}", events[0].excerpt);

        let cold = snapshot(json!({"ceiling_secs": 100, "created_at": ago(10)}), None, &[]);
        assert!(rule_budget(&cold, None, now).is_empty());
    }
```

`now` is read on the line after the `ago(80)` snapshot is built, so `now` is at or
after the clock read inside `ago`, and elapsed is at least 80s, which meets the
`elapsed >= BUDGET_THRESHOLD * ceiling` boundary (80% of 100s). The `cold`
snapshot uses `ago(10)` with the same `now`, so elapsed is about 10s and stays
far below the threshold.

## Assertions unchanged

Command: `git diff 2699529e6^ HEAD --stat`

```
 packages/bee-rs/crates/bee/src/verbs/detector.rs | 2 +-
 1 file changed, 1 insertion(+), 1 deletion(-)
```

Command: `git diff 2699529e6^ HEAD -- packages/bee-rs/crates/bee/src/verbs/detector.rs`

```diff
diff --git a/packages/bee-rs/crates/bee/src/verbs/detector.rs b/packages/bee-rs/crates/bee/src/verbs/detector.rs
index d81fb72de..ba638d615 100644
--- a/packages/bee-rs/crates/bee/src/verbs/detector.rs
+++ b/packages/bee-rs/crates/bee/src/verbs/detector.rs
@@ -1040,8 +1040,8 @@ mod tests {
 
     #[test]
     fn budget_rule_fires_the_ceiling_once_it_reaches_eighty_percent() {
-        let now = chrono::Utc::now().timestamp_millis();
         let hot = snapshot(json!({"ceiling_secs": 100, "created_at": ago(80)}), None, &[]);
+        let now = chrono::Utc::now().timestamp_millis();
         let events = rule_budget(&hot, None, now);
         assert_eq!(events.len(), 1);
         assert_eq!(events[0].signal, "budget-80");
```

Command: `git diff 2699529e6^ HEAD -- packages/bee-rs | grep -c '^[-+].*assert'` printed `0`:
no assertion line was added or removed. The only change moves the `let now` line below the `hot` snapshot.

## Five verify runs

Command, run five times in a row (compile lines dropped, last 12 lines kept):
`PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee budget_rule_`

```
=== run 1

warning: `bee` (bin "bee" test) generated 11 warnings (run `cargo fix --bin "bee" -p bee --tests` to apply 5 suggestions)
    Finished `release` profile [optimized] target(s) in 0.02s
     Running unittests src/main.rs (packages/bee-rs/target/release/deps/bee-99c3a80bc87c94e1)

running 3 tests
test verbs::detector::tests::budget_rule_measures_a_continued_job_from_continued_at ... ok
test verbs::detector::tests::budget_rule_fires_the_ceiling_once_it_reaches_eighty_percent ... ok
test verbs::detector::tests::budget_rule_counts_claims_and_tokens_against_their_budgets ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 6520 filtered out; finished in 0.00s

exit=0
=== run 2

warning: `bee` (bin "bee" test) generated 11 warnings (run `cargo fix --bin "bee" -p bee --tests` to apply 5 suggestions)
    Finished `release` profile [optimized] target(s) in 0.02s
     Running unittests src/main.rs (packages/bee-rs/target/release/deps/bee-99c3a80bc87c94e1)

running 3 tests
test verbs::detector::tests::budget_rule_measures_a_continued_job_from_continued_at ... ok
test verbs::detector::tests::budget_rule_fires_the_ceiling_once_it_reaches_eighty_percent ... ok
test verbs::detector::tests::budget_rule_counts_claims_and_tokens_against_their_budgets ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 6520 filtered out; finished in 0.00s

exit=0
=== run 3

warning: `bee` (bin "bee" test) generated 11 warnings (run `cargo fix --bin "bee" -p bee --tests` to apply 5 suggestions)
    Finished `release` profile [optimized] target(s) in 0.02s
     Running unittests src/main.rs (packages/bee-rs/target/release/deps/bee-99c3a80bc87c94e1)

running 3 tests
test verbs::detector::tests::budget_rule_measures_a_continued_job_from_continued_at ... ok
test verbs::detector::tests::budget_rule_fires_the_ceiling_once_it_reaches_eighty_percent ... ok
test verbs::detector::tests::budget_rule_counts_claims_and_tokens_against_their_budgets ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 6520 filtered out; finished in 0.00s

exit=0
=== run 4

warning: `bee` (bin "bee" test) generated 11 warnings (run `cargo fix --bin "bee" -p bee --tests` to apply 5 suggestions)
    Finished `release` profile [optimized] target(s) in 0.03s
     Running unittests src/main.rs (packages/bee-rs/target/release/deps/bee-99c3a80bc87c94e1)

running 3 tests
test verbs::detector::tests::budget_rule_measures_a_continued_job_from_continued_at ... ok
test verbs::detector::tests::budget_rule_fires_the_ceiling_once_it_reaches_eighty_percent ... ok
test verbs::detector::tests::budget_rule_counts_claims_and_tokens_against_their_budgets ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 6520 filtered out; finished in 0.00s

exit=0
=== run 5

warning: `bee` (bin "bee" test) generated 11 warnings (run `cargo fix --bin "bee" -p bee --tests` to apply 5 suggestions)
    Finished `release` profile [optimized] target(s) in 0.02s
     Running unittests src/main.rs (packages/bee-rs/target/release/deps/bee-99c3a80bc87c94e1)

running 3 tests
test verbs::detector::tests::budget_rule_measures_a_continued_job_from_continued_at ... ok
test verbs::detector::tests::budget_rule_fires_the_ceiling_once_it_reaches_eighty_percent ... ok
test verbs::detector::tests::budget_rule_counts_claims_and_tokens_against_their_budgets ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 6520 filtered out; finished in 0.00s

exit=0
```

Result: 5 of 5 runs green, 3 passed, 0 failed each time.
Five runs do not prove much alone for a timing bug. The proof is the order read above:
`now` cannot come before the snapshot clock read, so the millisecond gap that caused `left: 0, right: 1` cannot happen again.
