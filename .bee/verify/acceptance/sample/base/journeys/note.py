import json
import os
import sys

case, outcome, expected, actual, reproduce, *evidence = sys.argv[1:]
if outcome == "compare":
    outcome = "pass" if expected == actual else "fail"
with open(os.environ["BEE_ACCEPTANCE_RESULTS"], "a") as out:
    out.write(json.dumps({
        "case": case,
        "outcome": outcome,
        "expected": expected,
        "actual": actual,
        "evidence": evidence,
        "reproduce": reproduce,
    }) + "\n")
