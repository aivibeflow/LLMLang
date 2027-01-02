"""Send frozen body forms through the ordinary public Toolchain operations."""
from hashlib import file_digest
import json
from pathlib import Path
import subprocess
import sys
from time import perf_counter_ns


HERE = Path(__file__).resolve().parent
RULES = json.loads((HERE / "oracle.json").read_bytes())
SIGNATURE = "(u: I64, q: I64) -> I64"
INPUT_DOMAIN = ["0 <= u <= 2000", "1 <= q <= 20"]


def contract(case):
    rule = RULES[case]
    if rule["kind"] == "line":
        clauses = [f"result == u * q + {rule['fee']}"]
    else:
        clauses = [f"u * q >= {rule['from']} or result == u * q",
                   f"u * q < {rule['from']} or result == u * q - {rule['rebate']}"]
    return {"op":"put_contract", "id":"goal", "rules":[
        {"kind":kind, "predicate":clause} for kind, group in (("requires", INPUT_DOMAIN), ("ensures", clauses))
        for clause in group]}


def body(shape, fields, route):
    def integer(value):
        return ["i64", int(value)]
    def var(name):
        return ["var", name]
    def binop(operator, left, right):
        return ["bin", operator, left, right]
    if shape == "line":
        operator, fee = fields["operator"], fields["fee"]
        if route == "text":
            return f"{{ return (u {operator} q) + {fee}; }}"
        return [["return", binop("+", binop(operator, var("u"), var("q")), integer(fee))]]
    cmp, cutoff, rebate = fields["comparator"], fields["cutoff"], fields["rebate"]
    if route == "text":
        return f"{{ let g = u * q; if g {cmp} {cutoff} {{ return g - {rebate}; }} return g; }}"
    return [["let", "g", binop("*", var("u"), var("q"))],
            ["if", binop(cmp, var("g"), integer(cutoff)), [["return", binop("-", var("g"), integer(rebate))]], []],
            ["return", var("g")]]


def proof_summary(raw):
    report = raw["report"]["report"]
    witnesses = []
    for check in report.get("checks", []):
        for witness in check.get("body_counterexamples", []):
            if witness.get("status") == "confirmed-source":
                witnesses.append({key:witness[key] for key in ("status", "arguments", "observed_outcome")})
    return {"status":report["status"], "verified":raw["report"]["ok"], "source_witnesses":witnesses}


def invoke(client, case, shape, fields, route, identity):
    resource = {"solver/toolchain":0, "independent_evaluator":0}
    operations = []
    term = body(shape, fields, route)

    def rpc(name, args):
        start = perf_counter_ns()
        result = client.client.call_tool(name, args)
        resource["solver/toolchain"] += perf_counter_ns() - start
        operations.append({"operation":name, "refused":result.get("isError", False)})
        return result.get("structuredContent") or json.loads(result["content"][0]["text"])

    def write(workspace, key, edits):
        return rpc("apply_change_set", {"workspace_id":workspace["workspace_id"],
                                      "expected_revision":workspace["revision"],
                                      "idempotency_key":key,"operations":edits})

    def scope(workspace):
        return {"workspace_id":workspace["workspace_id"], "expected_revision":workspace["revision"]}

    def local(name):
        return {"local":name}

    draft = rpc("create_package", {"name":identity, "language_version":"2.5.8.1.1"})
    setup = write(draft, "setup", [{"op":"set_version", "version":"1", "expected_version":None}, contract(case)])
    assert "revision" in setup, setup
    goal, api = setup["identities"]["goal"], local("quote_api")
    change = [{"op":"put_function", "id":"quote", "signature":SIGNATURE, "canonical_body":term, "provided_contract":goal},
              {"op":"put_interface", "id":"quote_api", "name":"quote", "public_contract":goal},
              {"op":"bind", "interface":api, "implementation":local("quote"), "expected_implementation":None},
              {"op":"put_export", "interface":api, "declaration":{"abi":"linux-x86_64-sysv", "symbol":"llmlang_c_quote"}}]
    edited = write(setup, "edit", change)
    row = {"canonicalBody":term, "operations":operations, "proof":None, "independent":None,
           "snapshot":None, "native_artifact_sha256":None}
    if operations[-1]["refused"]:
        row.update({"status":"edit-refused", "error_code":edited["code"]})
        return row, resource
    row["implementation"] = edited["identities"]["quote"]
    row["proof"] = proof_summary(rpc("verify_workspace", scope(edited)))
    admitted = rpc("commit_workspace", scope(edited))
    if not row["proof"]["verified"]:
        assert operations[-1]["refused"] and admitted["code"] == "VerificationFailed", admitted
        row["status"] = "verification-refused"
        return row, resource
    assert not operations[-1]["refused"], admitted
    row["snapshot"] = admitted["snapshot_id"]
    binary = rpc("build_package", {"snapshot_id":admitted["snapshot_id"], "target":"linux-x86_64",
                                  "artifact_kind":"c_shared", "optimize":False})
    if operations[-1]["refused"]:
        row.update({"status":"build-refused", "error_code":binary["code"]})
        return row, resource
    artifact = Path(binary["artifact"])
    with artifact.open("rb") as executable:
        row["native_artifact_sha256"] = file_digest(executable, "sha256").hexdigest()
    start = perf_counter_ns()
    row["independent"] = json.loads(subprocess.check_output([sys.executable, "-B", str(HERE / "oracle.py"),
                                                             case, str(artifact)]))
    resource["independent_evaluator"] = perf_counter_ns() - start
    row["status"] = "accepted" if not row["independent"]["mismatches"] else "oracle-refused"
    return row, resource
