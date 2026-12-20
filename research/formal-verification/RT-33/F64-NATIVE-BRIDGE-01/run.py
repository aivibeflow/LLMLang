"""Replay exact F64 providers through a proved integer-ABI bit bridge."""

import argparse
import ctypes
from hashlib import sha256
from itertools import product
import json
import os
from pathlib import Path
import platform
import random
import runpy
import shutil
import struct
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
COMPARE = HERE.parent / "F64-BACKEND-CORRESPONDENCE-01"
CONTROL = runpy.run_path(str(COMPARE / "run.py"))
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from mcp_e2e import apply_request, local, read_object, scope, server, shutdown_suite_daemons

ARCHIVE = json.loads((COMPARE / "evidence.json").read_text())
SIGN = 1 << 63
FRACTION = (1 << 52) - 1
SIGNED_ZERO = (0, SIGN)
EXACT = "result == value"
FINITE = "is_finite(f64_from_bits(result))"
FLIP = "result == (value ^ 0x8000000000000000)"
WORD = CONTROL["word"]
VERSION = "2.5.8.1.1"


def fingerprint(path):
    """Bind the actual executable and source bytes."""
    return sha256(path.read_bytes()).hexdigest()


def broad_inputs():
    """Cover every exponent and sign with selected fractions, plus seeded arbitrary words."""
    selected = (0, 1, 1 << 51, FRACTION >> 1, FRACTION)
    rng = random.Random(537)
    fixed = [(sign << 63) | (exponent << 52) | fraction
             for sign, exponent, fraction in product(range(2), range(2048), selected)]
    return tuple(dict.fromkeys((*fixed, *(rng.getrandbits(64) for _ in range(4096)))))


def provider(client, name, reference):
    """Recreate an archived provider exactly or generalize its bit identity to all inputs."""
    if reference is not None:
        keys = ARCHIVE["cases"][reference]["checks"]["body_conformance"]
        work = CONTROL["author"](client, name, *CONTROL["CASES"][reference])
        assert work["identities"]["provider"] == keys["implementation_hash"]
        return work
    package = client.call("create_package", {"name": name, "language_version": VERSION})
    contract = local("provided")
    interface = local("api")
    return client.call("apply_change_set", apply_request(package["workspace_id"], package["revision"], "provider", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "provided", "rules": [
            {"kind": "ensures", "predicate": "bits(result) == bits(value)"},
        ]},
        {"op": "put_function", "id": "provider", "signature": "(value: F64) -> F64",
         "provided_contract": contract, "canonical_body": "{ value }", "arch": "x86_64"},
        {"op": "put_interface", "id": "api", "name": f"{name}.api", "public_contract": contract},
        {"op": "bind", "interface": interface, "implementation": local("provider"), "arch": "x86_64",
         "expected_implementation": None},
    ]))


def bridge(client, work, name, domain, goal, flip):
    """Author the exact qualified call and expose only the integer-bit function through C."""
    typed_input = "value ^ 0x8000000000000000u64" if flip else "value"
    source = (f"{{ let input = bitcast::<U64, F64>({typed_input}); "
              f"let result = {name}::api(input); bitcast::<F64, U64>(result) }}")
    rules = [{"kind": "ensures", "predicate": goal}]
    if domain is not None:
        allowed = " or ".join(f"(value == {WORD(bits)})" for bits in domain)
        rules.insert(0, {"kind": "requires", "predicate": allowed})
    interface = local("entry")
    edited = client.call("apply_change_set", apply_request(work["workspace_id"], work["revision"], "bridge", [
        {"op": "put_contract", "id": "goal", "rules": rules},
        {"op": "put_function", "id": "adapter", "signature": "(value: U64) -> U64", "canonical_body": source,
         "provided_contract": local("goal")},
        {"op": "put_interface", "id": "entry", "name": f"{name}.bridge", "public_contract": local("goal")},
        {"op": "bind", "interface": interface, "implementation": local("adapter"), "expected_implementation": None},
        {"op": "put_export", "interface": interface,
         "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_f64_bridge"}},
    ]))
    impl = edited["identities"]["adapter"]
    record = read_object(client, f"llmlang://workspace/{edited['workspace_id']}/object/functions/{impl}")
    assert record["row"]["canonical_body"] == source
    return edited, record["content_hash"]


