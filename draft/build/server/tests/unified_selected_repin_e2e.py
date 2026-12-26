"""Compare a full two-target publication with selected MCP builds and proof receipts."""

import argparse
from copy import deepcopy
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from mcp_e2e import local, scope
from unified_cycle_e2e import apply, publish, verify
from unified_duplicates_e2e import create, session
from unified_lifecycle_repin_e2e import (
    BIND, FUNCTION, ROOT, RULE, TARGET, interface, opened, pin, selection, storage,
)
from unified_stdlib_vector_e2e import run_native_witness

LINUX = {"arch": "x86_64", "os": "linux"}
MAC = {"arch": "aarch64", "os": "macos"}
LINUX_KEY, MAC_KEY = "x86_64-linux", "aarch64-macos"
CLIENT = "client"
WIDE = "{ let n = 7i64; if n == 7i64 { return 8i32; } else { return 1i32; } }"


def leaf(c, slot, target, n):
    w = apply(c, create(c, slot), "static", RULE, interface(slot),
              {"op": "put_structure", "id": "state", "name": slot + ".State", "parents": [],
               "copy_policy": "copyable", "fields": [{"name": "n", "type": "I8"}]},
              storage("counter", local("state"), n),
              {**FUNCTION, **target, "provided_contract": local("positive"),
               "canonical_body": f"{{ return {n}i32; }}"}, {**BIND, **target})
    return publish(c, w), w["identities"]


def update(c, slot, ids, target, body):
    w = apply(c, opened(c, slot), "replace",
              {**FUNCTION, **target, "provided_contract": ids["positive"], "canonical_body": body},
              {**BIND, **target, "interface": ids["api"], "expected_implementation": ids["body"]})
    return publish(c, w), w["identities"]["body"]


def stage_caller(c, slot, edges, minimum=1):
    rule = {**RULE, "rules": [{"kind": "ensures", "predicate": f"result >= {minimum}"}]}
    ops = [rule, interface(slot)]
    for i, (provider, _) in enumerate(edges):
        ops.extend([pin(provider), {**interface(provider["package_name"]), "id": "req" + str(i)}])
    if slot == ROOT:
        ops.append({"op": "put_contract", "id": "bound", "rules": [
            *RULE["rules"], {"kind": "only_features", "allowed_features": []}]})
    w = apply(c, create(c, slot), "retain", *ops)
    ops = []
    for i, (provider, target) in enumerate(edges):
        body = "body" + str(i)
        contract = "bound" if slot == ROOT and target == LINUX else "positive"
        ops.extend([{**FUNCTION, **target, "id": body, "provided_contract": w["identities"][contract],
                     "canonical_body": "{ return " + provider["package_name"] + "::value(); }"},
                    {**BIND, **target, "interface": w["identities"]["api"], "implementation": local(body)}])
    return apply(c, w, "roots", *ops)


def caller(c, slot, edges):
    w = stage_caller(c, slot, edges, 0 if slot == CLIENT else 1)
    report = verify(c, w)
    return publish(c, w), report


def execute(c, expected, previous=None):
    args = {"package_name": CLIENT, "target": TARGET, "optimize": False}
    if previous:
        args["expected_build_inputs"] = previous
    result = c.call("build_package", args)
    symbol = result["exports"][CLIENT + ".value"]
    with TemporaryDirectory() as tmp:
        run_native_witness(Path(tmp), result, 0, "selected",
                           f"fn main() {{assert_eq!(llmlang_native::{symbol}().unwrap(), {expected});}}")
    inputs = result["build_inputs"]
    assert len(inputs["refinement_contexts"]) == 1
    assert {row["library"] for row in inputs["resolved_dependencies"]} == {ROOT, "lxroute", "lxleaf"}
    assert {row["package_name"] for row in inputs["bindings"]} == {CLIENT, ROOT, "lxroute", "lxleaf"}
    return inputs


