"""Compare bound CPC refutations with independently checked scalar UNSAT queries."""

import argparse
import gzip
from hashlib import sha256
import json
from os import environ
from pathlib import Path
import platform
import re
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
DIRECT = HERE.parent / "NATIVE-VCG-DIRECT-SMT-01/evidence.json"
INDEPENDENT = HERE.parent / "NATIVE-VCG-INDEPENDENT-01/evidence.json"
VERDICT_AUDIT = HERE.parents[1] / "RT-07/LOGOS-VERDICT-PROOF-01/rebuild-evidence.json"
PIN = "a8841a9d99cf6b25a3c29fa0c4c0644f57913f93"
LOGOS = "cf18742973861b3718d04c5f25775448098ff474"
BASE_FLAGS = ("--produce-proofs", "--proof-format-mode=cpc", "--proof-granularity=dsl-rewrite", "--dump-proofs")
MODES = {"dsl": BASE_FLAGS, "no-trust": (*BASE_FLAGS, "--no-proof-allow-trust")}


def sha(raw):
    """Identify exact inputs, tool objects and encoded proof bytes."""
    return sha256(raw).hexdigest()


def pinned(path):
    """Check the archived query or independent theorem receipt against its Git object."""
    blob = path.read_bytes()
    expected = subprocess.check_output(["git", "show", f"{PIN}:{path.relative_to(ROOT)}"], cwd=ROOT)
    assert blob == expected
    return blob


def expected_text(wire):
    """Map only the exact serialized declaration and ordered assertions to CPC assumption syntax."""
    logic, declaration, *assertions, check = wire.splitlines()
    assert logic == "(set-logic QF_LIA)" and declaration == "(declare-const n Int)" and check == "(check-sat)"
    assert len(assertions) == 2 and all(line.startswith("(assert ") and line.endswith(")") for line in assertions)
    ordered = [f"(assume expected_{i} {line[len('(assert '):]}" for i, line in enumerate(assertions)]
    return "\n".join((declaration, *ordered)) + "\n"


def text_policy(proof):
    """Admit only the selected declaration and CPC proofs without trust markers."""
    if len(proof.encode()) > 65536:
        return "proof-size-refused"
    declarations = re.findall(r"\((?:declare-[^\s()]+|define-fun)\s+[^\n]*", proof)
    if declarations != ["(declare-const n Int)"]:
        return "declaration-mismatch"
    if re.search(r"(?<![\w-])(?:trust|trust_[\w-]*)(?![\w-])", proof, flags=re.IGNORECASE):
        return "trust-refused"
    return None


def produce(cvc5, root, flags, wire):
    """Ask cvc5 for evidence on the exact query and preserve failures without promoting them."""
    (root / "query.smt2").write_text(wire)
    result = subprocess.run([cvc5, *flags, "query.smt2"], cwd=root, capture_output=True, text=True,
                            timeout=30, env=environ | {"LC_ALL": "C"})
    stdout, stderr = result.stdout, result.stderr
    lines = stdout.splitlines()
    if result.returncode or stderr or len(lines) < 4 or lines[:2] != ["unsat", "("] or lines[-1] != ")":
        return {"exit": result.returncode, "stdout": stdout, "stderr": stderr, "proof": None}
    return {"exit": result.returncode, "stdout": stdout, "stderr": stderr, "proof": "\n".join(lines[2:-1]) + "\n"}


def check_proofs(args, directory, proof_pairs):
    """Run the exact parser, binding check and runtime evidence checker for a batch."""
    paths = []
    results = {}
    for name, (proof, expected) in proof_pairs.items():
        refusal = text_policy(proof)
        if refusal is not None:
            results[name] = refusal
            continue
        stem = directory / name
        stem.with_suffix(".cpc").write_text(proof)
        stem.with_suffix(".expected.cpc").write_text(expected)
        paths.append((name, stem))
    command = [args.lean, "-DwarningAsError=true", "--run", HERE / "Binding.lean", *(stem for _, stem in paths)]
    env = environ | {"LEAN_PATH": str(args.logos / ".lake/build/lib/lean"), "LC_ALL": "C"}
    process = subprocess.run(command, capture_output=True, text=True, env=env, timeout=120, check=True)
    assert not process.stderr, process.stderr
    for (name, _), status in zip(paths, process.stdout.splitlines(), strict=True):
        assert status in {"checked-runtime", "incorrect", "incomplete", "certificate-parse-error",
                          "ordered-assumptions-mismatch"}
        results[name] = status
    return results


