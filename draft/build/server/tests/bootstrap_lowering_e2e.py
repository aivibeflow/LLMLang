"""Lower the live compiler's projected record-offset helper through the typed LSX slice."""

from collections import Counter, defaultdict
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from bootstrap_c11_fixture import compare_consumers
from bootstrap_scalar_call_projection_e2e import observe
from bootstrap_scalar_e2e import COMPILER, COMPILER_BINDINGS, COMPILER_SNAPSHOT, PACKAGES, kernel, run_rust
from bootstrap_scalar_own_guard_e2e import project, publish_exact_slice
from bootstrap_spg_framing_e2e import make_byte_observer
from mcp_e2e import server, shutdown_suite_daemons


LOWERING = Path(__file__).resolve().with_name("fixtures") / "bootstrap_lowering"
LOWERING_SNAPSHOT = "5793bb522e0b93a10114e760c76836a6e568d507cd5fc7b2864c7d7e9e1aad0e"
LOWERING_EXPORT = "llmlang_source_1cf72ddd0e8fb3343e78417d873fca929caf82e1f961546c58fe6ff96fde8048"
C11_EXPORT = "llmlang_source_ce98c21473779882c4e7a9a779e52adbb468dbfe4273f0e986a311fdc103b039"
OFFSET = "40241c204762e55e99cf2df233668edabb2bb669f8d7d4f87aa52c7fdc827139"
VALIDATOR = "8dc9f7c8411264f3d20a5d692a51828960aa010e4a3bbbdc89606a0f9a10dda4"


def reachable(graph, root):
    targets = defaultdict(set)
    for call in graph["edges"]:
        targets[call["caller"]].add(call["callee"])
    pending = [root]
    found = set()
    while pending:
        caller = pending.pop()
        if caller not in found:
            found.add(caller)
            pending.extend(targets[caller] - found)
    return found


def check_inventory(client):
    data = client.call("inspect_spg", {"snapshot_id": COMPILER_SNAPSHOT, "include_record_graph": True})
    graph = data["call_graph"]
    owners = {node["id"]: node["package"] for node in graph["nodes"]}
    for binding, local_count in (("main", 32), ("run_frame", 7)):
        reached = reachable(graph, COMPILER_BINDINGS[f"{COMPILER}.{binding}"])
        assert Counter(owners[node] for node in reached) == {
            COMPILER: local_count, "stdlib": 7, "syscalls": 3, "builtin": 2,
        }, (binding, reached)
        assert {OFFSET, VALIDATOR} <= reached
    assert OFFSET in reachable(graph, VALIDATOR)


def link_adapter(work, artifact, level, export):
    source = work / "lower_lsx.rs"
    source.write_text(f"""use std::io::{{self, Read, Write}};

fn main() {{
    let mut incoming = Vec::new();
    io::stdin().read_to_end(&mut incoming).unwrap();
    let output = llmlang_native::{export}(&incoming);
    if output.is_empty() {{
        std::process::exit(1);
    }}
    io::stdout().write_all(&output).unwrap();
}}
""", encoding="utf-8")
    binary = work / f"projection_{export[-8:]}_O{level}"
    subprocess.run([
        os.environ.get("RUSTC", "rustc"), "--edition=2021",
        "-C", f"opt-level={level}", "--extern", f"llmlang_native={artifact}",
        str(source), "-o", str(binary),
    ], check=True, timeout=60)
    return binary


def record(opcode, value_type, failure, first, second=0, third=0, fourth=0):
    return bytes((ord(opcode), value_type, failure, first, second, third, fourth))


EXPECTED_OFFSET = b"LO1\x01" + b"".join((
    record("p", 1, 0, 0),
    record("c", 1, 0, 0),
    record("<", 2, 0, 0, 1),
    record("b", 0, 0, 2, 6),
    record("c", 1, 0, 255, 255, 255, 255),
    record("r", 0, 0, 4),
    record("c", 1, 0, 0, 0, 0, 255),
    record("<", 2, 0, 6, 0),
    record("b", 0, 0, 7, 11),
    record("c", 1, 0, 255, 255, 255, 255),
    record("r", 0, 0, 9),
    record("c", 1, 0, 0, 0, 0, 4),
    record("c", 1, 0, 0, 0, 0, 5),
    record("*", 1, 1, 0, 12),
    record("+", 1, 1, 11, 13),
    record("R", 0, 0, 14),
))


