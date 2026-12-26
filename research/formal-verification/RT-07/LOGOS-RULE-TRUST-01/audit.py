"""Check native family attribution, ordinary Lean observations and the source-to-query relation."""
from collections import Counter
from copy import deepcopy
import gzip
import hashlib
import itertools
import json
from pathlib import Path
import re
import sys

HERE = Path(__file__).resolve().parent
PRIOR = HERE.parent / "LOGOS-VERDICT-PROOF-01/evidence.json"
BINDING = HERE.parents[2] / "PROTOTYPES/DEPENDENCY-GRAPH-01/logos_binding"
STANDARD = {"Classical.choice", "Quot.sound", "propext"}


def sha(data):
    return hashlib.sha256(data).hexdigest()


def match_names(families):
    earlier = json.loads(PRIOR.read_bytes())
    expected = earlier["verdict_native_axioms"]
    names = [f"_private.{r['module']}.0.{r['owner']}._native.native_decide.{s}"
             for r in families for s in r["suffixes"]]
    assert len(set(names)) == len(names) and sorted(names) == sorted(expected)
    assert len({(r["module"],r["owner"]) for r in families}) == len(families)
    assert set(earlier["witness_native_axioms"]) <= set(names)
    return len(names)


def native(ledger, kernel, checkout):
    rows = ledger["families"]
    total = match_names(rows)
    for change in [lambda rs:rs.pop(),lambda rs:rs.append(rs[0]),lambda rs:rs[0].update(module="Elsewhere"),
                   lambda rs:rs[0]["suffixes"].append("extra"),lambda rs:rs[0].update(owner="stale")]:
        changed = deepcopy(rows)
        change(changed)
        try:
            match_names(changed)
        except AssertionError:
            continue
        raise ValueError("accepted modified roster")
    counts = Counter()
    for r in rows:
        path = checkout/(r["module"].replace(".", "/")+".lean")
        assert sha(path.read_bytes()) == r["source_sha256"]
        lines = path.read_text().splitlines()
        assert r["owner"].split(".")[-1] in lines[r["line"]-1]
        assert len(r["sites"]) == len(r["locations"]) > 0
        labels = set()
        for label, loc in zip(r["sites"],r["locations"],strict=True):
            assert "native_decide" in lines[loc-1]
            before = " ".join(" ".join(lines[max(0,loc-4):loc]).split())
            if label != "other":
                assert ledger["patterns"][label] in before
            labels.add(label)
        category = next(iter(labels)) if len(labels)==1 else "mixed"
        assert category == r["category"]
        counts[category] += len(r["suffixes"])
    assert counts == ledger["counts"] and set(kernel) == set(ledger["patterns"])
    checked = []
    for label,entry in kernel.items():
        statement = ledger["patterns"][label]
        assert entry["proposition"] == statement
        template = (HERE/"compare.lean.in").read_text()
        generated = template + f"theorem probe_{label} : {statement} := by native_decide\n#recheck probe_{label} as checked_{label}\n"
        assert sha(generated.encode()) == entry["source_sha256"]
        if entry["exit"] == 0:
            result = json.loads(entry["stdout"])
            assert result["root"] == "probe_"+label and result["kernel"] == "checked_"+label
            assert "native_decide" in result["assumption"] and result["claim"].endswith("= true")
            assert set(result["dependencies"]) <= STANDARD and not entry["stderr"]
            checked.append(label)
    return dict(names=total, owners=len(rows), modules=len({r["module"] for r in rows}),
                sites=sum(len(r["sites"]) for r in rows), counts=counts, kernel=sorted(checked),
                matching_source_shapes=sum(counts[k] for k in checked))


