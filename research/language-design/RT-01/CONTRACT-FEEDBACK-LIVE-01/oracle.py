"""Independent bounded business relation and candidate checks."""
from itertools import product


INPUTS = tuple(product(range(21),range(1,21)))


def expected(available,quantity,floor):
    # Preserve stock on shortage. A policy buffer reserves that many items.
    return available-quantity if available-quantity >= floor else available


def body_value(fields,available,quantity):
    remaining = available-quantity
    floor = int(fields["floor"])
    border = fields["boundary"]
    allowed = border == "always" or (remaining >= floor if border == "inclusive" else remaining > floor)
    outcome = fields["on success"] if allowed else fields["on shortage"]
    return {"debit":remaining,"keep":available,"zero":0}[outcome]


def body_observations(fields,floor):
    mismatches = [[a,q,expected(a,q,floor),body_value(fields,a,q)] for a,q in INPUTS
                  if expected(a,q,floor) != body_value(fields,a,q)]
    return {"input_count":len(INPUTS),"mismatches":len(mismatches),"first_mismatch":next(iter(mismatches),None)}


def contract_observations(fields,floor):
    missing, weak, strict = [], [], []
    for a,q in INPUTS:
        target = expected(a,q,floor)
        if q > int(fields["max quantity"]):
            missing.append([a,q])
            continue
        remainder = a-q
        allowed = remainder >= floor if fields["boundary"] == "inclusive" else remainder > floor
        output = fields["on success"] if allowed else fields["on shortage"]
        if output == "free":
            weak.append([a,q,target,target+1])
        else:
            found = {"debit":remainder,"keep":a,"zero":0}[output]
            if found != target:
                weak.append([a,q,target,found])
                strict.append([a,q,target,found])
    return {"missing":len(missing),"overpermitted":len(weak),"excluded_required":len(strict),
            "first_missing":next(iter(missing),None),"first_overpermitted":next(iter(weak),None),
            "first_excluded":next(iter(strict),None),"aligned":not (missing or weak or strict)}


def compare_edits(first,final,floor):
    repaired, regressed = 0,0
    for a,q in INPUTS:
        goal = expected(a,q,floor)
        before,after = body_value(first,a,q) == goal,body_value(final,a,q) == goal
        repaired += not before and after
        regressed += before and not after
    return {"input_repairs":repaired,"input_regressions":regressed}


def detection(fields,floor,status,witnesses):
    count = body_observations(fields,floor)["mismatches"]
    if count == 0:
        return "clean"
    for witness in witnesses:
        a,q = (int(witness["arguments"][name]) for name in ("a","q"))
        if (a,q) in INPUTS and body_value(fields,a,q) == int(witness["observed_outcome"]["value"]) != expected(a,q,floor):
            return "detected"
    return "escaped" if status == "VERIFIED" else "unknown"
