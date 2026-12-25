#!/usr/bin/env bash
. "$CORE_REPO/.bee/verify/core/lib.sh"
drive_control_bee "the comment guard and the outward guard hold on the drives of control-bee" \
  comment-guard drive_comment_guard \
  worker-outward-guard drive_worker_outward_guard
