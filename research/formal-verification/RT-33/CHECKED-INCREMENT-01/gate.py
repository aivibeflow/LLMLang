"""Trusted, single-revision experimental adapter. Only submitted.json is adversarial."""
import hashlib
import json
import os
from pathlib import Path
import re
import resource
import runpy
import subprocess
import sys
import time

HERE = Path(__file__).resolve().parent
CLOSURE = HERE.parent / "VCG-COMPLETE-ARTIFACT-01/check.py"
closure = runpy.run_path(str(CLOSURE))
vir = runpy.run_path(str(HERE.parent / "NATIVE-VIR-SPG-01/check.py"))
lean = Path(os.environ["LEAN"]).resolve()


def sha(path):
    with Path(path).open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def canonical(value):
    return json.dumps(value, separators=(",", ":"), sort_keys=True, allow_nan=False)


def digest(value):
    return hashlib.sha256(canonical(value).encode()).hexdigest()


def meter(start):
    return dict(ns=time.monotonic_ns()-start,
                self_high_water_KiB=resource.getrusage(resource.RUSAGE_SELF).ru_maxrss,
                largest_child_KiB=resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss)


def prepare(work):
    start = time.monotonic_ns()
    work.mkdir()
    audits = {}
    for name, path in closure["MODULES"].items():
        (work/path.name).write_bytes(path.read_bytes())
        audits[name] = closure["compile"](lean, work, name)
    return dict(audits=audits, compilation=meter(start))


class Refusal(Exception):
    pass


def need(ok, reason="UNSUPPORTED_PROFILE"):
    if not ok:
        raise Refusal(reason)


def singleton(table):
    need(len(table) == 1)
    return next(iter(table.items()))


def review(program, report):
    profile = HERE/"review.json"
    need(sha(profile) == "f51ddd7913602fa6339b639b84c8e4c69b41761e033add7cb31fe44969588456", "REQUIREMENTS_REVIEW")
    approved = json.loads(profile.read_text())
    tables = program["tables"]
    for key in ["manifest", "selection"]:
        need(program[key] == approved[key])
    for key, rows in approved["fixed"].items():
        need(tables[key] == rows, "REQUIREMENTS_REVIEW" if key.startswith("contract") else "UNSUPPORTED_PROFILE")
    need(set(tables) == set(approved["fixed"]) | {"bindings","versions","functions","interfaces"})
    impl, f = singleton(tables["functions"])
    iface, api = singleton(tables["interfaces"])
    version, v = singleton(tables["versions"])
    contract, _ = singleton(tables["contracts"])
    signature, sig = singleton(tables["function_signatures"])
    need(v["version"] == "1" and v["version_hash"] == version)
    need(api == dict(name=program["name"]+".f", interface_hash=iface, public_contract_hash=contract))
    need(f == dict(arch="",os="",impl_hash=impl,function_signature_hash=signature,
                   provided_contract_hash=contract,canonical_body=f["canonical_body"]))
    need(tables["bindings"] == {f"{version}:{iface}::": dict(arch="",os="",impl_hash=impl,
        interface_hash=iface,version_hash=version)})
    need(report["status"] == report["scalar_status"] == "VERIFIED" and
         not report["calls"] and not report["primitive_boundaries"] and
         not report["no_behavioral_obligations"] and len(report["checks"]) == 1)
    check = report["checks"][0]
    need(check["body"] == check["refinement"] == "verified" and
         all(check["domains"][role]["status"] == "inhabited" for role in ("public","provided")))
    need(report["identities"] == {check["function"]:dict(implementation_hash=impl,
        provided_contract_hash=contract, required_or_public_contract_hash=contract)})
    need(report["contract_ir"] == {impl:approved["ir"]}, "REQUIREMENTS_REVIEW")
    return sig["function_signature_content"], f["canonical_body"]


def tools(server, work, report):
    files = dict(server=server, lean=lean, python=sys.executable, generator=__file__,
                 lean_shared=lean.parents[1]/"lib/lean/libleanshared.so", closure=CLOSURE,
                 reader=vir["__file__"], hook=HERE/"hook.rs", template=HERE/"Proof.lean.in",
                 review=HERE/"review.json", Boogie=os.environ["BOOGIE"], Z3=os.environ["Z3"],
                 boogie_real=os.environ["LLMLANG_REAL_BOOGIE"])
    for name, path in closure["MODULES"].items():
        files[path.name] = path
        files[name+".olean"] = work/(name+".olean")
    for origin, directory in [("boogie",Path(files["boogie_real"]).parent),
                              ("runtime",Path(os.environ["DOTNET_ROOT"])/"shared/Microsoft.NETCore.App")]:
        for path in directory.rglob("*"):
            if path.is_file():
                files[origin+"/"+str(path.relative_to(directory))] = path
    hashes = {name:sha(path) for name,path in files.items()}
    for name in ("Z3", "Boogie"):
        need(report["tools"][name]["executable_sha256"] == hashes[name], "TOOL_MISMATCH")
    return dict(hashes=hashes, versions=report["tools"], python=sys.version,
                lean=subprocess.check_output([lean,"--version"],text=True).strip())


