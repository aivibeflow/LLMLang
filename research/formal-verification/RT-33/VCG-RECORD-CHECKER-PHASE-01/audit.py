"""Bind captured ordinary queries to source and proof and recompute phase summaries."""

import base64
from hashlib import sha256
import gzip
import json
from pathlib import Path
import re
import statistics
import subprocess
import sys
from tempfile import TemporaryDirectory
import tomllib

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_bytes())
FIX = json.loads((HERE / "fixture.json").read_bytes())
FMT = "alethe/carcara-qf-lia-v1"


def digest(value):
    return sha256(value).hexdigest()


def read(path):
    raw = Path(path).read_bytes()
    return json.loads(gzip.decompress(raw) if raw.startswith(b"\x1f\x8b") else raw)


def roots():
    components = tomllib.loads((HERE.parents[3] / "language-components.toml").read_text())["components"]
    data = b"LLMLANG\0language-component-registry\0" + b"".join(
        len(name.encode()).to_bytes(4, "big") + name.encode() for name in components)
    return digest(data)


def proof_key(wire):
    key = ["llmlang-certificate-query/v1", FMT, [FIX["languageVersion"], roots()], wire]
    return digest(json.dumps(key, separators=(",", ":")).encode())


def queries(phase):
    result = []
    for stream in phase["z3_streams"]:
        for chunk in stream.split("(reset)\n")[1:]:
            prefix, response = chunk.split("\n(check-sat)\n", 1)
            assert response.startswith('(echo "llmlang-response-end")\n')
            formula = re.sub(r"^\(set-option :[^\n]*\)\n", "", prefix, flags=re.M)
            result.append((formula, len(prefix.encode()), len(chunk.encode())))
    return result


def report(phase):
    source = phase["reply"]["report"]["report"]
    construction, = source["state_construction_checks"]
    compatibility, = source["state_compatibility_checks"]
    return source, construction, compatibility


def source(row, arm):
    ids = row["identities"]
    stored = row["source"]
    function = stored["functions"][ids[FIX["function"]]]
    canonical = re.sub(r"\s+", "", function["canonicalBody"])
    assert canonical == "{Record_" + ids["tray"] + "{items:items,reserved:0u8}}"
    declared = stored["structures"][ids["tray"]]["canonicalDeclaration"]
    fields = [{"name": field["name"], "type": field["kind"]["scalar"]} for field in declared["fields"]]
    assert fields == FIX["fields"]
    request, = [op for op in row["authored"]["operations"] if op["op"] == "put_function"]
    assert request["canonical_body"] == FIX["canonicalBody"] and request["signature"] == FIX["signature"]
    rule, = stored["contract_rules"].values()
    assert rule["contractHash"] == ids["rules"] and rule["checkBoundary"] == FIX[arm]["boundary"]
    tree = rule["predicate"]["state"]["binary"]
    for side, name in (("left", "items"), ("right", "reserved")):
        assert tree[side] == {"field": {"path": [name], "role": "self", "state": "current"}}
    assert tree["operator"] == FIX[arm]["operator"]
    return ids, rule["ruleHash"]


def local_formula(arm):
    operator = ">=" if arm == "positive" else ">"
    return ("(declare-const arg_0 Int)\n(assert (>= arg_0 0))\n(assert (<= arg_0 255))\n"
            f"(assert (not ({operator} arg_0 0)))\n")


