"""Build and exercise a whole, bounded typed LRAT certificate through LLMLang."""

import argparse
from collections import Counter
import ctypes
from hashlib import sha256
from itertools import product
import json
from os import environ
from pathlib import Path
import platform
from shutil import which
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
BASELINE = "ed47c9fde55b0fa52cc119adaf37ef195a5fb6af"
SYMBOL = "llmlang_c_lrat_native_trace"
LIMITS = "0 <= initial <= 3 and 0 <= first <= 26 and 0 <= second <= 26 and 0 <= third <= 26 and 0 <= added <= 26"
SIGNATURES = {
    "propagate": ("assignment clause", "0 <= assignment <= 26 and 0 <= clause <= 26", 28),
    "resolve": ("key initial first second third added erased", LIMITS, 28),
    "invert": ("digit", "0 <= digit <= 2", 2),
    "rup": ("seed initial first second third added erased h1 h2 h3",
            LIMITS + " and 0 <= seed <= 26", 1),
    "check_trace": ("initial first second third added_id added a1 a2 a3 erased last_id last_clause h1 h2 h3",
                    None, 1),
}


def digest(data):
    return sha256(data).hexdigest()


def literals(encoded):
    """Translate a finite clause word to explicit signed variable literals."""
    digits = [encoded // scale % 3 for scale in (1, 3, 9)]
    signs = (0, -1, 1)
    return tuple(index * signs[digit] for index, digit in enumerate(digits, 1) if digit)


def unit_conflict(table, target, hints):
    """Independently check ordered propagation over explicit partial assignments."""
    if not hints[0] or (not hints[1] and hints[2]) or any(key not in table for key in hints if key):
        return False
    partial = {abs(literal): literal < 0 for literal in target}
    for key in filter(None, hints):
        eligible = [literal for literal in table[key]
                    if partial.get(abs(literal), literal > 0) == (literal > 0)]
        if not eligible:
            return True
        if len(eligible) > 1:
            return False
        literal, = eligible
        partial[abs(literal)] = literal > 0
    return False


def reference(values):
    """Check the complete typed profile using an independent live dictionary."""
    n, *rest = values
    clauses = rest[:3]
    add_id, new_clause, a1, a2, a3, erased, end_id, end_clause, *hints = rest[3:]
    if not 0 <= n <= 3 or not all(0 <= word <= 26 for word in [*clauses, new_clause]):
        return False
    if any(clauses[n:]) or erased < 0 or end_clause != 0:
        return False
    table = {key: literals(word) for key, word in enumerate(clauses[:n], 1)}
    if add_id:
        if add_id != n + 1 or not new_clause or not unit_conflict(
                table, literals(new_clause), (a1, a2, a3)):
            return False
        table[add_id] = literals(new_clause)
    elif any((new_clause, a1, a2, a3)):
        return False
    if end_id != len(table) + 1 or erased and erased not in table:
        return False
    if erased:
        del table[erased]
    return unit_conflict(table, (), hints)


def has_model(entries):
    clauses = [literals(word) for word in entries[1:1 + entries[0]]]
    return any(all(any(values[abs(literal) - 1] == (literal > 0) for literal in clause)
                   for clause in clauses) for values in product((False, True), repeat=3))


def record(initial, added=(0, 0, 0, 0, 0), erased=0, close=None, final_word=0, hints=(1, 2, 0)):
    n = len(initial)
    return (n, *initial, *(0 for _ in range(3 - n)), *added, erased,
            close if close is not None else n + bool(added[0]) + 1, final_word, *hints)


def examples():
    original = record([2, 1])
    derived = record([5, 6, 1], added=(4, 2, 1, 2, 0), erased=2, hints=(4, 3, 0))
    named = {
        "original_unit": (original, True),
        "derived_with_delete": (derived, True),
        "delete_unused_initial": (record([2, 1, 6], erased=3), True),
        "deleted_hint": (record([2, 1, 6], erased=2), False),
        "dangling_after_conflict": (record([2, 1], hints=(1, 2, 4)), False),
        "unbound_added_hint": (record([5, 6, 1], hints=(4, 3, 0)), False),
        "nonsequential_addition": (record([5, 6, 1], added=(5, 2, 1, 2, 0), hints=(5, 3, 0)), False),
        "wrong_terminal_order": (record([5, 6, 1], added=(4, 2, 1, 2, 0), hints=(1, 3, 4)), False),
        "wrong_terminal_id": (record([2, 1], close=7), False),
        "nonempty_terminal": (record([2, 1], final_word=1), False),
        "noncanonical_hint_padding": (record([2, 1], hints=(1, 0, 2)), False),
        "satisfiable": (record([2, 2]), False),
        "empty_formula": (record([], hints=(1, 0, 0)), False),
        "range_refusal": (record([27, 1]), False),
        "empty_initial_clause": (record([0], hints=(1, 0, 0)), True),
    }
    finite = [record([left, right], hints=hints) for left, right in product(range(27), repeat=2)
              for hints in ((1, 0, 0), (2, 0, 0), (1, 2, 0), (2, 1, 0))]
    return named, finite


def publish(client, helpers, original_propagate):
    workspace = client.call("create_package", {"name": "lrat_native_trace", "language_version": "2.5.8.1.1"})
    published = {}
    for revision, (name, (parameters, precondition, maximum)) in enumerate(SIGNATURES.items()):
        template = original_propagate if name == "propagate" else json.loads(
            (HERE / f"{name}.body.json").read_bytes())["canonicalBody"]
        body = template.strip()
        for prior, identities in published.items():
            body = body.replace(f"@{prior}@", identities["f"]).replace(f"@{prior}_contract@", identities["spec"])
        if "@" in body:
            raise ValueError(f"unresolved dependency in {name}")
        rules = [{"kind": "requires", "predicate": precondition}] if precondition else []
        rules.append({"kind": "ensures", "predicate": f"0 <= result <= {maximum}"})
        signature = "(" + ", ".join(f"{arg}: I64" for arg in parameters.split()) + ") -> I64"
        ops = [
            {"op": "put_contract", "id": "spec", "rules": rules},
            {"op": "put_function", "id": "f", "signature": signature, "canonical_body": body,
             "provided_contract": helpers["local"]("spec")},
        ]
        if revision == 0:
            ops.insert(0, {"op": "set_version", "version": "1", "expected_version": None})
        if name == "check_trace":
            ops += [
                {"op": "put_interface", "id": "api", "name": "check_trace",
                 "public_contract": helpers["local"]("spec")},
                {"op": "bind", "interface": helpers["local"]("api"), "implementation": helpers["local"]("f"),
                 "expected_implementation": None},
                {"op": "put_export", "interface": helpers["local"]("api"),
                 "declaration": {"abi": "linux-x86_64-sysv", "symbol": SYMBOL}},
            ]
        stored = client.call("apply_change_set", helpers["apply_request"](
            workspace["workspace_id"], revision, f"stage-{name}", ops))
        published[name] = dict(stored["identities"])
        uri = f"llmlang://workspace/{stored['workspace_id']}/object/functions/{published[name]['f']}"
        archived = helpers["read_object"](client, uri)
        if archived["row"]["canonical_body"] != body:
            raise ValueError(f"unexpected stored body for {name}")
        published[name]["body_sha256"] = digest(body.encode())
        published[name]["signature"] = signature
    report = client.call("verify_workspace", helpers["scope"](stored))["report"]["report"]
    if report["status"] != "VERIFIED":
        raise ValueError(f"Toolchain verification refused: {report}")
    committed = client.call("commit_workspace", helpers["scope"](stored))
    return committed["snapshot_id"], published


def main():
    args = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "server", "lean"):
        args.add_argument(name, type=lambda raw: Path(raw).resolve(strict=True))
    args.add_argument("--raw-identities", type=Path, help="write exact observed ELF hashes separately")
    config = args.parse_args()
    sys.path.insert(0, str(config.checkout / "draft/build/server/tests"))
    import mcp_e2e
    helpers = vars(mcp_e2e)
    pins = {name: digest(path.read_bytes()) for name, path in {
        "server": config.server, "lean": config.lean,
        "boogie": Path(environ["BOOGIE"]), "z3": Path(environ["Z3"]),
        "mcp_helper": Path(mcp_e2e.__file__),
    }.items()}
    historical = {
        "propagate": "research/formal-verification/RT-33/LLMLANG-LRAT-ORDERED-01/propagate.llmlang",
        "ordered": "research/formal-verification/RT-33/LLMLANG-LRAT-ORDERED-01/Ordered.lean",
        "trace": "research/formal-verification/RT-33/LLMLANG-LRAT-TRACE-01/Trace.lean",
        "unit": "research/formal-verification/RT-33/LRAT-CHECKER-BASELINE-01/evidence.json",
        "mcp_helper": "draft/build/server/tests/mcp_e2e.py",
        "elf_helper": "research/formal-verification/RT-33/LLMLANG-LRAT-MASK-01/check.py",
    }
    archive = {
        name: subprocess.check_output(["git", "show", f"{BASELINE}:{relative}"], cwd=config.checkout)
        for name, relative in historical.items()
    }
    if archive["mcp_helper"] != Path(mcp_e2e.__file__).read_bytes():
        raise ValueError("live authoring helper differs from the pinned baseline")
    source_pins = {relative: digest(archive[name]) for name, relative in historical.items()}
    for path in [HERE / "preregister.json", HERE / "Scope.lean", *HERE.glob("*.body.json")]:
        source_pins[path.name] = digest(path.read_bytes())
    archived_unit = json.loads(archive["unit"])["positive_inputs"]["unit"]
    if archived_unit["cnf"] != "p cnf 1 2\n1 0\n-1 0\n" or archived_unit["certificate"] != "3 0 1 2 0\n":
        raise ValueError("archived original unit cannot be bound to the typed fixture")
    mask_path = config.checkout / historical["elf_helper"]
    mask = {"__file__": str(mask_path), "__name__": "pinned_mask_elf_helper"}
    exec(compile(archive["elf_helper"], str(mask_path), "exec"), mask)
    readelf = which("readelf")
    named, finite = examples()
    values = [*finite, *(row for row, _ in named.values())]
    references = [reference(row) for row in values]
    if any(reference(row) != expected for row, expected in named.values()):
        raise ValueError("named reference expectation differs")
    if any(accepted and has_model(row) for row, accepted in zip(values, references, strict=True)):
        raise ValueError("independent oracle found a false admission")
    with TemporaryDirectory(prefix="llmlang-native-trace-") as directory:
        work = Path(directory)
        for name, content in (("Ordered", archive["ordered"]), ("Trace", archive["trace"]),
                              ("Scope", (HERE / "Scope.lean").read_bytes())):
            (work / f"{name}.lean").write_bytes(content)
            output = subprocess.run([config.lean, "-DwarningAsError=true", "-o", f"{name}.olean",
                                     f"{name}.lean"], cwd=work, env=environ | {"LEAN_PATH": directory},
                                    check=True, timeout=45, capture_output=True, text=True)
        lean_axioms = output.stdout.splitlines()
        results = {}
        raw_identities = {}
        try:
            with helpers["server"](config.server, work / "server") as client:
                snapshot, authored = publish(client, helpers, archive["propagate"].decode())
                for label, optimize in (("O0", False), ("O3", True)):
                    package = client.call("build_package", {"snapshot_id": snapshot, "target": "linux-x86_64",
                                                           "artifact_kind": "c_shared", "optimize": optimize})
                    artifact = Path(package["artifact"])
                    exported = getattr(ctypes.CDLL(str(artifact)), SYMBOL)
                    exported.argtypes = [ctypes.c_int64] * len(values[0])
                    exported.restype = ctypes.c_int64
                    results_raw = [exported(*row) for row in values]
                    if results_raw != references:
                        raise ValueError(f"native checker differs at {label}")
                    raw_identities[label] = digest(artifact.read_bytes())
                    results[label] = {
                        "elf": mask["elf_identity"](artifact, readelf),
                        "counts": dict(Counter(results_raw)),
                        "outcomes_hex": bytes(results_raw).hex(),
                    }
                    if artifact.resolve().is_relative_to(work):
                        artifact.unlink()
        finally:
            helpers["shutdown_suite_daemons"]()
    if config.raw_identities:
        config.raw_identities.write_text(json.dumps(raw_identities, sort_keys=True, indent=2) + "\n")
    print(json.dumps({"study": "LLMLANG-LRAT-NATIVE-TRACE-01", "python": platform.python_version(),
                      "pins": pins, "authored": authored, "named": named,
                      "finite_cases": len(finite), "lean_axioms": lean_axioms,
                      "profiles": results, "source_pins": source_pins}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