def check_views(report, branches):
    projection = report["publication_projection"]
    full = projection["projection"]
    assert {row["library"] for row in full["imports"]} == {"lxroute", "droute"}
    assert len(full["bindings"]) == len(full["implementations"]) == 2
    assert len({row["interface_hash"] for row in full["bindings"]}) == 1
    contexts = report["dependency_upgrade"]["lifecycle_contexts"]
    assert contexts.keys() == {LINUX_KEY, MAC_KEY}
    targets = projection["build_closures"]["targets"]
    assert targets["portable"]["implementations"] == {}
    for key, (route, provider) in branches.items():
        view = targets[key]
        root = ROOT + "[candidate]"
        slot, name = route["package_name"], provider["package_name"]
        via, end = (f"{p}[unified:{p}]" for p in (slot, name))
        assert contexts[key] == view["capability_graph"]["digest"]
        assert view["package_pins"] == {root: {slot: route["version_hash"]}, via: {name: provider["version_hash"]}}
        rows = view["semantic_rows"]
        assert rows.keys() == {root, via, end}
        assert rows[root]["imports"] == [slot + ":native_package"]
        assert rows[via]["imports"] == [name + ":native_package"]
        binding, = [row for row in full["bindings"] if row["arch"] + "-" + row["os"] == key]
        assert rows[root]["functions"] == [binding["impl_hash"]]
        for owner in rows.values():
            assert owner["function_signatures"] and owner["contract_rules"] and owner["contracts"]
        assert rows[end]["structures"] and view["initialization_order"] == [[end, rows[end]["static_variables"][0]]]
        checks = [row for row in selection(report) if row["caller_package"] != CLIENT and row["target"] == (LINUX if key == LINUX_KEY else MAC)]
        assert len(checks) == 2 and all(row["status"] == "VERIFIED" for row in checks)
        assert {row["impl_hash"] for row in checks} == set(rows[via]["functions"] + rows[end]["functions"])
    return contexts


def stale_proof(c, current, previous):
    errors = []
    for stale in (None, previous["refinement_contexts"], ["a" * 64]):
        forged = deepcopy(current)
        if stale is None:
            del forged["refinement_contexts"]
        else:
            forged["refinement_contexts"] = stale
        refused = c.call("build_package", {"package_name": CLIENT, "target": TARGET,
                         "expected_build_inputs": forged}, succeeds=False)
        assert refused["code"] == "MissingDependency" and "recorded build inputs" in refused["message"]
        errors.append(refused)
    return errors


