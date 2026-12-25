"""Check independent caller/provider proofs and selected startup after a transitive repin."""

import argparse
import json
import shutil
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

from mcp_e2e import local, scope
from unified_cycle_e2e import apply, publish, verify
from unified_duplicates_e2e import create, session
from unified_stdlib_vector_e2e import run_native_witness

BASE, RELAY, ROOT = "storage_owner", "storage_relay", "storage_user"
TARGET = "linux-x86_64"
RULE = {"op": "put_contract", "id": "positive", "rules": [{"kind": "ensures", "predicate": "result >= 1"}]}
FUNCTION = {"op": "put_function", "id": "body", "signature": "() -> I32"}
BIND = {"op": "bind", "interface": local("api"), "implementation": local("body"), "expected_implementation": None}


def interface(owner):
    return {"op": "put_interface", "id": "api", "signature": "() -> I32", "name": owner + ".value",
            "public_contract": local("positive")}


def storage(name, structure, value):
    return {"op": "put_static_variable", "id": name, "name": name, "structure": structure,
            "canonical_initializer": f"State {{ n: {value} }}"}


def pin(provider):
    return {"op": "put_import", "type": "native_package", "library": provider["package_name"],
            "version": provider["version_hash"]}


def opened(client, name):
    return client.call("open_workspace", {"package_name": name})


def base(client):
    w = apply(client, create(client, BASE), "base", RULE, interface(BASE),
              {"op": "put_structure", "id": "state", "name": BASE + ".State", "parents": [],
               "copy_policy": "copyable", "fields": [{"name": "n", "type": "I8"}]},
              storage("counter", local("state"), 12),
              {**FUNCTION, "provided_contract": local("positive"), "canonical_body": "{ return 7i32; }"}, BIND)
    return publish(client, w), w["identities"]


def linked(client, owner, provider):
    slot = provider["package_name"]
    w = apply(client, create(client, owner), "retain", RULE, interface(slot), pin(provider))
    positive = w["identities"]["positive"]
    sig = "() -> I32"
    ops = [{**FUNCTION, "signature": sig, "provided_contract": positive,
            "canonical_body": f"{{ return {slot}::value(); }}"},
           {**interface(owner), "signature": sig, "public_contract": positive,
            "name": owner + ".value"}, BIND]
    w = apply(client, w, "caller", *ops)
    report = verify(client, w)
    return publish(client, w), report


def build(client, code, expected=None):
    request = {"package_name": ROOT, "target": TARGET, "optimize": False}
    if expected:
        request["expected_build_inputs"] = expected
    built = client.call("build_package", request)
    symbol = built["exports"][ROOT + ".value"]
    with TemporaryDirectory() as tmp:
        run_native_witness(Path(tmp), built, 0, "selected",
                           f"fn main() {{assert_eq!(llmlang_native::{symbol}().unwrap(), {code});}}")
    return built["build_inputs"]


def proof(report):
    one, = report["report"]["report"]["checks"]
    assert one["body"] == one["refinement"] == "verified"
    return one


def contexts(report):
    gate = report["dependency_upgrade"]
    assert gate["ok"] and not gate["failures"]
    targets = gate["lifecycle_contexts"]
    assert len(targets) == 14 and {"x86_64-linux", "aarch64-macos", "x86_64-macos"} <= targets.keys()
    assert len(set(targets.values())) == len(targets)
    for row in gate["checks"]:
        assert row["status"] == "VERIFIED" and not row["assumptions"]
        assert row["required_contract_hash"] == row["candidate_contract_hash"]
        assert row["implementation_proof"]["backend"] == "Boogie"
        assert "thread_block" in row["source_effects"]["excluded_source_effects"]
    return targets


def selection(report):
    # Imported packages have no previous local verification history.
    return [{k: v for k, v in row.items() if k not in ("previous_version", "previous_imports")}
            for row in report["dependency_upgrade"]["checks"]]


