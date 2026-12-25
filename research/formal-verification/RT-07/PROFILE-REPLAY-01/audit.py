"""Independent source and evidence checks, with actual detached checker calls."""
import base64
from copy import deepcopy
import gzip
from hashlib import sha256
import itertools
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
STD = ROOT / "draft/packages/stdlib"
BASE = "fc466d203ee400e5f3d482fa11819860e5d53777"
BOOL = "llmlang-bool-enumeration/v1"
LIA = "alethe/carcara-qf-lia-v1"
PROOF = (HERE / "bounds.alethe").read_bytes()
MANIFEST = json.loads((STD / "manifest.json").read_bytes())
PROFILE = [MANIFEST[k] for k in ("language_version", "language_component_registry_digest")]
FIRST = """(declare-const yielded Bool)
        (assert (or (and yielded (not yielded)) (and (not yielded) (not (not yielded)))))"""
ZIP = """(declare-const left_yields Bool)
         (declare-const right_yields Bool)
         (assert (or (not true)
                     (not (= left_yields left_yields))
                     (and left_yields right_yields (not true))))"""


def key(value):
    return sha256(json.dumps(value, separators=(",", ":")).encode()).hexdigest()


def table(name):
    return json.loads((STD / (name + ".json")).read_bytes())


def payload(cert):
    return base64.b64decode(cert["payload"], validate=True)


def state_wire(types):
    lines = []
    for i, kind in enumerate(types):
        lo, hi = {"U8": ("0", 255), "I8": ("(- 128)", 127)}[kind]
        lines += [f"(declare-const arg_{i} Int)", f"(assert (>= arg_{i} {lo}))", f"(assert (<= arg_{i} {hi}))"]
    lines.append("(assert (not (and (>= arg_0 0) (<= arg_1 127))))")
    return "\n".join(lines) + "\n"


def full(wire):
    return "(set-logic QF_LIA)\n" + wire + "(check-sat)\n(exit)\n"


def checker(case, wire, cert, valid):
    call, = case["checker"]
    assert call == dict(exit=0 if valid else 1, stdout="valid" if valid else "invalid",
                        proof_sha256=sha256(payload(cert)).hexdigest(), proof_base64=cert["payload"], wire=full(wire))


def source(name, case):
    s = case["source"]
    ids, fn, sig, struct = s["ids"], s["function"], s["signature"], s["structure"]
    rule, = s["rules"]
    inputs = json.loads((HERE / "inputs.json").read_bytes())
    types = inputs["domains"].get(name, ["U8", "I8"])
    assert fn["implHash"] == ids["make"] and fn["functionSignatureHash"] == sig["functionSignatureHash"]
    assert sig["functionSignatureContent"] == f'(floor: {types[0]}, peak: {types[1]}) -> {{"struct_impl_hash":"{ids["entry"]}"}}'
    assert struct["structImplHash"] == ids["entry"]
    assert struct["contractHash"] == rule["contractHash"] == s["contract"]["contractHash"] == ids["rules"]
    assert rule["checkBoundary"] == "operation_exit" and rule["kind"] == "invariant"
    role, = s["contract"]["stateSignature"]["roles"]
    assert role["name"] == "self"
    expr = rule["predicate"]["state"]["binary"]
    assert expr["operator"] == "and"
    for i, (side, field, op, literal) in enumerate([("left", "low", "ge", "0"), ("right", "high", "le", "127")]):
        assert struct["canonicalDeclaration"]["fields"][i] == dict(name=field, kind=dict(scalar=types[i]))
        assert role["shape"]["view"]["fields"][i] == dict(path=[field], kind=dict(scalar=types[i]))
        assert expr[side]["binary"] == dict(operator=op, left=dict(field=dict(role="self", state="current", path=[field])),
                                            right=dict(integer=literal))
    request, = [op for op in s["request"]["operations"] if op["op"] == "put_function"]
    assert request["canonical_body"] == inputs.get(name, inputs)["canonicalBody"]
    assert request["canonical_body"].replace("record::paired_bounds::Entry", "Record_" + ids["entry"]).replace(" ", "") == fn["canonicalBody"].replace(" ", "")
    assert [s["manifest"][k] for k in ("language_version", "language_component_registry_digest")] == PROFILE
    wire = state_wire(types)
    if name == "computed":
        assert not case["rows"] and not case["ok"] and case["status"] == "UNSUPPORTED"
        assert case["gate"] == "VerificationFailed" and not case["checker"] and wire not in case["wires"]
        return None
    row, = case["rows"]
    assert (row["implementation_hash"], row["struct_impl_hash"], row["contract_hash"], row["rule_hash"]) == (
        ids["make"], ids["entry"], ids["rules"], rule["ruleHash"])
    assert row["certificate_query_digest"] == key(["llmlang-certificate-query/v1", LIA, PROFILE, full(wire)])
    ranges = [range(256) if t == "U8" else range(-128, 128) for t in types]
    violations = sum(a < 0 or b > 127 for a, b in itertools.product(*ranges))
    assert case["ok"] == (violations == 0)
    assert case["gate"] == ("VerificationFailed" if violations else "published")
    assert case["status"] == row["status"] == ("REJECTED" if violations else "VERIFIED")
    if violations:
        a, b = row["arguments"]["floor"], row["arguments"]["peak"]
        assert a in ranges[0] and b in ranges[1] and row["state"] == dict(low=a, high=b)
        assert a < 0 or b > 127
    if name == "publish":
        assert not row["solver_check"] and wire not in case["wires"]
        assert payload(row["checked_certificate"]) == PROOF
        checker(case, wire, row["checked_certificate"], True)
    else:
        assert row["solver_check"] and case["wires"].count(wire) == 1 and not case["checker"]
        assert "checked_certificate" not in row
    return violations


