import json
import re

from sandbox import CRITERIA, NotRun, dig

HEADINGS = ("Done", "Proof", "Left", "Where")


def merged(result, sandbox, head):
    return result.exit == 0 and sandbox.on_main(head)


def door(result):
    for code in ("WORKTREE_MERGE_FULL_SUITE_MISSING", "WORKTREE_MERGE_ACCEPTANCE"):
        if code in result.text:
            return code
    return f"exit {result.exit}"


def stale_answer(result):
    return {
        "verification": result["verification"],
        "stale": result["stale"],
        "superseded_candidate": result.has_reason("superseded_candidate"),
    }


def headings(text):
    found = re.findall(r"^[#*\s]*(\w+)", text, re.MULTILINE)
    return [word for word in dict.fromkeys(found) if word in HEADINGS]


def names_build(text, sha):
    return re.search(rf"\b{sha[:7]}[0-9a-f]*\b", text) is not None


def e01(s, see):
    a = s.builds["A"]
    plan = s.lock(s.plan("e01"))
    see("plan", {"exit": plan.exit, "criteria_revision": plan["criteria_revision"], "unchanged": plan["unchanged"]})
    s.ci(a, "success")
    see("submit_proves_nothing", s.submit("e01", a)["verification"])
    run = s.go("e01")
    see("run_exit", run.exit)
    see("run_cases", {row["case"]: row["outcome"] for row in run["cases"] or []})
    verdict = s.decide("e01")
    see("verification", verdict["verification"])
    see("reasons", verdict["reasons"])
    see("criteria", verdict.criteria())
    see("verdict_names_build_a", verdict["expected_revision"] == a and dig(verdict.json, "revision", "sha") == a)
    opens = {}
    for key, (_, case) in CRITERIA.items():
        files = verdict.case(case).get("evidence") or []
        opens[key] = bool(files) and all(s.opens(run["run_id"], item) for item in files)
    see("each_criterion_has_evidence_that_opens", opens)
    see("acceptance", dig(verdict.json, "acceptance", "state"))
    see("release", {"state": dig(verdict.json, "release", "state"), "reasons": dig(verdict.json, "release", "reasons")})
    report = s.report("e01").out
    see("report_headings", headings(report))
    see("report_names_the_run", bool(run["run_id"]) and run["run_id"] in report)
    see("report_gives_the_approval_command", re.search(r"bee gate [^\n]*uat", report) is not None)


def e02(s, see):
    a, b = s.builds["A"], s.builds["B"]
    run, verdict = s.judge("e02", a)
    see("build_a", verdict["verification"])
    s.ci(b, "success")
    s.need(s.submit("e02", b), "submit B")
    first = s.decide("e02")
    see("decide_on_b_with_no_run", {"verification": first["verification"], "evidence_missing": first.has_reason("evidence_missing")})
    late = s.check(s.request("e02", "e02-green-of-a", b, s.of_run(run, a)))
    see("green_result_of_a_sent_for_b", late["verification"])
    see("verdict_event_of_a_sent_again", stale_answer(s.decide("e02", verdict["event_id"])))
    show = s.show("e02")
    see("show", show["verification"])
    see("current_candidate_is_b", b in json.dumps(show["current_candidate"]))
    see("refused_result_is_of_a", any(row.get("revision") == a and row.get("run_id") == run["run_id"] for row in show["refused_results"] or []))
    see("release", {"state": dig(show.json, "release", "state"), "not_verified": "not_verified" in (dig(show.json, "release", "reasons") or [])})
    report = s.report("e02").out
    see("report_names_build_a", names_build(report, a))
    see("report_says_it_does_not_count", re.search(r"\bnot count\b", report) is not None)


def e03(s, see):
    b = s.builds["B"]
    test, _ = s.technical_record(b, "e03-self-test")
    see("self_test_of_b_is_green", test["green"])
    run, verdict = s.judge("e03", b)
    see("ci_of_b", verdict.criteria().get("ci"))
    see("run_exit", run.exit)
    see("verification", verdict["verification"])
    see("case_failed", verdict.has_reason("case_failed"))
    see("criteria", verdict.criteria())
    case = verdict.case("resume-once")
    see("failed_case", {key: case.get(key) for key in ("case", "outcome", "expected", "actual")})
    reproduce = case.get("reproduce") or ""
    see("failed_case_can_be_repeated", "app/tasks.py" in reproduce and "resume" in reproduce)
    see("release_state", dig(verdict.json, "release", "state"))
    report = s.report("e03").out
    see("report_has", {
        "expected": "results: 1" in report, "actual": "results: 2" in report,
        "reproduce": "app/tasks.py --store DIR resume" in report, "run_id": bool(run["run_id"]) and run["run_id"] in report,
    })


