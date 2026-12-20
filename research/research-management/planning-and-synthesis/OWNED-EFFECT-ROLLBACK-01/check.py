"""Re-execute exact native and handled rollback scopes, then compare row-level evidence."""

import argparse
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import platform
import runpy
import subprocess
import sys
from tempfile import TemporaryDirectory

from handler import observe

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_text())
CONTRACT_ASPECTS = ("primary", "cleanup", "value", "state", "ownership", "ordered_effects")
CHUNKS = (
    ("out_of_range", "range", ("range",), False, False),
    ("write_succeeds", None, ("committed",), True, True),
    ("write_fails_restore_succeeds", "write", ("write_partial", "rolled_back"), False, False),
    ("write_and_restore_fail", "write", ("write_partial", "rollback_failed"), False, True),
)


def digest(data):
    """Hash exact serialized evidence."""
    return sha256(data).hexdigest()


def encoded(rows):
    """Serialize using the archived full-observation wire order."""
    return json.dumps(rows, separators=(",", ":")).encode()


def oracle(case, contract):
    """Independently select a declarative outcome row before combining release."""
    initial, delta, acquired, stored, restored, released = case
    e = contract["events"]
    if not acquired:
        return (contract["primary"]["acquire"], 0, -1, initial, 0, e["acquire_denied"])
    proposed = initial + delta
    selection = next(position for position, condition in enumerate(
        (not 0 <= proposed <= contract["maximum"], bool(stored), bool(restored), True)) if condition)
    path, cause, actions, returned, changed = CHUNKS[selection]
    primary = contract["primary"].get(cause, 0)
    cleanup = contract["cleanup"]["rollback"] if path == "write_and_restore_fail" else 0
    cleanup |= contract["cleanup"]["release"] if not released else 0
    release = "released" if released else "release_failed"
    return (primary, cleanup, proposed if returned else -1, proposed if changed else initial,
            int(not released), *(e[name] for name in ("acquired", *actions, release)))


def compare(base, candidate):
    """Count strictly distinct result fields and affected rows."""
    differences = dict.fromkeys(CONTRACT_ASPECTS, 0)
    mismatches = []
    for index, (expected, actual) in enumerate(zip(base, candidate, strict=True)):
        if expected != actual:
            mismatches.append(index)
        x, y = (*expected[:5], expected[5:]), (*actual[:5], actual[5:])
        for key, a, b in zip(CONTRACT_ASPECTS, x, y, strict=True):
            differences[key] += a != b
    return {"rows": len(candidate), "mismatches": len(mismatches), "differing_fields": differences,
            "first_row": mismatches[0] if mismatches else None, "trace_sha256": digest(encoded(candidate))}


def scope_check(needed, supplied):
    """Require identical declared observation applicability in this research model."""
    if supplied is None:
        return "unresolved_missing_vector"
    for field in ("contract_sha256", "input_sha256", "observations"):
        if supplied[field] != needed[field]:
            return "unresolved_" + field
    return "matched_scope"


