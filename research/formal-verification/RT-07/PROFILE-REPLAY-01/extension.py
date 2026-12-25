"""Check exact-layout source, history and all crossed proof controls."""
from collections import Counter
import gzip
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from audit import (BASE, BOOL, HERE, LIA, MANIFEST, PROFILE, PROOF, ROOT, checker, detached,
                   full, history, key, payload, sha256, solver)

PROOFS = {leaf: (HERE.parent / "NESTED-CONSTRUCTION-CERTIFICATES-01" /
                 ("leaf.alethe" if leaf else "enclosing.alethe")).read_bytes() for leaf in (False, True)}


def literal(leaf, value):
    n = "(- 1)" if value == -1 else str(value)
    return f"(assert (not ({'>=' if leaf else '<='} {n} 0)))\n"


def validate(layout, data):
    package = layout["history"]
    program = package["program"]
    tables = program["tables"]
    ids = layout["supply"]["ids"]
    fn = tables["functions"][ids["make"]]
    assert layout["dynamic"]["refusal"] == dict(code="ValidationFailed",
        message="exact field operations require an admitted state and cleanup model")
    signature = tables["function_signatures"][fn["function_signature_hash"]]
    assert signature["function_signature_content"] == '() -> {"type_hash":"' + ids["envelope_type"] + '"}'
    assert program["manifest"] == dict(language_version="2.5.9.1.1",
        language_component_registry_digest=PROFILE[1], dependencies={})
    subject = dict(name="exact_state", manifest=program["manifest"],
                   function=dict(canonicalBody=fn["canonical_body"], functionSignatureHash=fn["function_signature_hash"]))
    for kind in ("account", "envelope"):
        assert tables["structure_types"][ids[kind+"_type"]]["layout_hash"] == ids[kind+"_layout"]
        assert tables["structure_layouts"][ids[kind+"_layout"]]["struct_impl_hash"] == ids[kind]
    assert len(package["runs"]) == len({o["obligationHash"] for _, o in package["runs"]}) == 3
    assert set(package["cases"]) == {"exact", "truncate", "foreign"}
    assert set(layout) == {"fresh", "negative", "above", "supply", "dynamic", "history"}
    cases = {n: layout[n] for n in ("fresh", "negative", "above", "supply")}
    subjects = {}
    for name, case in (cases | package["cases"]).items():
        value = {"negative": -1, "above": 1}.get(name, 0)
        checked = name in ("supply", "exact")
        assert case["status"] == ("REJECTED" if value else "VERIFIED") and case["ok"] == (value == 0)
        if name in cases:
            assert case["gate"] == ("VerificationFailed" if value else "published")
            req, = [op for op in case["request"]["operations"] if op["op"] == "put_function"]
            body = req["canonical_body"].replace("record::exact_state::Account", "Record_"+ids["account_type"])
            body = body.replace("record::exact_state::Envelope", "Record_"+ids["envelope_type"])
            expected = ('{Record_'+ids["envelope_type"]+'{right:Record_'+ids["account_type"]+
                        '{balance:0i64,port:0x5678u16},left:Record_'+ids["account_type"]+
                        '{port:0x1234u16,balance:'+str(value)+'i64},}}')
            assert "".join(body.split()) == expected
            if not value:
                assert "".join(fn["canonical_body"].split()) == expected
        assert len(case["rows"]) == 3 and [r["component_path"] for r in case["rows"]] == [["left"], ["right"], []]
        wires = []
        assert len(case["checker"]) == (0 if name in ("fresh", "negative", "above") else 3)
        for i, row in enumerate(case["rows"]):
            leaf = i < 2
            kind = "account" if leaf else "envelope"
            wire = literal(leaf, 0 if i == 1 else value)
            if not checked:
                wires.append(wire)
            assert row["implementation_hash"] == case.get("ids", ids)["make"]
            for field, suffix in [("struct_impl_hash", ""), ("type_hash", "_type"), ("layout_hash", "_layout")]:
                assert row[field] == ids[kind+suffix] and row["root_"+field] == ids["envelope"+suffix]
            assert row["contract_hash"] == ids[kind+"_rules"]
            rule = tables["contract_rules"][row["contract_hash"]+":"+row["rule_hash"]]
            def field(path):
                return dict(op="field", role="self", state="current", path=path)
            assert rule["predicate"] == dict(op="binary", operator="ge" if leaf else "le",
                left=field(["balance"] if leaf else ["left","balance"]),
                right=dict(op="int", value=0) if leaf else field(["right","balance"]))
            assert rule["kind"] == "invariant" and rule["check_boundary"] == row["check_boundary"] == "operation_exit"
            assert row["state"] == [dict(balance=value, port=4660), dict(balance=0, port=22136),
                {"left.balance": value, "right.balance": 0, "left.port": 4660, "right.port": 22136}][i]
            assert row["certificate_query_digest"] == key(["llmlang-certificate-query/v1", LIA,
                                                           ["2.5.9.1.1", PROFILE[1]], full(wire)])
            failed = (i == 0 and value < 0) or (i == 2 and value > 0)
            assert row["status"] == ("REJECTED" if failed else "VERIFIED")
            assert row["solver_check"] is (not checked)
            if checked:
                cert = row["checked_certificate"]
                assert cert["format"] == LIA and payload(cert) == PROOFS[leaf]
                checker(dict(checker=[case["checker"][i]]), wire, cert, True)
                if name == "exact":
                    reuse = row["verification_run_reuse"]
                    (run, ob), = [(r,o) for r,o in package["runs"] if r["runId"] == reuse["run_id"]]
                    assert ob["structImplHash"] == ids[kind] and ob["callerImplHash"] == ids["make"]
                    assert run["status"] == "VERIFIED" and run["certificate"] == cert
                    assert reuse == dict(run_id=run["runId"], obligation_hash=ob["obligationHash"], source="package",
                                         certificate_rechecked=True, solver_check_avoided=True)
                    history(package, run, ob, row, False, subject)
                    subjects[str(row["component_path"])] = ob
            else:
                assert "verification_run_reuse" not in row and "checked_certificate" not in row
                if name in package["cases"]:
                    proof = PROOFS[leaf][:-8] if name == "truncate" else payload(data["stdlib"]["runs"][0][0]["certificate"])
                    assert case["checker"][i]["proof_sha256"] == sha256(proof).hexdigest()
                    assert case["checker"][i]["wire"] == full(wire) and case["checker"][i]["stdout"] == "invalid"
                    assert case["checker"][i]["exit"] == 1
        assert Counter(wires) == Counter(w for w in case["wires"] if w.startswith("(assert "))
    return subjects


