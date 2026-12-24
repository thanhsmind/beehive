#!/bin/sh
set -u

if [ "$#" -lt 2 ]; then
  echo "usage: schedule.sh <project-id> <project-root> [waggledance dispatch flags]" >&2
  exit 2
fi
project=$1
root=$2
shift 2

cd "$root" || exit 2
bee=bee
if [ -x .bee/bin/bee ]; then
  bee=./.bee/bin/bee
fi

status=0
answer=$("$bee" upkeep due --kind deep --json 2>&1) || status=$?
case $status in
  0) exit 0 ;;
  10) ;;
  *)
    printf '%s\n' "$answer" >&2
    echo "schedule.sh: bee upkeep due ended with exit $status, nothing was dispatched" >&2
    exit "$status"
    ;;
esac

exec waggledance dispatch --project "$project" --leader "$@" \
  --request-id "deep-verify-$project-$(date -u +%Y-%m-%d)" \
  --task "/bee-deep-verify"
