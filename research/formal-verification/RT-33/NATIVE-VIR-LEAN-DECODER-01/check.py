"""Replay the checked decoder on exact stored sources and syntax controls."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import platform
import re
import runpy
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "392730738e5ed05f30ab59b3f098f4d8e04c91e8"
PATHS = HERE.parent / "NATIVE-VCG-PATHS-01/Paths.lean"
PRIOR = HERE.parent / "NATIVE-VIR-SPG-01"
LEAN_REVISION = "611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9"
SIGNATURE = "(n: I64) -> I64"


def exact(path):
    """Require the exact previous model and stored source evidence."""
    material = path.read_bytes()
    assert material == subprocess.check_output(["git", "show", f"{PIN}:{path.relative_to(ROOT)}"], cwd=ROOT)
    return material


def terminal(node):
    """Form a Lean terminal for the earlier VIR projection."""
    if node["kind"] == "return":
        return ".unchanged"
    assert node["kind"] == "checked-add-return"
    return f"(.addition ({node['rhs_i64']}))"


def projection(node):
    """Form the expected body for comparison with the independent Lean decoder."""
    if node["kind"] != "branch":
        return f"some (.direct {terminal(node)})"
    predicate = node["predicate"]
    comparison = {"==": "equal", "<": "less"}[predicate["comparison"]]
    return (f"some (.guarded .{comparison} ({predicate['limit_i64']}) "
            f"{terminal(node['yes'])} {terminal(node['no'])})")


def cases(previous, archived):
    """Record exact stored subjects and discriminating token, signature and range controls."""
    roster = {}
    for name, item in archived["subjects"].items():
        envelope = item["binding"]
        binding = envelope if name == "division" else envelope["binding"]
        expected = "none" if name == "division" else projection(envelope["program"])
        roster[f"stored_{name}"] = (binding["signature"], binding["source"], expected)
    for index, fixture in enumerate(archived["synthetic_rejections"]):
        signature, body = fixture.split(" { ", 1)
        roster[f"archived_refusal_{index}"] = (signature, "{ " + body, "none")
    controls = {
        "retain_suffix": ("{ return n; } { return n; }", "none"),
        "retain_extra_return": ("{ return n; return n; }", "none"),
        "noncanonical_whitespace": ("{  return n; }", "none"),
        "missing_left_arm_closer": ("{ if n < 0 { return n; return n + 1; }", "none"),
        "noncanonical_decimal": ("{ return n + 0001; }", "none"),
        "literal_below_lower": ("{ return n + -9223372036854775809; }", "none"),
        "unreachable_arm_outside_range": (
            "{ if n < -9223372036854775808 { return n + 9223372036854775808; } return n; }", "none"),
        "upper_literal": ("{ return n + 9223372036854775807; }", "some (.direct (.addition (9223372036854775807)))"),
        "lower_literal": ("{ return n + -9223372036854775808; }", "some (.direct (.addition (-9223372036854775808)))"),
        "negative_zero": ("{ return n + -0; }", "some (.direct (.addition (0)))"),
        "distinct_arm_literals": ("{ if n < 0 { return n + -2; } return n + 3; }",
                                  "some (.guarded .less (0) (.addition (-2)) (.addition (3)))"),
    }
    roster.update((name, (SIGNATURE, body, expected)) for name, (body, expected) in controls.items())
    for name, (signature, body, expected) in roster.items():
        try:
            baseline = projection(previous["lower"](body, signature))
        except ValueError:
            baseline = "none"
        assert baseline == expected, (name, baseline, expected)
    return roster


def checked(lean, directory, name, arguments=()):
    """Run Lean with the scratch module path and retain diagnostics on failure."""
    result = subprocess.run([lean, *arguments, name], cwd=directory, env={"LEAN_PATH": str(directory)},
                            text=True, capture_output=True, timeout=45)
    assert result.returncode == 0 and not result.stderr, (name, result.stdout, result.stderr)
    return result.stdout


def main():
    """Check the generic theorems and exact decoder result of every fixture."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("lean", type=lambda raw: Path(raw).resolve(strict=True))
    lean = parser.parse_args().lean
    version = subprocess.check_output([lean, "--version"], text=True, timeout=10).strip()
    assert "version 4.36.0" in version and LEAN_REVISION[:12] in version
    paths, original, archived = (exact(path) for path in (PATHS, PRIOR / "check.py", PRIOR / "evidence.json"))
    proof = (HERE / "Decoder.lean").read_bytes()
    roster = cases(runpy.run_path(str(PRIOR / "check.py")), json.loads(archived))
    fixture = ["import Decoder", "open NativeVIRDecoder"]
    for name, (signature, body, expected) in roster.items():
        fixture.append(f"theorem {name} : decode {json.dumps(signature)} {json.dumps(body)} = {expected} := by decide")
        fixture.append(f"#print axioms {name}")
    with TemporaryDirectory(prefix="llmlang-lean-decoder-") as work:
        directory = Path(work)
        (directory / "Paths.lean").write_bytes(paths)
        (directory / "Decoder.lean").write_bytes(proof)
        (directory / "Cases.lean").write_text("\n".join(fixture) + "\n")
        checked(lean, directory, "Paths.lean", ("-o", "Paths.olean"))
        generic = checked(lean, directory, "Decoder.lean", ("-o", "Decoder.olean")).splitlines()
        findings = checked(lean, directory, "Cases.lean").splitlines()
    standard = "propext, Classical.choice, Quot.sound"
    expected_generic = {
        "signed_in_range": "propext", "lower_terminal_exact": "propext",
        "lower_body_exact": "propext", "decoded_paths": standard,
    }
    assert generic == [f"'NativeVIRDecoder.{name}' depends on axioms: [{axioms}]"
                       for name, axioms in expected_generic.items()], generic
    assert findings == [f"'{name}' depends on axioms: [{standard}]" for name in roster], findings
    print(json.dumps({
        "pin": PIN, "python": platform.python_version(), "lean": version,
        "lean_sha256": sha256(lean.read_bytes()).hexdigest(),
        "source_digests": {name: sha256(value).hexdigest() for name, value in (
            ("paths", paths), ("archived_decoder", original), ("archived_stored_receipt", archived), ("decoder", proof)
        )},
        "generic_theorems": generic, "case_theorems": findings,
        "cases": {name: {"signature": sig, "body": body, "expected": expected}
                  for name, (sig, body, expected) in roster.items()},
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
