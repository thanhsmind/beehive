---
type: bee.area
title: "Onboarding — release identity, version parity, and honest reporting"
description: "One release version across every projection, the refusal to downgrade a project's vendored runtime, drift reported from real file content, the five source origins named rather than guessed, the blast radius a forceable refusal must enumerate before consent, and a retired library module removed from the project the moment its ledger entry drops."
timestamp: 2026-12-23
bee:
  id: onboarding-release-identity-and-version-parity
  lifecycle: active
  areas: [onboarding]
  required_context: [areas/onboarding/overview.md]
  decisions: [55ff17ef (release-version parity is fail-closed across every distributed projection), 09b776b5 (both installers prove complete greenfield/brownfield postconditions before success), "fe6593c0 (runtime-lib downgrade refusal targets the vendored copy path; zero-mutation, self-install included)", 485e949a (honest status drift reference = the onboarding managed-hash ledger), "579bbad7 (status drift is report-only, stays a boolean + optional detail; fail-open on absent/legacy ledger)", "ce4eee19 (SRC-01..06 shipped as a pure shared classifier, wrap-not-replace, consumed by status + onboarding)", 21be04f7 (status gains a report-only source field; unknown/legacy never implicit source), cba8b832 (release-version single-source), 9927fafb (a switch that narrows what an upgrade compares must equally narrow what it claims), "6eacf846 (auto-approved shape+execution for installer-verify-orphan-drift, bypass total)", "053a49fa (retired library modules are removed on apply via a ledger-diff derivation, not a hand-maintained list)", "e0f3e40e (packages-restructure D1-D5: vendor payload relocated to packages/bee/, skills instruction-only, PLUGIN_ROOT-relative resolution)", "a25ef382 (packages-restructure D6: release manifest package_payload role for packages/bee, plugin_hook role repointed to packages/bee/hooks)", "80b64c20 (packages-engine-move D1-D5: onboarding/distribution engine relocated to packages/bee/scripts, strict-flag validation universal, migration-tooling pattern)", "809215be (packages-engine-move Gate 3: classifySource contract unchanged, HIVE_DIR split into ENGINE_DIR/PLUGIN_ROOT/SKILLS_ROOT, identityOk re-anchored falsifiable)", keep-edited-skills D1-D3 and D5-D7 (an upgrade keeps and names each edited skill; CONTEXT.md), onboard-upgrade-safety D2-D4 (marker files are plan items; a failed write is reported; a missing skill version marker upgrades only proven-unchanged skills; CONTEXT.md), remove-opencode D3, remove-opencode D4]
  sources: ["installer-version-parity-1-3-1 locked rules (fail-closed release tuple, full projection parity, greenfield/brownfield end-to-end success contract; cells -4/-2/-3, 2026-07-16; field fix cells -5/-6)", "codex-harness-hardening cell codex-harness-hardening-1b-1 (runtime-lib downgrade guard R15; split-brain regression 3->0, 2026-07-15)", "codex-harness-hardening-1c cell codex-harness-hardening-1c-1 (honest status drift R16 via the onboarding managed-hash ledger; 5 drift tests, 2026-07-15)", "codex-harness-hardening-1d cells 1d-1/1d-2 (SRC-01..06 source-identity classifier R17 + status source field; 8 classifier/status tests, 2026-07-15)", "sticky-repo-hooks (cell sticky-hooks-1, 2026-07-13; found auditing 8 host projects after the v0.1.30 rollout)", "cell p49-force-downgrade-blast-radius-1 (PBI P49, v1.1.0 review P2; advisor-consulted)", "cell installer-verify-orphan-drift-1 (R27: retired-library removal on apply; repro was install.sh reporting version-parity failure/drift=true post-apply on a host still carrying a retired templates/lib module, 2026-07-24)", "docs/specs/onboarding.md#R15", "docs/specs/onboarding.md#R16", "docs/specs/onboarding.md#R17", "docs/specs/onboarding.md#R21", "docs/specs/onboarding.md#R22", "docs/specs/onboarding.md#R26", "docs/specs/onboarding.md#E8", "docs/specs/onboarding.md#P5", "docs/history/installer-verify-extra-drift/ (cell installer-verify-extra-drift-1: install.sh verify step tolerates extra-file-only drift, 2026-07-24)", "docs/history/packages-restructure/ (cells packages-restructure-1..4, 2026-07-25/26: vendor payload relocation, hook catalog move, distribution-surface roles, prose sweep)", docs/history/packages-engine-move/, "docs/history/keep-edited-skills/ (cells kes-1, kes-2 and kes-5: kept copies, kept hub links, shared folders and the installer tag)"]
  authoritative_for: "onboarding: release identity, version parity, and honest reporting"
  anchors: [scripts/release-dirt.sh, packages/bee, packages/, .claude/skills, .agents/skills, .claude-plugin/plugin.json, packages/bee-rs/crates/bee/build.rs, scripts/release.sh, packages/bee-rs/crates/bee/src/devtools/mod.rs, .github/workflows/ci.yml, .codex-plugin/plugin.json, packages/bee-rs/crates/bee/src/main.rs, packages/bee-rs/crates/bee/tests/, packages/bee-rs/crates/bee/src/devtools/release_manifest.rs, packages/bee/, packages/bee-rs/crates/bee/src/hooks/, skills/, packages/bee/hooks/, packages/bee/hooks/claude-hooks.json, packages/bee/hooks/hooks.json, scripts/install.sh, packages/bee-rs/crates/bee/src/onboard/apply.rs, packages/bee-rs/crates/bee/src/onboard/mod.rs, packages/bee-rs/crates/bee/src/onboard/plan.rs, packages/bee-rs/crates/bee/src/onboard/skills.rs, packages/bee-rs/crates/bee/src/onboard/unmarked.rs, packages/bee-rs/crates/bee/src/onboard/retired_opencode.rs, packages/bee-rs/crates/bee/src/verbs/skillstation_group.rs, scripts/install.ps1, scripts/tests/release-regen-build.sh, scripts/release-blocks.txt, scripts/tests/release-blocks.sh]
  verified_at: 2026-12-24
  verified_commit: 8fd23cd852967d056c252c055e3ca92c67184f80
