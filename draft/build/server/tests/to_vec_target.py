"""Verify an ordinary generic copy from a borrowed sequence to an owned vector."""

from mcp_e2e import apply_request, local, scope
from stdlib_io_packages import (
    EXTEND_FROM_SLICE_BODY, PUSH_VALUE_BODY, TO_VEC_BODY,
    extend_from_slice_declarations, push_value_declarations, to_vec_declarations,
)


VERSION = "2.5.8.1.1"


def check_to_vec(client, builtin_version):
    def author(version, body, *, copy_only=False, extend=None, push=None):
        workspace = client.call("create_package", {"name": "stdlib", "language_version": VERSION})
        return scope(client.call("apply_change_set", apply_request(
            workspace["workspace_id"], 0, version, [
                {"op": "set_version", "version": version, "expected_version": None},
                {"op": "pin_dependency", "name": "builtin", "version": builtin_version,
                 "expected_version": None},
                *to_vec_declarations(body, copy_only=copy_only),
                *(extend_from_slice_declarations(extend) if extend is not None else ()),
                *(push_value_declarations(push) if push is not None else ()),
            ],
        )))

    def check_proof(version, body, mutation, *, copy_only=False):
        exact = author(version, body, copy_only=copy_only)
        verified = client.call("verify_workspace", exact)["report"]
        checks = verified["report"]["sequence_checks"]
        assert verified["ok"] and {row["kind"] for row in checks} == {
            "body_conformance", "public_refinement",
        } and all(row["status"] == "VERIFIED" for row in checks), verified
        package = client.call("commit_workspace", exact)

        repeated_first = author(f"{version}-first", mutation, copy_only=copy_only)
        rejected = client.call("commit_workspace", repeated_first, succeeds=False)
        assert rejected["code"] == "VerificationFailed", rejected
        checks = rejected["verification"]["report"]["report"]["sequence_checks"]
        assert len(checks) == 2 and all(
            row["reason"] == "a verification condition has a countermodel" for row in checks
        ), checks
        return package

    copy_body = TO_VEC_BODY.replace("value::clone(element)", "*element")
    copy_package = check_proof("to-vec-copy", copy_body,
                               copy_body.replace("*element", "value[0]"), copy_only=True)
    package = check_proof("to-vec-clone", TO_VEC_BODY,
                          TO_VEC_BODY.replace("value::clone(element)", "value::clone(&value[0])"))
    duplicate = author("to-vec-extra-effect", TO_VEC_BODY.replace(
        "value::clone(element)", "{ let _ = value::clone(element); value::clone(element) }",
    ))
    rejected = client.call("commit_workspace", duplicate, succeeds=False)
    assert rejected["code"] == "VerificationFailed", rejected

    extend = author("extend-from-slice", TO_VEC_BODY,
                    extend=EXTEND_FROM_SLICE_BODY, push=PUSH_VALUE_BODY)
    verified = client.call("verify_workspace", extend)["report"]
    checks = [
        row for row in verified["report"]["sequence_checks"]
        if row["predicate"] == "appends_clones_in_order(output, source)"
    ]
    assert verified["ok"] and {row["kind"] for row in checks} == {
        "body_conformance", "public_refinement",
    } and all(row["status"] == "VERIFIED" for row in checks), verified
    checks = [
        row for row in verified["report"]["sequence_checks"]
        if row["predicate"] == "moves_to_vector_tail(output, value)"
    ]
    assert {row["kind"] for row in checks} == {
        "body_conformance", "public_refinement",
    } and all(row["status"] == "VERIFIED" for row in checks), checks
    extend_package = client.call("commit_workspace", extend)
    for version, before, after in (
        ("extend-overwrites-prefix", "vector::push(output, value::clone(element))",
         "output[0] = value::clone(element)"),
        ("extend-repeats-first", "value::clone(element)", "value::clone(&source[0])"),
    ):
        started = author(version, TO_VEC_BODY, extend=EXTEND_FROM_SLICE_BODY.replace(before, after))
        rejected = client.call("commit_workspace", started, succeeds=False)
        assert rejected["code"] == "VerificationFailed", rejected
        checks = [
            row for row in rejected["verification"]["report"]["report"]["sequence_checks"]
            if row["predicate"] == "appends_clones_in_order(output, source)"
        ]
        assert len(checks) == 2 and all(
            row["reason"] == "a verification condition has a countermodel" for row in checks
        ), checks

    overwrite = author("push-overwrites-prefix", TO_VEC_BODY, push=PUSH_VALUE_BODY.replace(
        "vector::push(output, value)", "output[0] = value",
    ))
    rejected = client.call("commit_workspace", overwrite, succeeds=False)
    assert rejected["code"] == "VerificationFailed", rejected
    checks = [
        row for row in rejected["verification"]["report"]["report"]["sequence_checks"]
        if row["predicate"] == "moves_to_vector_tail(output, value)"
    ]
    assert len(checks) == 2 and all(
        row["reason"] == "a verification condition has a countermodel" for row in checks
    ), checks

    def build(name, body, *, library=package, succeeds=True):
        workspace = client.call("create_package", {"name": name, "language_version": VERSION})
        edited = client.call("apply_change_set", apply_request(
            workspace["workspace_id"], 0, name, [
                {"op": "set_version", "version": "1", "expected_version": None},
                {"op": "pin_dependency", "name": "stdlib", "version": library["version"],
                 "expected_version": None},
                {"op": "pin_dependency", "name": "builtin", "version": builtin_version,
                 "expected_version": None},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "main", "signature": "() -> ExitStatus",
                 "canonical_body": body, "provided_contract": local("plain")},
                {"op": "put_interface", "id": "entry", "name": f"{name}.main",
                 "public_contract": local("plain")},
                {"op": "bind", "interface": local("entry"), "implementation": local("main"),
                 "expected_implementation": None},
            ],
        ))
        committed = client.call("commit_workspace", scope(edited))
        return client.call("build_package", {
            "snapshot_id": committed["snapshot_id"], "target": "linux-x86_64",
        }, succeeds=succeeds)

    # Nested vectors implement Clone. The Copy-only control cannot copy them.
    source = """{
    let mut child = vector::new();
    vector::push(&mut child, 8u8);
    vector::push(&mut child, 9u8);
    let input = [child];
    let _ = stdlib::to_vec(input);
    0
}"""
    build("to_vec_clone_only_probe", source)
    clone_only = build("to_vec_copy_rejects_clone", source, library=copy_package, succeeds=False)
    assert clone_only["code"] == "BuildFailed" and "Copy" in clone_only["message"], clone_only
    affine = build("to_vec_rejects_affine", """{
    let Some(owner) = allocation::try_bytes(3) else { return 1; };
    let _ = stdlib::to_vec([owner]);
    0
}""", succeeds=False)
    assert affine["code"] == "BuildFailed" and "Clone" in affine["message"], affine

    alias = build("extend_without_exclusive_borrow", """{
    let mut output = stdlib::to_vec([1u8]);
    stdlib::extend_from_slice(output, &output[..]);
    0
}""", library=extend_package, succeeds=False)
    assert alias["code"] == "BuildFailed" and "E0502" in alias["message"], alias

    move = """{
    let mut output = allocation::into_values(allocation::values(1));
    let Some(mut item) = allocation::try_bytes(2) else { return 1; };
    stdlib::push_value(output, item);
    0
}"""
    build("push_value_move_probe", move, library=extend_package)
    reused = build("push_value_reuse_after_move", move.replace(
        "    0", "    allocation::bytes_mut(&mut item)[0] = 0u8;\n    0",
    ), library=extend_package, succeeds=False)
    assert reused["code"] == "BuildFailed" and "E0382" in reused["message"], reused
