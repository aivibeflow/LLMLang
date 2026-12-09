"""Compare the emitted v24 frame-span caller and both exact callees at O0/O3."""

from pathlib import Path
import sys
import tempfile

from bootstrap_c11_fixture import compile_and_compare
from bootstrap_lowering_e2e import (
    C11_EXPORT, LOWERING, LOWERING_SNAPSHOT, OFFSET, READ, SPAN_EMIT_EXPORT, SPAN_LOWER_EXPORT,
    link_adapter, record,
)
from bootstrap_scalar_call_projection_e2e import corrupt_hash, field_spans, observe
from bootstrap_scalar_e2e import COMPILER, COMPILER_SNAPSHOT, PACKAGES, kernel
from bootstrap_scalar_own_frame_loop_e2e import (
    check_rejections, emit, publish_exact_span, row_bytes,
)
from bootstrap_scalar_own_guard_e2e import project
from bootstrap_spg_framing_e2e import make_byte_observer
from mcp_e2e import server, shutdown_suite_daemons


SPAN = "5719c493aed854c2dff5b4cdd11f541cdacd00f8639f7f709dac159558f0f274"
CONSUMER = Path(__file__).with_name("fixtures") / "bootstrap_c11_span_consumer.c"

RUST_CONSUMER = b"""
fn main() {
    use std::io::{self, BufRead};
    let storage: Vec<u8> = (0..1285).map(|byte| byte as u8).collect();
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let (length, count) = line.split_once(' ').unwrap();
        let length = length.parse::<usize>().unwrap();
        let count = count.parse::<i32>().unwrap();
        match scalar(&storage[..length], count) {
            Some(value) => println!("ok:{value}"),
            None => println!("overflow"),
        }
    }
}
"""

SPAN_TAPE = b"".join((
    record("U", 0, 0, 1, 1, 1, 0),  # validate count in 1..=256
    record("V", 1, 0, 2, 0),
    record("V", 1, 0, 3, 4),
    record("L", 0, 0, 2, 1),
    record("K", 1, 2, 4, 0, 2),  # offset(index), failure returns some zero
    record("U", 0, 0, 4, 0, 4, 255),
    record("A", 1, 1, 5, 4, 4),
    record("K", 1, 1, 6, 1, 0, 5),  # read(input, last)
    record("H", 0, 0, 6, 0),
    record("S", 0, 1, 3, 5, 1),
    record("S", 0, 1, 2, 2, 1),
    record("E", 0, 0, 0),
    record("K", 1, 1, 6, 1, 0, 3),  # read(input, end)
    record("H", 0, 0, 6, 1),
    record("R", 0, 0, 1),
))


def compare_span(work, level, c, rust):
    cases = {
        (4 + 5 * count + delta, count)
        for count in range(1, 257) for delta in (-1, 0, 1)
    }
    cases.update(
        (length, count)
        for length in (0, 3, 4, 8, 9, 10, 1283, 1284, 1285)
        for count in (-2_147_483_648, -1, 0, 1, 2, 255, 256, 257, 2_147_483_647)
    )
    ordered = sorted(cases)
    data = "".join(f"{length} {count}\n" for length, count in ordered).encode()
    wanted = "".join(
        f"ok:{int(1 <= count <= 256 and length == 4 + 5 * count)}\n"
        for length, count in ordered
    ).encode()
    digest = compile_and_compare(work, level, c, rust + RUST_CONSUMER, CONSUMER, data, wanted)
    print(f"C11 pinned span O{level}: {len(cases)} cases, {digest}", flush=True)


def check_call_failure(work, level, c, rust, pins):
    # Replace one link unit at a time to drive failure edges unreachable on
    # ordinary valid counts. Keep the real generated caller in both binaries.
    c_offset_refusal = b"""
#include <stdbool.h>
#include <stdint.h>
bool bootstrap_scalar_i32(int32_t index, int32_t *out) {
    (void)index; (void)out; return false;
}
"""
    c_read_refusal = b"""
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
bool bootstrap_read_i32(const uint8_t *input, size_t length, int32_t offset, int32_t *out) {
    (void)input; (void)length; (void)offset; (void)out; return false;
}
"""
    offset_name = "_".join(("pinned", *pins["offset"][:2]))
    read_name = "_".join(("pinned", *pins["byte"][:2]))
    rust_offset_refusal = f"fn {offset_name}(_: i32) -> Option<i32> {{ None }}\n".encode()
    rust_read_refusal = f"fn {read_name}(_: &[u8], _: i32) -> Option<i32> {{ None }}\n".encode()
    caller, c_offset, c_read = c
    rust_offset, rust_read, rust_caller = rust
    for c_modules, rust_modules, expected in (
        ((caller, c_offset_refusal, c_read), (rust_offset_refusal, rust_read, rust_caller), b"ok:0\n"),
        ((caller, c_offset, c_read_refusal), (rust_offset, rust_read_refusal, rust_caller), b"overflow\n"),
    ):
        compile_and_compare(
            work, level, c_modules, b"".join(rust_modules) + RUST_CONSUMER,
            CONSUMER, b"9 1\n", expected,
        )


