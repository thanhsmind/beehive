# Plan review, 2026-12-25

Five seats read the first draft: facts-gaps, risks, value, alternatives and user-impact. Each said NO-GO until its blockers were fixed. None asked to refuse the order. Decision: go, after the changes below.

Taken: the core journeys run through one kept cargo test, because both CI jobs run only `cargo test`; the pattern files move with the removal, because critical_signatures names old tests; the comment baseline is the one inline test that stays; faults are seeded before the removal, by a tester who did not write the cases, and the same faults run again after it; existing black-box tests and control-bee drives are ported; the removal tool uses a Rust parser; tests and product functions are reviewed in two steps and land as one commit; the cover table has the value `partly` and names what is no longer checked; the first line for the owner says what a green CI run means; the undo is tried on the present head; K9 is dropped.

Changed: the Windows and macOS check cannot run, because the machine has no such target. A function goes only when no code of any system names it, and real CI on a pushed branch comes before the merge. The push needs the owner.

## Second review, 2026-12-25: the end of the acceptance journeys

The risks seat read the change of commit 58c2457f2. NO-GO until the first point was fixed. All five points are taken: rot-6 measures only the core journeys and rot-8 waits for it; the verify of rot-7 refuses a core file that still reads the acceptance folder; the verify of rot-8 refuses a removal with no commit and a dead pointer; the removal commit holds only the removal, and the forced edits are a second commit; the old option stays accepted, and rot-4 names the check that fails for each caught fault. Decision: go.

## Third review, 2026-12-25: the missing checks

The risks seat read rot-9 and rot-10. NO-GO until two points were fixed. All four are taken: the verify now asks for a README row for each fault and runs all core cases; the action names the way to show the red; a fault with no check is named to the owner through the README and delivery.md; the E05 contract cases need a red proof. Decision: go.
