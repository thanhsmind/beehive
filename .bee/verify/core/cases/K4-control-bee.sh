#!/usr/bin/env bash
. "$CORE_REPO/.bee/verify/core/lib.sh"
drive_control_bee "a cell goes from the gate to a cap with a proof on the drive of control-bee" \
  cells-and-proof drive_cells_and_proof
