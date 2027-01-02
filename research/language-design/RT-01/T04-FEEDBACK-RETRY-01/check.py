"""Replay exact T04 diagnostics on frozen first drafts, then retry in place."""
from collections import Counter
import ctypes
from hashlib import sha256
import importlib.util
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
SPEC = importlib.util.spec_from_file_location(
    "qualification", HERE.parent / "T04-NATIVE-QUALIFICATION-01/run.py")
q = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(q)
from mcp_e2e import apply_request, local, read_object, scope, server, shutdown_suite_daemons
from t04_mutations import EXAMPLES, compare, expected_rebate, measure, product

PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
BODIES = json.loads((HERE / "bodies.json").read_bytes())
SIGNATURE = "(gross: I64, member: Bool) -> I64"


class Recorder:
    def __init__(self, client):
        self.client = client
        self.events = []

    def call(self, name, arguments, *, succeeds=True):
        result = self.client.call(name, arguments, succeeds=succeeds)
        self.events.append({"tool": name, "expected_revision": arguments.get("expected_revision"),
                            "result_revision": result.get("revision"), "code": result.get("code")})
        return result


def first_draft(recorder, seed, branch):
    body = BODIES[seed]["canonicalBody"]
    assert body == q.helper_body(seed)
    predicates = q.WEAK if branch == "disclosed-weak" else q.EXACT
    package = "t04_retry_" + seed + "_" + branch.replace("-", "_")
    workspace = recorder.call("create_package", {"name": package, "language_version": "2.5.8.1.1"})
    operations = [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "goal", "rules": [
            {"kind": "requires", "predicate": "0 <= gross <= 40000"},
            *({"kind": "ensures", "predicate": predicate} for predicate in predicates),
        ]},
        *q.public_function("rebate", SIGNATURE, body, local("goal")),
    ]
    edited = recorder.call("apply_change_set", apply_request(
        workspace["workspace_id"], workspace["revision"], "first-complete", operations))
    return edited, body


def freeze(client, draft, body):
    ids = draft["identities"]
    workspace = draft["workspace_id"]
    function = read_object(client, f"llmlang://workspace/{workspace}/object/functions/{ids['rebate']}")
    assert function["row"]["canonical_body"] == body
    return {"revision": draft["revision"], "implementation": ids["rebate"],
            "implementation_content": function["content_hash"], "contract": ids["goal"],
            "interface": ids["rebate_api"], "canonical_body_sha256": sha256(body.encode()).hexdigest()}


def verification(recorder, draft):
    result = recorder.call("verify_workspace", scope(draft))
    report = result["report"]
    detail = report.get("report", report)
    assert "checks" in detail, sorted(detail)
    witnesses = [item for check in detail["checks"] for item in check.get("body_counterexamples", [])]
    return {"ok": report["ok"], "checks": detail["checks"], "counterexamples": witnesses,
            "boogie_source_sha256": detail["boogie_source_sha256"], "tools": detail["tools"],
            "status": detail["status"], "identities": detail["identities"]}


def repair(recorder, first, frozen, body, disclosed, *, retire_old=True):
    assert not disclosed["ok"] and disclosed["counterexamples"]
    candidate = body
    for witness in disclosed["counterexamples"]:
        args = witness["arguments"]
        gross, member = args["gross"], args["member"]
        observed = witness["observed_outcome"]["value"]
        expected = expected_rebate(gross, member)
        assert witness["status"] == "confirmed-source" and member and observed != expected
        if gross == 2999 and observed == 250 and expected == 249:
            candidate = candidate.replace("gross >= 2999", "gross >= 3000")
        elif observed == expected + 1:
            candidate = candidate.replace("(gross + 6) / 12", "gross / 12")
    assert candidate != body and candidate == BODIES["reference"]["canonicalBody"]
    operations = [
        {"op": "put_function", "id": "rebate", "signature": SIGNATURE,
         "canonical_body": candidate, "provided_contract": frozen["contract"],
         "previous": frozen["implementation"], "expected_hash": frozen["implementation_content"]},
        {"op": "bind", "interface": frozen["interface"], "implementation": local("rebate"),
         "expected_implementation": frozen["implementation"]},
    ]
    if retire_old:
        operations.append({"op": "remove_object", "table": "functions",
                           "identity": frozen["implementation"], "expected_hash": frozen["implementation_content"]})
    updated = recorder.call("apply_change_set", apply_request(
        first["workspace_id"], first["revision"], "after-diagnostic", operations))
    return updated | {"identities": first["identities"] | updated["identities"]}, candidate


def native(recorder, committed, variant, witnesses):
    built = recorder.call("build_package", {"snapshot_id": committed["snapshot_id"], "target": "linux-x86_64",
                                            "artifact_kind": "c_shared", "optimize": False})
    artifact = Path(built["artifact"])
    rebate = ctypes.CDLL(str(artifact)).llmlang_c_t04_rebate
    rebate.argtypes = ctypes.c_int64, ctypes.c_bool
    rebate.restype = ctypes.c_int64
    helper = compare(([gross, member], expected_rebate(gross, member), rebate(gross, member))
                     for gross, member in product(range(40001), (False, True)))
    examples = compare(([unit, count, member], net, unit * count - rebate(unit * count, member))
                       for unit, count, member, net in EXAMPLES)
    oracle = measure(variant)
    assert helper == oracle["rebate"] and examples == oracle["examples"]
    replayed = []
    for witness in witnesses:
        args = witness["arguments"]
        gross, member = args["gross"], args["member"]
        actual = rebate(gross, member)
        expected = expected_rebate(gross, member)
        assert actual == witness["observed_outcome"]["value"] != expected
        replayed.append({"gross": gross, "member": member, "expected": expected, "actual": actual})
    return {"helper": helper, "public_examples_projected": examples,
            "witnesses": replayed, "artifact_sha256": q.sha(artifact)}


