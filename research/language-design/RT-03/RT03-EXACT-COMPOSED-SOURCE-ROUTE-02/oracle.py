"""A separate event-sequence model and refusal table fixed before running probes."""
from itertools import chain

def cycle(x):
    return [f"{x}:acquire:caller", "caller>relay","relay>inner","inner>relay","relay>caller",f"{x}:returned"]

def encode_handoffs(x):
    return [f"{x}:move:{v}" if ">" in v else v for v in cycle(x)]

def disposal(x,holder,final=True):
    return [f"{x}:release:begin:{holder}"]+([f"{x}:release:end:{holder}"] if final else [])

def expected(fuel,mode):
    steps=min(3,fuel)
    cancellation=["C:move:caller>worker","cancel:parked","cancel:request","cancel:finally"]+disposal("C","worker")+["cancel:observed"]
    work=[f"work:step:{i+1}" for i in range(steps)]+(["work:complete"] if steps==3 else [f"work:authored-incomplete:{3-steps}"])+disposal("W","caller")
    unwind=["U:acquire:caller","U:move:caller>outer","V:acquire:outer","U:move:outer>thrower","unwind:raise"]
    unwind+=disposal("U","thrower")+disposal("V","outer")+["unwind:caught"]
    end=["tail:ready"]+disposal("D","caller",final=mode=="finite")
    if mode=="finite":end+=["entry:complete"]
    return list(chain(encode_handoffs("C"),cancellation,encode_handoffs("W"),work,unwind,encode_handoffs("D"),end))

PROBES={
    "simple-supported": {"frontend":"accepted"},
    "two-functions":{"frontend":"unsupported","reason":"Expected one plain function"},
    "transfer-call":{"frontend":"unsupported","reason":"Expected stage with 1 positional arguments"},
    "async-await":{"frontend":"unsupported","reason":"Expected one plain function"},
    "divergent-finally":{"frontend":"unsupported","reason":"Finally requires a cleanup call"},
    "budgeted-loop":{"frontend":"unsupported","reason":"Unsupported statement at line 2"},
    "malformed":{"frontend":"syntax-error"}
}
