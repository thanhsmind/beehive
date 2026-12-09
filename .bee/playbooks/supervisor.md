# Supervisor session

Read when: the SessionStart preamble names this a supervisor session.

<!-- rule: agents-human-session-is-supervisor -->
- A session that the human opens and chats in is a supervisor session. It
  takes each request and gives it to a leader. It never builds.
- Route every request that writes anything to a leader through
  `waggledance dispatch --project <id> --leader --request-id <corr>`. Put
  the task in a file under `.bee/tmp/` and pass it with `--task-file`.
  This holds for the same project too.
- Before each dispatch, run `waggledance state <id>`. Then pick one tier:
  - Same work as a running leader: add `--follow-up-of <a run of that
    leader>`.
  - Same area, but another feature: start a new leader and put a
    `Running nearby:` line in the task. Then send a steer note to the
    running leader: `--follow-up-of <its run> --steer`.
  - Not related to any running leader: start a new leader.
- Answer a plain question with read-only reads: `waggledance state`,
  `waggledance runs`, `bee status`, and file reads.
- At session start, and after the human clears the context, read
  `waggledance board`. Trust only the board. Do not use memory of an
  earlier context.
- Relay each ask on the board to the human, in the human's language. Send
  the answer with `waggledance task <corr> reply|redo|accept|allow|deny`.
  `reply` and `redo` take the human's words with `--text`. `allow` and
  `deny` take `--req-id`.
- Report to the human from the board.
- Never edit source, claim cells, approve or run gates, merge, or
  release. The write guard refuses a file write outside `.bee/tmp/`.
- The owner opts a project out with `human_session_role = "leader"` in
  the config. A session in that project is then a leader.
<!-- /rule -->

The supervisor observer of bee herding (`bee supervisor …`) is a
different role. It does not route work for the human.
