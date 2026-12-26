"""Collect ordinary MCP outcomes. Mutations stay in disposable JSON images."""
import base64
import hashlib
import json
import os
from pathlib import Path
import runpy
import shlex
import subprocess
import sys
import tempfile
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
SERVER, Z3, CARCARA = [Path(os.environ[k]).resolve() for k in ("SERVER", "Z3", "CARCARA")]
INPUTS = json.loads((HERE / "inputs.json").read_bytes())
PROOF = (HERE / "bounds.alethe").read_bytes()
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from associated_operations_target import EDITION, PLAIN, function, publish_as, version
from mcp_e2e import (apply_request, local, published_verification_runs, scope, server,
                     shutdown_suite_daemons, stop_suite_daemon)
from package_certificates_target import import_stdlib, traced_z3

new_wires = runpy.run_path(str(HERE.parents[1] / "RT-33/SMT-FIRST-BYTE-COMBINATION-01/check.py"))["new_wires"]


def create(client, name):
    kinds = INPUTS["domains"].get(name, INPUTS["domains"]["reference"])
    fields = [dict(name=key, type=t) for key, t in zip(("low", "high"), kinds, strict=True)]

    def bound(path, op, value):
        return dict(op="binary", operator=op, right=dict(op="int", value=value),
                    left=dict(op="field", role="self", state="current", path=[path]))

    predicate = dict(op="binary", operator="and", left=bound("low", "ge", 0), right=bound("high", "le", 127))
    role = {"name": "self", "shape": {"fields": [{"path": [f["name"]], "type": f["type"]} for f in fields]}}
    rule = {"op": "put_state_contract", "id": "rules", "kind": "structure",
            "state_signature": {"compatibility": "static", "roles": [role]},
            "rules": [{"kind": "invariant", "check_boundary": "operation_exit", "predicate": predicate}]}
    current = client.call("create_package", {"name": "paired_bounds", "language_version": EDITION})
    typ = "paired_bounds.Entry"
    request = apply_request(current["workspace_id"], 0, name, [
        version(name.replace("_", "-")), PLAIN, rule,
        {"op": "put_structure", "id": "entry", "name": typ, "copy_policy": "copyable", "parents": [],
         "fields": fields, "contract_hash": local("rules")},
        {"op": "bind_structure", "name": typ, "structure": local("entry"), "expected_structure": None},
        function("make", f"(floor: {kinds[0]}, peak: {kinds[1]}) -> Structure<{typ}>",
                 INPUTS.get(name, INPUTS)["canonicalBody"]), *publish_as("make")])
    work = client.call("apply_change_set", request)
    snapshot = client.call("inspect_spg", {"workspace_id": work["workspace_id"]})
    tables = snapshot["tables"]
    ids = work["identities"]
    fn = tables["functions"][ids["make"]]
    observation = dict(request=request, ids=ids, function=fn, manifest=snapshot["manifest"],
                       signature=tables["function_signatures"][fn["functionSignatureHash"]],
                       structure=tables["structures"][ids["entry"]], contract=tables["contracts"][ids["rules"]],
                       rules=list(tables["contract_rules"].values()))
    return work, observation


def observe(client, work, logs, log):
    offsets = {p: p.stat().st_size for p in logs.iterdir()}
    pos = log.stat().st_size if log.exists() else 0
    result = client.call("verify_workspace", scope(work))
    report = result["report"]["report"]
    return dict(status=report["status"], ok=result["report"]["ok"],
                rows=report.get("state_construction_checks", []) + report.get("sequence_checks", []),
                wires=sorted(new_wires(logs, offsets)),
                checker=[json.loads(line) for line in log.read_bytes()[pos:].splitlines()] if log.exists() else [])


def cold(root, package, logs, log):
    std = package.name == "stdlib"
    folder = root / ("standard" if std else "paired")
    runs = [(r, ob) for r, ob in published_verification_runs(package) if "certificate" in r]
    with server(SERVER, folder, state_store="json") as client:
        if std:
            work = import_stdlib(client)
        else:
            imported = client.call("import_package", {"path": str(package)})
            work = client.call("open_workspace", {"snapshot_id": imported["snapshot_id"]})
        seed = (folder / "state.json").read_bytes()
        assert not (folder / "proof-cache").exists()
        cases = {"exact": observe(client, work, logs, log)}
    stop_suite_daemon(folder)
    for change in ("truncate", "foreign"):
        image = json.loads(seed)
        history = image["workspaces"][work["workspace_id"]]["program"]["tables"]["verification_runs"]
        altered = []
        for i, (run, _) in enumerate(runs):
            cert = history[run["runId"]]["certificate"]
            assert cert == run["certificate"]
            if change == "truncate":
                cert["payload"] = base64.b64encode(base64.b64decode(cert["payload"])[:-8 if not std else -1]).decode()
            elif std:
                cert["payload"] = runs[1-i][0]["certificate"]["payload"]
            else:
                cert["payload"] = next(r["certificate"]["payload"] for r, _ in
                                       published_verification_runs(ROOT / "draft/packages/stdlib") if "certificate" in r)
            altered.append(cert)
        damaged = folder.with_name(folder.name + change)
        damaged.mkdir(mode=0o700)
        (damaged / "state.json").write_text(json.dumps(image))
        with server(SERVER, damaged, state_store="json") as client:
            cases[change] = dict(observe(client, work, logs, log), supplied=altered)
        stop_suite_daemon(damaged)
    program = json.loads(seed)["workspaces"][work["workspace_id"]]["program"]
    return dict(runs=runs, cases=cases, program=program)


def collect(root):
    wrapper, logs = traced_z3(root)
    log = root / "checker.jsonl"
    proxy = root / "carcara"
    script = HERE.parent / "ALETHE-CONSTRUCTION-PREMISES-01/checker-proxy.py"
    proxy.write_text("#!/bin/sh\nexec " + shlex.join([sys.executable, str(script)]) + ' "$@"\n')
    proxy.chmod(0o700)
    data = {"tools": {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in (SERVER, Z3, CARCARA)},
            "base": subprocess.check_output(["git", "rev-parse", "fc466d20"], text=True).strip(), "sources": {}}
    with patch.dict(os.environ, Z3=str(wrapper), LLMLANG_CERTIFICATE_CARCARA=str(proxy),
                    LLMLANG_CERTIFICATE_CVC5=str(root / "absent"), AL_POINTS_CARCARA=str(CARCARA),
                    AL_POINTS_OBSERVATIONS=str(log)):
        for name in ("reference", "negative_floor", "large_peak", "computed", "publish"):
            state = root / name
            if name == "publish":
                key = data["sources"]["reference"]["rows"][0]["certificate_query_digest"]
                candidate = state / "proof-cache/certificates" / key
                candidate.parent.mkdir(parents=True)
                candidate.write_bytes(PROOF)
            with server(SERVER, state) as client:
                work, source = create(client, "reference" if name == "publish" else name)
                result = observe(client, work, logs, log)
                allowed = name in ("publish", "reference")
                reply = client.call("commit_workspace", scope(work), succeeds=allowed)
                data["sources"][name] = dict(result, source=source, gate=reply.get("code", "published"))
                if name == "publish":
                    package = Path(reply["package_path"])
                    data["state"] = cold(root, package, logs, log)
        data["stdlib"] = cold(root, ROOT / "draft/packages/stdlib", logs, log)
    return data


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as folder:
        try:
            print(json.dumps(collect(Path(folder)), indent=2))
        finally:
            shutdown_suite_daemons()
