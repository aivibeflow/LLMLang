"""Explicit prefix moves and ordinary Result failure in a parent initializer."""
import re
import subprocess
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

from unified_parent_cleanup import (TARGET, apply, cleanup, create, declaration, public_function,
                                    run_native_witness, scope, session)


# Pre-extension implementation identities for all four literal prefixes.
LITERAL_PINS = [
    "2242d25562a42946a2b767176135603c94475cbab3a973fcb6dff45a08867845",
    "d28420082012804b27bc4be897f37faddf7b8128039493f4ac7a93355b964cea",
    "261212b28692170c96d81fe979dd53af11684d890b0036dd01872f64b9a7afcd",
    "38a1cf6cfabf90deeedde18ff56ffeb6495710c9aa618b499f99773a3395d435",
]


def drop_paths(assembly, symbol):
    """Trace the two O0 paths from the Bool guard to ret, excluding unwind pads."""
    match = re.search(r"^0+ <[^\n]*::" + re.escape(symbol) + r">:\n(.*?)\n\n", assembly, re.M | re.S)
    assert match, symbol
    instructions = {}
    for line in match.group(1).splitlines():
        m = re.match(r"\s*([0-9a-f]+):\s+(.*)", line)
        if m:
            instructions[int(m[1], 16)] = m[2]
    addresses = list(instructions)
    paths = []
    for fail in [False, True]:
        drops, visited = [], set()
        address = addresses[0]
        guards = 0
        while address not in visited:
            visited.add(address)
            line = instructions[address]
            drops.extend(re.findall(r"core::ptr::(?:drop_in_place|drop_glue)(?:::)?<.*?::Record_([a-f0-9]{64})>", line))
            jump = re.search(r"\b(j\w+)\s+([0-9a-f]+)\s", line)
            if re.search(r"\bretq?\b", line):
                break
            successor = addresses[addresses.index(address) + 1]
            if jump:
                op, destination = jump.groups()
                assert op in ["jne", "je", "jmp"], line
                guards += op != "jmp"
                if op == "jmp" or (op == "jne") == fail:
                    successor = int(destination, 16)
            address = successor
        else:
            raise AssertionError("unexpected cycle in constructor")
        assert guards == 1
        paths.append(drops)
    return paths


def attempt(ids, count, order=("a", "b", "c")):
    root = ids["triple"]
    sig = '(fail: Bool) -> {"result":[{"struct_impl_hash":"' + root + '"},"I32"]}'
    parts = [f"Record_{ids[k]} {{ amount: {n}i64 }}" for n, k in enumerate("abc", 1)]
    prefix = " ".join(f"let {k} = {literal};" for k, literal in zip("abc", parts[:count]))
    fields = ", ".join(f"{k}: {order[i] if i < count else literal}"
                       for i, (k, literal) in enumerate(zip("abc", parts)))
    body = f"{{ {prefix} if fail {{ return Err(17i32); }} Ok(Record_{root} {{ {fields}, total: 6i64 }}) }}"
    ops = public_function("parts", "make" + str(count), sig, body)
    ops[0]["provided_contract"] = ops[1]["public_contract"] = ids["plain"]
    ops[0].update(TARGET)
    ops[2].update(TARGET)
    return ops


def exercise(server, work):
    with session(server, work / "author") as client:
        base = apply(client, create(client, "parts"), "base", [
            {"op": "put_contract", "id": "plain", "rules": []},
            *[op for k in "abc" for op in leaf(k)],
            *declaration("parts", "triple", "total", [(k, k) for k in "abc"]),
        ])
        ids = base["identities"]
        drops = apply(client, base, "drops", [op for i, k in enumerate("abc", 4)
                                             for op in cleanup("parts", k, ids, i)])
        for order in ["aac", "bac"]:
            apply(client, drops, order, attempt(ids, 2, order), succeeds=False)
        draft = apply(client, drops, "attempt", [op for count in range(4) for op in attempt(ids, count)])
        assert [draft["identities"]["make" + str(i)] for i in range(4)] == LITERAL_PINS
        report = client.call("verify_workspace", scope(draft))
        assert report["report"]["ok"], report
        checks = report["report"]["report"]["state_construction_checks"]
        for count in range(4):
            rows = [row for row in checks if row["implementation_hash"] == draft["identities"]["make" + str(count)]]
            assert len(rows) == 4, rows
            for row in rows:
                error = row["partial_initialization"]
                assert error["initialized"] == list("abc"[:count]) and error["error"] == 17
                assert [c["callee_impl_hash"] for c in error["cleanup_sequence"]] == [
                    drops["identities"][k + "release"] for k in reversed("abc"[:count])]
                assert [c["component_path"] for c in row["cleanup_sequence"]] == [[k] for k in "abc"]
        published = client.call("commit_workspace", scope(draft))
    with session(server, work / "cold", "sqlite") as client:
        assert client.call("import_package", {"path": published["package_path"]})["version_hash"] == published["version_hash"]
        for level in [0, 3]:
            built = client.call("build_package", {"package_name": "parts", "target": "linux-x86_64", "optimize": bool(level)})
            names = [built["exports"]["parts.make" + str(i)] for i in range(4)]
            run_native_witness(work, built, level, "partial", "fn main() {" + "".join(f"""
    assert!(matches!(llmlang_native::{name}(true), Err(17)));
    let p = llmlang_native::{name}(false).unwrap();
    assert_eq!((p.a.amount,p.b.amount,p.c.amount,p.total),(1,2,3,6));
    drop(p);
""" for name in names) + "}")
            if not level:
                assembly = subprocess.check_output(["objdump", "-drC", built["artifact"]], text=True)
                for count, name in enumerate(names):
                    success, failure = drop_paths(assembly, name)
                    assert success == []
                    assert failure == [ids[k] for k in reversed("abc"[:count])], failure


def leaf(k):
    ops = declaration("parts", k, "amount")
    ops[1]["cleanup"] = "release"
    return ops


if __name__ == "__main__":
    with TemporaryDirectory() as directory:
        exercise(Path(sys.argv[1]).resolve(), Path(directory))
