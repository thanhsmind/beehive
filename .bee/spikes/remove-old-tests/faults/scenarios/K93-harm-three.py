#!/usr/bin/env python3
import importlib.util
import pathlib

from K1_sandbox import main

spec = importlib.util.spec_from_file_location("k92", pathlib.Path(__file__).with_name("K92-harm-old.py"))
k92 = importlib.util.module_from_spec(spec)
spec.loader.exec_module(k92)


def journey(case):
    case.set("commands.test", "none")
    case.set("uat_stop", "off")
    case.save("the settings of the scenarios")
    for part in (k92.t2, k92.q3, k92.o1):
        part(case)
    case.check("allowed", "the scenarios ran", True, "", "")


main("each scenario shows the harm of one fault: T2, Q3 and O1", journey)