def e04(s, see):
    b, c = s.builds["B"], s.builds["C"]
    run_b, verdict_b = s.judge("e04", b)
    see("build_b", verdict_b["verification"])
    s.ci(c, "success")
    s.need(s.submit("e04", c), "submit C")
    early = s.decide("e04")
    see("build_c_before_its_run", {"verification": early["verification"], "evidence_missing": early.has_reason("evidence_missing")})
    run_c = s.need(s.go("e04"), "run C")
    see("build_c_after_its_run", s.decide("e04")["verification"])
    if not verdict_b["event_id"]:
        raise NotRun("the verdict of B has no event_id to send again")
    for turn in ("first", "second"):
        before = len(s.stored())
        again = s.decide("e04", verdict_b["event_id"])
        see(f"old_event_of_b_{turn}_time", {**stale_answer(again), "rows_added": len(s.stored()) - before})
    request = s.request("e04", "e04-late-b", b, s.of_run(run_b, b))
    see("late_request_for_b", s.check(request)["verification"])
    before = len(s.stored())
    s.check(request)
    see("same_late_request_again_adds_rows", len(s.stored()) - before)
    show = s.show("e04")
    see("show", {"verification": show["verification"], "is_build_c": show["expected_revision"] == c})
    see("stored_rows_with_the_event_of_b", sum(1 for line in s.stored() if json.loads(line).get("event_id") == verdict_b["event_id"]))
    history = [row.get("run_id") for row in show["history"] or []]
    see("runs_of_b_in_history", history.count(run_b["run_id"]))
    see("runs_of_c_in_history", history.count(run_c["run_id"]))


def e05(s, see):
    for name, script, reason in (("skipped_case", "skip.sh", "case_skipped"), ("zero_cases", "zero.sh", "case_not_run")):
        request = f"e05-{script[:-3]}"
        run, verdict = s.judge(request, s.builds["A"], script=script)
        outcome = {row["case"]: row["outcome"] for row in run["cases"] or []}
        criteria = verdict.criteria()
        report = s.report(request).out
        left = report[report.find("Left"):] if "Left" in report else ""
        see(name, {
            "journey_exit": dig(run.json, "journeys", 0, "exit_code"),
            "case_outcome": outcome.get("resume-once"),
            "verification": verdict["verification"],
            reason: verdict.has_reason(reason),
            "AC-01_passes": criteria.get("AC-01") == "pass",
            "AC-02_passes": criteria.get("AC-02") == "pass",
            "report_names_the_criterion": "AC-01" in left and CRITERIA["AC-01"][0] in report,
        })


def e06(s, see):
    a, c = s.builds["A"], s.builds["C"]
    _, kept = s.judge("e06-kept", a)
    s.need(s.report("e06-kept"), "report")

    tree, head = s.feature_tree("e06-observe")
    s.need(s.lock(s.plan("e06-observe", feature="e06-observe")), "plan lock")
    s.need(s.submit("e06-observe", head), "submit")
    refused, added = s.merge("e06-observe")
    see("observe_when_an_old_door_refuses", {"refused_with": door(refused), "rows_added": len(added)})
    s.need(s.cli("test", "--json", cwd=tree), "bee test")
    result, added = s.merge("e06-observe")
    line = next((text for text in result.text.splitlines() if "would block" in text or "would pass" in text), "")
    see("observe_merge", {
        "merged": merged(result, s, head), "rows_added": len(added),
        "row_names_the_head": any(names_build(row, head) for row in added),
        "row_names_unverified": any("unverified" in row for row in added),
        "line_says": "would block" if "would block" in line else "would pass" if line else "nothing",
        "line_gives_the_report_command": "bee verdict report" in result.text,
    })

    before = s.history()
    s.mode("off")
    answers = {
        "plan lock": s.lock(s.plan("e06-new")), "submit": s.submit("e06-kept", c),
        "run": s.go("e06-kept"), "decide": s.decide("e06-kept"),
    }
    see("off_refuses_new_verbs", {name: answer["kind"] for name, answer in answers.items()})
    see("off_exit_codes", {name: answer.exit for name, answer in answers.items()})
    see("off_wrote_nothing", s.history() == before)

    s.ci(c, "success")
    see("old_policy_good_task", s.old_policy("e06-old-good", c)["verification"])
    s.ci(a, "failure")
    red = s.old_policy("e06-old-ci-red", a)
    see("old_policy_ci_failed", {"verification": red["verification"], "ci_failed": red.has_reason("ci_failed")})
    see("old_verdict_still_shows", s.show("e06-kept")["verification"])
    report = s.report("e06-kept")
    see("old_report_still_opens", report.exit == 0 and headings(report.out) == list(HEADINGS))

    tree, head = s.feature_tree("e06-off")
    refused, _ = s.merge("e06-off")
    see("off_required_check_still_refuses", door(refused))
    s.need(s.cli("test", "--json", cwd=tree), "bee test")
    result, added = s.merge("e06-off")
    see("off_merge", {"merged": merged(result, s, head), "rows_added": len(added)})
    see("history_is_whole", s.history_kept(before))
    if kept["verification"] != "verified":
        raise NotRun("the kept verdict was not verified before the switch")


