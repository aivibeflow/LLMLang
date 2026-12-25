"""Check actual nested Drop calls with a separate instrumented replay of emitted Rust."""
import os
import re
import subprocess
import sys
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch

from mcp_e2e import local
from unified_parent_cleanup import (TARGET, apply, cleanup, create, declaration, public_function,
                                    run_native_witness, scope, session)


def field(key):
    return key + "_value"


def reset(key, ids, value):
    ops = cleanup("nested", key, ids, value)
    ops[0]["canonical_body"] = ops[0]["canonical_body"].replace("self.amount", "self." + field(key))
    return ops


def definitions():
    ops = [{"op": "put_contract", "id": "plain", "rules": []}]
    for key, parents in [("part", []), ("branch", [("first", "part")]),
                         ("last", []), ("whole", [("base", "branch")])]:
        rows = declaration("nested", key, field(key), parents)
        rows[0]["rules"][0]["predicate"]["operator"] = "gt"
        rows[1]["cleanup"] = "release"
        if key == "whole":
            rows[1]["fields"].insert(0, {"name": "tail", "type": {"struct_impl_hash": local("last")}})
            rows[2]["fields"].append({"name": "tail", "options": [{"layout_hash": local("lastlayout")}]})
        ops.extend(rows)
    return ops


def factory(ids, value=2):
    signature = '() -> {"struct_impl_hash":"' + ids["branch"] + '"}'
    source = f"""{{ Record_{ids['branch']} {{
        first: Record_{ids['part']} {{ part_value: 1i64 }}, branch_value: {value}i64
    }} }}"""
    ops = public_function("nested", "start", signature, source)
    ops[0]["provided_contract"] = ops[1]["public_contract"] = ids["plain"]
    ops[0].update(TARGET)
    ops[2].update(TARGET)
    return ops


def attempt(ids, count):
    sig = '(fail: Bool) -> {"result":[{"struct_impl_hash":"' + ids["whole"] + '"},"I32"]}'
    branch = f"Record_{ids['branch']} {{ first: Record_{ids['part']} {{ part_value: 1i64 }}, branch_value: 2i64 }}"
    last = f"Record_{ids['last']} {{ last_value: 3i64 }}"
    prefix = ""
    if count >= 1:
        prefix += "let early = nested::start(); "
        branch = "early"
    if count >= 2:
        prefix += f"let late = {last}; "
        last = "late"
    source = f"""{{
        {prefix} if fail {{ return Err(11i32); }}
        Ok(Record_{ids['whole']} {{ base: {branch}, tail: {last}, whole_value: 4i64 }})
    }}"""
    ops = public_function("nested", "make" + str(count), sig, source)
    ops[0]["provided_contract"] = ops[1]["public_contract"] = ids["plain"]
    ops[0].update(TARGET)
    ops[2].update(TARGET)
    return ops


def capture_compiler(work, rustc):
    # Copy the input before invoking the original compiler unchanged.
    capture = work / "capture"
    capture.write_text(f"""#!{sys.executable}
import os, pathlib, shutil, sys
args = sys.argv[1:]
if args and pathlib.Path(args[-1]).name == 'package.rs' and 'rlib' in args:
    level = 3 if 'opt-level=3' in args else 0
    shutil.copyfile(args[-1], pathlib.Path({str(work)!r}) / f'input{{level}}.rs')
os.execvp({rustc!r}, [{rustc!r}, *args])
""")
    capture.chmod(0o700)
    return str(capture)


def traced(work, level, rustc, providers, factory_pin):
    # Observe calls inside the exact selected provider bodies. Do not synthesize
    # drop glue or change the control flow of constructors or consumers.
    source = (work / f"input{level}.rs").read_text()
    pattern = r"(fn\s+llmlang_source_" + factory_pin + r"\s*\([^()]*\)[^{}]*\{)"
    source, hits = re.subn(pattern, lambda m: m[1] + 'crate::record_drop("start",0,0);', source)
    assert hits == 1, factory_pin
    for key, pin in providers.items():
        pattern = r"(fn\s+llmlang_source_" + pin + r"\s*\(\s*(\w+)\s*:[^{}]*?\{)([^{}]*)(\})"
        def observe(m):
            receiver = m[2]
            return (m[1] + f"let old = {receiver}.{field(key)};" + m[3] +
                    f'crate::record_drop("{key}",old,{receiver}.{field(key)});' + m[4])
        source, hits = re.subn(pattern, observe, source)
        assert hits == 1, (key, pin, hits)
    source += """
extern crate std as trace_std;
static EVENTS: trace_std::sync::Mutex<trace_std::vec::Vec<(&'static str,i64,i64)>> =
    trace_std::sync::Mutex::new(trace_std::vec::Vec::new());
fn record_drop(key:&'static str, old:i64, new:i64) {
    EVENTS.lock().unwrap().push((key,old,new));
}
pub fn events() -> trace_std::vec::Vec<(&'static str,i64,i64)> {
    core::mem::take(&mut *EVENTS.lock().unwrap())
}
"""
    path = work / f"observed{level}.rs"
    path.write_text(source)
    artifact = work / f"libobserved{level}.rlib"
    subprocess.run([rustc, "--edition=2021", "--target", "x86_64-unknown-linux-gnu",
                    "--crate-name", "llmlang_native", "--crate-type", "rlib",
                    "-C", "target-cpu=x86-64", "-C", "overflow-checks=yes", "-C", f"opt-level={level}",
                    str(path), "-o", str(artifact)], check=True, capture_output=True, timeout=60)
    return {"artifact": str(artifact)}


