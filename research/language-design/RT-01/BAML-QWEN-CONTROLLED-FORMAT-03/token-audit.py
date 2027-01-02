"""Independent token/byte identity replay on archived receipts, with no inference."""
import argparse
import json
from pathlib import Path
import sys
from runner import Native, digest, identity, load
p=argparse.ArgumentParser()
p.add_argument("model",type=Path)
p.add_argument("receipt",type=Path)
p.add_argument("--native-site",required=True)
args=p.parse_args()
sys.path.insert(0,args.native_site)
record=json.loads(args.receipt.read_bytes())
settings=load("protocol.json")["runtime"]
assert identity()==record["identity"] and digest(args.model)==settings["model_sha256"]
n=Native(args.model,settings)
assert n.inventory==settings["tokenizer"]==record["tokenizer"]
calls=0
for row in record["rows"]:
    for a in row["attempts"]:
        calls+=1
        inf=a["inference"]
        known=a["known_fit"][0]
        p=a["prompt"].encode("utf-8")
        pref=bytes.fromhex(a["prefix_hex"])
        assert p.endswith(pref)
        pid=n.tokenize(p,True)
        base=n.tokenize(p[:-len(pref)],True)
        assert pid==inf["input_ids"] and pid[:len(base)]==base and pid[len(base):]==known["prefix_token_ids"]
        toks=inf["output_ids"]
        assert not (set(toks)&set(n.stops+n.skip))
        actual_suffix=b"".join(n.pieces[t] for t in toks)
        assert n.engine.detokenize(toks,special=False)==actual_suffix==bytes.fromhex(a["emitted_suffix_hex"])
        assert pref+actual_suffix==bytes.fromhex(a["reply_hex"])
        assert n.engine.detokenize(pid+known["token_ids"],special=True)==p+bytes.fromhex(known["suffix_hex"])
        assert pref+bytes.fromhex(known["suffix_hex"])==bytes.fromhex(known["reply_hex"])
print(f"Verified {calls} prompt, assistant prefix, emitted suffix and known EOS-fit token receipts without inference.")
