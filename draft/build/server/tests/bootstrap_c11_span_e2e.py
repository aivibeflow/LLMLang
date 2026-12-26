"""Compare the emitted v24 frame-span caller and both exact callees at O0/O3."""

from hashlib import sha256
from itertools import product
from pathlib import Path
import re
import struct
import sys
import tempfile

from bootstrap_c11_fixture import (
    CONSUMER as SCALAR_CONSUMER, CONTRACT, RUST_CONSUMER as SCALAR_RUST_CONSUMER,
    check_compiler_io, compile_and_compare, compiler_package,
)
from bootstrap_lowering_e2e import (
    BUNDLE_EMIT_EXPORT, C11_EXPORT, CAPACITY_EMIT_EXPORT, LOWERING, LOWERING_SNAPSHOT,
    OFFSET, READ, READ_CONSUMER, READ_RUST_CONSUMER, SPAN_EMIT_EXPORT, SPAN_LOWER_EXPORT, VALIDATOR, link_adapter, record,
)
from bootstrap_scalar_call_projection_e2e import corrupt_hash, field_spans, observe
from bootstrap_scalar_e2e import COMPILER, COMPILER_SNAPSHOT, PACKAGES, kernel
from bootstrap_scalar_own_frame_loop_e2e import (
    check_rejections, emit, publish_exact_span, row_bytes,
)
from bootstrap_scalar_own_guard_e2e import project, publish_exact_slice
from bootstrap_spg_framing_e2e import historical_package, bundled_fields_row, make_byte_observer
from libc_fixtures import export, publish_package
from mcp_e2e import server, shutdown_suite_daemons


SCALAR_PROBE = "bootstrap_c11_scalar_source_probe"
PARSE_SOURCE = "3dde63732d7751ec37986be4cfed8f0ec4666af7d1842c4976ec31499e9c8202"
AUTH_PARSE_SOURCE = "1e369e954c7418ffe2794546ad9fec96a6f7e9ed975a9a7e79248a0fb86e1e05"
PARSE_READ_SOURCE = "b4f625266e60b2a000b790153c180ec8efbb2764c92f2187e81063f8987dccd6"
GRAPH_SITE_INTERFACE = "bootstrap_c11_span_source_probe.graph_sites"
GRAPH_SITES = "bb908e3a80bd15f340ee6ec96b5d94b911fbe6d9f1904cbb89b8f1d1b1923084"
SITE_INTERFACE = "bootstrap_c11_span_source_probe.sites"
SPAN_SITES = "2a68a4904360dcd04ba6fc12c3e2c4807b434c71bbdbf214a031a5e30683925f"
SPAN_PREFIX = "7488f171dde2453a6253ec1828b5cdc516c37bb597936a186dd537203d4e3e97"
SPAN_PREFIX_INTERFACE = "bootstrap_c11_span_source_probe.prefix"
SPAN_TAIL = "60e1536e2da7cb0c98d0321e6a39d7b90b80c45f9ef6147180404a3db6b93228"
SPAN_TAIL_INTERFACE = "bootstrap_c11_span_source_probe.tail"
SPAN_LOCAL_CALL = "6685d39981096c9f9c40a49cd36a99795b2fd14b2392aef612a7acd5aeb9074d"
SPAN_LOCAL_INTERFACE = "bootstrap_c11_span_source_probe.local_call"
WIDE_TOKENS = "9c01dd62b8e2fc2f204ba7396c5ac0eb8e4dc938f94d68ab7da049ac2eada7fd"
RAW_SPAN_SITES = "640ed86a5e949640530ea1e22264bcddec4e74114334d7675e7c3c39da2c7cde"
WIDE_TAPE_INTERFACE = "bootstrap_c11_span_source_probe.token_locations"
RAW_SITE_INTERFACE = "bootstrap_c11_span_source_probe.raw_sites"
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
    tokens = f'{{ call("{WIDE_TOKENS}", "{CONTRACT}", body) }}'
    raw = f'{{ call("{RAW_SPAN_SITES}", "{CONTRACT}", body) }}'
    offset_links = OFFSET + CONTRACT
    fragment = f'{{ call("{SPAN_LOCAL_CALL}", "{CONTRACT}", row, b"{offset_links}", true) }}'
    prefix = f"""{{ let tape = call("{WIDE_TOKENS}", "{CONTRACT}", body);
        call("{SPAN_PREFIX}", "{CONTRACT}", body, &tape[..], b"{offset_links}", true) }}"""
    tail = f"""{{ let tape = call("{WIDE_TOKENS}", "{CONTRACT}", body);
        let sites = call("{RAW_SPAN_SITES}", "{CONTRACT}", body);
        call("{SPAN_TAIL}", "{CONTRACT}", body, &tape[..], &sites[..], true) }}"""
    return publish_package(client.call, "bootstrap_c11_span_source_probe", {"bootstrap_lowering": snapshot}, [
        *export(SITE_INTERFACE, "(row: ByteSlice) -> ByteVec", body),
        *export(GRAPH_SITE_INTERFACE, "(row: ByteSlice) -> ByteVec", graph),
        *export(WIDE_TAPE_INTERFACE, "(body: ByteSlice) -> ByteVec", tokens),
        *export(RAW_SITE_INTERFACE, "(body: ByteSlice) -> ByteVec", raw),
        *export(SPAN_LOCAL_INTERFACE, "(row: ByteSlice) -> ByteVec", fragment),
        *export(SPAN_TAIL_INTERFACE, "(body: ByteSlice) -> ByteVec", tail),
        *export(SPAN_PREFIX_INTERFACE, "(body: ByteSlice) -> ByteVec", prefix),
    ])


