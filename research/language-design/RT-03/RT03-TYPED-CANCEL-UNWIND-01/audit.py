"""Independent oracle for the frozen MCP receipts. Run without -O."""
from copy import deepcopy
import gzip
import hashlib
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
FREEZE = "463e2b42b0cee2a8752f2fa325128b7487df83f5"
FIXTURES = json.loads((HERE / "bodies.json").read_bytes())


def success(call):
    assert not call["result"].get("isError")
    return call["result"]["structuredContent"]


def failure(call, code, fragment):
    assert call["result"]["isError"]
    error = json.loads(call["result"]["content"][0]["text"])
    assert error["code"] == code and fragment in error["message"]


def sources(call, names, count=2, moved=False):
    ops = call["arguments"]["operations"]
    for name in names:
        op, = [o for o in ops if o.get("id") == name]
        fixture = FIXTURES["cancel_main" if name == "main" else name]
        extra = "let again = settlement::release(owner, loan, 1i32);" if moved else ""
        body = fixture["canonicalBody"].replace("@STEPS@", str(count)).replace("@AFTER@", extra)
        assert op["canonical_body"] == body
        signature = fixture["signature"].replace("@OWNER@", "Structure<settlement.Owner>")
        signature = signature.replace("@EXCLUSIVE@", '{"borrow":"exclusive","type":"Structure<settlement.Owner>"}')
        signature = signature.replace("@SHARED@", '{"borrow":"shared","type":"Structure<settlement.Buffer>"}')
        assert op["signature"] == signature


def audit(x):
    assert x["head"] == FREEZE and "interruption" not in x
    assert x["baseline"] == "e4e198e988302e2c3ad586bb58f5b5b3440362d4"
    assert x["inputs_sha256"] == {n: hashlib.sha256((HERE / n).read_bytes()).hexdigest()
                                  for n in ("bodies.json", "provider.c", "check.py", "protocol.json")}
    base, = [c for c in x["setup"] if c["method"] == "apply_change_set"]
    sources(base, ["release", "dispose", "finish"])
    owner, = [o for o in base["arguments"]["operations"] if o.get("id") == "owner"]
    assert owner["copy_policy"] == "forbidden" and owner["cleanup"] == "dispose"
    root = success(x["setup"][-1])["snapshot_id"]
    assert [r["case"] for r in x["trials"]] == ["two", "three", "moved"]
    results = {}
    for row, steps in zip(x["trials"], (2, 3, 2)):
        case = row["case"]
        assert [c["method"] for c in row["calls"]] == [
            "open_workspace", "apply_change_set", "verify_workspace", "verify_workspace",
            "commit_workspace", "import_package", "build_package"]
        opened, edit, probe, verify, commit, load, build = row["calls"]
        assert opened["arguments"] == {"snapshot_id": root}
        assert edit["arguments"]["workspace_id"] == success(opened)["workspace_id"]
        assert edit["arguments"]["expected_revision"] == success(opened)["revision"]
        sources(edit, ["worker", "peer", "main", "sync_alive", "sync_event", "sync_ready",
                       "sync_closed", "sync_acquire"], steps, case == "moved")
        applied = success(edit)
        scope = dict(workspace_id=applied["workspace_id"], expected_revision=applied["revision"])
        assert verify["arguments"] == commit["arguments"] == scope
        assert probe["arguments"] == dict(scope, termination_budget=1)
        failure(probe, "InvalidArguments", "unknown field `termination_budget`")
        report = success(verify)["report"]["report"]
        assert report["status"] == "ASSUMPTIONS_RECORDED" and report["checks"] == []
        ids = success(base)["identities"] | applied["identities"]
        edges = set()
        for p in report["primitive_boundaries"]:
            assert p["status"] == "ASSUMED"
            for c in p["calls"]:
                assert c["kind"] == "call_compatibility" and c["obligation_hash"]
                edges.add((c["caller_impl_hash"], c["callee_impl_hash"] if p["primitive"] == "c_import"
                           else p["primitive"]))
        for caller, target in [("release","attempt"), ("finish","recover"), ("finish","event"),
                               ("dispose","event"), ("worker","builtin__task_yield"),
                               ("peer","builtin__task_cancel"), ("peer","builtin__task_completion_wait"),
                               ("main","builtin__task_run_cancellable_pair_i64")]:
            assert (ids[caller], ids.get(target, target)) in edges
        assert load["arguments"]["path"] == success(commit)["package_path"]
        snapshot = success(commit)["snapshot_id"]
        assert success(load)["snapshot_id"] == snapshot
        assert build["arguments"] == dict(snapshot_id=snapshot, target="linux-x86_64", optimize=False)
        result = results[case] = dict(snapshot=snapshot, worker=ids["worker"], assumed_edges=len(edges))
        if case == "moved":
            failure(build, "BuildFailed", "E0382]: use of moved value: `owner`")
            assert not row["runs"] and "artifact_sha256" not in row
            result["refusal"] = "E0382"
            continue
        assert success(build)["snapshot_id"] == snapshot and success(build)["verification_status"] == "unchecked"
        assert [r["mode"] for r in row["runs"]] == list("012")
        prefix = [10,37,40,42,71,20,30,60] + [61]*steps
        normal, panic, stall = row["runs"]
        for run, tail in zip(row["runs"], ([50,51,69,80,90], [62,69], [63])):
            assert run["stdout"] == "".join(f"{i}\n" for i in prefix + tail)
        assert normal["exit"] == 0 and not normal["stderr"]
        assert panic["exit"] == 101 and "attempt to add with overflow" in panic["stderr"]
        assert stall["timeout"] == 3 and "exit" not in stall and not stall["stderr"]
        result.update(normal="closed before readiness", panic="caller unwound, close unobserved",
                      stall="unknown", termination="unavailable")
    for key in ("snapshot", "worker"):
        assert len({r[key] for r in results.values()}) == 3
    return results


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("assertions required")
    raw = json.load(gzip.open(sys.argv[1]))
    result = audit(raw)
    for mutation in ("omit", "duplicate", "stale", "subject", "status", "trace", "obligation"):
        altered = deepcopy(raw)
        rows = altered["trials"]
        calls = rows[0]["calls"]
        if mutation == "omit":
            rows.pop()
        elif mutation == "duplicate":
            rows.append(rows[0])
        elif mutation == "stale":
            rows[1]["calls"][1] = calls[1]
        elif mutation == "subject":
            calls[-1]["arguments"]["snapshot_id"] = result["three"]["snapshot"]
        elif mutation == "status":
            rows[0]["runs"][0]["exit"] = 101
        elif mutation == "trace":
            rows[0]["runs"][1]["stdout"] += "51\n"
        else:
            success(calls[3])["report"]["report"]["primitive_boundaries"] = []
        try:
            audit(altered)
        except AssertionError:
            continue
        raise RuntimeError(mutation)
    print(json.dumps(result, indent=2))
    if len(sys.argv) == 3:
        replay = json.load(gzip.open(sys.argv[2]))
        audit(replay)
        for key in ("server_sha256", "archive_sha256", "inputs_sha256"):
            assert raw[key] == replay[key]
        for first, second in zip(raw["trials"], replay["trials"]):
            left, right = first["calls"], second["calls"]
            assert left[1]["arguments"]["operations"] == right[1]["arguments"]["operations"]
            assert success(left[1])["identities"] == success(right[1])["identities"]
            assert success(left[3])["report"] == success(right[3])["report"]