def check_lowered(work, lower, emitter, compiler, frame):
    assert kernel(lower, frame) == EXPECTED_OFFSET == kernel(lower, frame)
    arithmetic = b"LSX\x01p\x00\x00\x00\x00c\x00\x00\x00\x01+\x00\x01\x00\x00"
    assert kernel(lower, arithmetic) == b"LO1\x01" + b"".join((
        record("p", 1, 0, 0),
        record("c", 1, 0, 0, 0, 0, 1),
        record("+", 1, 1, 0, 1),
        record("R", 0, 0, 2),
    ))
    run_rust(work, kernel(compiler, arithmetic), b"""
        assert_eq!(scalar(5), Some(6));
        assert_eq!(scalar(i32::MAX), None);
    """)
    # The original validator accepts subtraction, which this slice leaves outside the profile.
    subtraction = arithmetic.replace(b"+", b"-")
    assert b"checked_sub" in kernel(compiler, subtraction)
    for refused in (
        b"",
        frame[:3],
        b"LS1" + frame[3:],
        b"LSX\x02" + frame[4:],
        frame[:-1],
        frame + bytes(1285),
        frame[:4 + 3 * 5 + 1] + bytes((0,)) + frame[4 + 3 * 5 + 2:],
        frame[:-4] + bytes((255, 13, 0, 0)),
        subtraction,
    ):
        kernel(lower, refused, status=1)
        kernel(emitter, refused, status=1)


def check_c11(work, level, emitter, compiler, frame):
    offset_indices = [-2_147_483_648, -1, *range(256), 256, 2_147_483_647]
    # The negative branch is taken only for negative inputs. It overflows
    # there, while skipping that same arithmetic returns the success value -1.
    guard = (b"LSX\x01"
             b"p\x00\x00\x00\x00c\x00\x00\x00\x00"
             b"<\x00\x01\x00\x00b\x02\x08\x00\x00"
             b"c\x7f\xff\xff\xffc\x00\x00\x00\x01"
             b"+\x04\x05\x00\x00r\x06\x00\x00\x00c\xff\xff\xff\xff")
    # Multiplication has a distinct overflow boundary, including MIN * -1.
    multiplication = b"LSX\x01p\x00\x00\x00\x00c\xff\xff\xff\xff*\x00\x01\x00\x00"
    cases = (
        ("offset", frame, offset_indices, [-1, -1, *[4 + 5*i for i in range(256)], -1, -1]),
        ("guard", guard, [-1, 0, 1], [None, -1, -1]),
        ("multiply", multiplication, [-2_147_483_648, -1, 0, 1, 2_147_483_647],
         [None, 1, 0, -1, -2_147_483_647]),
    )
    emitted = {}
    for label, program, values, expected in cases:
        c = kernel(emitter, program)
        assert c == kernel(emitter, program)
        rust = kernel(compiler, program)
        digest = compare_consumers(work, level, c, rust, values, expected)
        emitted[label] = c
        print(f"C11 {label} O{level}: {digest}", flush=True)
    return emitted


def main():
    host = Path(sys.argv[1]).resolve(strict=True)
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        try:
            with server(host, work / "state") as client:
                for name in ("builtin", "syscalls", "stdlib", COMPILER, "bootstrap_spg_framing"):
                    published = client.call("import_package", {"path": str(PACKAGES / name)})
                    if name == COMPILER:
                        assert published["snapshot_id"] == COMPILER_SNAPSHOT
                    if name == "bootstrap_spg_framing":
                        reader = published
                check_inventory(client)
                inputs, pins = publish_exact_slice(
                    client, COMPILER_SNAPSHOT, signature_text="(index: I32) -> I32",
                    interface="bootstrap_lowering_offset_fixture.offset", validator_uses=1,
                )
                assert pins[0] == OFFSET
                source = Path(inputs["package_path"])
                observer = make_byte_observer(client, reader)
                rows = observe(observer, source, "functions") + observe(observer, source, "function_signatures")
                imported = client.call("import_package", {"path": str(LOWERING)})
                assert imported["snapshot_id"] == LOWERING_SNAPSHOT
                reference_emission = None
                for level in (0, 3):
                    settings = {"target": "linux-x86_64", "optimize": level == 3}
                    compiler = client.call("build_package", {"snapshot_id": COMPILER_SNAPSHOT, **settings})["artifact"]
                    frame = project(compiler, pins, rows)
                    rust = kernel(compiler, frame)
                    run_rust(work, rust, b"""
                        for index in 0..=255 {
                            assert_eq!(scalar(index), Some(4 + 5 * index));
                        }
                        for index in [i32::MIN, -1, 256, i32::MAX] {
                            assert_eq!(scalar(index), Some(-1));
                        }
                    """)
                    built = client.call("build_package", {"snapshot_id": LOWERING_SNAPSHOT, **settings})
                    assert built["exports"] == {
                        "bootstrap_lowering.lower_lsx": LOWERING_EXPORT,
                        "bootstrap_lowering.emit_c11": C11_EXPORT,
                    }
                    lower = link_adapter(work, built["artifact"], level, LOWERING_EXPORT)
                    emitter = link_adapter(work, built["artifact"], level, C11_EXPORT)
                    check_lowered(work, lower, emitter, compiler, frame)
                    emission = check_c11(work, level, emitter, compiler, frame)
                    if reference_emission is not None:
                        assert emission == reference_emission
                    reference_emission = emission
        finally:
            shutdown_suite_daemons()
    print("bootstrap_lowering_e2e: passed")


if __name__ == "__main__":
    main()
