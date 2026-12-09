"""Compare the emitted v24 frame-span caller and both exact callees at O0/O3."""

from hashlib import sha256
from itertools import product
from pathlib import Path
import struct
import sys
import tempfile

from bootstrap_c11_fixture import CONTRACT, check_compiler_io, compile_and_compare, compiler_package
from bootstrap_lowering_e2e import (
    BUNDLE_EMIT_EXPORT, C11_EXPORT, CAPACITY_EMIT_EXPORT, LOWERING, LOWERING_SNAPSHOT,
    OFFSET, READ, SPAN_EMIT_EXPORT, SPAN_LOWER_EXPORT, VALIDATOR, link_adapter, record,
)
from bootstrap_scalar_call_projection_e2e import corrupt_hash, field_spans, observe
from bootstrap_scalar_e2e import COMPILER, COMPILER_SNAPSHOT, PACKAGES, kernel
from bootstrap_scalar_own_frame_loop_e2e import (
    check_rejections, emit, publish_exact_span, row_bytes,
)
from bootstrap_scalar_own_guard_e2e import project, publish_exact_slice
from bootstrap_spg_framing_e2e import bundled_fields_row, make_byte_observer
from libc_fixtures import export, publish_package
from mcp_e2e import server, shutdown_suite_daemons


GRAPH_SITE_INTERFACE = "bootstrap_c11_span_source_probe.graph_sites"
GRAPH_SITES = "bb908e3a80bd15f340ee6ec96b5d94b911fbe6d9f1904cbb89b8f1d1b1923084"
SITE_INTERFACE = "bootstrap_c11_span_source_probe.sites"
SPAN_SITES = "afef7452a660b9293b91fc5225aea814f48ee987386307b57d80a0f55024b26a"
SPAN = "5719c493aed854c2dff5b4cdd11f541cdacd00f8639f7f709dac159558f0f274"
CAPACITY = "5209a0ce2db345ef13c44c84f1e1237b682b60036da2162b67f29a4a9338be90"
CAPACITY_CONSUMER = Path(__file__).with_name("fixtures") / "bootstrap_c11_capacity_consumer.c"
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


def compare_span(work, level, c, rust, label="pinned span"):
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
    print(f"C11 {label} O{level}: {len(cases)} cases, {digest}", flush=True)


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


def pack_rows(rows):
    return b"".join(len(row).to_bytes(4, "little") + row for row in rows)


def prepared_request(rows):
    return COMPILER_SNAPSHOT.encode() + pack_rows(rows)


def source_site_probe(client, snapshot):
    body = f'{{ call("{SPAN_SITES}", "{CONTRACT}", row) }}'
    graph = f'{{ call("{GRAPH_SITES}", "{CONTRACT}", row) }}'
    return publish_package(client.call, "bootstrap_c11_span_source_probe", {"bootstrap_lowering": snapshot}, [
        *export(SITE_INTERFACE, "(row: ByteSlice) -> ByteVec", body),
        *export(GRAPH_SITE_INTERFACE, "(row: ByteSlice) -> ByteVec", graph),
    ])


def verify_source_sites(probe, row, tape):
    body = row[field_spans(row)[1]]
    sites = kernel(probe, row)
    assert sites[:32] == sha256(body).digest()
    first, first_end, second, second_end = struct.unpack("<4H", sites[32:])
    needle = f'call("{READ}", "{CONTRACT}", input, '.encode()
    assert 0 <= first < first_end <= second < second_end <= len(body)
    assert body[first:first_end] == needle + b"last)"
    assert body[second:second_end] == needle + b"end)"
    # Each receipt range names one occurrence, even though the callee,
    # required contract, and borrowed input slot are identical.
    reads = [tape[i:i + 7] for i in range(259, len(tape), 7)
             if tape[i] == ord("K") and tape[i + 4] == 1]
    assert reads == [record("K", 1, 1, 6, 1, 0, 5), record("K", 1, 1, 6, 1, 0, 3)]
    print(f"Canonical span body {sites[:32].hex()}: read(last) [{first}, {first_end}), "
          f"read(end) [{second}, {second_end})", flush=True)
    return sites