def exercise(client, seed, branch, exact_counterexamples=()):
    recorder = Recorder(client)
    first, body = first_draft(recorder, seed, branch)
    frozen = freeze(client, first, body)
    recorder.events.append({"checkpoint": "first-complete", "revision": frozen["revision"]})
    result = verification(recorder, first)
    strong = branch != "disclosed-weak"
    assert result["ok"] is not strong and bool(result["counterexamples"]) is strong
    published = recorder.call("commit_workspace", scope(first), succeeds=not strong)
    row = {"first_complete": frozen, "organizer_initial_verification": result, "repair_calls": {}}
    row["actor_delivery"] = "withheld" if branch == "withheld-exact" else "ordinary-verification"
    if strong:
        assert published["code"] == "VerificationFailed"
        workspace = recorder.call("inspect_workspace", {"workspace_id": first["workspace_id"]})
        assert workspace["revision"] == first["revision"] and workspace["snapshot_id"] is None
        row["initial_publication"] = published["code"]
    else:
        row["initial_publication"] = "committed"
        row["final_snapshot"] = published["snapshot_id"]
        row["native"] = native(recorder, published, seed, exact_counterexamples)
    if branch == "disclosed-exact":
        event_start = len(recorder.events)
        edited, adjusted = repair(recorder, first, frozen, body, result)
        final = freeze(client, edited, adjusted)
        assert first["workspace_id"] == edited["workspace_id"] and final["revision"] == frozen["revision"] + 1
        assert final["contract"] == frozen["contract"] and final["interface"] == frozen["interface"]
        assert final["implementation"] != frozen["implementation"]
        final_check = verification(recorder, edited)
        assert final_check["ok"] and not final_check["counterexamples"]
        commit = recorder.call("commit_workspace", scope(edited))
        row["final_draft"] = final
        row["final_verification"] = final_check
        row["final_snapshot"] = commit["snapshot_id"]
        row["native"] = native(recorder, commit, "reference", ())
        row["repair_calls"] = dict(Counter(event["tool"] for event in recorder.events[event_start:]))
    if branch == "binding-only-exact-control":
        edited, adjusted = repair(recorder, first, frozen, body, result, retire_old=False)
        row["rebound_draft"] = freeze(client, edited, adjusted)
        retained = verification(recorder, edited)
        assert retained["status"] == "REJECTED" and not retained["ok"]
        rejected = [check for check in retained["checks"] if check.get("body_counterexamples")]
        assert len(rejected) == 1
        assert retained["identities"][rejected[0]["function"]]["implementation_hash"] == frozen["implementation"]
        assert rejected[0]["body_counterexamples"] == result["counterexamples"]
        row["rebound_verification"] = retained
    row["events"] = recorder.events
    return row


def main():
    executable = Path(sys.argv[1]).resolve()
    binary = q.sha(executable)
    assert binary == PROTOCOL["binary_sha256"], binary
    rows = {}
    with TemporaryDirectory(prefix="llmlang-t04-retry-") as temporary:
        try:
            with server(executable, Path(temporary) / "state") as client:
                for seed in ("early_cap", "nearest_half_up"):
                    withheld = exercise(client, seed, "withheld-exact")
                    disclosed = exercise(client, seed, "disclosed-exact")
                    weak = exercise(client, seed, "disclosed-weak",
                                    disclosed["organizer_initial_verification"]["counterexamples"])
                    for field in ("canonical_body_sha256", "contract", "interface"):
                        assert withheld["first_complete"][field] == disclosed["first_complete"][field]
                    assert weak["first_complete"]["canonical_body_sha256"] == disclosed["first_complete"]["canonical_body_sha256"]
                    assert weak["first_complete"]["contract"] != disclosed["first_complete"]["contract"]
                    rows[seed] = {"withheld-exact": withheld, "disclosed-exact": disclosed, "disclosed-weak": weak}
                retention_control = exercise(client, "early_cap", "binding-only-exact-control")
        finally:
            shutdown_suite_daemons()
    assert 0 <= 0 <= 250 and expected_rebate(2999, True) == 249
    print(json.dumps({
        "baseline": (HERE / "baseline").read_text().strip(),
        "server_sha256": binary,
        "qualification_sha256": q.sha(Path(SPEC.origin)),
        "oracle_sha256": q.sha(q.ROOT / "agent-test-tasks/t04_mutations.py"),
        "tools": {tool: subprocess.check_output([tool, "--version"], text=True).strip()
                  for tool in ("rustc", "z3")},
        "weak_contract_witness": {"gross": 2999, "member": True, "allowed_wrong": 0, "expected": 249},
        "seeds": rows,
        "binding_only_control": retention_control,
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
