"""Compute route token identity and spans from the complete retained ledgers."""
import argparse
import json
from pathlib import Path

if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("directory", type=Path)
    args = p.parse_args()
    summary = {}
    for seed in (37, 91):
        data = json.loads((args.directory / f"heldout-{seed}.json").read_bytes())
        assert data["seed"] == seed and data["development"] is False
        identity = {"fork_same_bytes": {}, "schema_differs_bytes": {}, "decode_span_ns": [],
                    "observed_stop_by_arm": {}}
        for case, arms in data["records"].items():
            for mode in ("free", "schema"):
                same = sum((x["reply_hex"],x["generated_ids_including_eos"])
                           == (y["reply_hex"],y["generated_ids_including_eos"])
                           for x,y in zip(arms["fork/"+mode]["rows"],arms["independent/"+mode]["rows"], strict=True))
                identity["fork_same_bytes"].setdefault(mode, 0)
                identity["fork_same_bytes"][mode] += same
            for route in ("fork", "independent"):
                diff = sum(x["reply_hex"] != y["reply_hex"]
                           for x,y in zip(arms[route+"/free"]["rows"],arms[route+"/schema"]["rows"],strict=True))
                identity["schema_differs_bytes"].setdefault(route, 0)
                identity["schema_differs_bytes"][route] += diff
            for key,x in arms.items():
                identity["decode_span_ns"] += [r["decode_ns"] for r in x["rows"]]
                for r in x["rows"]:
                    k = key+"/"+r["stop"]
                    identity["observed_stop_by_arm"][k] = identity["observed_stop_by_arm"].get(k,0)+1
        identity["decode_span_ns"] = [min(identity["decode_span_ns"]), max(identity["decode_span_ns"])]
        summary[str(seed)] = identity
    print(json.dumps(summary,sort_keys=True,indent=2))