def standard(ob, row):
    fn, = [f for f in table("functions") if f["implHash"] == ob["callerImplHash"]]
    sig, = [s for s in table("function_signatures") if s["functionSignatureHash"] == fn["functionSignatureHash"]]
    rule, = [r for r in table("contract_rules") if r["contractHash"] == fn["providedContractHash"]]
    assert rule["kind"] == "ensures" and rule["ruleHash"] == row["rule_hash"]
    assert rule["contractHash"] == row["contract_hash"] and row["predicate"] == rule["predicate"]["expression"]
    wire, fixture, signature = {
        "first_iterator_event(value)": (FIRST, "FIRST-EVENT", "<T>(value: MutIterator<T>) -> Option<T>"),
        "pairs_in_order(left, right)": (ZIP, "ZIP-BOOLEAN", "<T, U>(left: Iterator<T>, right: IntoIterator<U>) -> Iterator<Pair<T,U>>")
    }[row["predicate"]]
    assert sig["functionSignatureContent"] == signature
    assert fn["canonicalBody"] == json.loads((HERE.parent / (fixture + "-CERTIFICATE-01/bodies.json")).read_bytes())["reference"]["canonicalBody"]
    assert ob["kind"] == "body_conformance"
    return wire


def validate(data):
    assert data["base"] == BASE and set(data["sources"]) == {"reference", "negative_floor", "large_peak", "computed", "publish"}
    for var in ("CARCARA", "Z3", "SERVER"):
        path = Path(os.environ[var]).resolve()
        assert sha256(path.read_bytes()).hexdigest() == data["tools"][path.name]
    assert data["tools"]["carcara"] == "37fa4204911ea77c9a450fd4585cf9c434fc479b4b7cb572fae496102e6c9773"
    state = data["sources"]["publish"]["rows"][0]
    assert data["sources"]["reference"]["source"]["ids"] == data["sources"]["publish"]["source"]["ids"]
    for name in ("state", "stdlib"):
        std = name == "stdlib"
        runs, cases = data[name]["runs"], data[name]["cases"]
        assert set(cases) == {"exact", "foreign", "truncate"}
        assert len(runs) == (2 if std else 1)
        if std:
            obligations = {o["obligationHash"]: o for o in table("verification_obligations")}
            assert runs == [[r, obligations[r["obligationHash"]]] for r in table("verification_runs") if "certificate" in r]
        for i, (run, ob) in enumerate(runs):
            cert = run["certificate"]
            assert run["obligationHash"] == ob["obligationHash"] and run["status"] == "VERIFIED"
            assert cert["format"] == (BOOL if std else LIA)
            if not std:
                assert ob["kind"] == "structure_contract_check" and ob["structImplHash"] == state["struct_impl_hash"]
                assert ob["callerImplHash"] == state["implementation_hash"] and cert == state["checked_certificate"]
            for change, case in cases.items():
                exact = change == "exact"
                assert case["ok"] and case["status"] == ("PARTIALLY_VERIFIED" if std else "VERIFIED")
                row, = [r for r in case["rows"] if r["implementation_hash"] == ob["callerImplHash"]
                        and r["kind"] == ("body_conformance" if std else "structure_construction")]
                assert row["status"] == "VERIFIED" and row["solver_check"] is (not exact)
                if std:
                    wire = standard(ob, row)
                    digest = key([BOOL, *PROFILE, wire])
                    assert row["history_query_digest"] == digest and not case["checker"]
                    assert payload(cert) == digest.encode() + bytes(2 if wire == FIRST else 4)
                else:
                    wire = state_wire(["U8", "I8"])
                    for field in ("certificate_query_digest", "struct_impl_hash", "contract_hash", "rule_hash"):
                        assert row[field] == state[field]
                    checker(case, wire, cert if exact else case["supplied"][i], exact)
                assert case["wires"].count(wire) == int(not exact)
                if exact:
                    assert row["checked_certificate"] == cert
                    assert row["verification_run_reuse"] == dict(source="package", run_id=run["runId"],
                        obligation_hash=ob["obligationHash"], certificate_rechecked=True, solver_check_avoided=True)
                else:
                    assert "verification_run_reuse" not in row
                    other = runs[1-i][0] if std else data["stdlib"]["runs"][0][0]
                    supplied = case["supplied"][i]
                    assert supplied["format"] == cert["format"]
                    assert payload(supplied) == (payload(other["certificate"]) if change == "foreign"
                                                 else payload(cert)[:-1 if std else -8])
                    if not std:
                        assert "checked_certificate" not in row
    return {n: source(n, c) for n, c in data["sources"].items()}
