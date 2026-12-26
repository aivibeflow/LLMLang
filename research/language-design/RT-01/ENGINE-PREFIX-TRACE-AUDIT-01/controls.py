"""Generate a synthetic driver-shaped input; do not interpret its times as measured."""
from copy import deepcopy
from hashlib import sha256
import json
from audit import audit, Invalid

pins = {s: sha256(s.encode()).hexdigest() for s in ("free", "schema", "schema_sha256")}
def fixture():
    rows, medians = [], {}
    for i in range(7):
        for s in ("free", "schema"):
            for e in (("vllm", "sglang") if i % 2 else ("sglang", "vllm")):
                row = {"trial": i, "scenario": s, "engine": e}
                for scope, hits in [("cold", 0), ("warm", 192)]:
                    row[scope] = {"usage": {"prompt_tokens": 200, "completion_tokens": 2, "prompt_tokens_details": {"cached_tokens": hits}},
                                  "response": "edit 42", "cached_prompt_tokens": hits, "request_sha256": pins[s],
                                  "first_text_ns": i + 1, "elapsed_ns": 10, "completion_tokens_per_s": 200000000}
                    medians[f"{e}/{s}/{scope}"] = 4
                rows.append(row)
    return {"status": "isolated engine measurement", "schema_sha256": pins["schema_sha256"], "concurrency": 1,
            "pairs": rows, "median_first_text_ns": medians}

def exercise():
    results = {}
    base = fixture()
    accepted = audit(base, pins)
    assert accepted == {"pair_classes":{"cold_zero_warm_positive":28}, "four_response_groups":14,"groups_with_different_text":0}
    for scope, hits, expected in [("cold",None,"missing"),("warm",None,"missing"),("cold",1,"cold_nonzero"),("warm",0,"warm_zero")]:
        r = deepcopy(base)
        o = r["pairs"][0][scope]
        if hits is None:
            del o["usage"]["prompt_tokens_details"]
        else:
            o["usage"]["prompt_tokens_details"]["cached_tokens"] = hits
        o["cached_prompt_tokens"] = hits
        counts = audit(r, pins)["pair_classes"]
        assert counts == {"cold_zero_warm_positive":27,expected:1}
        results[f"{scope}-{hits}"] = counts
    r = deepcopy(base)
    r["pairs"][0]["warm"]["response"] = "other"
    assert audit(r,pins)["groups_with_different_text"] == 1
    bad = {
        "omitted":lambda r,p,c: p.pop(),
        "duplicate":lambda r,p,c:p.__setitem__(1,p[0]),
        "reordered":lambda r,p,c:p.reverse(),
        "wrong_request":lambda r,p,c:c.update(request_sha256=pins["schema"]),
        "wrong_schema":lambda r,p,c:r.update(schema_sha256=pins["free"]),
        "forged_count":lambda r,p,c:c.update(cached_prompt_tokens=17),
        "boolean_count":lambda r,p,c:(c.update(cached_prompt_tokens=False),c["usage"]["prompt_tokens_details"].update(cached_tokens=False)),
        "impossible_timing":lambda r,p,c:c.update(elapsed_ns=0),
        "forged_rate":lambda r,p,c:c.update(completion_tokens_per_s=1),
        "forged_median":lambda r,p,c:r["median_first_text_ns"].update({"sglang/free/warm":1}),
    }
    failures = {}
    for label, mutate in bad.items():
        r = deepcopy(base)
        mutate(r,r["pairs"],r["pairs"][0]["cold"])
        try:
            audit(r,pins)
        except Invalid as err:
            failures[label] = str(err)
        else:
            raise AssertionError(label)
    return {"scope":"synthetic receipt controls only", "positive":accepted, "reclassified":results,
            "detected_text_mismatch_groups":1, "refusals":failures}

if __name__ == "__main__":
    print(json.dumps(exercise(), sort_keys=True, indent=2))