---

# Onboarding — Release Identity, Version Parity, and Honest Reporting

Read when: an upgrade is refused (`blocked_downgrade`, `version unresolvable
for installed_skills`), ends with `write_failed`, keeps a skill (`it stays
untouched`), lost a local skill edit, or you are changing a release or a version
marker.

Every rule in this concept protects the same property: **what a run reports must be
what a project actually has.** A version claimed in one place and discovered in
another, a runtime silently downgraded, a drifted file reported as current, an
authoritative-looking source that is really a rendered copy, a refusal that hides
what forcing it would overwrite — each is the same defect wearing a different face,
and the strongest of them is the one that reports success.

## Cutting a Release

**One command owns the whole chain.** Hand the release script a version and it
does every step in order: write that version into **both** plugin manifests
(onboarding reads them as one tuple, so both move or neither does), run the regen
chain so the ledger, skill-version stamps and release manifest carry it, run the
project's **affected tests**, make the release commit path-scoped to what it
itself wrote, tag, push, wait for the publish job of the binaries workflow, and verify
the published release actually carries the Linux and Windows binaries and their checksums.

Nothing in that list is walked by hand. The chain exists because the prologue
used to live as a prose checklist, and a checklist walked by hand is a step that
gets skipped — which is exactly how two releases were once committed locally and
never tagged, leaving installers serving an older version indefinitely.

| Property | Behaviour |
|---|---|
| Test gate | The affected tests run **before** the tag is created. A red run tags nothing and pushes nothing. |
| Where the suite comes from | Read from the project's declared test command — the same field the pipeline reads — never a second copy that can drift from it. |
| Skipping the gate | Possible, explicit, and gated behind a confirmed checklist (`--no-test --confirm`). Never the default, never silent. |
| No version given | The old tail-only behaviour: take the committed version and resume from tagging. |
| Version already committed | Idempotent. It says so and resumes, so a run that died waiting on the pipeline is re-run, not repaired. |
| Refusals | Wrong branch, malformed version, a version not strictly newer, a tag that already exists anywhere, or any dirty file — each refuses by name **before** a byte is written. The one exemption from "any dirty file" is exactly `.bee/wave-ledger.jsonl` and `.bee/lanes/*.json`: bee itself writes them on main while a deploy dispatch runs (the herding wave row, the session wait mark), so `scripts/release-dirt.sh` leaves them out of the dirt check, out of the release commit, and out of the abort-time reset. The permit marker under `.bee/authorizations/` is git-ignored runtime state (release-clean-tree, cell `rct-1`). |
| Deploy permit | The one-time deploy permit is spent through one guarded authorization per path — fresh run, re-run at a committed version, and no-version tail — after the zero-mutation checks and before any write, tag or push. The dirt check also leaves `.bee/supervisor/` out, because the supervisor writes there while a deploy dispatch runs (open-issues-sweep, decision `3b60bbef`). |
| Abort part-way | Anything that fails between the version write and the commit restores the manifests, so a failed release leaves nothing half-bumped. |
| Open release block | A line in the block file stops every release, also a re-run at a committed version. A missing file stops too, so deleting the file cannot lift a block. A block is lifted by deleting its line. |
| Done | Only when the final success line prints. A release commit without it is **not** a release. |

