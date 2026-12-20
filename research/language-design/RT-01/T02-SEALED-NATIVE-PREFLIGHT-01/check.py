"""Run T02 exact native policy and stale binding checks on local authorized fixtures."""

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
PUBLIC = json.loads((HERE / "public-control.json").read_text())
BODIES = json.loads((HERE / "bodies.json").read_text())
BASE = runpy.run_path(str(HERE.parent / "PRICING-PILOT-PREFLIGHT-01" / "run.py"))
SIGNATURE = BASE["PARAMETERS"]
TARGET = BASE["TARGET"]
apply_request, local, scope = (BASE[key] for key in ("apply_request", "local", "scope"))
contract, function = (BASE[key] for key in ("contract", "function"))


def compact(data):
    return json.dumps(data, sort_keys=True, ensure_ascii=True, separators=(",", ":")).encode()


def sha(path):
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def label(case):
    return f'{case["axis"]}/{case["starter"]}'


def inclusive(pair):
    low, high = pair
    return range(low, high + 1)


def body(policy):
    if policy is None:
        return BODIES["gross"]["canonicalBody"]
    source = BODIES["policy"]["canonicalBody"]
    values = policy | {"cmp": ">=" if policy["inclusive"] else ">"}
    for key, value in values.items():
        source = source.replace(f"@{key}@", str(value))
    return source


def domain(case):
    return [f"{minimum} <= {parameter} <= {maximum}"
            for parameter in ("u", "q") for minimum, maximum in (case[parameter],)]


def exact_rules(policy):
    """Give a total single-valued contract for the actual exported function."""
    if policy is None:
        return ["result == u * q"]
    threshold, reduction, floor, qmax = (policy[name] for name in ("threshold", "reduction", "floor", "qmax"))
    inside, outside = (">=", "<") if policy["inclusive"] else (">", "<=")
    unchanged = "result == u * q"
    net = f"u * q - {reduction}"
    excluded = f"q > {qmax} or u * q {outside} {threshold}"
    return [
        f"q <= {qmax} or {unchanged}",
        f"u * q {inside} {threshold} or {unchanged}",
        f"{excluded} or {net} >= {floor} or result == {floor}",
        f"{excluded} or {net} < {floor} or result == {net}",
    ]


def change(client, workspace, key, ops):
    result = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], workspace["revision"], key, ops))
    assert result["revision"] == workspace["revision"] + 1
    return result


def verify_and_commit(client, workspace):
    verified = client.call("verify_workspace", scope(workspace))["report"]
    assert verified["ok"] and verified["report"]["status"] == "VERIFIED", verified
    result = client.call("commit_workspace", scope(workspace))
    assert result["revision"] == workspace["revision"]
    return result


def policy_ops(name, case, policy):
    goal = f"{name}_contract"
    return [contract(goal, domain(case), exact_rules(policy)),
            *function(name, SIGNATURE, body(policy), local(goal), exported=True)]


def read_record(client, snapshot, table, key):
    uri = f"llmlang://snapshot/{snapshot}/object/{table}/{key}"
    content, = client.request("resources/read", uri=uri)["contents"]
    assert content["uri"] == uri
    return json.loads(content["text"])["row"]


def selected(workspace, name):
    matches = [item for item in workspace["exports"] if item["name"] == name]
    selected_export, = matches
    return selected_export["impl_hash"]


def starter(client, initial, case):
    prior = case["prior"] if case["starter"] == "neighbor_revision" else None
    work = change(client, initial, "prior", [
        {"op": "set_version", "version": "1", "expected_version": None},
        *policy_ops("quote", case, prior),
    ])
    snapshot = verify_and_commit(client, work)["snapshot_id"]
    old_pin = work["identities"]["quote"]
    assert read_record(client, snapshot, "functions", old_pin)["canonical_body"] == body(prior)
    resumed = client.call("open_workspace", {"snapshot_id": snapshot})
    assert resumed["base_snapshot"] == snapshot and resumed["revision"] == 0
    assert selected(resumed, "quote") == old_pin
    return resumed, snapshot, old_pin


