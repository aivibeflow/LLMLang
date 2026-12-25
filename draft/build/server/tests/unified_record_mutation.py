"""Exercise explicit record ownership, old state and write boundaries through MCP."""
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

from unified_invariant_constructor import (
    BODY, TARGET, apply, constructor, create, declarations, digest, field, layout,
    public_function, run_native_witness, scope, session,
)

COPY = """{
    let previous = dest.low;
    dest.low = source.low;
    dest.high = source.high;
    return previous;
}"""
SWAP = """{
    let low = source.low;
    let high = source.high;
    source.low = dest.low;
    source.high = dest.high;
    dest.low = low;
    dest.high = high;
    return low;
}"""


def operation(base, name, body=COPY, method="replace", mode="shared", result="I64"):
    ids = base["identities"]
    record = '{"struct_impl_hash":"' + ids["range"] + '"}'
    exclusive = '{"borrow":"exclusive","type":' + record + '}'
    source = record if mode == "owned" else '{"borrow":"' + mode + '","type":' + record + '}'
    signature = f'(source: {source}, dest: {exclusive}) -> {record if result == "owned" else result}'
    ops = public_function(name, method, signature, body)
    ops[0]["provided_contract"] = ops[1]["public_contract"] = ids["plain"]
    ops[0].update(TARGET)
    ops[2].update(TARGET)
    return ops


def changed_selection(client):
    base = layout(client, "selected")
    good = apply(client, base, "good", operation(base, "selected"))
    assert client.call("verify_workspace", scope(good))["report"]["ok"]
    changed = operation(base, "selected", COPY.replace("source.high", "previous"))
    changed[2]["expected_implementation"] = good["identities"]["replace"]
    bad = apply(client, good, "change", changed)
    new = bad["identities"]["replace"]
    assert new != good["identities"]["replace"]
    report = client.call("verify_workspace", scope(bad))
    assert not report["report"]["ok"], report
    assert any(c["status"] == "REJECTED" and c["implementation_hash"] == new
               for c in report["report"]["report"]["state_mutation_checks"]), report
    assert client.call("commit_workspace", scope(bad), succeeds=False)["code"] == "VerificationFailed"


def transitions(client):
    for name, value, expected in [("restored", "old", True), ("changed", "source.low", False)]:
        definitions = declarations(name)
        definitions[1]["rules"].append({
            "kind": "transition", "check_boundary": "operation_exit",
            "predicate": {"op": "binary", "operator": "eq",
                          "left": dict(field("low"), state="before"),
                          "right": dict(field("low"), state="after")},
        })
        base = apply(client, create(client, name), "layout", definitions)
        body = f"""{{ let old = dest.low; dest.low = source.low;
                     dest.low = {value}; dest.high = {value}; }}"""
        draft = apply(client, base, "transition", operation(base, name, body, result="Unit"))
        report = client.call("verify_workspace", scope(draft))
        assert report["report"]["ok"] == expected, report
        checks = report["report"]["report"]["state_mutation_checks"]
        [transition] = [c for c in checks if c["rule_kind"] == "transition"]
        assert transition["status"] == ("VERIFIED" if expected else "REJECTED"), transition
        assert transition["parameter_index"] == 1
        if expected:
            package = client.call("commit_workspace", scope(draft))
            client.call("build_package", {"package_name": name, "target": "linux-x86_64"})
        else:
            assert client.call("commit_workspace", scope(draft), succeeds=False)["code"] == "VerificationFailed"


