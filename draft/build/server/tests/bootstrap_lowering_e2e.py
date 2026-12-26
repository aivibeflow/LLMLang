"""Compare C11 and Rust for live v24 record-offset and opcode-read projections."""

from collections import Counter, defaultdict
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from bootstrap_c11_fixture import compare_consumers, compile_and_compare
from bootstrap_scalar_call_projection_e2e import observe
from bootstrap_scalar_e2e import COMPILER, COMPILER_BINDINGS, COMPILER_SNAPSHOT, PACKAGES, kernel, run_rust
from bootstrap_scalar_own_guard_e2e import project, publish_exact_slice
from bootstrap_scalar_own_read_e2e import SIGNATURE as READ_SIGNATURE, check_source_rejections
from bootstrap_spg_framing_e2e import historical_package, make_byte_observer
from mcp_e2e import server, shutdown_suite_daemons


LOWERING = Path(__file__).resolve().with_name("fixtures") / "bootstrap_lowering"
LOWERING_SNAPSHOT = json.loads((LOWERING / "package.json").read_text())["snapshot_id"]
LOWERING_EXPORT = "llmlang_source_eed52b92a4f0cb33ea8a62eb0d456530c4305b193320b1da8d624eaa89b3f485"
PROGRAM_EMIT_EXPORT = "llmlang_source_f2a9c950c17a008fdb8876c8a411b1ef3e0d3b83901ad5f29cc46bcfee2868d8"
C11_EXPORT = "llmlang_source_a37cfa00e909bc2a9d744776ace7ed25f4f9065126d61c3b1d2492189f5b70a4"
READ_LOWERING_EXPORT = "llmlang_source_b912f265e75782972b56d5278de4f160384dcc6fd7055663cb90bc14d145354a"
READ = "c9a88278ef7f90135613ec97fd04e9b72b4a1e0fa30ca75d4006778351fa150c"
READ_CONSUMER = Path(__file__).with_name("fixtures") / "bootstrap_c11_read_consumer.c"

READ_RUST_CONSUMER = b"""
fn main() {
    use std::io::{self, BufRead};
    let storage: Vec<u8> = (0..1285).map(|byte| byte as u8).collect();
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let (length, offset) = line.split_once(' ').unwrap();
        let length = length.parse::<usize>().unwrap();
        let offset = offset.parse::<i32>().unwrap();
        match scalar(&storage[..length], offset) {
            Some(value) => println!("ok:{value}"),
            None => println!("overflow"),
        }
    }
}
"""