def exercise(server, work):
    order = ["whole", "branch", "part", "last"]
    errors = [[], ["branch", "part"], ["last", "branch", "part"]]
    values = {"part": 1, "branch": 2, "last": 3, "whole": 4}
    with session(server, work / "author") as client:
        base = apply(client, create(client, "nested"), "classes", definitions())
        ids = base["identities"]
        drops = apply(client, base, "release", [op for k, v in values.items()
                                               for op in reset(k, ids, v + 10)])
        providers = {key: drops["identities"][key + "release"] for key in order}
        missing = apply(client, drops, "unselected", attempt(ids, 1), succeeds=False)
        assert "binding" in missing["message"], missing
        ready = apply(client, drops, "factory", factory(ids))
        factory_pin = ready["identities"]["start"]
        draft = apply(client, ready, "construct", [op for n in range(3) for op in attempt(ids, n)])
        result = client.call("verify_workspace", scope(draft))
        assert result["report"]["ok"], result
        checks = result["report"]["report"]["state_construction_checks"]
        for n, expected in enumerate(errors):
            rows = [c for c in checks if c["implementation_hash"] == draft["identities"]["make" + str(n)]]
            assert len(rows) == 4
            for row in rows:
                assert [s["callee_impl_hash"] for s in row["cleanup_sequence"]] == [providers[k] for k in order]
                if n:
                    assert row["initializer_call"]["callee_impl_hash"] == factory_pin
                    assert row["initializer_call"]["type_hash"] == ids["branchtype"]
                else:
                    assert "initializer_call" not in row
                failed = row["partial_initialization"]["cleanup_sequence"]
                assert [s["callee_impl_hash"] for s in failed] == [providers[k] for k in expected]
        package = client.call("commit_workspace", scope(draft))
        edited = client.call("open_workspace", {"package_name": "nested"})
        changed = factory(ids, 5)
        changed[2]["expected_implementation"] = factory_pin
        apply(client, edited, "stale_factory", changed, succeeds=False)
        wrong = reset("whole", ids, 0)
        wrong[2]["expected_implementation"] = providers["whole"]
        bad = apply(client, edited, "invalid_reset", wrong)
        report = client.call("verify_workspace", scope(bad))
        assert not report["report"]["ok"], report
        assert any(c["status"] == "REJECTED" and c["implementation_hash"] == bad["identities"]["wholerelease"]
                   for c in report["report"]["report"]["state_mutation_checks"])
        client.call("commit_workspace", scope(bad), succeeds=False)

    rustc = os.environ.get("RUSTC", "rustc")
    with patch.dict(os.environ, {"RUSTC": capture_compiler(work, rustc)}), session(server, work / "cold", "sqlite") as client:
        assert client.call("import_package", {"path": package["package_path"]})["version_hash"] == package["version_hash"]
        for level in [0, 3]:
            built = client.call("build_package", {"package_name": "nested", "target": "linux-x86_64", "optimize": bool(level)})
            for instrument in [False, True]:
                def check(events):
                    items = ",".join('("start",0,0)' if k == "start" else f'("{k}",{values[k]},{values[k]+10})'
                                     for k in events)
                    return f"assert_eq!(llmlang_native::events(),vec![{items}]);" if instrument else ""
                program = "fn main() {"
                for n, expected in enumerate(errors):
                    make = built["exports"]["nested.make" + str(n)]
                    init = ["start"] if n else []
                    program += f"""
    assert!(matches!(llmlang_native::{make}(true),Err(11)));
    {check(init + expected)}
    let p = llmlang_native::{make}(false).unwrap();
    let moved = p;
    assert_eq!((moved.base.first.part_value,moved.base.branch_value,moved.tail.last_value,moved.whole_value),(1,2,3,4));
    {check(init)}
    drop(moved);
    {check(order)}
"""
                artifact = traced(work, level, rustc, providers, factory_pin) if instrument else built
                run_native_witness(work, artifact, level, "nested" + str(instrument), program + "}")


if __name__ == "__main__":
    with TemporaryDirectory() as directory:
        exercise(Path(sys.argv[1]).resolve(), Path(directory))
