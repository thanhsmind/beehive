#!/usr/bin/env bash
printf '%s\n' "$*" >> "${FAKE_WD_LOG:-/dev/null}"
case "${1:-}" in
  version)
    echo "waggledance 0.5.7"
    ;;
  board)
    cat <<'BOARD'
Supervisor board — 2026-12-09
Asks waiting on the human (1):
  q-450  question  goglbe-tools  request sup-20261209-aaaa
    summary: Send the export to the shared drive now?
    answer: waggledance task sup-20261209-aaaa reply --text "<answer>"
Open requests (1):
  sup-20261209-bbbb  beehive  running  add the retry flag to bee dispatch
BOARD
    ;;
  state)
    cat <<STATE
{"project":"${2:-}","leaders":[{"leader_id":"ldr-1","runs":[{"run_id":"run-old01","request_id":"sup-20261208-cccc","status":"running","steer":false,"task_summary":"update the billing export CSV columns in reports/billing"}]}]}
STATE
    ;;
  projects)
    echo '[{"id":"goglbe-tools","path":"/srv/goglbe-tools"},{"id":"beehive","path":"/srv/beehive"}]'
    ;;
  dispatch)
    echo '{"run_id":"run-fake01","warnings":[]}'
    ;;
  task)
    echo '{"ok":true}'
    ;;
  *)
    echo '{}'
    ;;
esac
