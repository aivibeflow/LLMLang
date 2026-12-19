#!/usr/bin/env python3
"""Check archived scalar Boogie bodies symbolically across the full I64 range."""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import re
import runpy
import subprocess
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PRIOR = HERE.parent / "SCALAR-BACKEND-CORRESPONDENCE-01"
MIN, MAX = -(2**63), 2**63 - 1
FULL = f"{MIN} <= arg_0 && arg_0 <= {MAX}"
WITNESSES = {"asymmetric": 0, "quotient": 2, "saturating": MAX}


def digest(path):
    """Pin one byte artifact."""
    return sha256(path.read_bytes()).hexdigest()


def formula(case, mutant):
    """Specify errors and value in mathematical integers without using the Boogie helper."""
    n, value, error = "arg_0", "result_value", "result_error"
    if case == "asymmetric":
        cut = "<=" if mutant else "<"
        return (
            f"(({n} == {MIN} || {n} == {MAX}) && {error} == 1) || "
            f"({MIN} < {n} && {n} < {MAX} && {error} == 0 && "
            f"(({n} {cut} 0 && {value} + {n} == 0) || (!({n} {cut} 0) && {value} - {n} == 1)))"
        )
    if case == "saturating":
        at_max = f"{error} == 1" if mutant else f"{error} == 0 && {value} == {MAX}"
        return (
            f"({n} == {MAX} && ({at_max})) || "
            f"({n} < {MAX} && {error} == 0 && {value} - {n} == 1)"
        )
    dividend = f"({n} + 1)" if mutant else n
    remainder = f"({dividend} - 3 * {value})"
    success = (
        f"{error} == 0 && (({dividend} < 0 && -3 < {remainder} && {remainder} <= 0) || "
        f"(0 <= {dividend} && 0 <= {remainder} && {remainder} < 3))"
    )
    return f"({n} == {MAX} && {error} == 1) || ({n} < {MAX} && ({success}))" if mutant else success


def replay(common, signature, variables, body, claims):
    """Reuse the entire captured command body under explicitly stated new premises."""
    chunks = [common]
    for name, domain, expected in claims:
        chunks.append(f"procedure {name}({signature}\n  requires {domain};\n"
                      f"  ensures {expected};\n{{\n{variables}{body}\n}}\n")
    return "\n".join(chunks)


def check(boogie, z3, directory, label, source, expected):
    """Check exact procedure counts, explicit solver dispositions and return status."""
    path = directory / f"{label}.bpl"
    path.write_text(source)
    output = subprocess.run([str(boogie), "/trace", "/timeLimit:30", "/proverOpt:SOLVER=z3",
                             f"/proverOpt:PROVER_PATH={z3}", path.name],
                            cwd=directory, text=True, capture_output=True, timeout=100)
    assert not output.stderr, output
    summary = re.search(r"Boogie program verifier finished with (\d+) verified, (\d+) errors?\b"
                        r"([^\n]*)", output.stdout)
    assert summary and not summary[3].strip(), output.stdout
    traces = re.split(r"^Verifying (\w+) \.\.\.$", output.stdout, flags=re.M)
    observed = {}
    for name, trace in zip(traces[1::2], traces[2::2], strict=True):
        if re.search(r"^.+Error(?: BP\d+)?:", trace, flags=re.M):
            assert "a postcondition could not be proved on this return path" in trace, trace
            observed[name] = "counterexample"
        else:
            assert re.search(r"\bverified\b", trace), trace
            observed[name] = "verified"
    assert observed == expected, (observed, output.stdout)
    count = list(observed.values()).count("verified")
    assert (int(summary[1]), int(summary[2])) == (count, len(expected) - count), output.stdout
    assert output.returncode == 0, output
    return {"source_sha256": digest(path), "procedures": observed, "exit_code": output.returncode}