def author(client, case, sequence, stale_quote=False):
    workspace = client.call("create_package", {
        "name": f"t02_calibration_{sequence:02d}", "language_version": "2.5.8.1.1",
    })
    reopened, previous_snapshot, old_pin = starter(client, workspace, case)
    reference_name = "intended" if stale_quote else "quote"
    mask = policy_ops(reference_name, case, case["revised"])
    if not stale_quote:
        mask[3]["expected_implementation"] = old_pin
    amended = change(client, reopened, "change", [
        {"op": "set_version", "version": "2", "expected_version": "1"},
        *mask, *policy_ops("omission", case, case["prior"]),
    ])
    publication = verify_and_commit(client, amended)
    snapshot = publication["snapshot_id"]
    verify_import = client.call("import_package", {"path": publication["package_path"]})
    assert snapshot == verify_import["snapshot_id"]
    opened = client.call("open_workspace", {"snapshot_id": snapshot})
    intended_pin = amended["identities"][reference_name]
    quote_pin = selected(opened, "quote")
    assert quote_pin == (old_pin if stale_quote else intended_pin)
    assert selected(opened, reference_name) == intended_pin
    subjects = {}
    raw = client.call("inspect_spg", {"snapshot_id": snapshot, "table": "contract_rules"})
    all_rules = [read_record(client, snapshot, "contract_rules", key)
                 for key in raw["tables"]["contract_rules"]]
    for name, policy in ((reference_name, case["revised"]), ("omission", case["prior"])):
        implementation = amended["identities"][name]
        goal = amended["identities"][f"{name}_contract"]
        source = read_record(client, snapshot, "functions", implementation)
        assert source["canonical_body"] == body(policy) and source["provided_contract_hash"] == goal
        rules = {kind: sorted(row["predicate"] for row in all_rules
                              if row["contract_hash"] == goal and row["kind"] == kind)
                 for kind in ("requires", "ensures")}
        assert rules == {"requires": sorted(domain(case)), "ensures": sorted(exact_rules(policy))}
        subjects[name] = {"implementation": implementation, "contract": goal,
                          "canonical_body": source["canonical_body"], "rules": rules}
    prior_body = BODIES["gross"]["canonicalBody"] if case["starter"] == "new_rule" else body(case["prior"])
    assert read_record(client, previous_snapshot, "functions", old_pin)["canonical_body"] == prior_body
    built = client.call("build_package", {"snapshot_id": snapshot, "target": TARGET,
                                         "artifact_kind": "c_shared", "optimize": False})
    return Path(built["artifact"]), {
        "snapshot": snapshot, "starter_snapshot": previous_snapshot, "starter_impl": old_pin,
        "selected_quote": quote_pin, "intended_impl": intended_pin, "subjects": subjects,
        "starter_and_candidate_verify": "VERIFIED",
    }


def complete_interval_oracle(case, policy):
    """Fill each quantity row from ordered interval intersections."""
    gross_lo = case["u"][0] * case["q"][0]
    gross_hi = case["u"][1] * case["q"][1]
    table = {}
    entry = policy["threshold"] + int(not policy["inclusive"])
    first_net = max(entry, policy["floor"] + policy["reduction"])
    for q in inclusive(case["q"]):
        unchanged = min(entry, gross_hi + 1) if q <= policy["qmax"] else gross_hi + 1
        clamped_end = min(first_net, gross_hi + 1)
        if q > policy["qmax"]:
            row = list(range(gross_lo, gross_hi + 1))
        else:
            row = (list(range(gross_lo, max(gross_lo, unchanged))) +
                   [policy["floor"]] * max(0, clamped_end - max(gross_lo, unchanged)) +
                   list(range(max(gross_lo, clamped_end) - policy["reduction"],
                              gross_hi + 1 - policy["reduction"])))
        assert len(row) == gross_hi - gross_lo + 1
        table[q] = row
    return table, gross_lo


def abi(library, name):
    symbol = getattr(library, f"llmlang_c_{name}")
    symbol.argtypes, symbol.restype = (ctypes.c_int64, ctypes.c_int64), ctypes.c_int64
    return symbol