def verify(client, subject, provider_keys, expected, has_input_rule):
    """Check real direct-Z3 statuses and exact caller-to-provider premises."""
    report = client.call("verify_workspace", scope(subject))["report"]["report"]
    assert report["status"] == expected, report
    impl = subject["identities"]["adapter"]
    rows = report["floating_checks"]
    caller = {row["kind"]: row for row in rows if row["implementation_hash"] == impl}
    assert ("callee_precondition" in caller) == has_input_rule, caller
    reference = provider_keys.get("public", provider_keys["provided"])
    if has_input_rule:
        assert caller["callee_precondition"]["status"] == "VERIFIED"
        assert caller["callee_precondition"]["contract_hash"] == reference
        assert caller["callee_precondition"]["callee_impl_hash"] == provider_keys["provider"]
    assert caller["body_conformance"]["status"] == expected
    if expected == "REJECTED":
        witness = caller["body_conformance"]["counterexample"]
        assert {int(witness[key]["bits"], 16) for key in ("value", "result")} == set(SIGNED_ZERO)
    return rows


def native(client, work, domain, flip):
    """Check exact binary64 values carried as unsigned words through the real ABI."""
    published = client.call("commit_workspace", scope(work))
    counts = {}
    for level in (0, 3):
        built = client.call("build_package", {"snapshot_id": published["snapshot_id"],
            "target": "linux-x86_64", "artifact_kind": "c_shared", "optimize": level != 0})
        function = ctypes.CDLL(built["artifact"]).llmlang_c_f64_bridge
        function.argtypes = [ctypes.c_uint64]
        function.restype = ctypes.c_uint64
        inputs, output = sha256(), sha256()
        for word in domain:
            actual = function(word)
            assert actual == (word ^ SIGN if flip else word), (WORD(word), WORD(actual))
            inputs.update(struct.pack(">Q", word))
            output.update(struct.pack(">Q", actual))
        counts[level] = {"cases": len(domain), "input_digest": inputs.hexdigest(), "output_digest": output.hexdigest()}
    assert counts[0] == counts[3]
    return counts


def experiment(client):
    """Compare archived providers, all-domain bit identity, and the sign-changing control."""
    cases = {
        "archived_finite_exact": ("finite_exact", CONTROL["FINITE"], EXACT, False, "VERIFIED"),
        "archived_finite_guarantee": ("exact_implies_finite", CONTROL["FINITE"], FINITE, False, "VERIFIED"),
        "archived_exact_bits": ("all_bits_preserved", CONTROL["REPRESENTED"], EXACT, False, "VERIFIED"),
        "all_binary64": (None, None, EXACT, False, "VERIFIED"),
        "zero_wrong_goal": ("finite_exact", SIGNED_ZERO, EXACT, True, "REJECTED"),
        "zero_exact_flip": ("finite_exact", SIGNED_ZERO, FLIP, True, "VERIFIED"),
    }
    observations = {}
    for name, (reference, domain, goal, flip, status) in cases.items():
        base = provider(client, name, reference)
        work, source = bridge(client, base, name, domain, goal, flip)
        proofs = verify(client, work, base["identities"], status, reference is not None)
        row = {"provider": base["identities"], "bridge": work["identities"], "status": status,
               "source": source, "proofs": proofs}
        if status == "VERIFIED":
            row["native"] = native(client, work, broad_inputs() if domain is None else domain, flip)
        else:
            refusal = client.call("commit_workspace", scope(work), succeeds=False)
            assert refusal["code"] == "VerificationFailed"
            row["publication"] = refusal["code"]
        observations[name] = row
    return observations


def main():
    """Retain exact subjects, source and proof receipts and two native observations."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda path: Path(path).resolve(strict=True))
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-f64-native-bridge-") as work:
        try:
            with server(args.server, Path(work) / "server") as client:
                observations = experiment(client)
        finally:
            shutdown_suite_daemons()
    sources = (Path(__file__), COMPARE / "run.py", COMPARE / "evidence.json",
               ROOT / "draft/build/server/tests/mcp_e2e.py", ROOT / "draft/src/server/floating_native.rs")
    print(json.dumps({"python": platform.python_version(), "machine": platform.machine(), "seed": 537,
                      "binary_sha256": {label: fingerprint(path) for label, path in (
                          ("server", args.server), ("z3", Path(os.environ["Z3"])),
                          ("rustc", Path(shutil.which("rustc")).resolve()),
                      )},
                      "source_sha256": {str(p.relative_to(ROOT)): fingerprint(p) for p in sources},
                      "cases": observations}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
