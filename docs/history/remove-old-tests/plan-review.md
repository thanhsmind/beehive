# Plan review, 2026-12-25

Five seats read the first draft: facts-gaps, risks, value, alternatives and user-impact. Each said NO-GO until its blockers were fixed. None asked to refuse the order. Decision: go, after the changes below.

Taken: the core journeys run through one kept cargo test, because both CI jobs run only `cargo test`; the pattern files move with the removal, because critical_signatures names old tests; the comment baseline is the one inline test that stays; faults are seeded before the removal, by a tester who did not write the cases, and the same faults run again after it; existing black-box tests and control-bee drives are ported; the removal tool uses a Rust parser; tests and product functions are reviewed in two steps and land as one commit; the cover table has the value `partly` and names what is no longer checked; the first line for the owner says what a green CI run means; the undo is tried on the present head; K9 is dropped.

Changed: the Windows and macOS check cannot run, because the machine has no such target. A function goes only when no code of any system names it, and real CI on a pushed branch comes before the merge. The push needs the owner.
