"""Inventory the pinned example suite and report the frozen ADR-016 admission gaps."""

import argparse
import json
from pathlib import Path
import subprocess
import sys
import tarfile
import tempfile

from bootstrap import seed_suite
from bootstrap.native_entry_handoff_audit import verify_revision
from bootstrap.native_example_cases import EXAMPLES, PROGRAMS, read_cases
from bootstrap.native_launch_producer import archive
from bootstrap.native_offline_seed import DISPATCH_REVISION, DISPATCH_TREE
from bootstrap_conformance import BootstrapError, input_files, require


CASE_COUNTS = {
    "0001-hello-world": 5,
    "0002-echo": 9,
    "0003-calculator": 27,
}


def inventory(checkout, root):
    verify_revision(checkout, DISPATCH_REVISION, DISPATCH_TREE)
    examples = [EXAMPLES / name for name in PROGRAMS]
    dependencies = [seed_suite.PACKAGES / name for name in seed_suite.DEPENDENCIES]
    archive(checkout, DISPATCH_REVISION, examples + dependencies, root)
    inputs = {}
    for path in examples + dependencies:
        package = root / path
        is_example = path in examples
        expected = (PROGRAMS if is_example else seed_suite.SNAPSHOTS)[path.name]
        metadata = json.loads((package / "package.json").read_bytes())
        require((metadata["name"], metadata["snapshot_id"]) == (path.name, expected),
                f"{path}: package identity differs")
        record = {"snapshot": expected, "files": input_files(package)}
        if is_example:
            cases = read_cases(package)
            require(len(cases) == CASE_COUNTS[path.name], f"{path}: unexpected process-case count")
            record["process_cases"] = cases
        inputs[path.as_posix()] = record
    return {
        "scope": "adr016-clean-checkout-inventory",
        "status": "blocked",
        "passed": False,
        "source_revision": DISPATCH_REVISION,
        "source_tree": DISPATCH_TREE,
        "case_count": sum(CASE_COUNTS.values()),
        "inputs": inputs,
        "stage_invocations": [],
        "blockers": [
            "clean_stage_lineage_not_established",
            "authored_example_package_admission_not_established",
        ],
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, required=True)
    args = parser.parse_args()
    try:
        with tempfile.TemporaryDirectory(prefix="adr016-example-inventory-") as root:
            report = inventory(args.checkout.resolve(strict=True), Path(root))
    except (BootstrapError, KeyError, OSError, ValueError, subprocess.SubprocessError, tarfile.TarError) as exc:
        print(exc, file=sys.stderr)
        return 2
    print(json.dumps(report, indent=2, sort_keys=True))
    return 1


if __name__ == "__main__":
    sys.exit(main())
