"""Repin a checked aggregate callback without changing its field guarantee."""

import argparse
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from mcp_e2e import local, scope
from unified_callback_repin_e2e import LINUX, PLAIN, bind, fn
from unified_cycle_e2e import apply, publish, verify
from unified_duplicates_e2e import create, session
from unified_lifecycle_repin_e2e import opened, pin


def setup_record(c, policy, argument="value"):
    rule = dict(op="put_contract", id="copy", rules=[dict(kind="ensures", predicate=f"result.x == {argument}.y")])
    pair = dict(
        op="put_structure",
        id="pair",
        name="vendor.Pair",
        parents=[],
        fields=[dict(name=n, type="I32") for n in ("x", "y")],
        copy_policy="copyable",
    )
    layout = dict(
        op="put_structure_layout",
        id="geometry",
        structure=local("pair"),
        target_abi_profile=dict(abi="linux-x86_64-sysv", version=1),
        fields=[],
    )
    ty = dict(op="put_structure_type", id="ty", layout=local("geometry"))
    setup = apply(
        c,
        create(c, "vendor"),
        "pair",
        PLAIN,
        rule,
        pair,
        layout,
        ty,
        dict(op="put_import", library="pair", type=policy),
    )
    record = setup["identities"]["pair"]
    operand = json.dumps({"struct_impl_hash": record}, separators=(",", ":"))
    parameter = "Record_" + record
    sig = f"unsafe ({argument}: {operand}) -> {operand}"
    contract = setup["identities"]["copy"]

    def body(field, name=argument):
        return fn(
            "transform", f"unsafe ({name}: {operand}) -> {operand}",
            f"{{ return {parameter} {{ x: {name}.y, y: {name}.{field} }}; }}", contract
        )

    # Neither a stale input role nor an input that shadows the post-state
    # can discharge the retained guarantee.
    for name, reason in (("other", "expected a typed callback field"), ("result", "distinct from result")):
        failure = c.call("apply_change_set", {
            **scope(setup), "idempotency_key": "wrong-role-" + name,
            "operations": [body("x", name)],
        }, succeeds=False)
        assert failure["code"] == "ValidationFailed" and reason in failure["message"], failure

    spec = dict(
        op="put_interface", id="compute", name="vendor.compute", signature=sig, public_contract=contract
    )
    plain = setup["identities"]["plain"]
    member = f'Structure<{record}:{setup["identities"]["geometry"]}>'
    foreign = f"unsafe (x: CFunction<{member},{member}>, p: {operand}) -> {operand}"
    spec2 = dict(
        op="put_interface", id="adapt", name="vendor.adapt", signature=foreign, public_contract=plain
    )
    actual = dict(foreign=dict(library="pair", type=policy, symbol="adapt", callingConvention="C"))
    first = apply(
        c,
        setup,
        "transform",
        spec,
        body("x"),
        bind("", "compute", "transform", {}),
        spec2,
        fn("ffi", foreign, actual, plain, **LINUX),
        bind("", "adapt", "ffi", LINUX),
    )
    original = publish(c, first)
    setup = apply(c, create(c, "client"), "pair", PLAIN, rule, pin(original))
    plain = setup["identities"]["plain"]
    consumer_sig = f'unsafe (x: {parameter}, cb: Callable<unsafe ({argument}: {parameter}) -> {parameter}, "{contract}">) -> {parameter}'
    carrier = fn(
        "carrier",
        f"unsafe (n: {operand}, arg: CFunction<{member},{member}>) -> {operand}",
        "{ return unsafe { vendor::adapt(arg, n) }; }",
        plain,
        **LINUX,
    )
    staged = apply(
        c,
        setup,
        "consume",
        spec2,
        carrier,
        pair,
        layout,
        ty,
        spec,
        fn("callback", consumer_sig, "{ unsafe { cb(x) } }", plain),
    )
    callback = staged["identities"]["callback"]
    wrapper = f"unsafe (x: {operand}) -> {operand}"
    source = f'{{ unsafe {{ call("{callback}", "{plain}", x, |v| vendor::compute(v)) }} }}'
    app = apply(c, staged, "application", fn("apply", wrapper, source, plain))
    thunk = f'CFunction(|v| call("{app["identities"]["apply"]}", "{plain}", v))'
    return app, record, operand, thunk, plain, first, body, original


