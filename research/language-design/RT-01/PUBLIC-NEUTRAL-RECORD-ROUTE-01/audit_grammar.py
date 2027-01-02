"""Separate pure record oracle, no model import."""
import json
from pathlib import Path
from string import ascii_letters,digits
H=Path(__file__).resolve().parent
B=json.loads((H/"grammar-controls.json").read_text())
N=json.loads((H/"native-grammar-observed.json").read_text())
P=json.loads((H/"projects.json").read_text())
L=json.loads((H/"model-lock.json").read_text())
keys=set(ascii_letters+digits+"-_.")
def records(text):
    if "\r" in text:return False
    first,*rest=text.removesuffix("\n").split("\n")
    if not first.startswith("BODY ") or first=="BODY " or not rest:return False
    for row in rest:
        if not row.startswith("CASE "):return False
        key,sep,value=row[5:].partition(" ")
        if not key or not sep or not value or set(key)-keys:return False
    return True
checks={}
for group in ("grammar_admits","grammar_refuses"):
    want=group=="grammar_admits"
    for case,payload in B[group].items():
        assert records(payload)==want==N["grammar_shape_controls"][case]["native_accepts"]
        assert N["grammar_shape_controls"][case]["token_positions"]>0
        checks[case]=want
assert checks.keys()==N["grammar_shape_controls"].keys() and N["actual_model_forward_calls"]==0
dev=[set(x["expected_after"]) for x in P.values() if x["split"]=="dev"]
assert len(dev)==2 and not dev[0]&dev[1]
fit=N["known_answer_tokens_including_stop"]
assert fit.keys()==P.keys() and all(0<n<=L["runtime"]["cap"] for n in fit.values())
print(json.dumps({"expected_accepted":sum(checks.values()),"expected_refused":sum(not i for i in checks.values()),
                  "confirmed_no_inference":True,"dev_changed_case_counts":[len(x) for x in dev],
                  "known_answer_tokens_including_stop":fit},indent=2,sort_keys=True))