def check_change(before, after, top, warm, old, current, first_slot, second_slot):
    for prior, fresh in [(before, after), (top, warm)]:
        a, b = proof(prior), proof(fresh)
        assert a["impl_hash"] == b["impl_hash"]
        assert a["modular_query_hash"] == b["modular_query_hash"]
        assert {b["body_procedure"], b["refinement_procedure"]} <= set(b["reused_procedures"])
        assert contexts(prior).keys() == contexts(fresh).keys()
        assert all(contexts(prior)[target] != contexts(fresh)[target] for target in contexts(prior))
    for report, inputs, slots in [(top, old, {first_slot}), (warm, current, {first_slot, second_slot})]:
        assert inputs["capability_graph_digest"] == contexts(report)["x86_64-linux"]
        view = report["publication_projection"]["build_closures"]["targets"]["portable"]
        assert view["available"] and not view["package_pin_errors"]
        assert view["lifecycle_feature_requirements"] == ["lang.static.package"]
        assert len(view["initialization_order"]) == len(slots)
        assert set(map(tuple, view["initialization_order"])) == {(f"{BASE}[unified:{BASE}]", x) for x in slots}
        assert {v for ids in view["implementations"].values() for v in ids} == {
            row["impl_hash"] for row in inputs["bindings"]}
        assert len(selection(report)) == 2 * len(contexts(report))
    old_edges = {(c["caller_package"], c["target"]["arch"], c["target"]["os"]): c for c in selection(top)}
    for new in selection(warm):
        prior = old_edges[new["caller_package"], new["target"]["arch"], new["target"]["os"]]
        assert prior["caller_impl_hash"] == new["caller_impl_hash"]
        assert prior["verification_context_hash"] != new["verification_context_hash"]
        changed = new["caller_package"] == RELAY
        assert (prior["impl_hash"] != new["impl_hash"]) == changed
        assert (prior["implementation_proof"]["query_hash"] != new["implementation_proof"]["query_hash"]) == changed
    assert old["version_hash"] == current["version_hash"] and old["imports"] == current["imports"]
    assert old["generated_source_sha256"] != current["generated_source_sha256"]
    assert old["resolved_dependencies"] != current["resolved_dependencies"]


def effect_rollback(binary, work):
    # The relay's VersionHash is unchanged. Only its leaf pin changes.
    # The feature bound belongs to the importer, not the relay.
    with session(binary, work / "effects") as client:
        original, ids = base(client)
        saved = shutil.copytree(original["package_path"], work / "saved")
        relay, _ = linked(client, RELAY, original)
        w = apply(client, create(client, ROOT), "retain", RULE, interface(RELAY), pin(relay))
        root = apply(client, w, "limited",
                     {"op": "put_contract", "id": "bound", "rules": [
                         *RULE["rules"], {"kind": "only_features", "allowed_features": []}]},
                     {**FUNCTION, "provided_contract": w["identities"]["positive"],
                      "canonical_body": f"{{ return {RELAY}::value(); }}"},
                     {**interface(ROOT), "public_contract": local("bound")},
                     {**BIND, "arch": "x86_64", "os": "linux"})
        before = verify(client, root)
        publish(client, root)
        old = build(client, 7)
        assert before["dependency_upgrade"]["feature_contexts"] == old["feature_contexts"]
        changed = apply(client, opened(client, BASE), "wide",
                        {**FUNCTION, "provided_contract": ids["positive"],
                         "canonical_body": "{ let n = 7i64; if n == 7i64 { return 8i32; } else { return 1i32; } }"},
                        {**BIND, "interface": ids["api"], "expected_implementation": ids["body"]})
        updated = publish(client, changed)
        repin = apply(client, opened(client, RELAY), "upgrade", pin(updated))
        errors = {}
        for tool in ("verify_workspace", "commit_workspace"):
            err = client.call(tool, scope(repin), succeeds=False)
            assert "excludes lang.type.i64" in err["message"], err
            assert all(name + "@" in err["message"] for name in (ROOT, RELAY, BASE)), err
            errors[tool] = err
        # Failed admission must not change the live relay or its imports.
        unavailable = client.call("inspect_spg", {"package_name": RELAY, "table": "imports"}, succeeds=False)
        assert unavailable["code"] == "MissingDependency" and original["version_hash"] in unavailable["message"]
        restore = {"path": str(saved), "expected_current": {
            "version_hash": updated["version_hash"], "imports": updated["imports"]}}
        restored = client.call("import_package", restore)
        assert restored["version_hash"] == original["version_hash"]
        assert client.call("import_package", restore, succeeds=False)["code"] == "Conflict"
        table = client.call("inspect_spg", {"package_name": RELAY, "table": "imports"})["tables"]
        assert table["imports"][BASE + ":native_package"]["version"] == original["version_hash"]
        assert build(client, 7, old) == old
        recovered = verify(client, opened(client, ROOT))
        for key in ("feature_contexts", "lifecycle_contexts"):
            assert before["dependency_upgrade"][key] == recovered["dependency_upgrade"][key]
        return dict(errors=errors, inputs=old, rejected=updated, restored=restored)


