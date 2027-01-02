"""Demonstrate the pinned common Make output-variable fallback with a fake tool."""

import argparse
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from run import file_record, git, GUARD, PLAN


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("l4v", type=Path)
    args = parser.parse_args()
    source = args.l4v.resolve(strict=True)
    target = "misc/isa-common.mk"
    common = source / target
    assert common.read_bytes() == git(source, "show", f"{PLAN['sources']['l4v']}:{target}")
    with TemporaryDirectory(prefix="llmlang-aspec-guard-") as temporary:
        scratch = Path(temporary)
        guard = scratch / "fake-isabelle"
        guard.write_text(GUARD)
        guard.chmod(0o700)
        makefile = scratch / "Makefile"
        makefile.write_text("include $(PINNED_COMMON)\n.PHONY: observe\nobserve:\n\t@true\n")
        observed = {}
        for with_output in (False, True):
            label = "set" if with_output else "unset"
            seen = scratch / (label + ".log")
            environment = {"PATH": os.environ["PATH"], "PINNED_COMMON": str(common), "ISABELLE_TOOL": str(guard),
                           "ASPEC_GUARD_LOG": str(seen), "LC_ALL": "C"}
            if with_output:
                environment["ISABELLE_OUTPUT"] = str(scratch / "unused")
            result = subprocess.run(["make", "-s", "-f", makefile, "observe"], env=environment, capture_output=True,
                                    check=True, text=True, timeout=10)
            assert not result.stdout and not result.stderr
            observed[label] = {"exit": result.returncode, "intercepted": seen.read_text().splitlines() if seen.exists() else []}
    assert observed["unset"]["intercepted"] == ["getenv -b ISABELLE_OUTPUT"] and not observed["set"]["intercepted"]
    print(json.dumps({"l4v": PLAN["sources"]["l4v"], "source": target, "source_identity": file_record(common.read_bytes()),
                      "condition": observed, "prover_sessions_executed": 0}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