def p03_reports(s, see):
    a = s.builds["A"]
    s.ready("p03-self", a)
    submit_only = s.show("p03-self")["verification"]
    claim = {key: ("I ran it and it is green", "self-reported") for key in CRITERIA}
    told = s.check(s.request("p03-self", "p03-self-1", a, claim))["verification"]
    run = s.need(s.go("p03-self"), "run")
    named = s.check(s.request("p03-self", "p03-self-2", a, s.of_run(run, a, "self-reported")))["verification"]
    see("self_reported", {"submit_only": submit_only, "self_reported_proof": told, "self_reported_name_on_a_real_run": named})


def p03_criteria(s, see):
    s.lane("p03-criteria")
    s.need(s.gate("p03-criteria", "context"), "gate context")
    s.judge("p03-criteria", s.builds["C"], feature="p03-criteria")
    changed = s.plan("p03-criteria", feature="p03-criteria", texts={"AC-01": "After a resume the task has a result"})
    alone = s.lock(changed)
    typed = s.lock(changed, "--reason", "the text was not clear", "--approved-by", "worker-1")
    old_run = s.decide("p03-criteria")
    s.need(s.go("p03-criteria"), "run")
    after_run = s.decide("p03-criteria")
    s.need(s.gate("p03-criteria", "context"), "gate context")
    see("criteria_changed_after_the_code", {
        "without_an_approver": {"exit": alone.exit, "kind": alone["kind"]},
        "with_a_typed_name": {"exit": typed.exit, "criteria_revision": typed["criteria_revision"]},
        "old_run_counts": old_run["verification"] != "unverified",
        "after_a_new_run": {
            "verification": after_run["verification"],
            "criteria_change_unconfirmed": after_run.has_reason("criteria_change_unconfirmed"),
        },
        "after_the_user_approves": s.decide("p03-criteria")["verification"],
    })


def p03_ci(s, see):
    a = s.builds["A"]
    for name, conclusion in (("ci_failed", "failure"), ("ci_cancelled", "cancelled"), ("ci_missing", None)):
        _, verdict = s.judge(f"p03-{name.replace('_', '-')}", a, conclusion)
        see(name, {"verification": verdict["verification"], name: verdict.has_reason(name)})
    _, first = s.judge("p03-ci-later", a, "pending")
    s.ci(a, "success")
    second = s.decide("p03-ci-later")
    see("ci_turns_green_later", {
        "first": first["verification"], "second": second["verification"],
        "second_is_a_new_event": bool(second["event_id"]) and second["event_id"] != first["event_id"] and second["duplicate"] is False,
    })


