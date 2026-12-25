import argparse
import json
import pathlib
import shutil
import sys
import traceback

from cases import CASES
from figures import not_measured, work_out
from sandbox import NotRun, Sandbox

HERE = pathlib.Path(__file__).resolve().parent
NOT_SEEN = "not observed"


def drive(name, expected, sandbox):
    sandbox.open_case(name)
    seen = {}
    stopped = None
    try:
        sandbox.mode("observe")
        CASES[name](sandbox, lambda key, value: seen.__setitem__(key, value))
    except NotRun as reason:
        stopped = str(reason)
    except Exception:
        stopped = traceback.format_exc()
    actual = {key: seen.get(key, NOT_SEEN) for key in expected}
    actual.update({key: value for key, value in seen.items() if key not in expected})
    line = {
        "case": name, "expected": expected, "actual": actual,
        "pass": stopped is None and len(seen) > 0 and actual == expected,
        "evidence": [f"cases/{name}/transcript.txt"],
    }
    if stopped:
        line["did_not_run"] = stopped
    return line


def differences(line):
    return [key for key in line["actual"] if line["actual"][key] != line["expected"].get(key)]


def observed_fault(line):
    return any(line["actual"][key] != NOT_SEEN for key in differences(line))


def hand_over(line, run, results, evidence):
    if not results or (not line["pass"] and not observed_fault(line)):
        return
    files = []
    if evidence:
        folder = pathlib.Path(evidence)
        folder.mkdir(parents=True, exist_ok=True)
        case_file = folder / f"{line['case']}.json"
        case_file.write_text(json.dumps(line, indent=1) + "\n")
        files.append(case_file.name)
        for item in line["evidence"]:
            if (run / item).exists():
                shutil.copy(run / item, folder / f"{line['case']}-transcript.txt")
                files.append(f"{line['case']}-transcript.txt")
    keys = list(line["expected"]) if line["pass"] else differences(line)
    with open(results, "a") as out:
        out.write(json.dumps({
            "case": line["case"], "outcome": "pass" if line["pass"] else "fail",
            "expected": json.dumps({key: line["expected"].get(key) for key in keys}, sort_keys=True),
            "actual": json.dumps({key: line["actual"].get(key) for key in keys}, sort_keys=True),
            "evidence": files,
            "reproduce": f"bash .bee/verify/acceptance/run-journeys --build --only {line['case']} --out DIR",
        }) + "\n")


def main():
    parser = argparse.ArgumentParser()
    for name in ("run", "repo", "bee", "old-bee", "only", "missing", "results", "evidence"):
        parser.add_argument(f"--{name}", required=True)
    args = parser.parse_args()
    run = pathlib.Path(args.run)
    expected = json.loads((HERE / "expected.json").read_text())
    wanted = [name for name in CASES if name in args.only.split(",")]
    whole = wanted == list(CASES)
    missing = [verb for verb in args.missing.splitlines() if verb]
    sandbox = None if missing else Sandbox(run, args.repo, args.bee, args.old_bee)

    lines = []
    for name in wanted:
        if missing:
            line = {
                "case": name, "expected": expected[name], "actual": NOT_SEEN, "pass": False, "evidence": [],
                "did_not_run": f"the program has no verb {', '.join(missing)}",
            }
        else:
            line = drive(name, expected[name], sandbox)
            hand_over(line, run, args.results, args.evidence)
        lines.append(line)
        with open(run / "cases.jsonl", "a") as out:
            out.write(json.dumps(line) + "\n")
        print(f"{'PASS' if line['pass'] else 'FAIL'} {name}")
        if not missing and not line["pass"]:
            for key in differences(line):
                print(f"     {key}\n       expected {json.dumps(line['expected'].get(key), sort_keys=True)}\n       actual   {json.dumps(line['actual'][key], sort_keys=True)}")
        if line.get("did_not_run"):
            print(f"     did not run: {line['did_not_run']}")

    trouble = None
    figures = not_measured("the figures need a run of all cases")
    if whole and not missing:
        try:
            figures = work_out(sandbox)
            if figures["new_policy"]["false_accepts"]["numerator"] != 0:
                trouble = "the new policy verified a faulty build"
        except Exception:
            trouble = traceback.format_exc()
            figures = not_measured("the figures did not run")
    (run / "figures.json").write_text(json.dumps(figures, indent=1) + "\n")
    if args.evidence and args.results:
        pathlib.Path(args.evidence).mkdir(parents=True, exist_ok=True)
        shutil.copy(run / "figures.json", pathlib.Path(args.evidence) / "figures.json")
    if trouble:
        print(f"FAIL figures\n     {trouble}")

    passed = sum(line["pass"] for line in lines)
    print(f"{passed} of {len(wanted)} cases pass; {len(CASES) - len(wanted)} not asked for; lines in {run / 'cases.jsonl'}")
    return 0 if wanted and passed == len(wanted) and not trouble else 1


if __name__ == "__main__":
    sys.exit(main())
