"""Check the staged transport experiment and independently ground exact queries."""
from argparse import ArgumentParser
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess


def audit(receipt, z3):
    assert receipt["server_sha256"] == "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
    assert receipt["z3_sha256"] == "c28f5598836fe6312ed4b25a98525fb58e2800d4c4f8117a1daeb04e6327686c"
    assert sha256(z3.read_bytes()).hexdigest() == receipt["z3_sha256"]
    routes = receipt["routes"]
    status = {"A": "unsat", "wrong": "sat"}
    proof = {"A": "VERIFIED", "wrong": "REJECTED"}
    normal_wires = {}
    for key, row in routes.items():
        label, operation, arm = key.split("/")
        assert row["held_response"] == status[label]
        assert row["completed_before_release"] is False and row["id_bearing_diagnostic"] == -32601
        if arm == "plain":
            assert row["notice"] is None and row["ack_before_release"] is None
        else:
            notice = row["notice"]
            assert row["ack_before_release"] is False and notice["http_status"] == 202
            assert notice["message"]["method"] == "notifications/cancelled"
            assert notice["message"]["params"]["requestId"] == {"target": 700, "other": 701}[arm]
        assert row["final_status"]["status"] == proof[label]
        assert row["final_status"]["rows"] == [
            ["body_conformance", proof[label]], ["public_refinement", proof[label]],
        ]
        expect_publication = None if operation == "verify_workspace" else (
            "published" if label == "A" else "VerificationFailed"
        )
        assert (row["publication"] or {}).get("code") == expect_publication
        if expect_publication == "published":
            assert len({r[2] for r in row["publication"]["runs"]}) == 2
        else:
            assert row["followup"] == row["final_status"]
        checks = [event for event in row["ordinary_smt"] if "(check-sat)" in event["wire"]]
        assert len(checks) == 2
        for check in checks:
            assert check["response"] == [status[label]]
            assert check["wire"] == normal_wires.setdefault(label, check["wire"])
        assert row["ordinary_smt"] == routes[f"{label}/{operation}/plain"]["ordinary_smt"]
    assert len(routes) == 12
    grounded = {}
    for label, wire in normal_wires.items():
        source = "\n".join(wire)
        assert "(assert (and (<= 0 record_input_0) (<= record_input_0 255)))" in source
        tags = [int(n) for n in re.findall(r"\(define-fun record_(?:actual|expected)_1 \(\) Int (\d+)\)", source)]
        assert tags == ([1, 1] if label == "A" else [1, 2])
        assert "(define-fun record_actual_0 () Int record_input_0)" in source
        assert "(define-fun record_expected_0 () Int record_input_0)" in source
        source = source.split("(check-sat)", 1)[0]
        query = source + "".join(
            f"(push)\n(assert (= record_input_0 {sample}))\n(check-sat)\n(pop)\n"
            for sample in range(256)
        )
        actual = subprocess.check_output([z3, "-in", "-smt2"], input=query, text=True, timeout=15).splitlines()
        expected = ["sat" if (sample, tags[0]) != (sample, tags[1]) else "unsat" for sample in range(256)]
        assert actual == expected
        grounded[label] = {"sat": actual.count("sat"), "unsat": actual.count("unsat")}
    observed = list(routes.values())
    publications = [(row["publication"] or {}).get("code") for row in observed]
    return {
        "live_first_results": len(observed),
        "actual_checks": sum("(check-sat)" in event["wire"] for row in observed for event in row["ordinary_smt"]),
        "acknowledged_notices": sum(row["notice"] is not None for row in observed),
        "acknowledged_before_release": sum(row["ack_before_release"] is True for row in observed),
        "requests_ended_before_release": sum(row["completed_before_release"] is True for row in observed),
        "published": publications.count("published"),
        "refused_commits": publications.count("VerificationFailed"),
        "verify_requests": publications.count(None), "grounded": grounded,
    }


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("first", type=Path)
    parser.add_argument("second", type=Path)
    parser.add_argument("z3", type=Path)
    args = parser.parse_args()
    first, second = [p.read_bytes() for p in (args.first, args.second)]
    assert first == second
    print(json.dumps(audit(json.loads(first), args.z3), sort_keys=True, indent=2))
