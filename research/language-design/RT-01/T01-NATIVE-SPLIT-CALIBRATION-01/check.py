"""Calibrate T01 reference and omission exports on the maintained native ABI."""

import argparse
import ctypes
from hashlib import file_digest, sha256
from itertools import product
import json
from pathlib import Path
import platform
import runpy
import stat
from tempfile import TemporaryDirectory


HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
DEVELOPMENT = json.loads((HERE / "development.json").read_text())
BODIES = json.loads((HERE / "bodies.json").read_text())
BASE = runpy.run_path(str(HERE.parent / "PRICING-PILOT-PREFLIGHT-01" / "run.py"))
SIGNATURE = BASE["PARAMETERS"]
TARGET = BASE["TARGET"]
apply_request, local, scope = (BASE[name] for name in ("apply_request", "local", "scope"))
contract, function = (BASE[name] for name in ("contract", "function"))
mcp_server = BASE["server"]


def sha(path):
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def compact(value):
    return json.dumps(value, ensure_ascii=True, sort_keys=True, separators=(",", ":")).encode()


def ranges(case):
    return tuple(range(minimum, maximum + 1) for minimum, maximum in (case["u"], case["q"]))


def identity(case):
    return f'{case["axis"]}/{case["starter"]}'


def exact_spec(case, arm):
    """Translate frozen business parameters into an exact source contract."""
    axis = case["axis"]
    u, q = (case[key].copy() for key in ("u", "q"))
    body = BODIES["ordinary"]["canonicalBody"]
    rules = ["result == u * q"]
    if arm == "omission" and axis == "unit_bounds":
        u[1] -= 1
    if arm == "omission" and axis == "minimum_lot":
        q[0] += 1
    if arm == "omission" and axis == "signed_returns":
        body = BODIES["wrong_return_sign"]["canonicalBody"]
        rules = ["q >= 0 or result == 0 - u * q", "q < 0 or result == u * q"]
    if arm == "reference" and axis == "pack_size":
        body = BODIES["pack"]["canonicalBody"].replace("@pack@", str(case["pack"]))
        rules = [f'result == u * q * {case["pack"]}']
    if arm == "reference" and axis == "max_line":
        body = BODIES["maximum"]["canonicalBody"].replace("@cap@", str(case["cap"]))
        rules = [f'u * q > {case["cap"]} or result == u * q',
                 f'u * q <= {case["cap"]} or result == {case["cap"]}']
    return [f"{u[0]} <= u <= {u[1]}", f"{q[0]} <= q <= {q[1]}"], rules, body


def apply(client, workspace, label, ops):
    response = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], workspace["revision"], label, ops))
    assert response["revision"] == workspace["revision"] + 1
    return response


def view(client, work):
    return client.call("inspect_workspace", {"workspace_id": work["workspace_id"]})


def verify(client, work):
    reply = client.call("verify_workspace", scope(work))
    status = reply["report"]["report"]["status"]
    assert reply["report"]["ok"] and status == "VERIFIED", reply
    return status


def starter(client, empty, case):
    if case["starter"] == "empty":
        initial = view(client, empty)
        assert initial["revision"] == 0 and initial["version"] is None and not initial["exports"]
        return empty, None
    body = BODIES["legacy"]["canonicalBody"]
    domain = ("0 <= u <= 2000", "1 <= q <= 20")
    legacy = apply(client, empty, "legacy", [
        {"op": "set_version", "version": "1", "expected_version": None},
        contract("legacy_contract", domain, ("result == u * q + 1",)),
        *function("quote", SIGNATURE, body, local("legacy_contract"), exported=True),
    ])
    assert verify(client, legacy) == "VERIFIED"
    before = client.call("commit_workspace", scope(legacy))
    pin = legacy["identities"]["quote"]
    reopened = client.call("open_workspace", {"snapshot_id": before["snapshot_id"]})
    assert reopened["revision"] == 0 and reopened["base_snapshot"] == before["snapshot_id"]
    row = read(client, "snapshot", before["snapshot_id"], "functions", pin)
    assert row["canonical_body"] == body
    return reopened, {"implementation": pin, "snapshot": before["snapshot_id"], "body": body}


