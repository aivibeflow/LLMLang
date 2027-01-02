"""Business evaluator. No model, verifier, renderer or generated clause imports."""
from itertools import product

INPUTS = tuple(product(range(15,21),range(5,21)))


def expected(a,q,delay,task):
    # First observation of a Held order or release of one held point.
    expired = q <= a - delay
    return int(expired if task == "T11" else not expired)


def value(fields,a,q):
    distance = a - q - int(fields["delay"])
    return int({"<":distance < 0, ">":distance > 0, "<=":distance <= 0,
                ">=":distance >= 0, "never":False, "always":True}[fields["test"]])


def errors(fields,delay,task):
    return {(a,q) for a,q in INPUTS if value(fields,a,q) != expected(a,q,delay,task)}


def alignment(fields,delay,task):
    if fields["test"] == "free":
        return {"wrong_allowed":len(INPUTS),"required_excluded":0,"example":[15,15,expected(15,15,delay,task),2]}
    bad = sorted(errors(fields,delay,task))
    return {"wrong_allowed":len(bad),"required_excluded":len(bad),
            "example":next(([a,q,expected(a,q,delay,task),value(fields,a,q)] for a,q in bad),None)}


def judge(fields,delay,task,proof):
    bad = errors(fields,delay,task)
    observed = []
    for witness in proof["witnesses"]:
        pair = tuple(int(witness["arguments"][k]) for k in ("a","q"))
        assert pair in INPUTS and witness["status"] == "confirmed-source"
        assert value(fields,*pair) == int(witness["observed_outcome"]["value"])
        observed.append(pair)
    assert proof["verified"] == (proof["status"] == "VERIFIED")
    if not bad:
        return "clean"
    if bad.intersection(observed):
        return "caught"
    return "escaped" if proof["verified"] else "unknown"
