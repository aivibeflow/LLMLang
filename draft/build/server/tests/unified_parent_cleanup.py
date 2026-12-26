"""Validate legacy 2.5.8.1.1 parent cleanup selection and transfer."""
import os
import re
import subprocess
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

from unified_parent_record import (
    TARGET, apply, create, declaration, factory, public_function,
    run_native_witness, scope, session,
)


def check_drop_order(work, artifact, pins, *, witness="cleanup", owner_pin="pair", members=("part","other")):
    """Inspect the O0 consumer's normal drop path, ignoring exceptional edges."""
    output = work / "drop.ll"
    subprocess.run([
        os.environ.get("RUSTC", "rustc"), "--edition=2021", "--emit=llvm-ir", "-C", "opt-level=0",
        "--extern", f"llmlang_native={artifact['artifact']}", str(work / f"{witness}_0.rs"), "-o", str(output),
    ], check=True, timeout=60)
    ir = output.read_text()
    [owner] = re.findall(r"^define [^\n]*(?:drop_in_place|drop_glue)[^\n]*Record_" + pins[owner_pin]
                         + r"[^\n]*\n(.*?)^}", ir, re.M | re.S)
    blocks = dict(re.findall(r"^(\w+):[^\n]*\n(.*?)(?=^\w+:|\Z)", owner, re.M | re.S))
    label = next(iter(blocks))
    order = []
    visited = set()
    while label not in visited:
        visited.add(label)
        block = blocks[label]
        order.extend(re.findall(r"^\s*(?:invoke|call) void [^\n]*(?:drop_in_place|drop_glue)[^\n]*Record_([a-f0-9]{64})", block, re.M))
        if "ret void" in block:
            break
        label = re.search(r"(?:to|br) label %(\w+)", block).group(1)
    assert order == [pins[k] for k in members], order


def cleanup(name, key, ids, value):
    record = '{"struct_impl_hash":"' + ids[key] + '"}'
    sig = '(self: {"borrow":"exclusive","type":' + record + '}) -> Unit'
    ops = public_function(name, key + "release", sig, f"{{ self.amount = {value}i64; }}")
    ops[1]["name"] = f"{name}.{key.title()}.release"
    ops[0]["provided_contract"] = ops[1]["public_contract"] = ids["plain"]
    ops[0].update(TARGET)
    ops[2].update(TARGET)
    return ops


def exercise(server, work):
    with session(server, work / "author") as client:
        for name, reset in [("clean", 7), ("breaks", 0)]:
            parts = []
            for key in ("part", "other"):
                ops = declaration(name, key, "amount")
                ops[1]["cleanup"] = "release"
                ops[0]["rules"][0]["predicate"]["operator"] = "gt"
                parts.extend(ops)
            base = apply(client, create(client, name), "base", [
                {"op": "put_contract", "id": "plain", "rules": []}, *parts,
                *declaration(name, "pair", "total", [("left", "part"), ("right", "other")]),
            ])
            ids = base["identities"]
            make = factory(name, ids)
            make[0]["canonical_body"] = make[0]["canonical_body"].replace(
                "right: Record_" + ids["part"], "right: Record_" + ids["other"])
            missing = apply(client, base, "missing", make, succeeds=False)
            assert "binding" in missing["message"], missing
            drops = apply(client, base, "cleanup", [
                *cleanup(name, "part", ids, 4), *cleanup(name, "other", ids, reset)])
            draft = apply(client, drops, "make", make)
            report = client.call("verify_workspace", scope(draft))
            assert report["report"]["ok"] == (reset > 0), report
            checks = report["report"]["report"]
            if reset == 0:
                assert any(c["status"] == "REJECTED" and c["implementation_hash"] == drops["identities"]["otherrelease"]
                           for c in checks["state_mutation_checks"]), checks
                assert client.call("commit_workspace", scope(draft), succeeds=False)["code"] == "VerificationFailed"
                continue
            sequence = checks["state_construction_checks"][0]["cleanup_sequence"]
            assert [(c["component_path"], c["callee_impl_hash"]) for c in sequence] == [
                (["left"], drops["identities"]["partrelease"]), (["right"], drops["identities"]["otherrelease"])]
            assert all(c["status"] == "VERIFIED" for c in checks["state_mutation_checks"])
            pins = ids
            package = client.call("commit_workspace", scope(draft))
    for backend in ["file", "sqlite"]:
        with session(server, work / backend, backend) as client:
            assert client.call("import_package", {"path": package["package_path"]})["version_hash"] == package["version_hash"]
            for level in [0, 3]:
                built = client.call("build_package", {"package_name": "clean", "target": "linux-x86_64", "optimize": bool(level)})
                make, first, second = (built["exports"]["clean." + n] for n in ("make", "Part.release", "Other.release"))
                run_native_witness(work, built, level, "cleanup", f"""
fn assert_drop<T>(_: &T) {{ assert!(std::mem::needs_drop::<T>()); }}
fn main() {{
    let p = llmlang_native::{make}();
    let mut owner = p;
    assert_drop(&owner);
    assert_drop(&owner.left);
    assert_drop(&owner.right);
    assert_eq!((owner.left.amount, owner.right.amount), (2, 3));
    llmlang_native::{first}(&mut owner.left);
    llmlang_native::{second}(&mut owner.right);
    assert_eq!((owner.left.amount, owner.right.amount), (4, 7));
    drop(owner);
}}""")
                if level == 0:
                    check_drop_order(work, built, pins)


if __name__ == "__main__":
    with TemporaryDirectory() as directory:
        exercise(Path(sys.argv[1]).resolve(), Path(directory))
