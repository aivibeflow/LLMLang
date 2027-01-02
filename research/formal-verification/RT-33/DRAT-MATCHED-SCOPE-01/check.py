"""Compare a strict DRAT transport profile with upstream checking on fixed LRAT fixtures."""

import argparse
from hashlib import sha1, sha256
import json
from os import environ
from pathlib import Path
import platform
import re
import subprocess
from tempfile import TemporaryDirectory
from urllib.request import urlopen

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
LRAT = HERE.parent / "LRAT-CHECKER-BASELINE-01/evidence.json"
PIN = "9b7f9f217621b49ed9e23bf9618d6492ed82b948"
REVISION = "2e3b2dc0ecf938addbd779d42877b6ed69d9a985"
BLOB = "cf8a676ffcc7ef5a47124bbafc9b680a2df333e0"
URL = f"https://raw.githubusercontent.com/marijnheule/drat-trim/{REVISION}/drat-trim.c"
ENV = environ | {"LC_ALL": "C"}


def sha(raw):
    """Identify the exact proof, formula, tool or source bytes."""
    return sha256(raw).hexdigest()


def strict_transport(proof, variables):
    """Require a bounded text proof with one final empty added clause."""
    if len(proof) > 4096 or not proof.endswith("\n"):
        return "text-refused"
    lines = proof.splitlines()
    if not 1 <= len(lines) <= 64:
        return "text-refused"
    if lines[-1] != "0" or "0" in lines[:-1]:
        return "ending-refused"
    for row in lines:
        if re.fullmatch(r"(?:d )?(?:(?:-?[1-9][0-9]*) )*0", row) is None:
            return "line-refused"
        tokens = row.split()
        deletion = tokens[0] == "d"
        literals = tokens[1:-1] if deletion else tokens[:-1]
        if any(abs(int(literal)) > variables for literal in literals):
            return "literal-refused"
        if deletion and not literals:
            return "ending-refused"
    return "eligible"


def remove_cleanup(proof):
    """Derive a separate candidate by dropping only deletion rows after the first contradiction."""
    rows = proof.splitlines()
    closure = rows.index("0") + 1
    assert all(re.fullmatch(r"d (?:-?[1-9][0-9]* )+0", row) for row in rows[closure:])
    return "\n".join(rows[:closure]) + "\n"


def tools(args, directory):
    """Compile the known reference checker source in a temporary directory."""
    with urlopen(URL, timeout=25) as response:
        source = response.read(131073)
    assert len(source) <= 131072
    assert sha1(f"blob {len(source)}\0".encode() + source).hexdigest() == BLOB
    (directory / "drat-trim.c").write_bytes(source)
    command = ["-DNDEBUG", "-O2", "-o", "drat-trim", "drat-trim.c"]
    subprocess.run([args.cc, *command], cwd=directory, env=ENV, check=True, timeout=40)
    return {"drat_trim_git_blob": BLOB, "drat_trim_source_sha256": sha(source),
            "drat_trim_executable_sha256": sha((directory / "drat-trim").read_bytes()),
            "compiler_sha256": sha(args.cc.read_bytes()), "compiler_flags": command,
            "compiler_version": subprocess.check_output([args.cc, "--version"], text=True, env=ENV).splitlines()[0],
            "cadical_sha256": sha(args.cadical.read_bytes()),
            "cadical_version": subprocess.check_output([args.cadical, "--version"], text=True, env=ENV).strip()}


def drat_check(directory, formula, proof):
    """Collect the reference checker disposition without retaining elapsed-time chatter."""
    (directory / "input.cnf").write_text(formula)
    (directory / "input.drat").write_text(proof)
    observed = subprocess.run([directory / "drat-trim", "input.cnf", "input.drat"], cwd=directory, env=ENV,
                              text=True, capture_output=True, timeout=20)
    verdict, = [line for line in observed.stdout.splitlines() if line.startswith("s ")]
    assert (observed.returncode, verdict) in ((0, "s VERIFIED"), (1, "s NOT VERIFIED"))
    assert not observed.stderr
    return {"exit": observed.returncode, "verdict": verdict.removeprefix("s ")}