SPAN_LOWER_EXPORT = "llmlang_source_8de0f1e687438b3a8c9cdf9c7200830ef4143a071d8e1db333e0c8cabde47fa1"
SPAN_EMIT_EXPORT = "llmlang_source_9b6b69621494775815204f33d84fc3ae72b9bb168e999562cbf9f947261e77d5"
BUNDLE_EMIT_EXPORT = "llmlang_source_37146267b8318e15ea50a78ea8c35fb209cbdedc185e91cddf0a45c2ec898b95"
CAPACITY_EMIT_EXPORT = "llmlang_source_fad6ea2cb793d0a3d3fe29e30705888b36ee081ce8d1f1d319b91d3c219e35bc"
SCOPE_LOWER_EXPORT = "llmlang_source_0e3e23a87c7dfd79cdb444c26fff5c0292d06dd168059ab85ac38569bed0cbeb"
SCOPE_EMIT_EXPORT = "llmlang_source_95faef0359c88dded491ae5abbe1ede3449d3e776c86fe96ffbcd33551a8a0e0"
OPERAND_LOWER_EXPORT = "llmlang_source_98f5dbf0d213b9b0a25b23c98c45a30cbccd213e55038e053681fc6ce645f380"
VALIDATOR_EMIT_EXPORT = "llmlang_source_bc00cd3059dda8dc1c32c55d11be43337804305f950d145a1af7ded56d15d99f"
OPERAND_EMIT_EXPORT = "llmlang_source_f85088f00fc0acea8ee82b8a3037c99b314c5b72bda756d10bb343fe292bac0b"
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
        assert {OFFSET, READ, VALIDATOR} <= reached
    assert {OFFSET, READ} <= reachable(graph, VALIDATOR)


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
    subtraction = arithmetic.replace(b"+", b"-")
    assert b"checked_sub" in kernel(compiler, subtraction)
    assert kernel(lower, subtraction) == kernel(lower, arithmetic).replace(b"+", b"-")
    assert b" - (int64_t)" in kernel(emitter, subtraction)
    for refused in (
        b"",
        frame[:3],
        b"LS1" + frame[3:],
        b"LSX\x02" + frame[4:],
        frame[:-1],
        frame + bytes(1285),
        frame[:4 + 3 * 5 + 1] + bytes((0,)) + frame[4 + 3 * 5 + 2:],
        frame[:-4] + bytes((255, 13, 0, 0)),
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


def check_read(work, level, lower, emitter, compiler, pins, functions, signatures):
    frame = project(compiler, pins, functions + signatures)
    assert frame.startswith(b"LSR\x02")
    assert frame == project(compiler, pins, functions + signatures)
    typed = b"LO1\x02" + b"".join((
        record("p", 3, 0, 0),
        record("p", 1, 0, 1),
        record("c", 1, 0, 255, 255, 255, 255),
        record("G", 1, 0, 0, 1, 2),
        record("R", 0, 0, 3),
    ))
    assert kernel(lower, frame) == typed
    # A valid wire control distinguishes transported constants from fixture literals.
    alternate_fallback = frame[:18] + b"\xfe" + frame[19:]
    assert kernel(lower, alternate_fallback) == typed[:24] + b"\xfe" + typed[25:]
    c = kernel(emitter, frame)
    assert c == kernel(emitter, frame)
    rust = kernel(compiler, frame) + READ_RUST_CONSUMER
    lengths = (0, 1, 2, 127, 128, 256, 1284, 1285)
    offsets = {-2_147_483_648, -1, 2_147_483_647, *range(256)}
    offsets.update(length + delta for length in lengths for delta in (-1, 0, 1))
    cases = [(length, offset) for length in lengths for offset in sorted(offsets)]
    data = "".join(f"{length} {offset}\n" for length, offset in cases).encode()
    wanted = "".join(
        f"ok:{offset % 256 if 0 <= offset < length else -1}\n" for length, offset in cases
    ).encode()
    digest = compile_and_compare(work, level, c, rust, READ_CONSUMER, data, wanted)
    # A real tag with the wrong operand kind must fail without translated bytes.
    scalar_as_slice = frame[:-4] + bytes((1, 1, 2, 0))
    kernel(compiler, scalar_as_slice, status=1)
    # A valid LSR function with a different shape is outside the C11 profile.
    other_shape = b"LSR\x02c\x00\x00\x00\x00"
    assert b"Some(" in kernel(compiler, other_shape)
    for refused in (frame[:-1], scalar_as_slice, other_shape):
        kernel(lower, refused, status=1)
        kernel(emitter, refused, status=1)
    check_source_rejections(compiler, pins, functions, signatures)
    print(f"C11 guarded read O{level}: {len(cases)} cases, {digest}", flush=True)
    return c


def main():
    host = Path(sys.argv[1]).resolve(strict=True)
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        try:
            with server(host, work / "state") as client:
                for name in ("builtin", "syscalls", "darwin_io", "stdlib", COMPILER, "bootstrap_spg_framing"):
                    published = client.call("import_package", {"path": str(historical_package(name))})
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
                read_inputs, read_pins = publish_exact_slice(
                    client, COMPILER_SNAPSHOT, signature_text=READ_SIGNATURE,
                    interface="bootstrap_lowering_read_fixture.opcode", validator_uses=1,
                )
                assert read_pins[0] == READ
                observer = make_byte_observer(client, reader)
                source = Path(inputs["package_path"])
                rows = observe(observer, source, "functions") + observe(observer, source, "function_signatures")
                read_source = Path(read_inputs["package_path"])
                read_rows = tuple(observe(observer, read_source, table) for table in ("functions", "function_signatures"))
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
                        "bootstrap_lowering.lower_lsr": READ_LOWERING_EXPORT,
                        "bootstrap_lowering.lower_span": SPAN_LOWER_EXPORT,
                        "bootstrap_lowering.emit_span_c11": SPAN_EMIT_EXPORT,
                        "bootstrap_lowering.emit_bundle_c11": BUNDLE_EMIT_EXPORT,
                        "bootstrap_lowering.emit_capacity_c11": CAPACITY_EMIT_EXPORT,
                        "bootstrap_lowering.lower_validator_scope": SCOPE_LOWER_EXPORT,
                        "bootstrap_lowering.emit_validator_scope_c11": SCOPE_EMIT_EXPORT,
                        "bootstrap_lowering.lower_validator_operands": OPERAND_LOWER_EXPORT,
                        "bootstrap_lowering.emit_validator_operands_c11": OPERAND_EMIT_EXPORT,
                        "bootstrap_lowering.emit_validator_c11": VALIDATOR_EMIT_EXPORT,
                        "bootstrap_lowering.emit_c11": C11_EXPORT,
                        "bootstrap_lowering.emit_program_c11": PROGRAM_EMIT_EXPORT,
                    }
                    lower = link_adapter(work, built["artifact"], level, LOWERING_EXPORT)
                    emitter = link_adapter(work, built["artifact"], level, C11_EXPORT)
                    check_lowered(work, lower, emitter, compiler, frame)
                    emission = check_c11(work, level, emitter, compiler, frame)
                    read_lower = link_adapter(work, built["artifact"], level, READ_LOWERING_EXPORT)
                    emission["read"] = check_read(work, level, read_lower, emitter, compiler, read_pins, *read_rows)
                    if reference_emission is not None:
                        assert emission == reference_emission
                    reference_emission = emission
        finally:
            shutdown_suite_daemons()
    print("bootstrap_lowering_e2e: passed")


if __name__ == "__main__":
    main()
