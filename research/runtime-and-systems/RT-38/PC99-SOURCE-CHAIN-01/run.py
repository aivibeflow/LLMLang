"""Run from this directory. Each row contains the seven ABI inputs and six observed results."""
import ctypes
import hashlib
import itertools
import json
from pathlib import Path
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[3] / "draft/build/server/tests"))
from c_import_target import VERSION, binding
from c_pointer_target import function
from mcp_e2e import apply_request, local, scope, server, shutdown_suite_daemons

SIGNATURE = "(cmd: I64, cursor: I64, child: I64, pte: I64, waiting: I64, priority: I64, request: I64) -> I64"
RULES = {
    "advance": "(cmd == 1 and result == 4096) or (cmd != 1 and result == cursor)",
    "install": "(cmd == 1 and result == 1) or (cmd == 4 and pte == 0 and result == 0) or "
               "(cmd != 1 and (cmd != 4 or pte != 0) and result == child)",
    "publish_page": "(cmd == 2 and result == child) or (cmd == 3 and result == 0) or "
                    "(cmd != 2 and cmd != 3 and result == pte)",
    "endpoint": "(cmd == 5 and result == 1) or (cmd == 6 and result == 0) or "
                "(cmd != 5 and cmd != 6 and result == waiting)",
    "reprioritize": "(cmd > 7 and request <= 255 and result == request) or "
                    "((cmd <= 7 or request > 255) and result == priority)",
    "reply": "((cmd == 0 or cmd == 1) and result == child) or "
             "(cmd == 2 and ((child == 0 and result == 1) or (child != 0 and result == pte))) or "
             "(cmd == 3 and ((child == 0 and result == 1) or (child != 0 and result == 0))) or "
             "(cmd == 4 and result == pte) or (cmd == 5 and result == waiting) or "
             "(cmd == 6 and ((waiting == 1 and result == 7) or (waiting != 1 and result == 0))) or "
             "(cmd == 7 and (((waiting == 1 or priority <= 252) and result == 2) or "
             "(waiting != 1 and priority > 252 and result == 1))) or "
             "((cmd < 0 or cmd > 7) and ((request > 255 and result == 4) or (request <= 255 and result == 0)))",
}


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def prove():
    output = subprocess.check_output(["lean", "Chain.lean"], text=True).splitlines()
    assert output[1:] == [f"'{name}' depends on axioms: [propext]"
                          for name in ("simulation", "traces", "reachable", "lifecycle", "transfer", "finiteProvider")], output
    bodies = json.loads(output[0])
    assert [k for k, _ in bodies] == list(RULES)
    return dict(bodies), output[1:]


def negative_controls(client, bodies):
    """Require the unchanged ensures clauses to reject three real body changes."""
    results = {}
    for name, old, new in [
        ("advance", "return cursor;", "if cmd == 4i64 { return 0i64; } return cursor;"),
        ("endpoint", "return 0i64;", "return waiting;"),
        ("reply", "priority > 252i64", "priority < 252i64"),
    ]:
        assert bodies[name].count(old) == 1
        mutant = bodies[name].replace(old, new)
        package = "control_" + name
        workspace = client.call("create_package", {"name": package, "language_version": "2.5.8.1.1"})
        rule = {"op": "put_contract", "id": "plain", "rules": [
            {"kind": "ensures", "predicate": RULES[name]}]}
        current = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, package,
            [VERSION, rule, function(name, SIGNATURE, mutant), *binding(name, exported=True)]))
        denied = client.call("commit_workspace", scope(current), succeeds=False)
        assert denied["code"] == "VerificationFailed", denied
        results[name] = dict(canonicalBody=mutant, identities=current["identities"], denial=denied)
    return results


def exercise(client, bodies):
    workspace = client.call("create_package", {"name": "source_chain", "language_version": "2.5.8.1.1"})
    operations = [VERSION]
    for name, body in bodies.items():
        rule = name + "_contract"
        decl = function(name, SIGNATURE, body)
        interface, *other = binding(name, exported=True)
        decl["provided_contract"] = interface["public_contract"] = local(rule)
        operations.extend([{"op": "put_contract", "id": rule, "rules": [
            {"kind": "ensures", "predicate": RULES[name]}]}, decl, interface, *other])
    current = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "chain", operations))
    verification = client.call("verify_workspace", scope(current))["report"]["report"]
    assert verification["status"] == "VERIFIED" and len(verification["checks"]) == 6, verification
    assert not verification["primitive_boundaries"]
    assert all(x["body"] == x["refinement"] == "verified" for x in verification["checks"])
    snap = client.call("commit_workspace", scope(current))
    folder = Path(snap["package_path"])
    assert client.call("import_package", {"path": str(folder)})["snapshot_id"] == snap["snapshot_id"]

    def load(name):
        return json.loads((folder / (name + ".json")).read_text())

    ids = current["identities"]
    rows = {row["implHash"]: row for row in load("functions")}
    build = client.call("build_package", {"snapshot_id": snap["snapshot_id"], "target": "linux-x86_64",
                                         "artifact_kind": "c_shared", "optimize": True})
    assert build["snapshot_id"] == snap["snapshot_id"]
    artifact = Path(build["artifact"])
    lib = ctypes.CDLL(str(artifact))
    functions = []
    for name, body in bodies.items():
        symbol = "llmlang_c_" + name
        export, = [x for x in load("exports") if x["declaration"]["symbol"] == symbol]
        bound, = [x for x in load("bindings") if x["interfaceHash"] == export["interfaceHash"]]
        assert bound["implHash"] == ids[name]
        row = rows[ids[name]]
        assert row["providedContractHash"] == ids[name + "_contract"]
        stored = row["canonicalBody"]
        assert (stored["source"] if isinstance(stored, dict) else stored) == body
        fn = getattr(lib, symbol)
        fn.argtypes = [ctypes.c_int64] * 7
        fn.restype = ctypes.c_int64
        functions.append(fn)
    attempts = []
    for m, w, p, c in itertools.product(range(4), range(2), (250, 255), range(11)):
        args = [c, 4096 if m else 0, int(m in (1, 2)), int(m == 2), w, p, {8:250, 9:256, 10:255}.get(c, 0)]
        attempts.append([args, [fn(*args) for fn in functions]])
    tables = {p.name: digest(p) for p in folder.glob("*.json")}
    return dict(attempts=attempts, snapshot=snap["snapshot_id"], functions=rows, tables=tables,
                identities=ids, artifact=digest(artifact), checks=verification["checks"])


if __name__ == "__main__":
    assert __debug__
    binary = Path(sys.argv[1]).resolve(strict=True)
    bodies, axioms = prove()
    with tempfile.TemporaryDirectory() as temp:
        try:
            with server(binary, Path(temp) / "state", timeout=120) as client:
                receipt = exercise(client, bodies)
                receipt["controls"] = negative_controls(client, bodies)
        finally:
            shutdown_suite_daemons()
    receipt.update(server=digest(binary), axioms=axioms, inputs={p:digest(Path(p)) for p in
                   ("Chain.lean", "run.py", "PROTOCOL.md", "upstream.sha256")},
                   versions=[subprocess.check_output([x, "--version"], text=True).strip()
                             for x in ("lean", "rustc", "python3")])
    print(json.dumps(receipt, sort_keys=True, indent=2))