def evaluate(t, env):
    op = t["op"]
    args = [evaluate(x,env) for x in t["args"]]
    if op in ("bool","int"):
        result = t["atom"]
    elif op == "symbol":
        result = env[t["atom"]]
    else:
        result = {"eq":lambda a,b:a==b, "not":lambda a:not a, "lt":lambda a,b:a<b,
                  "le":lambda a,b:a<=b, "and":lambda *xs:all(xs), "or":lambda *xs:any(xs),
                  "ite":lambda a,b,c:b if a else c, "sub":lambda a,b:a-b,
                  "add":lambda a,b:a+b, "mul":lambda a,b:a*b, "neg":lambda a:-a}[op](*args)
    assert type(result) is {"Int":int,"Bool":bool}[t["sort"]]
    return result


def semantics(trace):
    seen = set()
    for step in trace["steps"]:
        assert step["exit"] == 0 and not step["stderr"]
        file, = [s for s in step["args"] if s.endswith(".lean")]
        path = HERE/file if file in ("Kernel.lean","Probe.lean") else BINDING/file
        assert sha(path.read_bytes()) == step["source"]
        assert all(name in seen for name in re.findall(r"^import (\w+)$", path.read_text(), re.M)
                   if (BINDING/(name+".lean")).exists())
        if "-o" in step["args"]:
            assert path.stem not in seen
            seen.add(path.stem)
    kernel, cpc, run, gates = trace["steps"][-4:]
    assert "Source-to-wire-to-Logos refutation controls passed" in cpc["stdout"]
    assert kernel["stdout"].splitlines() == [
        "'negative' does not depend on any axioms" if name == "negative" else
        f"'{name}' depends on axioms: [propext, Classical.choice, Quot.sound]"
        for name in ("stuck","negative","literal","noneInvalid")]
    wire, *lines = run["stdout"].splitlines()
    assert wire == trace["variants"]["exact"]
    assert len(lines) == 54 and all("not admitted" in x for x in lines[50:])
    q = json.loads(wire)
    assert (q["factor"], q["factor_left"], q["factor_right"]) == ("f_1","i_4_L","i_5_R")
    assert json.loads(q["observation_contract"]) == dict(returned="Int",state=[dict(id=3,sort="Int")])
    assert [(d["name"], d["sort"]) for d in q["declarations"]] == [
        ("i_4_L","Int"),("i_5_R","Int"),("i_6","Bool"),("i_9","Int")]
    domain = range(-2,3)
    concrete = {}
    for (x,b,p), line in zip(itertools.product(domain,domain,[False,True]),lines[:50],strict=True):
        cell = b + ((-x if x < 0 else 2*x) if p else 1)
        assert line == f"{x} {b} {str(p).lower()} {cell+3} {cell}"
        concrete[x,b,p] = (cell+3,cell)
    outcomes = Counter()
    for x,y,b,p in itertools.product(domain,domain,domain,[False,True]):
        env = {"i_4_L":x, "i_5_R":y, "i_6":p, "i_9":b}
        changed = evaluate(q["factor_difference"], env)
        observed = evaluate(q["observations_differ"], env)
        assert changed == (x!=y) and observed == (concrete[x,b,p]!=concrete[y,b,p])
        outcomes[f"input_{changed}_output_{observed}"] += 1
    variants = trace["variants"]
    assert list(variants) == ["exact","wrong_factor","split_input","swap","missing_state","split_initial_state",
                              "nonlinear","sort","operator","undeclared","duplicate"]
    gates = dict(zip(variants, map(json.loads, gates["stdout"].splitlines()),strict=True))
    for name,(parsed,bound) in gates.items():
        assert (bound == "ok") == (name == "exact")
        assert (parsed == "ok") == (name not in ("nonlinear","sort","operator","duplicate"))
    return dict(modules=len(seen), executions=len(concrete), pairs=outcomes, gates=gates)


if __name__ == "__main__":
    assert __debug__
    folder = Path(sys.argv[2])
    families, kernel, trace = [json.loads(gzip.decompress((folder/(name+".json.gz")).read_bytes()))
                               for name in ("families","kernel","trace")]
    print(json.dumps(dict(native=native(families,kernel,Path(sys.argv[1])),semantic=semantics(trace)),indent=2,sort_keys=True))
