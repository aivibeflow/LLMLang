"""Compare authored LLMLang atomic code with the bounded model and native IR."""

import json
import os
from pathlib import Path
import re
import subprocess

from mcp_e2e import apply_request, local, scope, server
from atomic_builtins import EDITION, LANES, publish
from memory_model import Fixture, Load, Location, Order, Store, explore


def test_program():
    operations = [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
    ]

    def export(name, signature, body):
        api = f"{name}_api"
        operations.extend([
            {"op": "put_function", "id": name, "signature": signature, "canonical_body": body,
             "provided_contract": local("plain")},
            {"op": "put_interface", "id": api, "name": name, "public_contract": local("plain")},
            {"op": "bind", "interface": local(api), "implementation": local(name),
             "expected_implementation": None},
        ])

    for lane in LANES:
        name = lane.lower()
        if lane == "Bool":
            body = """{
                builtin::atomic_store_bool(cell, true, Release);
                let old = builtin::atomic_fetch_xor_bool(cell, true, SeqCst);
                let weak = builtin::atomic_compare_exchange_weak_bool(cell, false, true, AcqRel, Acquire);
                let was_replaced = builtin::atomic_exchange_bool(cell, false, SeqCst);
                old && !weak.observed && was_replaced == weak.success
            }"""
        else:
            width = int(lane[1:])
            signed = lane.startswith("I")
            maximum = (1 << (width - int(signed))) - 1
            wrapped = -(1 << (width - 1)) if signed else 0
            body = f"""{{
                builtin::atomic_store_{name}(cell, {maximum}{name}, Release);
                let old = builtin::atomic_fetch_add_{name}(cell, 1{name}, AcqRel);
                let failure = builtin::atomic_compare_exchange_{name}(cell, 7{name}, 8{name}, AcqRel, Acquire);
                let previous = builtin::atomic_exchange_{name}(cell, 1{name}, SeqCst);
                let final_value = builtin::atomic_load_{name}(cell, Acquire);
                if failure.success || failure.observed != {wrapped}{name} ||
                    previous != {wrapped}{name} || final_value != 1{name} {{
                    0{name}
                }} else {{ old }}
            }}"""
        export(name, f"(cell: AtomicRef<{lane}>) -> {lane}", body)
    export("local_cell", "() -> U8", """{
        let cell: Atomic<U8> = builtin::atomic_new_u8(36u8);
        builtin::atomic_fence(SeqCst);
        builtin::atomic_load_u8(&cell, Acquire)
    }""")
    export("integer_fetches", "(cell: AtomicRef<U32>) -> Bool", """{
        builtin::atomic_store_u32(cell, 12u32, Relaxed);
        let a = builtin::atomic_fetch_and_u32(cell, 10u32, Relaxed);
        let b = builtin::atomic_fetch_or_u32(cell, 1u32, Relaxed);
        let c = builtin::atomic_fetch_xor_u32(cell, 3u32, Relaxed);
        let d = builtin::atomic_fetch_nand_u32(cell, 6u32, Relaxed);
        let e = builtin::atomic_fetch_max_u32(cell, 15u32, Relaxed);
        let f = builtin::atomic_fetch_min_u32(cell, 15u32, Relaxed);
        let g = builtin::atomic_fetch_sub_u32(cell, 1u32, Relaxed);
        let result = builtin::atomic_load_u32(cell, Relaxed);
        a == 12 && b == 8 && c == 9 && d == 10 && e == 4294967293u32 &&
            f == 4294967293u32 && g == 15 && result == 14
    }""")
    for name, order in (("relaxed", "Relaxed"), ("sc", "SeqCst")):
        export(name, "(left: AtomicRef<U32>, right: AtomicRef<U32>) -> U32", f"""{{
            builtin::atomic_store_u32(left, 1u32, {order});
            builtin::atomic_load_u32(right, {order})
        }}""")
    return operations


def validate_negatives(client, workspace, edited, plain):
    workspace_id = workspace["workspace_id"]
    for label, signature, source, expected in (
        ("load-order", "(cell: AtomicRef<U32>) -> U32", "{ builtin::atomic_load_u32(cell, Release) }",
         "invalid atomic memory order"),
        ("store-order", "(cell: AtomicRef<U32>) -> Unit", "{ builtin::atomic_store_u32(cell, 1u32, Acquire) }",
         "invalid atomic memory order"),
        ("fence-order", "() -> Unit", "{ builtin::atomic_fence(Relaxed) }", "invalid atomic memory order"),
        ("failure-order", "(cell: AtomicRef<U32>) -> AtomicCompare<U32>",
         "{ builtin::atomic_compare_exchange_u32(cell, 0u32, 1u32, Release, Acquire) }",
         "invalid atomic memory order"),
        ("runtime-order", "(cell: AtomicRef<U32>, requested: AtomicOrder) -> U32",
         "{ builtin::atomic_load_u32(cell, requested) }", "expected a literal atomic memory order"),
        ("width", "(cell: AtomicRef<U128>) -> Unit", "{ }", "unsupported native atomic type"),
        ("raw", "(cell: AtomicRef<U32>) -> U32", "{ builtin__atomic_load_u32(cell, Relaxed) }",
         "may only be used in package builtin"),
    ):
        error = client.call("apply_change_set", apply_request(workspace_id, edited["revision"], label, [
            {"op": "put_function", "id": "invalid", "signature": signature,
             "canonical_body": source, "provided_contract": plain},
        ]), succeeds=False)
        assert expected in error["message"], error
        assert client.call("inspect_workspace", {"workspace_id": workspace_id})["revision"] == edited["revision"]