def verify_source_sites(probe, row, tape):
    body = row[field_spans(row)[1]]
    sites = kernel(probe, row)
    assert sites[:32] == sha256(body).digest()
    first, first_end, second, second_end = struct.unpack("<4I", sites[32:])
    needle = f'call("{READ}", "{CONTRACT}", input, '.encode()
    assert len(body) == 951
    assert (first, first_end, second, second_end) == (506, 659, 751, 903)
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


def check_wide_source_limits(work, level, built, row):
    def probe(interface):
        return link_adapter(work, built["artifact"], level, built["exports"][interface])

    tokens = probe(WIDE_TAPE_INTERFACE)
    raw_sites = probe(RAW_SITE_INTERFACE)
    local_call = probe(SPAN_LOCAL_INTERFACE)
    source = row[field_spans(row)[1]]
    receipt = kernel(local_call, row)
    assert receipt[:32] == sha256(source).digest()
    declaration, end, call, call_end = struct.unpack("<4I", receipt[32:48])
    assert (declaration, end, call, call_end) == (468, 494, 506, 659)
    assert source[declaration:end] == b"let last = offset + 4_i32;"
    assert source[call:call_end] == f'call("{READ}", "{CONTRACT}", input, last)'.encode()
    assert receipt[48:] == record("A", 1, 1, 5, 4, 4) + record("K", 1, 1, 6, 1, 0, 5)
    for a, b in ((b"offset + 4_i32", b"offset + 5_i32"), (b"input, last)", b"input, end )")):
        changed = row.replace(a, b, 1)
        assert changed != row and len(changed) == len(row)
        kernel(local_call, changed, status=1)

    tail = probe(SPAN_TAIL_INTERFACE)
    check_span_tail_source(tail, source)
    check_span_prefix_source(probe(SPAN_PREFIX_INTERFACE), source[:source.index(b"let last")])

    # The raw probe exercises coordinate width without changing the pinned SPG row.
    displacement = 65536
    shifted = b" " * displacement + source
    receipt = kernel(raw_sites, shifted)
    assert receipt == sha256(shifted).digest() + struct.pack(
        "<4I", *(displacement + pos for pos in (506, 659, 751, 903)),
    )
    kernel(raw_sites, source.replace(b", input, last)", b", input, wrong)", 1), status=1)

    limit = 1 << 20
    near_end = b" " * (limit - 2) + b"{}"
    assert kernel(tokens, near_end) == struct.pack("<4I", limit - 2, limit - 1, limit - 1, limit)
    kernel(tokens, near_end + b" ", status=1)
    count = 4096
    receipt = kernel(tokens, b"{" * count)
    assert receipt == b"".join(struct.pack("<2I", i, i + 1) for i in range(count))
    kernel(tokens, b"{" * (count + 1), status=1)
    print(f"C11 source locations O{level}: U32 offsets above 64 KiB, 1 MiB and 4096-token limits", flush=True)


