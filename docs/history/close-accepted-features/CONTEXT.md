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
| D3 | A `sources`, `decisions` or evidence line that says what proved a change at that time stays as it is. Only text that a reader takes as true today changes. | A dated record is not a claim about today. |

## Read set

<!-- bee:no-read-set: documents only; the cell names them -->
