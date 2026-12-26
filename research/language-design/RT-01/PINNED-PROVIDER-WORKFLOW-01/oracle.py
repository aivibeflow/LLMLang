"""Independent business relation and native provider/caller observation."""
import argparse
import ctypes
from itertools import product
import json
from pathlib import Path


HERE = Path(__file__).resolve().parent
TASKS = json.loads((HERE / "tasks.json").read_bytes())
CASE = {task["id"]:task for roster in TASKS.values() for task in roster}


def rebate(case,gross,member=False):
    store = case["amount"] if gross>=case["threshold"] else 0
    loyalty = min(gross//case["divisor"],case["cap"]) if member else 0
    return max(store,loyalty)


def expected(case,unit,quantity,member=False):
    gross = unit*quantity
    return gross-rebate(case,gross,member)


def audit(case,path,name,domain):
    library = ctypes.CDLL(str(path))
    function = getattr(library,"llmlang_c_"+name)
    opt = (ctypes.c_bool,) if case["family"] == "T04" else ()
    choices = (False,True) if opt else (False,)
    if domain == "quote":
        function.argtypes = (ctypes.c_int64,ctypes.c_int64)+opt
        roster = product(range(2001),range(1,21),choices)
        reference = expected
    else:
        function.argtypes = (ctypes.c_int64,)+opt
        roster = product(range(40001),choices)
        reference = rebate
    function.restype = ctypes.c_int64
    examined,failures,initial = 0,0,None
    for row in roster:
        actual,goal = function(*(row if opt else row[:-1])),reference(case,*row)
        examined += 1
        if actual != goal:
            failures += 1
            initial = initial or [list(row),goal,actual]
    return {"examined":examined,"mismatches":failures,"first_mismatch":initial}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("case",choices=CASE)
    parser.add_argument("library",type=Path)
    parser.add_argument("name",choices=("quote","helper_probe"))
    args = parser.parse_args()
    print(json.dumps(audit(CASE[args.case],args.library,args.name,"quote" if args.name=="quote" else "helper")))


if __name__ == "__main__":
    main()
