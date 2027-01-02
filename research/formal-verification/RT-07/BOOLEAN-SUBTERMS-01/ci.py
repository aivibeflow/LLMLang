"""Offline CI prerequisite for the required_boolean_replay development target."""
import json
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from boolean_replay_target import TYPED, pins
from boolean_replay import _pin
from boolean_evidence import Subject, unique


def demand(ok, reason):
    if not ok:
        raise ValueError(reason)


def expected(q):
    rows = 2 ** len(q.names)
    out = [f"{rows} true"]

    def visit(t):
        if isinstance(t, str):
            label = "v" + str(q.names.index(t)) if t in q.names else t
        else:
            for child in t[1:]:
                visit(child)
            label = t[0]
            if label in {"or", "and"}:
                label += "/" + str(len(t)-1)
        out.append(label + " " + "".join(str(int(q.value(t, r))) for r in range(rows)))

    for t in q.assertions:
        visit(t)
        out.append("assert")
    return out


def audit(raw):
    manifest = json.loads((HERE / "manifest.json").read_bytes(), object_pairs_hook=unique)
    stream = iter(json.loads(line) for line in raw.splitlines())
    requested = []
    demand(set(manifest) == set(TYPED), "roster")
    for name, typed in TYPED.items():
        binding = manifest[name]
        obligation = binding["obligation"]
        subject = Subject(**binding["manifest"], run_id=binding["run"]["runId"],
                          implementation=obligation["callerImplHash"],
                          verification_context_hash=obligation["verificationContextHash"],
                          obligation_hash=obligation["obligationHash"])
        pin = _pin(subject, binding["wire"])
        demand(pin["query_digest"] == binding["key"], "replay pin")
        requested.append(pin)
        trace = expected(typed)
        demand(next(stream) == [name, "original", trace], name)
        for case in ("missing-close", "arity", "unknown"):
            demand(next(stream) == [name, case, ["unsupported"]], case)
        trace[0] = trace[0].replace("true", "false")
        for case in ("index", "truncated", "stale"):
            demand(next(stream) == [name, case, trace], case)
    demand(requested == list(pins()), "package replay target pins")
    for fault, label in (("decoder", "v0"), ("evaluator", "v1")):
        trace = expected(TYPED["zip"])
        trace[trace.index("v1 0011")] = label + " 0101"
        demand(next(stream) == [fault, trace], fault)
    demand(list(stream) == [], "extra traces")
    return requested


if __name__ == "__main__":
    raw = subprocess.check_output([sys.executable, "-B", str(HERE / "check.py")], timeout=280)
    sys.stdout.buffer.write(raw)
    sys.stdout.flush()
    print(json.dumps(audit(raw), sort_keys=True), file=sys.stderr)
