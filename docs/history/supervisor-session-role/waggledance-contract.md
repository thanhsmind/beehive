spec-drop sup-20261209-8aa6 from beehive@14396b963

Running nearby: none in waggledance. The bee side of this request runs in beehive (feature supervisor-session-role, same corr sup-20261209-8aa6). Steer notes keep the two sides in step.

Owner request (2026-12-09, verbatim, Vietnamese):
"tôi muốn chỉnh lại flow là agent mà dược user tạo ra và chat giống session này sẽ luôn đóng vai trò là supervisor, nhận thông tin rồi giao leader khác làm việc, nhưng thông tin phù hợp với leader nào đang làm gì thì sẽ được steering tới leader đó để họ làm, session supervisor chỉ sẽ đóng vai trò điều phối vào check các việc đang làm để báo cáo lại cho phù hợp , cũng như có nhận thông tin từ các leader đang làm nếu cần user thêm thông tin hay approve gì rồi báo lại người dùng xử lý. lưu ý session này cho phép clear context đi nên quy trình nên bảo đảm sẽ vẫn nắm bắt được những leader và yêu cầu đang làm và giao việc chỉnh chu."

Meaning: a session the human opens and chats in is ALWAYS a supervisor, never a leader. It routes each request to a leader (new leader, follow_up_of the owning leader, or a steer note), checks what runs, reports back, and relays leader questions and approval asks to the human and the answer back. The human may /clear the session at any time; the supervisor rebuilds its picture from durable records only.

Split of work. bee (beehive) owns: the AGENTS.md role text, a supervisor doctrine file, role detection in bee's SessionStart hook, and the supervisor preamble that prints the board. waggledance owns W1, W2 and W3 below. Do not edit beehive; beehive does not edit waggledance.

Contract that bee codes against. Change a name only after a steer note back to the beehive run, before you ship it.

W1. Role signal. A session that waggledance starts as a project leader (Paseo leader, follow-up, handoff successor, any transport) carries env WAGGLEDANCE_ROLE=leader, plus WAGGLEDANCE_RUN_ID=<run_id> and WAGGLEDANCE_CORR=<corr> when known. Today a human-opened session and a waggledance leader both carry PASEO_AGENT_ID and neither carries a WAGGLEDANCE_* var (checked in the beehive leader session that writes this). When a spawn path cannot pass env, W2's agent-id lookup is the fallback.

W2. One read verb for the supervisor: `waggledance board --json [--cwd <path>] [--agent-id <paseo agent id>]`. Read-only and fast: bee calls it at SessionStart with a 3 s timeout. Exit 0 with JSON:
{
  "role": "leader" | "supervisor",   -- leader when --agent-id or the env names a session waggledance started as a leader, else supervisor
  "project_id": "<id>" | null,       -- registered project whose root holds --cwd (a linked worktree maps to its main root), null when none
  "run_id": "<run_id>" | null,       -- the leader's own run when role is leader
  "requests": [ { "corr", "run_id", "project_id", "summary", "status", "updated_at" } ],
                                     -- open runs (not done, failed or lost), steer notes left out, newest first
  "asks": [ { "id", "corr", "run_id", "project_id", "kind", "summary", "req_id", "sent_at", "answer_with" } ]
                                     -- every leader mail or permission ask that waits on the human and has no answer yet; req_id is the permission request id or null; answer_with is the exact `waggledance task <corr> <action> ...` line
}
An ask leaves the list when `waggledance task <corr> reply|redo|accept|allow|deny` answers it. The store behind the board (run store, inbox) is your choice; the board is the only read bee depends on. Give a plain-text form without --json for a human-readable board. Name in your docs the mail kinds that count as "waits on the human".

W3. Skill template (docs/waggledance-supervisor-skill-template.md and the hub skill waggledance-supervisor): rewrite it as the standing role of every human-opened session, not an opt-in cross-repo skill. Work for the same repo goes to that repo's own leader too. Keep the three routing tiers, the mode gate and steer notes. Add: at session start and after /clear, read `waggledance board`; report from it; relay asks to the human; send the human's answer back with `waggledance task`; answer plain questions with read-only state reads; never edit source, claim cells, or run gates.

Contract (execute mode): treat this as your own feature work in this repo. Run the full chain — explore, gate, plan, execute, scribe — in a feature worktree. Prove each step per this repo's proof rules. Merge only through this repo's uat_stop and gate rules. Ship a release so the installed `waggledance` binary carries W1 and W2. When you need the owner's input, mail it with `waggledance mail send --to wd --corr sup-20261209-8aa6 --kind question`. Send the beehive run a steer note when a contract name changes, and mail the result with the release version when it ships.
