"""Reconstruct expected observations without invoking the producer or Toolchain."""
from collections import Counter
from copy import deepcopy
import gzip
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
FIX = HERE.parent / "LOCAL-DISCOVERY-DEPENDENCY-01"
sys.path.insert(0, str(FIX))
from audit import blob, contents, resolve, sha256, successful, tool_surface, literal

BASE = "45563ba0408379ec63b2430055c9bbe4d0b5189b"
INITIAL = "5f69a15306a750b8c77c1f3dc28a6286e16cc295"
FINAL = "8a12c49bceb215efac2f0f88f9ed488146272837"
PLAN = json.loads((FIX / "protocol.json").read_bytes())
NAME = PLAN["provider"]
TARGET = PLAN["target"]
for v in ("4", "5"):
    PLAN["rows"][v] = deepcopy(PLAN["rows"]["2"])
    PLAN["rows"][v]["score"] = [["x86_64", "", "second"], ["", "", "first" if v == "4" else "second"]]
    PLAN["public"][v] = dict(PLAN["public"]["2"], score="result >= " + ("41" if v == "4" else "43"))


def audit(r, head):
    assert r["baseline"] == BASE and r["head"] == head and "interruption" not in r
    assert r["input_sha256"] == {p: sha256(blob(head, HERE.relative_to(HERE.parents[3]) / p)).hexdigest()
                                 for p in ("protocol.md", "run.py")}
    surface = tool_surface(r)
    queue = iter(r["calls"])
    errors = Counter()
    results = {}
    accepted = set()

    def take(label, method, args=None, error=None):
        row = next(queue)
        assert (row["label"], row["method"]) == (label, method), label
        if args is not None:
            assert row["arguments"] == args, label
        assert successful(row) == (error is None), label
        out = contents(row)
        if error:
            assert out["code"] == error and out["message"], label
            errors[error] += 1
        return out

    def scope(w):
        return dict(workspace_id=w["workspace_id"], expected_revision=w["revision"])

    def edit(label, w, ops, error=None):
        request = dict(scope(w), idempotency_key=label, operations=ops)
        out = take(label, "apply_change_set", request, error)
        if not error:
            assert out["workspace_id"] == w["workspace_id"] and out["revision"] == w["revision"] + 1
        return out

    def publish(label, w):
        verified = take(label+"_verify", "verify_workspace", scope(w))
        assert verified["report"]["report"]["status"] == "VERIFIED"
        saved = take(label+"_commit", "commit_workspace", scope(w))
        assert saved["revision"] == w["revision"] and saved["version"] == w["version"]
        snap = dict(snapshot_id=saved["snapshot_id"])
        return snap, take(label+"_graph", "inspect_spg", snap)

    def create(label, name):
        return take(label, "create_package", dict(name=name, language_version=PLAN["edition"]))

    def pin(label, w, v, prev=None):
        out = edit(label, w, [dict(op="pin_dependency", name=NAME, version=v, expected_version=prev)])
        assert out["manifest"]["dependencies"] == {NAME:v}
        return out

    def lookup(label, w, error=None):
        return take(label, "find_functions_by_parameter_types", dict(scope=scope(w), target=TARGET,
                    parameters=[dict(type=dict(descriptor="I32"), passing="value")]), error)

    def binding(api, impl, old=None):
        return dict(op="bind", interface=api, implementation=impl, expected_implementation=old,
                    arch="x86_64", os="linux")

    def build(snap):
        return dict(snap, target=TARGET, artifact_kind="c_shared")

    def scan(graph, v):
        matches, rows = resolve(graph, v, PLAN, TARGET, "I32")
        tables = graph["tables"]
        assert len(tables["bindings"]) == sum(map(len, PLAN["rows"][v].values()))
        assert all(k == f["implHash"] for k, f in tables["functions"].items())
        winner = next((x["impl_hash"] for x in matches if x["interface_name"] == NAME+".score"), None)
        return matches, rows["score"], winner

    def required(key, text):
        return dict(op="put_contract", id=key, rules=[dict(kind="ensures", predicate=text)])

    def api_op(key, name, public):
        return dict(op="put_interface", id=key, name=name, public_contract=dict(local=public))

    def export(key, symbol):
        return dict(op="put_export", interface=dict(local=key),
                    declaration=dict(abi="linux-x86_64-sysv", symbol="llmlang_c_"+symbol))

    first = dict(op="set_version", version="1", expected_version=None)
    initial_ops = [first]
    for name, item in PLAN["providers"].items():
        initial_ops.extend([required(name+"_provided", item["ensures"]),
                            dict(op="put_function", id=name, signature=PLAN["signature"],
                                 canonical_body=item["canonicalBody"], provided_contract=dict(local=name+"_provided"))])
    for name, text in PLAN["public"]["1"].items():
        initial_ops.extend([required(name+"_public", text), api_op(name, NAME+"."+name, name+"_public")])
        for arch, os, impl in PLAN["rows"]["1"][name]:
            initial_ops.append(dict(binding(dict(local=name), dict(local=impl)), arch=arch, os=os))
    initial = edit("provider_v1_author", create("provider_create", NAME), initial_ops)
    consumer_ops = [first, dict(op="put_contract", id="plain", rules=[]),
                    dict(op="put_function", id="measure", signature="() -> I32",
                         canonical_body=PLAN["dependency_call"]["canonicalBody"], provided_contract=dict(local="plain")),
                    api_op("measure_api", "measure", "plain"),
                    dict(op="bind", interface=dict(local="measure_api"), implementation=dict(local="measure"),
                         expected_implementation=None), export("measure_api", "measure")]
    base, one = publish("provider_v1", initial)
    matches, oldrows, cached = scan(one, "1")
    oldapi = initial["identities"]["score"]
    app = pin("pin1", create("app", "lookup_app"), "1")
    assert lookup("lookup1", app)["matches"] == matches
    for v in "2345":
        draft = take(v+"_open", "open_workspace", base)
        assert draft["base_snapshot"] == base["snapshot_id"]
        changes = [dict(op="set_version", version=v, expected_version="1"),
                   required("required", PLAN["public"][v]["score"]), api_op("updated", NAME+".score", "required")]
        ids = initial["identities"]
        prior = {(a,o):ids[n] for a,o,n in PLAN["rows"]["1"]["score"]}
        for a,o,n in PLAN["rows"][v]["score"]:
            changes.append(dict(binding(dict(local="updated"), ids[n], prior.get((a,o))), arch=a, os=o))
        if v == "3" and head == FINAL:
            changes.append(export("updated", "score"))
        work = edit(v+"_change", draft, changes)
        api = work["identities"]["updated"]
        subject = dict(workspace_id=work["workspace_id"])
        before = take(v+"_before", "inspect_spg", subject)
        edit(v+"_stale", draft, [binding(oldapi, cached)], "StaleRevision")
        edit(v+"_prior", work, [binding(api, cached, cached)], "Conflict")
        missing = edit(v+"_missing", work, [binding(api, "0"*64)], "ValidationFailed")
        assert "0"*64 in missing["message"]
        assert before == take(v+"_after", "inspect_spg", subject)
        active, graph = publish(v, work)
        matches, rows, fresh = scan(graph, v)
        assert scan(before, v) == (matches, rows, fresh)
        assert rows[0]["contract_hash"] != oldrows[0]["contract_hash"]
        if v == "3":
            error = "AmbiguousBinding" if head == FINAL else "InvalidArguments"
            msg = take("tie_build", "build_package", build(active), error)["message"]
            if head == FINAL:
                assert all(s in msg for s in (NAME+".score", '("x86_64", "")', '("", "linux")'))
            else:
                assert "no selected C exports" in msg
        previous = app
        app = pin("pin"+v, previous, v, str(int(v)-1))
        lookup(v+"_obsolete", previous, "StaleRevision")
        assert lookup("lookup"+v, app)["matches"] == matches
        candidate = cached if cached in {x["impl_hash"] for x in rows} else None
        results[v] = {}
        for j, picked in enumerate([fresh, cached, candidate, cached if v == "5" else None]):
            policy = ["fresh", "retained", "candidate", "control"][j]
            if not picked:
                results[v][policy] = "hold" if j != 3 else None
                continue
            key = v+str(j)
            origin, interface, source = (base, oldapi, "1") if j == 1 else (active, api, v)
            contract = (oldrows if j == 1 else rows)[0]["contract_hash"]
            start = take(key+"_open", "open_workspace", origin)
            assert start["base_snapshot"] == origin["snapshot_id"]
            staged = edit(key+"_bind", start, [dict(op="set_version", version=key, expected_version=source),
                                                binding(interface, picked)])
            if j == 3:
                bad = take(key+"_reject", "commit_workspace", scope(staged), "VerificationFailed")
                assert bad["verification"]["report"]["report"]["status"] == "REJECTED"
                failed = take(key+"_draft", "inspect_spg", dict(workspace_id=staged["workspace_id"]))
                assert failed["tables"]["interfaces"][interface]["publicContractHash"] == contract
                assert any(b["implHash"] == cached and b["interfaceHash"] == interface
                           and (b["arch"], b["os"]) == ("x86_64", "linux")
                           for b in failed["tables"]["bindings"].values())
                results[v][policy] = "rejected"
                continue
            final = key+"0"
            advanced = edit(key+"_advance", staged, [dict(op="set_version", version=final, expected_version=key)])
            take(key+"_late", "commit_workspace", scope(staged), "StaleRevision")
            snap, bound = publish(key, advanced)
            tables = bound["tables"]
            value = literal(tables["functions"][picked]["canonicalBody"])
            PLAN["rows"][final] = deepcopy(PLAN["rows"][source])
            PLAN["rows"][final]["score"].append(["x86_64", "linux", {41:"first",43:"second"}[value]])
            PLAN["public"][final] = PLAN["public"][source]
            assert scan(bound, final)[2] == picked
            assert tables["interfaces"][interface]["publicContractHash"] == contract
            assert all(b["interfaceHash"] == interface for b in tables["bindings"].values() if b["arch"])
            proof = r["proofs"][key]
            verified = {x["obligationHash"] for x in proof["runs"] if x["status"] == "VERIFIED"}
            assert any(x["kind"] == "public_refinement" and x["callerImplHash"] == picked
                       and x["publicContractHash"] == contract and x["obligationHash"] in verified
                       for x in proof["obligations"])
            consumer = create(key+"_new", "consumer_"+key)
            wrapper = pin(key+"_pin", consumer, final)
            label = "app"+key
            authored = edit(label+"_author", wrapper, consumer_ops)
            app_snap, view = publish(label, authored)
            caller = authored["identities"]["measure"]
            assert view["manifest"]["dependencies"] == {NAME:final}
            assert view["tables"]["functions"][caller]["canonicalBody"] == PLAN["dependency_call"]["canonicalBody"]
            assert view["call_graph"]["edges"] == [dict(caller=caller, callee=picked, required_contract_hash=contract)]
            built = take(label+"_build", "build_package", dict(build(app_snap), optimize=False))
            observed = r["native"][label]
            assert observed["snapshot_id"] == built["snapshot_id"] == app_snap["snapshot_id"]
            assert observed["path"] == built["artifact"] and observed["return"] == value
            accepted.add(key)
            results[v][policy] = value
        assert take(v+"_retained", "inspect_spg", base) == one
    assert next(queue, None) is None and len(r["calls"]) <= 300
    assert set(r["proofs"]) == accepted and set(r["native"]) == {"app"+k for k in accepted}
    return dict(matrix=results, calls=len(r["calls"]), errors=errors, native=len(accepted),
                tools=surface["tools"], operations=surface["operations"])


