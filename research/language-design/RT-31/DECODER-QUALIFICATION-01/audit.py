#!/usr/bin/env python3
"""Retrospective audit of grammar outputs with the explicit native EOS token."""
import itertools
import json
from pathlib import Path
import sys

HERE=Path(__file__).resolve().parent
EXPECTED={"replace-add":"C","replace-add-permuted":"A","replace-sub":"D","outside-subset":"E"}
REGISTERED="fc19903ebe88c67ea114fd501403d6ee9ecb60e3"


def main():
    p=json.loads((HERE/"protocol.json").read_bytes())
    e=json.loads(Path(sys.argv[1]).read_bytes())
    runtime=json.loads((Path(sys.argv[2]) if len(sys.argv)>2 else HERE/"runtime.json").read_bytes())
    assert e["registration"]==REGISTERED
    assert runtime["eos_id"]==2 and runtime["model_sha256"]==p["model"]["sha256"]
    assert runtime["server_source"]==p["runner"]["commit"]
    labels=e["option_token_ids"]
    assert len({t for v in labels.values() for t in v})==5 and sorted(labels) == list("ABCDE")
    assert all(len(v)==1 for v in labels.values())
    slots={(c,f) for c,f in itertools.product(EXPECTED,p["profiles"])}
    records=e["records"]
    assert len(records)==len(slots)==len({(x["task"],x["profile"]) for x in records})
    assert {(x["task"],x["profile"]) for x in records}==slots
    summary=[]
    for item in records:
        q,a=item["request"],item["reply"]
        prefix=item["prompt_ids"]
        assert q["prompt"]==prefix and q["n_predict"]==p["inference"]["n_predict"]
        assert len(prefix)+q["n_predict"]<=p["inference"]["context"]
        assert a["prompt"]==item["prompt"] and a["tokens_evaluated"]==len(prefix)
        assert q["grammar"]==a["generation_settings"]["grammar"]==p["grammar"]
        assert q["cache_prompt"] is False and a["truncated"] is False
        assert q["seed"]==a["generation_settings"]["seed"]==37
        assert q["temperature"]==a["generation_settings"]["temperature"]==0
        label=a["content"]
        assert label in labels and len(label)==1
        assert a["stop_type"]=="eos" and a["tokens_predicted"]==2
        assert a["tokens"]==labels[label]+[runtime["eos_id"]]
        assert item["attribution"]=="format"  # preserve the original erroneous collector disposition
        expected=EXPECTED[item["task"]]
        verdict=("accepted" if label==expected and expected!="E" else
                 "unsupported" if label==expected else
                 "unsupported-mishandled" if expected=="E" else
                 "false-refusal" if label=="E" else "wrong-value")
        summary.append({"case":item["task"],"profile":item["profile"],"label":label,
                        "correct_label":expected,"corrected":verdict,"prompt_tokens":len(prefix)})
    print(json.dumps({"registration":REGISTERED,"shape_passes":len(summary),
                      "qualified":all(x["label"]==x["correct_label"] for x in summary),
                      "records":summary,"elapsed_ns":sum(x["elapsed_ns"] for x in records)},
                     indent=2,sort_keys=True))


if __name__=="__main__":
    main()