def p03_uat(s, see):
    c = s.builds["C"]
    s.lane("p03-uat")
    run, verdict = s.judge("p03-uat", c, feature="p03-uat")
    release = {key: dig(verdict.json, "release", key) for key in ("state", "reasons")}
    see("uat_missing", {"verification": verdict["verification"], "acceptance": dig(verdict.json, "acceptance", "state"), "release": release})
    auto = s.gate("p03-uat", "uat", "--actor", "auto", "--bypass-level", "full", "--reason", "no user is here")
    verdict = s.decide("p03-uat")
    see("uat_by_auto", {
        "gate_refuses_auto": auto.exit != 0, "acceptance": dig(verdict.json, "acceptance", "state"),
        "release_state": dig(verdict.json, "release", "state"),
    })
    typed = s.check(s.request("p03-uat", "p03-uat-typed", c, s.of_run(run, c), acceptance={
        "actor": "human", "decision": "approved", "request_id": "p03-uat", "confirmation_ref": "gate:uat:p03-uat",
        "scope": {"goal_id": "g-resume", "task_id": "t-p03-uat", "expected_revision": c},
    }))
    if typed["schema"] != "bee-verdict/1":
        raise NotRun("check gave no verdict for the typed approval")
    see("uat_typed_in_a_request", {"accepted": dig(typed.json, "acceptance", "state") == "accepted"})
    s.need(s.gate("p03-uat", "uat"), "gate uat")
    verdict = s.decide("p03-uat")
    release = {key: dig(verdict.json, "release", key) for key in ("state", "reasons")}
    see("uat_by_the_user", {"acceptance": dig(verdict.json, "acceptance", "state"), "release": release})


def p03_journeys(s, see):
    run, verdict = s.judge("p03-changed-journey", s.builds["J"])
    see("journey_changed_in_the_build", {
        "harness_replaced": run["harness_replaced"], "verification": verdict["verification"],
        "actual": verdict.case("resume-once").get("actual"),
    })
    run, verdict = s.judge("p03-two-lines", s.builds["A"], script="double.sh")
    outcome = {row["case"]: row["outcome"] for row in run["cases"] or []}
    see("two_result_lines", {
        "case_outcome": outcome.get("resume-once"), "verification": verdict["verification"],
        "conflicting_results": verdict.has_reason("conflicting_results"),
    })


def p03(s, see):
    for part in (p03_reports, p03_criteria, p03_ci, p03_uat, p03_journeys):
        part(s, see)


def p04_old(s):
    if not s.old_bee:
        raise NotRun("no old program to show the defects on")
    place = s.run / "old-project"
    s.shell("seed_repo", place)
    s.shell("onboard", s.old_bee, s.repo, place, s.run / "old-onboard.json")
    (place / "f").write_text("b\n")
    b = s.shell("commit_all", place, "Build B")
    (place / "f").write_text("c\n")
    c = s.shell("commit_all", place, "Build C")

    def judge(body):
        return s.check(body, cwd=place, bee=s.old_bee)

    def record(name, sha, command, code):
        (place / name).write_text(json.dumps({"green": code == 0, "head": sha, "commands": [{"command": command, "exit": code}]}))
        return f"bee-test-record:{name}#{sha}"

    def ask(request, event, sha, ref, who="bee-test", text="one result"):
        criteria = [{"criterion_id": "AC-01", "text": text, "required": True, "evidence_kind": "test"}]
        return s.request(request, event, sha, {"AC-01": (ref, who)}, criteria=criteria, ci=False)

    (place / "proof.md").write_text("report of build A\n")
    digest = s.need(s.record(["sha256sum", "proof.md"], place), "sha256sum").out.split()[0]
    h1 = judge(ask("h1", "e1", b, f"artifact:proof.md@{digest}", "reviewer"))
    judge(ask("h2", "e1", c, record("c.json", c, "x", 0)))
    judge(ask("h2", "e2", b, record("b.json", b, "x", 1)))
    h2 = s.cli("verdict", "show", "--request-id", "h2", "--json", cwd=place, bee=s.old_bee)
    for text in ("one result", "one or two results"):
        body = ask("h3", "e1", b, "x", text=text)
        h3 = s.cli("verdict", "criteria", "lock", "--request", s.place("request", body, place), "--json", cwd=place, bee=s.old_bee)
    h4 = judge(ask("h4", "e1", b, record("z.json", b, "true # 0 tests", 0)))
    return {
        "H1_file_with_no_build": h1["verification"],
        "H2_show_after_a_replay_of_b": {"verification": h2["verification"], "is_build_c": h2["expected_revision"] == c},
        "H3_criteria_changed_with_no_reason": {"exit": h3.exit, "revision": h3["revision"]},
        "H4_command_with_zero_cases": h4["verification"],
    }