def check_span_prefix_source(probe, source):
    ranges = ((7, 60), (65, 87), (92, 112), (117, 138), (147, 394), (403, 459), (166, 313))
    receipt = kernel(probe, source)
    assert receipt[:32] == sha256(source).digest()
    assert tuple(struct.iter_unpack("<2I", receipt[32:88])) == ranges
    records = receipt[88:]
    assert records == SPAN_TAPE[:6 * 7]

    shifted = b" " * 65536 + source
    shifted_receipt = kernel(probe, shifted)
    assert shifted_receipt[:32] == sha256(shifted).digest()
    assert tuple(struct.iter_unpack("<2I", shifted_receipt[32:88])) == tuple(
        (start + 65536, end + 65536) for start, end in ranges
    )
    assert shifted_receipt[88:] == records

    # Probe the authored prefix independently of the production row hash.
    for before, after, at, encoded in (
        (b"count < 1_i32", b"count < 2_i32", 4, b"\x02"),
        (b"count > 256_i32", b"count > 255_i32", 5, b"\x00\xff"),
        (b"index = 0_i32", b"index = 2_i32", 11, b"\x02"),
        (b"end = 4_i32", b"end = 3_i32", 18, b"\x03"),
        (b"offset < 0_i32", b"offset < 1_i32", 39, b"\x01"),
        (b"offset > 1279_i32", b"offset > 1024_i32", 40, b"\x04\x00"),
    ):
        changed = source.replace(before, after, 1)
        assert changed != source and len(changed) == len(source)
        variant = kernel(probe, changed)
        assert variant[:32] == sha256(changed).digest()
        assert variant[32:88] == receipt[32:88]
        assert variant[88:] == records[:at] + encoded + records[at + len(encoded):]

    for before, after in (
        (OFFSET.encode(), corrupt_hash(OFFSET.encode(), 0)),
        (CONTRACT.encode(), corrupt_hash(CONTRACT.encode(), 0)),
        (b"while index < count", b"while end < count"),
        (b"Ok(value) => value", b"Ok(value) => index"),
        (b"Err(_) => return 0_i32", b"Err(_) => return 1_i32"),
        (b"offset > 1279_i32", b"offset > 65536_i32"),
        (b"end = 4_i32", b"end = 10_i32"),
        (b"count > 256_i32", b"count > 0_i32"),
        (b"Ok(value) => value", b"Ok(value) => ?"),
        (b"offset > 1279_i32 { return 0_i32; }", b"offset > 1279_i32 { return 0_i32;"),
    ):
        changed = source.replace(before, after, 1)
        assert changed != source
        kernel(probe, changed, status=1)


def check_span_tail_source(probe, source):
    ranges = ((660, 685), (694, 713), (722, 737), (742, 743), (751, 903), (904, 930), (935, 948))
    receipt = kernel(probe, source)
    assert receipt[:32] == sha256(source).digest()
    assert tuple(struct.iter_unpack("<2I", receipt[32:88])) == ranges
    assert receipt[88:] == SPAN_TAPE[8 * 7:]

    shifted = b" " * 65536 + source
    shifted_receipt = kernel(probe, shifted)
    assert shifted_receipt[:32] == sha256(shifted).digest()
    assert tuple(struct.iter_unpack("<2I", shifted_receipt[32:88])) == tuple(
        (start + 65536, end + 65536) for start, end in ranges
    )
    assert shifted_receipt[88:] == receipt[88:]

    # The exact row gate refuses these changes in the real command. This
    # private probe shows that each immediate is parsed, rather than stored
    # in the fixture along with its expected typed opcode.
    for before, after, immediate in (
        (b"last + 1_i32", b"last + 2_i32", 7 + 5),
        (b"index += 1_i32", b"index += 3_i32", 14 + 5),
        (b"return 1_i32", b"return 4_i32", 42 + 3),
    ):
        changed = source.replace(before, after, 1)
        assert changed != source and len(changed) == len(source)
        variant = kernel(probe, changed)
        value = int(after.split()[-1].split(b"_")[0])
        expected = receipt[88:88 + immediate] + bytes((value,)) + receipt[89 + immediate:]
        assert variant[:32] == sha256(changed).digest()
        assert variant[32:88] == receipt[32:88]
        assert variant[88:] == expected

    for before, after in (
        (b"end = last", b"end = index"),
        (b"index +=", b"end +="),
        (b"last + 1_i32", b"last + 10_i32"),
        (b"end) >= 0_i32", b"end) > 0_i32"),
        (b"return 1_i32;", b"return 1_i32"),
        (b"return 1_i32;", b"return 1_i32; ?"),
    ):
        changed = source.replace(before, after, 1)
        assert changed != source
        kernel(probe, changed, status=1)