def observed_lane(row, arm):
    ids, rule = source(row, arm)
    cold, warm = row["cold"], row["warm"]
    assert cold["request"] == warm["request"]
    assert row["cold_obligations"] == row["warm_obligations"]
    identity, = row["cold_obligations"]
    obligation = row["cold_obligations"][identity]
    assert obligation["obligationHash"] == identity and obligation["callerImplHash"] == ids[FIX["function"]]
    assert obligation["structImplHash"] == ids["tray"] and obligation["kind"] == "structure_contract_check"
    expected = FIX[arm]["status"]
    valid = arm == "positive"
    operator = ">=" if valid else ">"
    failures = [n for n in range(256) if not (n >= 0 if valid else n > 0)]
    assert failures == ([] if valid else [0])
    cold_queries, warm_queries = queries(cold), queries(warm)
    assert len(cold_queries) == 2 and len(warm_queries) == (0 if valid else 1)
    compatibility, formula = (item[0] for item in cold_queries)
    assert compatibility == (
        "(declare-const field_0 Int)\n(assert (>= field_0 0))\n(assert (<= field_0 255))\n"
        "(declare-const field_1 Int)\n(assert (>= field_1 0))\n(assert (<= field_1 255))\n"
        f"(assert (! ({operator} field_0 field_1) :named rule_0))\n")
    assert formula == local_formula(arm)
    if not valid:
        assert warm_queries[0][0] == formula
    wire = "(set-logic QF_LIA)\n" + formula + "(check-sat)\n(exit)\n"
    key = proof_key(wire)
    payload = None
    for i, phase in enumerate((cold, warm)):
        results, construction, compatible = report(phase)
        assert results["status"] == construction["status"] == expected
        assert compatible["status"] == "VERIFIED" and compatible["rule_hashes"] == [rule]
        assert results["reused_state_checks"] == i
        assert construction["certificate_query_digest"] == key
        assert construction["rule_hash"] == rule and construction["implementation_hash"] == ids[FIX["function"]]
        assert construction["contract_hash"] == ids["rules"] and construction["struct_impl_hash"] == ids["tray"]
        assert construction["solver_check"] is (not i or not valid)
        assert phase["reply"]["cache_stats"]["direct_z3_checks_started"] == len(queries(phase))
        if valid:
            children = phase["children"]
            assert [child["tool"] for child in children] == (["cvc5", "carcara"] if i == 0 else ["carcara"])
            assert children[-1]["args"] == ["check", "proof.alethe", "query.smt2"]
            assert all(child["inputs"]["query.smt2"] == wire and child["exit"] == 0 and not child["stderr"]
                       for child in children)
            assert children[-1]["stdout"] == "valid\n"
            certificate = construction["checked_certificate"]
            assert certificate["format"] == FMT
            current = base64.b64decode(certificate["payload"], validate=True).decode()
            assert children[-1]["inputs"]["proof.alethe"] == current
            expected_source = "replayed" if i else "generated"
            assert construction["certificate_evidence"]["source"] == expected_source
            if i == 0:
                assert children[0]["stdout"] == "unsat\n(\n" + current + ")\n"
                payload = current
            else:
                assert current == payload
                hit = construction["verification_run_reuse"]
                assert hit["source"] == "local" and hit["obligation_hash"] == identity
                assert hit["certificate_rechecked"] and hit["solver_check_avoided"]
        else:
            assert not phase["children"] and "checked_certificate" not in construction
            assert construction["arguments"] == {"items": failures[0]}
            assert construction["state"] == {"items": failures[0], "reserved": 0}
    receipt = row["commit"]
    assert receipt["error"] == (not valid)
    if valid:
        proof_runs = [(run, item) for run, item in receipt["published_runs"] if item["obligationHash"] == identity]
        assert proof_runs and all(run["status"] == "VERIFIED" and run["certificate"]["format"] == FMT and
                                  base64.b64decode(run["certificate"]["payload"]).decode() == payload
                                  for run, _ in proof_runs)
    else:
        assert receipt["reply"]["code"] == "VerificationFailed" and not receipt["published_runs"]
    return {"query": wire, "proof": payload, "semantic_key": key, "obligation": identity,
            "construction_bytes": len(formula.encode()), "compatibility_bytes": len(compatibility.encode()),
            "transport_prefix_bytes": [item[1] for item in cold_queries],
            "transport_frame_bytes": [item[2] for item in cold_queries], "failures": failures}


def direct_check(checker, proof, query, root):
    (root / "proof.alethe").write_text(proof)
    (root / "query.smt2").write_text(query)
    result = subprocess.run([checker, "check", "proof.alethe", "query.smt2"], cwd=root, timeout=10,
                            capture_output=True, text=True)
    return {"exit": result.returncode, "stdout": result.stdout, "stderr": result.stderr}


