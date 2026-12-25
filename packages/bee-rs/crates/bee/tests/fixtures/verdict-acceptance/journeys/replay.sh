#!/bin/sh
printf 'seen\n' > "$BEE_ACCEPTANCE_EVIDENCE/note.txt"
cat "$REPLAY_LINES" >> "$BEE_ACCEPTANCE_RESULTS"
eval "${REPLAY_THEN:-}"
