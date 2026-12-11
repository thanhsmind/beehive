# talos-guards — Plan

Playbook: skills/bee-planning/playbooks/feature/feature.md (situation feature.md)

Lane: high-risk. Class: feature. Decisions: CONTEXT.md D1–D14, D4a and D11a.

Risk flags: audit/security (a new install guard and a stricter model guard), external systems (OSV over HTTP), changes behavior an existing test asserts (the model guard allows a generic type with a model param today).

## Summary

Three guards from the talos study, built in parallel. First, `bee worktree merge` refuses when a path that a cap lists did not land on the branch and is not already on main. An `--allow-unlanded "<reason>"` flag is the escape. Second, a new Bash hook checks the packages that an install command names against OSV. It blocks a pinned version with known malware, warns on other advisories and on specs it cannot check, and never fails closed on the network. Around package-manager commands it also reports changes to git hooks, shell rc files, `authorized_keys` and Claude settings outside the repo. Third, the model guard refuses an Agent call that carries a bee role brief but did not come from `bee dispatch prepare`. This is a guard against misuse, not a security control. Each code cell has an independent tester cell. A writer cell syncs the knowledge store.

Why this size: three disjoint code areas, each with its own refusal surface. A wrong shape costs a false refusal at merge or on every install. The five-seat plan check found three blockers in the first draft (a refusal after the companion teardown, D1 breaking an existing report-only test, a deny on unpinned installs), and this plan carries their fixes.

## Load-bearing claims

Labels: `read` (the file at the anchor holds the bytes) or `ran` (the command printed them). No row is `guessed`.

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | A dirty feature worktree already refuses the merge, so D1–D4 add no dirt check | read | packages/bee-rs/crates/bee/src/verbs/worktree/phases.rs:561 | `"WORKTREE_MERGE_WORKTREE_DIRTY",` |
| 2 | The companion teardown is the first mutation, so the check must run before it | read | packages/bee-rs/crates/bee/src/verbs/worktree/phases.rs:683 | `let companion = teardown_companion_if_present(` |
| 3 | Cap commits are already read per feature | read | packages/bee-rs/crates/bee/src/verbs/cells/proof.rs:47 | `pub(crate) commits: Vec<(String, String)>,` |
| 4 | The branch's changed paths since the merge base have a helper | read | packages/bee-rs/crates/bee/src/verbs/worktree/merge.rs:252 | `pub(crate) fn branch_changed_files(main_root: &Path, branch: &str) -> Option<BTreeSet<String>> {` |
| 5 | A generic type with a model param and no marker is allowed today | read | packages/bee-rs/crates/bee/src/hooks/model_guard.rs:1453 | `return allow("model-param", None, model_param, subagent_type);` |
| 6 | Every Agent payload from prepare carries the marker header | read | packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs:3342 | `Value::String(format!("{marker_header}\n{prompt_body}")),` |
| 7 | Bee role briefs open with "You are a bee " | read | packages/bee/agents/bee-worker.md.tmpl:7 | `You are a bee execution worker. You run at the **generation** tier and execute exactly ONE cell` |
| 8 | Hooks are declared in one catalog that renders the manifests | read | packages/bee-rs/crates/bee/src/devtools/hook_manifests.rs:124 | `const CATALOG: &[Event] = &[` |
| 9 | Hook subcommands dispatch from one match | read | packages/bee-rs/crates/bee/src/hooks/mod.rs:389 | `"worker-guard" => worker_guard::run(&rest, &stdin_str),` |
| 10 | The workspace has no HTTP client crate, so D9 uses curl | ran | `rg -n 'ureq\|reqwest\|hyper\|curl' packages/bee-rs/crates/bee/Cargo.toml packages/bee-rs/Cargo.toml` | (no match) |

## Discovery

Two read-only gathers mapped the code (reports `.bee/mailbox/job-1796983287949-1590524-1/report-1.md` and `.bee/mailbox/job-1796984235344-1632335-1/report-1.md` in the main checkout). Finding: merge already refuses dirt and aborts on conflict, so only the cap-landing proof is missing. The model guard never reads the prompt. No hook inspects install commands. Planning added these reads to the CONTEXT read set: `verbs/worktree/phases.rs` (`stale_proof_cells`, `split_carried_proof`), `verbs/drivers/prepare.rs:3020-3050`, `hooks/write_guard/knowledge_first.rs:24` (the `.bee/cache/` convention).

## Approach

- Cap landing (D1–D4a): a pure classifier in `cap_landing.rs`. `merge_stage` computes the merge base and the branch patch ids once and shares them with `stale_proof_cells`, `split_carried_proof` and the classifier. The call sits after `split_carried_proof` and before `teardown_companion_if_present`. Only a D2 "not carried" path refuses; D1 classifies and exempts work already on main.
- Supply chain (D5–D11a): `hooks/supply_chain/` with a pure parser, an OSV client behind a trait (curl in production, fixed JSON in tests), the verdict and cache in `mod.rs`, and the persistence audit in `persist.rs`. The base-URL env override `BEE_SUPPLY_CHAIN_OSV_BASE` is the test seam. Catalog and manifest wiring is its own cell. This repo's `.claude/settings.json` is rewired after the merge, because an older installed binary fails on an unknown hook name.
- Model guard (D12–D14): one check at the top of `evaluate_claude_model`, before the model-param branches, behind `guards.role_brief_guard`.

Rejected: a new HTTP crate (a build dependency for one call). A content-hash match against the dispatch log (the leader appends its task to the preamble, so the hash never matches). D1 as its own refusal (it breaks `a_stored_patch_id_missing_from_the_branch_reads_stale`, where a rebase changed the patch id and the work is still on the branch). A snapshot on every Bash call (cost and noise on routine commands).