def platforms(binary, work, store="file"):
    with session(binary, work / "dual", store) as c:
        x, xi = leaf(c, "lxleaf", LINUX, 7)
        y, yi = leaf(c, "dleaf", MAC, 9)
        a, _ = caller(c, "lxroute", [(x, LINUX)])
        b, _ = caller(c, "droute", [(y, MAC)])
        top, before = caller(c, ROOT, [(a, LINUX), (b, MAC)])
        client, original = caller(c, CLIENT, [(top, LINUX)])
        root_edge, = [r for r in selection(original) if r["caller_package"] == CLIENT]
        assert root_edge["required_contract_hash"] != root_edge["candidate_contract_hash"]
        assert root_edge["refinement_proof"]["backend"] == "Boogie"
        branches = {LINUX_KEY: (a, x), MAC_KEY: (b, y)}
        initial = check_views(before, branches)
        old = execute(c, 7)
        pending = opened(c, ROOT)
        verify(c, pending)
        # A warm graph does not authenticate live provider files. Check the
        # same workspace revision before damage, during it and after repair.
        dump = Path(x["package_path"]) / "functions.dump"
        original_bytes = dump.read_bytes()
        try:
            dump.write_bytes(original_bytes[:-1] + bytes([original_bytes[-1] ^ 1]))
            damaged = c.call("verify_workspace", scope(pending), succeeds=False)
            assert damaged["code"] == "ValidationFailed" and "lxleaf" in damaged["message"], damaged
            dump.unlink()
            absent = c.call("verify_workspace", scope(pending), succeeds=False)
            assert absent["code"] == "ValidationFailed" and "lxleaf" in absent["message"], absent
        finally:
            dump.write_bytes(original_bytes)
        assert check_views(verify(c, pending), branches) == initial
        # Mutate only the authenticated companion index after a successful
        # verification. Commit must read the live publication again.
        index = dump.with_name("functions.index.pb")
        saved_index = index.read_bytes()
        try:
            index.write_bytes(saved_index[:-1] + bytes([saved_index[-1] ^ 1]))
            for tool in ("verify_workspace", "commit_workspace"):
                failure = c.call(tool, scope(pending), succeeds=False)
                assert failure["code"] == "ValidationFailed" and "lxleaf" in failure["message"], failure
        finally:
            index.write_bytes(saved_index)
        assert check_views(verify(c, pending), branches) == initial
        ny, _ = update(c, "dleaf", yi, MAC, WIDE)
        missing = c.call("verify_workspace", scope(opened(c, ROOT)), succeeds=False)
        assert missing["code"] == "MissingDependency" and y["version_hash"] in missing["message"], missing
        assert execute(c, 7, old) == old
        nb = publish(c, apply(c, opened(c, "droute"), "repin", pin(ny)))
        conflict = c.call("commit_workspace", scope(pending), succeeds=False)
        assert conflict["code"] == "Conflict", conflict
        assert nb["version_hash"] == b["version_hash"] and nb["imports"] != b["imports"]
        assert execute(c, 7, old) == old
        branches[MAC_KEY] = (nb, ny)
        changed = verify(c, opened(c, ROOT))
        second = check_views(changed, branches)
        assert initial[LINUX_KEY] == second[LINUX_KEY] and initial[MAC_KEY] != second[MAC_KEY]
        for row in selection(changed):
            assert ("lang.type.i64" in row["source_effects"]["features"]) == (row["target"] == MAC)
        nx, body = update(c, "lxleaf", xi, LINUX, "{ return 11i32; }")
        blocked = c.call("build_package", {"package_name": CLIENT, "target": TARGET}, succeeds=False)
        assert blocked["code"] == "MissingDependency" and x["version_hash"] in blocked["message"]
        na = publish(c, apply(c, opened(c, "lxroute"), "repin", pin(nx)))
        assert na["version_hash"] == a["version_hash"] and na["imports"] != a["imports"]
        branches[LINUX_KEY] = (na, nx)
        warm = verify(c, opened(c, ROOT))
        last = check_views(warm, branches)
        assert last[MAC_KEY] == second[MAC_KEY] and last[LINUX_KEY] != second[LINUX_KEY]
        current = execute(c, 11)
        assert old["refinement_contexts"] != current["refinement_contexts"]
        stale = stale_proof(c, current, old)
    with session(binary, work / "cold", store) as c:
        for p in (nx, ny, na, nb, top, client):
            result = c.call("import_package", {"path": p["package_path"]})
            assert result["version_hash"] == p["version_hash"] and result["imports"] == p["imports"]
        cold = verify(c, opened(c, ROOT))
        assert check_views(cold, branches) == last
        assert selection(warm) == selection(cold)
        def queries(report):
            checks = report["report"]["report"]["checks"]
            assert all(r["body"] == r["refinement"] == "verified" for r in checks)
            return sorted((r["impl_hash"], r["modular_query_hash"]) for r in checks)

        assert queries(before) == queries(changed) == queries(warm) == queries(cold)
        for row in warm["report"]["report"]["checks"]:
            assert {row["body_procedure"], row["refinement_procedure"]} <= set(row["reused_procedures"])
        assert execute(c, 11, current) == current
        # The selected implementation returns 11, but its public guarantee
        # only promises positivity. A caller requiring 2 must be refused.
        stronger = stage_caller(c, "demanding", [(top, LINUX)], 2)
        rejected = c.call("verify_workspace", scope(stronger))
        assert not rejected["report"]["ok"]
        assert rejected["failures"][0]["obligation"] == "caller_contract_refinement"
        refused = c.call("commit_workspace", scope(stronger), succeeds=False)
        assert refused["code"] == "VerificationFailed"
        incompatible, _ = update(c, "lxleaf", {**xi, "body": body}, LINUX, WIDE)
        draft = apply(c, opened(c, "lxroute"), "widen", pin(incompatible))
        failures = {}
        for tool in ("verify_workspace", "commit_workspace"):
            err = c.call(tool, scope(draft), succeeds=False)
            assert err["code"] == "ValidationFailed" and "excludes lang.type.i64" in err["message"], err
            assert all(s + "@" in err["message"] for s in (ROOT, "lxroute", "lxleaf"))
            failures[tool] = err
        return dict(before=before, changed=changed, warm=warm, cold=cold, original=original, old=old,
                    current=current, stale=stale, blocked=blocked, missing=missing, conflict=conflict,
                    failures=failures, rejected=rejected, refused=refused)