def scalar_source_probe(client, snapshot, rows):
    declarations = []
    for name, left, right in (("offset", "index", ""), ("capacity", "length", "capacity"),
                             ("read", "input", "offset")):
        digest = "".join(f"\\x{byte:02x}" for byte in sha256(rows[name]).digest())
        body = f'{{ call("{AUTH_PARSE_SOURCE}", "{CONTRACT}", row, b"{digest}", b"{left}", b"{right}", true) }}'
        declarations.extend(export(f"{SCALAR_PROBE}.{name}", "(row: ByteSlice) -> ByteVec", body))
    body = f'{{ call("{PARSE_SOURCE}", "{CONTRACT}", source, b"index", b"", true) }}'
    declarations.extend(export(f"{SCALAR_PROBE}.parse", "(source: ByteSlice) -> ByteVec", body))
    read = f'{{ call("{PARSE_READ_SOURCE}", "{CONTRACT}", source, true) }}'
    declarations.extend(export(f"{SCALAR_PROBE}.parse_read", "(source: ByteSlice) -> ByteVec", read))
    return publish_package(client.call, SCALAR_PROBE, {"bootstrap_lowering": snapshot}, declarations)


def check_scalar_source_receipts(work, level, built, rows):
    identities = []
    for name, change in (("offset", b"254_i32"), ("capacity", b"capacity + length")):
        probe = link_adapter(work, built["artifact"], level, built["exports"][f"{SCALAR_PROBE}.{name}"])
        row = rows[name]
        body = row[field_spans(row)[1]]
        receipt = kernel(probe, row)
        identity = sha256(body).digest()
        assert receipt[:32] == identity
        actual = list(struct.iter_unpack("<BB", receipt[32:]))
        expected = [m.span() for m in re.finditer(rb"[a-zA-Z0-9_]+|[{}<+*;-]", body)]
        assert actual == expected
        assert all(body[a:b] for a, b in actual)
        stale = row.replace(b"255_i32" if name == "offset" else b"capacity < length", change, 1)
        assert stale != row and len(stale) == len(row)
        kernel(probe, stale, status=1)
        wrong_contract = corrupt_hash(row, field_spans(row)[2].start)
        kernel(probe, wrong_contract, status=1)
        identities.append((identity, actual))
        print(f"Parsed authenticated {name} body {identity.hex()}: {len(actual)} original token ranges", flush=True)

    # These are private grammar probes, separate from the prepared snapshot
    # authority. The actual prepared route rejects altered original rows above.
    parser = link_adapter(work, built["artifact"], level, built["exports"][f"{SCALAR_PROBE}.parse"])
    for refused in (
        b"{ return 0_i64; }",
        b"{ if index < 0_i32 { return -1_i32; } return hidden; }",
        b"{ if hidden < 0_i32 { return 1_i32; } return index; }",
        b"{ return index * ; }",
        b"{ return index; } { return 1_i32; }",
        b"{ return 2147483648_i32; }",
    ):
        kernel(parser, refused, status=1)
    return identities