def check_refusal(lower, emitter, rows, pin_bytes):
    body = field_spans(rows)[1]
    source = rows[body]
    malformed = [
        pin_bytes + rows[:-1],
        pin_bytes + rows + rows,
        pin_bytes[:192] + pin_bytes[320:] + pin_bytes[192:320] + rows,
    ]
    for position in range(0, len(pin_bytes), 64):
        malformed.append(corrupt_hash(pin_bytes, position) + rows)
    for old, new in (
        (b", input, last)", b", last, input)"),
        (b", input, last)", b", input, end)"),
        (b", input, end)", b", input, last)"),
    ):
        replacement = source.replace(old, new, 1)
        assert replacement != source
        packet = rows[:body.start - 4] + len(replacement).to_bytes(4, "little") + replacement + rows[body.stop:]
        malformed.append(pin_bytes + packet)

    for packet in malformed:
        kernel(lower, packet, status=1)
        kernel(emitter, packet, status=1)


def main():
    host = Path(sys.argv[1]).resolve(strict=True)
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        try:
            with server(host, work / "state") as client:
                imports = {
                    name: client.call("import_package", {"path": str(PACKAGES / name)})
                    for name in ("builtin", "syscalls", "stdlib", COMPILER, "bootstrap_spg_framing")
                }
                assert imports[COMPILER]["snapshot_id"] == COMPILER_SNAPSHOT
                snapshot = client.call("import_package", {"path": str(LOWERING)})
                assert snapshot["snapshot_id"] == LOWERING_SNAPSHOT
                replay, pins = publish_exact_span(client, COMPILER_SNAPSHOT)
                assert {name: pin[0] for name, pin in pins.items()} == {
                    "span": SPAN, "offset": OFFSET, "byte": READ,
                }
                observer = make_byte_observer(client, imports["bootstrap_spg_framing"])
                package = Path(replay["package_path"])
                functions = observe(observer, package, "functions")
                signatures = observe(observer, package, "function_signatures")
                selected = {
                    name: row_bytes(functions, pin[0], 6) + row_bytes(signatures, pin[2], 2)
                    for name, pin in pins.items()
                }
                span_pins = pins["span"] + pins["offset"][:2] + pins["byte"][:2]
                pin_bytes = "".join(span_pins).encode()
                request = pin_bytes + selected["span"]
                previous = None
                for level in (0, 3):
                    settings = {"target": "linux-x86_64", "optimize": level == 3}
                    compiler = client.call("build_package", {"snapshot_id": COMPILER_SNAPSHOT, **settings})["artifact"]
                    fixture = client.call("build_package", {"snapshot_id": LOWERING_SNAPSHOT, **settings})
                    helpers = link_adapter(work, fixture["artifact"], level, C11_EXPORT)
                    lower = link_adapter(work, fixture["artifact"], level, SPAN_LOWER_EXPORT)
                    emitter = link_adapter(work, fixture["artifact"], level, SPAN_EMIT_EXPORT)
                    assert kernel(lower, request) == b"LF1" + pin_bytes[192:] + SPAN_TAPE
                    caller = kernel(emitter, request)
                    assert caller == kernel(emitter, request)
                    for start in (192, 320):
                        assert pin_bytes[start:start + 128] in caller
                    callees = tuple(
                        kernel(helpers, project(compiler, pins[name], selected[name]))
                        for name in ("offset", "byte")
                    )
                    c = caller, *callees
                    if previous is not None:
                        assert c == previous
                    previous = c
                    rust_helpers = tuple(
                        emit(compiler, "project-helper", pins[name], selected[name])
                        for name in ("offset", "byte")
                    )
                    rust = (*rust_helpers, emit(compiler, "project-frame", span_pins, selected["span"]))
                    compare_span(work, level, c, b"".join(rust))
                    check_call_failure(work, level, c, rust, pins)
                    check_refusal(lower, emitter, selected["span"], pin_bytes)
                    check_rejections(compiler, selected, span_pins, pins)
        finally:
            shutdown_suite_daemons()
    print("bootstrap_c11_span_e2e: passed")


if __name__ == "__main__":
    main()
