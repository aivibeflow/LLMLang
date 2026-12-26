"""Verify and execute flat invariant-bearing constructors over unified HTTP MCP."""
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

from mcp_e2e import check_parameterized_constructors, local, scope
from unified_duplicates_e2e import create, session
from unified_size_spelling_e2e import apply, digest, public_function
from unified_stdlib_vector_e2e import run_native_witness

TARGET = {"arch": "x86_64", "os": "linux"}
ABI = {"abi": "linux-x86_64-sysv", "version": 1}


def field(name):
    return {"op": "field", "role": "self", "state": "current", "path": [name]}


def declarations(name):
    fields = [("low", "I64"), ("high", "I64"), ("ready", "Bool"), ("tag", "I8")]
    shape = {"fields": [{"path": [key], "type": kind} for key, kind in fields]}
    rules = [
        {"kind": "invariant", "check_boundary": "operation_exit",
         "predicate": {"op": "binary", "operator": "eq", "left": field("low"), "right": field("high")}},
        {"kind": "invariant", "check_boundary": "write", "predicate": field("ready")},
    ]
    return [
        {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "put_state_contract", "id": "state", "kind": "structure",
         "state_signature": {"roles": [{"name": "self", "shape": shape}]}, "rules": rules},
        {"op": "put_structure", "id": "range", "name": f"{name}.Range", "parents": [],
         "fields": [{"name": key, "type": kind} for key, kind in fields],
         "copy_policy": "forbidden", "contract_hash": local("state")},
        {"op": "put_structure_layout", "id": "layout", "structure": local("range"),
         "target_abi_profile": ABI, "fields": []},
        {"op": "put_structure_type", "id": "type", "layout": local("layout")},
    ]


def layout(client, name):
    return apply(client, create(client, name), "layout", declarations(name))


def constructor(workspace, name, body, method="make"):
    ids = workspace["identities"]
    pin = ids["range"]
    signature = f'(x: I64, y: I64) -> {{"struct_impl_hash":"{pin}"}}'
    ops = public_function(name, method, signature, body.replace("PIN", pin))
    ops[0]["provided_contract"] = ops[1]["public_contract"] = ids["plain"]
    ops[0].update(TARGET)
    ops[2].update(TARGET)
    return ops


BODY = """{
    let copy = x;
    let tag = -128i8;
    let point = Record_PIN { high: copy, low: x, ready: true, tag: tag };
    return point;
}"""


def historical(server, work):
    """Replay the earlier state constructor path, preserving its own identities."""
    with session(server, work / "historical") as client:
        workspace = client.call("create_package", {"name": "points", "language_version": "2.5.8.1.1"})
        source = """{
            let copy = x;
            let tag = -128i8;
            record::points::Range { high: copy, low: x, ready: true, tag: tag }
        }"""
        draft = apply(client, workspace, "old", [
            {"op": "set_version", "version": "1", "expected_version": None},
            *declarations("points")[:3],
            {"op": "bind_structure", "name": "points.Range", "structure": local("range"),
             "expected_structure": None},
            {"op": "put_function", "id": "make", "signature": "(x: I64, y: I64) -> Structure<points.Range>",
             "canonical_body": source, "provided_contract": local("plain")},
            {"op": "put_interface", "id": "api", "name": "make", "public_contract": local("plain")},
            {"op": "bind", "interface": local("api"), "implementation": local("make"),
             "expected_implementation": None},
        ])
        report = client.call("verify_workspace", scope(draft))
        assert report["report"]["ok"], report
        checks = report["report"]["report"]["state_construction_checks"]
        assert len(checks) == 2 and all(c["status"] == "VERIFIED" for c in checks), checks
        old = client.call("commit_workspace", scope(draft))
        return {level: client.call("build_package", {"snapshot_id": old["snapshot_id"],
                                                     "target": "linux-x86_64", "optimize": bool(level)})
                for level in (0, 3)}


