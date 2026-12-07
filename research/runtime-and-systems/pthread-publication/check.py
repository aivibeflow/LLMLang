#!/usr/bin/env python3
"""Check bounded thread publication and confirm that each injected fault is detected."""

import argparse
import json
from pathlib import Path
import re
import subprocess
import tempfile
import time

CASES = {
    "None": None,
    "PublishOnFailure": "NoFailedPublication",
    "LeakOnFailure": "NoFailedOwnership",
    "RetainClaim": "ExclusiveClaim",
    "JoinBeforeCleanup": "JoinObservesExit",
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("jar", type=Path)
    args = parser.parse_args()
    module = Path(__file__).with_name("ThreadPublication.tla").resolve()
    results = {}
    for fault, expected in CASES.items():
        with tempfile.TemporaryDirectory() as work:
            model = Path(work) / module.name
            model.write_bytes(module.read_bytes())
            config = Path(work) / "ThreadPublication.cfg"
            config.write_text(
                f'CONSTANTS Callers = {{caller1, caller2}} Fault = "{fault}"\n'
                "SPECIFICATION Spec\n"
                "INVARIANT " + " ".join(name for name in CASES.values() if name) + "\n",
                encoding="utf-8",
            )
            started = time.monotonic()
            result = subprocess.run(
                ["java", "-cp", str(args.jar.resolve()), "tlc2.TLC", "-workers", "1",
                 "-deadlock", "-config", str(config), model.stem],
                cwd=work, capture_output=True, text=True, timeout=30, check=False,
            )
            elapsed = round(time.monotonic() - started, 3)
        output = result.stdout + result.stderr
        version = re.search(r"TLC2 Version ([^\r\n]+)", output)
        states = re.search(r"([0-9]+) distinct states found", output)
        violation = re.search(r"Invariant ([A-Za-z]+) is violated", output)
        actual = violation.group(1) if violation else None
        if not version or not states or actual != expected or (result.returncode == 0) != (expected is None):
            raise RuntimeError(output)
        results[fault] = {
            "violated_invariant": actual,
            "distinct_states": int(states.group(1)),
            "tlc": version.group(1),
            "seconds": elapsed,
        }
    print(json.dumps(results, indent=2))


if __name__ == "__main__":
    main()