def read(client, kind, parent, table, item):
    uri = f"llmlang://{kind}/{parent}/object/{table}/{item}"
    reply = client.request("resources/read", uri=uri)
    assert reply["contents"][0]["uri"] == uri
    return json.loads(reply["contents"][0]["text"])["row"]


def author(client, case, sequence):
    package = client.call("create_package", {
        "name": f"t01_native_{sequence:02d}", "language_version": "2.5.8.1.1",
    })
    work, previous = starter(client, package, case)
    ops = [{"op": "set_version", "version": "2" if previous else "1",
            "expected_version": "1" if previous else None}]
    chosen_arms = ("reference", "omission")
    paths = {}
    for arm in chosen_arms:
        requires, ensures, body = exact_spec(case, arm)
        label = f"{arm}_contract"
        name = "quote" if arm == "reference" else arm
        ops.append(contract(label, requires, ensures))
        operations = function(name, SIGNATURE, body, local(label), exported=True)
        if previous and arm == "reference":
            operations[2]["expected_implementation"] = previous["implementation"]
        ops.extend(operations)
        paths[arm] = (name, label, body, requires, ensures)
    updated = apply(client, work, "updated", ops)
    ids = updated["identities"]
    assert verify(client, updated) == "VERIFIED"
    proposed = client.call("commit_workspace", scope(updated))
    snapshot = proposed["snapshot_id"]
    imported = client.call("import_package", {"path": proposed["package_path"]})
    assert imported["snapshot_id"] == snapshot
    subjects = {}
    raw = client.call("inspect_spg", {"snapshot_id": snapshot, "table": "contract_rules"})
    declared = [read(client, "snapshot", snapshot, "contract_rules", key)
                for key in raw["tables"]["contract_rules"]]
    for arm, (name, label, body, requires, ensures) in paths.items():
        function_row = read(client, "snapshot", snapshot, "functions", ids[name])
        assert function_row["canonical_body"] == body and function_row["provided_contract_hash"] == ids[label]
        rules = {tag: sorted(row["predicate"] for row in declared
                             if row["kind"] == tag and row["contract_hash"] == ids[label])
                 for tag in ("requires", "ensures")}
        assert rules == {"requires": sorted(requires), "ensures": sorted(ensures)}
        subjects[arm] = {"implementation": ids[name], "contract": ids[label], "rules": rules,
                         "canonical_body": body}
    if previous:
        assert read(client, "snapshot", previous["snapshot"], "functions", previous["implementation"])[
            "canonical_body"] == previous["body"]
    built = client.call("build_package", {"snapshot_id": snapshot, "target": TARGET,
                                         "artifact_kind": "c_shared", "optimize": False})
    return Path(built["artifact"]), subjects, previous


def requirements_hold(predicates, u, q):
    """Evaluate only the two exact published interval clauses."""
    return all(int(low) <= {"u": u, "q": q}[key] <= int(high)
               for low, key, high in (text.split(" <= ") for text in predicates))


def oracle(case, u, q, *, omission=False):
    """Use arbitrary-precision repeated addition and a cap on accumulated cents."""
    if omission and case["axis"] == "unit_bounds" and u == case["u"][1]:
        return None
    if omission and case["axis"] == "minimum_lot" and q == case["q"][0]:
        return None
    count = sum(1 for _ in range(abs(q)))
    if not omission and case["axis"] == "pack_size":
        count = sum(1 for _ in product(range(count), range(case["pack"])))
    cents = sum(u for _ in range(count))
    if q < 0 and not (omission and case["axis"] == "signed_returns"):
        cents = -cents
    if not omission and case["axis"] == "max_line":
        cents = sorted((cents, case["cap"]))[0]
    return cents


