"""Check the five independent structure SAT jobs of the signed constructor fixture."""

import itertools
import json
import os
import re
import subprocess
import sys
from hashlib import sha256
from pathlib import Path
from unittest.mock import patch

from unified_cycle_e2e import scope
from unified_duplicates_e2e import session

MODELS = json.loads((Path(__file__).resolve().parents[3] / "reports/static-state-models.json").read_text())


def trace_queries(path):
    # Use a dedicated trace of this fixture only. Keep dynamic timeout,
    # transaction markers and request identifiers out of the assertion digest.
    writes = {}
    for line in Path(path).read_text().splitlines():
        if "produce-unsat-cores true" not in line and "(get-value (field_" not in line:
            continue
        match = re.search(r'write\(\d+, (".*"), \d+\)', line)
        if match:
            writes.setdefault(line.split()[0], []).append(json.loads(match[1]).split("(echo")[0])
    groups = []
    for commands in writes.values():
        groups.append(
            [
                (wire.split("\n", 4)[-1].split("\n(check-sat)")[0], request.strip())
                for wire, request in itertools.pairwise(commands)
                if "(declare-const field_" in wire and request.startswith("(get-value (field_")
            ]
        )
    expected = []
    for entry in MODELS:
        script = "\n".join(entry["assertions"]) + "\n"
        assert sha256(script.encode()).hexdigest() == entry["query_sha256"]
        expected.append((script, entry["read_model"]))
        witness = entry["row"]["witness"]
        if isinstance(witness, list):
            values = [int(member["value"]) for member in witness]
        else:
            values = [witness[side]["x"] for side in ("left", "right")]
        names = re.findall(r"field_\d+", entry["read_model"])
        # Perturb one coordinate to violate the rule without changing
        # the scalar domain. Both compositions must also enforce the child.
        wrong = list(values)
        if isinstance(witness, list):
            wrong[0] = values[-1] if len(values) == 2 else (-21 if values[0] == 0 else 6)
        else:
            wrong[0] = -21
        for model, verdict in [(values, "sat"), (wrong, "unsat")]:
            case = script
            for key, value in zip(names, model, strict=True):
                n = str(value) if value >= 0 else f"(- {-value})"
                case += f"(assert (= {key} {n}))\n"
            assert (
                subprocess.check_output(
                    ["z3", "-in"], input=case + "(check-sat)\n", text=True, timeout=5
                ).strip()
                == verdict
            )
    # Require complete ordered check groups, never a union of partial traces.
    assert groups.count(expected) >= 2


def check_models(report, hits):
    rows = report["state_compatibility_checks"] + report["state_composition_checks"]
    assert rows == [entry["row"] for entry in MODELS]
    assert report["reused_state_checks"] == hits
    assert all("certificate_evidence" not in row and "verification_run_reuse" not in row for row in rows)


def cache_controls(binary, state, store, owner):
    def verify(c, work, misses):
        response = c.call("verify_workspace", scope(work))
        stats = response["cache_stats"]
        assert response["report"]["ok"]
        check_models(response["report"]["report"], 5 - misses)
        assert stats["direct_z3_checks_started"] == misses, stats
        assert stats["boogie_batches_started"] == 0
        assert stats["verdicts"] == {"hits": 5 - misses, "misses": misses}
        assert stats["certificates"] == {"generated": 0, "replayed": 8}
        assert stats["verification_runs"]["package_rows"] == 8

    receipts = sorted(
        p for p in (state / "proof-cache").iterdir() if p.is_file() and b"witness" in p.read_bytes()
    )
    assert len(receipts) == 5
    a, b, c, *_ = receipts
    first, second = a.read_bytes(), b.read_bytes()
    a.write_bytes(second)
    b.write_bytes(first)
    c.write_bytes(c.read_bytes()[:-8])
    with session(binary, state, store) as client:
        work = client.call("open_workspace", {"package_name": owner})
        verify(client, work, 3)
        verify(client, work, 0)
    # Deliberately change the environment fingerprint of the local verifier.
    # The selected package stays intact. Its certificates still need rechecking.
    with (
        patch.dict(os.environ, {"LLMLANG_TEST_STATE_RECEIPT_SCOPE": "other"}),
        session(binary, state, store) as client,
    ):
        work = client.call("open_workspace", {"package_name": owner})
        verify(client, work, 5)
        verify(client, work, 0)


if __name__ == "__main__":
    trace_queries(sys.argv[1])