def check_lowered_source(compiler, directory, source, optimized):
    tag = "opt" if optimized else "debug"
    ir = directory / f"atomics-{tag}.ll"
    asm = directory / f"atomics-{tag}.s"
    subprocess.run([compiler, "--target=x86_64-unknown-linux-gnu", "--edition=2021", "--crate-type=rlib",
                    "--crate-name=atomic_probe", "-C", "opt-level=3" if optimized else "opt-level=0",
                    "-C", "target-cpu=x86-64",
                    f"--emit=llvm-ir={ir},asm={asm}", source],
                   check=True, timeout=30, capture_output=True)
    llvm = ir.read_text()
    machine = asm.read_text()
    for bits, suffix in ((8, "b"), (16, "w"), (32, "l"), (64, "q")):
        assert re.search(rf"load atomic i{bits}, .* acquire, align {bits // 8}", llvm), (tag, bits)
        assert re.search(rf"store atomic i{bits} .* release, align {bits // 8}", llvm), (tag, bits)
        assert re.search(rf"atomicrmw add .* i{bits} .* acq_rel, align {bits // 8}", llvm), (tag, bits)
        assert re.search(rf"cmpxchg .* i{bits} .* acq_rel acquire, align {bits // 8}", llvm), (tag, bits)
        assert re.search(rf"xadd{suffix}\b", machine), (tag, bits)
        assert re.search(rf"cmpxchg{suffix}\b", machine), (tag, bits)
    assert "cmpxchg weak" in llvm, tag
    assert "fence seq_cst" in llvm, tag


def check_observations(compiler, directory, output, optimized):
    exports = {name.split(".")[-1]: symbol for name, symbol in output["exports"].items()}
    checks = [
        "assert!(llmlang_native::" + exports["bool"] + "(&AtomicBool::new(false)));",
        "assert_eq!(std::mem::size_of::<AtomicBool>(), 1);",
        "assert_eq!(std::mem::align_of::<AtomicBool>(), 1);",
        "assert_eq!(llmlang_native::" + exports["local_cell"] + "(), 36);",
        "assert!(llmlang_native::" + exports["integer_fetches"] + "(&AtomicU32::new(0)));",
    ]
    for lane in LANES[1:]:
        kind = f"Atomic{lane.capitalize()}"
        rust = lane.lower()
        checks.extend([
            f"let cell = {kind}::new(0);",
            f"assert_eq!(llmlang_native::{exports[rust]}(&cell), {rust}::MAX);",
            "assert_eq!(cell.load(Ordering::Acquire), 1);",
            f"assert_eq!(std::mem::size_of::<{kind}>(), std::mem::size_of::<{rust}>());",
            f"assert_eq!(std::mem::align_of::<{kind}>(), std::mem::size_of::<{rust}>());",
        ])
    source = directory / "atomic-host.rs"
    source.write_text(f"""
use std::sync::Barrier;
use std::sync::atomic::*;

fn run(operation: fn(&AtomicU32, &AtomicU32) -> u32, order: &str) {{
    for _ in 0..96 {{
        let left = AtomicU32::new(0);
        let right = AtomicU32::new(0);
        let start = Barrier::new(2);
        let (a, b) = std::thread::scope(|scope| {{
            let one = scope.spawn(|| {{ start.wait(); operation(&left, &right) }});
            let two = scope.spawn(|| {{ start.wait(); operation(&right, &left) }});
            (one.join().unwrap(), two.join().unwrap())
        }});
        println!("{{order}} {{a}} {{b}}");
    }}
}}

fn main() {{
    {' '.join(checks)}
    run(llmlang_native::{exports["relaxed"]}, "relaxed");
    run(llmlang_native::{exports["sc"]}, "seq_cst");
}}
""")
    binary = directory / "atomic-host"
    subprocess.run([compiler, "--edition=2021", "--extern", f"llmlang_native={output['artifact']}",
                    "-C", "opt-level=3" if optimized else "opt-level=0", source, "-o", binary],
                   check=True, timeout=30)
    observed = subprocess.check_output([binary], text=True, timeout=30)
    for spelling in ("relaxed", "seq_cst"):
        order = Order(spelling)
        fixture = Fixture((Location("x", "x", 0, 4, 0), Location("y", "y", 0, 4, 0)), (
            (Store("store_x", "x", 1, order), Load("read_y", "y", order)),
            (Store("store_y", "y", 1, order), Load("read_x", "x", order)),
        ))
        allowed = {tuple(value for _, value in w.observations) for w in explore(fixture)}
        target = {tuple(map(int, row.split()[1:])) for row in observed.splitlines() if row.startswith(spelling + " ")}
        assert target and target.issubset(allowed), (optimized, spelling, target, allowed)


