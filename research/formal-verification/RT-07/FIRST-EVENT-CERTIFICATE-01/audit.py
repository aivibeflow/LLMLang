"""Independently check exact Boolean first-event evidence and active format inventory."""

import argparse
from base64 import b64decode
from hashlib import sha256
import json
from pathlib import Path
import re
import runpy
import subprocess

HERE = Path(__file__).resolve().parent
BASE = json.loads((HERE / "protocol.json").read_bytes())["baseline"]
FORMAT = "llmlang-bool-enumeration/v1"
PRIOR = "research/formal-verification/RT-33/SMT-FIRST-BYTE-COMBINATION-01/audit.py"
IDENTITY = {"reference": "return", "rename": "return", "drop": "drop", "continue": "continue"}
FORMATS = {FORMAT, "alethe/carcara-qf-lia-v1"}


def query_key(semantics, wire):
    return sha256(json.dumps([FORMAT, *semantics, wire], separators=(",", ":")).encode()).hexdigest().encode()


def domain(reader, wire):
    forms = reader["parse"](wire)
    assert forms[0] == ["declare-const", "yielded", "Bool"]
    for form in forms[1:]:
        assert form[0] == "assert" and len(form) == 2
    return [form[1] for form in forms[1:]]


def table(reader, wire):
    assertions = domain(reader, wire)
    return [[reader["boolean"](reader["interpret"](form, {"yielded": value})) for form in assertions]
            for value in (False, True)]


def detached(reader, coordinates, wire, payload):
    """Classify exact query identity, complete payload shape and each assertion witness."""
    try:
        valuations = table(reader, wire)
    except (AssertionError, ValueError, KeyError):
        return "unsupported_wire"
    if not valuations[0]:
        return "missing_assertion"
    if len(payload) != 66:
        return "incomplete_payload"
    if payload[:64] != query_key(coordinates, wire):
        return "wrong_query_identity"
    for row, index in zip(valuations, payload[64:], strict=True):
        if index >= len(row):
            return "bad_assertion_index"
        if row[index]:
            return "true_selected_assertion"
    return "checked"


def source_trace(body, yielded):
    """Undertake only the tiny source grammar actually admitted in the ordinary lanes."""
    block = re.fullmatch(r"\{\s*for (\w+) in value \{\s*(.*?)\s*\}\s*None\s*\}", body)
    assert block, body
    local, statement = block.groups()
    if statement == f"return Some({local});":
        event = "return"
    else:
        event = {"return None;": "drop", "continue;": "continue"}[statement]
    pulls, item = (1, None) if not yielded else {"return": (1, "first"), "drop": (1, None),
                                                  "continue": (2, "unresolved")}[event]
    return {"yielded": yielded, "pulls_until_observed": pulls, "event": event, "item": item,
            "violation": (pulls, item) != (1, "first" if yielded else None)}


def solver(z3, wire):
    result = subprocess.run([z3, "-in", "-smt2"], input=wire + "\n(check-sat)\n(exit)\n", text=True,
                            capture_output=True, timeout=10)
    return {"exit": result.returncode, "stdout": result.stdout, "stderr": result.stderr}


