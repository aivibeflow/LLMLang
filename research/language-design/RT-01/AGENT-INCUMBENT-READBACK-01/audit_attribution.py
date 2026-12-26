"""Independent source/input/negative-witness joins over published ordinary frames."""
from gzip import open as gzopen
from copy import deepcopy
from collections import Counter
from pathlib import Path
import json
import sys

HERE = Path(__file__).resolve().parent
CASES = json.loads((HERE / "cases.json").read_text())
USER = "Current body returned by READ: "

def read(path):
    with gzopen(path,"rt") as z:
        return [json.loads(l) for l in z]

def req(fr):
    return json.loads(fr["request_utf8"])

def res(fr):
    obj = json.loads(fr["response_utf8"])["result"]
    return obj.get("structuredContent") or obj

def resource(frame):
    q, y = req(frame), res(frame)["contents"][0]
    entity = json.loads(y["text"])
    assert q["params"]["uri"] == y["uri"]
    return y["uri"], entity["row"]["canonical_body"]

def attest(arms):
    out = {}
    for case, group in arms.items():
        automatic, ondemand = group["automatic"], group["on-request"]
        af, of = automatic["turns"][0]["reply"]["prompt"], ondemand["turns"][0]["reply"]["prompt"]
        ar, *extra = [f for f in automatic["frames"] if req(f)["method"] == "resources/read"]
        a_uri, source = resource(ar)
        assert af.count("\n" + USER + source) == 1
        assert af.replace("\n" + USER + source, "", 1) == of
        assert all(resource(f) == (a_uri,source) for f in extra)
        od_reads = [resource(f) for f in ondemand["frames"] if req(f)["method"] == "resources/read"]
        assert all(uri != a_uri and body == source for uri,body in od_reads)
        for row in (automatic,ondemand):
            turn = row["turns"][0]
            if len(row["turns"]) == 2:
                assistant = bytes.fromhex(turn["reply"]["raw_hex"]).decode(errors="replace").replace("<|","< |")
                second = row["turns"][1]["reply"]["prompt"]
                c = f"<|im_start|>assistant\n{assistant}<|im_end|>\n<|im_start|>user\n{turn['feedback']}<|im_end|>"
                assert c in second
                if turn["action"] == "READ":
                    assert turn["feedback"] == USER + source
        f = CASES[case]
        expected = frozenset(f["charged"])
        witnesses = []
        for fr in group["boundary"]["frames"]:
            q = req(fr)
            if q.get("params",{}).get("name") != "verify_workspace":
                continue
            for check in res(fr)["report"]["report"]["checks"]:
                for row in check.get("body_counterexamples",[]):
                    if row["status"] == "confirmed-source":
                        x = row["arguments"]["x"]
                        actual = row["observed_outcome"]["value"]
                        target = x + (f["to"] if x in expected else 0)
                        mutant = x + (f["to"] if (x not in expected) == (x == f["bound"]) else 0)
                        # For x != boundary, mutant must agree; only the boundary is a possible witness.
                        assert x == f["bound"] and actual == mutant and actual != target
                        witnesses.append((x,actual,target))
        assert witnesses
        out[case]={"source_read_utf8":source,"boundary_witnesses":[list(a) for a in sorted(set(witnesses))],
                   "repeated_raw_witness_count":len(witnesses),
                   "automatic_reads":1+len(extra),"on_request_reads":len(od_reads)}
    return out

def main():
    rows = read(sys.argv[1])
    arms = {}
    final = [r for r in rows if r["kind"] == "final"]
    assert len(final) == len({(r["case"],r["arm"]) for r in final})
    for row in final:
        arms.setdefault(row["case"],{})[row["arm"]]=row
    projections=Counter(req(f)["params"]["name"] for r in final for f in r["frames"] if f["response_projected"])
    assert projections.keys() <= {"commit_workspace","build_package"}
    assert not any("/tmp/" in f["response_utf8"] for r in final for f in r["frames"])
    audited = attest(arms)
    first = next(iter(arms))
    bad = deepcopy(arms)
    bad[first]["on-request"]["turns"][0]["reply"]["prompt"] += " wrong authorized study subject"
    bad_missing=deepcopy(arms)
    bad_missing[first]["automatic"]["frames"] = [f for f in bad_missing[first]["automatic"]["frames"]
                                                   if req(f)["method"]!="resources/read"]
    for corrupt in (bad,bad_missing):
        try:
            attest(corrupt)
        except (AssertionError,ValueError):
            pass
        else:
            raise AssertionError("incorrect exposure or missing read accepted")
    print(json.dumps({"attribution":audited,"projection_counts":projections},sort_keys=True,indent=2))

if __name__ == "__main__":
    main()