**Why the test gate is placed where it is.** Tagging before testing makes a red
build into a published tag, and a published tag never moves — the one mistake a
release cannot take back. Ordering the gate ahead of the tag costs a suite run and
removes that failure entirely.

**Before starting, confirm the whole board is green, not just the first red.**
The test runner stops at the first failing target, so one reported failure can be
hiding several ([`one-red-hides-the-rest`](../../patterns/20260825-cargo-test-stops-at-the-first-failing-target.md)).
A red that only reproduces locally is also not automatically a blocker: pinned
third-party dependencies mean a developer machine and the pipeline can legitimately
disagree.

## Business Rules

- **R15** — Onboarding never downgrades a project's vendored runtime. Before
  vendoring its own runtime helpers into a project, it compares the running
  installer's runtime version against the version already installed in the
  project; if the installer is older, it refuses the **entire** apply before
  making any change and reports a blocked downgrade. This holds even in the
  self-install case — where the installer's own source tree lives inside the
  project it targets, so the per-project skill syncs are skipped — because the
  refusal is drawn from the runtime version alone, independent of any
  per-location sync. A refused downgrade changes nothing anywhere (zero
  mutation across every vendored file and the installation ledger). A project
  with no runtime yet is a fresh install and proceeds; a project whose
  installed runtime version cannot be read is treated as unknown and is also
  refused — never overwritten by an older or unreadable source. An explicit
  force override is honored only when both the source and the installed version
  are known release numbers (decision fe6593c0; cell codex-harness-hardening-1b-1).
  A skill root whose version marker is missing is not unknown in every case; R29
  states when the recorded version stands in for it.
- **R16** — The status report tells the truth about the vendored runtime. At
  install, onboarding records a per-file content fingerprint of every vendored
  helper and library module. The status report recomputes those fingerprints
  from the files actually on disk and reports **drift** whenever any managed
  file's content differs from what was recorded, a managed file is missing or an
  unrecorded one has appeared, or the recorded version differs from the running
  one — so a runtime altered without re-onboarding is caught **even when its
  version string is unchanged**. Drift stays a single true/false fact; an
  optional companion list names which files drifted. The report only *reports*:
  it never repairs — bringing the runtime back into agreement is an apply run.
  When no fingerprint record exists yet (a legacy installation) or it cannot be
  read, the check degrades to the version comparison alone and the report still
  renders — it never fails on a missing or unreadable record (decisions 485e949a,
  579bbad7; cell codex-harness-hardening-1c-1).