def check_atomics(client, directory, capture, executable):
    directory = Path(directory)
    primitives = publish(client.call)
    workspace = client.call("create_package", {"name": "atomic_check", "language_version": EDITION})
    manifest = {"op": "pin_dependency", "name": "builtin", "version": primitives["version"],
                "expected_version": None}
    applied = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "atomics", [
        manifest, *test_program(),
    ]))
    validate_negatives(client, workspace, applied, applied["identities"]["plain"])
    evidence = client.call("verify_workspace", scope(applied))["report"]["report"]
    assumptions = [row for row in evidence["primitive_boundaries"] if row["primitive"].startswith("builtin__atomic_")]
    assert assumptions and all(row["status"] == "ASSUMED" and row["primitive_contract_hash"] for row in assumptions)
    widths = {row["primitive_contract"]["width_bits"] for row in assumptions}
    assert widths == {None, 8, 16, 32, 64}, widths
    load = next(row for row in assumptions if row["primitive"] == "builtin__atomic_load_u32")
    implementation, contract = load["implementation_hash"], load["contract_hash"]
    prohibited = client.call("apply_change_set", apply_request(workspace["workspace_id"], applied["revision"], "direct", [
        {"op": "put_function", "id": "direct", "signature": "(cell: AtomicRef<U32>) -> U32",
         "canonical_body": f'{{ call("{implementation}", "{contract}", cell, Relaxed) }}',
         "provided_contract": applied["identities"]["plain"]},
    ]), succeeds=False)
    assert "platform-dependent calls require a binding" in prohibited["message"], prohibited
    builtin_workspace = client.call("open_workspace", {"snapshot_id": primitives["snapshot_id"]})
    forged = client.call("apply_change_set", apply_request(
        builtin_workspace["workspace_id"], builtin_workspace["revision"], "modified-wrapper", [
            {"op": "put_function", "id": "forged", "signature": "(cell: AtomicRef<U32>, order: AtomicOrder) -> U32",
             "canonical_body": "{ builtin__atomic_load_u32(cell, order) + 1u32 }",
             "provided_contract": contract, "arch": "x86_64", "os": "linux"},
        ]), succeeds=False)
    assert "requires its exact registered Linux x86-64 declaration" in forged["message"], forged
    alias = client.call("apply_change_set", apply_request(
        builtin_workspace["workspace_id"], builtin_workspace["revision"], "wrong-interface", [
            {"op": "put_interface", "id": "wrong_name", "name": "other_load", "public_contract": contract},
            {"op": "bind", "interface": local("wrong_name"), "implementation": implementation,
             "expected_implementation": None, "arch": "x86_64", "os": "linux"},
        ]), succeeds=False)
    assert "atomic interfaces require the exact matching builtin wrapper" in alias["message"], alias

    committed = client.call("commit_workspace", scope(applied))
    package = Path(committed["package_path"])
    snapshot_bytes = {path.name: path.read_bytes() for path in package.iterdir() if path.is_file()}
    selected = json.loads((package / "manifest.json").read_text())
    assert selected["dependencies"] == {"builtin": primitives["version"]}
    compiler = os.environ["LLMLANG_REAL_RUSTC"]
    # The import block shares the suite state directory; importing the
    # just-committed snapshots again is idempotent there.
    with server(executable, directory / "state") as fresh:
        builtin = fresh.call("import_package", {"path": primitives["package_path"]})
        assert builtin["snapshot_id"] == primitives["snapshot_id"]
        loaded = fresh.call("import_package", {"path": str(package)})
        assert loaded["snapshot_id"] == committed["snapshot_id"]
        for optimized in (False, True):
            output = fresh.call("build_package", {
                "snapshot_id": loaded["snapshot_id"], "target": "linux-x86_64", "optimize": optimized,
            })
            check_lowered_source(compiler, directory, capture, optimized)
            check_observations(compiler, directory, output, optimized)
    assert snapshot_bytes == {path.name: path.read_bytes() for path in package.iterdir() if path.is_file()}
