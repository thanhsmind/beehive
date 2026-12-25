#!/usr/bin/env bash
. "$CORE_REPO/.bee/verify/core/lib.sh"
drive_control_bee "a worktree merges and a finished feature may close on the drive of control-bee" \
  worktree-and-close drive_worktree_and_close