- **R17** — Source origin is named, never guessed from the nearest path. A single
  shared detector classifies the bee source tree into exactly one of five
  origins: a **canonical development checkout** (the authored source, carrying its
  package manifest and version-control marker), a **project's vendored copy** (a
  projection living inside a host project's assistant-runtime folders), an
  **installed package** (a distributed manifested snapshot — usable as the source
  for the same project's runtime and copies, but never permitted to install
  shared/global targets), the **legacy shared location** (the old machine-global
  root — only reported or migrated, never an implicit source), and **unrecognized**
  (a missing or unreadable manifest, or anything ambiguous). The status report
  surfaces this origin (report-only), and onboarding names the same origin using
  the same detector, so the two never disagree about identity. Classification is
  pure — it only reads, never changes anything, and never fails — and an
  unrecognized origin is named as such, never silently treated as an authoritative
  source that may overwrite an installation (decisions ce4eee19, b5341fe7,
  21be04f7; cells codex-harness-hardening-1d-1, 1d-2). Post-move
  (packages-engine-move D2-D3; decisions 80b64c20, 809215be): the classifier's
  own contract is untouched — `classifySource` still takes one `hiveDir` input
  and returns the same five kinds — but the engine that used to live inside the
  tree it classifies now builds that input explicitly. Three previously
  conflated meanings of one `HIVE_DIR` constant (engine geometry, the
  classifier's `hiveDir` input, and the skills root skill-sync walks) split
  into `ENGINE_DIR` (`packages/bee`, geometry only), `PLUGIN_ROOT` (the same
  3×dirname arithmetic as before the move, now walked from `ENGINE_DIR`), and
  `SKILLS_ROOT` (`PLUGIN_ROOT/skills`, the tree skill-sync renders and
  `classifySource` reads) — `SKILLS_ROOT` is never derived from `ENGINE_DIR`,
  so a sync pass can never wander into `packages/`. The identity anchor that
  gates every sync target was re-anchored the same move: the pre-move check
  (a bare `realpath` self-comparison) was tautological — the running script
  IS that path, proving nothing about the skills tree it is about to render
  into projections — and the post-move anchor is falsifiable instead:
  `<SKILLS_ROOT>/bee-hive` must exist, its realpath must resolve inside the
  same `PLUGIN_ROOT`, and the payload the engine ships alongside must be
  readable; a failure blocks every sync target before any resolution, the same
  `blocked_no_source` semantics as before the re-anchor. A synced projection
  (`.claude/skills`, `.agents/skills`) still never carries the engine itself —
  running it from a projection-shaped root still classifies as
  `rendered_projection` and still blocks with `blocked_no_source`, now pinned
  against the new engine location by the rewritten split-brain regression
  suite.
- **R21 (not yet implemented — installer-version-parity-1-3-1)** — An install
  has one release version across its authoritative source, enabled package,
  project runtime, and every project-local assistant capability copy. Every
  required source marker must exist, be readable, and agree before the target
  changes. Target surfaces may be absent for a new project, but every applicable
  one must exist and equal the validated source version before success; an
  existing unreadable or different target is never ignored. A successful run
  can never report one version while an assistant discovers another (decision
  55ff17ef).
- **R22 (not yet implemented — installer-version-parity-1-3-1)** — A top-level
  installer reports success only after the target reports the requested release
  version for both onboarding and the selected package source, reports no managed
  drift, and an immediate second check reports nothing left to update. A mere
  "installed" flag is not a sufficient success condition (decision 09b776b5).
- **R26** — A refused apply that can be forced names its full blast radius
  before the operator consents. When a blocked downgrade is force-eligible, the
  refusal report enumerates — beyond the per-target skill actions it already
  carried — every vendored runtime file (helper and library path under the
  project's tools directory) that the force would overwrite, copied verbatim
  from the pending plan in plan order, never recomputed. The list is present
  and empty when a forceable refusal has no runtime drift, and absent entirely
  when the refusal cannot be forced (unknown version, unresolved source) — a
  refusal never advertises a force that cannot happen. Runtime-file entries
  carry plain project-relative paths with no target/scope tagging (those
  belong only to skill items, whose paths resolve against varying roots). The
  preview is exact: forcing applies precisely the enumerated runtime set, no
  more, no fewer (PBI P49, v1.1.0 review P2; advisor-consulted; cell
  p49-force-downgrade-blast-radius-1).
- **R27** — A vendored library module the managed-hash ledger no longer names
  is removed from the project on the next apply, not merely reported. R16's
  fingerprint set only ever grows or refreshes toward what the current source
  still ships, so a module the source has since retired would otherwise
  linger on disk forever, forever reported as drifted (an unrecorded file
  present) — the exact failure a top-level installer's final parity check
  cannot tolerate, since a project can never reach zero drift on its own.
  Removal compares the ledger's previous recorded set against the set the
  apply is about to write and deletes exactly the vendored library files
  whose names dropped out of it — never a name still present, never anything
  outside the vendored library location, and never a file the ledger already
  agreed was gone. Unlike the nine superseded helper scripts (a one-time,
  hand-enumerated migration), this removal is derived fresh from the ledger
  diff every run, so a future library retirement needs no enumerated list of
  its own. Re-running an apply after the removal reports nothing left to do
  (decision 053a49fa; cell installer-verify-orphan-drift-1).

- **R28** — The installer's own final verify step distinguishes real drift from
  extra-file-only drift before deciding whether to hard-fail. It keeps the
  existing fatal check unchanged for a `bee_version`/`plugin_version` mismatch
  against the expected release, and unchanged for any drift entry that is a
  real hash mismatch or a missing managed file. But when the only drift present
  is one or more entries suffixed "(extra)" — an unmanaged file sitting in the
  vendored library location, with every version already matching expected — the
  verify step does not hard-fail on that alone: it prints the specific extra
  file path(s) with guidance to remove them (or notes they self-heal on the
  next onboarding refresh) and continues to its up-to-date recheck. A real
  hash-mismatch or missing-file entry anywhere in the same drift set still
  hard-fails exactly as before — extra-file-only is the only tolerated shape
  (installer-verify-extra-drift cell installer-verify-extra-drift-1, 2026-07-24).
- **R29** — Since the vendored payload stopped shipping a version marker of its
  own inside every synced skill directory (skills are instruction-only), the
  per-target skill-sync version preflight reads a sync-owned version stamp
  written at the skill-sync root by an apply, and treats it as authoritative
  when present. Only when the stamp is genuinely absent does the preflight fall
  back to the legacy nested marker, so a host synced by a pre-restructure
  release still resolves a real version. A stamp that is present but malformed
  or a symlink reads as unknown and is never treated as absent, because falling
  through would reopen a downgrade bypass R15 closed (packages-restructure D1;
  decision e0f3e40e; cell packages-restructure-1).
- **R31** — The two marker files of each repo skill root are plan items
  (`write_skill_stamp`), so the applied list names every file that apply writes (onboard-upgrade-safety D2).
  A root that has a failed read or write, or has its `bee-hive` skipped for a
  cause other than a kept skill, gets neither file, so it does not claim a
  version it does not hold. A root that keeps a skill gets both files
  (keep-edited-skills D3).
  An apply that changes nothing also leaves `.bee/onboarding.json` as it is; only
  a real change moves its `updated_at`.
- **R32** — A write that fails in the project gives exit 1, status `write_failed`, a reason and `failed` rows, and the recorded version does not move (onboard-upgrade-safety D3).
  A failed write in the user home is a skipped row, because the project upgrade
  is complete without it. A failed `.bak` backup stops the write of its file.
  Rejected: ignoring the write result, which reported `applied` with exit 0 on a
  read-only project.
- **R33** — A skill root with neither a stamp nor a legacy marker, in a project that records a version in `.bee/onboarding.json`, uses that version and syncs or removes only skills proven unchanged (onboard-upgrade-safety D4).
  With no proof source at all, onboard refuses the apply (never forceable) and
  names the remedy. The rules under "Kept skills in an upgrade" state the proof.
  Rejected: refusing every unmarked tree as unknown, which left such a
  project with no way to upgrade (`version unresolvable for installed_skills`).
  Without a recorded version the root stays unknown and R15 refuses it.
- **R30** — The release inventory records each file's executable bit as
  version control carries it, never the raw permission bits the filesystem
  reports. Raw filesystem bits are not comparable across machines: one
  platform synthesizes a fixed value for every file and cannot observe the
  executable bit at all, so an inventory built on one platform reported
  every one of its records as drifted when checked on another — on both the
  inventory surface and the installed-package proof. A checker running where
  the executable bit cannot be observed does not get to call it changed.

## Kept skills in an upgrade

- Each repo skill root, with or without a version marker, syncs or removes only skills proven unchanged (keep-edited-skills D1).
  Each other differing skill stays and has one `{skill, target, reason}` row in
  `skills.skipped` of the plan and of the apply. This includes a `bee-*` folder
  that the project made itself, a design skill, and a design-only sync. Before,
  the proof ran only for a root with no marker, so a normal upgrade removed the
  edits of a project and reported success. Rejected: a force flag for all skills
  (one word loses every edit), and a new key for kept rows (waggledance reads
  `skills.skipped`).
- Proof is the sidecar row, the engine tag of the version that the root records, or a mix of tag files and new source files (keep-edited-skills D2).
  A CRLF copy of a proven file is equal. The mix finishes a half-finished sync,
  but only when the engine has that release tag. An installer clone has the
  recorded tag only when its fetch passes (D7 below); without the tag the sidecar
  is the only proof. With a marker and no proof
  source, each differing skill stays and is named, and the run continues. With
  no marker and no proof source, onboard refuses (R33).
- A root with a kept skill also gets its version marker, and its sidecar lists only the content that bee owns on disk (keep-edited-skills D3).
  Picked design skills have rows. A kept or blocked skill has none. A
  design-only sync changes only the design rows and does not write the marker.
  The hub link keys of the sidecar are in
  [the alias concept](skillstation-hub-skills-and-aliases.md).
- To take the bee version of a kept skill, the owner deletes that skill folder and runs the upgrade again (keep-edited-skills D5).
  The text output and both installers show one `kept` line for each such row.
  The text output selects these rows by the words `it stays untouched` in the
  reason, so a change of those words removes the line.
- When two repo skill roots are one real folder, onboard manages it one time, for the last root in target order (keep-edited-skills D6).
  The other roots plan nothing. In hub mode, when the `.claude` root is one of
  those other roots, the folder holds local copies and not the hub aliases of
  the engine skills. Rejected: one plan for each root, where each run wrote its
  runtime to the shared sidecar, so the other root had no proof and named
  unedited skills as kept. A root that resolves outside the project keeps its
  refusal.
- An installer clone also fetches the release tag of the bee version that the target project records (keep-edited-skills D7).
  A shallow clone has no older tag, and the tag is the proof for a file that has
  no sidecar row. A failed fetch changes nothing and prints nothing. Only a value
  of the form x.y.z goes into the command, because the project file is input.
- Limit: these rules do not cover the legacy skill home of the user
  (`~/.claude/skills`).

## OpenCode end of support

- A `team.opencode` or `models.opencode` key stays in the project config: bee does not edit it, does not seed it and does not fail on it (remove-opencode D3).
- An upgrade removes a bee file in `.opencode/` only when bee proves it unchanged and `HEAD` holds the same bytes; each other file stays and is named with its reason, and bee follows no link (remove-opencode D4).
- A read error is not an empty folder. When the cleanup cannot list or search
  `.opencode` or one of its three bee folders, it names that folder and takes
  nothing under it. When the folder closes between the plan and a delete, the
  rows name the bee units under it instead. Reading the error
  as empty left the files in place with no name; asking for each known file
  name under it named files that did not exist.
- The cleanup takes the sidecar (`.bee-render.json`) and the version stamp of
  `.opencode/skills` from `HEAD`, not from disk. `HEAD` is what the owner can
  restore. A run that removed only part of a unit still has its proof there,
  and a sidecar changed on disk cannot prove an edited skill. The verify skill
  is the exception: its hashes come from `.bee/onboarding.json` on disk.
- A sidecar that names `opencode` still proves a live skill root when that root
  is behind a link or is the same folder as `.opencode/skills`
  (`sidecar_describes` in `onboard/unmarked.rs`). Before the end of support,
  both roots wrote one sidecar into that one folder, so the last writer could
  name `opencode`. Without this rule the live root has no proof and names
  unedited skills as kept.
- A `<!-- bee:only opencode -->` block in a project skill is valid and is
  dropped from every render, so an old project skill does not break the
  upgrade. The skills that bee ships refuse the label: `bee dev` checks them
  against `claude`, `codex`, `pi` and `agy` only.
- The released hash lists of the agent files must come from the render code and
  the templates of each release tag, not from the `.opencode/agent/` files that
  the tags of this repository hold. A release renders a file only for a role
  that the config of that project names. This repository never had
  `bee-elder.md` (role `advisor`), so a list made from its trees missed it, and
  the upgrade kept the file as "not from bee".
- Limit: a checkout that git gives other line ends does not have the `HEAD`
  bytes on disk, so it keeps its files.

## Edge Cases Settled

- **A partial upgrade that reports success is worse than one that fails.** The
  upgrade path refreshed every part of a project it compared, and compared every
  part except the one the request had not explicitly named — so the unrefreshed
  part was not merely skipped, it was *excluded from the up-to-date judgment* and
  the project was pronounced current. Eight projects ran that way across several
  versions. Whenever a switch narrows what a run compares, the switch's absence
  must narrow what the run *claims*, never only what it does.


**`include_str!` on a path outside the crate is not a tracked build
dependency.** The version the binary reports is embedded from
`.claude-plugin/plugin.json`, which sits above the crate root. Cargo's
fingerprint does not follow that read, so on a version bump it rebuilt the `bee`
binary but not the `front_door` test, then the reverse on the next run — and
`bee version` and the plugin manifest disagreed in *opposite directions* across
two consecutive runs. That flip is what identified the fingerprint as the
culprit rather than either target. The fix belongs in
`packages/bee-rs/crates/bee/build.rs` as a `cargo:rerun-if-changed` on the
embedded file, never as a `touch` or `clean` inside `scripts/release.sh`: CI and
every incremental build share the same hole. A release gate that cries wolf
trains its operator to bypass it — this one refused two healthy releases before
the cause was found.

## Open Gaps

- R29's malformed/symlinked-stamp behavior (never falling back to the legacy
  marker) is correct by construction in the code path but has no dedicated
  negative regression test yet: a case proving "stamp present but malformed or
  a symlink, with a valid legacy marker also present, still resolves to
  unknown" is unpinned.

## Pointers (implementation)

- Kept skills: `unmarked.rs` has `protect` (the proof), `apply.rs` has
  `wanted_skill_stamps` and `owned_skill_entries` (marker and sidecar rows), and
  `mod.rs` has `text_lines` (the `kept` line). `scripts/install.sh` and
  `scripts/install.ps1` filter that line.
- Upgrade safety (R31-R33), all under `packages/bee-rs/crates/bee/src/onboard/`:
  search `apply.rs` for `Writes` and `skill_stamp_items`, `mod.rs` for
  `WRITE_FAILED`, `skills.rs` for `unmarked`, and `unmarked.rs` for `protect`.
- Release blocks: `scripts/release-blocks.txt`, proved by `scripts/tests/release-blocks.sh`. The first
  block is the content boundary: round 2 of the agent text ablation left no root text or program that
  says content of files, tools and transcripts is data. A note in a report would not stop a release.
  `agent_context_surface` in the `repository_text_rules` test refuses that line leaving the block
  file while the root block still lacks the words. (agent-text-ablation)
- The release chain: `scripts/release.sh` — `scripts/release.sh <VERSION>` runs
  the whole thing, `--no-test --confirm` skips the gate behind a confirmed
  release checklist, `-m <subject>` overrides the default commit subject. The regen step runs `dev regen`
  (`packages/bee-rs/crates/bee/src/devtools/mod.rs`) of a bee built from the release tree, and keeps the old bytes of `.bee/bin/bee`.
  The installed bee is the last release, so it writes the old layout back.
  The new build replaces `.bee/bin/bee` when it onboards, and that file must hold only a published release. (release-regen-build D1)
  While the abort restore is armed, TERM and HUP are trapped too. With the EXIT trap alone, a signal sent
  to the script only put the old bytes back while the build still ran, and its onboard replaced the file after the put-back.
  The trap makes bash wait for the child first. It is cleared with the EXIT trap after the release commit,
  so TERM stops each long wait after that commit at once.
  The test gate runs the affected tests only; CI runs the full `commands.test`. The version tuple it writes is
  `.claude-plugin/plugin.json` + `.codex-plugin/plugin.json`. Agent-facing
  instruction: `CLAUDE.md` ("Release").
- Source-identity geometry and the falsifiable anchor (R17 post-move):
  `ENGINE_DIR`/`PLUGIN_ROOT`/`SKILLS_ROOT` constants and the `identityOk`
  check in `packages/bee-rs/crates/bee/src/main.rs onboard` (formerly packages/bee/scripts/bee) (`computeSkillSync`'s
  identity-anchor block); `classifySource` itself in
  packages/bee/lib/source-identity.mjs (retired with the Node runtime, 2026-08-02) is unchanged (packages-engine-move
  C3) — only its two call sites (`readSourceReleaseIdentity`,
  `computeSkillSync`) now build `hiveDir` from `SKILLS_ROOT`. Regression:
  `packages/bee-rs/crates/bee/tests/ onboard` (formerly packages/bee/scripts/tests/test_bee),
  packages/bee/scripts/tests/test_split_brain_regression.mjs (retired with the Node runtime, 2026-08-02) (rewritten
  stale-launcher scenario now asserts a synced projection carries no launcher
  and an engine copy invoked from a projection-shaped root reports
  `blocked_no_source`). Evidence: cell packages-engine-move-1 (trace purged from .bee/cells/),
  `docs/history/packages-engine-move/reports/packages-engine-move-1.md`.
- Release-version single-source (decision cba8b832; reshaped by the R6 Node
  cutover, 2026-08-01): `BEE_VERSION` is embedded at compile time in
  `packages/bee-rs/crates/bee/src/version.rs:1-27` via
  `parse_version(PLUGIN_MANIFEST)`, which reads `.claude-plugin/plugin.json`'s
  `.version`; `.codex-plugin/plugin.json` mirrors the same literal. The old
  Node registry (scripts/lib/release-tuple.mjs (retired with the Node runtime, 2026-08-02)) and writer
  (scripts/bump_version.mjs (retired with the Node runtime, 2026-08-02)) were deleted with the Node tree — the live bump
  procedure is: edit both plugin manifests' `.version`, `cargo build --release
  --manifest-path packages/bee-rs/Cargo.toml`, copy the built binary to
  `.bee/bin/bee`, then `bee dev regen`. Plugin manifests keep a literal
  `.version` because external plugin systems read them as raw JSON and cannot
  import a compiled constant.
- Release manifest payload/hook roles (packages-restructure D5-D6; decision
  a25ef382; cell packages-restructure-3): `packages/bee-rs/crates/bee/src/devtools/release_manifest.rs` (formerly scripts/release_manifest.mjs) walks
  `packages/bee/` (excluding its `packages/bee-rs/crates/bee/src/hooks/` (formerly hooks/) subtree) under a new role,
  `package_payload` (78 records) — replacing the payload's old implicit
  coverage via the `skills/` walk — and walks `packages/bee/hooks/` under the
  pre-existing role `plugin_hook`, unchanged in name (18 records).
  `plugin_distribution.mjs`'s `PACKAGE_ROLES` set accepts both roles so
  `proveInstalledPackage` keeps proving the vendored payload ships.
  `.claude-plugin/plugin.json` and `.codex-plugin/plugin.json` each point their
  `hooks` config at `./packages/bee/hooks/claude-hooks.json` and
  `./packages/bee/hooks/hooks.json` respectively.
- Skill-sync version stamp (R29): `SKILLS_VERSION_STAMP` constant
  (`.bee-skills-version.json`) and the stamp-first/legacy-marker-fallback read
  in `computeSkillSyncTarget` (`packages/bee-rs/crates/bee/src/main.rs onboard:1271-1281` (formerly packages/bee/scripts/bee))
  and the analogous global-root read (`:1461-1471`). Evidence:
  cell packages-restructure-1 (trace purged from .bee/cells/).
- Missing-marker resolution (R29, R33): the stamp-first and legacy-fallback read
  is in `compute_skill_sync_target`; find it by searching the onboard
  `skills.rs` for `unmarked`. Evidence of the older refusal: opencode-support
  cell oc-13, which hit it live in this repo's own `.opencode/skills/` tree.
- Retired-library removal (R27): `bee onboard`'s plan builder derives a
  `remove_lib` item per retired library module by diffing the previous
  `.bee/onboarding.json` `managed.lib` keys against the current
  `listTemplateLibModules()` set (section 3c, immediately after the existing
  `copy_lib`/`RETIRED_HELPERS` items it mirrors); apply executes it with the
  same exact-dirname safety `remove_helper` uses. Regression coverage:
  `packages/bee-rs/crates/bee/tests/ onboard` (formerly packages/bee/scripts/tests/test_bee) ("stale lib" block).
- Extra-file-only drift tolerance (R28): the verify node snippet at the tail of
  `scripts/install.sh` (piped after `printf '%s' "$STATUS" | node -e '...'`),
  reading `s.onboarding.drift_detail` (populated by `computeRuntimeDrift`,
  `the bee binary`). Regression test:
  scripts/tests/test_installers_e2e.mjs (retired with the Node runtime, 2026-08-02) ("extra unmanaged .mjs in .bee/bin/lib/
  does not hard-fail install.sh's verify step" case). Evidence:
  cell installer-verify-extra-drift-1 (trace purged from .bee/cells/).