Risk map:
| Component | Level | Lands in | Proof needed |
|---|---|---|---|
| Cap landing false refusal on a legit merge | MEDIUM | tg-1, tg-2 | the existing merge tests stay green; rows for work on main, bookkeeping roots and a companion worktree |
| Install hook latency or a network hang | MEDIUM | tg-5, tg-6 | a closed-port row: allowed within 5 s; skipped verification cached 10 min |
| Model guard denies a prepare payload | HIGH | tg-3, tg-4 | row (g): real `prepare_dispatch_with_role` payloads with an appended task are never denied |
| An older binary fails on the new hook name | MEDIUM | tg-11, delivery | the repo's own settings are not rewired before the binary reinstall |

Waves: wave 1 runs tg-1, tg-3 and tg-5 in parallel (disjoint files). Wave 2 runs tg-2, tg-4, tg-6 and tg-9 (tg-6 and tg-9 share no file: tg-6 owns `tests.rs`, `parse.rs` and `osv.rs`, tg-9 owns `persist.rs` and `mod.rs`). Wave 3 runs tg-10 and tg-11 (tg-11 needs the hook complete and the `role_brief_guard` key from tg-3). Then tg-12, then tg-7 and tg-8.

## Cells

```json
[
  {
    "id": "tg-1",
    "title": "Refuse a worktree merge when a path a cap lists did not land on the branch",
    "feature": "talos-guards",
    "lane": "high-risk",
    "role": "code",
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/worktree/phases.rs",
      "packages/bee-rs/crates/bee/src/verbs/worktree/merge.rs",
      "packages/bee-rs/crates/bee/src/verbs/worktree/cap_landing.rs",
      "packages/bee-rs/crates/bee/src/verbs/worktree/mod.rs",
      "packages/bee-rs/crates/bee/src/verbs/worktree/handlers.rs",
      "packages/bee-rs/crates/bee/src/verbs/worktree/tests.rs",
      "packages/bee-rs/crates/bee/src/catalog.rs",
      "packages/bee-rs/crates/bee/src/generated/registry_payload.json"
    ],
    "read_first": [
      "docs/history/talos-guards/CONTEXT.md",
      "docs/history/talos-guards/plan.md",
      "packages/bee-rs/crates/bee/src/verbs/worktree/phases.rs",
      "packages/bee-rs/crates/bee/src/verbs/cells/proof.rs",
      "packages/bee-rs/crates/bee/src/verbs/worktree/merge.rs"
    ],
    "decisions": [
      "D1",
      "D2",
      "D3",
      "D4",
      "D4a"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Implement CONTEXT D1-D4a. Add verbs/worktree/cap_landing.rs with a pure classifier: inputs are the feature's capped cells (id, recorded commit, recorded patch_id, trace.files_changed) plus lookups passed in (a small trait or closures, no git inside the module): commit ancestry against main HEAD and against the branch (yes/no/unknown), the branch patch ids since the merge base, the branch changed-path set (branch_changed_files), the blob of a path at a ref (Some/None/unknown), and the bookkeeping roots (main_bookkeeping_roots in merge.rs). Output: failures (cell id plus each path not carried) and warnings (cell id plus reason). Rules: D1 classifies each commit (on main / on the branch / landed nowhere); a cell whose commit is on main is exempt from D2; landed nowhere only adds a warning. D2: normalise a leading ./; skip paths under the bookkeeping roots; a path that is absolute, a directory or a glob gives a warning; otherwise a path is carried when the branch changed it, or its tip blob equals the main HEAD blob, or it is absent at both; else it is a failure. D3: unknown never refuses. In merge_stage (phases.rs) compute the merge base and the branch patch ids ONCE, pass them to stale_proof_cells/split_carried_proof and to the classifier, and call the classifier directly after the split_carried_proof call (near phases.rs:670-673), before teardown_companion_if_present (phases.rs:683). On failures refuse with code WORKTREE_MERGE_CAP_NOT_LANDED naming every failing cell and path in one message, with the D4 remedy: `bee cells reopen <id>`, claim the cell, commit the missing work on the branch, cap it again, or rerun with --allow-unlanded \"<reason>\". Add the flag --allow-unlanded <reason> to `bee worktree merge` the same way --skip-uat is declared (catalog.rs, handlers.rs, generated/registry_payload.json via the generator that owns it); with it, failures become warnings and an audit row records the reason (D4a). Print warnings on stderr and continue. Edit only existing tests in tests.rs that this change forces; the tester tg-2 adds the new tests. No code comments. One commit with the cell id as the last-line trailer.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- worktree::",
    "must_haves": {
      "why": "talos lost 3 of 4 parts of one dispatch while every signal read green; bee never proves that the paths a cap lists are on the branch that merges.",
      "out_of_scope": [
        "A new Stop gate",
        "worktree prune",
        "changing the proof-stale advisory, which stays report-only"
      ],
      "truths": [
        "A merge whose capped cell (commit not on main) lists a path the branch did not change and whose tip blob differs from main HEAD refuses with WORKTREE_MERGE_CAP_NOT_LANDED before the companion teardown",
        "A cell whose commit is an ancestor of main HEAD is never refused",
        "Paths under the main bookkeeping roots are never checked",
        "A commit that landed nowhere only warns",
        "--allow-unlanded turns the refusal into warnings and writes an audit row",
        "Every existing worktree merge test stays green, including a_stored_patch_id_missing_from_the_branch_reads_stale"
      ],
      "artifacts": [
        {
          "path": "packages/bee-rs/crates/bee/src/verbs/worktree/cap_landing.rs",
          "substantive": "the pure classifier, no git calls inside it"
        }
      ],
      "key_links": [
        "merge_stage calls the classifier after split_carried_proof and before teardown_companion_if_present",
        "merge base and branch patch ids are computed once and shared"
      ],
      "prohibitions": [
        "No code comments",
        "No mutation before the refusal",
        "No second merge-base computation"
      ]
    }
  },
  {
    "id": "tg-2",
    "title": "Test the cap-landing merge refusal, its exemptions and its escape flag",
    "feature": "talos-guards",
    "lane": "high-risk",
    "role": "test",
    "deps": [
      "tg-1"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/worktree/tests.rs",
      "packages/bee-rs/crates/bee/src/verbs/worktree/cap_landing.rs"
    ],
    "read_first": [
      "docs/history/talos-guards/CONTEXT.md",
      "docs/history/talos-guards/plan.md",
      "packages/bee-rs/crates/bee/src/verbs/worktree/cap_landing.rs",
      "packages/bee-rs/crates/bee/src/verbs/worktree/tests.rs"
    ],
    "decisions": [
      "D1",
      "D2",
      "D3",
      "D4",
      "D4a"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Judge existing coverage first: cite the tests in verbs/worktree/tests.rs that already pin a capped-cell merge, including a_stored_patch_id_missing_from_the_branch_reads_stale. Add only the gap, red-first where cheap. Unit tests in an inline test module of cap_landing.rs over the pure classifier: commit on main -> cell exempt; commit on branch and path changed -> carried; landed nowhere and all paths carried -> warning only; path unchanged on the branch but tip blob equals main HEAD blob -> carried; absent at tip and HEAD -> carried; unchanged and blobs differ -> failure; ./ prefix normalised; a path under docs/knowledge/ or .bee/ -> skipped; a directory or glob entry -> warning; unknown ancestry -> warning only. Integration tests in tests.rs with the existing fixture (main_repo, create_feature_worktree, write_capped_cell, merge_feature_worktree): (a) refused with WORKTREE_MERGE_CAP_NOT_LANDED naming the cell and path, and main HEAD equal to its value after the bookkeeping step, no MERGE_HEAD; (b) the same on a companion worktree: refused and the companion end command NOT run; (c) the same with --allow-unlanded: merges, warning printed, audit row written; (d) a correct cap merges; (e) a cell whose commit was made on main is not refused. No code comments. One commit with the cell id as the last-line trailer.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- worktree::",
    "must_haves": {
      "why": "A wrong refusal at merge blocks every feature; the classifier's edges, the zero-mutation promise and the escape hatch need their own proof.",
      "out_of_scope": [
        "Changing tg-1's production code beyond a fix that a new test proves is needed"
      ],
      "truths": [
        "Each D1-D3 edge has a unit test",
        "Integration rows (a) to (e) exist and pass",
        "Row (b) proves the companion is not torn down on refusal"
      ],
      "artifacts": [
        {
          "path": "packages/bee-rs/crates/bee/src/verbs/worktree/tests.rs",
          "substantive": "the integration rows"
        }
      ],
      "key_links": [
        "tests call merge_feature_worktree, the real merge entry"
      ],
      "prohibitions": [
        "No code comments",
        "No test that only re-asserts the implementation's structure"
      ]
    }
  },
  {
    "id": "tg-3",
    "title": "Deny an Agent call that carries a bee role brief without the prepare marker",
    "feature": "talos-guards",
    "lane": "high-risk",
    "role": "code",
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/model_guard.rs"
    ],
    "read_first": [
      "docs/history/talos-guards/CONTEXT.md",
      "docs/history/talos-guards/plan.md",
      "packages/bee-rs/crates/bee/src/hooks/model_guard.rs",
      "packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs"
    ],
    "decisions": [
      "D12",
      "D13",
      "D14"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Implement CONTEXT D12-D14 in hooks/model_guard.rs. Before the model-param branches of evaluate_claude_model (branch (2) near line 1449 must no longer allow this case), add a check: when guards.role_brief_guard is not \"off\" (read it the way this file already reads .bee/config.json), and the Agent tool_input prompt holds a line that, after trimming leading whitespace, starts with `You are a bee ` followed by one of forager, scout, guard, elder, comb, execution, peer, and parse_claude_anchored_markers finds no [bee-tier: ...] marker in description or prompt, return deny with the transport tag `role-brief-without-prepare`. It applies to every subagent_type and with or without a model param. The reason names the cause and the remedy: run `bee dispatch prepare` and run the exact tool and payload it returns. Leave every other branch unchanged. Edit only existing tests this change forces; the tester tg-4 adds the new tests. No code comments. One commit with the cell id as the last-line trailer.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- model_guard drivers::",
    "must_haves": {
      "why": "A bee role brief pasted into a hand-picked general-purpose call with a model param passes today, so the rule 'dispatch only what prepare returns' has no teeth.",
      "out_of_scope": [
        "The codex spawn path",
        "prepare.rs",
        "a per-dispatch nonce"
      ],
      "truths": [
        "A general-purpose Agent call with a model param, a 'You are a bee forager' line and no marker is denied with transport role-brief-without-prepare",
        "The same brief with an anchored [bee-tier: ...] marker is decided by the existing branches, as before",
        "A call with no bee role line is decided by the existing branches, as before",
        "guards.role_brief_guard=off disables the check",
        "The existing drivers:: tests that feed prepare payloads through model_guard::run stay green"
      ],
      "artifacts": [
        {
          "path": "packages/bee-rs/crates/bee/src/hooks/model_guard.rs",
          "substantive": "the role-brief check and its deny reason"
        }
      ],
      "key_links": [
        "the check runs inside evaluate_claude_model before branch (2)"
      ],
      "prohibitions": [
        "No code comments",
        "No change to how a marked dispatch is repaired or allowed"
      ]
    }
  },
  {
    "id": "tg-4",
    "title": "Test the role-brief deny and that prepare's own payloads still pass",
    "feature": "talos-guards",
    "lane": "high-risk",
    "role": "test",
    "deps": [
      "tg-3"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/model_guard.rs",
      "packages/bee-rs/crates/bee/src/verbs/drivers/tests.rs"
    ],
    "read_first": [
      "docs/history/talos-guards/CONTEXT.md",
      "docs/history/talos-guards/plan.md",
      "packages/bee-rs/crates/bee/src/hooks/model_guard.rs",
      "packages/bee-rs/crates/bee/src/verbs/drivers/tests.rs",
      "packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs"
    ],
    "decisions": [
      "D12",
      "D13",
      "D14"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Judge existing coverage first and cite it: model_guard.rs's test module and the verbs/drivers/tests.rs tests that feed prepare_dispatch_with_role payloads through model_guard::run (near tests.rs:1430 and :13035). Add only the gap, red-first against the parent of tg-3's commit where cheap: (a) general-purpose + model param + first line `You are a bee forager worker: ...` + no marker -> deny, transport role-brief-without-prepare, reason names bee dispatch prepare; (b) subagent_type omitted, no model -> the new deny, not bare-denied; (c) subagent_type bee-worker with the brief and no marker -> deny; (d) the brief with an anchored `[bee-tier: generation]` header -> not the new deny; (e) the phrase mid-line, and `You are a bee biology tutor` -> not the new deny; (f) guards.role_brief_guard=off -> not the new deny; (g) in verbs/drivers/tests.rs: for each kind cell, gather, reviewer, advisor and for a role with no rendered agent (general-purpose payload), build the real payload with prepare_dispatch_with_role, append a task paragraph to its prompt as a leader does, and feed it through model_guard::run -> never the new deny. No code comments. One commit with the cell id as the last-line trailer.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- model_guard drivers::",
    "must_haves": {
      "why": "The HIGH risk row: a guard that denies prepare's own payload stops every dispatch in every bee project.",
      "out_of_scope": [
        "Changing tg-3's production code beyond a fix that a new test proves is needed"
      ],
      "truths": [
        "Rows (a) to (g) exist and pass",
        "Row (g) uses the real prepare_dispatch_with_role, not a hand-built copy"
      ],
      "artifacts": [
        {
          "path": "packages/bee-rs/crates/bee/src/verbs/drivers/tests.rs",
          "substantive": "the prepare-to-guard rows"
        }
      ],
      "key_links": [
        "row (g) feeds real prepare payloads through model_guard::run"
      ],
      "prohibitions": [
        "No code comments"
      ]
    }
  },
  {
    "id": "tg-5",
    "title": "Add the supply-chain hook core: install parser, OSV check, cache and the PreToolUse verdict",
    "feature": "talos-guards",
    "lane": "high-risk",
    "role": "code",
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/supply_chain/mod.rs",
      "packages/bee-rs/crates/bee/src/hooks/supply_chain/parse.rs",
      "packages/bee-rs/crates/bee/src/hooks/supply_chain/osv.rs",
      "packages/bee-rs/crates/bee/src/hooks/mod.rs",
      "packages/bee-rs/crates/bee/src/hooks/supply_chain/tests.rs"
    ],
    "read_first": [
      "docs/history/talos-guards/CONTEXT.md",
      "docs/history/talos-guards/plan.md",
      "packages/bee-rs/crates/bee/src/hooks/mod.rs",
      "packages/bee-rs/crates/bee/src/hooks/worker_guard.rs",
      "packages/bee-rs/crates/bee/src/hooks/write_guard/knowledge_first.rs"
    ],
    "decisions": [
      "D5",
      "D6",
      "D7",
      "D8",
      "D9",
      "D10",
      "D11a"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Implement CONTEXT D5-D10 and the config half of D11a as a new hook module hooks/supply_chain/ (mod.rs, parse.rs, osv.rs). Wire `bee hook supply-chain` in hooks/mod.rs (HOOK_NAMES and the match arm) and make sure it is NOT in the herded short-circuit set (marker_short_circuits), so it runs in herded workers too (D5). parse.rs: a pure parser from a Bash command string to install specs {ecosystem, name, version: Option, kind: registry|git|url|path} plus a flag `private_index` when the command carries --registry, --index-url, --extra-index-url or -i; cover exactly the managers in D6; split on &&, ||, ;, | and newlines; skip flags; a bare install yields a package-manager command with no spec. osv.rs: a client trait; the real client POSTs the querybatch JSON to `${BEE_SUPPLY_CHAIN_OSV_BASE:-https://api.osv.dev}/v1/querybatch` by running `curl -sS --max-time 4 -H 'Content-Type: application/json' --data-binary @-`; any failure returns None (D9). OSV ecosystems: npm, PyPI, crates.io, Go, RubyGems. mod.rs: read hook_event_name; on PreToolUse Bash: skip entirely when guards.supply_chain is \"off\"; skip specs listed in guards.supply_chain_allow (`<ecosystem>:<name>`); private index -> no query, warning (D8); git/url/path -> warning (D8); pinned spec with a MAL- id -> deny with the D7 reason and remedy; unpinned spec with a MAL- id -> allow with a warning; other ids -> allow with the ids in additionalContext; client None -> allow with one 'verification skipped' warning. Cache .bee/cache/supply-chain-osv.json keyed ecosystem:name@version (or @latest): 24 h for verdicts, 10 min for a skipped verification (D10); write by temp file and rename. On PostToolUse return no opinion for now (tg-9 adds the audit). Every internal error fails open. Do not register the hook in the catalog or any manifest; tg-11 does that. Declare `#[cfg(test)] mod tests;` in mod.rs with hooks/supply_chain/tests.rs, and add only the minimal tests this cell's code needs to compile-check one happy path; the tester tg-6 adds coverage. No code comments. One commit with the cell id as the last-line trailer.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- supply_chain hooks::tests",
    "must_haves": {
      "why": "bee has no check on package installs; talos blocks known malware before it installs.",
      "out_of_scope": [
        "deps.dev recency checks",
        "typosquat and postinstall scans",
        "catalog and manifest wiring (tg-11)",
        "the persistence audit (tg-9)"
      ],
      "truths": [
        "`bee hook supply-chain` with a PreToolUse Bash `npm install left-pad@1.3.0` and an OSV answer holding a MAL- id for it returns a deny naming the package, version, ids and remedy",
        "An unpinned spec with a MAL- id is allowed with a warning",
        "Any network failure allows the command with a 'verification skipped' warning",
        "guards.supply_chain=off returns no opinion; an allow-listed package is not queried",
        "The hook is not short-circuited for herded workers"
      ],
      "artifacts": [
        {
          "path": "packages/bee-rs/crates/bee/src/hooks/supply_chain/parse.rs",
          "substantive": "the pure install-spec parser"
        },
        {
          "path": "packages/bee-rs/crates/bee/src/hooks/supply_chain/osv.rs",
          "substantive": "the OSV client trait and the curl client"
        }
      ],
      "key_links": [
        "hooks/mod.rs dispatches supply-chain"
      ],
      "prohibitions": [
        "No code comments",
        "No new crate dependency",
        "No live network call in tests"
      ]
    }
  },
  {
    "id": "tg-6",
    "title": "Test the install parser, OSV verdicts and cache of the supply-chain hook",
    "feature": "talos-guards",
    "lane": "high-risk",
    "role": "test",
    "deps": [
      "tg-5"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/supply_chain/parse.rs",
      "packages/bee-rs/crates/bee/src/hooks/supply_chain/osv.rs",
      "packages/bee-rs/crates/bee/src/hooks/supply_chain/tests.rs"
    ],
    "read_first": [
      "docs/history/talos-guards/CONTEXT.md",
      "docs/history/talos-guards/plan.md",
      "packages/bee-rs/crates/bee/src/hooks/supply_chain/mod.rs",
      "packages/bee-rs/crates/bee/src/hooks/supply_chain/parse.rs",
      "packages/bee-rs/crates/bee/src/hooks/supply_chain/osv.rs"
    ],
    "decisions": [
      "D5",
      "D6",
      "D7",
      "D8",
      "D9",
      "D10",
      "D11a"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Judge tg-5's own tests first and cite them. Add the gap in hooks/supply_chain/tests.rs: parser rows for every manager in D6 (pinned and unpinned, @scope/pkg@1.2.3, pip name==1.0, cargo add name@1, go get mod@v1, chained commands, a bare `npm install` -> package-manager command with no spec, flags skipped, git/url/path classified, --registry and --index-url set private_index). Verdict rows through the client trait with fixed OSV JSON: pinned + MAL- -> deny with reason and remedy; unpinned + MAL- -> allow with warning; GHSA/CVE only -> allow with ids in additionalContext; client None -> allow with 'verification skipped'; private index -> no client call; allow-listed package -> no client call. Cache rows: a fresh verdict skips the client; a verdict older than 24 h calls it again; a skipped verification is reused within 10 min and not after. Config row: guards.supply_chain=off -> no opinion. Herded row: with the herding worker marker set, `supply-chain` is not short-circuited. One end-to-end row through the hook's run entry with a real stdin JSON and BEE_SUPPLY_CHAIN_OSV_BASE pointed at a closed local port -> allowed within 5 s with the skipped warning. No code comments. One commit with the cell id as the last-line trailer.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- supply_chain hooks::tests",
    "must_haves": {
      "why": "An install guard that is wrong either blocks a safe install or lets malware through; each D6-D10 edge needs a test.",
      "out_of_scope": [
        "Live calls to api.osv.dev in tests",
        "the persistence audit"
      ],
      "truths": [
        "Every manager in D6 has a parser row",
        "Pinned MAL- deny, unpinned MAL- warn, other-advisory warn, network-fail allow and both cache TTLs each have a row",
        "The end-to-end row runs the real hook entry"
      ],
      "artifacts": [
        {
          "path": "packages/bee-rs/crates/bee/src/hooks/supply_chain/tests.rs",
          "substantive": "the test module"
        }
      ],
      "key_links": [
        "the end-to-end row calls the real hook entry"
      ],
      "prohibitions": [
        "No code comments",
        "No network call in a test except to a closed local port"
      ]
    }
  },
  {
    "id": "tg-9",
    "title": "Add the persistence audit around package-manager Bash commands",
    "feature": "talos-guards",
    "lane": "high-risk",
    "role": "code",
    "deps": [
      "tg-5"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/supply_chain/mod.rs",
      "packages/bee-rs/crates/bee/src/hooks/supply_chain/persist.rs"
    ],
    "read_first": [
      "docs/history/talos-guards/CONTEXT.md",
      "docs/history/talos-guards/plan.md",
      "packages/bee-rs/crates/bee/src/hooks/supply_chain/mod.rs",
      "packages/bee-rs/crates/bee/src/hooks/supply_chain/parse.rs"
    ],
    "decisions": [
      "D11"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Implement CONTEXT D11 in a new hooks/supply_chain/persist.rs and wire it from mod.rs. Only when parse.rs finds a package-manager command (a bare install included): on PreToolUse, hash the watch list and write .bee/cache/supply-chain-snapshot-<tool_use_id>.json by temp file and rename; on PostToolUse, read that snapshot, compare, report changed/new/removed files in additionalContext as information (\"changed during this command\"), and remove the snapshot. Never deny. No snapshot -> say nothing. Watch list exactly per D11: the git hooks directory resolved with `git rev-parse --git-common-dir` (plus /hooks), or core.hooksPath when set, so it works in a linked worktree where .git is a file; <repo>/.claude/settings.local.json; and in $HOME: .bashrc, .zshrc, .profile, .bash_profile, .zprofile, .ssh/authorized_keys, .claude/settings.json. Missing files are recorded as absent. guards.supply_chain=off disables this too. Fail open on every error. Add only minimal tests for one happy path, inline in persist.rs; the tester tg-10 adds coverage. No code comments. One commit with the cell id as the last-line trailer.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- supply_chain",
    "must_haves": {
      "why": "An install can plant a git hook, a shell rc line or an authorized key that outlives the session; nothing in bee reports it.",
      "out_of_scope": [
        "Repo-tracked files (git diff shows them)",
        "blocking the command",
        "non-package-manager commands"
      ],
      "truths": [
        "A file in the git hooks directory changed during a package-manager Bash command is reported on PostToolUse",
        "A non-package-manager command takes no snapshot",
        "The snapshot file is removed at PostToolUse",
        "The hooks directory resolves in a linked worktree"
      ],
      "artifacts": [
        {
          "path": "packages/bee-rs/crates/bee/src/hooks/supply_chain/persist.rs",
          "substantive": "snapshot, compare, report"
        }
      ],
      "key_links": [
        "mod.rs calls persist on PreToolUse and PostToolUse for package-manager commands only"
      ],
      "prohibitions": [
        "No code comments",
        "Never deny"
      ]
    }
  },
  {
    "id": "tg-10",
    "title": "Test the persistence audit in a linked worktree with a temp HOME",
    "feature": "talos-guards",
    "lane": "high-risk",
    "role": "test",
    "deps": [
      "tg-9",
      "tg-6"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/supply_chain/tests.rs",
      "packages/bee-rs/crates/bee/src/hooks/supply_chain/persist.rs"
    ],
    "read_first": [
      "docs/history/talos-guards/CONTEXT.md",
      "docs/history/talos-guards/plan.md",
      "packages/bee-rs/crates/bee/src/hooks/supply_chain/persist.rs",
      "packages/bee-rs/crates/bee/src/hooks/supply_chain/mod.rs"
    ],
    "decisions": [
      "D11"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Judge tg-9's own tests first and cite them. Add the gap in hooks/supply_chain/tests.rs with a temp repo, a linked worktree of it, and a temp HOME: (a) a package-manager command in the linked worktree, a file written into the common git hooks directory between Pre and Post -> reported; (b) core.hooksPath set to a custom dir, a file written there -> reported; (c) ~/.ssh/authorized_keys appended -> reported; (d) no change -> silent; (e) PostToolUse with no snapshot -> silent; (f) a non-package-manager command (`ls`) -> no snapshot file written; (g) after PostToolUse the snapshot file is gone; (h) two tool_use_ids in flight do not read each other's snapshot. No code comments. One commit with the cell id as the last-line trailer.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- supply_chain",
    "must_haves": {
      "why": "A persistence audit that misses worktrees or blames the wrong command is noise; each D11 edge needs a test.",
      "out_of_scope": [
        "Changing tg-9's production code beyond a fix that a new test proves is needed"
      ],
      "truths": [
        "Rows (a) to (h) exist and pass"
      ],
      "artifacts": [
        {
          "path": "packages/bee-rs/crates/bee/src/hooks/supply_chain/tests.rs",
          "substantive": "the persistence rows"
        }
      ],
      "key_links": [
        "rows run through the hook entry with real stdin JSON"
      ],
      "prohibitions": [
        "No code comments",
        "No write outside temp dirs"
      ]
    }
  },
  {
    "id": "tg-11",
    "title": "Register the supply-chain hook in the catalog, render the manifests and document its config",
    "feature": "talos-guards",
    "lane": "high-risk",
    "role": "code",
    "deps": [
      "tg-9",
      "tg-3"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/devtools/hook_manifests.rs",
      "packages/bee-rs/crates/bee/src/onboard/templates.rs",
      "packages/bee-rs/crates/bee/src/devtools/plugin_distribution.rs",
      "packages/bee/hooks/claude-hooks.json",
      "packages/bee/hooks/hooks.json",
      ".codex/hooks.json",
      "docs/config-reference.md",
      ".bee/release-manifest.json"
    ],
    "read_first": [
      "docs/history/talos-guards/CONTEXT.md",
      "docs/history/talos-guards/plan.md",
      "packages/bee-rs/crates/bee/src/devtools/hook_manifests.rs",
      "packages/bee-rs/crates/bee/src/onboard/hooks_wiring.rs",
      "packages/bee-rs/crates/bee/src/onboard/templates.rs",
      "packages/bee-rs/crates/bee/src/devtools/plugin_distribution.rs",
      "docs/config-reference.md"
    ],
    "decisions": [
      "D5",
      "D11a",
      "D14"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Register `supply-chain` in CATALOG (devtools/hook_manifests.rs) for PreToolUse and PostToolUse with matcher Bash, for every runtime the catalog renders that supports those events, as a command-only hook like worker-guard (no .mjs shim) unless the catalog requires a script entry; then decide from the code whether onboard/templates.rs HOOK_FILENAMES and devtools/plugin_distribution.rs BEE_HOOK_HANDLERS must list it, and update them only if so. Update the approved (event, matcher, hook) triple list in hook_manifests.rs. Regen steps, inline: run `.bee/bin/bee dev render-hook-manifests --write`; run `.bee/bin/bee dev regen`; then restore the hub-served skills tree with `git restore .claude/skills && git clean -fd .claude/skills` before the commit; run `.bee/bin/bee dev release-manifest --check` and, only when it reports drift, `.bee/bin/bee dev release-manifest --write`. Do NOT edit this repo's .claude/settings.json: an installed binary older than this change exits with failure on an unknown hook name, so the repo's own settings are rewired after the merge and binary reinstall. Document in docs/config-reference.md: guards.supply_chain (\"off\" disables; default on; the hook sends package names and versions to api.osv.dev), guards.supply_chain_allow (list of <ecosystem>:<name>), and guards.role_brief_guard (\"off\" disables the model guard's role-brief check). No code comments. One commit with the cell id as the last-line trailer.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- hook_manifests onboard:: plugin_distribution && .bee/bin/bee dev release-manifest --check && .bee/bin/bee dev render-hook-manifests --check",
    "must_haves": {
      "why": "A hook that is not registered never runs; talos shipped hook files that nothing invoked.",
      "out_of_scope": [
        "this repo's .claude/settings.json",
        "hook behavior (tg-5, tg-9)"
      ],
      "truths": [
        "The rendered claude and codex manifests carry supply-chain for PreToolUse and PostToolUse Bash",
        "render-hook-manifests --check and release-manifest --check are green",
        "docs/config-reference.md documents the three keys and the outbound call"
      ],
      "artifacts": [
        {
          "path": "packages/bee/hooks/claude-hooks.json",
          "substantive": "rendered entry for supply-chain"
        }
      ],
      "key_links": [
        "CATALOG entry renders into every projection"
      ],
      "prohibitions": [
        "No code comments",
        "No hand edit of a generated manifest"
      ]
    },
    "regen_obligation_ack": "wave-barrier"
  },
  {
    "id": "tg-12",
    "title": "Test that every rendered manifest runs the supply-chain hook and that the rendered command reaches it",
    "feature": "talos-guards",
    "lane": "high-risk",
    "role": "test",
    "deps": [
      "tg-11"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/devtools/hook_manifests.rs"
    ],
    "read_first": [
      "docs/history/talos-guards/CONTEXT.md",
      "docs/history/talos-guards/plan.md",
      "packages/bee-rs/crates/bee/src/devtools/hook_manifests.rs",
      "packages/bee/hooks/claude-hooks.json"
    ],
    "decisions": [
      "D5",
      "D11a"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Judge existing hook_manifests tests first and cite them. Add only the gap in hook_manifests.rs's test module: (a) each rendered projection holds a supply-chain entry for PreToolUse and PostToolUse with matcher Bash; (b) the command string in the rendered claude entry, run with a PreToolUse Bash stdin JSON for `ls`, exits 0 with no deny (proves the rendered command reaches a real hook name in this build); (c) the approved triple list includes the new triples. No code comments. One commit with the cell id as the last-line trailer.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- hook_manifests",
    "must_haves": {
      "why": "A hook file on disk is not evidence that it runs; the rendered manifests must invoke it.",
      "out_of_scope": [
        "Changing tg-11's production code beyond a fix that a new test proves is needed"
      ],
      "truths": [
        "Rows (a) to (c) exist and pass"
      ],
      "artifacts": [
        {
          "path": "packages/bee-rs/crates/bee/src/devtools/hook_manifests.rs",
          "substantive": "the new test rows"
        }
      ],
      "key_links": [
        "row (b) runs the rendered command"
      ],
      "prohibitions": [
        "No code comments"
      ]
    }
  },
  {
    "id": "tg-7",
    "title": "Consolidate this feature's knowledge and write its delivery",
    "feature": "talos-guards",
    "lane": "high-risk",
    "role": "writer",
    "deps": [
      "tg-1",
      "tg-2",
      "tg-3",
      "tg-4",
      "tg-5",
      "tg-6",
      "tg-9",
      "tg-10",
      "tg-11",
      "tg-12"
    ],
    "files": [
      "docs/knowledge/**",
      "docs/history/talos-guards/delivery.md"
    ],
    "read_first": [
      "docs/history/talos-guards/CONTEXT.md",
      "docs/history/talos-guards/plan.md"
    ],
    "decisions": [
      "D1",
      "D2",
      "D3",
      "D4",
      "D4a",
      "D5",
      "D6",
      "D7",
      "D8",
      "D9",
      "D10",
      "D11",
      "D11a",
      "D12",
      "D13",
      "D14"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Run the writer consolidation step on this feature: run `.bee/bin/bee knowledge consolidate --feature talos-guards`. Sync docs/knowledge/areas/worktree-parallelism/returning-and-the-merge-gate.md (the cap-landing refusal and --allow-unlanded), docs/knowledge/areas/hook-runtime/ (a concept for the supply-chain hook: what it checks, the outbound call, fail-open, the persistence audit; and the catalog concept's hook list), and docs/knowledge/areas/doctrine-layer/delegation-threshold.md (the role-brief deny, stated as a misuse guard and not a security control). Dedupe and trim, anchor each concept to the code it describes, never restate code, and write docs/history/talos-guards/delivery.md: the concepts changed and why (one line each), the verdicts on talos ideas 2, 4 and 6 from CONTEXT.md, and the post-merge step (reinstall .bee/bin/bee, then rewire this repo's hooks). Write in ASD-STE100. Run `.bee/bin/bee knowledge check` green. One commit.",
    "verify": ".bee/bin/bee knowledge check",
    "must_haves": {
      "why": "docs/knowledge is the state layer; a concept that lags the code misleads the next reader.",
      "out_of_scope": [
        "code",
        "skills/"
      ],
      "truths": [
        "area concepts describe the three guards, anchored to code",
        "docs/history/talos-guards/delivery.md lists every concept the feature changed"
      ],
      "artifacts": [
        {
          "path": "docs/history/talos-guards/delivery.md",
          "substantive": "the feature's delivery record"
        }
      ],
      "key_links": [
        "the delivery lands in the same merge as the code"
      ],
      "prohibitions": [
        "No restating of code in area concepts",
        "No code comments"
      ]
    }
  },
  {
    "id": "tg-8",
    "title": "Check the knowledge sync for parity with the code and live pointers",
    "feature": "talos-guards",
    "lane": "high-risk",
    "role": "test",
    "deps": [
      "tg-7"
    ],
    "files": [
      "docs/knowledge/**",
      "docs/history/talos-guards/delivery.md"
    ],
    "read_first": [
      "docs/history/talos-guards/CONTEXT.md",
      "docs/history/talos-guards/plan.md",
      "docs/history/talos-guards/delivery.md"
    ],
    "decisions": [
      "D1",
      "D4",
      "D7",
      "D11",
      "D12"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Check tg-7's knowledge sync against the code, read-only first: for each concept that delivery.md names, open every code anchor it cites and confirm the file and symbol exist and the concept states the behavior the code has (WORKTREE_MERGE_CAP_NOT_LANDED and --allow-unlanded, the supply-chain hook and its pinned MAL- deny, the persistence audit, the transport role-brief-without-prepare). Fix only a wrong anchor or a wrong statement, in docs only. Run `.bee/bin/bee knowledge check` green. One commit if anything changed; otherwise cap with no commit and say so.",
    "verify": ".bee/bin/bee knowledge check",
    "must_haves": {
      "why": "A docs cell does not certify itself; a concept that names a symbol the code does not have misleads the next reader.",
      "out_of_scope": [
        "code"
      ],
      "truths": [
        "Every code anchor the changed concepts cite resolves",
        "bee knowledge check is green"
      ],
      "artifacts": [
        {
          "path": "docs/history/talos-guards/delivery.md",
          "substantive": "the delivery record, checked"
        }
      ],
      "key_links": [
        "concept anchors point at the code tg-1, tg-3, tg-5, tg-9 and tg-11 wrote"
      ],
      "prohibitions": [
        "No code edits",
        "No code comments"
      ]
    }
  },
  {
    "id": "tg-13",
    "title": "Name the supply-chain hook in the three-belt parity test as a Claude-and-Codex-only blocking rule",
    "feature": "talos-guards",
    "lane": "high-risk",
    "role": "test",
    "files": [
      "packages/bee-rs/crates/bee/tests/opencode_plugin_contracts.rs"
    ],
    "read_first": [
      "docs/history/talos-guards/CONTEXT.md",
      "docs/history/talos-guards/plan.md",
      "packages/bee-rs/crates/bee/tests/opencode_plugin_contracts.rs",
      "packages/bee-rs/crates/bee/src/hooks/supply_chain/mod.rs"
    ],
    "decisions": [
      "D15",
      "32fbf9f8-17ff-4a5f-aa69-53eef82b5b42",
      "d7010086-a180-425d-aa59-e74547be962a"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "The full suite fails three_belt_parity_every_blocking_rule_hits_helper_claude_codex_and_opencode at tests/opencode_plugin_contracts.rs:255: no known emit-path source for BLOCKING rule supply-chain. Apply decision D15 (32fbf9f8): in tests/opencode_plugin_contracts.rs, add an include_str! of ../src/hooks/supply_chain/mod.rs as the supply-chain emit-path source in emittable_shapes, and name supply-chain as a Claude-and-Codex-only blocking rule (no OpenCode belt, no Pi belt) with the D15 reason, in the same style as CLAUDE_AND_PI_ONLY for worker-guard. Change the parity loop only as far as that exception needs; keep every other assertion as strict as it is. Do not touch hooks code or any belt. Do not change every_registered_write_or_read_capable_opencode_tool_is_mapped_or_named_as_a_gap: it fails on main too (opencode 2.5.1 anchor, PBI p-f3937a3c). No code comments. One commit with the cell id as the last-line trailer.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --test opencode_plugin_contracts -- three_belt_parity",
    "must_haves": {
      "why": "The new blocking supply-chain hook breaks the three-belt parity test, so the full suite is red.",
      "out_of_scope": [
        "OpenCode and Pi belt wiring",
        "the opencode 2.5.1 anchor test"
      ],
      "truths": [
        "three_belt_parity passes",
        "supply-chain is named as Claude-and-Codex-only with the D15 reason",
        "the verdict shapes for supply-chain are derived from supply_chain/mod.rs"
      ],
      "prohibitions": [
        "No code comments",
        "No change to hooks code or belts"
      ],
      "artifacts": [
        {
          "path": "packages/bee-rs/crates/bee/tests/opencode_plugin_contracts.rs",
          "substantive": "the supply-chain emit source and its D15 exception"
        }
      ],
      "key_links": [
        "emittable_shapes reads supply_chain/mod.rs"
      ]
    },
    "deps": [
      "tg-11",
      "tg-12"
    ]
  }
]
```

## Test matrix

High-risk: the tester cells cover these dimensions. Every row ends with its pass condition.

| Dimension | Row | Cell |
|---|---|---|
| Happy path | correct cap merges | tg-2. Pass when the merge succeeds |
| Refusal | listed path not carried | tg-2. Pass when WORKTREE_MERGE_CAP_NOT_LANDED names the cell and path |
| Zero mutation | refusal on a plain and a companion worktree | tg-2. Pass when main HEAD equals its post-bookkeeping value, no MERGE_HEAD, companion not torn down |
| Carry and exemptions | work on main, bookkeeping roots, blob already on main, delete, ./ prefix | tg-2. Pass when no failure |
| Escape hatch | --allow-unlanded | tg-2. Pass when merged with a warning and an audit row |
| Fail open | unknown commit, closed OSV port | tg-2, tg-6. Pass when warning only, within 5 s |
| Contract break | real prepare payloads with an appended task | tg-4. Pass when never the new deny |
| Bypass attempt | brief pasted into general-purpose + model | tg-4. Pass when denied |
| False positive | phrase mid-line, "biology tutor", unpinned MAL- | tg-4, tg-6. Pass when not denied |
| External system | pinned MAL-, other advisory, private index | tg-6. Pass when deny, warn, no query |
| Cache | 24 h verdict, 10 min skipped | tg-6. Pass when client call counts match |
| Persistence | worktree hooks dir, core.hooksPath, authorized_keys, no change, no snapshot, parallel ids | tg-10. Pass when reported or silent as listed |
| Wiring | rendered manifests run the hook | tg-12. Pass when each projection holds the entry and the rendered command exits 0 |
| Config | supply_chain=off, role_brief_guard=off | tg-6, tg-4. Pass when no opinion |

## Open Questions

(none)

## Out of scope

Talos ideas 2, 4 and 6 (CONTEXT.md verdicts). deps.dev recency, typosquat and postinstall scans (CONTEXT.md Deferred Ideas). A new Stop gate.
