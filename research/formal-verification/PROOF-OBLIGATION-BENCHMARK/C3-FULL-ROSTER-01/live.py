"""Replay pinned authoring functions with an unmodified server and fresh catalogs."""
import itertools
import json
import os
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
BENCH = HERE.parent
ROOT = HERE.parents[3]
SERVER = ROOT / "draft/build/server"
sys.path[:0] = [str(SERVER / "tests"), str(SERVER)]
import mcp_e2e as mcp
from package_certificates_target import traced_z3

STRICT = BENCH / "C3-MAINTAINED-TOOLCHAIN-01"
trace_boogie = runpy.run_path(str(STRICT / "probe.py"))["trace_boogie"]
triples = list(itertools.combinations(range(-2, 3), 3))
profiles = [str(n) for n in range(1, 41) if n not in (5, 6, 25)]
profiles += [f"5-{i}" for i in range(len(triples))]
profiles += ["1-drop", "2-skip", "31-locate", "29-O2", "32-O2", "34-O2"]


def sources(path):
    return {p.name.split(".")[0]: json.loads(p.read_bytes())["canonicalBody"]
            for p in path.glob("*.body.json")}


def author(c, profile):
    n = int(profile.split("-")[0])
    pattern = {28: "POB-028-MANAGED-FRAME", 13: "TOOLCHAIN-ROUTING-01", 24: "TOOLCHAIN-ROUTING-01",
               39: "POB039-ORDINARY*", 40: "POB-040-SOURCE*",
               33: "POB-033-ORDINARY*", 23: "POB-023-LINKED*"}.get(n, f"POB*{n:03}-*")
    folder, = [p for p in BENCH.glob(pattern) if p.is_dir()]
    script = {28: "replay.py", 36: "run.py"}.get(n, "check.py")
    g = runpy.run_path(str(folder / script))
    a = g.get("author")
    # These helpers normally load their MCP dependencies inside main().
    if n in (4, 29, 32, 34):
        from associated_operations_target import borrow, function, publish_as, version
        from state_mutation_target import binary, field
        from c_import_target import binding
        namespace = (a or g["offer"]).__globals__
        namespace.update(apply_request=mcp.apply_request, local=mcp.local, read_object=mcp.read_object,
                         scope=mcp.scope, borrow=borrow, function=function, publish_as=publish_as,
                         version=version, binary=binary, field=field, binding=binding)
    ref = "reference"
    if n in (8, 9, 10, 12, 14, 18, 19, 30):
        raw = json.loads((folder / "bodies.json").read_bytes())
        b = {k: v["canonicalBody"] for k, v in raw.items()}
    if n in (1, 3, 31):
        name = {"1-drop": "scalar_drop_last", "31": "step", "31-locate": "locate"}.get(profile, "scalar_reference")
        return a(c, (name,), name, True)
    if n == 2:
        name = "skip_first" if "-" in profile else ref
        return a(c, name, (name,), True)
    if n == 4:
        return g["offer"](c, "scalar_ref", g["operations"]("scalar_ref", True))
    if n == 5:
        body = g["instantiate"](g["BODIES"][ref], triples[int(profile.split("-")[1])])
        return a(c, "reference-" + profile.split("-")[1], body, symbolic=False)
    if n == 7:
        return a(c, ref, True, sources(folder))[0]
    if n == 8:
        return a(c, ref, b[ref], g["relation"]()[1])
    if n == 9:
        return g["authorize"](c, ref, b[ref], True)
    if n == 10:
        return a(c, "pob010_association", b, ("left", "right"))
    if n == 11:
        return a(mcp, c, "pair")[0]
    if n in (12, 18):
        return a(c, ref, b[ref])[0]
    if n in (13, 24):
        plan = json.loads((folder / "preregister.json").read_bytes())
        return a(c, sources(folder), g["expected_tables"](plan))
    if n == 14:
        return a(c, "pob014_claim_tagged", ("tagged",), b, True)
    if n == 15:
        return a(c, "pob015_strong_scalar", {"scalar": g["selected_bodies"]()["scalar"]}, True)
    if n == 16:
        return a(c, "multiplication", ("negative_first", "nonnegative_first"), True, "positive")[0]
    if n == 17:
        return a(c, "admitted", ("guarded", "cardinality"), True)
    if n == 19:
        return a(c, "low", g["PROTOCOL"]["cohort"]["mappings"]["low"], b)[0]
    if n == 20:
        from atomic_builtins import publish
        return a(c, publish(c.call, host_threads=True), ref, *g["CLAIMS"][ref])
    if n == 21:
        old = g["author_old"](c)
        prior = c.call("commit_workspace", mcp.scope(old))
        return g["author_new"](c, prior, old["identities"])
    if n == 22:
        return a(c, ref, *g["CASES"][ref])[0]
    if n == 23:
        return a(mcp, c, ref, sources(BENCH / "POB023-BOUNDED-TRACE-01"))[0]
    if n == 26:
        return a(c, "accepted", {ref: g["read"](folder / "bodies.json")[ref]}, True, False)[0]
    if n in (27, 33, 40):
        return a(c, "accepted", g["PHASES"]["accepted"])
    if n == 28:
        return g["author_variant"](c, ref)[1]
    if n in (29, 32, 34):
        name = g["SCALARS"][0]
        goal = "O2" if "-" in profile else "O1"
        return a(c, name + "_" + goal.lower(), (name,), goal)
    if n == 30:
        return a(c, "majority_full", {"majority": b["majority"]}, True, g["O1"] + g["O2"])
    if n == 35:
        return a(c, "reference_o1_o2", (ref,), ("o1", "o2"))
    if n == 36:
        return a(c, "pob036_identity_full", (("operation", "identity", True),))
    if n == 37:
        return a(c, "admitted", ((ref, True),))
    if n == 38:
        return a(c, "admitted", g["PROFILES"]["admitted"])
    if n == 39:
        return g["edit"](c, mcp, "positive", g["POSITIVE"], True)[0]
    raise ValueError(profile)


