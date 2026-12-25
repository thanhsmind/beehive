# close-accepted-features — Context

**Feature slug:** close-accepted-features
**Date:** 2026-12-26
**Scope:** Small (documents and bee records only)
**Request:** sup-20261226-2d61. The owner wrote "Nghiệm thu". It answers the question of the project supervisor: "Bạn có nghiệm thu phần xoá test và `behavior-acceptance` để tôi giao leader đóng hai việc này không?"

## Feature Boundary

The two accepted features `remove-old-tests` and `behavior-acceptance` are closed. Live documents do not speak of a removed test as if it exists. No product code changes. No release and no tag.

## Locked Decisions

| ID | Decision | Rationale |
|----|----------|-----------|
| D1 | The acceptance covers `remove-old-tests` and `behavior-acceptance` only, and only their `uat` gate. | The words of the owner and the limit of the request. |
| D2 | Knowledge documents cite the D-numbers of the two `CONTEXT.md` files, not raw decision ids. | The close door asks for it, and a D-number has one home. |
| D3 | A `sources`, `decisions` or evidence line that says what proved a change at that time stays as it is. Only text that a reader takes as true today changes. | A dated record is not a claim about today. Exception: one word in the `decisions` line of `workflow-state/deferred-work-queue.md` and one path in the `sources` line of pattern `20260807` changed with the same meaning, because the close reads that word as a promise and a marker cannot stand inside the header of a file. |

## Read set

<!-- bee:no-read-set: documents only; the cell names them -->

## Check rounds

Round 1 of caf-2 refused the change. It found two wrong sentences and ten live places that still counted on a removed test. The repairs are in the commits "Correct the places that the checker found" and "Bound the claim about the corrected documents". All commits of caf-1 carry the trailer `cell: caf-1`; the base of the branch is `b77249fe2`.

Round 2 reads those two commits first. It checks that each new sentence is true, above all where it names a kept check (`rule_index_parity.rs`, `agents_block_render_parity.rs`, `principle_index_parity.rs`, core `K1-role-guards`), and that a test it calls removed was in the tree at `1352cf61a~1` or went with the Node runtime. Round 9 named one wrong sentence and nine leftovers, most of them in the description of a page. A scan then read each description and each overview link that speaks of a check. The commit "Correct the page descriptions that promise a check" repairs them, and round 10 reads that commit. The report of round 9 is `report-1.md` of job `job-1798239959567-133051-1`. Round 8 compared 8,690 removed function names with the live documents. It named two wrong sentences and five leftovers. The commit "Tell the two old phase checks apart" repairs them, together with the pattern pages, which the earlier scan did not read. Round 9 reads that commit. A stale sentence in other words can remain. The report of round 8 is `report-1.md` of job `job-1798239679306-125466-1`. Round 7 named one wrong date and eight leftovers. Most had one form: a Rust file that exists, given as the new home of an old Node test, with no test in it. A scan of that form read the areas, the specs and the product description, and a second scan compared each date with the commit that deleted the file. The commit "Correct each pointer to an old test file" repairs them, and round 8 reads that commit. The report of round 7 is `report-1.md` of job `job-1798239317374-85465-1`. Round 6 named one wrong sentence, seven leftovers and three uncertain lines. Two mechanical scans then compared each test file name and each test function name in the live documents with the tree. The commit "Correct the last lines that count on an old test" repairs them, and round 7 reads that commit. The report of round 6 is `report-1.md` of job `job-1798239027491-71225-1`. Round 5 searched each function name and file name that the removal took out and found no more of them. It named two wrong sentences, two rendered copies that did not follow their source, and one page about the old parity runs. The commit "Name the onboard check and the guard functions that exist" repairs them, and round 6 reads that commit. The report of round 5 is `report-1.md` of job `job-1798238837048-56974-1`. Round 4 named two wrong sentences and six more live places. A second scan then read each live claim of a check, a race, a control or a gate, in the documents, the skills and the drive map. The commit "Finish the list of proofs that are gone" repairs them, and round 5 reads that commit. The report of round 4 is `report-1.md` of job `job-1798238608088-42590-1`. Round 3 named one more wrong sentence and six live places that no earlier round had read. A wider scan then read each live sentence that counts on a test, and found about twenty more. The commit "Say which older proofs no longer run" repairs them, and round 4 reads that commit. The report of round 3 is `report-1.md` of job `job-1798238327202-29335-1`. Round 2 refused thirteen dates: those tests went with the Node runtime on 2026-08-02 or, for one, on 2026-07-27. It also found five more stale lines. The commit "Correct the dates of the older tests" repairs them, and round 3 reads that commit. The report of round 2 is `report-1.md` of job `job-1798237988106-12666-1`. The report of round 1 is `report-1.md` in the mailbox of job `job-1798237027795-8914-1`.
