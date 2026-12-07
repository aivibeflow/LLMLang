"""Verify an ordinary generic copy from a borrowed sequence to an owned vector."""

import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from mcp_e2e import apply_request, local, scope
from stdlib_io_packages import (
    EXTEND_FROM_SLICE_BODY, PUSH_VALUE_BODY, TO_VEC_BODY,
    extend_from_slice_declarations, push_value_declarations, to_vec_declarations,
)
import run_timing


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

    artifact = build("to_vec_copy_probe", """{
    let mut bytes = [1u8, 41u8, 9u8, 4u8];
    let mut output = stdlib::to_vec(bytes);
    if slice::len(bytes) != 4 || slice::len(output) != 4 { return 1; }
    bytes[0] = 15u8;
    output[2] = 7u8;
    if output[0] != 1u8 || bytes[2] != 9u8 { return 2; }
    let middle = stdlib::to_vec(&bytes[1..3]);
    if slice::len(middle) != 2 || middle[0] != 41u8 || middle[1] != 9u8 { return 3; }
    let numbers = [17i64, -28i64];
    let words = stdlib::to_vec(numbers);
    if words[0] != 17i64 || words[1] != -28i64 { return 4; }
    let empty = stdlib::to_vec(b"");
    if slice::len(empty) == 0 { 0 } else { 5 }
}""")
    subprocess.run([artifact["artifact"]], check=True, timeout=10)

    # A vector can be cloned by the historical native operation. Passing
    # the same elements to the new CopySequence interface must fail.
    legacy = """{
    let child = builtin::to_vec([8u8, 9u8]);
    let input = [child];
    let output = builtin::to_vec(input);
    if input[0][1] == 9u8 && output[0][0] == 8u8 { 0 } else { 1 }
}"""
    artifact = build("to_vec_legacy_clone_probe", legacy)
    subprocess.run([artifact["artifact"]], check=True, timeout=10)
    source = legacy.replace("let output = builtin::", "let output = stdlib::")
    artifact = build("to_vec_clone_only_probe", source)
    subprocess.run([artifact["artifact"]], check=True, timeout=10)
    clone_only = build("to_vec_copy_rejects_clone", source, library=copy_package, succeeds=False)
    assert clone_only["code"] == "BuildFailed" and "Copy" in clone_only["message"], clone_only
    affine = build("to_vec_rejects_affine", """{
    let Some(owner) = allocation::try_bytes(3) else { return 1; };
    let _ = stdlib::to_vec([owner]);
    0
}""", succeeds=False)
    assert affine["code"] == "BuildFailed" and "Clone" in affine["message"], affine

    extends = build("extend_from_slice_probe", """{
    let first = stdlib::to_vec([11u8, 7u8]);
    let second = stdlib::to_vec([3u8]);
    let original = [first, second];
    let mut output = stdlib::to_vec(&original[..1]);
    stdlib::extend_from_slice(output, &original[1..]);
    stdlib::extend_from_slice(output, &original[..0]);
    if slice::len(output) != 2 || output[0][0] != 11u8 || output[1][0] != 3u8 { return 1; }
    output[1][0] = 9u8;
    if original[1][0] == 3u8 { 0 } else { 2 }
}""", library=extend_package)
    subprocess.run([extends["artifact"]], check=True, timeout=10)
    alias = build("extend_without_exclusive_borrow", """{
    let mut output = stdlib::to_vec([1u8]);
    stdlib::extend_from_slice(output, &output[..]);
    0
}""", library=extend_package, succeeds=False)
    assert alias["code"] == "BuildFailed" and "E0502" in alias["message"], alias

    move = """{
    let mut output = allocation::into_values(allocation::values(2));
    let Some(mut first) = allocation::try_bytes(3) else { return 1; };
    let Some(mut last) = allocation::try_bytes(2) else { return 2; };
    allocation::bytes_mut(&mut first)[0] = 17u8;
    allocation::bytes_mut(&mut last)[0] = 9u8;
    stdlib::push_value(output, first);
    stdlib::push_value(output, last);
    if slice::len(output) != 2 { return 3; }
    if allocation::bytes_mut(&mut output[0]) != &[17u8, 0u8, 0u8] { return 4; }
    if allocation::bytes_mut(&mut output[1]) == &[9u8, 0u8] { 0 } else { 5 }
}"""
    moved = build("push_value_move_probe", move, library=extend_package)
    subprocess.run([moved["artifact"]], check=True, timeout=10)
    reused = build("push_value_reuse_after_move", move.replace(
        "    if slice::len(output)", "    allocation::bytes_mut(&mut last)[0] = 0u8;\n"
        "    if slice::len(output)",
    ), library=extend_package, succeeds=False)
    assert reused["code"] == "BuildFailed" and "E0382" in reused["message"], reused

    built = client.call("build_package", {
        "snapshot_id": extend_package["snapshot_id"], "target": "linux-x86_64",
    })
    check_observed_clones(built["artifact"], built["exports"])


def check_observed_clones(artifact, exports):
    compiler = os.environ.get("LLMLANG_REAL_RUSTC", os.environ.get("RUSTC", "rustc"))
    with TemporaryDirectory(prefix="llmlang-clone-effects-") as directory:
        root = Path(directory)
        probe = root / "probe.rs"
        executable = root / "probe"
        probe.write_text(f"""
use llmlang_native::{exports["stdlib.to_vec"]} as to_vec;
use llmlang_native::{exports["stdlib.extend_from_slice"]} as extend_from_slice;
use llmlang_native::{exports["stdlib.push_value"]} as push_value;
use std::sync::Mutex;

static TRACE: Mutex<Vec<u8>> = Mutex::new(Vec::new());
struct Observed(u8);
impl Clone for Observed {{
    fn clone(&self) -> Self {{
        TRACE.lock().unwrap().push(self.0);
        Self(self.0 + 1)
    }}
}}

fn main() {{
    let input = [Observed(3), Observed(9), Observed(5)];
    let output = to_vec(&input);
    assert_eq!(*TRACE.lock().unwrap(), [3, 9, 5]);
    assert_eq!(input.iter().map(|value| value.0).collect::<Vec<_>>(), [3, 9, 5]);
    assert_eq!(output.iter().map(|value| value.0).collect::<Vec<_>>(), [4, 10, 6]);

    TRACE.lock().unwrap().clear();
    let mut output = vec![Observed(23), Observed(13)];
    extend_from_slice(&mut output, &[]);
    assert!(TRACE.lock().unwrap().is_empty());
    extend_from_slice(&mut output, &input);
    assert_eq!(*TRACE.lock().unwrap(), [3, 9, 5]);
    assert_eq!(input.iter().map(|value| value.0).collect::<Vec<_>>(), [3, 9, 5]);
    assert_eq!(output.iter().map(|value| value.0).collect::<Vec<_>>(), [23, 13, 4, 10, 6]);

    TRACE.lock().unwrap().clear();
    push_value(&mut output, Observed(10));
    assert!(TRACE.lock().unwrap().is_empty());
    assert_eq!(output.iter().map(|value| value.0).collect::<Vec<_>>(), [23, 13, 4, 10, 6, 10]);
}}
""", encoding="utf-8")
        with run_timing.step("compiler", "rustc clone observation harness"):
            subprocess.run(
                [compiler, "--edition=2021", "--extern", f"llmlang_native={artifact}",
                 str(probe), "-o", str(executable)], check=True, timeout=30,
            )
        subprocess.run([executable], check=True, timeout=10)
