"""Separate proof falsifiers. No edits to saved benchmark packages."""
from run import Path, TemporaryDirectory, session, create, apply, function, contract, scope, sys, json
from unified_rebind import check_changed_solver


def exercise(binary):
    with TemporaryDirectory() as tmp, session(binary,Path(tmp)) as c:
        def verify(package, value, promised):
            w = apply(c,create(c,package),"author",contract(predicate=f"result == {promised}"),
                      function(value))
            row = c.call("verify_workspace", scope(w))
            return row["report"]["ok"], row["cache_stats"]["verdicts"]
        assert verify("original", 42, 42) == (True, {"misses":1, "hits":0})
        assert verify("equivalent",42,42) == (True, {"misses":0, "hits":1})
        assert verify("badbody",41,42) == (False, {"misses":1, "hits":0})
        assert verify("badcontract",42,41) == (False, {"misses":1, "hits":0})
        assert verify("originalagain",42,42) == (True, {"misses":0, "hits":1})
    check_changed_solver(binary)
    print("Exact reuse, changed body and contract refusals, changed selected provider and Z3 image passed.")


if __name__ == "__main__":
    exercise(Path(sys.argv[1]).resolve())