def cross(data, folder):
    controls = {}
    for name, item in detached(data).items():
        if name in ("filter", "sort"):
            continue
        wire = item["wire"]
        if "key" in item:
            n = wire.count("declare-const")
            wrong = next(payload(r["certificate"]) for r, _ in data["stdlib"]["runs"]
                         if len(payload(r["certificate"])) != 64 + (1 << n))
            for mode, proof in [("short", item["key"].encode() + bytes((1 << n)-1)), ("foreign", wrong)]:
                request = dict(manifest=MANIFEST, wire=wire, payload=list(proof))
                reply = json.loads(subprocess.check_output([os.environ["REPLAY"]], input=json.dumps(request).encode(), timeout=30))
                assert not reply["valid"] and reply["key"] == item["key"]
                controls[name+"_"+mode] = dict(wire=wire, proof=proof.hex(), reply=reply)
        else:
            for mode, proof in [("short", PROOF[:-8]), ("foreign", PROOFS[True])]:
                controls[name+"_"+mode] = external(folder, wire, proof)
    for leaf, original in PROOFS.items():
        for omit in (False, True):
            query = "" if omit else literal(leaf, 0)
            assert solver(query) == ("sat" if omit else "unsat")
            for mode, proof in [("original", original), ("short", original[:-8]), ("foreign", PROOFS[not leaf])]:
                controls[f"leaf_{leaf}_omit_{omit}_{mode}"] = external(folder, full(query), proof,
                                                                     mode == "original" and not omit)
    return controls


def external(folder, wire, proof, valid=False):
    (folder / "query.smt2").write_text(wire)
    (folder / "proof.alethe").write_bytes(proof)
    result = subprocess.run([os.environ["CARCARA"], "check", "proof.alethe", "query.smt2"],
                            cwd=folder, capture_output=True, text=True, timeout=30)
    assert (result.returncode, result.stdout.strip()) == ((0, "valid") if valid else (1, "invalid")), result
    assert not valid or not result.stderr
    return dict(wire=wire, proof_sha256=sha256(proof).hexdigest(), stdout=result.stdout,
                stderr=result.stderr, exit=result.returncode)


def inventory():
    paths = ["draft/src", "draft/build/server/tests", "draft/build/server/Cargo.lock", "draft/packages"]
    subprocess.run(["git", "diff", "--exit-code", BASE, "--", *paths], cwd=ROOT, check=True)
    writers = {}
    for path in (ROOT / "draft/src").rglob("*.rs"):
        for number, line in enumerate(path.read_text().splitlines(), 1):
            if "VerificationCertificate::for_local_run(" in line:
                writers[path.name] = [number, line.strip()]
    assert set(writers) == {"verification_runs.rs", "boolean_certificates.rs", "proof_certificates.rs"}
    assert "example-proof/v1" in writers["verification_runs.rs"][1]
    shipped = {str(p.relative_to(ROOT)): [r["runId"] for r in json.loads(p.read_bytes()) if "certificate" in r]
               for p in (ROOT / "draft/packages").rglob("verification_runs.json")}
    assert [p for p, rows in shipped.items() if rows] == ["draft/packages/stdlib/verification_runs.json"]
    return dict(writers=writers, shipped=shipped)


if __name__ == "__main__":
    assert __debug__ and len(sys.argv) == 4
    data, first, second = [json.loads(gzip.decompress(Path(p).read_bytes())) for p in sys.argv[1:]]
    subjects = validate(first, data)
    assert validate(second, data) == subjects
    with tempfile.TemporaryDirectory() as directory:
        controls = cross(data, Path(directory))
    print(json.dumps(dict(inventory=inventory(), subjects=subjects, controls=controls), sort_keys=True, indent=2))
