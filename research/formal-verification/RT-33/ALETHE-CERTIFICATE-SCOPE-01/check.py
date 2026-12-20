"""Check Alethe export and closure on exact archived scalar verification queries."""

import argparse
from collections import Counter
import gzip
from hashlib import sha256
import json
from pathlib import Path
import platform
import re
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
RT = HERE.parent
PIN = "208bb117"
DIRECT = RT / "NATIVE-VCG-DIRECT-SMT-01/evidence.json"
LEAN = RT / "NATIVE-VCG-INDEPENDENT-01/evidence.json"
CARCARA = "37fa4204911ea77c9a450fd4585cf9c434fc479b4b7cb572fae496102e6c9773"
POSITIVE = ("(set-logic QF_LIA)\n(declare-const n Int)\n(assert (= n 3))\n"
            "(assert (not (= n 3)))\n(check-sat)\n(exit)\n")
MODES = {
    "macro": ("--proof-granularity=macro",),
    "theory-rewrite": ("--proof-granularity=theory-rewrite",),
    "dsl-rewrite": ("--proof-granularity=dsl-rewrite",),
    "macro-no-printer-trust": ("--proof-granularity=macro", "--no-proof-allow-trust"),
}


def sha(raw):
    """Identify exact proof, query, or tool bytes."""
    return sha256(raw).hexdigest()


def pin_file(path):
    """Read the recorded exact file without accepting working-tree drift."""
    raw = path.read_bytes()
    archived = subprocess.check_output(["git", "show", f"{PIN}:{path.relative_to(ROOT)}"], cwd=ROOT)
    assert raw == archived
    return raw


def export(cvc5, problem, flags):
    """Run the released Alethe exporter and retain the exact unwrapped proof bytes."""
    command = [str(cvc5), *flags, "--produce-proofs", "--proof-format-mode=alethe",
               "--proof-alethe-res-pivots", "--dump-proofs", problem.name]
    process = subprocess.run(command, cwd=problem.parent, capture_output=True, check=True, timeout=30)
    assert not process.stderr
    lines = process.stdout.splitlines(keepends=True)
    assert lines[0].strip() == b"unsat" and lines[1].strip() == b"(" and lines[-1].strip() == b")"
    return b"".join(lines[2:-1])


def inspect(checker, proof, problem):
    """Classify external proof validation without promoting holes or unsupported rules."""
    assert proof.parent == problem.parent
    observed = subprocess.run([str(checker), "check", proof.name, problem.name],
                              cwd=problem.parent, text=True, capture_output=True, timeout=30)
    status = observed.stdout.strip()
    assert status in {"valid", "holey", "invalid"}, (status, observed.stderr)
    if status == "valid":
        assert observed.returncode == 0 and not observed.stderr
    return {"checker_status": status, "checker_exit": observed.returncode,
            "checker_diagnostic": observed.stderr,
            "strictly_checked": status == "valid" and observed.returncode == 0}


def certificate_controls(tools, work, replay_files):
    """Qualify strict closure on an exact positive input and reject changed proof inputs."""
    problem = work / "positive.smt2"
    problem.write_text(POSITIVE)
    positive = export(tools.cvc5, problem, MODES["macro"])
    lines = positive.decode().splitlines()
    assert len(lines) == 3 and lines[-1].startswith("(step t0 (cl)")
    scripts = {
        "valid": (POSITIVE, positive),
        "swapped-query": (POSITIVE.replace("n 3", "n 4"), positive),
        "no-empty-ending": (POSITIVE, ("\n".join(lines[:-1]) + "\n").encode()),
        "explicit-hole": (POSITIVE, ("\n".join(lines[:-1]) + '\n(step t0 (cl) :rule hole :args ("fixture hole"))\n').encode()),
        "malformed-proof": (POSITIVE, positive + b"(step incomplete\n"),
    }
    results = {}
    for name, (query, certificate) in scripts.items():
        problem = work / f"control-{name}.smt2"
        proof = work / f"control-{name}.alethe"
        problem.write_text(query)
        proof.write_bytes(certificate)
        observed = inspect(tools.carcara, proof, problem)
        assert observed["strictly_checked"] == (name == "valid")
        expected = {"valid": "valid", "explicit-hole": "holey"}.get(name, "invalid")
        assert observed["checker_status"] == expected
        replay_files[problem.name], replay_files[proof.name] = query, certificate.decode()
        results[name] = observed | {"query_sha256": sha(query.encode()), "proof_sha256": sha(certificate)}
    return results