def collect(exe, profile, scratch):
    z3, logs = traced_z3(scratch)
    boogie, proofs = trace_boogie(scratch)
    calls = []
    try:
        with patch.dict(os.environ, Z3=str(z3), BOOGIE=str(boogie)):
            with mcp.server(exe, scratch / "catalog") as c:
                original = c.client.call_tool

                def record(name, arguments):
                    result = original(name, arguments)
                    if name in ("apply_change_set", "verify_workspace"):
                        calls.append([name, arguments, result.get("structuredContent") or json.loads(result["content"][0]["text"])])
                    return result

                c.client.call_tool = record
                work = author(c, profile)
                before = {p: p.stat().st_size for d in (logs, proofs) for p in d.iterdir()}
                c.call("verify_workspace", mcp.scope(work))
                def wire(d):
                    return sorted(p.read_text()[before.get(p, 0):] for p in d.iterdir()
                                  if p.stat().st_size > before.get(p, 0))
                return dict(profile=profile, calls=calls, z3=wire(logs), boogie=wire(proofs))
    finally:
        mcp.shutdown_suite_daemons()


if __name__ == "__main__":
    exe, out, *selected = sys.argv[1:]
    if selected and selected[0] == "one":
        with tempfile.TemporaryDirectory() as scratch:
            result = collect(Path(exe).resolve(), selected[1], Path(scratch))
            Path(out).write_text(json.dumps(result, sort_keys=True))
    else:
        dest = Path(out)
        dest.mkdir(exist_ok=True)
        for key in selected or profiles + ["strict"]:
            print(key, flush=True)
            target = dest / (key + ".json")
            with tempfile.TemporaryDirectory() as scratch:
                if key == "strict":
                    cmd = [STRICT / "probe.py", exe, Path(scratch) / "run"]
                else:
                    cmd = [__file__, exe, target, "one", key]
                subprocess.run([sys.executable, "-B", *cmd], timeout=180, check=True,
                               stdout=target.open("w") if key == "strict" else None)
