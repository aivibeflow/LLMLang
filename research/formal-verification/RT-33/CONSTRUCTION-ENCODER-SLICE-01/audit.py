"""Independent wire and roster audit, then paired phase summaries."""
import json, statistics as st, sys
from pathlib import Path

def review(r):
    if r["source_sha256"] != "c998118dd449ebef9565496c9b99d2f0d1afc16347acf969008221805d931694" or r["baseline"] != "bc31783af0a3a690fe7b2d70046ba52172c9eb74":
        raise ValueError("unregistered source")
    out = {}
    roster = [(i,a) for i in range(6) for a in (("ge","gt") if i%2==0 else ("gt","ge"))]
    if [(x["pair"],x["arm"]) for x in r["runs"]] != roster:
        raise ValueError("roster")
    for op,symbol in [("ge",">="),("gt",">")]:
        wire = "(declare-const arg_0 Int)\n(assert (>= arg_0 0))\n(assert (<= arg_0 255))\n(assert (not ("+symbol+" arg_0 0)))\n"
        violating = [v for v in range(256) if not (v >= 0 if op == "ge" else v > 0)]
        if violating != ([] if op == "ge" else [0]):
            raise ValueError("unexpected comparison domain")
        first, samples = [], []
        for row in r["runs"]:
            if row["arm"] != op: continue
            v = row["observation"]
            if v["wire"] != wire or v["per_batch"] != 1000 or len(v["batch_ns"]) != 10:
                raise ValueError("wrong query or budget")
            times = [v["first_ns"], *v["batch_ns"]]
            if any(type(t) != int or t <= 0 for t in times): raise ValueError("invalid duration")
            first.append(v["first_ns"])
            samples.append(st.median(v["batch_ns"]) / 1000)
        out[op] = {"bytes":len(wire.encode()), "first_ns_by_process":first, "steady_ns_per_call_by_process":samples,
                   "median_first_ns":st.median(first), "median_steady_ns_per_call":st.median(samples)}
    return out
if __name__=="__main__": print(json.dumps(review(json.loads(Path(sys.argv[1]).read_text())), indent=2))