def generate(request, state, work):
    req = HERE/"requirement.json"
    need(sha(req) == "3c332b7258fdf2f685f0401764aaf831edd88c1f1bcbf053ba5ab6723275a02f", "REQUIREMENTS_REVIEW")
    requirement = json.loads(req.read_text())
    program, report = request["program"], request["report"]
    # Preview appends verification records. They never authorize the separate check.
    program = {**program, "tables":{k:v for k,v in program["tables"].items()
               if k not in ("verification_obligations","verification_runs")}}
    signature, source = review(program, report)
    need(re.fullmatch(r"\{ return n \+ [1-9][0-9]{0,17}; \}",source))
    ir = vir["lower"](source,signature)
    total = ["add","input",["literal",ir["rhs_i64"]]]
    paths = [dict(guard=[[["i64",total],True]],exit=["returned",total],cell=total),
             dict(guard=[[["i64",total],False]],exit="overflow",cell="entry_cell")]
    proof = (HERE/"Proof.lean.in").read_text().replace("@signature@",closure["quote"](signature))
    proof = proof.replace("@source@",closure["quote"](source)).replace("@paths@",closure["path_list"](paths))
    roles = requirement["obligations"]
    rows = []
    for role, path in zip(roles,paths,strict=True):
        declaration = proof.split("theorem "+role+" ")[1].split("\n\n")[0]
        query, tactic = declaration.split(" := by\n",1)
        rows.append(dict(role=role,path=path,query=query,proof=tactic))
    bpl = report["boogie_source_sha256"]
    need(sha(state/(bpl+".bpl")) == bpl, "QUERY_MISMATCH")
    return dict(subject=dict(workspace=request["workspace"],revision=request["revision"],program=program),
                requirement=sha(req), assumptions=requirement["assumptions"], obligations=rows,
                backend=dict(bpl=bpl,checks=report["checks"],timeout=report["timeout_seconds"]),
                tools=tools(request["server"],work,report), rule="Lean4-closure-v1",certificate=proof)


def unique(pairs):
    need(len(dict(pairs)) == len(pairs), "MALFORMED")
    return dict(pairs)


def check(expected, state, work, log):
    submitted = state/"submitted.json"
    need(submitted.is_file(), "MISSING_EVIDENCE")
    packet = json.loads(submitted.read_text(),object_pairs_hook=unique)
    log["received"] = digest(packet)
    need(packet["rule"] == expected["rule"], "UNSUPPORTED_RULE")
    need([r["role"] for r in packet["obligations"]] == ["success","overflow"], "INCOMPLETE")
    for field, error in [("subject","STALE_SUBJECT"),("tools","STALE_TOOLS"),
                         ("assumptions","STALE_ASSUMPTIONS"),("backend","STALE_BACKEND"),
                         ("obligations","STALE_QUERY"),("certificate","UNCHECKABLE_CERTIFICATE")]:
        need(canonical(packet[field]) == canonical(expected[field]), error)
    need(canonical(expected) == canonical(packet), "STALE_ENVELOPE")
    # Never import or execute supplied code. Rebuild reviewed bytes and check again.
    (work/"Proof.lean").write_text(expected["certificate"])
    timeout = 0.000001 if (state/"short-budget").exists() else 55
    log["timeout_s"] = timeout
    start = time.monotonic_ns()
    try:
        run = subprocess.run([lean,"-DwarningAsError=true","-o","Proof.olean","Proof.lean"],
            cwd=work,env={"LEAN_PATH":str(work)},capture_output=True,text=True,timeout=timeout)
    finally:
        log["checking"] = meter(start)
    log["audit"] = run.stdout.splitlines()
    need(run.returncode == 0 and not run.stderr, "UNCHECKABLE_CERTIFICATE")
    names = ["decoded","bound","success","overflow","complete"]
    need(len(log["audit"]) == len(names), "INCOMPLETE_AUDIT")
    for name,line in zip(names,log["audit"],strict=True):
        prefix = f"'{name}' depends on axioms: ["
        need(line.startswith(prefix) and line.endswith("]") and
             set(line[len(prefix):-1].split(", ")) <= {"propext","Quot.sound","Classical.choice"}, "AXIOM")
    log["object"] = sha(work/"Proof.olean")
    return "ACCEPTED"


def main():
    state = Path(os.environ["LLMLANG_BPL_CAPTURE"])
    work = state/"modules"
    request = json.load(sys.stdin)
    log = {"request":request}
    start = time.monotonic_ns()
    try:
        expected = generate(request,state,work)
        log["generation"] = meter(start)
        log["expected"] = digest(expected)
        (state/"expected.json").write_text(canonical(expected))
        result = check(expected,state,work,log)
    except Refusal as error:
        result = str(error)
    except subprocess.TimeoutExpired:
        result = "TIMEOUT"
    except (KeyError,ValueError,TypeError):
        result = "MALFORMED"
    log["result"] = result
    (state/"event.json").write_text(canonical(log))
    print(result)


if __name__ == "__main__":
    main()