def run_cases(tools, work, source, trusted, replay_files):
    """Check only exact archived UNSAT queries for which Lean independently checked the statement."""
    results = {}
    for label, case in source["cases"].items():
        if case["typed_query"]["expected_search_result"] != "unsat":
            continue
        name = "checked_" + re.sub(r"[-.]", "_", label) + "_unsat"
        assert name in trusted["kernel_axioms"]
        problem = work / f"{label}.smt2"
        wire = case["wire_smt2"]
        assert sha(wire.encode()) == case["wire_sha256"]
        problem.write_text(wire + "(exit)\n")
        replay_files[problem.name] = problem.read_text()
        modes = {}
        for mode, flags in MODES.items():
            proof = work / f"{label}.{mode}.alethe"
            artifact = export(tools.cvc5, problem, flags)
            proof.write_bytes(artifact)
            result = inspect(tools.carcara, proof, problem)
            rules = Counter(match.decode() for match in re.findall(rb":rule ([\w-]+)", artifact))
            # A checker may encounter an unsupported rule before it reaches any hole.
            if result["checker_status"] == "holey":
                assert rules["hole"]
            modes[mode] = result | {"proof_sha256": sha(artifact), "proof_bytes": len(artifact),
                                    "rule_uses": rules, "explicit_hole_steps": rules["hole"]}
            replay_files[proof.name] = artifact.decode()
        results[label] = {"typed_query_sha256": sha(json.dumps(case["typed_query"], sort_keys=True).encode()),
                          "wire_sha256": case["wire_sha256"], "problem_sha256": sha(problem.read_bytes()),
                          "independent_lean_statement": name, "cvc5_result": "unsat", "exports": modes}
    assert len(results) == 12
    return results


def main():
    """Record exact proof artifacts and preserve the distinction between search and checked closure."""
    cli = argparse.ArgumentParser(description=__doc__)
    for name in ("cvc5", "carcara"):
        cli.add_argument(name, type=lambda raw: Path(raw).resolve(strict=True))
    cli.add_argument("--proof-archive", type=Path, required=True)
    args = cli.parse_args()
    raw, independent = pin_file(DIRECT), pin_file(LEAN)
    source, trusted = json.loads(raw), json.loads(independent)
    assert trusted["direct_query_receipt_sha256"] == sha(raw)
    assert sha(args.cvc5.read_bytes()) == source["tools"]["cvc5"]["sha256"]
    assert sha(args.carcara.read_bytes()) == CARCARA
    replay_files = {}
    with TemporaryDirectory(prefix="llmlang-alethe-scope-") as temporary:
        work = Path(temporary)
        controls = certificate_controls(args, work, replay_files)
        results = run_cases(args, work, source, trusted, replay_files)
    archive = gzip.compress(json.dumps(replay_files, sort_keys=True, separators=(",", ":")).encode(), mtime=0)
    args.proof_archive.write_bytes(archive)
    summary = {mode: Counter(row["exports"][mode]["checker_status"] for row in results.values()) for mode in MODES}
    print(json.dumps({
        "source_revision": PIN, "python": platform.python_version(), "scope": "released Alethe exporter and checker",
        "direct_query_receipt_sha256": sha(raw), "independent_lean_receipt_sha256": sha(independent),
        "tools": {name: {"sha256": sha(getattr(args, name).read_bytes()), "version": subprocess.check_output(
            [str(getattr(args, name)), "--version"], text=True).splitlines()[0]} for name in ("cvc5", "carcara")},
        "artifact_archive_sha256": sha(archive), "artifact_count": len(replay_files),
        "controls": controls, "cases": results, "checker_summary": summary,
    }, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
