"""Qualify an LLMLang-hosted finite entailment rule on exact bounded certificates."""

import argparse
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
from struct import unpack_from
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "1503de1957607137bdfb3ab724006845d3c5fdcd"
PRIOR = HERE.parent / "LRAT-CHECKER-BASELINE-01"
SERVER_HELPER = ROOT / "draft/build/server/tests"
sys.path.insert(0, str(SERVER_HELPER))
from mcp_e2e import apply_request, local, read_object, scope, server, shutdown_suite_daemons

SIGNATURE = "(premises: I64, conclusion: I64) -> I64"
SYMBOL = "llmlang_c_mask_entails"


def exact(path):
    """Verify archived inputs and production entry-point helpers at the declared checkpoint."""
    raw = path.read_bytes()
    assert raw == subprocess.check_output(["git", "show", f"{PIN}:{path.relative_to(ROOT)}"], cwd=ROOT)
    return raw


def mask(bound, literals):
    """Encode the valuation rows in which this clause has at least one true literal."""
    return sum(1 << i for i in range(1 << bound)
               if any(bool(i & (1 << (abs(literal) - 1))) == (literal > 0) for literal in literals))


def replay(bound, formula, text, entails):
    """Bind live hint identifiers and check one semantic entailment per admitted addition."""
    if not 0 < len(text) <= 4096 or text[0] not in "123456789" or any(
            ch != "\n" and not 32 <= ord(ch) <= 126 for ch in text):
        return "text-profile-refused", []
    lines = text.splitlines()
    if len(lines) > 64:
        return "action-profile-refused", []
    top = len(formula)
    active = {i: mask(bound, clause) for i, clause in enumerate(formula, 1)}
    universe = (1 << (1 << bound)) - 1
    steps = []
    for index, line in enumerate(lines):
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
        if identity != top + 1 or any(abs(lit) > bound for lit in clause) or not hints or any(
                hint not in active for hint in hints) or not clause and index != len(lines) - 1:
            return "action-profile-refused", steps
        premise = universe
        for hint in hints:
            premise &= active[hint]
        claim = mask(bound, clause)
        accepted = entails(premise, claim)
        steps.append({"id": identity, "hints": hints, "intersection": premise, "claim": claim, "accepted": accepted})
        if not accepted:
            return "checker-refused", steps
        if not clause:
            return "checked", steps
        active[identity] = claim
        top = identity
    return "action-profile-refused", steps


def publish(client, name, body, admitted=True):
    """Verify exact LLMLang source and publish only the admitted scalar rule."""
    workspace = client.call("create_package", {"name": name, "language_version": "2.5.8.1.1"})
    stored = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "body", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "goal", "rules": [
            {"kind": "requires", "predicate": "0 <= premises <= 255 and 0 <= conclusion <= 255"},
            {"kind": "ensures", "predicate": "0 <= result <= 1"},
        ]},
        {"op": "put_function", "id": "f", "signature": SIGNATURE, "canonical_body": body,
         "provided_contract": local("goal")},
        {"op": "put_interface", "id": "api", "name": "entails", "public_contract": local("goal")},
        {"op": "bind", "interface": local("api"), "implementation": local("f"), "expected_implementation": None},
        {"op": "put_export", "interface": local("api"), "declaration": {"abi": "linux-x86_64-sysv", "symbol": SYMBOL}},
    ]), succeeds=admitted)
    if not admitted:
        assert stored["code"] == "ValidationFailed" and "unsupported scalar operator" in stored["message"], stored
        return None, stored
    identity = stored["identities"]["f"]
    uri = f"llmlang://workspace/{stored['workspace_id']}/object"
    obj = read_object(client, f"{uri}/functions/{identity}")
    assert obj["row"]["canonical_body"] == body
    sig = read_object(client, f"{uri}/function_signatures/{obj['row']['function_signature_hash']}")["row"]
    assert sig["function_signature_content"] == SIGNATURE
    report = client.call("verify_workspace", scope(stored))["report"]["report"]
    assert report["status"] == "VERIFIED", report
    binding = {"identities": stored["identities"], "stored_content": obj["content_hash"],
               "status": report["status"], "signature": SIGNATURE}
    committed = client.call("commit_workspace", scope(stored))
    binding["contract_ir_sha256"] = sha256(json.dumps(report["contract_ir"], sort_keys=True).encode()).hexdigest()
    return committed["snapshot_id"], binding