def main():
    """Pin exact recorded inputs and compare two implemented routes and controls."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", required=True, type=Path)
    parser.add_argument("--cxx", required=True, type=Path)
    parser.add_argument("--observations", required=True, type=Path)
    args = parser.parse_args()
    cpp = args.cxx.resolve()
    checkout = args.checkout.resolve()
    fixture = checkout / PLAN["fixture"]
    prior_path = fixture / "evidence.json"
    archived = json.loads(prior_path.read_text())
    input_hashes = {}
    for filename in (*archived["sources"], prior_path.name):
        pinned = subprocess.check_output(["git", "-C", checkout, "show",
                                          f"{PLAN['baseline']}:{PLAN['fixture']}/{filename}"])
        actual = (fixture / filename).read_bytes()
        assert actual == pinned, filename
        input_hashes[filename] = digest(actual)
        if filename in archived["sources"]:
            assert input_hashes[filename] == archived["sources"][filename]
    contract = json.loads((fixture / "contract.json").read_text())
    domain = PLAN["input_domain"]
    cases = list(product(domain["initial"], domain["delta"], *[domain["acquisition_write_rollback_release"]] * 4))
    payload = "".join(" ".join(map(str, case)) + "\n" for case in cases)
    assert digest(payload.encode()) == archived["input_sha256"]
    assert len(cases) == archived["input_count"] == 784
    expected = [oracle(case, contract) for case in cases]
    assert digest(encoded(expected)) == archived["profiles"]["cpp-O2"]["trace_sha256"]

    handlers = {
        "c4_resuming_handler": [observe(case, contract) for case in cases],
        "c4_omit_release_event": [observe(case, contract, "omit_release_event") for case in cases],
        "c4_discard_failed_owner": [observe(case, contract, "discard_failed_owner") for case in cases],
    }
    prior = runpy.run_path(str(fixture / "run.py"))
    native, build_hashes = {}, {}
    with TemporaryDirectory(prefix="llmlang-owned-effect-rollback-") as temporary:
        work = Path(temporary)
        prior["emit"](contract, work)
        generated = digest((work / "observer.cpp").read_bytes())
        assert generated == archived["generated_sources"]["observer.cpp"]
        for label, options in (("c2_native_owned_state", []), ("c2_omit_release_event", ["-DERASE_RELEASE_EFFECT"])):
            artifact = work / "candidate"
            prior["run"]([cpp, "-std=c++20", "-O2", "-Wall", "-Wextra", "-Werror",
                          *options, "observer.cpp", "-o", artifact], work)
            build_hashes[label] = {"sha256": digest(artifact.read_bytes()), "bytes": artifact.stat().st_size}
            observed = prior["run"]([artifact], work, data=payload)
            native[label] = [tuple(map(int, row.split())) for row in observed.splitlines()]
            artifact.unlink()

    rows = {**native, **handlers}
    outcomes = {label: compare(expected, observed) for label, observed in rows.items()}
    assert native["c2_native_owned_state"] == handlers["c4_resuming_handler"] == expected
    assert native["c2_omit_release_event"] == handlers["c4_omit_release_event"]
    assert outcomes["c2_omit_release_event"]["trace_sha256"] == archived["profiles"][
        "ERASE_RELEASE_EFFECT"]["trace_sha256"]
    acquired_rows = sum(input_row[2] for input_row in cases)
    failed_release_rows = sum(acquired and not release for _, _, acquired, _, _, release in cases)
    for label in ("c2_omit_release_event", "c4_omit_release_event"):
        assert outcomes[label]["mismatches"] == acquired_rows == 392
        assert outcomes[label]["differing_fields"]["ordered_effects"] == acquired_rows
        assert sum(outcomes[label]["differing_fields"].values()) == acquired_rows
    dropped = outcomes["c4_discard_failed_owner"]
    assert dropped["mismatches"] == dropped["differing_fields"]["ownership"] == failed_release_rows == 196
    assert sum(dropped["differing_fields"].values()) == failed_release_rows

    scope = {"contract_sha256": input_hashes["contract.json"], "input_sha256": archived["input_sha256"],
             "observations": PLAN["observations"]}
    scope_controls = {
        "same_full": scope_check(scope, dict(scope)),
        "scalar_only": scope_check(scope, {**scope, "observations": scope["observations"][:-1]}),
        "reordered_cases": scope_check(scope, {**scope, "input_sha256": digest("".join(
            " ".join(map(str, case)) + "\n" for case in reversed(cases)).encode())}),
        "unmeasured_vector": scope_check(scope, None),
    }
    assert list(scope_controls.values()) == ["matched_scope", "unresolved_observations",
                                            "unresolved_input_sha256", "unresolved_missing_vector"]

    with args.observations.open("w") as stream:
        for index, case in enumerate(cases):
            row = {"input": case, "independent": expected[index],
                   **{label: values[index] for label, values in rows.items()}}
            stream.write(encoded(row).decode() + "\n")
    evidence = {
        "baseline": PLAN["baseline"], "scope": scope, "scope_controls": scope_controls, "input_hashes": input_hashes,
        "cxx": {"sha256": digest(cpp.read_bytes()),
                "version": subprocess.check_output([cpp, "--version"], text=True).splitlines()[0]},
        "runtime": {"python": platform.python_version(), "host": [platform.system(), platform.machine(),
                                                                   platform.release()]},
        "generated_native_sha256": generated, "artifacts": build_hashes,
        "protocol_sha256": digest((HERE / "protocol.json").read_bytes()),
        "handler_sha256": digest((HERE / "handler.py").read_bytes()),
        "cases": len(cases), "checked_observations": sum(outcome["rows"] for outcome in outcomes.values()),
        "outcomes": outcomes, "raw_sha256": digest(args.observations.read_bytes()),
    }
    print(json.dumps(evidence, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