def qualify(raw, checker):
    assert raw["qualification_only"] and len(raw["pairs"]) == 1
    assert digest(Path(checker).read_bytes()) == PLAN["tools"]["carcara"]
    pair, = raw["pairs"]
    positive, negative = (observed_lane(pair[arm], arm) for arm in ("positive", "negative"))
    assert positive["semantic_key"] != negative["semantic_key"]
    with TemporaryDirectory() as directory:
        root = Path(directory)
        exact = direct_check(checker, positive["proof"], positive["query"], root)
        changed = direct_check(checker, positive["proof"], negative["query"], root)
    return {"accepted": exact, "changed": changed,
            "exact_valid": exact == {"exit": 0, "stdout": "valid\n", "stderr": ""},
            "changed_refused": changed["exit"] != 0 or changed["stdout"] != "valid\n",
            "positive": positive, "negative": negative}


def series(rows):
    return {"n": len(rows), "min": min(rows), "median": statistics.median(rows), "max": max(rows)} if rows else None


def summarize(data, qualification, checker):
    verified = qualify(qualification, checker)
    assert verified["exact_valid"] and verified["changed_refused"]
    assert data["qualification"] == verified and data["registration"] == qualification["registration"]
    assert len(data["pairs"]) == 6
    for name in ("baseline", "tools", "protocolSha256", "fixtureSha256", "captureSha256", "observerSha256"):
        assert data[name] == qualification[name]
    summary = {"qualification": verified, "cpu": data["cpu"], "arms": {}}
    metrics = ("outer_ns", "generation_ns", "z3_rpc_ns", "cvc5_export_ns", "carcara_check_ns",
               "daemon_hwm_kib", "z3_hwm_kib", "cvc5_peak_kib", "carcara_peak_kib")
    for arm in ("positive", "negative"):
        rows = {phase: {key: [] for key in metrics} for phase in ("cold", "warm")}
        for pair in data["pairs"]:
            assert pair["index"] in range(6)
            expected_order = ["positive", "negative"] if pair["index"] % 2 == 0 else ["negative", "positive"]
            assert pair["order"] == expected_order
            item = pair[arm]
            audited = observed_lane(item, arm)
            assert audited == verified[arm]
            for label in ("cold", "warm"):
                phase = item[label]
                acc = rows[label]
                acc["outer_ns"].append(phase["elapsed_ns"])
                generation = [event["elapsed_ns"] for event in phase["spans"]
                              if (event["category"], event["step"]) == ("generator", "workspace obligations")]
                z3 = [event["elapsed_ns"] for event in phase["spans"]
                      if (event["category"], event["step"]) == ("solver", "Z3")]
                assert len(generation) == (1 if label == "cold" else 0)
                assert len(z3) == len(queries(phase))
                if generation:
                    acc["generation_ns"].append(sum(generation))
                if z3:
                    acc["z3_rpc_ns"].append(sum(z3))
                for child in phase["children"]:
                    if child["tool"] == "cvc5":
                        acc["cvc5_export_ns"].append(child["elapsed_ns"])
                        acc["cvc5_peak_kib"].append(child["peak_rss_kib"])
                    else:
                        acc["carcara_check_ns"].append(child["elapsed_ns"])
                        acc["carcara_peak_kib"].append(child["peak_rss_kib"])
                acc["daemon_hwm_kib"].append(phase["after"]["daemon_peak_kib"])
                acc["z3_hwm_kib"].append(max(phase["after"]["z3_peaks_kib"]))
        summary["arms"][arm] = {phase: {key: series(values) for key, values in row.items()}
                                 for phase, row in rows.items()}
    assert [item["index"] for item in data["pairs"]] == list(range(6))
    return summary


if __name__ == "__main__":
    result = summarize(read(sys.argv[1]), read(sys.argv[2]), sys.argv[3]) if len(sys.argv) == 4 else qualify(
        read(sys.argv[1]), sys.argv[2])
    print(json.dumps(result, indent=2, sort_keys=True))
