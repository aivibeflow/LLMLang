"""Recheck the retained source model, exact arithmetic flags, and byte-derived Lean facts."""

import argparse
import json
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory

from check import ARITH, SOURCE_CASE, digest, read_pinned


HERE = Path(__file__).resolve().parent
LEAN_FINGERPRINT = "db7f559d05795e7af52e42bc966c90240a39dcb9712161c54c97afa546e20c00"
NEW_CLAIMS = (
    "residueComparison", "lessFlags_exact", "sub_overflow_mask", "add_overflow_mask",
    "greaterFlags_exact", "guard_flags", "linked_normalized_guard",
)
AXIOMS = "propext, Classical.choice, Quot.sound"


def run(lean, work, name, save):
    env = {"PATH": "/usr/bin:/bin", "LC_ALL": "C", "LEAN_PATH": str(work)}
    output = ["-o", name + ".olean"] if save else []
    proc = subprocess.run([lean, "-DwarningAsError=true", "-M", "1400", "-T", "1600000", *output, name + ".lean"],
                          cwd=work, env=env, text=True, capture_output=True, timeout=30)
    assert proc.returncode == 0 and not proc.stderr, (name, proc.stdout, proc.stderr)
    return proc.stdout.splitlines()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("checkout", "lean", "generated", "capture"):
        parser.add_argument(key, type=lambda value: Path(value).resolve(strict=True))
    args = parser.parse_args()
    assert digest(args.lean.read_bytes()) == LEAN_FINGERPRINT
    expected = json.loads(args.capture.read_bytes())
    generated = args.generated.read_bytes()
    assert digest(generated) == expected["lean_fixture_sha256"]
    assert re.fullmatch(r"[0-9a-f]{64}", expected["comparison"]["37"]["whole_elf_sha256"])
    sources = {
        "Prefix": read_pinned(args.checkout, f"{SOURCE_CASE}/Prefix.lean"),
        "Guards": read_pinned(args.checkout, f"{ARITH}/Guards.lean"),
        "Composition": read_pinned(args.checkout, f"{ARITH}/Composition.lean"),
        "BinaryFlags": (HERE / "BinaryFlags.lean").read_bytes(),
        "Captured": generated,
    }
    with TemporaryDirectory(prefix="t41-lean-flags-") as directory:
        work = Path(directory)
        checks = {}
        for name, data in sources.items():
            (work / f"{name}.lean").write_bytes(data)
            checks[name] = run(args.lean, work, name, name != "Captured")
    assert checks["BinaryFlags"] == [f"'T41Binary.{name}' depends on axioms: [{AXIOMS}]" for name in NEW_CLAIMS]
    assert checks["Captured"] == [f"'{name}' does not depend on any axioms" for name in (
        "captured_exact", "set_bytes_exact", "changed_set_not_admitted",
    )]
    version = subprocess.check_output([args.lean, "--version"], text=True).strip()
    print(json.dumps({"lean": version, "lean_sha256": LEAN_FINGERPRINT,
                      "source_sha256": {name: digest(data) for name, data in sources.items()},
                      "capture_sha256": digest(args.capture.read_bytes()),
                      "runner_sha256": digest(Path(__file__).read_bytes()), "axioms": checks}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