def check_cleanup(report, inputs, name):
    assert report["report"]["ok"]
    formal = report["report"]["report"]
    assert (formal["process_status"], formal["formal_status"]) == ("PASSED", "ASSUMPTIONS_RECORDED")
    assert any(row["primitive"] == "builtin__syscall" and row["status"] == "ASSUMED"
               for row in formal["primitive_boundaries"])
    view = report["publication_projection"]["build_closures"]["targets"][LINUX_KEY]
    graph = view["capability_graph"]
    assert graph["digest"] == inputs["capability_graph_digest"]
    assert report["dependency_upgrade"]["lifecycle_contexts"] == {LINUX_KEY: graph["digest"]}
    assert view["lifecycle_feature_requirements"] == ["lang.cleanup"]
    source, lib = view["semantic_rows"][name + "[candidate]"], view["semantic_rows"]["stdlib[unified:stdlib]"]
    assert len(source["contract_rules"]) == 5
    for table in ("constants", "structures"):
        assert len(source[table]) == 2 and source[table] == lib[table]
    for table in ("structure_bindings", "structure_layouts", "structure_types"):
        assert len(lib[table]) == 1
    inventory = graph["inventory"]
    selected = {call["qualified_interface"]: impl for _, _, call, impl in inventory["requirements"]}
    # The retained nominal File declaration requires disposal even with no
    # user-authored call. Only the destructor body issues the close.
    dispose, close = selected["stdlib.File.dispose"], selected["syscalls.close"]
    assert dispose in lib["functions"]
    assert not any(call["qualified_interface"] == "stdlib.File.dispose" for (_, call), _ in inventory["links"])
    assert any(body == dispose and impl == close for (body, _), impl in inventory["links"])
    assert "syscalls.read" not in selected
    assert {(r["importer"], r["library"]) for r in inputs["resolved_dependencies"]} == {
        (name, "stdlib"), ("stdlib", "syscalls"), ("syscalls", "builtin")}
    return dispose, close


def cleanup(binary, work):
    sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "tools/bootstrap"))
    import regenerate_linux_io as io
    from bootstrap_current_dependency_e2e import HELLO, author_hello, check_hello

    def inspect(c, hello, expected=None):
        report = c.call("verify_workspace", {**scope(opened(c, HELLO)), "run_process_cases": True})
        built = io.build(c, hello, False, expected)
        check_hello(c, hello, "a" * 64, "O0", built)
        inputs = built["build_inputs"]
        return report, inputs, check_cleanup(report, inputs, HELLO)

    with session(binary, work / "file") as c:
        review = json.loads(io.REVIEW.read_text(encoding="utf-8"))
        builtin = io.author_builtin(c, review["descriptor_catalog"])
        provider, _ = io.author_syscalls(c, builtin, review, json.loads(io.LSEEK_REVIEW.read_text(encoding="utf-8")))
        stdlib = io.author_stdio(c, provider, review)
        hello, _, _ = author_hello(c, stdlib)
        before, inputs, pins = inspect(c, hello)
    with session(binary, work / "file-cold") as c:
        for p in (builtin, provider, stdlib, hello):
            restored = c.call("import_package", {"path": p["package_path"]})
            assert restored["version_hash"] == p["version_hash"]
        cold, replay, (dispose, close) = inspect(c, hello, inputs)
        assert pins == (dispose, close) and inputs == replay
        assert selection(before) == selection(cold)
        refused = c.call("apply_change_set", {
            **scope(opened(c, "stdlib")), "idempotency_key": "dispose",
            "operations": [{"op": "unbind", "name": "stdlib.File.dispose",
                            "expected_implementation": dispose, **LINUX}]}, succeeds=False)
        assert "missing selected File cleanup" in refused["message"], refused
        removed = publish(c, apply(c, opened(c, "syscalls"), "close", {
            "op": "unbind", "name": "syscalls.close", "expected_implementation": close, **LINUX}))
        blocked = c.call("build_package", {"package_name": HELLO, "target": TARGET}, succeeds=False)
        assert blocked["code"] == "MissingDependency" and HELLO + " -> stdlib -> syscalls" in blocked["message"]
        rejected = c.call("apply_change_set", {**scope(opened(c, "stdlib")), "idempotency_key": "repin",
                          "operations": [pin(removed)]}, succeeds=False)
        assert "syscalls.close" in rejected["message"] and rejected["code"] == "ValidationFailed"
        return dict(before=before, cold=cold, inputs=inputs, refused=refused, blocked=blocked, rejected=rejected)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--evidence", type=Path)
    args = parser.parse_args()
    binary = args.binary.resolve(strict=True)
    with TemporaryDirectory() as tmp:
        result = {"platforms": platforms(binary, Path(tmp)), "cleanup": cleanup(binary, Path(tmp))}
        print(result["platforms"]["current"]["refinement_contexts"], result["cleanup"]["inputs"]["capability_graph_digest"])
        if args.evidence:
            args.evidence.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
