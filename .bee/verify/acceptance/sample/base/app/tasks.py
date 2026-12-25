import argparse
import json
import os
import pathlib
import signal
import sys

import ledger


def state_file(store, task):
    return store / f"{task}.state"


def finish(store, task):
    ledger.add_result(store, task)


def start(store, task, interrupt):
    state_file(store, task).write_text("running")
    finish(store, task)
    if interrupt:
        os.kill(os.getpid(), signal.SIGKILL)
    state_file(store, task).write_text("done")


def resume(store, task):
    state = state_file(store, task)
    if not state.exists():
        print(f"no task {task}", file=sys.stderr)
        return 3
    if state.read_text() == "running":
        finish(store, task)
        state.write_text("done")
    return 0


def results(store, task):
    state = state_file(store, task)
    print(json.dumps({
        "task": task,
        "state": state.read_text() if state.exists() else "absent",
        "results": ledger.count_results(store, task),
    }))


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--store", required=True, type=pathlib.Path)
    verbs = parser.add_subparsers(dest="verb", required=True)
    verbs.add_parser("start").add_argument("task")
    verbs.choices["start"].add_argument("--interrupt", action="store_true")
    verbs.add_parser("resume").add_argument("task")
    verbs.add_parser("results").add_argument("task")
    args = parser.parse_args()
    args.store.mkdir(parents=True, exist_ok=True)
    if args.verb == "start":
        start(args.store, args.task, args.interrupt)
        return 0
    if args.verb == "resume":
        return resume(args.store, args.task)
    results(args.store, args.task)
    return 0


if __name__ == "__main__":
    sys.exit(main())
