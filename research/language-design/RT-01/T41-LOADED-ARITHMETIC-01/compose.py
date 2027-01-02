"""Compose the exact T41 guard replay with the checked source-prefix and cursor models."""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
SOURCE = HERE.parent / "T41-CHECKED-ARRAY-SUM-01/Prefix.lean"
MODULES = (SOURCE, HERE / "Guards.lean", HERE / "Composition.lean")
GUARDS = HERE / "evidence.json"
STANDARD = {"propext", "Classical.choice", "Quot.sound"}


def main():
    """Verify the loaded-guard receipt and check the Lean composition with exact dependencies."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("lean", "objdump"):
        parser.add_argument(name, type=lambda value: Path(value).resolve(strict=True))
    args = parser.parse_args()
    guards = subprocess.check_output([sys.executable, "-B", str(HERE / "check.py"), str(args.lean), str(args.objdump)],
                                     timeout=75)
    assert guards == GUARDS.read_bytes()
    with TemporaryDirectory(prefix="llmlang-t41-composition-") as folder:
        work = Path(folder)
        for module in MODULES:
            shutil.copyfile(module, work / module.name)
        env = {**os.environ, "LEAN_PATH": str(work)}
        for module in MODULES[:-1]:
            subprocess.check_output([str(args.lean), "-DwarningAsError=true", "-o", module.stem + ".olean", module.name],
                                    cwd=work, env=env, text=True, timeout=45)
        axioms = subprocess.check_output([str(args.lean), "-DwarningAsError=true", MODULES[-1].name],
                                        cwd=work, env=env, text=True, timeout=45).splitlines()
    checked = {}
    for row in axioms:
        match = re.fullmatch(r"'OrderedSum\.(\w+)' depends on axioms: \[([^\]]+)\]", row)
        assert match and match[1] not in checked, row
        names = match[2].split(", ")
        assert set(names) <= STANDARD
        checked[match[1]] = names
    assert checked.keys() == {"decoded_guard", "decoded_run", "ordered_loaded_model",
                              "decoded_completion", "decoded_next_cursor"}
    print(json.dumps({
        "checks": checked, "lean": subprocess.check_output([str(args.lean), "--version"], text=True).strip(),
        "sources_sha256": {str(path.relative_to(ROOT)): sha256(path.read_bytes()).hexdigest()
                           for path in (*MODULES, HERE / "check.py", Path(__file__), GUARDS)},
    }, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