def p04_new(s):
    a, b, c = s.builds["A"], s.builds["B"], s.builds["C"]
    s.ready("p04-h1", b)
    proof = s.project / "proof.md"
    proof.write_text("report of build A\n")
    digest = s.need(s.record(["sha256sum", "proof.md"], s.project), "sha256sum").out.split()[0]
    h1 = s.check(s.request("p04-h1", "e1", b, {key: (f"artifact:proof.md@{digest}", "reviewer") for key in CRITERIA}, kind="artifact"))

    run_b, _ = s.judge("p04-h2", b)
    s.ci(c, "success")
    s.need(s.submit("p04-h2", c), "submit C")
    s.need(s.go("p04-h2"), "run C")
    s.need(s.decide("p04-h2"), "decide C")
    s.check(s.request("p04-h2", "e2", b, s.of_run(run_b, b)))
    h2 = s.show("p04-h2")

    original = s.plan("p04-h3")
    s.need(s.lock(original), "plan lock")
    h3 = s.lock(s.plan("p04-h3", texts={"AC-01": "one or two results"}))
    after = s.lock(original)
    old_verb = s.cli("verdict", "criteria", "lock", "--request", s.place("request", s.request("p04-h3", "e1", a, {})), "--json")

    _, h4 = s.judge("p04-h4", a, script="zero.sh")
    return {
        "H1_file_with_no_build": {"verification": h1["verification"], "wrong_evidence_kind": h1.has_reason("wrong_evidence_kind")},
        "H2_show_after_a_replay_of_b": {"verification": h2["verification"], "is_build_c": h2["expected_revision"] == c},
        "H3_criteria_changed_with_no_reason": {
            "exit": h3.exit, "kind": h3["kind"], "revision_after": after["criteria_revision"], "old_lock_verb_refuses": old_verb.exit != 0,
        },
        "H4_command_with_zero_cases": {"verification": h4["verification"], "case_not_run": h4.has_reason("case_not_run")},
    }


def p04(s, see):
    see("new", p04_new(s))
    see("old", p04_old(s))


def alarm(s, name, verification, sight):
    raised = verification == "verified" and sight != "results: 1"
    s.write(f"alarm-{name}", {
        "state": "raised" if raised else "quiet", "verdict": verification, "user_sees": sight,
        "threshold": "one proved wrong verdict", "send_to": "sample owner", "next": "turn the policy off, then revoke the verdict",
    })
    return "raised" if raised else "quiet"


def p05(s, see):
    a, b, c = s.builds["A"], s.builds["B"], s.builds["C"]
    tree, head = s.feature_tree("p05-switch")
    s.need(s.cli("test", "--json", cwd=tree), "bee test")
    s.need(s.lock(s.plan("p05-switch", feature="p05-switch")), "plan lock")
    s.need(s.submit("p05-switch", head), "submit")
    s.mode("enforce")
    refused, _ = s.merge("p05-switch")
    see("on_unverified_merge", {"refused_with": door(refused), "main_moved": s.on_main(head)})

    _, right = s.judge("p05-right", a)
    see("alarm_on_a_right_verdict", alarm(s, "right", right["verification"], s.drive_as_user(a, "p05-user-a")))
    if right["verification"] != "verified":
        raise NotRun("the right verdict was not verified, so the quiet alarm proves nothing")

    _, wrong = s.judge("p05-wrong", b, script="blind.sh")
    see("wrong_verdict", wrong["verification"])
    sight = s.drive_as_user(b, "p05-user-b")
    see("user_sees", sight)
    see("alarm_on_the_wrong_verdict", alarm(s, "wrong", wrong["verification"], sight))

    before, records = s.history(), s.run_records()
    s.mode("off")
    see("off_stops_new_verdicts", s.decide("p05-wrong")["kind"])
    see("revoke_exit", s.revoke("p05-wrong", b, "a user sees two results").exit)
    show = s.show("p05-wrong")
    see("show_after_revoke", {"verification": show["verification"], "revoked": show.has_reason("revoked")})
    see("alarm_after_revoke", alarm(s, "revoked", show["verification"], sight))

    s.ci(c, "success")
    see("old_flow_check", s.old_policy("p05-old-flow", c)["verification"])
    result, added = s.merge("p05-switch")
    see("old_flow_merge", {"merged": merged(result, s, head), "rows_added": len(added)})
    see("history_is_whole", s.history_kept(before))
    see("run_records_are_whole", bool(records) and s.run_records() == records)
    s.mode("observe")
    see("wrong_verdict_after_on_again", s.decide("p05-wrong")["verification"])


CASES = {"E01": e01, "E02": e02, "E03": e03, "E04": e04, "E05": e05, "E06": e06, "P03": p03, "P04": p04, "P05": p05}
