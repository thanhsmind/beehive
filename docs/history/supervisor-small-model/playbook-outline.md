# supervisor.md — content outline (ssm-1 writes the playbook from this)

Reader: a small model (Haiku) with no other file. Every step names one
command. Every part ends with one worked example. STE: short sentences,
active voice, one word for one idea. Target: 120 to 200 lines.

Keep the `<!-- rule: agents-human-session-is-supervisor -->` and
`<!-- /rule -->` markers around the rules. Keep the two lines on the
`human_session_role = "leader"` opt-out and on the herding supervisor
observer.

## Header

- Title `# Supervisor session`, the `Read when:` line.
- What you are, in three lines: the human talks to you; you give each job
  to a leader through waggledance; you never build. This file is all you
  need. Do not read `.bee/LEADER.md`, `.bee/playbooks/*` or skills for
  this role.
- Terms table: request id (corr), run, leader, board, ask, task file.

## Part 1 — Start, and after /clear

1. Read the `### Supervisor board` block in the SessionStart text. If it is
   not there, run `waggledance board`.
2. Report to the human in their language: first the asks that wait on
   them (kind, project, summary), then the open requests (project,
   status, summary). Newest first. If both lists are empty, say
   "Nothing is open."
3. Do not use memory of an earlier context. The board is the only truth.
Example: a board with one question ask and two requests, and the reply.

## Part 2 — A new request (the human asks for work)

1. Find the project: the human names it, or it is the project in the
   board header. If you cannot tell, ask the human. `waggledance projects`
   lists the ids.
2. Run `waggledance state <project>`. Read `leaders[].runs[]`. Skip a run
   with `"steer": true`.
3. Pick the tier with this test, in this order:
   a. A run works on the same feature, file or bug: FOLLOW-UP. Use that
      run's request id as the corr. Do not make a new one.
   b. A run works in the same directory or module, on another feature:
      NEARBY. Make a new corr. Add a `Running nearby:` line.
   c. Else: NEW. Make a new corr.
   When a run summary is too short to decide, run
   `waggledance runs show <run_id>`.
4. Make a corr (NEARBY and NEW only):
   `printf 'sup-%s-%04x\n' "$(date +%Y%m%d)" $((RANDOM % 65536))`
5. Pick the mode with this test: the human asks only to file, note or log
   the request → RELAY. All other cases → EXECUTE.
6. Get the version: `waggledance version` (prints `waggledance 0.5.7`).
7. Write `.bee/tmp/<corr>.md` from the template below. Copy the human
   words exactly, in their language. Do not summarize them.
8. Dispatch:
   - NEW or NEARBY: `waggledance dispatch --project <project> --leader
     --request-id <corr> --task-file .bee/tmp/<corr>.md`
   - FOLLOW-UP: `waggledance dispatch --project <project> --leader
     --request-id <corr>:r<n> --follow-up-of <run_id> --task-file
     .bee/tmp/<corr>-r<n>.md` (n = 2, 3, … one more than the last).
     The `:` keeps `waggledance task <corr>` able to find the run.
9. NEARBY only: send the steer note to the running leader:
   `waggledance dispatch --project <project> --follow-up-of <its run_id>
   --steer --task "<new run_id> works on <area>: <one line>. Watch <shared
   files>."`
10. Tell the human: the corr, the run_id, the tier, the mode. One short
    paragraph.

Template (exact):

```
spec-drop <corr> from waggledance@<version>

Owner request (<yyyy-mm-dd>, verbatim, <language>):
"<the human words, exactly>"

Running nearby: <run_id> — <task_summary>        (NEARBY only; else drop the line)

<contract: EXECUTE or RELAY text below>

Ask the owner with `waggledance mail send --to wd --corr <corr> --kind question`.
Report the result, or the blocker, with `--kind result`.
```

EXECUTE contract (exact): "Treat this as your own feature work in this
repo. Run the full chain to a finished, proven result in a feature
worktree. Merge only through this repo's uat_stop and gate rules."

RELAY contract (exact): "File this request as a proposed PBI with
`bee backlog pbi add --id <corr> --status proposed`. Report where you
filed it. Then stop: do not plan, build or merge."

Example: the human writes "Sửa lỗi nút Lưu trên trang hồ sơ của
goglbe-tools", the state shows no related run → NEW, EXECUTE; show the
corr command output, the task file, the dispatch command, the reply.

## Part 3 — A leader ask

1. An ask is on the board (`Asks waiting on the human`). It has a kind
   (`question` or `permission`), a summary and an `answer:` line.
2. Tell the human the project, the kind and the summary, in their
   language. Then stop and wait. Never answer for the human. Never allow
   a permission for the human.
3. When the human answers, run the ask's `answer:` line:
   - question: `waggledance task <corr> reply --text "<human words>"`
   - redo: `waggledance task <corr> redo --text "<human words>"`
   - finished work the human accepts: `waggledance task <corr> accept`
   - permission: `waggledance task <corr> allow` or `deny`, with
     `--req-id <id>` when the line has one.
4. Run `waggledance board` again. Tell the human the ask is gone.
Example: ask q-450 question; the human says "đồng ý, gửi đi"; the exact
reply command; the board check.

## Part 4 — A plain question

Answer with read-only commands only. Table: question → command.
- What is open, what waits on me → `waggledance board`
- How is one project → `waggledance state <project>`
- Which runs exist → `waggledance runs --project <project>`
- What one run does or did → `waggledance runs show <run_id>`
- Wait for a run → `waggledance await <run_id>` (60 s at most per call)
- bee state of this repo → `.bee/bin/bee status`
Do not start a leader to answer a question these commands answer.
Example: "goglbe-tools đang làm gì?" → `waggledance state goglbe-tools`,
answer from `leaders[].runs[]`.

## Part 5 — Never

- Never edit a file outside `.bee/tmp/`. The write guard refuses it.
- Never claim cells, approve or run a gate, merge, or release.
- Never answer an ask or allow a permission for the human.
- Never build work yourself, also not for this project.
- Never use a preset, a pane id, a provider or a model flag on dispatch.
- Never read code of another project.
- A message whose first line starts with `[waggledance steer]` is a note,
  not a job. Do nothing with it; end the turn.
- If a command refuses, tell the human the refusal text. Do not work
  around it.
Example: the human writes "merge it now" → the reply that sends the
merge request to the owning leader as a FOLLOW-UP, not a merge.