def verify_graph_sites(probe, row, anchors):
    body = row[field_spans(row)[1]]
    receipt = kernel(probe, row)
    assert receipt[:32] == sha256(body).digest()
    ranges = list(struct.iter_unpack("<HH", receipt[32:]))
    assert len(ranges) == len(anchors)
    previous_end = 0
    for (start, end), text in zip(ranges, anchors, strict=True):
        assert previous_end <= start < end <= len(body)
        assert body[start:end] == text
        previous_end = end
    return receipt[:32].hex(), ranges


def check_closed_bundle(work, level, bundle, command, site_probe, selected, pins, rust, tape):
    caller, offset, byte = (selected[name] for name in ("span", "offset", "byte"))
    request = pack_rows((caller, offset, byte))
    selected = COMPILER_SNAPSHOT.encode() + request
    output = kernel(command, selected)
    assert output == kernel(command, selected) == kernel(bundle, request)
    sites = verify_source_sites(site_probe, caller, tape)
    for name in ("offset", "byte"):
        symbol = "_".join(("llm", *pins[name][:2])).encode()
        assert output.count(b"bool " + symbol + b"(") == 2  # declaration and definition
        assert b"if (!" + symbol + b"(" in output

    compare_span(work, level, output, rust, label="prepared SPG span command")
    # A validly framed callee with changed bytes cannot pass exact row admission.
    offset_change = offset.replace(b"255_i32", b"254_i32", 1)
    assert offset_change != offset and len(offset_change) == len(offset)
    _, validator_row = bundled_fields_row(PACKAGES / COMPILER, VALIDATOR)
    stale = caller.replace(b"end = last + 1_i32", b"end = last + 2_i32", 1)
    swapped = caller.replace(b", input, last)", b", input, @swap@)", 1)
    swapped = swapped.replace(b", input, end)", b", input, last)", 1).replace(b", input, @swap@)", b", input, end)", 1)
    for changed in stale, swapped:
        assert changed != caller and len(changed) == len(caller)
        kernel(site_probe, changed, status=1)
    refused = (
        pack_rows((caller, byte, offset)),
        pack_rows((caller, offset)),
        pack_rows((caller, offset, byte, byte)),
        pack_rows((caller, offset_change, byte)),
        pack_rows((validator_row, offset, byte)),
        pack_rows((stale, offset, byte)),
        pack_rows((swapped, offset, byte)),
        request[:-1],
        request + bytes(4097 - len(request)),
    )
    for packet in refused:
        kernel(bundle, packet, status=1)
        kernel(command, COMPILER_SNAPSHOT.encode() + packet, status=1)
    kernel(command, LOWERING_SNAPSHOT.encode() + request, status=1)
    kernel(command, request, status=1)
    check_compiler_io(command, selected, work)
    print(f"Prepared request O{level}: {len(request)} bytes {sha256(request).hexdigest()}, "
          f"{len(refused)} silent refusals and 3 I/O failures", flush=True)
    return output, sites



