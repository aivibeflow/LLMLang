#!/usr/bin/env python3
"""Distinguish a blocklist rejection from an invalid packet or label."""
import hashlib
import json
from pathlib import Path
import runpy
import sys

HERE=Path(__file__).resolve().parent
REGISTRATION="3d723ea9a08bc45845dd0fcf5dff7ee95685a81c"
SEPARATOR="\nTyped packets: "


def strict(pairs):
    obj=dict(pairs)
    if len(obj)!=len(pairs):
        raise ValueError("duplicate key")
    return obj


def main():
    prereg=json.loads((HERE/"contamination-protocol.json").read_bytes())
    p=json.loads((HERE/"protocol.json").read_bytes())
    legacy=Path(sys.argv[1]).read_bytes()
    h=hashlib.sha1(f"blob {len(legacy)}\0".encode()+legacy,usedforsecurity=False).hexdigest()
    assert h==p["evaluator"]["judge_blob"]
    safe=runpy.run_path(sys.argv[1])["safe_packet"]
    canary=p["evaluator"]["canary"]
    records={}
    for family,cases in p["prompts"].items():
        for id,prompt in cases.items():
            preamble, sep, suffix=prompt.partition(SEPARATOR)
            assert sep and canary not in prompt
            typed=json.loads(suffix,object_pairs_hook=strict)
            altered=preamble+"\n"+canary+sep+suffix
            changed_label=preamble+sep+json.dumps({"structurally-wrong-label":typed[id]},
                                                  separators=(",",":"))
            suffix_unchanged=altered.partition(SEPARATOR)[2]==suffix
            decoded_same=json.loads(altered.partition(SEPARATOR)[2],object_pairs_hook=strict)==typed
            wrong_keys=list(json.loads(changed_label.partition(SEPARATOR)[2],object_pairs_hook=strict))
            outcome={
                "baseline_without_blocklist":safe(prompt,typed,[]),
                "baseline_with_blocklist":safe(prompt,typed,[canary]),
                "contaminated_suffix_byte_identical":suffix_unchanged,
                "contaminated_strict_decode_equals_typed":decoded_same,
                "contaminated_without_blocklist":safe(altered,typed,[]),
                "contaminated_with_blocklist":safe(altered,typed,[canary]),
                "wrong_label_still_valid_json":wrong_keys==["structurally-wrong-label"],
                "wrong_label_without_canary":canary not in changed_label,
                "wrong_label_without_blocklist":safe(changed_label,typed,[]),
                "wrong_label_with_blocklist":safe(changed_label,typed,[canary]),
                "typed_suffix_sha256":hashlib.sha256(suffix.encode()).hexdigest(),
            }
            refusals={"contaminated_with_blocklist","wrong_label_without_blocklist","wrong_label_with_blocklist"}
            assert all(value==(key not in refusals) for key,value in outcome.items() if type(value) is bool)
            records[f"{family}/{id}"]=outcome
    print(json.dumps({"registration":REGISTRATION,"subject":prereg["id"],"model_calls":0,
                      "cases":records},indent=2,sort_keys=True))


if __name__=="__main__":
    main()