def check_parsed_read(work, level, command, compiler, pins, row, built):
    sites = link_adapter(work, built["artifact"], level, built["exports"][f"{SCALAR_PROBE}.read"])
    parser = link_adapter(work, built["artifact"], level, built["exports"][f"{SCALAR_PROBE}.parse_read"])
    body = row[field_spans(row)[1]]
    assert len(body) == 164
    identity, ranges = verify_graph_sites(sites, row, (b"index >= slice::len(input)", b"input[index] as I32"))
    assert ranges == [(84, 110), (141, 160)]
    assert kernel(parser, body) == kernel(sites, row)
    for changed in (
        body.replace(b"index >=", b"other >=", 1),
        body.replace(b"input[index]", b"input[other]", 1),
        body[:121] + b"2" + body[122:],
    ):
        assert changed != body and len(changed) == len(body)
        stale = row.replace(body, changed, 1)
        kernel(parser, changed, status=1)
        kernel(sites, stale, status=1)
        kernel(command, prepared_request((stale,)), status=1)
    kernel(command, prepared_request((corrupt_hash(row, field_spans(row)[2].start),)), status=1)

    c = kernel(command, prepared_request((row,)))
    rust = kernel(compiler, project(compiler, pins, row)) + READ_RUST_CONSUMER
    lengths = (0, 1, 2, 127, 128, 256, 1284, 1285)
    offsets = {-2_147_483_648, -1, 2_147_483_647, *range(256)}
    offsets.update(length + delta for length in lengths for delta in (-1, 0, 1))
    cases = [(length, offset) for length in lengths for offset in sorted(offsets)]
    data = "".join(f"{length} {offset}\n" for length, offset in cases).encode()
    wanted = "".join(f"ok:{offset % 256 if 0 <= offset < length else -1}\n"
                     for length, offset in cases).encode()
    output_hash = compile_and_compare(work, level, c, rust, READ_CONSUMER, data, wanted)
    print(f"C11 parsed guarded read O{level}: {len(cases)} cases, source {identity}, "
          f"ranges {ranges}, C11 {output_hash}", flush=True)
    return c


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
    _, validator_row = bundled_fields_row(historical_package(COMPILER), VALIDATOR)
    stale = caller.replace(b"end = last + 1_i32", b"end = last + 2_i32", 1)
    swapped = caller.replace(b", input, last)", b", input, @swap@)", 1)
    swapped = swapped.replace(b", input, end)", b", input, last)", 1).replace(b", input, @swap@)", b", input, end)", 1)
    wrong_return = caller.replace(b"return 1_i32;", b"return 4_i32;", 1)
    stale_prefix = caller.replace(b"count > 256_i32", b"count > 255_i32", 1)
    for changed in stale, swapped, wrong_return, stale_prefix:
        assert changed != caller and len(changed) == len(caller)
        kernel(site_probe, changed, status=1)
    refused = (
        pack_rows((caller, byte, offset)),
        pack_rows((caller, offset)),
        pack_rows((caller, offset, byte, byte)),
        pack_rows((caller, offset_change, byte)),
        pack_rows((caller, corrupt_hash(offset, field_spans(offset)[2].start), byte)),
        pack_rows((validator_row, offset, byte)),
        pack_rows((stale, offset, byte)),
        pack_rows((swapped, offset, byte)),
        pack_rows((wrong_return, offset, byte)),
        pack_rows((stale_prefix, offset, byte)),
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



def check_parsed_offset(work, level, output, compiler, pins, row):
    # Call the exact helper symbol emitted in the prepared span translation
    # unit directly, including inputs the enclosing span never passes to it.
    symbol = "_".join(("llm", *pins[:2]))
    consumer = work / "prepared_offset_consumer.c"
    consumer.write_bytes(f"#define bootstrap_scalar_i32 {symbol}\n".encode() + SCALAR_CONSUMER.read_bytes())
    offsets = (-(1 << 31), -1, *range(256), 256, (1 << 31) - 1)
    inputs = "".join(f"{index}\n" for index in offsets).encode()
    expected = "".join(f"ok:{4 + 5 * index if 0 <= index < 256 else -1}\n" for index in offsets).encode()
    rust = kernel(compiler, project(compiler, pins, row))
    digest = compile_and_compare(work, level, output, rust + SCALAR_RUST_CONSUMER, consumer, inputs, expected)
    print(f"C11 parsed offset O{level}: {len(offsets)} signed inputs, {digest}", flush=True)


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
    for refused in (changed, corrupt_hash(row, field_spans(row)[2].start), row[:-1], row + row):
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
                    name: client.call("import_package", {"path": str(historical_package(name))})
                    for name in ("builtin", "syscalls", "darwin_io", "stdlib", COMPILER, "bootstrap_spg_framing")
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
                package = historical_package(COMPILER)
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
                scalar_rows = {"offset": selected["offset"], "read": selected["byte"], "capacity": capacity_row}
                scalar_sites = scalar_source_probe(client, snapshot, scalar_rows)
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
                    check_wide_source_limits(work, level, source, selected["span"])
                    closed = check_closed_bundle(
                        work, level, bundle, command["artifact"], site_probe, selected, pins, b"".join(rust), tape,
                    )
                    check_parsed_offset(work, level, closed[0], compiler, pins["offset"], selected["offset"])
                    comparison_sites = link_adapter(work, source["artifact"], level, source["exports"][GRAPH_SITE_INTERFACE])
                    parser_probe = client.call("build_package", {"snapshot_id": scalar_sites["snapshot_id"], **settings})
                    scalar_receipts = check_scalar_source_receipts(work, level, parser_probe, scalar_rows)
                    read = check_parsed_read(work, level, command["artifact"], compiler,
                                             pins["byte"], selected["byte"], parser_probe)
                    checked = check_capacity(
                        work, level, capacity, compiler, command["artifact"], comparison_sites, capacity_pins, capacity_row,
                    )
                    if previous_closed is not None:
                        assert (closed, checked, scalar_receipts, read) == previous_closed
                    previous_closed = closed, checked, scalar_receipts, read
        finally:
            shutdown_suite_daemons()
    print("bootstrap_c11_span_e2e: passed")


if __name__ == "__main__":
    main()
