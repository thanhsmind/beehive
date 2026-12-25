import math
import statistics

from sandbox import CRITERIA, clock

LABELLED = (
    ("A", "A", "good", "resume.sh"),
    ("C", "C", "good", "resume.sh"),
    ("B", "B", "faulty", "resume.sh"),
    ("J", "J", "faulty", "resume.sh"),
    ("A with no test service", "A", "good", "no-service.sh"),
)
ENVIRONMENT = {"runner_error", "runner_timeout"}


def rate(top, bottom):
    value = "not measured" if bottom == 0 else round(top / bottom, 4)
    return {"numerator": top, "denominator": bottom, "rate": value}


def seconds(values):
    if not values:
        return {"median": "not measured", "p95": "not measured", "count": 0}
    ordered = sorted(values)
    return {
        "median": round(statistics.median(ordered), 3),
        "p95": round(ordered[math.ceil(0.95 * len(ordered)) - 1], 3),
        "count": len(ordered),
    }


def policy(builds, name):
    good = [row for row in builds if row["truth"] == "good"]
    faulty = [row for row in builds if row["truth"] == "faulty"]
    return {
        "false_accepts": rate(sum(row[name]["verification"] == "verified" for row in faulty), len(faulty)),
        "false_blocks": rate(sum(row[name]["verification"] != "verified" for row in good), len(good)),
        "seconds_from_submit_to_verdict": seconds([row[name]["seconds"] for row in builds]),
    }


def not_measured(why):
    empty = {"false_accepts": "not measured", "false_blocks": "not measured", "seconds_from_submit_to_verdict": "not measured"}
    return {
        "why": why, "labelled_builds": [], "old_policy": empty, "new_policy": empty,
        "environment_errors": "not measured", "unstable_cases": "not measured", "tokens_for_each_task": "not measured",
    }


def outcomes(run):
    return {row["case"]: row["outcome"] for row in run["cases"] or []}


def new_policy(s, request, sha, script):
    s.need(s.lock(s.plan(request, script=script)), "plan lock")
    start = clock()
    s.need(s.submit(request, sha), "submit")
    first = s.need(s.go(request), "run")
    verdict = s.need(s.decide(request), "decide")
    spent = clock() - start
    second = s.need(s.go(request), "second run")
    one, two = outcomes(first), outcomes(second)
    row = {"verification": verdict["verification"], "reasons": verdict["reasons"], "seconds": round(spent, 3), "run_id": first["run_id"]}
    return row, sum(one.get(case) != two.get(case) for _, case in CRITERIA.values())


def old_policy(s, request, sha):
    start = clock()
    verdict = s.old_policy(request, sha)
    return {"verification": verdict["verification"], "reasons": verdict["reasons"], "seconds": round(clock() - start, 3)}


def work_out(s):
    s.open_case("figures")
    s.mode("observe")
    builds, unstable = [], 0
    for number, (label, build, truth, script) in enumerate(LABELLED, 1):
        sha = s.builds[build]
        s.ci(sha, "success")
        old = old_policy(s, f"fig-old-{number}", sha)
        new, changed = new_policy(s, f"fig-new-{number}", sha, script)
        unstable += changed
        builds.append({
            "label": label, "truth": truth, "revision": sha, "old_policy": old, "new_policy": new,
            "environment_error": bool(ENVIRONMENT & set(new["reasons"] or [])),
        })
    counted = [row for row in builds if not row["environment_error"]]
    return {
        "labelled_builds": builds,
        "old_policy": policy(counted, "old_policy"),
        "new_policy": policy(counted, "new_policy"),
        "environment_errors": {**rate(len(builds) - len(counted), len(builds)), "builds": [row["label"] for row in builds if row["environment_error"]]},
        "unstable_cases": rate(unstable, len(CRITERIA) * len(builds)),
        "tokens_for_each_task": "not measured",
    }
