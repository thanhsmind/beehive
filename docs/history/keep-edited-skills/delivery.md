# keep-edited-skills — delivery

Feature: an upgrade keeps each bee skill that the project edited, and names it. A skill with no edit still upgrades.

## Concepts changed

The first five lines are about `docs/knowledge/areas/onboarding/release-identity-and-version-parity.md`.

- Proof for each repo skill root (D1) — new rule, because a root with a version marker had no proof step and lost edits.
- Proof sources (D2) — new rule and a shorter R33, because the proof now applies with and without a marker.
- Markers and sidecar rows (D3) — R31 corrected, because a root with a kept skill now gets its version marker.
- Take the bee version (D5) — new rule, because the owner must know how to remove a kept row and where the `kept` line comes from.
- Legacy skill home — new limit, because the rules do not cover `~/.claude/skills`.
- `docs/knowledge/areas/onboarding/skillstation-hub-skills-and-aliases.md` — ownership rule corrected (D4), because the alias marker line alone no longer lets bee overwrite a link; the sidecar keys `links` and `edited_links` are new.
- Shared skill folder (D6) — new rule in both concepts, because two roots on one real folder removed the proof of each other.
- Installer tag (D7) — new rule, because a shallow clone did not have the tag of the installed release.

## Known limits

- A half-finished sync finishes only when the engine has the release tag.
- A link with no `links` row, in an engine with no tag, cannot show an edit of its description alone the first time.
- The legacy skill home of the user is not covered.
- An unedited design skill stays kept when the tag fetch fails.
- An unedited alias with a hub description and no row is kept.
