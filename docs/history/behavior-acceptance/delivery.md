# Behavior acceptance: delivery

The contract and the locked decisions are in `CONTEXT.md` of this folder.

## Knowledge concepts changed

| Concept (under `docs/knowledge/`) | Why |
|---|---|
| `areas/workflow-state/verdict-protocol.md` | It now covers the planned request path: the three policy modes, plans and runs, the decision, the reason codes, the merge door and what none of this proves. |
| `areas/workflow-state/index.md` | Its line for the verdict concept names the acceptance runner, so a search for it lands there. |
| `areas/doctrine-layer/lane-and-working-discipline.md` | R43 gives the behavior-first rules one home, which every other surface points to. |
| `areas/doctrine-layer/per-task-route-tester-pairing-and-proof-floors.md` | With `acceptance.mode` on, the tester is the Verifier and works from the plan locked before the code; the deep run does not change. |
| `areas/verify-pipeline/ci-check-release-and-merge-gate.md` | CI clippy can be newer than the local one, so a local pass does not prove the CI job. |
