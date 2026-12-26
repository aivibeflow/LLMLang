"""Independently recalculate scope, ordered stages, paired factors and local cost."""
import argparse
from collections import Counter
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
from statistics import fmean

import oracle

P = oracle.ROSTER
ARMS = ("independent/free", "fork/free", "independent/schema", "fork/schema")
CONTRASTS = (
    ("independent/schema", "independent/free"), ("fork/schema", "fork/free"),
    ("fork/free", "independent/free"), ("fork/schema", "independent/schema"),
)


def inspect(evidence, development=False):
    assert evidence["development"] is development
    cases = [P["development"]] if development else P["heldout"]
    refs = {c["id"]: c for c in cases}
    arms = ("independent/schema", "fork/schema") if development else ARMS
    assert set(evidence["records"]) == set(evidence["fit"]) == set(evidence["controls"]) == set(refs)
    totals = {a: Counter() for a in arms}
    per_case = {}
    min_fit, max_fit = 1024, 0
    for name, case in refs.items():
        rows = evidence["records"][name]
        certified = evidence["fit"][name]
        assert len(certified) == 2 and set(rows) == set(arms)
        assert evidence["controls"][name] == oracle.controls(name)
        per_case[name] = {}
        matched = {}
        for id, arm in rows.items():
            route, mode = id.split("/")
            assert len(arm["preload"]) == (1 if route == "fork" else 0)
            assert all(q["sampling_params"]["max_new_tokens"] == 0 for q in arm["preload"])
            assert len(arm["rows"]) == len(arm["issued"]) == len(P["slots"])
            for pos, (request, row, fit) in enumerate(zip(arm["issued"], arm["rows"], certified, strict=True)):
                prompt = request["text"]
                params = request["sampling_params"]
                assert prompt.endswith(P["slots"][pos] + "\n<|im_end|>\n<|im_start|>assistant\n")
                assert all(text in prompt for text in (name, *case["task"]))
                assert row["prompt_sha256"] == sha256(prompt.encode()).hexdigest()
                assert len(fit["prompt_ids"]) == row["prompt_tokens"] and row["prompt_tokens"] + 128 <= 1024
                assert oracle.check(name, fit["candidate"]) == "accepted"
                width = fit["output_positions_with_termination"]
                assert width == len(fit["candidate_ids"]) + 1 and 0 < width <= 128
                min_fit, max_fit = min(min_fit, width), max(max_fit, width)
                assert row["budget"] == params["max_new_tokens"] == 128 and params["temperature"] == 0.0
                shape = params.get("json_schema")
                assert bool(shape) == (mode == "schema")
                if shape:
                    schema = json.loads(shape)
                    assert schema["properties"]["task"] == {"type": "string"}
                    stages = schema["properties"]["stages"]
                    assert stages["minItems"] == stages["maxItems"] == 2
                    assert stages["items"]["properties"]["binding"] == {"enum": ["A", "P"]}
                    assert stages["items"]["properties"]["call"] == {"enum": ["A", "P", "selected"]}
                    assert stages["items"]["properties"]["order"] == {"enum": ["LR", "RL"]}
                    assert stages["items"]["properties"]["delta"] == {"type": "integer"}
                common = {k: v for k, v in params.items() if k != "json_schema"}
                projection = (prompt, common, fit["prompt_ids"], row["budget"])
                assert matched.setdefault(pos, projection) == projection
                assert bytes.fromhex(row["reply_hex"]).decode("utf-8", errors="replace") == row["reply"]
                assert row["stop"] in ("length", "eos")
                generated = row["generated_ids_including_eos"]
                assert 0 < len(generated) <= 128
                assert len(generated) == 128 if row["stop"] == "length" else generated[-1] == fit["eos"]
                assert row["verdict"] == oracle.check(name, row["reply"])
                stats = totals[id]
                stats["attempts"] += 1
                stats[row["verdict"]] += 1
                stats["native_decoded_ids_including_eos"] += len(generated)
                stats["prompt_ids"] += row["prompt_tokens"]
                stats["decode_ns"] += row["decode_ns"]
                stats["preloads"] += int(pos == 0 and bool(arm["preload"]))
            assert sum(x["decode_ns"] for x in arm["rows"]) <= arm["route_ns"] <= arm["with_oracle_ns"]
            n = sum(x["verdict"] == "accepted" for x in arm["rows"])
            totals[id]["total_ns"] += arm["with_oracle_ns"]
            totals[id]["distinct_accepted_contexts"] += n > 0
            per_case[name][id] = n
    if development:
        assert evidence["positive"] and all(a["accepted"] == a["attempts"] == 2 for a in totals.values())
    paired = {}
    if not development:
        for a, b in CONTRASTS:
            differences = [(arr[a] - arr[b]) / 2 for arr in per_case.values()]
            paired[f"{a} minus {b}"] = {"by_context": dict(zip(per_case, differences, strict=True)),
                "mean": fmean(differences), "resampled_means": dict(Counter(map(fmean, product(differences, repeat=len(differences)))))}
    outcome = {a: {**x, "ns_per_accepted": x["total_ns"] / x["accepted"] if x["accepted"] else None}
               for a, x in totals.items()}
    return {"total_setup_ns": evidence["setup_ns"], "arms": outcome, "paired": paired, "accepts_per_case": per_case,
            "known_fit_with_eos": [min_fit, max_fit]}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--development", type=Path, required=True)
    parser.add_argument("heldout", nargs="*", type=Path)
    args = parser.parse_args()
    result = {"development": inspect(json.loads(args.development.read_bytes()), True)}
    result.update({path.stem: inspect(json.loads(path.read_bytes())) for path in args.heldout})
    print(json.dumps(result, sort_keys=True, indent=2))