def file_repin(binary, work):
    # Preserve the reviewed primitive publication. The wrapper package
    # acquires one extra export, leaving all transferred functions intact.
    sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "tools/bootstrap"))
    import regenerate_linux_io as io

    with session(binary, work / "stdio") as client:
        review = json.loads(io.REVIEW.read_text(encoding="utf-8"))
        seek = json.loads(io.LSEEK_REVIEW.read_text(encoding="utf-8"))
        builtin = io.author_builtin(client, review["descriptor_catalog"])
        provider, _ = io.author_syscalls(client, builtin, review, seek)
        stdlib = io.author_stdio(client, provider, review)
        before = verify(client, opened(client, "stdlib"))
        old = io.build(client, stdlib, False)
        witness = io.observe_stderr(work, old, "O0")
        change = apply(client, opened(client, "syscalls"), "extra-export", io.PLAIN,
                       *io.public_function("syscalls", "context_probe", "() -> I32", "{ return 1i32; }"))
        updated = publish(client, change)
        assert provider["version_hash"] != updated["version_hash"]
        assert provider["imports"] == updated["imports"]
        repin = apply(client, opened(client, "stdlib"), "file-repin", pin(updated))
        after = verify(client, repin)
        current = publish(client, repin)
        assert stdlib["version_hash"] == current["version_hash"]
        assert current["imports"] == {"syscalls:native_package": updated["version_hash"]}
        built = io.build(client, current, False)
        assert io.observe_stderr(work, built, "O0") == witness
        stale = client.call("build_package", {"package_name": "stdlib", "target": TARGET,
                            "expected_build_inputs": old["build_inputs"]}, succeeds=False)
        assert stale["code"] == "MissingDependency", stale
    with session(binary, work / "stdio-cold") as client:
        for package in (builtin, updated, current):
            imported = client.call("import_package", {"path": package["package_path"]})
            assert imported["version_hash"] == package["version_hash"]
        cold = verify(client, opened(client, "stdlib"))
        restored = io.build(client, current, False, built["build_inputs"])
        assert restored["build_inputs"] == built["build_inputs"]
        assert io.observe_stderr(work, restored, "O0") == witness
        assert selection(cold) == selection(after)
        assert cold["dependency_upgrade"]["lifecycle_contexts"] == after["dependency_upgrade"]["lifecycle_contexts"]
        # Keeping the syscall implementation is insufficient when the
        # reviewed primitive publication itself changes.
        change = apply(client, opened(client, "builtin"), "extra-raw-export", io.PLAIN,
                       *io.public_function("builtin", "context_probe", "() -> I32", "{ return 1i32; }"))
        raw = publish(client, change)
        assert raw["version_hash"] != builtin["version_hash"]
        refused = client.call("apply_change_set", {
            **scope(opened(client, "syscalls")), "idempotency_key": "wrong-raw", "operations": [pin(raw)]
        }, succeeds=False)
        assert refused["code"] == "ValidationFailed" and "reviewed primitive publication" in refused["message"]
    check_file(before, after, old["build_inputs"], built["build_inputs"])
    return dict(before=before, after=after, cold=cold, old=old["build_inputs"],
                current=built["build_inputs"], stale=stale, witness=witness, refused=refused, raw=raw)


