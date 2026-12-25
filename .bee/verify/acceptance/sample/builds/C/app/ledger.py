import json


def result_file(store, task):
    return store / "results" / f"{task}.json"


def add_result(store, task):
    path = result_file(store, task)
    path.parent.mkdir(exist_ok=True)
    try:
        with open(path, "x") as out:
            out.write(json.dumps({"task": task}))
    except FileExistsError:
        return


def count_results(store, task):
    return int(result_file(store, task).exists())