def controls(reader, z3, semantics, wire, payload):
    """Remove required branch premises one at a time without sending altered inputs to Toolchain."""
    yielded = "(and yielded (not yielded))"
    finished = "(and (not yielded) (not (not yielded)))"
    assert wire.count(yielded) == wire.count(finished) == 1
    cases = {
        "withhold_yield_guard": (wire.replace(yielded, "(and true (not yielded))"), "sat", "true_selected_assertion"),
        "withhold_none_guard": (wire.replace(finished, "(and true (not (not yielded)))"), "sat", "true_selected_assertion"),
        "omit_whole_assertion": (wire.split("(assert", 1)[0], "sat", "missing_assertion"),
        "wrong_sort": (wire.replace("yielded Bool", "yielded Int"), "error", "unsupported_wire"),
        "wrong_polarity": (wire.replace("(assert ", "(assert (not ", 1) + ")", "sat", "true_selected_assertion"),
    }
    observed = {}
    for label, (changed, expected, disposition) in cases.items():
        actual = solver(z3, changed)
        unchanged_receipt = detached(reader, semantics, changed, payload)
        rebound = query_key(semantics, changed) + payload[64:]
        assert detached(reader, semantics, changed, rebound) == disposition
        if expected == "sat":
            assert actual["exit"] == 0 and actual["stdout"].strip() == "sat" and not actual["stderr"]
        else:
            assert actual["exit"] != 0 and "error" in (actual["stdout"] + actual["stderr"]), actual
        if label in ("withhold_yield_guard", "withhold_none_guard", "wrong_polarity"):
            assert unchanged_receipt == "wrong_query_identity"
        observed[label] = {"wire": changed, "recorded_prefix_retained": unchanged_receipt,
                           "current_digest_same_witness_bytes": disposition, "z3": actual}
    assert table(reader, cases["withhold_yield_guard"][0]) == [[True], [False]]
    assert table(reader, cases["withhold_none_guard"][0]) == [[False], [True]]
    malformed = {"truncated": (payload[:-1], "incomplete_payload"),
                 "out_of_range_index": (payload[:-1] + b"\xff", "bad_assertion_index"),
                 "wrong_prefix": (b"0" * 64 + payload[64:], "wrong_query_identity")}
    for label, (bad, disposition) in malformed.items():
        assert detached(reader, semantics, wire, bad) == disposition
        observed[label] = {"candidate_hex": bad.hex(), "disposition": disposition}
    return observed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "seed37", "seed91", "z3"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    previous = args.checkout / PRIOR
    frozen = subprocess.check_output(["git", "-C", args.checkout, "show", f"{BASE}:{PRIOR}"])
    assert frozen == previous.read_bytes()
    reader = runpy.run_path(str(previous))
    runs = [json.loads(path.read_bytes()) for path in (args.seed37, args.seed91)]
    native_agreement = {}
    for label, modes in runs[0]["native"].items():
        native_agreement[label] = {}
        for mode, result in modes.items():
            other = runs[1]["native"][label][mode]
            native_agreement[label][mode] = {field: result.pop(field) == other.pop(field)
                                             for field in ("archive_sha256", "observer_sha256")}
    first, second = runs
    assert first == second
    assert sha256(args.z3.read_bytes()).hexdigest() == first["tools"]["z3"]
    mapping = json.loads((HERE / "profiles.json").read_bytes())
    assert mapping["baseline"] == first["baseline"]
    assert {row["format"] for row in mapping["maintained"]} == FORMATS
    for row in mapping["maintained"]:
        for field in ("encoder", "replay", "transport"):
            assert row[field] in first["source_hashes"]
    model = {}
    for name, profile in first["ordinary"].items():
        wire = profile["wire"]
        if name == "unsupported":
            assert wire is None and profile["report_status"] == "UNSUPPORTED" and profile["gate"] == "VerificationFailed"
            continue
        observed = [source_trace(profile["body"], yielded) for yielded in (False, True)]
        assert all(row["event"] == IDENTITY[name] for row in observed)
        assert [row["violation"] for row in observed] == [all(row) for row in table(reader, wire)]
        sat = solver(args.z3, wire)
        wanted = "sat" if name in ("drop", "continue") else "unsat"
        assert sat["exit"] == 0 and not sat["stderr"] and sat["stdout"].strip() == wanted
        model[name] = {"rows": observed, "z3": wanted}
    reference = first["ordinary"]["reference"]
    evidence = first["cold"]["reference"]["certificate"]
    payload = b64decode(evidence["payload"], validate=True)
    assert first["cold"]["rename"]["certificate"] == evidence and len(payload) == 66
    assert detached(reader, reference["semantics"], reference["wire"], payload) == "checked"
    assert first["cold"]["rename"]["scope"]["obligationHash"] != first["cold"]["reference"]["scope"]["obligationHash"]
    print(json.dumps({"profiles": mapping, "native_artifact_matches_within_mode": native_agreement,
                      "ordinary_finite_model": model, "certificate_bytes": len(payload), "payload_hex": payload.hex(),
                      "independent_controls": controls(reader, args.z3, reference["semantics"], reference["wire"], payload)},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