def changes(proof, wire, other):
    """Exercise different context and certificate refusals on a checked fixture."""
    expected = expected_text(wire)
    declaration, first, second = expected.splitlines()
    return {
        "swap_query": (proof, expected_text(other), "ordered-assumptions-mismatch"),
        "swap_assumption_order": (proof, "\n".join((declaration, second, first)) + "\n",
                                  "ordered-assumptions-mismatch"),
        "wrong_declaration": (proof.replace("(declare-const n Int)", "(declare-const n Bool)", 1),
                              expected, "declaration-mismatch"),
        "explicit_trust": (proof + "(step control false :rule trust)\n", expected, "trust-refused"),
        "truncated_proof": (proof[:-3], expected, "certificate-parse-error"),
        "removed_final_step": ("\n".join(proof.splitlines()[:-1]) + "\n", expected, "incorrect"),
        "oversize": (proof + " " * 65537, expected, "proof-size-refused"),
    }


def main():
    """Produce a deterministic receipt and preserve exact solver output for each attempt."""
    cli = argparse.ArgumentParser(description=__doc__)
    for label in ("cvc5", "lean", "logos"):
        cli.add_argument(label, type=lambda raw: Path(raw).resolve(strict=True))
    cli.add_argument("archive", type=Path)
    args = cli.parse_args()
    assert subprocess.check_output(["git", "-C", args.logos, "rev-parse", "HEAD"], text=True).strip() == LOGOS
    assert subprocess.check_output(["git", "-C", args.logos, "status", "--porcelain", "--untracked-files=no"]) == b""
    lean_version = subprocess.check_output([args.lean, "--version"], text=True).strip()
    cvc_version = subprocess.check_output([args.cvc5, "--version"], text=True).splitlines()[0]
    assert "version 4.34.0," in lean_version and "1.4.2" in cvc_version
    direct, independent = pinned(DIRECT), pinned(INDEPENDENT)
    audit = pinned(VERDICT_AUDIT)
    theorem_module = "verification/.lake/build/lib/lean/Cpc/ApiCorrect.olean"
    assert sha((args.logos / theorem_module).read_bytes()) == json.loads(audit)["api_correct_olean_sha256"]
    cases = json.loads(direct)["cases"]
    positive = {name: case for name, case in cases.items() if case["searches"]["cvc5"]["search"] == "unsat"}
    assert len(positive) == 12
    exact_theorems = {name for name in json.loads(independent)["kernel_axioms"] if name.endswith("_unsat")}
    assert exact_theorems == {"checked_" + re.sub(r"[-.]", "_", name) + "_unsat" for name in positive}
    raw, pairs = {}, {}
    with TemporaryDirectory(prefix="llmlang-cpc-scalar-") as temporary:
        directory = Path(temporary)
        for mode, flags in MODES.items():
            for name, case in positive.items():
                wire = case["wire_smt2"]
                assert sha(wire.encode()) == case["wire_sha256"]
                export = produce(args.cvc5, directory, flags, wire)
                key = f"{mode}-{name}".replace(".", "-")
                raw[key] = {"query": name, "mode": mode, "wire": wire, **export}
                if export["proof"] is not None:
                    pairs[key] = (export["proof"], expected_text(wire))
        status = check_proofs(args, directory, pairs)
        sample = "dsl-guarded-admitted-overflow"
        assert status[sample] == "checked-runtime"
        controls = changes(raw[sample]["proof"], raw[sample]["wire"], cases["changed-guard-cut"]["wire_smt2"])
        actual = check_proofs(args, directory, {name: inputs[:2] for name, inputs in controls.items()})
        assert actual == {name: values[2] for name, values in controls.items()}, actual
    args.archive.write_bytes(gzip.compress((json.dumps(raw, sort_keys=True, indent=2) + "\n").encode(), mtime=0))
    modules = ["Cpc/Api.lean", "Cpc/Parser.lean", ".lake/build/lib/lean/Cpc/Api.olean", theorem_module]
    print(json.dumps({
        "source_revision": PIN, "python": platform.python_version(), "logos_revision": LOGOS,
        "logos_modules_sha256": {name: sha((args.logos / name).read_bytes()) for name in modules},
        "lean": {"version": lean_version, "sha256": sha(args.lean.read_bytes())},
        "cvc5": {"version": cvc_version, "sha256": sha(args.cvc5.read_bytes())},
        "proof_archive_sha256": sha(args.archive.read_bytes()),
        "binding_sha256": sha((HERE / "Binding.lean").read_bytes()), "flags": MODES,
        "query_source_sha256": sha(direct), "independent_receipt_sha256": sha(independent),
        "upstream_axiom_receipt_sha256": sha(audit),
        "results": {key: {"query": entry["query"], "mode": entry["mode"],
                          "proof_sha256": sha(entry["proof"].encode()) if entry["proof"] is not None else None,
                          "status": status.get(key, "export-failed")} for key, entry in raw.items()},
        "negative_controls": {key: {"status": actual[key], "proof_sha256": sha(proof.encode()),
                                    "expected_text_sha256": sha(scope.encode())}
                              for key, (proof, scope, _) in controls.items()},
    }, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