def result_checks(client, work):
    for name, actual, expected, failed in [
        ("updated", "x", "x", None),
        ("wrongclaim", "x", "y", "record_result_checks"),
        ("wrongstate", "y", "y", "state_mutation_checks"),
    ]:
        definitions = declarations(name)
        definitions[1]["rules"] = definitions[1]["rules"][:1]
        definitions[1]["state_signature"]["roles"][0]["shape"]["fields"] = [
            {"path": [k], "type": "U64"} for k in ("low", "high")]
        definitions[2]["fields"] = [{"name": k, "type": "U64"} for k in ("low", "high")]
        base = apply(client, create(client, name), "layout", definitions)
        record = '{"struct_impl_hash":"' + base["identities"]["range"] + '"}'
        signature = f'(x: U64, p: {record}, y: U64) -> {record}'
        ops = public_function(name, "update", signature,
                              f"{{ p.low = y; p.low = x; p.high = {actual}; return p; }}")
        ops[0].update(TARGET)
        ops[2].update(TARGET)
        make = public_function(name, "make", f'(x: U64) -> {record}',
                               '{ Record_' + base["identities"]["range"] + ' { low: x, high: x } }')
        make[0]["provided_contract"] = make[1]["public_contract"] = base["identities"]["plain"]
        make[0].update(TARGET)
        make[2].update(TARGET)
        draft = apply(client, base, "update", [
            {"op": "put_contract", "id": "plain", "rules": [
                {"kind": "ensures", "predicate": f"record_result(low = x, high = {expected})"}]},
            *make, *ops,
        ])
        report = client.call("verify_workspace", scope(draft))
        assert report["report"]["ok"] == (failed is None), report
        for section, count in [("record_result_checks", 2), ("state_mutation_checks", 1)]:
            checks = report["report"]["report"][section]
            assert len(checks) == count, report
            assert all(c["status"] == ("REJECTED" if failed == section else "VERIFIED") for c in checks), checks
        if failed:
            assert client.call("commit_workspace", scope(draft), succeeds=False)["code"] == "VerificationFailed"
            continue
        package = client.call("commit_workspace", scope(draft))
        for level in [0, 3]:
            built = client.call("build_package", {"package_name": name,
                                                  "target": "linux-x86_64", "optimize": bool(level)})
            make, update = (built["exports"][name + "." + n] for n in ("make", "update"))
            run_native_witness(work, built, level, "updated", f"""
fn main() {{
    let p = llmlang_native::{make}(15);
    let q = llmlang_native::{update}(u64::MAX, p, 0);
    assert_eq!((q.low, q.high), (u64::MAX, u64::MAX));
}}""")