def combined_checks(client):
    """A valid field mapping cannot excuse bad state, or vice versa."""
    for name, actual, expected, fails in [
        ("both", "x", "x", None),
        ("badresult", "x", "y", "record_result_checks"),
        ("badstate", "y", "y", "state_construction_checks"),
    ]:
        shape = {"fields": [{"path": [k], "type": "U64"} for k in ("low", "high")]}
        layout = apply(client, create(client, name), "layout", [
            {"op": "put_state_contract", "id": "state", "kind": "structure",
             "state_signature": {"roles": [{"name": "self", "shape": shape}]},
             "rules": [{"kind": "invariant", "check_boundary": "operation_exit",
                        "predicate": {"op": "binary", "operator": "eq",
                                      "left": field("low"), "right": field("high")}}]},
            {"op": "put_structure", "id": "pair", "name": f"{name}.Pair", "parents": [],
             "fields": [{"name": k, "type": "U64"} for k in ("low", "high")],
             "copy_policy": "copyable", "contract_hash": local("state")},
            {"op": "put_structure_layout", "id": "layout", "structure": local("pair"),
             "target_abi_profile": ABI, "fields": []},
            {"op": "put_structure_type", "id": "type", "layout": local("layout")},
        ])
        pin = layout["identities"]["pair"]
        signature = f'(x: U64, y: U64) -> {{"struct_impl_hash":"{pin}"}}'
        ops = public_function(name, "make", signature,
                              f"{{ Record_{pin} {{ low: x, high: {actual} }} }}")
        ops[0].update(TARGET)
        ops[2].update(TARGET)
        draft = apply(client, layout, "construct", [
            {"op": "put_contract", "id": "plain", "rules": [
                {"kind": "ensures", "predicate": f"record_result(low = x, high = {expected})"},
            ]}, *ops,
        ])
        response = client.call("verify_workspace", scope(draft))
        report = response["report"]["report"]
        for section, count in [("record_result_checks", 2), ("state_construction_checks", 1)]:
            rows = report[section]
            assert len(rows) == count, report
            if section == fails:
                assert any(row["status"] == "REJECTED" for row in rows), report
            else:
                assert all(row["status"] == "VERIFIED" for row in rows), report
        assert response["report"]["ok"] == (fails is None)
        from unified_parameter_discovery import query, exact
        rows = query(client,scope(draft),[exact("U64")]*2,runtime_profile="auto")["matches"]
        assert [r["impl_hash"] for r in rows] == ([] if fails else [draft["identities"]["make"]]),rows
        client.call("commit_workspace", scope(draft), succeeds=fails is None)
        if not fails:
            client.call("build_package", {"package_name": name, "target": "linux-x86_64"})


def parameterized(client):
    """Replay mcp_e2e.check_parameterized_constructors under the unified profile."""
    for kind in ("I64", "U64"):
        for copy in (False, True):
            name = "account_" + kind.lower() + ("_copy" if copy else "")
            base = apply(client, create(client, name), "account", [
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_state_contract", "id": "nonnegative", "kind": "structure",
                 "state_signature": {"roles": [{"name": "self", "shape": {
                     "fields": [{"path": ["balance"], "type": kind}]}}]},
                 "rules": [{"kind": "invariant", "check_boundary": "operation_exit",
                            "predicate": {"op": "binary", "operator": "ge", "left": field("balance"),
                                          "right": {"op": "int", "value": 0}}}]},
                {"op": "put_structure", "id": "account", "name": f"{name}.Account", "parents": [],
                 "fields": [{"name": "balance", "type": kind}], "copy_policy": "copyable",
                 "contract_hash": local("nonnegative")},
                {"op": "put_structure_layout", "id": "layout", "structure": local("account"),
                 "target_abi_profile": ABI, "fields": []},
                {"op": "put_structure_type", "id": "type", "layout": local("layout")},
            ])
            pin = base["identities"]["account"]
            signature = f'(amount: {kind}) -> {{"struct_impl_hash":"{pin}"}}'
            setup = "let balance = amount; " if copy else ""
            initializer = "balance" if copy else "balance: amount"
            ops = public_function(name, "make", signature,
                                  f"{{ {setup}Record_{pin} {{ {initializer} }} }}")
            ops[0]["provided_contract"] = ops[1]["public_contract"] = base["identities"]["plain"]
            ops[0].update(TARGET)
            ops[2].update(TARGET)
            candidate = apply(client, base, "make", ops)
            for _ in range(2):
                report = client.call("verify_workspace", scope(candidate))
                check, = report["report"]["report"]["state_construction_checks"]
                assert check["status"] == ("VERIFIED" if kind == "U64" else "REJECTED"), check
                if kind == "I64":
                    assert check["arguments"]["amount"] < 0
                    assert check["state"]["balance"] == check["arguments"]["amount"]
            client.call("commit_workspace", scope(candidate), succeeds=kind == "U64")


