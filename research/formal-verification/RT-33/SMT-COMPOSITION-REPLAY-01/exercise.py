"""Run one development check or collect prospective workspace observations."""
import argparse
import copy
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path[:0] = [str(ROOT / "draft/build/server/tests"),
                str(HERE.parent / "SMT-SHARED-STATE-COMBINATION-01")]
from mcp_e2e import apply_request, local, scope, server, stop_suite_daemon
from check import EDITION, PACKAGE, binary, contract, field, literal, operations


def fixture(relation):
    # Reuse the authored declaration route without unrelated exported functions.
    ops = operations("relax_numeric")[:6]
    if relation == "development":
        return ops
    leaf, outer = ops[4:6]
    leaf["fields"][0]["type"] = "U8"
    ops[2] = contract("leaf_rule", [(["amount"], "U8"), (["active"], "Bool")], [
        binary("eq", field([], "active"), binary("ge", field([], "amount"), literal(1))),
    ])
    outer["parents"] = []
    outer["fields"] = []
    for name in ["left", "right"]:
        pin = {"struct_impl_hash": local("leaf")}
        if relation == "parent" and name == "left":
            outer["parents"].append({"name": name, **pin})
        else:
            outer["fields"].append({"name": name, "type": pin})
    ops[3] = contract("root_rule", [(["left", "amount"], "U8"), (["right", "amount"], "U8"),
                                   (["left", "active"], "Bool")], [
        {"op": "not", "operand": field(["left"], "active")},
        binary("eq", field(["right"], "amount"),
               binary("add", field(["left"], "amount"), literal(2))),
    ])
    return ops


def change(rows, case):
    row = rows[0]
    if case == "development":
        row["witness"]["part"]["active"] = True
        return
    model = row["witness"]
    if case == "flip":
        model["right"]["active"] = False
    elif case == "swap":
        model["left"], model["right"] = model["right"], model["left"]
    elif case == "sort":
        model["left"]["amount"] = False
    elif case == "range":
        model["left"]["amount"] = -1
        model["right"]["amount"] = 1
    elif case == "missing":
        del model["right"]["active"]
    elif case == "extra":
        model["other"] = 0
    elif case == "origin":
        row["rules"][-1]["component_path"] = ["left"]
    elif case == "rule":
        row["rules"][0]["rule_hash"] = row["rules"][-1]["rule_hash"]
    elif case == "root":
        row["struct_impl_hash"] = row["rules"][-1]["struct_impl_hash"]
    elif case == "duplicate":
        rows.append(copy.deepcopy(row))
    else:
        raise ValueError(case)


def encode(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode()


def collect(executable, state, relation, out):
    def save(name, value):
        (out / (name + ".json")).write_bytes(encode(value))

    try:
        with server(executable, state) as client:
            workspace = client.call("create_package", {"name": PACKAGE, "language_version": EDITION})
            request = apply_request(workspace["workspace_id"], 0, "composition-replay", fixture(relation))
            save("input", request)
            work = client.call("apply_change_set", request)
            save("authored", work)
            query = scope(work)
            save("request", query)

            def preview(name):
                result = client.call("verify_workspace", query)
                save(name, result)
                report = result["report"]["report"]
                print(relation, name, result["report"]["ok"], report["reused_state_checks"],
                      [r["status"] for r in report["state_composition_checks"]], flush=True)

            preview("fresh")
            preview("warm")
            file, = [p for p in (state / "proof-cache").iterdir()
                     if b'"component_path"' in p.read_bytes()]
            original = json.loads(file.read_bytes())
            save("receipt", {"key": file.name, **original})
            cases = ["development"] if relation == "development" else [
                "flip", "swap", "sort", "range", "missing", "extra", "origin", "rule", "root", "duplicate"]
            for case in cases:
                rows = copy.deepcopy(original["rows"])
                change(rows, case)
                digest = hashlib.sha256(encode([file.name, rows])).hexdigest()
                file.write_bytes(encode({"rows": rows, "digest": digest}))
                save(case + "-input", json.loads(file.read_bytes()))
                preview(case)
            file.write_bytes(encode(original))
            preview("restored")
    finally:
        stop_suite_daemon(state)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("executable", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--prospective", action="store_true")
    args = parser.parse_args()
    args.output.mkdir()
    binary_path = args.executable.resolve()
    (args.output / "identity.json").write_bytes(encode({
        "commit": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
        "binary": hashlib.sha256(binary_path.read_bytes()).hexdigest(),
        "python": sys.version,
        "solver": subprocess.check_output(["z3", "-version"], text=True).strip(),
    }))
    for relation in (["embedded", "parent"] if args.prospective else ["development"]):
        folder = args.output / relation
        folder.mkdir()
        with tempfile.TemporaryDirectory() as temp:
            collect(binary_path, Path(temp) / "data", relation, folder)
