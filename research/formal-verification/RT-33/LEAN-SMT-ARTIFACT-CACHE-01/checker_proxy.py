"""Forward the normal Carcara check and observe its exact input and process time."""

from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys
from time import perf_counter_ns


def main():
    if sys.argv[1:] != ["check", "proof.alethe", "query.smt2"]:
        raise ValueError("unexpected Carcara invocation")
    proof = Path("proof.alethe").read_bytes()
    query = Path("query.smt2").read_bytes()
    started = perf_counter_ns()
    result = subprocess.run([os.environ["CACHE_STUDY_CARCARA"], *sys.argv[1:]],
                            capture_output=True, timeout=2, check=False)
    duration = perf_counter_ns() - started
    record = {"query_sha256": sha256(query).hexdigest(), "proof_sha256": sha256(proof).hexdigest(),
              "proof_bytes": len(proof), "exit": result.returncode,
              "stdout": result.stdout.decode().strip(), "elapsed_ns": duration}
    with Path(os.environ["CACHE_STUDY_CHECK_LOG"]).open("a") as log:
        log.write(json.dumps(record) + "\n")
    sys.stdout.buffer.write(result.stdout)
    sys.stderr.buffer.write(result.stderr)
    return result.returncode


if __name__ == "__main__":
    sys.exit(main())