def exercise(server, work):
    with session(server, work / "author") as client:
        base = layout(client, "points")
        ids = base["identities"]
        ops = constructor(base, "points", BODY)
        ops += operation(base, "points")
        ops += operation(base, "points", SWAP, "swap", "exclusive")
        ops += operation(base, "points", COPY.replace("return previous;", "return source;"),
                         "transfer", "owned", "owned")
        draft = apply(client, base, "publish", ops)
        report = client.call("verify_workspace", scope(draft))
        assert report["report"]["ok"], report
        checks = report["report"]["report"]["state_mutation_checks"]
        assert len(checks) == 12 and all(c["status"] == "VERIFIED" for c in checks), checks
        assert all(c["contract_hash"] == ids["state"] and c["type_hash"] == ids["type"]
                   and c["layout_hash"] == ids["layout"] for c in checks)
        assert [c["parameter_index"] for c in checks if c["implementation_hash"] == draft["identities"]["swap"]
                and c["check_boundary"] == "operation_exit"] == [0, 1]
        assert client.call("verify_workspace", scope(draft))["report"]["report"]["state_mutation_checks"] == checks
        for op in [
            {"op": "unbind", "name": "points.replace", "expected_implementation": draft["identities"]["swap"], **TARGET},
            {"op": "bind_structure", "name": "points.Range", "structure": ids["range"],
             "expected_structure": "e"*64, **TARGET},
        ]:
            stale = apply(client, draft, "stale" + op["op"], [op], succeeds=False)
            assert stale["code"] == "Conflict", stale
        assert client.call("inspect_workspace", {"workspace_id": draft["workspace_id"]})["revision"] == draft["revision"]
        package = client.call("commit_workspace", scope(draft))
        read = {"package_name": "points", "mode": "raw"}
        functions = client.call("inspect_spg", read)["tables"]["functions"]
        row = functions[draft["identities"]["swap"]]
        assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"])
        for label, body, mode, result in [
            ("shared", SWAP, "shared", "I64"),
            ("alias", COPY.replace("let previous", "let alias = dest; let previous"), "shared", "I64"),
            ("method", COPY.replace("source.low", "source.low()"), "shared", "I64"),
            ("wrongfield", COPY.replace("source.low", "source.other"), "shared", "I64"),
            ("mismatch", COPY.replace("source.low", "source.tag"), "shared", "I64"),
            ("drop", COPY, "owned", "I64"),
            ("escape", COPY.replace("return previous;", "return source;"), "shared", "owned"),
            ("wrongresult", COPY, "shared", "Bool"),
        ]:
            base = layout(client, label)
            failure = apply(client, base, label, operation(base, label, body, mode=mode, result=result), succeeds=False)
            assert failure["code"] in ("ValidationFailed", "InvalidArguments", "UnsupportedProfile"), failure
        for name, body, boundary in [
            ("independent", COPY.replace("source.high", "previous"), "operation_exit"),
            ("unready", COPY.replace("dest.low =", "dest.ready = false; dest.ready = true; dest.low ="), "write"),
        ]:
            base = layout(client, name)
            bad = apply(client, base, "bad", operation(base, name, body))
            rejected = client.call("verify_workspace", scope(bad))
            assert not rejected["report"]["ok"], rejected
            failures = [c for c in rejected["report"]["report"]["state_mutation_checks"] if c["status"] != "VERIFIED"]
            assert len(failures) == 1 and failures[0]["check_boundary"] == boundary, failures
            assert client.call("commit_workspace", scope(bad), succeeds=False)["code"] == "VerificationFailed"
        for name, count in [("nolayout", 3), ("notype", 4)]:
            base = apply(client, create(client, name), "decl", declarations(name)[:count])
            rejected = apply(client, base, "bad", operation(base, name), succeeds=False)
            assert "missing exact record mutation layout" in rejected["message"], rejected
        base = layout(client, "stale")
        ops = operation(base, "stale")
        for op in ops[:2]:
            op["signature"] = op["signature"].replace(base["identities"]["range"], ids["range"], 1)
        failure = apply(client, base, "stale-pin", ops, succeeds=False)
        assert ids["range"] in failure["message"], failure
        parent = layout(client, "derived")
        child = {"op": "put_structure", "id": "child", "name": "derived.Child", "fields": [],
                 "parents": [{"name": "base", "struct_impl_hash": ids["range"]}], "copy_policy": "forbidden"}
        missing = apply(client, parent, "stale-parent", [child], succeeds=False)
        assert ids["range"] in missing["message"], missing
        child["parents"][0]["struct_impl_hash"] = parent["identities"]["range"]
        derived = apply(client, parent, "pinned-parent", [child])
        ops = operation(parent, "derived")
        for op in ops[:2]:
            op["signature"] = op["signature"].replace(parent["identities"]["range"], derived["identities"]["child"])
        refused = apply(client, derived, "implicit-parent", ops, succeeds=False)
        assert "plain record" in refused["message"], refused
        changed_selection(client)
        transitions(client)
        result_checks(client, work)
    for backend in ["file", "sqlite"]:
        with session(server, work / backend, backend) as client:
            assert client.call("import_package", {"path": package["package_path"]})["version_hash"] == package["version_hash"]
            assert client.call("inspect_spg", read)["tables"]["functions"] == functions
            for level in [0, 3]:
                built = client.call("build_package", {"package_name": "points", "target": "linux-x86_64",
                                                      "optimize": bool(level)})
                make, replace, swap, transfer = (built["exports"]["points." + n]
                                                for n in ("make", "replace", "swap", "transfer"))
                prefix = f"""fn main() {{
    let mut a = llmlang_native::{make}(i64::MIN, 0);
    let mut b = llmlang_native::{make}(i64::MAX, 1);
"""
                run_native_witness(work, built, level, "mutation", prefix + f"""
    assert_eq!(llmlang_native::{swap}(&mut a, &mut b), i64::MIN);
    assert_eq!((a.low, a.high, b.low, b.high), (i64::MAX, i64::MAX, i64::MIN, i64::MIN));
    assert_eq!(llmlang_native::{replace}(&a, &mut b), i64::MIN);
    assert_eq!((b.low, b.high), (i64::MAX, i64::MAX));
    let moved = llmlang_native::{transfer}(a, &mut b);
    assert_eq!((moved.low, moved.high, moved.ready, moved.tag), (i64::MAX, i64::MAX, true, i8::MIN));
}}""")
                run_native_witness(work, built, level, "alias", prefix + f"""
    llmlang_native::{replace}(&a, &mut a);
}}""", expected_error="cannot borrow")
                run_native_witness(work, built, level, "moved", prefix + f"""
    llmlang_native::{transfer}(a, &mut b);
    let _old = a.low;
}}""", expected_error="use of moved value")


if __name__ == "__main__":
    with TemporaryDirectory() as directory:
        exercise(Path(sys.argv[1]).resolve(), Path(directory))
