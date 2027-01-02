"""Hand the exact source-derived observed-state assertions to the real CPC parser."""
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent


def sexpr(node):
    if not node["args"]:
        return str(node["atom"]).lower() if node["op"]=="bool" else str(node["atom"])
    op = {"eq":"=", "add":"+"}.get(node["op"],node["op"])
    return "("+" ".join([op,*map(sexpr,node["args"])])+")"


def requests(wires):
    wire,changed,unobserved = wires
    q = json.loads(wire)
    declarations = "".join(f"(declare-const {d['name']} {d['sort']})\n" for d in q["declarations"])
    assumption = f"(assume @p1 {sexpr(q['factor_difference'])})\n"
    atom = sexpr(q["observations_differ"])
    observation = f"(assume @p2 {atom})\n"
    step = f"(step @p3 :rule evaluate :args ({atom}))\n"
    end = "(step @p4 false :rule eq_resolve :premises (@p2 @p3))\n"
    proof = declarations + assumption + observation + step + end
    return [
        ["exact",wire,proof],
        ["omit_factor",wire,proof.replace(assumption,"")],
        ["omit_observation",wire,proof.replace(observation,"")],
        ["exchange",wire,proof.replace(assumption+observation,observation+assumption)],
        ["factor_false",wire,proof.replace(assumption,"(assume @p1 false)\n")],
        ["observation_false",wire,declarations+assumption+"(assume @p2 false)\n"+
         "(step @p3 (= false false) :rule refl :args (false))\n"+end],
        ["unfinished",wire,proof.removesuffix(end)],
        ["undeclared",wire,proof.replace("(declare-const i_5_R Int)\n","")],
        ["wire",changed,proof],
        ["write",changed,proof],
        ["contract",unobserved,proof],
    ]


def collect(logos, work):
    env = dict(os.environ, LEAN_PATH=f"{work}:{logos}/.lake/build/lib/lean", LEAN_NUM_THREADS="1")
    source = HERE/"Observed.lean"
    cmd = ["lean","-j1","-DwarningAsError=true","--run",source]
    lines = subprocess.check_output(cmd,cwd=work,text=True,env=env,timeout=300).splitlines()
    controls = requests(lines[:3])
    (work/"controls.jsonl").write_text("".join(json.dumps(row)+"\n" for row in controls))
    outcomes = subprocess.check_output([*cmd,"controls.jsonl"],cwd=work,text=True,env=env,timeout=300)
    print(json.dumps(dict(source=sha256(source.read_bytes()).hexdigest(), wires=lines[:3], values=lines[3:],
                          controls=controls, replies=outcomes.splitlines()), indent=2))


if __name__ == "__main__":
    collect(*(Path(p).resolve() for p in sys.argv[1:]))
