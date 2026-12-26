"""Exercise caller-side reborrows, moves and provider changes before native lowering."""
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

from unified_record_mutation import (
    BODY, COPY, SWAP, TARGET, apply, constructor, layout, operation, public_function,
    run_native_witness, scope, session,
)


def forward(base, name, method, target, mode, source=None):
    ids = base["identities"]
    record = '{"struct_impl_hash":"' + ids["range"] + '"}'
    dest = '{"borrow":"exclusive","type":' + record + '}'
    arg = record if mode == "owned" else '{"borrow":"' + mode + '","type":' + record + '}'
    result = record if mode == "owned" else "I64"
    signature = f'(dst: {dest}, src: {arg}) -> {result}'
    param = {"shared": "&*src", "exclusive": "&mut *src", "owned": "src"}[mode]
    body = source or f"{{ {name}::{target}({param}, &mut *dst) }}"
    ops = public_function(name, method, signature, body)
    ops[0]["provided_contract"] = ops[1]["public_contract"] = ids["plain"]
    ops[0].update(TARGET)
    ops[2].update(TARGET)
    return ops


def exercise(server, work):
    with session(server, work / "author") as client:
        name = "points"
        base = layout(client, name)
        ops = constructor(base, name, BODY)
        ops += operation(base, name)
        ops += operation(base, name, SWAP, "swap", "exclusive")
        ops += operation(base, name, COPY.replace("return previous;", "return source;"),
                         "transfer", "owned", "owned")
        providers = apply(client, base, "providers", ops)
        for key, mode, source, expected in [
            ("alias", "exclusive", "{ points::swap(&mut *dst, &mut *dst) }", "overlapping"),
            ("shared", "shared", "{ points::swap(&mut *src, &mut *dst) }", "passing mode"),
            ("move", "owned", "{ points::transfer(src, src) }", "use after move"),
            ("later", "owned", "{ let copy = points::transfer(src, &mut *dst); src }", "later use"),
            ("mode", "exclusive", "{ points::replace(&mut *src, &mut *dst) }", "loan mode"),
            ("method", "shared", "{ dst.replace(src) }", None),
            ("missing", "shared", "{ points::other(&*src, &mut *dst) }", "binding"),
        ]:
            failure = apply(client, providers, key, forward(base, name, "caller", "", mode, source), succeeds=False)
            assert expected is None or expected in failure["message"], failure
        assert client.call("inspect_workspace", {"workspace_id": providers["workspace_id"]})["revision"] == providers["revision"]
        names = [("copyfrom", "replace", "shared"), ("exchange", "swap", "exclusive"),
                 ("giveback", "transfer", "owned")]
        draft = apply(client, providers, "forward", [
            op for caller, target, mode in names for op in forward(base, name, caller, target, mode)])
        report = client.call("verify_workspace", scope(draft))
        assert report["report"]["ok"], report
        checks = report["report"]["report"]["state_mutation_checks"]
        for caller, target, mode in names:
            rows = [c for c in checks if c["implementation_hash"] == draft["identities"][caller]]
            assert len(rows) == (6 if mode == "exclusive" else 3), checks
            assert all(c["status"] == "VERIFIED" and c["argument_slots"] == [1, 0]
                       and c["callee_impl_hash"] == providers["identities"][target]
                       and c["required_contract_hash"] == base["identities"]["plain"] for c in rows)
            assert {c["parameter_index"] for c in rows} == ({0, 1} if mode == "exclusive" else {0})
        package = client.call("commit_workspace", scope(draft))
        edited = client.call("open_workspace", {"package_name": name})
        replacement = operation(base, name, COPY.replace("return previous;", "return dest.low;"))
        replacement[2]["expected_implementation"] = providers["identities"]["replace"]
        changed = apply(client, edited, "change", replacement, succeeds=False)
        assert "no longer matches selected provider" in changed["message"], changed
    for backend in ["file", "sqlite"]:
        with session(server, work / backend, backend) as client:
            assert client.call("import_package", {"path": package["package_path"]})["version_hash"] == package["version_hash"]
            for level in [0, 3]:
                built = client.call("build_package", {"package_name": name, "target": "linux-x86_64", "optimize": bool(level)})
                make, copy, swap, transfer = (built["exports"][name + "." + n] for n in ("make", "copyfrom", "exchange", "giveback"))
                run_native_witness(work, built, level, "call", f"""
fn main() {{
    let mut a = llmlang_native::{make}(i64::MIN, 0);
    let mut b = llmlang_native::{make}(i64::MAX, 0);
    assert_eq!(llmlang_native::{swap}(&mut a, &mut b), i64::MAX);
    assert_eq!((a.low, b.low), (i64::MAX, i64::MIN));
    assert_eq!(llmlang_native::{copy}(&mut a, &b), i64::MAX);
    assert_eq!((a.low, a.high), (i64::MIN, i64::MIN));
    let moved = llmlang_native::{transfer}(&mut b, a);
    assert_eq!((moved.low, moved.high, b.ready), (i64::MIN, i64::MIN, true));
}}""")


if __name__ == "__main__":
    with TemporaryDirectory() as directory:
        exercise(Path(sys.argv[1]).resolve(), Path(directory))
