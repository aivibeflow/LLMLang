"""Recompute ordinary record-result attribution and compare grounded query decisions."""

import argparse
import gzip
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import re
import subprocess


def digest(data):
    """Check exact data and query identities."""
    return sha256(data).hexdigest()


def role_map(observation):
    """Recover stored verification roles independently of backend row order."""
    result = {}
    for run in observation["runs"]:
        subject = run["subject"]
        assert subject["kind"] not in result
        subject_key = subject["obligation_hash"]
        fields = {key: value for key, value in subject.items() if key != "obligation_hash"}
        encoded = json.dumps(["llmlang-verification-obligation/v1", fields],
                             sort_keys=True, separators=(",", ":")).encode()
        assert digest(encoded) == subject_key
        result[subject["kind"]] = (run["status"], subject)
    return result


def replay_grounded(z3, query, raw, expected):
    """Ground a captured ordinary violation formula on distinguished byte values."""
    exact = raw / (query["sha256"] + ".smt2")
    captured = exact.read_bytes()
    assert digest(captured) == query["sha256"]
    normalized = re.sub(rb"(?m)^\(set-option :timeout [0-9]+\)$",
                        b"(set-option :timeout OBSERVED)", captured)
    assert digest(normalized) == query["normalized_sha256"]
    text = captured.decode()
    assert text.endswith("(check-sat)\n")
    corpus = list(product((0, 1, 254, 255), (0, 7, 8, 255)))
    controls = []
    for value, stamp in corpus:
        controls.extend(("(push)", f"(assert (= record_input_0 {value}))",
                         f"(assert (= record_input_1 {stamp}))", "(check-sat)", "(pop)"))
    program = text.removesuffix("(check-sat)\n") + "\n".join(controls) + "\n"
    response = subprocess.run([z3, "-in", "-smt2"], input=program, check=True,
                              capture_output=True, text=True, timeout=15)
    assert not response.stderr
    results = []
    for (value, stamp), reading in zip(corpus, response.stdout.splitlines(), strict=True):
        wanted = dict(advanced=1 + value, preserved=stamp)
        outcome = dict(advanced=1 + value, preserved=stamp if expected == "reference" else 7)
        assert reading == ("sat" if wanted != outcome else "unsat")
        results.append({"value": value, "stamp": stamp, "reference": wanted,
                        "observed_body_model": outcome, "solver_violation": reading})
    return {"rows": results, "sat": sum(item["solver_violation"] == "sat" for item in results),
            "unsat": sum(item["solver_violation"] == "unsat" for item in results)}


def audit(evidence, raw, z3):
    """Audit event roles, actual native bytes and detached queries through independent logic."""
    assert digest(z3.read_bytes()) == evidence["tools"]["z3"]
    rows = evidence["rows"]
    reference = rows["reference"]
    changed = rows["wrong_preserved"]
    public = rows["different_public"]
    assert reference["admission"] == "published"
    assert changed["admission"] == public["admission"] == "VerificationFailed"
    assert rows["omitted_field"]["admission"] == "ValidationFailed"
    assert reference["graph"]["implementation"] == public["graph"]["implementation"]
    assert reference["graph"]["structure"] == changed["graph"]["structure"] == public["graph"]["structure"]
    assert reference["graph"]["provider_rule"] == public["graph"]["provider_rule"]
    assert reference["graph"]["public_rule"] != public["graph"]["public_rule"]
    roles = {}
    for name, expected in (("reference", ("VERIFIED", "VERIFIED")),
                           ("wrong_preserved", ("REJECTED", "REJECTED")),
                           ("different_public", ("VERIFIED", "UNSUPPORTED"))):
        by_kind = role_map(rows[name]["verification"])
        body = by_kind["body_conformance"]
        refinement = by_kind["public_refinement"]
        assert (body[0], refinement[0]) == expected
        assert body[1]["caller_impl_hash"] == refinement[1]["caller_impl_hash"] == rows[name]["graph"]["implementation"]
        assert refinement[1]["public_contract_hash"] == rows[name]["graph"]["public_rule"]["contractHash"]
        assert body[1]["obligation_hash"] != refinement[1]["obligation_hash"]
        roles[name] = by_kind
    original = roles["reference"]["body_conformance"][1]
    public_changed = roles["different_public"]["body_conformance"][1]
    assert original["caller_impl_hash"] == public_changed["caller_impl_hash"]
    assert original["verification_context_hash"] != public_changed["verification_context_hash"]
    assert original["obligation_hash"] != public_changed["obligation_hash"]
    assert roles["reference"]["public_refinement"] != roles["different_public"]["public_refinement"]
    checks = changed["verification"]["record_result_checks"]
    for check in checks:
        args = check["arguments"]
        assert check["expected"] == {"advanced": args["value"] + 1, "preserved": args["stamp"]}
        assert check["result"] == {"advanced": args["value"] + 1, "preserved": 7}
        assert args["stamp"] != 7
    normalized = {}
    groundings = {}
    for case in ("reference", "wrong_preserved", "different_public"):
        wires = rows[case]["verification"]["wire"]
        assert len({(row["sha256"], row["verdict"]) for row in wires}) == 1
        query = wires[0]
        normalized[case] = query["normalized_sha256"]
        groundings[case] = replay_grounded(z3, query, raw, case if case == "wrong_preserved" else "reference")
    assert normalized["reference"] == normalized["different_public"] != normalized["wrong_preserved"]

    archived = (raw / "native-return.bin.gz").read_bytes()
    actual = gzip.decompress(archived)
    assert digest(archived) == reference["native"]["compressed_output_sha256"]
    assert digest(actual) == reference["native"]["output_sha256"]
    assert len(actual) == 3 * 256 ** 2
    restored = []
    for index in range(256 ** 2):
        value, stamp = divmod(index, 256)
        low, high, preserved = actual[3 * index:3 * index + 3]
        result = 256 * high + low
        assert result == value + 1 and preserved == stamp
        restored.append(result)
    return {"native": {"observations": len(restored), "advanced_extrema": [min(restored), max(restored)]},
            "roles": roles, "groundings": groundings}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for field in ("receipt", "raw", "z3"):
        parser.add_argument(field, type=Path)
    args = parser.parse_args()
    print(json.dumps(audit(json.loads(args.receipt.read_text()), args.raw, args.z3), indent=2, sort_keys=True))