if __name__ == "__main__":
    for prefix, head in [("initial", INITIAL), ("raw", FINAL)]:
        samples = [json.load(gzip.open(HERE/f"{prefix}-{seed}.json.gz")) for seed in (37, 91)]
        result = audit(samples[0], head)
        assert result == audit(samples[1], head)
        print(prefix, json.dumps(result, sort_keys=True))
        for fault in ("omit", "duplicate", "subject", "stale", "verdict", "name", "return"):
            sample = deepcopy(samples[0])
            calls = sample["calls"]
            index = {c["label"]: c for c in calls}
            if fault == "omit":
                calls.pop()
            elif fault == "duplicate":
                calls.append(calls[-1])
            elif fault == "subject":
                index["app42_build"]["arguments"]["snapshot_id"] = index["app40_build"]["arguments"]["snapshot_id"]
            elif fault == "stale":
                index["42_bind"]["arguments"]["expected_revision"] += 1
            elif fault == "verdict":
                index["53_reject"]["reply"]["isError"] = False
            elif fault == "name":
                index["lookup3"]["reply"]["structuredContent"]["matches"][0]["interface_name"] = NAME+".score"
            else:
                sample["native"]["app42"]["return"] = 43
            try:
                audit(sample, head)
            except (AssertionError, StopIteration):
                continue
            raise AssertionError("missed " + fault)
