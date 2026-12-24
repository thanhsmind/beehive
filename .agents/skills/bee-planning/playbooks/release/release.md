# release

1. Run the repo's release script end to end — in bee, `scripts/release.sh
   <VERSION>`. The script IS the release; a hand-walked checklist is a step
   that gets skipped.
2. Let the affected tests run BEFORE anything is tagged, because a pushed tag
   is public. Skipping them is a flag you own out loud, never a quiet
   shortcut. No deep check runs here unless the owner asks for one.
3. Wait for the script's final `OK` line — tag pushed, published assets
   verified. A CI state on that line that is not `green` is not a pass.
4. Re-run the same version when a run dies mid-flight, because the script is
   idempotent and picks the release back up.

A release commit without that `OK` line is not a release.

Proof line: the script's final `OK` line, verbatim.