def compare(binary, subjects, case):
    library = ctypes.CDLL(str(binary))
    reference, omission = library.llmlang_c_quote, library.llmlang_c_omission
    for symbol in (reference, omission):
        symbol.argtypes, symbol.restype = (ctypes.c_int64, ctypes.c_int64), ctypes.c_int64
    captures = []
    counts = {"reference_calls": 0, "omission_calls": 0, "domain_refusals": 0, "value_differences": 0}
    for u, q in product(*ranges(case)):
        assert requirements_hold(subjects["reference"]["rules"]["requires"], u, q)
        known, absent = oracle(case, u, q), oracle(case, u, q, omission=True)
        assert reference(u, q) == known
        counts["reference_calls"] += 1
        admitted = requirements_hold(subjects["omission"]["rules"]["requires"], u, q)
        assert admitted == (absent is not None)
        if admitted:
            assert omission(u, q) == absent
            counts["omission_calls"] += 1
        if absent != known:
            counts["value_differences" if admitted else "domain_refusals"] += 1
            captures.append([u, q, known, absent])
    assert captures, case
    return counts | {"first_witness": captures[0], "witness_sha256": sha256(compact(captures)).hexdigest()}


def coverage(cases):
    design = {(axis, starter) for axis in PROTOCOL["axes"] for starter in PROTOCOL["starters"]}
    assert len(cases) == len(design)
    assert {(case["axis"], case["starter"]) for case in cases} == design


def run(binary, cases, root):
    """Keep all source, daemon catalog, emitted package and ELF work under root."""
    coverage(cases)
    assert sha(binary) == PROTOCOL["server_sha256"]
    results = {}
    with TemporaryDirectory(prefix="native-", dir=root) as temp:
        try:
            with mcp_server(binary, Path(temp)) as client:
                for sequence, case in enumerate(cases, 1):
                    artifact, subjects, previous = author(client, case, sequence)
                    try:
                        results[identity(case)] = {
                            "observation": compare(artifact, subjects, case),
                            "subjects": subjects, "starter": previous, "artifact_sha256": sha(artifact),
                        }
                    finally:
                        artifact.unlink()
        finally:
            BASE["shutdown_suite_daemons"]()
    return results


def private(binary, root):
    root = root.resolve(strict=True)
    assert root.is_relative_to(Path("/tmp")) and stat.S_IMODE(root.stat().st_mode) == 0o700
    assert not root.is_relative_to(HERE.parents[3])
    envelope = json.loads((root / "frozen.json").read_text())
    cases = [entry["case"] for entry in envelope]
    public_coordinates = {pair for case in DEVELOPMENT for pair in product(*ranges(case))}
    assert all(public_coordinates.isdisjoint(product(*ranges(case))) for case in cases)
    assert all(case["u"][0] > 2000 for case in cases)
    assert stat.S_IMODE((root / "frozen.json").stat().st_mode) == 0o600
    results = run(binary, cases, root)
    (root / "checked.json").write_text(json.dumps(results, indent=2, sort_keys=True) + "\n")
    roots = {entry["id"]: sha256(b"llmlang-t01-case-v1\0" + bytes.fromhex(entry["salt"]) +
                                 compact({key: value for key, value in entry.items() if key != "salt"})).hexdigest() for entry in envelope}
    return {"cohort": "T01-private-preparation", "cases": len(envelope),
            "exact_native_references_passed": len(results), "negative_controls_discriminated": len(results),
            "coverage": "all five public axes, both starter classes, input coordinates disjoint from the base T01 rectangle and development",
            "algorithm": "sha256('llmlang-t01-case-v1\\0' || 32 random bytes || sorted compact ASCII JSON record except salt)",
            "commitments": roots}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("--private-root", type=Path)
    args = parser.parse_args()
    if args.private_root:
        result = private(args.server.resolve(), args.private_root)
    else:
        result = {"server_sha256": sha(args.server), "protocol_sha256": sha(HERE / "protocol.json"),
                  "python": platform.python_version(), "cells": run(args.server.resolve(), DEVELOPMENT, None)}
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