def check_file(before, after, old, current):
    assert old["capability_graph_digest"] != current["capability_graph_digest"]
    frames = []
    for report, inputs in [(before, old), (after, current)]:
        assert report["dependency_upgrade"]["lifecycle_contexts"] == {
            "x86_64-linux": inputs["capability_graph_digest"]}
        edges = selection(report)
        assert all(row["status"] == "VERIFIED" for row in edges)
        direct = [row for row in edges if row["caller_package"] == "stdlib"]
        assert any(row["qualified_interface"] == "syscalls.close" for row in direct)
        assert all(row["candidate_version"] == inputs["imports"]["syscalls:native_package"] for row in direct)
        loans = {row["qualified_interface"]: row for row in direct if "loan_frame" in row}
        assert loans.keys() == {"syscalls.read", "syscalls.write"}
        for name, row in loans.items():
            frame = row["loan_frame"]
            assert row["implementation_proof"]["status"] == "CHECKED_CONDITIONAL"
            assert row["assumptions"] == ["sha256:" + frame["catalog_digest"]]
            read = name == "syscalls.read"
            assert frame["entry_loan"] == {"buffer_parameter": 1, "extent_parameter": 2,
                "requires": "exclusive_writable_range" if read else "initialized_readable_range"}
            assert frame["transfer"].get("successful_read_frame") == (
                {"kind": "preserve_read_suffix", "buffer_parameter": 1, "count_parameter": 2} if read else None)
            primitive, = [e for e in edges if e["caller_impl_hash"] == row["impl_hash"]]
            assert primitive["qualified_interface"] == "builtin.syscall"
            assert primitive["loan_frame"] == frame
            assert primitive["assumptions"] == [primitive["implementation_proof"]["primitive_contract_hash"]]
        frames.append(loans)
    for name, new in frames[1].items():
        prior = frames[0][name]
        for field in ("caller_impl_hash", "impl_hash", "required_contract_hash", "loan_frame"):
            assert new[field] == prior[field]
        assert new["verification_context_hash"] != prior["verification_context_hash"]
        assert new["implementation_proof"] != prior["implementation_proof"]


def exercise(binary, work):
    with session(binary, work / "source") as client:
        original, ids = base(client)
        relay, before = linked(client, RELAY, original)
        app, top = linked(client, ROOT, relay)
        old = build(client, 7)
        pending = opened(client, ROOT)
        assert contexts(verify(client, pending)) == contexts(top)
        changed = apply(client, opened(client, BASE), "change",
                        storage("extra", ids["state"], -11),
                        {**FUNCTION, "provided_contract": ids["positive"], "canonical_body": "{ return 8i32; }"},
                        {**BIND, "interface": ids["api"], "expected_implementation": ids["body"]})
        updated = publish(client, changed)
        assert original["version_hash"] != updated["version_hash"]
        missing = client.call("build_package", {"package_name": ROOT, "target": TARGET}, succeeds=False)
        assert missing["code"] == "MissingDependency", missing
        repin = apply(client, opened(client, RELAY), "upgrade", pin(updated))
        after = verify(client, repin)
        replacement = publish(client, repin)
        assert relay["version_hash"] == replacement["version_hash"] and relay["imports"] != replacement["imports"]
        conflict = client.call("commit_workspace", scope(pending), succeeds=False)
        assert conflict["code"] == "Conflict" and "verified dependency selections changed" in conflict["message"]
        stale = client.call("build_package", {"package_name": ROOT, "target": TARGET,
                            "expected_build_inputs": old}, succeeds=False)
        assert stale["code"] == "MissingDependency", stale
        warm = verify(client, opened(client, ROOT))
        current = build(client, 8)
        check_change(before, after, top, warm, old, current, ids["counter"], changed["identities"]["extra"])
    with session(binary, work / "cold") as client:
        for package in (updated, replacement, app):
            imported = client.call("import_package", {"path": package["package_path"]})
            assert imported["version_hash"] == package["version_hash"]
        cold = verify(client, opened(client, ROOT))
        assert build(client, 8, current) == current
        assert contexts(cold) == contexts(warm)
        assert selection(cold) == selection(warm)
        assert proof(cold)["modular_query_hash"] == proof(warm)["modular_query_hash"]
        assert not proof(cold).get("reused_procedures")
        assert cold["cache_stats"]["verdicts"]["misses"] > 0
        print(app["version_hash"], len(contexts(cold)), current["capability_graph_digest"])
    return dict(effects=effect_rollback(binary, work), file=file_repin(binary, work),
                missing=missing, conflict=conflict, stale=stale,
                old=old, current=current, before=before, after=after, top=top, warm=warm, cold=cold,
                base=original, relay=relay, app=app, updated=updated, replacement=replacement)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--evidence", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory() as tmp:
        result = exercise(args.binary.resolve(strict=True), Path(tmp))
        if args.evidence:
            args.evidence.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