def elf_identity(artifact, readelf):
    """Bind exact ELF bytes after normalizing the build note and diagnostic scratch suffix."""
    sections = subprocess.check_output([readelf, "-SW", artifact], text=True, timeout=10)
    raw = bytearray(artifact.read_bytes())
    found = {}
    for name in (".text", ".rodata", ".note.gnu.build-id"):
        row = re.search(rf"(?m)^\s*\[\s*\d+\]\s+{re.escape(name)}\s+\S+\s+[0-9a-f]+\s+([0-9a-f]+)\s+([0-9a-f]+)\s",
                        sections)
        if row is None:
            assert name == ".rodata", (name, sections)
            continue
        offset, size = (int(field, 16) for field in row.groups())
        assert offset + size <= len(raw)
        found[name] = (offset, size)
    text, size = found[".text"]
    code_sha256 = sha256(raw[text:text + size]).hexdigest()
    note, size = found[".note.gnu.build-id"]
    assert size == 36 and unpack_from("<III", raw, note) == (4, 20, 3) and raw[note + 12:note + 16] == b"GNU\0"
    data, data_size = found.get(".rodata", (0, 0))
    paths = list(re.finditer(rb"/tmp/\.tmp([A-Za-z0-9]{6})/package\.rs", raw[data:data + data_size]))
    assert len(paths) <= 1
    for path in paths:
        first, last = path.span(1)
        raw[data + first:data + last] = b"_" * 6
        raw[note + 16:note + size] = bytes(20)
    return {"sha256_after_normalization": sha256(raw).hexdigest(), "code_sha256": code_sha256,
            "bytes": len(raw), "scratch_suffixes_normalized": len(paths)}


def check_native(client, snapshot, cases, formulas, optimized, readelf, export=None):
    """Exhaust the admitted ABI inputs before exercising external certificate fixtures."""
    built = client.call("build_package", {"snapshot_id": snapshot, "target": "linux-x86_64",
                                          "artifact_kind": "c_shared", "optimize": optimized})
    artifact = Path(built["artifact"])
    if export is not None:
        export.write_bytes(artifact.read_bytes())
    dll = ctypes.CDLL(str(artifact))
    entails = getattr(dll, SYMBOL)
    entails.argtypes = [ctypes.c_int64, ctypes.c_int64]
    entails.restype = ctypes.c_int64
    observation = bytearray()
    for a, b in product(range(256), repeat=2):
        result = entails(a, b)
        assert result == int(a & b == a), (a, b, result)
        observation.append(result)
    assert sum(observation) == 3**8
    checked = {}
    for name, (formula, proof, expected) in cases.items():
        bound, clauses = formulas[formula]
        result, steps = replay(bound, clauses, proof, entails)
        assert result == expected, (name, formula, result, expected)
        checked[name] = {"formula": formula, "proof_sha256": sha256(proof.encode()).hexdigest(),
                         "outcome": result, "hint_checks": steps}
    return {"elf": elf_identity(artifact, readelf), "inputs": len(observation),
            "accepted": sum(observation), "ordered_boolean_digest": sha256(observation).hexdigest(),
            "certificate_replay": checked}