def main():
    """Replay the scoped external proofs and contrast syntactic closure with checker closure."""
    parser = argparse.ArgumentParser(description=__doc__)
    for label in ("cadical", "cc"):
        parser.add_argument(label, type=lambda raw: Path(raw).resolve(strict=True))
    args = parser.parse_args()
    source = LRAT.read_bytes()
    expected = subprocess.check_output(["git", "show", f"{PIN}:{LRAT.relative_to(ROOT)}"], cwd=ROOT)
    assert expected == source
    lrat = json.loads(source)
    case = lrat["positive_inputs"]
    formulas = {name: entry["cnf"] for name, entry in case.items()}
    assert {label for label, row in case.items() if row["sat_assignments"]} == {"sat", "swapped"}
    stored, controls = {}, {}
    with TemporaryDirectory(prefix="llmlang-drat-compare-") as temporary:
        directory = Path(temporary)
        version = tools(args, directory)
        assert version["cadical_sha256"] == lrat["provenance"]["cadical"]["sha256"]
        for label in ("unit", "four", "implication"):
            (directory / "query.cnf").write_text(formulas[label])
            output = directory / "query.drat"
            generated = subprocess.run([args.cadical, "--no-binary", "query.cnf", output.name], cwd=directory, env=ENV,
                                       check=False, capture_output=True, text=True, timeout=15)
            assert generated.returncode == 20 and "s UNSATISFIABLE" in generated.stdout and not generated.stderr
            proof = output.read_text()
            validation = drat_check(directory, formulas[label], proof)
            nvars = int(formulas[label].splitlines()[0].split()[2])
            profile = strict_transport(proof, nvars)
            assert profile == ("eligible" if label == "four" else "ending-refused")
            assert validation["verdict"] == "VERIFIED"
            prefix = remove_cleanup(proof)
            assert strict_transport(prefix, nvars) == "eligible"
            prefix_check = drat_check(directory, formulas[label], prefix)
            assert prefix_check["verdict"] == "VERIFIED"
            stored[label] = {"query": formulas[label], "drat": proof, "drat_sha256": sha(proof.encode()),
                             "lrat_sha256": case[label]["certificate_sha256"], "profile": profile,
                             "reference_checker": validation, "strict_prefix": prefix,
                             "strict_prefix_sha256": sha(prefix.encode()), "strict_prefix_checker": prefix_check}
        full = stored["four"]["drat"]
        variants = {
            "unit_without_bytes": ("unit", "", "text-refused", "VERIFIED"),
            "four_without_final": ("four", "\n".join(full.splitlines()[:-1]) + "\n", "ending-refused", "VERIFIED"),
            "four_after_empty": ("four", full + "0\n", "ending-refused", None),
            "sat_wrong_query": ("sat", full, "eligible", "NOT VERIFIED"),
            "malformed_line": ("unit", "unrecognized\n0\n", "line-refused", None),
            "literal_outside_dimension": ("unit", "2 0\n0\n", "literal-refused", None),
        }
        for name, (target, proof, expected_profile, expected_checker) in variants.items():
            formula = formulas[target]
            profile = strict_transport(proof, int(formula.splitlines()[0].split()[2]))
            assert profile == expected_profile
            observed = None
            if expected_checker:
                observed = drat_check(directory, formula, proof)
                assert observed["verdict"] == expected_checker
            controls[name] = {"query": target, "proof": proof, "proof_sha256": sha(proof.encode()),
                              "profile": profile, "reference_checker": observed}
    print(json.dumps({"base_revision": PIN, "python": platform.python_version(), "source_url": URL,
                      "lrat_receipt_sha256": sha(source), "tools": version, "checks": stored, "controls": controls},
                     sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
