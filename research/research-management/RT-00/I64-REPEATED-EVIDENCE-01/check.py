"""Verify the role of a byte-identical query pair in the pinned research inventory."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "4e658923111fc972e5b13e5dcd4526e349567209"
FIXTURE = "research/formal-verification/RT-33/I64-PUBLIC-REFINEMENT-01"
CASES = {"wider_input": {"body": (1, 0), "refinement": (1, 0)},
         "wrong_body": {"body": (0, 1), "refinement": (1, 0)}}
SUMMARY = re.compile(r"^Boogie program verifier finished with (\d+) verified, (\d+) errors?$", re.MULTILINE)


def frozen(path):
    """Extract the exact published research file at the inventory checkpoint."""
    return subprocess.check_output(["git", "-C", ROOT, "show", f"{PIN}:{FIXTURE}/{path}"])


def hash_bytes(content):
    """Identify a complete file used in the replay."""
    return sha256(content).hexdigest()


def run(command):
    """Capture complete verifier output while preserving its own exit disposition."""
    return subprocess.run(command, text=True, capture_output=True, timeout=60)


def main():
    """Replay the shared query and check the separate body and compatibility procedures."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("boogie", "z3"):
        parser.add_argument(name, type=lambda path: Path(path).resolve(strict=True))
    tools = parser.parse_args()
    archived = frozen("evidence.json")
    prior = json.loads(archived)
    tool_ids = {name: hash_bytes(path.read_bytes()) for name, path in vars(tools).items()}
    assert all(prior["tools_sha256"][name] == value for name, value in tool_ids.items())
    outputs = {}
    smt, repeated = (frozen(f"generated/{name}.smt2") for name in CASES)
    assert smt == repeated
    with TemporaryDirectory(prefix="llmlang-i64-duplicate-") as folder:
        root = Path(folder)
        query = root / "shared.smt2"
        query.write_bytes(smt)
        solved = run([tools.z3, "-smt2", query])
        assert solved.returncode == 0 and not solved.stderr
        lines = solved.stdout.splitlines()
        verdicts = dict(zip(lines[::2], lines[1::2], strict=True))
        assert len(lines) == 2 * len(verdicts) and len(verdicts) == 13
        assert {verdict for verdict in verdicts.values()} == {"sat", "unsat"}
        for name, wanted in CASES.items():
            observation = prior["observations"][name]
            assert verdicts == observation["z3_checks"] and hash_bytes(smt) == observation["smt2_sha256"]
            path = root / f"{name}.bpl"
            body = frozen(f"generated/{name}.bpl")
            assert hash_bytes(body) == observation["boogie_sha256"]
            path.write_bytes(body)
            roles = {}
            for role, expected in wanted.items():
                procedure = f"{role}_{observation['binding_alias']}"
                result = run([tools.boogie, f"/proc:{procedure}", f"/proverOpt:PROVER_PATH={tools.z3}", path])
                tally, = SUMMARY.findall(result.stdout)
                assert not result.stderr and tuple(map(int, tally)) == expected, (name, role, result.stdout)
                postcondition_failure = "Error: a postcondition could not be proved" in result.stdout
                assert postcondition_failure == bool(expected[1])
                roles[role] = {"procedure": procedure, "verified": expected[0], "errors": expected[1],
                               "postcondition_failure": postcondition_failure, "exit": result.returncode}
            outputs[name] = {"boogie_sha256": hash_bytes(body), "roles": roles}
    assert len({entry["boogie_sha256"] for entry in outputs.values()}) == 2
    print(json.dumps({"pin": PIN, "prior_receipt_sha256": hash_bytes(archived), "tools_sha256": tool_ids,
                      "shared_smt2_sha256": hash_bytes(smt), "z3_checks": verdicts, "cases": outputs},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