def check_capacity(work, level, capacity, compiler, command, source_probe, pins, row):
    c = kernel(command, prepared_request((row,)))
    assert c == kernel(capacity, row) == kernel(command, prepared_request((row,)))
    identity, ranges = verify_graph_sites(source_probe, row, (b"capacity < length",))
    print(f"Canonical capacity body {identity}: comparison {ranges[0]}", flush=True)
    rust = kernel(compiler, project(compiler, pins, row)) + b"""
fn main() {
    use std::io::{self, BufRead};
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let (length, capacity) = line.split_once(' ').unwrap();
        match scalar(length.parse().unwrap(), capacity.parse().unwrap()) {
            Some(value) => println!("ok:{value}"),
            None => println!("overflow"),
        }
    }
}
"""
    values = (-2_147_483_648, -1, 0, 1, 8, 9, 1283, 1284, 1285, 2_147_483_647)
    cases = list(product(values, repeat=2))
    data = "".join(f"{length} {capacity}\n" for length, capacity in cases).encode()
    expected = "".join(f"ok:{int(length <= capacity)}\n" for length, capacity in cases).encode()
    digest = compile_and_compare(work, level, c, rust, CAPACITY_CONSUMER, data, expected)
    changed = row.replace(b"capacity < length", b"length < capacity", 1)
    assert len(changed) == len(row) and changed != row
    for refused in (changed, row[:-1], row + row):
        kernel(capacity, refused, status=1)
        kernel(command, prepared_request((refused,)), status=1)
    print(f"C11 pinned capacity O{level}: {len(cases)} cases, {digest}", flush=True)
    return c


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
                _, pins = publish_exact_span(client, COMPILER_SNAPSHOT)
                assert {name: pin[0] for name, pin in pins.items()} == {
                    "span": SPAN, "offset": OFFSET, "byte": READ,
                }
                _, capacity_pins = publish_exact_slice(
                    client, COMPILER_SNAPSHOT, interface="bootstrap_lowering_capacity_fixture.check",
                )
                assert capacity_pins[0] == CAPACITY
                observer = make_byte_observer(client, imports["bootstrap_spg_framing"])
                package = PACKAGES / COMPILER
                functions = observe(observer, package, "functions")
                signatures = observe(observer, package, "function_signatures")
                capacity_row = row_bytes(functions, capacity_pins[0], 6) + row_bytes(signatures, capacity_pins[2], 2)
                selected = {
                    name: row_bytes(functions, pin[0], 6) + row_bytes(signatures, pin[2], 2)
                    for name, pin in pins.items()
                }
                span_pins = pins["span"] + pins["offset"][:2] + pins["byte"][:2]
                pin_bytes = "".join(span_pins).encode()
                request = pin_bytes + selected["span"]
                prepared = compiler_package(client, snapshot, prepared_spg=True)
                sites = source_site_probe(client, snapshot)
                previous = None
                previous_closed = None
                for level in (0, 3):
                    settings = {"target": "linux-x86_64", "optimize": level == 3}
                    compiler = client.call("build_package", {"snapshot_id": COMPILER_SNAPSHOT, **settings})["artifact"]
                    fixture = client.call("build_package", {"snapshot_id": LOWERING_SNAPSHOT, **settings})
                    helpers = link_adapter(work, fixture["artifact"], level, C11_EXPORT)
                    lower = link_adapter(work, fixture["artifact"], level, SPAN_LOWER_EXPORT)
                    emitter = link_adapter(work, fixture["artifact"], level, SPAN_EMIT_EXPORT)
                    tape = kernel(lower, request)
                    assert tape == b"LF1" + pin_bytes[192:] + SPAN_TAPE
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
                    bundle = link_adapter(work, fixture["artifact"], level, BUNDLE_EMIT_EXPORT)
                    capacity = link_adapter(work, fixture["artifact"], level, CAPACITY_EMIT_EXPORT)
                    command = client.call("build_package", {"snapshot_id": prepared["snapshot_id"], **settings})
                    assert not command.get("native_imports"), command
                    source = client.call("build_package", {"snapshot_id": sites["snapshot_id"], **settings})
                    site_probe = link_adapter(work, source["artifact"], level, source["exports"][SITE_INTERFACE])
                    closed = check_closed_bundle(
                        work, level, bundle, command["artifact"], site_probe, selected, pins, b"".join(rust), tape,
                    )
                    comparison_sites = link_adapter(work, source["artifact"], level, source["exports"][GRAPH_SITE_INTERFACE])
                    checked = check_capacity(
                        work, level, capacity, compiler, command["artifact"], comparison_sites, capacity_pins, capacity_row,
                    )
                    if previous_closed is not None:
                        assert (closed, checked) == previous_closed
                    previous_closed = closed, checked
        finally:
            shutdown_suite_daemons()
    print("bootstrap_c11_span_e2e: passed")


if __name__ == "__main__":
    main()
