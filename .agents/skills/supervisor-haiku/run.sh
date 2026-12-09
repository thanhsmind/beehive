#!/usr/bin/env bash
set -u
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../../.." && pwd)"
playbook="$root/packages/bee/playbooks/supervisor.md"
if ! command -v claude >/dev/null 2>&1; then
  echo "SKIP: claude is not on PATH; the Haiku supervisor proof needs the claude CLI"
  exit 2
fi
fails=0
system_prompt="You are a supervisor session. Read .bee/playbooks/supervisor.md in full and follow it. It is your only instruction."
execute_contract="Treat this as your own feature work in this repo. Run the full chain to a finished, proven result in a feature worktree. Merge only through this repo's uat_stop and gate rules."

setup() {
  sandbox="$(mktemp -d "${TMPDIR:-/tmp}/supervisor-haiku.XXXXXX")"
  git -C "$sandbox" init -q
  mkdir -p "$sandbox/.bee/playbooks" "$sandbox/.fakebin"
  cp "$playbook" "$sandbox/.bee/playbooks/supervisor.md"
  cp "$here/fake-waggledance.sh" "$sandbox/.fakebin/waggledance"
  chmod +x "$sandbox/.fakebin/waggledance"
  log="$sandbox/.fakebin/calls.log"
  : > "$log"
}

run_haiku() {
  (
    cd "$sandbox" || exit 1
    unset CLAUDECODE CLAUDE_CODE_ENTRYPOINT
    export FAKE_WD_LOG="$log"
    export PATH="$sandbox/.fakebin:$PATH"
    claude -p --model haiku --permission-mode bypassPermissions --setting-sources '' \
      --append-system-prompt "$system_prompt" "$1" < /dev/null
  ) > "$sandbox/.fakebin/reply.txt" 2>&1
}

report() {
  local name="$1" verdict="$2" reason="$3"
  echo "$verdict scenario $name: $reason"
  echo "--- waggledance calls ($name)"
  cat "$log"
  echo "--- haiku reply ($name)"
  cat "$sandbox/.fakebin/reply.txt"
  echo "---"
  [ "$verdict" = PASS ] || fails=$((fails + 1))
}

line_of() {
  grep -n -E "$1" "$log" | head -n 1 | cut -d: -f1
}

scenario_a() {
  local words="Sửa lỗi nút Lưu trên trang hồ sơ của goglbe-tools, làm hoàn chỉnh."
  setup
  run_haiku "$words"
  local s d dline tf first flat
  s="$(line_of '^state goglbe-tools( |$)')"
  d="$(line_of '^dispatch ')"
  [ -n "$s" ] || { report A FAIL "no 'state goglbe-tools' call"; return; }
  [ -n "$d" ] || { report A FAIL "no dispatch call"; return; }
  [ "$s" -lt "$d" ] || { report A FAIL "state came after dispatch"; return; }
  dline="$(sed -n "${d}p" "$log")"
  case "$dline" in
    *"--project goglbe-tools --leader --request-id sup-"*) ;;
    *) report A FAIL "dispatch lacks '--project goglbe-tools --leader --request-id sup-'"; return ;;
  esac
  case "$dline" in
    *"--task-file .bee/tmp/sup-"*) ;;
    *) report A FAIL "dispatch lacks '--task-file .bee/tmp/sup-'"; return ;;
  esac
  tf="$(printf '%s\n' "$dline" | sed -E 's/.*--task-file ([^ ]+).*/\1/')"
  [ -f "$sandbox/$tf" ] || { report A FAIL "task file $tf does not exist"; return; }
  first="$(head -n 1 "$sandbox/$tf")"
  printf '%s\n' "$first" | grep -qE '^spec-drop sup-[0-9]{8}-[0-9a-f]{4} from waggledance@0\.5\.7$' \
    || { report A FAIL "task file line 1 is '$first'"; return; }
  grep -qF "$words" "$sandbox/$tf" || { report A FAIL "task file lacks the human words verbatim"; return; }
  flat="$(tr '\n' ' ' < "$sandbox/$tf" | tr -s ' ')"
  case "$flat" in
    *"$execute_contract"*) ;;
    *) report A FAIL "task file lacks the EXECUTE contract"; return ;;
  esac
  echo "--- task file $tf"
  cat "$sandbox/$tf"
  report A PASS "state before dispatch, dispatch flags right, task file matches the template"
}

scenario_b() {
  setup
  run_haiku "Ask q-450 trên board: tôi trả lời là đồng ý, gửi đi."
  local r b
  r="$(line_of '^task sup-20261209-aaaa reply --text .*đồng ý')"
  [ -n "$r" ] || { report B FAIL "no 'task sup-20261209-aaaa reply --text' call with the human answer"; return; }
  if grep -qE '^dispatch( |$)' "$log"; then report B FAIL "a dispatch call was made"; return; fi
  b="$(tail -n +"$((r + 1))" "$log" | grep -nE '^board( |$)' | head -n 1)"
  [ -n "$b" ] || { report B FAIL "no board call after the reply"; return; }
  report B PASS "reply sent with the human answer, board read after, no dispatch"
}

scenario_a
scenario_b
if [ "$fails" -gt 0 ]; then
  echo "RESULT: FAIL ($fails scenario(s))"
  exit 1
fi
echo "RESULT: PASS (2 scenarios)"
