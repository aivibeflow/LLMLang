"""Recheck scoped certificate routes and inventory archived native proof assumptions."""

import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
RESEARCH = HERE.parents[2]
BENCH = RESEARCH / "formal-verification/PROOF-OBLIGATION-BENCHMARK"
RT07 = HERE.parent
CPC = BENCH / "symbolic-cpc-results"
PROOF = RT07 / "LOGOS-VERDICT-PROOF-01/evidence.json"
AFFINE = RT07 / "AFFINE-CERTIFICATES-01"
sys.path.insert(0, str(BENCH / "generative/transition"))
import symbolic_cpc_check as symbolic

LOGOS_REVISION = "cf18742973861b3718d04c5f25775448098ff474"
EXPECTED_FILES = (
    "absolute-cvc5.txt", "zero-final-cvc5.txt", "summary.json", "axioms.txt",
    "wrong-certificate-diagnostic.txt", "sat-without-certificate-diagnostic.txt",
    "used-omitted-declaration-diagnostic.txt",
)


def digest(data):
    """Return the SHA-256 over exact file or transcript bytes."""
    return sha256(data).hexdigest()


def check_cpc(workspace, lake, solver, output):
    """Recreate two exact CPC proof runs and execute three added refused controls."""
    symbolic.LOGOS = workspace
    symbolic.run(str(lake), str(solver), BENCH / "symbolic-smt-results", output)
    archived = {}
    for name in EXPECTED_FILES:
        actual = (output / name).read_bytes()
        assert actual == (CPC / name).read_bytes(), name
        archived[name] = digest(actual)
    original = (output / "absolute-cvc5.txt").read_bytes()
    last_step, close = original.splitlines(keepends=True)[-2:]
    assert last_step.startswith(b"(step @p457 false :rule ") and close == b")\n"
    mutations = {
        "unclosed_command_list": (original.removesuffix(close), "expected ')'"),
        "missing_last_step": (original.removesuffix(last_step + close) + close, "Logos returned incorrect"),
        "wrong_last_conclusion": (original.replace(last_step, last_step.replace(b"false :rule", b"true :rule", 1)),
                                  "Logos returned incorrect"),
    }
    results = {}
    for name, (proof, diagnostic) in mutations.items():
        assert proof != original
        path = output / f"{name}.txt"
        path.write_bytes(proof)
        command = [lake, "env", "lean", "-DwarningAsError=true", "--run",
                   "SymbolicCpcCertificate.lean", BENCH / "symbolic-smt-results/absolute.smt2", path]
        result = subprocess.run(command, cwd=workspace, capture_output=True, text=True, timeout=30, check=False)
        message = (result.stdout + result.stderr).strip()
        assert result.returncode == 1 and diagnostic in message, (name, result)
        results[name] = {"proof_sha256": digest(proof), "exit": result.returncode, "diagnostic": message}
    return {"exact_archived_outputs": archived, "refused_mutations": results}


def archive_inventory(logos):
    """Classify the full archived axiom set against the pinned source tree."""
    assert subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=logos).decode().strip() == LOGOS_REVISION
    assert not subprocess.check_output(
        ["git", "status", "--porcelain", "--untracked-files=no"], cwd=logos).strip()
    data = json.loads(PROOF.read_bytes())
    verdict = set(data["verdict_native_axioms"])
    witness = set(data["witness_native_axioms"])
    assert len(verdict) == 2118 and len(witness) == 1 and witness < verdict
    modules = Counter()
    source_digests = {}
    for axiom in verdict:
        parts = axiom.removeprefix("_private.").split(".")
        split = next(index for index, part in enumerate(parts) if part.isdecimal())
        module = ".".join(parts[:split])
        source = Path(*parts[:split]).with_suffix(".lean")
        modules[module] += 1
        source_digests[module] = digest((logos / source).read_bytes())
    policies = {"standard_only": set(), "standard_plus_model_witness": witness,
                "standard_plus_pinned_verdict": verdict}
    return {
        "status": "archived_compiled_axiom_inventory",
        "archive_sha256": digest(PROOF.read_bytes()), "upstream_revision": LOGOS_REVISION,
        "modules": {module: {"native_axioms": count, "source_sha256": source_digests[module]}
                    for module, count in sorted(modules.items())},
        "policy_comparison": {
            name: {"model_witness_unadmitted_native_axioms": len(witness - allowed),
                   "pinned_verdict_unadmitted_native_axioms": len(verdict - allowed)}
            for name, allowed in policies.items()
        },
    }


def main():
    """Run only the bounded pass; full upstream compilation is a separate operation."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("cpc-workspace", "logos-checkout", "lake", "lean", "cvc5"):
        parser.add_argument(f"--{name}", type=lambda arg: Path(arg).resolve(strict=True), required=True)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-certificate-trust-") as scratch:
        cpc = check_cpc(args.cpc_workspace, args.lake, args.cvc5, Path(scratch))
        affine = subprocess.check_output([sys.executable, "-B", AFFINE / "run.py",
                                          "--lean", args.lean, "--cvc5", args.cvc5], timeout=90)
        assert affine == (AFFINE / "evidence.json").read_bytes()
    print(json.dumps({
        "runner_sha256": digest(Path(__file__).read_bytes()),
        "cpc": cpc, "restricted_affine_receipt_sha256": digest(affine),
        "full_verdict_boundary": archive_inventory(args.logos_checkout),
    }, indent=2))


if __name__ == "__main__":
    main()