def main():
    """Check the algebraic rule, exact server build and bounded certificate controls."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "lean"):
        parser.add_argument(name, type=lambda raw: Path(raw).resolve(strict=True))
    parser.add_argument("--artifacts", type=Path)
    args = parser.parse_args()
    if args.artifacts is not None:
        args.artifacts.mkdir()
    readelf = Path(which("readelf")).resolve(strict=True)
    verifiers = {name: Path(environ[name]).resolve(strict=True) for name in ("BOOGIE", "Z3")}
    original, strict, previous = (exact(path) for path in (
        PRIOR / "check.py", PRIOR / "Strict.lean", PRIOR / "evidence.json"))
    exact(SERVER_HELPER / "mcp_e2e.py")
    helper = runpy.run_path(str(PRIOR / "check.py"))
    archived = json.loads(previous)
    exports = {name: entry["certificate"] for name, entry in archived["positive_inputs"].items()
               if "certificate" in entry}
    old_script, negative = helper["proof_source"](exports)
    for name, (_, proof, _) in negative.items():
        assert sha256(proof.encode()).hexdigest() == archived["negative_inputs"][name]["proof_sha256"]
    reordered = exports["four"].replace("7 0 6 5 2 0\n", "7 0 2 6 5 0\n")
    assert reordered != exports["four"]
    cases = {name: (name, proof, "checked") for name, proof in exports.items()} | negative
    cases["order_only"] = ("four", reordered, "checked")
    source = json.loads((HERE / "entails.body.json").read_bytes())["canonicalBody"]
    body = source.strip()
    remainder_control = "{ if premises % 2 == 1 { if conclusion % 2 == 0 { return 0; } } return 1; }"
    mask_source = (HERE / "Mask.lean").read_bytes()
    theorem_process = subprocess.run([args.lean, "-DwarningAsError=true", str(HERE / "Mask.lean")],
                                     text=True, check=True, capture_output=True, timeout=30)
    proofs = theorem_process.stdout.splitlines()
    assert proofs == [f"'LRATMask.{name}' depends on axioms: [propext, Quot.sound]"
                      for name in ("quotient_digit", "clear_bit", "exact", "empty_clause")]
    with TemporaryDirectory(prefix="llmlang-lrat-mask-") as work:
        root = Path(work)
        (root / "Strict.lean").write_bytes(strict)
        subprocess.run([args.lean, "-DwarningAsError=true", "-o", "Strict.olean", "Strict.lean"],
                       cwd=root, capture_output=True, check=True, timeout=30)
        control = "  IO.println (classifyText 2 formula_four (" + json.dumps(reordered) + ").toUTF8)\n"
        (root / "Cases.lean").write_text(old_script + control)
        compared = subprocess.check_output([args.lean, "-DwarningAsError=true", "--run", "Cases.lean"],
                                           cwd=root, env=environ | {"LEAN_PATH": work}, text=True, timeout=45)
        actions = compared.splitlines()[3:]
        expected = (archived["runtime_positive_checks"] |
                    {name: control["observed"] for name, control in archived["negative_inputs"].items()})
        assert dict(line.split(",") for line in actions[:-1]) == expected and actions[-1] == "checker-refused", compared
        try:
            with server(args.server, root / "server") as client:
                _, remainder = publish(client, "lrat_remainder_control", remainder_control, admitted=False)
                snapshot, binding = publish(client, "lrat_mask_rule", body)
                profiles = {key: check_native(client, snapshot, cases, helper["FORMULAS"], optimized, readelf,
                                              None if args.artifacts is None else args.artifacts / f"{key}.so")
                            for key, optimized in (("O0", False), ("O3", True))}
        finally:
            shutdown_suite_daemons()
    print(json.dumps({
        "revision": PIN, "python": platform.python_version(), "binding": binding,
        "remainder_control": {"source": remainder_control, "binding": remainder},
        "input_sha256": {name: sha256(raw).hexdigest() for name, raw in (
            ("native-source", source.encode("utf-8")), ("lean-model", mask_source), ("prior-runner", original),
            ("prior-checker", strict), ("prior-receipt", previous), ("reordered-proof", reordered.encode()))},
        "tools": {name: sha256(getattr(args, name).read_bytes()).hexdigest() for name in ("server", "lean")},
        "verifier_tools": {name: sha256(path.read_bytes()).hexdigest() for name, path in verifiers.items()},
        "binutils": {"sha256": sha256(readelf.read_bytes()).hexdigest(),
                     "version": subprocess.check_output([readelf, "--version"], text=True, timeout=10).splitlines()[0]},
        "lean_version": subprocess.check_output([args.lean, "--version"], text=True, timeout=10).strip(),
        "theorems": proofs, "standard_checker_reordered": "checker-refused", "profiles": profiles,
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