def record_case(c, state, policy="shared_library_only", before_commit=None, *, argument="value"):
    directory = state / "native-libraries/linux-x86_64"
    directory.mkdir(parents=True, exist_ok=True)
    if before_commit is None:
        source = directory / "adapter.c"
        source.write_text(
            "typedef struct { int x,y; } Pair; Pair adapt(Pair (*cb)(Pair), Pair p) { return cb(p); }"
        )
        subprocess.run(
            ["cc", "-shared", "-fPIC", source, "-o", directory / "libpair.so"], check=True, timeout=20
        )
    app, record, operand, thunk, plain, first, body, _ = setup_record(c, policy, argument)
    outer = f"unsafe (n: {operand}) -> {operand}"
    w = apply(
        c,
        app,
        "entry",
        fn("entry", outer, "{ return unsafe { vendor::adapt(" + thunk + ", n) }; }", plain, **LINUX),
        dict(op="put_interface", id="api", name="client.transform", signature=outer, public_contract=plain),
        bind("", "api", "entry", LINUX),
        dict(
            op="put_export",
            interface=local("api"),
            declaration=dict(abi="linux-x86_64-sysv", symbol="llmlang_c_transform"),
        ),
    )

    def selection(w):
        rows = verify(c, w)["dependency_upgrade"]["checks"]
        (result,) = (r for r in rows if r["qualified_interface"] == "vendor.compute")
        return result

    before = selection(w)
    if before_commit:
        before_commit(w)
    client = publish(c, w)
    old = c.call(
        "build_package", dict(package_name="client", target="linux-x86_64", artifact_kind="c_shared")
    )

    def exercise(built, expected):
        harness = directory / "client.c"
        harness.write_text(
            f"int main(void) {{ struct llmlang_record_{record} p={{17,30}}, q=llmlang_c_transform(p); return q.llmlang_field_x!=30 || q.llmlang_field_y!={expected}; }}"
        )
        binary = directory / "run"
        subprocess.run(
            ["cc", "-Werror", "-include", built["header"], harness, built["artifact"], "-o", binary],
            check=True,
            timeout=15,
        )
        subprocess.run([binary], check=True, timeout=10)

    exercise(old, 17)

    def replace(transform):
        return apply(
            c,
            opened(c, "vendor"),
            "replace",
            transform,
            dict(
                op="bind",
                interface=first["identities"]["compute"],
                implementation=local("transform"),
                expected_implementation=first["identities"]["transform"],
            ),
        )

    # A provider changing the guaranteed field has a concrete counterexample.
    bad = body("y")
    bad["canonical_body"] = bad["canonical_body"].replace(f"x: {argument}.y", f"x: {argument}.x")
    rejected = replace(bad)
    result = c.call("verify_workspace", scope(rejected))
    assert not result["report"]["ok"]
    assert any(
        row["status"] == "REJECTED" and row["arguments"][f"{argument}.y"] != row["result"]["result.x"]
        for row in result["report"]["report"]["record_result_checks"]
    )
    assert c.call("commit_workspace", scope(rejected), succeeds=False)["code"] == "VerificationFailed"
    # Rebinding from the original hash also checks rollback of the failed attempt.
    updated = replace(body("y"))
    chosen = publish(c, updated)
    candidate = apply(c, opened(c, "client"), "repin", pin(chosen))
    after = selection(candidate)
    request = dict(target="linux-x86_64", artifact_kind="c_shared", optimize=False)
    prepared = c.call("verify_workspace", dict(scope(candidate), native_candidate=request))
    inputs = prepared["native_candidate"]["build_inputs"]
    latest = publish(c, candidate)
    assert latest["version_hash"] == client["version_hash"]
    assert before["retained_callback"] == after["retained_callback"]
    assert before["refinement_proof"] == after["refinement_proof"]
    assert before["implementation_proof"] != after["implementation_proof"]
    new = c.call("build_package", dict(request, package_name="client", expected_build_inputs=inputs))
    assert old["build_inputs"]["refinement_contexts"] != new["build_inputs"]["refinement_contexts"]

    exercise(new, 30)
    assert (
        before["impl_hash"] != after["impl_hash"] and before["caller_impl_hash"] == after["caller_impl_hash"]
    )
    assert before["retained_callback"]["inputs"]["layout"]
    forged = dict(new["build_inputs"], refinement_contexts=old["build_inputs"]["refinement_contexts"])
    rejected = c.call(
        "build_package",
        dict(
            package_name="client",
            target="linux-x86_64",
            artifact_kind="c_shared",
            expected_build_inputs=forged,
        ),
        succeeds=False,
    )
    assert rejected["code"] == "MissingDependency"
    print("record", latest["version_hash"], before["impl_hash"], after["impl_hash"])
    return new, exercise


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    binary = parser.parse_args().binary.resolve()
    with TemporaryDirectory() as work:
        for argument in ("value", "payload"):
            state = Path(work) / argument
            with session(binary, state) as c:
                record_case(c, state, argument=argument)
