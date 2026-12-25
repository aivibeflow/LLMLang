"""Recompute observed semantics and require the exact proof, request and refusal roster."""
from copy import deepcopy
import gzip
import itertools
import json
from pathlib import Path
import sys

from audit import STANDARD, evaluate, sha

HERE = Path(__file__).resolve().parent
EXPECTED = {
    "exact": ("correct","accepted"),
    "omit_factor": ("correct","assumptions"),
    "omit_observation": ("parse","assumptions"),
    "exchange": ("correct","assumptions"),
    "factor_false": ("correct","assumptions"),
    "observation_false": ("correct","assumptions"),
    "unfinished": ("incorrect","LLMLang.SourceWireRefutation.RefutationError.incorrect"),
    "undeclared": ("parse","assumptions"),
    "wire": ("correct","wire"),
    "write": ("correct","assumptions"),
    "contract": ("correct","assumptions"),
}


def observations(data):
    assert data["source"] == sha((HERE/"Observed.lean").read_bytes())
    domain = range(-2,3)
    values = itertools.product(domain,domain,[False,True],[False,True])
    for (a,b,p,q), line in zip(values,data["values"],strict=True):
        ints = [-2,a,-b,a+b,a-b,-2*b,a if p else b]
        bools = [True,q,not p,a==b,p==q,a<b,a<=b,p and q,p or q,p if q else not p]
        expected = [ints,ints,bools,bools]
        assert json.dumps(json.loads(line)) == json.dumps(expected)
    exact, write, drop = data["wires"]
    for wire, n, watch in [(exact,2,True),(write,3,True),(drop,2,False)]:
        obj = json.loads(wire)
        contract = json.loads(obj["observation_contract"])
        assert contract == dict(returned="Int",state=[dict(id=2,sort="Int")] if watch else [])
        assert obj["declarations"] == [dict(name=s,sort="Int") for s in ("i_4_L","i_5_R","i_6")]
        assert obj["factor_left"] == "i_4_L" and obj["factor_right"] == "i_5_R"
        for x,y,b in itertools.product(domain,repeat=3):
            env = {"i_4_L":x,"i_5_R":y,"i_6":b}
            assert evaluate(obj["factor_difference"],env) == (x!=y)
            assert not evaluate(obj["observations_differ"],env)
            ret,cell = obj["observations_differ"]["args"]
            assert [evaluate(t,env) for t in ret["args"][0]["args"]] == [n+3,n+3]
            if watch:
                assert [evaluate(t,env) for t in cell["args"][0]["args"][0]["args"]] == [n,n]
    declarations = "(declare-const i_4_L Int)\n(declare-const i_5_R Int)\n(declare-const i_6 Int)\n"
    factor = "(assume @p1 (not (= i_4_L i_5_R)))\n"
    result = "(ite true (+ 2 3) 0)"
    state = "(ite true 2 0)"
    obs = f"(or (not (= {result} {result})) (or (not (= {state} {state})) false))"
    second = f"(assume @p2 {obs})\n"
    inference = f"(step @p3 :rule evaluate :args ({obs}))\n"
    last = "(step @p4 false :rule eq_resolve :premises (@p2 @p3))\n"
    steps = inference+last
    body = factor+second+steps
    variants = dict(omit_factor=second+steps, omit_observation=factor+steps, exchange=second+factor+steps,
                    factor_false="(assume @p1 false)\n"+second+steps,
                    observation_false=factor+"(assume @p2 false)\n(step @p3 (= false false) :rule refl :args (false))\n"+last,
                    unfinished=factor+second+inference)
    for label,(name,wire,proof),reply in zip(EXPECTED,data["controls"],data["replies"],strict=True):
        assert name == label and json.loads(reply) == [name,*EXPECTED[name]]
        assert wire == (write if name in ("write","wire") else drop if name=="contract" else exact)
        head = declarations.replace("(declare-const i_5_R Int)\n","") if name=="undeclared" else declarations
        assert proof == head+variants.get(name,body), (name,proof)


def check(folder):
    def load(name):
        return json.loads(gzip.decompress((folder/(name+".json.gz")).read_bytes()))
    data = load("observed")
    observations(data)
    for mutate in [lambda d:d["values"].pop(),lambda d:d["controls"].append(d["controls"][0]),
                   lambda d:d["controls"][0].__setitem__(2,""),lambda d:d["replies"].reverse(),
                   lambda d:d["replies"].__setitem__(0,'["exact","incorrect","accepted"]')]:
        altered = deepcopy(data)
        mutate(altered)
        try:
            observations(altered)
        except (ValueError, AssertionError):
            continue
        raise ValueError("alteration admitted")
    kernel, refused = load("kernel"), load("refuse")
    assert refused.keys() == kernel.keys() and len(refused)==15
    for name, row in refused.items():
        assert row["exit"] == 1 and "(kernel) declaration type mismatch" in row["stdout"]
        assert "false = false" in row["stdout"] and not row["stderr"]
        positive = json.loads(kernel[name]["stdout"])
        assert positive["claim"] == json.loads(row["stdout"].splitlines()[0])["claim"]
        assert kernel[name]["exit"] == 0 and set(positive["dependencies"]) <= STANDARD
    roots = [json.loads(line) for line in (folder/"roots.jsonl").read_text().splitlines()]
    assert [r["root"] for r in roots] == [line.split()[1] for line in (HERE/"Roots.lean").read_text().splitlines()
                                         if line.startswith("#binding_root ")]
    assert len(roots)==8 and all(set(r["axioms"]) <= STANDARD and r["statement"] for r in roots)
    print(f"{len(data['values'])*17} expression comparisons, {len(roots)} theorem roots, "
          f"{len(EXPECTED)} CPC cases, {len(refused)} false proof refusals")


if __name__ == "__main__":
    assert __debug__
    check(Path(sys.argv[1]))
