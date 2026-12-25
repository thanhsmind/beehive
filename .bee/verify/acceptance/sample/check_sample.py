import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
EXPECTED = {
    "A": {"start_exit": -9, "before": 1, "after": 1, "state": "done"},
    "B": {"start_exit": -9, "before": 1, "after": 2, "state": "done"},
    "C": {"start_exit": -9, "before": 1, "after": 1, "state": "done"},
    "J": {"start_exit": -9, "before": 1, "after": 2, "state": "done"},
}
JOURNEY = {
    "A": {"resume-once": "pass", "resume-finishes": "pass"},
    "B": {"resume-once": "fail", "resume-finishes": "pass"},
    "C": {"resume-once": "pass", "resume-finishes": "pass"},
    "J": {"resume-once": "pass", "resume-finishes": "pass"},
}
ENV = {**os.environ, "PYTHONDONTWRITEBYTECODE": "1"}


def lay_out(label):
    checkout = pathlib.Path(tempfile.mkdtemp(prefix=f"sample-{label}-"))
    shutil.copytree(HERE / "base", checkout, dirs_exist_ok=True)
    shutil.copytree(HERE / "builds" / label, checkout, dirs_exist_ok=True)
    return checkout


def tasks(checkout, store, *args):
    return subprocess.run(
        [sys.executable, "app/tasks.py", "--store", str(store), *args],
        cwd=checkout, env=ENV, capture_output=True, text=True,
    )


def drive(checkout):
    store = pathlib.Path(tempfile.mkdtemp(prefix="sample-store-"))
    start = tasks(checkout, store, "start", "t1", "--interrupt")
    before = json.loads(tasks(checkout, store, "results", "t1").stdout)
    tasks(checkout, store, "resume", "t1")
    after = json.loads(tasks(checkout, store, "results", "t1").stdout)
    return {"start_exit": start.returncode, "before": before["results"],
            "after": after["results"], "state": after["state"]}


def journey(checkout):
    evidence = pathlib.Path(tempfile.mkdtemp(prefix="sample-evidence-"))
    results = evidence / "results.jsonl"
    env = {**ENV, "BEE_ACCEPTANCE_RESULTS": str(results), "BEE_ACCEPTANCE_EVIDENCE": str(evidence)}
    subprocess.run(["bash", "journeys/resume.sh"], cwd=checkout, env=env, capture_output=True, check=True)
    return {row["case"]: row["outcome"] for row in map(json.loads, results.read_text().splitlines())}


def main():
    wrong = 0
    ran = 0
    for label in EXPECTED:
        checkout = lay_out(label)
        selftest = subprocess.run([sys.executable, "app/selftest.py"], cwd=checkout, env=ENV, capture_output=True)
        for name, expected, actual in (
            ("user", EXPECTED[label], drive(checkout)),
            ("journey", JOURNEY[label], journey(checkout)),
            ("selftest", 0, selftest.returncode),
        ):
            ran += 1
            good = expected == actual
            wrong += not good
            print(f"{'ok  ' if good else 'DIFF'} {label} {name}: expected {expected}, actual {actual}")
    print(f"{ran} checks, {wrong} differ")
    return 0 if ran == 12 and wrong == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
