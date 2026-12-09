"""Check the provider-neutral proof shape with Boogie, outside MCP admission."""

import os
from pathlib import Path
import re
from shutil import which
import subprocess
from tempfile import TemporaryDirectory


def main():
    boogie = which(os.environ.get("BOOGIE", "boogie"))
    z3 = which(os.environ.get("Z3", "z3"))
    assert boogie and z3, "Boogie and Z3 are required"
    source = Path(__file__).resolve().parent / "fixtures" / "portable_integer_public_premise.bpl"
    cases = {
        "linux_body": True,
        "linux_refinement": True,
        "darwin_body": True,
        "darwin_refinement": True,
        "portable_public": True,
        "portable_literal": False,
        "darwin_bad_body": False,
        "darwin_bad_refinement": False,
    }
    with TemporaryDirectory(prefix="portable-integer-premise-") as scratch:
        for procedure, proves in cases.items():
            result = subprocess.run([
                boogie, "/proverOpt:SOLVER=z3", f"/proverOpt:PROVER_PATH={z3}",
                f"/proc:{procedure}", str(source),
            ], cwd=scratch, text=True, capture_output=True, timeout=30)
            output = result.stdout + result.stderr
            summaries = re.findall(r"finished with (\d+) verified, (\d+) errors?\b", output)
            expected = ("1", "0") if proves else ("0", "1")
            assert result.returncode in (0, 1) and summaries == [expected], (procedure, result.returncode, output)
            print(f"{procedure}: {'verified' if proves else 'rejected'}")


if __name__ == "__main__":
    main()
