"""Frozen public inputs. No calls into the client or expected verdicts."""

import hashlib
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
SERVER = ROOT / "draft/build/server"
SOURCE = HERE.parent / "BOOL-WIRE-REFINEMENT-01/service.json"
PROFILE = "sequence-bool/v1"
PROOF = "llmlang-bool-enumeration/v1"
MODEL = "bool-assignment/v1"


def roster():
    raw = SOURCE.read_bytes()
    if hashlib.sha256(raw).hexdigest() != "d9e0b47162bee2e37cfec9d969ce460116429bc348b7ad83d0d392bcbbd71044":
        raise ValueError("wrong source")
    subjects = json.loads(raw)["subjects"]
    for name in ("first", "zip"):
        item = subjects[name].copy()
        wire = item.pop("wire")
        proof = item.pop("payload")
        subject = item
        subject.update(subject.pop("manifest"))
        count = len(proof) - 64
        base = dict(expected=subject, subject=subject, profile=PROFILE, evidence=PROOF,
                    payload=proof, wire=wire, rows=count)
        yield name + "/exact", base
        yield name + "/space", dict(base, wire=wire + " ")
        yield name + "/swap", dict(base, payload=subjects["first" if name == "zip" else "zip"]["payload"])
        yield name + "/missing", dict(base, payload=proof[:-1])
        yield name + "/choice", dict(base, payload=proof[:-1]+[1])
        yield name + "/short", dict(base, rows=count - 1)
        yield name + "/profile", dict(base, profile="QF_LIA")
        yield name + "/downgrade", dict(base, evidence="solver-only")
        yield name + "/command", dict(base, wire=wire + "\n(check-sat)")
        yield name + "/oversize", dict(base, wire=wire.ljust(8193))
        for key in sorted(subject):
            value = "0" if key == "language_version" else "0"*64
            yield name + "/" + key, dict(base, subject={**subject, key: value})
        if name == "first":
            changed = wire.replace("(and yielded (not yielded))", "(and yielded true)")
            model = {"yielded": True}
        else:
            changed = wire.replace("(and left_yields right_yields (not true))",
                                   "(and left_yields right_yields true)")
            model = {"left_yields": True, "right_yields": True}
        # These counterfactual formulas have no source-level claim.
        sat = dict(base, wire=changed, evidence=MODEL, payload=model, rows=1)
        yield name + "/model", sat
        yield name + "/wrong", dict(sat, payload=dict.fromkeys(model, False))
        yield name + "/partial", dict(sat, payload={})
        yield name + "/zero", dict(sat, rows=0)
