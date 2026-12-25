import json


def rows(store):
    path = store / "results.jsonl"
    if not path.exists():
        return []
    return [json.loads(line) for line in path.read_text().splitlines()]


def add_result(store, task):
    if count_results(store, task):
        return
    with open(store / "results.jsonl", "a") as out:
        out.write(json.dumps({"task": task}) + "\n")


def count_results(store, task):
    return sum(1 for row in rows(store) if row["task"] == task)