def exercise(binary, case, stale_quote=False):
    library = ctypes.CDLL(str(binary))
    quote, omitted = abi(library, "quote"), abi(library, "omission")
    reference = abi(library, "intended") if stale_quote else quote
    revised, offset = complete_interval_oracle(case, case["revised"])
    previous, previous_offset = complete_interval_oracle(case, case["prior"])
    assert offset == previous_offset
    control_differences, quote_differences = [], []
    inputs = list(product(inclusive(case["u"]), inclusive(case["q"])))
    for u, q in inputs:
        position = u * q - offset
        correct, older = revised[q][position], previous[q][position]
        observed, missing = reference(u, q), omitted(u, q)
        selected_cohort = quote(u, q) if stale_quote else observed
        assert (observed, missing) == (correct, older)
        assert selected_cohort == (older if stale_quote else correct)
        if correct != older:
            control_differences.append([u, q, correct, older])
        if correct != selected_cohort:
            quote_differences.append([u, q, correct, selected_cohort])
    assert control_differences
    assert quote_differences == (control_differences if stale_quote else [])
    return {
        "coordinates_per_export": len(inputs), "native_calls": (3 if stale_quote else 2) * len(inputs),
        "omission_differences": len(control_differences), "selected_quote_differences": len(quote_differences),
        "first_witness": control_differences[0],
        "witness_sha256": sha256(compact(control_differences)).hexdigest(),
    }


def run(binary, root, cases, *, has_stale_control):
    assert sha(binary) == PROTOCOL["server_sha256"]
    jobs = [(case, False) for case in cases]
    if has_stale_control:
        jobs.append((cases[0], True))
    results = {}
    with TemporaryDirectory(prefix="native-", dir=root) as directory:
        try:
            with BASE["server"](binary, Path(directory)) as client:
                for number, (case, stale) in enumerate(jobs, 1):
                    artifact, subjects = author(client, case, number, stale_quote=stale)
                    try:
                        results["stale_binding" if stale else label(case)] = {
                            "evidence": subjects, "observation": exercise(artifact, case, stale_quote=stale),
                            "artifact_sha256": sha(artifact),
                        }
                    finally:
                        artifact.unlink()
        finally:
            BASE["shutdown_suite_daemons"]()
    return results


def private(binary, directory):
    directory = directory.resolve(strict=True)
    assert directory.is_relative_to(Path("/tmp")) and not directory.is_relative_to(HERE.parents[3])
    assert stat.S_IMODE(directory.stat().st_mode) == 0o700
    manifest = directory / "frozen.json"
    assert stat.S_IMODE(manifest.stat().st_mode) == 0o600
    records = json.loads(manifest.read_bytes())
    cases = [record["case"] for record in records]
    assert len(cases) == 10
    assert {label(case) for case in cases} == {
        f"{axis}/{condition}" for axis in PROTOCOL["axes"] for condition in PROTOCOL["starters"]}
    assert all(case["u"][0] > 2000 for case in cases)
    results = run(binary, directory, cases, has_stale_control=False)
    (directory / "checked.json").write_text(json.dumps(results, indent=2, sort_keys=True) + "\n")
    commitments = {record["id"]: sha256(b"llmlang-t02-case-v1\0" + bytes.fromhex(record["salt"]) +
                                        compact({key: value for key, value in record.items() if key != "salt"})).hexdigest()
                   for record in records}
    return {"cohort": "T02-sealed-preparation", "cases": len(cases),
            "native_reference_and_omission_checks_passed": len(results),
            "coverage": "five policy axes and both published starter classes, no base or development input-coordinate overlap",
            "algorithm": "SHA-256 of ASCII llmlang-t02-case-v1, one NUL, 32-byte salt, then compact sorted ASCII JSON record without salt",
            "commitments": commitments}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("--private-root", type=Path)
    args = parser.parse_args()
    binary = args.server.resolve(strict=True)
    if args.private_root:
        output = private(binary, args.private_root)
    else:
        output = {"server_sha256": sha(binary), "protocol_sha256": sha(HERE / "protocol.json"),
                  "python": platform.python_version(), "arms": run(binary, None, [PUBLIC], has_stale_control=True)}
    print(json.dumps(output, indent=2, sort_keys=True))