def exercise(server, work):
    with session(server, work / "existing") as client:
        check_parameterized_constructors(client)
    old = historical(server, work)
    with session(server, work / "author") as client:
        name = "points"
        base = layout(client, name)
        ids = base["identities"]
        for label, body in [
            ("type", BODY.replace("-128i8", "127u8")),
            ("range", BODY.replace("-128i8", "-129i8")),
            ("move", BODY.replace("return point;", "let again = point; return point;")),
            ("alias", BODY.replace("let copy", "let mut copy")),
            ("missing", BODY.replace("low: x,", "")),
            ("duplicate", BODY.replace("low: x", "high: x")),
            ("cast", BODY.replace("high: copy", "high: copy as U64")),
            ("wrong-pin", BODY.replace("PIN", "a" * 64)),
        ]:
            failure = apply(client, base, label, constructor(base, name, body), succeeds=False)
            assert failure["code"] in ("ValidationFailed", "InvalidArguments", "UnsupportedProfile"), failure
        wrong = constructor(base, name, BODY)
        wrong[0].update(arch="aarch64", os="macos")
        wrong[2].update(arch="aarch64", os="macos")
        rejected = apply(client, base, "wrong-target", wrong, succeeds=False)
        assert "Linux x86-64 scope" in rejected["message"], rejected
        unrelated = constructor(base, name, BODY)
        unrelated[0]["provided_contract"] = local("unrelated")
        rejected = apply(client, base, "wrong-contract", [
            {"op": "put_contract", "id": "unrelated", "rules": [{"kind": "ensures", "predicate": "true"}]},
            *unrelated,
        ], succeeds=False)
        assert "record_result" in rejected["message"], rejected
        assert client.call("inspect_workspace", {"workspace_id": base["workspace_id"]})["revision"] == base["revision"]
        moved = constructor(base, name, BODY)
        ordered = constructor(base, name, BODY.replace("high: copy, low: x", "low: x, high: copy"), "ordered")
        draft = apply(client, base, "construct", moved + ordered)
        first = draft["identities"]["make"]
        second = draft["identities"]["ordered"]
        assert first != second
        report = client.call("verify_workspace", scope(draft))
        assert report["report"]["ok"], report
        checks = report["report"]["report"]["state_construction_checks"]
        assert len(checks) == 4 and all(c["status"] == "VERIFIED" for c in checks), checks
        assert {c["implementation_hash"] for c in checks} == {first, second}
        assert all(c["contract_hash"] == ids["state"] for c in checks)
        assert all(c["type_hash"] == ids["type"] and c["layout_hash"] == ids["layout"] for c in checks)
        replay = client.call("verify_workspace", scope(draft))
        assert replay["report"]["report"]["state_construction_checks"] == checks, replay
        package = client.call("commit_workspace", scope(draft))
        read = {"package_name": name, "mode": "raw"}
        tables = client.call("inspect_spg", read)["tables"]
        row = tables["functions"][first]
        assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"])
        statements = row["semanticBody"]["body"]["statements"]
        assert statements[2]["initializer"]["type_hash"] == ids["type"]
        assert [f["name"] for f in statements[2]["initializer"]["fields"]] == ["high", "low", "ready", "tag"]
        assert statements[-1]["value"] == {"kind": "binding", "id": 4}
        for label, body in [("independent", BODY.replace("high: copy", "high: y")),
                            ("unready", BODY.replace("ready: true", "ready: false"))]:
            invalid = layout(client, label)
            bad = apply(client, invalid, "invalid", constructor(invalid, label, body))
            rejected = client.call("verify_workspace", scope(bad))
            assert not rejected["report"]["ok"], rejected
            assert any(f["kind"] == "state-invariant-on-construction" for f in rejected["failures"]), rejected
            failure = client.call("commit_workspace", scope(bad), succeeds=False)
            assert failure["code"] == "VerificationFailed", failure
            client.call("build_package", {"package_name": label, "target": "linux-x86_64"}, succeeds=False)
        deferred = declarations("deferred")
        deferred[1]["state_signature"]["compatibility"] = "runtime"
        staged = apply(client, create(client, "deferred"), "deferred", deferred)
        blocked = apply(client, staged, "construct", constructor(staged, "deferred", BODY), succeeds=False)
        assert "static structure invariants" in blocked["message"], blocked
        combined_checks(client)
        parameterized(client)
    for backend in ["file", "sqlite"]:
        restored(server, work, backend, name, package, read, first, row, old)


def restored(server, work, backend, name, package, read, first, row, old):
    with session(server, work / backend, backend) as client:
        imported = client.call("import_package", {"path": package["package_path"]})
        assert imported["version_hash"] == package["version_hash"]
        assert client.call("inspect_spg", read)["tables"]["functions"][first] == row
        for level in [0, 3]:
            artifact = client.call("build_package", {"package_name": name, "target": "linux-x86_64",
                                                      "optimize": bool(level)})
            # The two native libraries share a Rust crate name. Execute them
            # independently and compare the exact observations at both levels.
            observations = []
            for label, built in [("legacy", old[level]), ("unified", artifact)]:
                make = built["exports"]["points.make"]
                output = work / (label + str(level))
                run_native_witness(work, built, level, label, f"""
fn main() {{
    let mut observed = Vec::new();
    for x in [i64::MIN, -1, 0, i64::MAX] {{
        let p = llmlang_native::{make}(x, 13);
        assert_eq!((p.low, p.high, p.ready, p.tag), (x, x, true, i8::MIN));
        observed.extend_from_slice(&p.low.to_le_bytes());
        observed.extend_from_slice(&p.high.to_le_bytes());
        observed.extend_from_slice(&[p.ready as u8, p.tag as u8]);
    }}
    std::fs::write(r"{output}", observed).unwrap();
}}""")
                observations.append(output.read_bytes())
            assert observations[0] == observations[1]


if __name__ == "__main__":
    with TemporaryDirectory() as directory:
        exercise(Path(sys.argv[1]).resolve(), Path(directory))
