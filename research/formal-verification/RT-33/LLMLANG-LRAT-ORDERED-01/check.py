"""Replay bounded ordered RUP certificates with a native LLMLang propagation rule."""

import argparse
from collections import Counter
import ctypes
from hashlib import sha256
from itertools import product
import json
from os import environ
from pathlib import Path
import platform
import re
import runpy
from shutil import which
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "f1347aa72a414223383bac524d60f6dc222686ac"
PRIOR = HERE.parent / "LRAT-CHECKER-BASELINE-01"
MASK = HERE.parent / "LLMLANG-LRAT-MASK-01/check.py"
SERVER_HELPER = ROOT / "draft/build/server/tests"
sys.path.insert(0, str(SERVER_HELPER))
from mcp_e2e import apply_request, local, read_object, scope, server, shutdown_suite_daemons

SIGNATURE = "(assignment: I64, clause: I64) -> I64"
SYMBOL = "llmlang_c_lrat_propagate"
CONFLICT, NON_UNIT = 27, 28
WEIGHTS = (1, 3, 9)


def exact(path):
    """Load exact prior artifacts and verified helper identities."""
    data = path.read_bytes()
    expected = subprocess.check_output(["git", "show", f"{PIN}:{path.relative_to(ROOT)}"], cwd=ROOT)
    if path == MASK:
        # The ELF helper is unchanged. Only its runner's input representation changed.
        expected = expected.replace(
            b'body_file = HERE / "entails.llmlang"',
            b'source = json.loads((HERE / "entails.body.json").read_bytes())["canonicalBody"]',
        ).replace(b'body_file.read_text().strip()', b'source.strip()').replace(
            b'body_file.read_bytes()', b'source.encode("utf-8")')
    if data != expected:
        raise ValueError(f"unexpected change in {path}")
    return data


def clause_code(literals):
    """Represent clauses with distinct variables using ternary polarity digits."""
    return sum(WEIGHTS[abs(lit) - 1] * (2 if lit > 0 else 1) for lit in literals)


