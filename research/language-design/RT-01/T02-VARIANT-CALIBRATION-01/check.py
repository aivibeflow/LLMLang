"""Replay ten public T02 rule changes and their omissions through the native ABI."""

import ctypes
from hashlib import file_digest, sha256
from itertools import product
import json
import os
from pathlib import Path
import runpy
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from mcp_e2e import apply_request, local, read_object, scope, server, shutdown_suite_daemons

BASE = runpy.run_path(str(HERE.parent / "PRICING-PILOT-PREFLIGHT-01/run.py"))
PROTOCOL = json.loads((HERE / "preregister.json").read_text())
SCOPE = PROTOCOL["scope"]
INPUTS = tuple(product(range(SCOPE["u"][0], SCOPE["u"][1] + 1),
                       range(SCOPE["q"][0], SCOPE["q"][1] + 1)))
DOMAIN = BASE["DOMAIN"]
SIGNATURE = BASE["PARAMETERS"]


def sha(path):
    with Path(path).open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def table(rules):
    """Emit row values using gross intervals and quantities, independently of source branches."""
    max_gross = SCOPE["return"][1]
    answers = [None] * (SCOPE["q"][1] + 1)
    first_discount = rules["threshold"] + int(not rules["inclusive"])
    first_unclamped = max(first_discount, rules["minimum"] + rules["reduction"])
    for q in range(SCOPE["q"][0], SCOPE["q"][1] + 1):
        if q > rules["max_discount_quantity"]:
            answers[q] = list(range(max_gross + 1))
            continue
        answers[q] = (list(range(first_discount))
                      + [rules["minimum"]] * (first_unclamped - first_discount)
                      + list(range(first_unclamped - rules["reduction"],
                                   max_gross + 1 - rules["reduction"])))
        assert len(answers[q]) == max_gross + 1
    return [answers[q][u * q] for u, q in INPUTS]


def body(rules):
    """Render the bounded pricing decision or the gross-only predecessor."""
    if rules is None:
        return "{ return u * q; }"
    predicate = ">=" if rules["inclusive"] else ">"
    return (
        "{ let gross = u * q; "
        f"if q > {rules['max_discount_quantity']} {{ return gross; }} "
        f"if gross {predicate} {rules['threshold']} {{ "
        f"let net = gross - {rules['reduction']}; "
        f"if net < {rules['minimum']} {{ return {rules['minimum']}; }} "
        "return net; } return gross; }"
    )


def author(client, profile_name, profile, change, baseline, candidate):
    """Freeze the predecessor and replace its exact exported interface within the workspace."""
    name = f"t02_{profile_name}_{change}"
    workspace = client.call("create_package", {"name": name, "language_version": "2.5.8.1.1"})["workspace_id"]
    previous = body(None if profile["predecessor_threshold"] is None else baseline)
    initial = client.call("apply_change_set", apply_request(workspace, 0, "predecessor", [
        {"op": "set_version", "version": "1", "expected_version": None},
        BASE["contract"]("scope", DOMAIN, ("0 <= result <= 40000",)),
        *BASE["function"]("quote", SIGNATURE, previous, local("scope"), exported=True),
    ]))
    initial_ids = initial["identities"]
    reference, omission = body(candidate), body(baseline)
    updated = client.call("apply_change_set", apply_request(workspace, initial["revision"], "revision", [
        *BASE["function"]("updated_quote", SIGNATURE, reference, initial_ids["scope"]),
        *BASE["function"]("omission", SIGNATURE, omission, initial_ids["scope"], exported=True),
        {"op": "bind", "interface": initial_ids["quote_api"], "implementation": local("updated_quote"),
         "expected_implementation": initial_ids["quote"]},
    ]))
    ids = updated["identities"]
    sources = {"predecessor": (initial_ids["quote"], previous),
               "reference": (ids["updated_quote"], reference), "omission": (ids["omission"], omission)}
    for implementation, source in sources.values():
        uri = f"llmlang://workspace/{workspace}/object/functions/{implementation}"
        assert read_object(client, uri)["row"]["canonical_body"] == source
    report = client.call("verify_workspace", scope(updated))["report"]["report"]
    assert report["status"] == "VERIFIED", report
    publication = client.call("commit_workspace", scope(updated))
    assert client.call("import_package", {"path": publication["package_path"]})["snapshot_id"] == publication["snapshot_id"]
    artifact = client.call("build_package", {"snapshot_id": publication["snapshot_id"], "target": SCOPE["target"],
                           "artifact_kind": "c_shared", "optimize": SCOPE["optimize"]})
    subjects = {label: {"implementation": impl, "body_sha256": sha256(source.encode()).hexdigest()}
                for label, (impl, source) in sources.items()}
    return Path(artifact["artifact"]), subjects, report["status"]


def exercise(artifact, expected, old_values):
    """Use all native outputs to check location and value of each predicted mismatch."""
    library = ctypes.CDLL(str(artifact))
    reference = library.llmlang_c_quote
    omission = library.llmlang_c_omission
    for entry in (reference, omission):
        entry.argtypes = (ctypes.c_int64, ctypes.c_int64)
        entry.restype = ctypes.c_int64
    differences = 0
    first = None
    witness_hash = sha256()
    for (u, q), oracle_current, oracle_old in zip(INPUTS, expected, old_values, strict=True):
        current = reference(u, q)
        old = omission(u, q)
        assert current == oracle_current, (u, q, current, oracle_current)
        assert old == oracle_old, (u, q, old, oracle_old)
        if current != old:
            observation = [u, q, current, old]
            if first is None:
                first = observation
            witness_hash.update(json.dumps(observation, separators=(",", ":")).encode() + b"\n")
            differences += 1
    assert differences > 0
    return {"inputs_per_arm": len(INPUTS), "reference_mismatches": 0, "omission_mismatches": differences,
            "first_witness": first, "ordered_witnesses_sha256": witness_hash.hexdigest()}


def main():
    binary = Path(sys.argv[1]).resolve(strict=True)
    results = {
        "server_sha256": sha(binary),
        "rustc": subprocess.check_output([os.environ.get("RUSTC", "rustc"), "--version"], text=True).strip(),
        "python": sys.version.split()[0],
        "protocol_sha256": sha(HERE / "preregister.json"),
        "rows": {},
    }
    with TemporaryDirectory(prefix="llmlang-t02-variant-") as folder:
        try:
            with server(binary, Path(folder)) as client:
                for profile_name, profile in PROTOCOL["fixture_profiles"].items():
                    baseline = dict(PROTOCOL["nominal"], threshold=profile["nominal_threshold"])
                    expected_old = table(baseline)
                    for change, edits in PROTOCOL["edits"].items():
                        candidate = baseline | edits
                        if "threshold_increase" in candidate:
                            candidate["threshold"] += candidate.pop("threshold_increase")
                        expected = table(candidate)
                        artifact, subjects, verified = author(client, profile_name, profile, change, baseline, candidate)
                        try:
                            observations = exercise(artifact, expected, expected_old)
                            results["rows"][f"{change}/{profile_name}"] = {
                                "baseline": baseline, "candidate": candidate, "subjects": subjects,
                                "verification_scope": verified, "observations": observations,
                            }
                        finally:
                            artifact.unlink()
        finally:
            shutdown_suite_daemons()
    print(json.dumps(results, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