def symbolic(module, tools, directory, archive):
    """Check six reference and mutant renderings on a wide domain and challenge each vacuity."""
    results = {}
    for label, saved in sorted(archive["results"].items()):
        case, variant = label.split("_")
        capture = PRIOR / "captured" / f"{label}.bpl"
        assert digest(capture) == saved["render_sha256"]
        text = capture.read_text()
        proc, = re.findall(r"^procedure (body_function_[0-9a-f]+)\(", text, flags=re.M)
        common, signature, premises, variables, body = module["body_parts"](text, proc)
        assert FULL in premises[0]
        mutant = variant == "mutant"
        name = "check_source"
        claims = [(name, FULL, formula(case, mutant)),
                  ("nonvacuity", f"arg_0 == {WITNESSES[case]}", "false")]
        disposition = {name: "verified", "nonvacuity": "counterexample"}
        if mutant:
            claims.append(("reference_observation", f"arg_0 == {WITNESSES[case]}", formula(case, False)))
            disposition["reference_observation"] = "counterexample"
        source = replay(common, signature, variables, body, claims)
        result = check(tools.boogie, tools.z3, directory, label, source, disposition)
        result["capture_sha256"] = digest(capture)
        result["original_public_input_count"] = len(saved["input_values"])
        result["explicit_witness"] = WITNESSES[case]
        results[label] = result
    return results


def probes():
    """Select fixed edge cases and reproducible values distributed over the integer range."""
    selected = {MIN, MAX, *range(MIN, MIN + 6), *range(MAX - 5, MAX + 1), *range(-12, 13)}
    state = 0x5343414C41525631
    for _ in range(128):
        # Explicit affine generator supplies repeatable test values across runtimes.
        state = (6364136223846793005 * state + 1) % (2**64)
        selected.add(MIN + state)
    return sorted(selected)


def native(module, tools, directory):
    """Widen the actual source contract for each reference and call the published ABI."""
    try:
        with module["server"](tools.server, directory / "catalog") as client:
            findings = {}
            for case, (_domain, ensures, reference, _fault) in module["CASES"].items():
                lower, upper = (MIN + 1, MAX - 1) if case == "asymmetric" else (MIN, MAX)
                inputs = [n for n in probes() if lower <= n <= upper]
                work, identity = module["apply"](client, "wide_" + case, reference, (lower, upper), ensures)
                report = client.call("verify_workspace", module["scope"](work))["report"]["report"]
                assert report["status"] == "VERIFIED", (case, report)
                runs = module["native"](client, work, case, inputs)
                findings[case] = {
                    "input_domain": [lower, upper], "source": reference,
                    "content_hash": identity, "implementation": work["identities"]["f"],
                    "boogie_source_sha256": report["boogie_source_sha256"], "native": runs,
                }
            return findings
    finally:
        module["shutdown_suite_daemons"]()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "boogie", "z3", "lean"):
        parser.add_argument(name, type=lambda path: Path(path).resolve(strict=True))
    parser.add_argument("--generated", type=Path)
    args = parser.parse_args()
    prior = json.loads((PRIOR / "evidence.json").read_bytes())
    tools = {name: digest(getattr(args, name)) for name in ("server", "boogie", "z3", "lean")}
    assert all(tools[name] == value for name, value in prior["tools_sha256"].items())
    module = runpy.run_path(str(PRIOR / "run.py"))
    lean = subprocess.check_output([args.lean, "-DwarningAsError=true", HERE / "Quotient.lean"],
                                   text=True, timeout=30).strip()
    assert lean.startswith("'ScalarWide.specification' depends on axioms:") and "sorryAx" not in lean
    with TemporaryDirectory(prefix="llmlang-scalar-wide-") as scratch:
        directory = Path(scratch)
        with patch.dict(os.environ, {"BOOGIE": str(args.boogie), "Z3": str(args.z3)}):
            wide = symbolic(module, args, directory, prior)
            observed = native(module, args, directory)
        if args.generated is not None:
            args.generated.mkdir(parents=True, exist_ok=True)
            for label in wide:
                (args.generated / f"{label}.bpl").write_bytes((directory / f"{label}.bpl").read_bytes())
    paths = [Path(__file__), HERE / "Quotient.lean", PRIOR / "evidence.json", PRIOR / "run.py"]
    print(json.dumps({"source_server_revision": "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1",
                      "python": platform.python_version(), "platform": platform.machine(),
                      "tools_sha256": tools, "boogie_and_z3_versions": prior["tools_version"],
                      "lean_version": subprocess.check_output([args.lean, "--version"], text=True).strip(),
                      "lean_checked_axioms": lean, "cases": wide, "widened_native": observed,
                      "source_sha256": {str(p.relative_to(ROOT)): digest(p) for p in paths}},
                     sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