def reference(assignment, clause):
    """Use explicit variable slots to find the zero, single or multiple eligible literals."""
    encoded = [(assignment // weight % 3, clause // weight % 3) for weight in WEIGHTS]
    eligible = [(i, polarity) for i, (assigned, polarity) in enumerate(encoded)
                if polarity and assigned in (0, polarity)]
    if not eligible:
        return CONFLICT
    if len(eligible) != 1:
        return NON_UNIT
    index, polarity = eligible[0]
    return assignment + WEIGHTS[index] * (polarity - encoded[index][0])


def ordered(bound, formula, text, propagate):
    """Decode the bounded stream and apply the native rule to live hints in their exact order."""
    if not 0 < len(text) <= 4096 or text[0] not in "123456789" or any(
            ch != "\n" and not 32 <= ord(ch) <= 126 for ch in text):
        return "text-profile-refused", []
    lines = text.splitlines()
    if len(lines) > 64:
        return "action-profile-refused", []
    top = len(formula)
    active = {i: clause_code(literals) for i, literals in enumerate(formula, 1)}
    steps = []
    for row, line in enumerate(lines):
        tokens = line.split()
        if len(tokens) < 4 or tokens[-1] != "0" or not tokens[0].isdigit():
            return "malformed", steps
        if tokens[1] == "d":
            if not all(token.isdigit() for token in tokens[2:-1]):
                return "malformed", steps
            ids = list(map(int, tokens[2:-1]))
            if len(ids) != len(set(ids)) or any(i not in active for i in ids):
                return "action-profile-refused", steps
            for i in ids:
                del active[i]
            continue
        if not all(re.fullmatch(r"-?[0-9]+", token) for token in tokens):
            return "malformed", steps
        identity, *numbers = map(int, tokens[:-1])
        if 0 not in numbers:
            return "malformed", steps
        stop = numbers.index(0)
        clause, hints = numbers[:stop], numbers[stop + 1:]
        if (identity != top + 1 or len(set(map(abs, clause))) != len(clause) or
                any(abs(lit) > bound for lit in clause) or not hints or any(hint not in active for hint in hints) or
                not clause and row != len(lines) - 1):
            return "action-profile-refused", steps
        assignment = clause_code([-literal for literal in clause])
        conflicted = False
        for hint in hints:
            result = propagate(assignment, active[hint])
            steps.append({"addition": identity, "hint": hint, "assignment": assignment, "result": result})
            if result == NON_UNIT:
                return "checker-refused", steps
            if result == CONFLICT:
                conflicted = True
                break
            assignment = result
        if not conflicted:
            return "checker-refused", steps
        if not clause:
            return "checked", steps
        active[identity] = clause_code(clause)
        top = identity
    return "action-profile-refused", steps


def publish(client, body):
    """Store, verify and publish the actual checked propagation source."""
    workspace = client.call("create_package", {"name": "lrat_ordered_rule", "language_version": "2.5.8.1.1"})
    stored = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "body", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "goal", "rules": [
            {"kind": "requires", "predicate": "0 <= assignment <= 26 and 0 <= clause <= 26"},
            {"kind": "ensures", "predicate": "0 <= result <= 28"},
        ]},
        {"op": "put_function", "id": "f", "signature": SIGNATURE, "canonical_body": body,
         "provided_contract": local("goal")},
        {"op": "put_interface", "id": "api", "name": "propagate", "public_contract": local("goal")},
        {"op": "bind", "interface": local("api"), "implementation": local("f"), "expected_implementation": None},
        {"op": "put_export", "interface": local("api"), "declaration": {"abi": "linux-x86_64-sysv", "symbol": SYMBOL}},
    ]))
    identity = stored["identities"]["f"]
    uri = f"llmlang://workspace/{stored['workspace_id']}/object"
    obj = read_object(client, f"{uri}/functions/{identity}")
    assert obj["row"]["canonical_body"] == body
    signature = read_object(client, f"{uri}/function_signatures/{obj['row']['function_signature_hash']}")["row"]
    assert signature["function_signature_content"] == SIGNATURE
    report = client.call("verify_workspace", scope(stored))["report"]["report"]
    assert report["status"] == "VERIFIED", report
    commit = client.call("commit_workspace", scope(stored))
    return commit["snapshot_id"], {"identities": stored["identities"], "body_content_hash": obj["content_hash"],
                                    "signature": SIGNATURE, "verifier_status": report["status"]}


def native(client, snapshot, examples, formulas, optimized, artifact_id):
    """Exhaust all typed assignment/clause pairs and compare complete certificate outcomes."""
    output = client.call("build_package", {"snapshot_id": snapshot, "target": "linux-x86_64",
                                           "artifact_kind": "c_shared", "optimize": optimized})
    artifact = Path(output["artifact"])
    library = ctypes.CDLL(str(artifact))
    propagate = getattr(library, SYMBOL)
    propagate.argtypes = [ctypes.c_int64, ctypes.c_int64]
    propagate.restype = ctypes.c_int64
    observations = bytearray()
    counts = Counter()
    for a, c in product(range(27), repeat=2):
        verdict = propagate(a, c)
        assert verdict == reference(a, c), (a, c, verdict)
        observations.append(verdict)
        counts[{CONFLICT: "conflict", NON_UNIT: "non-unit"}.get(verdict, "single-literal")] += 1
    controls = {}
    for name, (target, proof, expected) in examples.items():
        bound, formula = formulas[target]
        status, trace = ordered(bound, formula, proof, propagate)
        assert status == expected, (name, status, expected, trace)
        controls[name] = {"status": status, "formula": target, "proof_sha256": sha256(proof.encode()).hexdigest(),
                          "steps": trace}
    return {"elf": artifact_id(artifact), "ordered_exhaustive_digest": sha256(observations).hexdigest(),
            "rule_outcomes": counts, "pairs": len(observations), "certificate_outcomes": controls}


def main():
    """Bind the model, strict reference checker and native artifact test for the same cohort."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "lean"):
        parser.add_argument(name, type=lambda raw: Path(raw).resolve(strict=True))
    args = parser.parse_args()
    paths = (PRIOR / "check.py", PRIOR / "evidence.json", PRIOR / "Strict.lean", MASK, SERVER_HELPER / "mcp_e2e.py")
    inputs = {p.name if p != MASK else "mask-check.py": sha256(exact(p)).hexdigest() for p in paths}
    prior = json.loads((PRIOR / "evidence.json").read_bytes())
    helper = runpy.run_path(str(PRIOR / "check.py"))
    mask = runpy.run_path(str(MASK))
    readelf = Path(which("readelf")).resolve(strict=True)
    verifiers = {name: Path(environ[name]).resolve(strict=True) for name in ("BOOGIE", "Z3")}
    positives = {name: row["certificate"] for name, row in prior["positive_inputs"].items() if "certificate" in row}
    for name, row in prior["positive_inputs"].items():
        assert helper["dimacs"](*helper["FORMULAS"][name]) == row["cnf"]
        if name in positives:
            assert sha256(positives[name].encode()).hexdigest() == row["certificate_sha256"]
    cases_source, negatives = helper["proof_source"](positives)
    for name, (_, proof, _) in negatives.items():
        assert sha256(proof.encode()).hexdigest() == prior["negative_inputs"][name]["proof_sha256"]
    reordered = positives["four"].replace("7 0 6 5 2 0\n", "7 0 2 6 5 0\n")
    assert reordered != positives["four"]
    examples = ({name: (name, proof, "checked") for name, proof in positives.items()} | negatives |
                {"order_only": ("four", reordered, "checker-refused")})
    body = json.loads((HERE / "propagate.body.json").read_bytes())["canonicalBody"].strip()
    theorems = subprocess.check_output([args.lean, "-DwarningAsError=true", HERE / "Ordered.lean"],
                                       text=True, timeout=120).splitlines()
    assert theorems == [f"'LRATOrdered.{name}' depends on axioms: [propext]"
                        for name in ("exact", "all_preserved")], theorems
    with TemporaryDirectory(prefix="llmlang-native-ordered-") as path:
        root = Path(path)
        (root / "Strict.lean").write_bytes((PRIOR / "Strict.lean").read_bytes())
        subprocess.run([args.lean, "-o", "Strict.olean", "Strict.lean"], cwd=root,
                       check=True, capture_output=True, timeout=30)
        (root / "Cases.lean").write_text(cases_source +
            "  IO.println (\"order_only,\" ++ classifyText 2 formula_four (" + json.dumps(reordered) + ").toUTF8)\n")
        reference_run = subprocess.check_output([args.lean, "-DwarningAsError=true", "--run", "Cases.lean"],
                                                cwd=root, env=environ | {"LEAN_PATH": path}, text=True, timeout=45)
        strict = dict(line.split(",") for line in reference_run.splitlines()[3:])
        assert strict == {name: item[2] for name, item in examples.items()}
        try:
            with server(args.server, root / "server") as client:
                snapshot, binding = publish(client, body)
                results = {key: native(client, snapshot, examples, helper["FORMULAS"], optimized,
                                       lambda elf: mask["elf_identity"](elf, readelf))
                           for key, optimized in (("O0", False), ("O3", True))}
        finally:
            shutdown_suite_daemons()
    print(json.dumps({"revision": PIN, "python": platform.python_version(), "inputs": inputs,
                      "native_source_sha256": sha256(body.encode()).hexdigest(),
                      "proof_sha256": sha256((HERE / "Ordered.lean").read_bytes()).hexdigest(),
                      "tools": {name: sha256(tool.read_bytes()).hexdigest() for name, tool in
                                (vars(args) | verifiers | {"readelf": readelf}).items()},
                      "theorems": theorems, "binding": binding, "standard_reference": strict, "profiles": results},
                     sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
