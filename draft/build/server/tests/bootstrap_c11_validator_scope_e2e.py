"""Compare the authenticated v24 frame validator and its scope state in C11 and Rust."""

from hashlib import sha256
import json
from pathlib import Path
import re
import struct
import sys
import tempfile

from bootstrap_c11_admission import LEGACY_ENVELOPE, admissions, row_admission
from bootstrap_c11_fixture import CONTRACT, compile_and_compare, compiler_package
from bootstrap_c11_span_e2e import (
    GRAPH_SITE_INTERFACE, pack_rows, prepared_request, source_site_probe, verify_graph_sites,
)
from bootstrap_lowering_e2e import (
    BUNDLE_EMIT_EXPORT, CAPACITY_EMIT_EXPORT, LOWERING, LOWERING_SNAPSHOT, OPERAND_EMIT_EXPORT,
    OPERAND_LOWER_EXPORT, SCOPE_EMIT_EXPORT, SCOPE_LOWER_EXPORT, VALIDATOR, VALIDATOR_EMIT_EXPORT,
    link_adapter, record,
)
from bootstrap_scalar_call_projection_e2e import corrupt_hash, field_spans
from bootstrap_scalar_e2e import COMPILER, COMPILER_SNAPSHOT, PACKAGES, kernel
from bootstrap_scalar_lsb_e2e import write
from bootstrap_scalar_lsw_e2e import advance, array
from bootstrap_scalar_lsx_e2e import constant, program, record as frame_record
from bootstrap_scalar_own_validator_e2e import (
    cases, check_source_rejections, observe_functions, project_validator_closure, publish_exact_validator,
)
from bootstrap_spg_framing_e2e import historical_package, make_byte_observer
from libc_fixtures import export, publish_package
from mcp_e2e import server, shutdown_suite_daemons


CONSUMER = Path(__file__).with_name("fixtures") / "bootstrap_c11_scope_consumer.c"
OPERAND_CONSUMER = Path(__file__).with_name("fixtures") / "bootstrap_c11_operand_consumer.c"
OPERAND_RULES = b"VO1" + b"".join((
    record("p", ord("i"), 0, 0, 2, 0, 1),
    record("c", ord("i"), 0, 0),
    *(record(op, ord("i"), ord("i"), ord("i"), 1) for op in "+-*"),
    record("t", ord("b"), 0, 0, 2, 1, 2),
    record("i", ord("i"), ord("i"), 0, 2, 1),
    record("q", ord("b"), ord("b"), 0, 2, 1),
    *(record(op, ord("b"), ord("i"), ord("i"), 1, 1) for op in "<="),
    record("b", 0, ord("b"), 0, 1, 1, 3),
    record("r", 0, ord("i"), 0, 2, 1),
    record("m", ord("i"), ord("i"), 0, 2, 2, 4),
    record("n", ord("b"), ord("b"), 0, 2, 2, 4),
    record("s", 0, 0, 0, 1, 2, 5),
    record("w", 0, 0, 0, 2, 2, 6),
    record("x", 0, ord("b"), 0, 1, 2, 7),
    record("e", 0, 0, 0, 2, 2, 8),
    record("a", ord("a"), 0, 0, 2, 3, 9),
    record("A", ord("a"), 0, 0, 1, 4, 10),
    record("l", ord("i"), ord("a"), 0, 2, 4),
    record("d", ord("i"), ord("a"), ord("i"), 3, 4, 11),
    record("u", ord("u"), 0, 0, 2, 3),
    record("j", ord("u"), ord("i"), 0, 2, 3),
    record("k", ord("i"), ord("u"), 0, 2, 3),
    record("R", ord("u"), ord("a"), ord("i"), 1, 3),
    record("W", 0, ord("a"), ord("i"), 3, 3, 12),
    record("G", ord("i"), ord("v"), ord("i"), 3, 5, 11),
    record("C", ord("i"), 0, 0, 3, 4, 13),
))
SCOPE_TAPE = b"VK1" + b"".join((
    record("b", 0, 0, 0),
    record("L", 0, 0, 0, 3),
    record("W", 4, 1, 0, 255),
    record("I", 3, 1, 0),
    record("E", 0, 0, 0),
    record("Z", 3, 1, 1),
    record("Z", 4, 1, 2),
    record("E", 0, 0, 0),
    record("W", 4, 1, 3, 4),
    record("I", 3, 1, 3),
))

# This selects the existing Rust projector's emitted tail for the oracle.
# It does not provide any input to the C11 lowering/emitter.
RUST_SCOPE = re.compile(
    rb"if\s+ends_block\s*\{\s*while\s+block_start\s*<\s*index\s*\{\s*"
    rb"kinds\s*\[\s*block_start\s*\]\s*=\s*0\s*;\s*block_start\s*\+=\s*1\s*;\s*"
    rb"\}\s*block_end\s*=\s*0\s*;\s*closer\s*=\s*0\s*;\s*\}\s*"
    rb"kinds\s*\[\s*index\s*\]\s*=\s*kind\s*;\s*index\s*\+=\s*1\s*;"
)


def rust_consumer(modules, validator):
    scope, = (match.group() for match in RUST_SCOPE.finditer(validator))
    fixtures = cases()
    accepted = list(fixtures["guard closes"][0])
    escaped = list(fixtures["use local outside guard"][0])
    checks = f"assert!(validate(&{accepted}, 255)); assert!(!validate(&{escaped}, 255));".encode()
    driver = b"""
fn main() {
    use std::io::{self, BufRead};
    CHECKS
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let fields: Vec<usize> = line.split_ascii_whitespace().map(|n| n.parse().unwrap()).collect();
        let [length, mut block_start, mut block_end, closing, mut index, new_kind]: [usize; 6] =
            fields.try_into().unwrap();
        let mut closer = closing as u8;
        let kind = new_kind as u8;
        if length != 256 || index >= length || block_start > length || block_end > length {
            println!("refused");
            continue;
        }
        let ends_block = block_end == index + 1;
        if ends_block && (block_start > index || (closer != b'r' && closer != b'e')) {
            println!("refused");
            continue;
        }
        let mut kinds = [0_u8; 256];
        for (i, value) in kinds.iter_mut().enumerate() {
            *value = (i % 251 + 1) as u8;
        }
        PROJECTED_SCOPE
        print!("{block_start} {block_end} {closer} {index} ");
        for value in kinds {
            print!("{value:02x}");
        }
        println!();
    }
}
"""
    return b"".join(modules) + validator + driver.replace(b"CHECKS", checks).replace(b"PROJECTED_SCOPE", scope)


def expected_state(length, start, end, closer, index, kind):
    if length != 256 or index >= length or start > length or end > length:
        return b"refused\n"
    kinds = bytearray(i % 251 + 1 for i in range(length))
    if end == index + 1:
        if start > index or closer not in b"re":
            return b"refused\n"
        kinds[start:index] = bytes(index - start)
        start, end, closer = index, 0, 0
    kinds[index] = kind
    return f"{start} {end} {closer} {index + 1} {kinds.hex()}\n".encode()


def scope_cases():
    valid = set()
    for index in (0, 1, 4, 5, 127, 254, 255):
        for start in (0, max(0, index - 1), index):
            for close in b"re":
                valid.add((256, start, index + 1, close, index, 0))
                if index < 255:
                    valid.add((256, start, index + 2, close, index, ord("b")))
        valid.add((256, 0, 0, 0, index, ord("i")))
    # In the projected accepted guard, index 4 closes the block at slot 5.
    # Slot 3 must be cleared while slot 1 remains available after the guard.
    state = expected_state(256, 3, 5, ord("r"), 4, 0).split()[-1]
    kinds = bytes.fromhex(state.decode())
    assert kinds[1] == 2 and kinds[3] == 0 and kinds[4] == 0
    return sorted(valid | {(255, 0, 0, 0, 0, 0), (256, 0, 0, 0, 256, 0),
                           (256, 5, 5, ord("r"), 4, 0), (256, 3, 5, ord("x"), 4, 0)})


def reject_changed_requests(lower, emitter, pins, selected):
    source_row = selected["validate"]
    body = field_spans(source_row)[1]
    negative = [pins + source_row[:-1], pins + source_row * 2, pins + selected["capacity"]]
    for position in range(0, len(pins), 64):
        negative.append(corrupt_hash(pins, position) + source_row)
    for old, new in (
        (b"kinds[block_start] = 0", b"kinds[block_start] = b'i'"),
        (b"while block_start < index", b"while block_start <= index"),
        (b"kinds[index] = kind", b"kinds[block_start] = kind"),
    ):
        value = source_row[body].replace(old, new, 1)
        assert value != source_row[body]
        row = source_row[:body.start - 4] + len(value).to_bytes(4, "little") + value + source_row[body.stop:]
        negative.append(pins + row)
    for request in negative:
        kernel(lower, request, status=1)
        kernel(emitter, request, status=1)


def mutate_frames(frames, seeds):
    # Hold the profile tag fixed so the differential stays in this subset.
    for seed in seeds:
        for index in range(3, len(seed)):
            for byte in range(256):
                if seed[index] != byte:
                    frames.add(seed[:index] + bytes((byte,)) + seed[index + 1:])


def replace_record(frame, index, replacement):
    start = 4 + 5 * index
    return frame[:start] + replacement + frame[start + 5:]


def loop_cases(programs):
    integer = programs["mutable countdown"][0]
    boolean = program(
        frame_record("t", 1), frame_record("n", 0), frame_record("t", 0), constant(7),
        frame_record("w", 8), frame_record("x", 1, 8), frame_record("s", 1, 2),
        frame_record("e", 4), frame_record("i", 3), version=b"LSL",
    )
    two_loops = boolean[:-5] + frame_record("w", 11) + frame_record("x", 1, 11) + frame_record("e", 8) + boolean[-5:]
    cases = {
        "integer mutation": (integer, True),
        "Bool mutation": (boolean, True),
        "two loops": (two_loops, True),
        "second loop cannot reuse the first exit": (replace_record(two_loops, 9, frame_record("q", 1)), False),
        "wrong exit target": (programs["wrong loop exit target"][0], False),
        "no exit seen": (replace_record(integer, 7, frame_record("q", 6)), False),
        "wrong backedge": (replace_record(integer, 12, frame_record("e", 6)), False),
        "assignment to an immutable slot": (replace_record(integer, 9, frame_record("s", 0, 8)), False),
        "assignment changes the slot type": (replace_record(integer, 9, frame_record("s", 4, 6)), False),
        "mutable declaration within loop": (replace_record(integer, 8, frame_record("m", 4)), False),
        "guard nested in loop": (replace_record(integer, 7, frame_record("b", 6, 12)), False),
        "use loop-local after close": (replace_record(integer, 13, frame_record("i", 8)), False),
        "wrong closing opcode": (replace_record(integer, 12, frame_record("i", 4)), False),
        "exit outside loop": (boolean + frame_record("x", 1, 0) + frame_record("i", 3), False),
        "wrong profile": (b"LSX" + integer[3:], False),
    }
    return (integer, boolean), cases


def storage_cases(programs):
    narrow = program(
        frame_record("a", 4), constant(0), constant(225), frame_record("j", 2),
        write(0, 1, 3), frame_record("R", 0, 1), frame_record("k", 5),
        version=b"LSB",
    )
    wide = program(
        array(1285), constant(1284), frame_record("u", 225),
        write(0, 1, 2), frame_record("R", 0, 1), frame_record("k", 4), frame_record("l", 0),
        bytes((ord("d"), 0, 1, 5, 0)), version=b"LSW",
    )
    fill = program(
        array(1285), constant(0), constant(1), frame_record("l", 0), frame_record("m", 1),
        frame_record("w", 13), frame_record("=", 4, 3), frame_record("x", 6, 13),
        frame_record("u", 225), write(0, 4, 8), advance(0, 4, 2), frame_record("s", 4, 10),
        frame_record("e", 5), constant(1284), frame_record("R", 0, 13), frame_record("k", 14),
        version=b"LSW",
    )
    declarations = (
        frame_record("t", 1), constant(7), frame_record("b", 0, 5),
    )
    tail = (frame_record("r", 1), frame_record("i", 1))
    controls = {
        "small array conversion and read/write": (narrow, True),
        "current v24 wide array fixture": (programs["wide array read/write"][0], True),
        "maximum array with length and checked cursor advance": (wide, True),
        "array length cursor and write within loop": (fill, True),
        "smallest wide array": (replace_record(wide, 0, array(1)), True),
        "zero narrow capacity remains valid for the validator": (replace_record(narrow, 0, frame_record("a")), True),
        "zero wide array": (replace_record(wide, 0, array(0)), False),
        "oversized wide array": (replace_record(wide, 0, array(1286)), False),
        "wrong profile for wide array": (b"LSB" + wide[3:], False),
        "wrong profile for byte operations": (b"LSL" + narrow[3:], False),
        "array inside guard": (program(*declarations, frame_record("a", 1), *tail, version=b"LSB"), False),
        "wide array inside guard": (program(*declarations, array(1), *tail, version=b"LSW"), False),
        "non-array read base": (replace_record(wide, 4, frame_record("R", 1, 1)), False),
        "byte used as read index": (replace_record(wide, 4, frame_record("R", 0, 2)), False),
        "integer used as byte store value": (replace_record(wide, 3, write(0, 1, 1)), False),
        "forward byte store value": (replace_record(wide, 3, write(0, 1, 4)), False),
        "cursor advance amount is U8": (replace_record(wide, 7, bytes((ord("d"), 0, 1, 2, 0))), False),
        "cursor advance amount is not earlier": (replace_record(wide, 7, bytes((ord("d"), 0, 1, 7, 0))), False),
        "cursor advance reserved byte nonzero": (replace_record(wide, 7, bytes((ord("d"), 0, 1, 5, 1))), False),
        "byte-to-I32 has an I32 source": (replace_record(wide, 5, frame_record("k", 1)), False),
        "I32-to-byte has an array source": (replace_record(narrow, 3, frame_record("j", 0)), False),
    }
    return (narrow, wide), controls


def borrowed_and_call_cases(programs):
    borrowed = programs["borrowed byte read"][0]

    def read(slice_slot=0, offset=1, fallback=2, padding=0):
        return replace_record(borrowed, 3, bytes((ord("G"), slice_slot, offset, fallback, padding)))

    def call(first=0, second=0, third=0, padding=0):
        return program(
            array(1), constant(8), constant(-1), frame_record("u", 4),
            bytes((ord("C"), first, second, third, padding)), version=b"LSW",
        )

    borrowed_controls = {
        "authentic borrowed byte read": (borrowed, 255, True),
        "integer slice": (read(slice_slot=1), 255, False),
        "swapped slice and offset": (read(slice_slot=1, offset=0), 255, False),
        "borrowed slice as fallback": (read(fallback=0), 255, False),
        "forward fallback": (read(fallback=3), 255, False),
        "borrowed read padding": (read(padding=1), 255, False),
        "borrowed profile arity one": (borrowed[:3] + b"\x01" + borrowed[4:], 255, False),
        "borrowed read under wrong profile": (b"LSW" + borrowed[3:], 255, False),
        "unsupported profile": (b"LS?" + borrowed[3:], 255, False),
        "wrong signature": (b"?SR" + borrowed[3:], 255, False),
        "truncated borrowed read": (borrowed[:-1], 255, False),
        "empty frame": (b"", 255, False),
    }
    call_controls = {
        "authentic single-argument call": programs["one-argument local call"],
        "zero arguments": (call(), 0, True),
        "one integer argument": (call(second=1), 1, True),
        "two integer arguments": (call(second=1, third=2), 2, True),
        "reverse two well-typed slots": (call(second=2, third=1), 2, True),
        "swapped argument and padding": (call(third=1), 1, False),
        "arity zero with argument bytes": (call(second=1), 0, False),
        "arity one with second argument": (call(second=1, third=2), 1, False),
        "arity two with array as second argument": (call(second=1), 2, False),
        "wrong callee slot": (call(first=1, second=1), 1, False),
        "byte in first argument": (call(second=3, third=2), 2, False),
        "byte in second argument": (call(second=1, third=3), 2, False),
        "forward call argument": (call(second=4), 1, False),
        "local call padding": (call(second=1, padding=1), 1, False),
        "unsupported callee arity": (call(second=1, third=2), 3, False),
        "no callee selected": (call(), 255, False),
        "local call under wrong profile": (b"LSB" + call()[3:], 0, False),
    }
    calls = {(arity, frame) for frame, arity, _ in call_controls.values()}
    for arity, seed in ((0, call()), (1, call(second=1)), (2, call(second=1, third=2)),
                        (3, call(second=1, third=2)), (255, call())):
        for index in range(len(seed) - 5, len(seed)):
            for byte in range(256):
                calls.add((arity, seed[:index] + bytes((byte,)) + seed[index + 1:]))
    return borrowed, borrowed_controls, calls, call_controls


VALIDATOR_MATCH = "4e73e0189d3b343da9ad49aa416e8b83e5c584da4cb51bd0e880322ef4618e14"
VALIDATOR_RULE_RENDER = "c8fdc251670fcb24c7d9e9ea2bdd15a35f7cdede19408e56be2141ab9d1afeae"
VALIDATOR_MATCH_INTERFACE = "c11_admission.validator_match"
VALIDATOR_RULE_C_INTERFACE = "c11_admission.validator_rule_rows_c11"
VALIDATOR_GUARDS = "f8e384caf9b2b654d89612325fad36e84265f5d86cd3f69dc5251fcef9502f2b"
VALIDATOR_GUARDS_RENDER = "e95703932d85408b49d835fe1415158068fb951cb1f9355e5c873c1715fd584a"
VALIDATOR_GUARDS_INTERFACE = "c11_admission.validator_guards"
VALIDATOR_GUARDS_C_INTERFACE = "c11_admission.validator_guards_c11"
VALIDATOR_PADDING_C_INTERFACE = "c11_admission.validator_padding_c11"
VALIDATOR_LOOP = "1faef2f214803d25bd609217f8f0d73f7cd8bd42471eb8d9eaba47fbdbac86e2"
VALIDATOR_LOOP_RENDER = "0ae04d371c52358449fc9432309f10c009f01a0b862016f12fc285d5735d81db"
VALIDATOR_LOOP_INTERFACE = "c11_admission.validator_loop"
VALIDATOR_LOOP_C_INTERFACE = "c11_admission.validator_loop_c11"
VALIDATOR_STATE = "1f8e8318eb28eb0491e7f3b04d86d7a0f989d692cedcc771b51acaf90fed917a"
VALIDATOR_STATE_RENDER = "28b765491a238f6ade29dfd9d8d57c2e97fd2a980b27059561f6b3e03273133b"
VALIDATOR_STATE_INTERFACE = "c11_admission.validator_state"
VALIDATOR_STATE_C_INTERFACE = "c11_admission.validator_state_c11"
VALIDATOR_DISPATCH = "40b0588b57a97512668dd9913c4a45662649d4541ed51436460661f4d3cabcea"
VALIDATOR_DISPATCH_RENDER = "95e8b1adcb750b8691f9fc315847a97c19242d9403f391aae3d88b4e9c5055fb"
VALIDATOR_DISPATCH_INTERFACE = "c11_admission.validator_dispatch"
VALIDATOR_DISPATCH_C_INTERFACE = "c11_admission.validator_dispatch_c11"
SOURCE_OFFSET = "89ba932da0055f2571652ee5f45c68625323c1fbf06232b6eb22f9872c25224d"
VALIDATOR_ENTRY = "d6dffb316d413a26d823e9e8b09f06203e9689a1c437fb62cbe05db1f5598330"
VALIDATOR_ENTRY_RENDER = "b424322def3ae33b2772e97947cf271477f24849c305594eedda18d7a525c77d"
VALIDATOR_ENTRY_INTERFACE = "c11_admission.validator_entry"
VALIDATOR_ENTRY_C_INTERFACE = "c11_admission.validator_entry_c11"
SOURCE_ADMISSION = "affaf882c1c0d2b08a76ca181b9d5208b71447139baf39ce1bf65199cb0745de"
SPAN_TOKENS = "81bccf6539f04255a3d892e0a8bbb9335324a360b29390bbd257715d2990657c"
VALIDATOR_TOKENS = "f32290ff3882a4234facbbdbe9a18f5b11faba551be262be4d9c780c9c30396b"


def source_admission_probe(client, imported, fixture, pins):
    # These guards are generated from the exact v24 source checks. Keep the
    # executable fixture synchronized with that derivation.
    rows = {row["implHash"]: row["canonicalBody"].strip()
            for row in json.loads((LOWERING / "functions.json").read_bytes())}
    span, validator = admissions(historical_package(COMPILER))
    assert rows[SPAN_TOKENS] == span
    assert rows[VALIDATOR_TOKENS] == validator
    assert rows[SOURCE_ADMISSION] == row_admission(historical_package(COMPILER), SPAN_TOKENS, VALIDATOR_TOKENS)
    declarations = []
    for label, mode, start in (("span", 1, 448), ("validator", 2, 704)):
        for kind, target in (("typed", SOURCE_ADMISSION), ("legacy", LEGACY_ENVELOPE)):
            invocation = (f'call("{target}", "{CONTRACT}", &request[{start}..], '
                          f'&request[..64], &request[64..128], &request[128..192], '
                          f'{mode}_u8, &request[192..{start}])')
            condition = invocation if kind == "typed" else f'slice::len(&{invocation}[..]) != 0'
            body = f'{{ if {condition} {{ stdlib::to_vec(b"Y") }} else {{ stdlib::to_vec(b"N") }} }}'
            declarations.extend(export(f"c11_admission.{label}_{kind}", "(request: ByteSlice) -> ByteVec", body))
    links = "".join(pins["capacity"][:2])
    entry = f'{{ call("{VALIDATOR_ENTRY}", "{CONTRACT}", body, b"{links}", true) }}'
    render = f'{{ let typed = call("{VALIDATOR_ENTRY}", "{CONTRACT}", body, b"{links}", false); call("{VALIDATOR_ENTRY_RENDER}", "{CONTRACT}", &typed[..]) }}'
    declarations.extend(export(VALIDATOR_ENTRY_INTERFACE, "(body: ByteSlice) -> ByteVec", entry))
    declarations.extend(export(VALIDATOR_ENTRY_C_INTERFACE, "(body: ByteSlice) -> ByteVec", render))
    span_links = "".join(pins["span"][:2])
    decode_offset = f'call("{SOURCE_OFFSET}", "{CONTRACT}", request, 0usize)'
    dispatch = f"""{{ let start = {decode_offset};
        call("{VALIDATOR_DISPATCH}", "{CONTRACT}", &request[4..], start, b"{span_links}", true) }}"""
    render_dispatch = f"""{{ let start = {decode_offset};
        let typed = call("{VALIDATOR_DISPATCH}", "{CONTRACT}", &request[4..], start, b"{span_links}", false);
        call("{VALIDATOR_DISPATCH_RENDER}", "{CONTRACT}", &typed[..]) }}"""
    declarations.extend(export(VALIDATOR_DISPATCH_INTERFACE, "(request: ByteSlice) -> ByteVec", dispatch))
    declarations.extend(export(VALIDATOR_DISPATCH_C_INTERFACE, "(request: ByteSlice) -> ByteVec", render_dispatch))
    state = f"""{{ let start = {decode_offset};
        call("{VALIDATOR_STATE}", "{CONTRACT}", &request[4..], start, true) }}"""
    render_state = f"""{{ let start = {decode_offset};
        let typed = call("{VALIDATOR_STATE}", "{CONTRACT}", &request[4..], start, false);
        call("{VALIDATOR_STATE_RENDER}", "{CONTRACT}", &typed[..]) }}"""
    declarations.extend(export(VALIDATOR_STATE_INTERFACE, "(request: ByteSlice) -> ByteVec", state))
    declarations.extend(export(VALIDATOR_STATE_C_INTERFACE, "(request: ByteSlice) -> ByteVec", render_state))
    loop_links = "".join(pins["offset"][:2] + pins["read"][:2])
    loop = f"""{{ let start = {decode_offset};
        call("{VALIDATOR_LOOP}", "{CONTRACT}", &request[4..], start, b"{loop_links}", true) }}"""
    render_loop = f"""{{ let start = {decode_offset};
        let typed = call("{VALIDATOR_LOOP}", "{CONTRACT}", &request[4..], start, b"{loop_links}", false);
        call("{VALIDATOR_LOOP_RENDER}", "{CONTRACT}", &typed[..], b"{loop_links}") }}"""
    declarations.extend(export(VALIDATOR_LOOP_INTERFACE, "(request: ByteSlice) -> ByteVec", loop))
    declarations.extend(export(VALIDATOR_LOOP_C_INTERFACE, "(request: ByteSlice) -> ByteVec", render_loop))
    guards = f"""{{ let start = {decode_offset};
        call("{VALIDATOR_GUARDS}", "{CONTRACT}", &request[4..], start, true) }}"""
    declarations.extend(export(VALIDATOR_GUARDS_INTERFACE, "(request: ByteSlice) -> ByteVec", guards))
    for interface, padding in ((VALIDATOR_GUARDS_C_INTERFACE, "false"), (VALIDATOR_PADDING_C_INTERFACE, "true")):
        guard_code = f"""{{ let start = {decode_offset};
            let typed = call("{VALIDATOR_GUARDS}", "{CONTRACT}", &request[4..], start, false);
            call("{VALIDATOR_GUARDS_RENDER}", "{CONTRACT}", &typed[..], {padding}) }}"""
        declarations.extend(export(interface, "(request: ByteSlice) -> ByteVec", guard_code))
    match_arms = f"""{{ let start = {decode_offset};
        call("{VALIDATOR_MATCH}", "{CONTRACT}", &request[4..], start, true) }}"""
    render_rules = f"""{{ let start = {decode_offset};
        let typed = call("{VALIDATOR_MATCH}", "{CONTRACT}", &request[4..], start, false);
        if slice::len(&typed[..]) == 0 {{ return typed; }}
        call("{VALIDATOR_RULE_RENDER}", "{CONTRACT}", &typed[3..]) }}"""
    declarations.extend(export(VALIDATOR_MATCH_INTERFACE, "(request: ByteSlice) -> ByteVec", match_arms))
    declarations.extend(export(VALIDATOR_RULE_C_INTERFACE, "(request: ByteSlice) -> ByteVec", render_rules))
    return publish_package(client.call, "c11_admission", {"bootstrap_lowering": fixture, COMPILER: imported[COMPILER],
                           "stdlib": imported["stdlib"]},
                           declarations)


def check_source_admission(work, level, built, pins, selected):
    probes = 0
    for label, name, links, mutation in (
        ("span", "span", ("offset", "read"), (b"offset + 4_i32", b"offset + 5_i32")),
        ("validator", "validate", ("capacity", "span", "offset", "read"),
         (b"left == b'i' && right == b'i'", b"left == b'i' || right == b'i'")),
    ):
        typed, legacy = (link_adapter(work, built["artifact"], level, built["exports"][f"c11_admission.{label}_{kind}"])
                         for kind in ("typed", "legacy"))
        prefix = "".join(pins[name] + sum((pins[callee][:2] for callee in links), ())).encode()
        row = selected[name]
        fields = field_spans(row)
        body = row[fields[1]]
        changed = row.replace(*mutation, 1)
        assert changed != row and len(changed) == len(row)
        spaced = (row[:fields[1].start - 4] + (len(body) + 2).to_bytes(4, "little") + b" \n"
                  + body + row[fields[1].stop:])
        # The whitespace variant is accepted by both source guards. The
        # production prepared-catalog command still checks exact row bytes.
        for packet, wanted in (
            (prefix + row, b"Y"),
            (prefix + spaced, b"Y"),
            (prefix + changed, b"N"),
            (corrupt_hash(prefix, 192) + row, b"N"),
            (corrupt_hash(prefix, 128) + row, b"N"),
            (prefix + corrupt_hash(row, fields[2].start), b"N"),
            (prefix + row[:-1], b"N"),
            (prefix + row + b"x", b"N"),
        ):
            assert kernel(typed, packet) == kernel(legacy, packet) == wanted, (label, wanted)
            probes += 1
    print(f"C11 typed source admission O{level}: {probes} checks against the archived Rust projector", flush=True)


def check_validator_entry(work, level, built, selected, pins):
    def probe(interface):
        return link_adapter(work, built["artifact"], level, built["exports"][interface])

    typed = probe(VALIDATOR_ENTRY_INTERFACE)
    render = probe(VALIDATOR_ENTRY_C_INTERFACE)
    row = selected["validate"]
    body = row[field_spans(row)[1]]
    prefix = body[:body.index(b"\n    let wide")].rstrip()
    receipt = kernel(typed, prefix)
    assert receipt[:32] == sha256(prefix).digest()
    ranges = tuple(struct.iter_unpack("<2I", receipt[32:64]))
    assert ranges == ((149, 302), (312, 468), (290, 295), (459, 467))
    assert prefix[149:302].endswith(b", 9_i32, size)")
    assert prefix[312:468].endswith(b", size, 1284_i32)")
    assert receipt[64:] == b"VE1" + struct.pack("<2I", 9, 1284)

    def expected_c(lower, upper):
        return (f"    bool lower_ok = bootstrap_capacity_i32({lower}, (int32_t)length, &lower);\n"
                f"    bool upper_ok = bootstrap_capacity_i32((int32_t)length, {upper}, &upper);\n").encode()

    assert kernel(render, prefix) == expected_c(9, 1284)
    for before, after, values in (
        (b"9_i32", b"7_i32", (7, 1284)),
        (b"1284_i32", b"1024_i32", (9, 1024)),
    ):
        changed = prefix.replace(before, after, 1)
        assert changed != prefix and len(changed) == len(prefix)
        actual = kernel(typed, changed)
        assert actual[:32] == sha256(changed).digest()
        assert actual[32:64] == receipt[32:64]
        assert actual[64:] == b"VE1" + struct.pack("<2I", *values)
        assert kernel(render, changed) == expected_c(*values)

    shifted = b" " * 65536 + prefix
    moved = kernel(typed, shifted)
    assert moved[:32] == sha256(shifted).digest()
    assert tuple(struct.iter_unpack("<2I", moved[32:64])) == tuple(
        (start + 65536, end + 65536) for start, end in ranges
    )
    assert moved[64:] == receipt[64:]

    capacity = pins["capacity"][0].encode()
    required = CONTRACT.encode()
    for before, after, count in (
        (capacity, corrupt_hash(capacity, 0), 1),
        (required, corrupt_hash(required, 0), 2),
        (b"9_i32, size)", b"size, 9_i32)", 1),
        (b"Ok(1), Ok(1)", b"Ok(1), Ok(2)", 1),
        (b"1284_i32", b"2147483648_i32", 1),
        (b"1284_i32", b"1284_u32", 1),
        (b"size, 1284_i32", b"size 1284_i32", 1),
        (b"return false,\n    }", b"return false,", 1),
    ):
        if count == 1:
            changed = prefix.replace(before, after, 1)
        else:
            start = prefix.rfind(before)
            changed = prefix[:start] + after + prefix[start + len(before):]
        assert changed != prefix
        kernel(typed, changed, status=1)
        kernel(render, changed, status=1)
    print(f"C11 validator capacity entry O{level}: 2 changed operands reached C11, "
          "4 U32 locations and 8 silent source refusals", flush=True)
    return expected_c(9, 1284)


def check_validator_dispatch(work, level, built, selected, pins):
    def probe(interface):
        return link_adapter(work, built["artifact"], level, built["exports"][interface])

    typed = probe(VALIDATOR_DISPATCH_INTERFACE)
    render = probe(VALIDATOR_DISPATCH_C_INTERFACE)
    row = selected["validate"]
    body = row[field_spans(row)[1]]
    start = body.index(b"let wide")
    source = body[:body.index(b"\n    let mut kinds")].rstrip()
    assert start == 545

    def request(body, at=start):
        return struct.pack("<I", at) + body

    receipt = kernel(typed, request(source))
    ranges = ((568, 572), (604, 608), (646, 650), (691, 695), (726, 730),
              (769, 773), (789, 793), (810, 814), (849, 850), (876, 877), (977, 1138))
    assert receipt[:32] == sha256(source).digest()
    assert tuple(struct.iter_unpack("<2I", receipt[32:120])) == ranges
    selected_span = f'call("{pins["span"][0]}", "{CONTRACT}", input, count as I32)'.encode()
    assert source[977:1138] == selected_span
    record = b"VP1WBLRXLS1\x02\x02"
    assert receipt[120:] == record
    code = kernel(render, request(source))
    assert b"case 'W': profile = 4;" in code
    assert b"frame[3] > 2 || (profile == 5 && frame[3] != 2)" in code
    assert b"bootstrap_frame_span(frame, length, (int32_t)count, &span)" in code

    for span, replacement, old_c, new_c in (
        (0, b"b'Y'", b"case 'W': profile = 4;", b"case 'Y': profile = 4;"),
        (5, b"b'M'", b"frame[0] != 'L'", b"frame[0] != 'M'"),
        (7, b"b'0'", b"case '1': profile = 0;", b"case '0': profile = 0;"),
        (8, b"1", b"frame[3] > 2", b"frame[3] > 1"),
        (9, b"1", b"frame[3] != 2", b"frame[3] != 1"),
    ):
        first, last = ranges[span]
        changed = source[:first] + replacement + source[last:]
        actual = kernel(typed, request(changed))
        assert actual[:32] == sha256(changed).digest()
        assert actual[32:120] == receipt[32:120]
        byte = replacement[2] if len(replacement) == 4 else int(replacement)
        at = 3 + span
        assert actual[120:] == record[:at] + bytes((byte,)) + record[at + 1:]
        assert kernel(render, request(changed)) == code.replace(old_c, new_c, 1)

    shifted = b" " * 65536 + source
    moved = kernel(typed, request(shifted, start + 65536))
    assert moved[:32] == sha256(shifted).digest()
    assert tuple(struct.iter_unpack("<2I", moved[32:120])) == tuple(
        (first + 65536, last + 65536) for first, last in ranges
    )
    assert moved[120:] == record

    for before, after in (
        (b"b'W'", b"b'L'"),
        (b"b'W'", b"b'?'"),
        (b"|| storage", b"|| reads"),
        (b"reads && input[3]", b"wide && input[3]"),
        (b"(length - 4) / 5", b"(length - 4) / 6"),
        (b"count as I32)", b"arity as I32)"),
        (b"if call", b"if ?"),
        (pins["span"][0].encode(), corrupt_hash(pins["span"][0].encode(), 0)),
    ):
        changed = source[:start] + source[start:].replace(before, after, 1)
        assert changed != source
        kernel(typed, request(changed), status=1)
        kernel(render, request(changed), status=1)
    changed_contract = source[:977] + source[977:].replace(CONTRACT.encode(), corrupt_hash(CONTRACT.encode(), 0), 1)
    kernel(typed, request(changed_contract), status=1)
    kernel(render, request(changed_contract), status=1)
    kernel(typed, request(source, len(source)), status=1)
    print(f"C11 validator dispatch O{level}: 5 changed operands reached C11, "
          "11 U32 locations and 10 silent source refusals", flush=True)
    return code


def check_validator_state(work, level, built, selected):
    def probe(interface):
        return link_adapter(work, built["artifact"], level, built["exports"][interface])

    typed = probe(VALIDATOR_STATE_INTERFACE)
    render = probe(VALIDATOR_STATE_C_INTERFACE)
    row = selected["validate"]
    body = row[field_spans(row)[1]]
    start = body.index(b"let mut kinds")
    source = body[:body.index(b"while index < count", start)].rstrip()
    assert start == 1178

    def request(body, at=start):
        return struct.pack("<I", at) + body

    receipt = kernel(typed, request(source))
    ranges = ((1276, 1277), (1310, 1311), (1334, 1338), (1363, 1368), (1397, 1398))
    assert receipt[:32] == sha256(source).digest()
    assert tuple(struct.iter_unpack("<2I", receipt[32:72])) == ranges
    record = b"VS1" + bytes(5)
    assert receipt[72:] == record
    code = kernel(render, request(source))
    assert code == (b"    uint8_t kinds[256] = {0};\n"
                    b"    bool mutable[256] = {false}, saw_exit = false;\n"
                    b"    uint8_t closer = 0;\n"
                    b"    size_t start = 0, end = 0, index = 0;\n")

    for slot, replacement, old_c, new_c in (
        (0, b"2", b"size_t start = 0", b"size_t start = 2"),
        (1, b"3", b"end = 0", b"end = 3"),
        (2, b"4_u8", b"closer = 0", b"closer = 4"),
        (3, b"true", b"saw_exit = false", b"saw_exit = true"),
        (4, b"1", b"index = 0", b"index = 1"),
    ):
        first, last = ranges[slot]
        changed = source[:first] + replacement + source[last:]
        actual = kernel(typed, request(changed))
        assert actual[:32] == sha256(changed).digest()
        delta = len(replacement) - (last - first)
        expected_ranges = (ranges[:slot] + ((first, last + delta),)
                           + tuple((a + delta, b + delta) for a, b in ranges[slot + 1:]))
        assert tuple(struct.iter_unpack("<2I", actual[32:72])) == expected_ranges
        value = 1 if replacement == b"true" else int(replacement.split(b"_")[0])
        at = 3 + slot
        assert actual[72:] == record[:at] + bytes((value,)) + record[at + 1:]
        assert kernel(render, request(changed)) == code.replace(old_c, new_c, 1)

    shifted = b" " * 65536 + source
    moved = kernel(typed, request(shifted, start + 65536))
    assert moved[:32] == sha256(shifted).digest()
    assert tuple(struct.iter_unpack("<2I", moved[32:72])) == tuple(
        (first + 65536, last + 65536) for first, last in ranges
    )
    assert moved[72:] == record

    for before, after in (
        (b"kinds = [0_u8; 256]", b"kinds = [1_u8; 256]"),
        (b"kinds = [0_u8; 256]", b"kinds = [0_u8; 255]"),
        (b"mutable = [false; 256]", b"mutable = [true; 256]"),
        (b"mut block_start:", b"mut index:"),
        (b"block_end: Usize = 0", b"block_end: I32 = 0"),
        (b"block_end: Usize = 0", b"block_end: Usize = 12"),
        (b"closer = 0_u8", b"closer = 0_i32"),
        (b"saw_exit = false", b"saw_exit = falsehood"),
        (b"index: Usize = 0;", b"index: Usize = 0"),
    ):
        changed = source[:start] + source[start:].replace(before, after, 1)
        assert changed != source
        kernel(typed, request(changed), status=1)
        kernel(render, request(changed), status=1)
    kernel(typed, request(source, len(source)), status=1)
    print(f"C11 validator state O{level}: 5 changed initializers reached C11, "
          "5 U32 locations and 10 silent source refusals", flush=True)
    return code


def check_validator_loop(work, level, built, selected, pins):
    def probe(interface):
        return link_adapter(work, built["artifact"], level, built["exports"][interface])

    typed = probe(VALIDATOR_LOOP_INTERFACE)
    render = probe(VALIDATOR_LOOP_C_INTERFACE)
    row = selected["validate"]
    body = row[field_spans(row)[1]]
    start = body.index(b"while index < count")
    source = body[:body.index(b"let trailing_zero", start)].rstrip()
    assert start == 1404

    def request(body, at=start):
        return struct.pack("<I", at) + body

    receipt = kernel(typed, request(source))
    ranges = ((1404, 1425), (1453, 1607), (1730, 1892), (2028, 2029),
              (2077, 2078), (2125, 2126), (2177, 2178))
    assert receipt[:32] == sha256(source).digest()
    assert tuple(struct.iter_unpack("<2I", receipt[32:88])) == ranges
    offset, offset_contract = pins["offset"][:2]
    read, read_contract = pins["read"][:2]
    assert source[1453:1607] == f'call("{offset}", "{offset_contract}", index as I32)'.encode()
    assert source[1730:1892] == f'call("{read}", "{read_contract}", input, offset as I32)'.encode()
    record = b"VL1" + bytes((1, 2, 3, 4))
    assert receipt[88:] == record
    code = kernel(render, request(source))
    assert f"llm_{offset}_{offset_contract}((int32_t)index, &record_offset)".encode() in code
    assert f"llm_{read}_{read_contract}(frame, length, record_offset, &opcode)".encode() in code
    assert b"if (at >= length || length - at < 5) return false;" in code

    for slot, replacement in enumerate((b"2", b"3", b"4", b"1")):
        first, last = ranges[3 + slot]
        changed = source[:first] + replacement + source[last:]
        actual = kernel(typed, request(changed))
        assert actual[:32] == sha256(changed).digest()
        assert actual[32:88] == receipt[32:88]
        at = 3 + slot
        assert actual[88:] == record[:at] + bytes((int(replacement),)) + record[at + 1:]
        assert kernel(render, request(changed)) == code.replace(
            b"frame[at + " + source[first:last] + b"]", b"frame[at + " + replacement + b"]", 1,
        )

    moved = b" " * 65536 + source
    shifted = kernel(typed, request(moved, start + 65536))
    assert shifted[:32] == sha256(moved).digest()
    assert tuple(struct.iter_unpack("<2I", shifted[32:88])) == tuple(
        (first + 65536, last + 65536) for first, last in ranges
    )
    assert shifted[88:] == record
    for before, after in (
        (b"while index < count", b"while index <= count"),
        (b"index as I32", b"count as I32"),
        (b"offset as I32", b"index as I32"),
        (b"value >= 0", b"value > 0"),
        (b"input[offset + 1]", b"input[index + 1]"),
        (b"input[offset + 4]", b"input[offset + 5]"),
        (b"input[offset + 4] == 0", b"input[offset + 4] != 0"),
        (b"input[offset + 4] == 0;", b"input[offset + 4] == 0"),
        (offset.encode(), corrupt_hash(offset.encode(), 0)),
        (read.encode(), corrupt_hash(read.encode(), 0)),
    ):
        changed = source[:start] + source[start:].replace(before, after, 1)
        assert changed != source
        kernel(typed, request(changed), status=1)
        kernel(render, request(changed), status=1)

    wrong_contract = source[:1730] + source[1730:].replace(
        read_contract.encode(), corrupt_hash(read_contract.encode(), 0), 1,
    )
    assert wrong_contract != source
    kernel(typed, request(wrong_contract), status=1)
    kernel(render, request(wrong_contract), status=1)
    kernel(typed, request(source, len(source)), status=1)
    print(f"C11 validator loop head O{level}: 4 changed offsets reached C11, "
          "7 U32 locations and 12 silent source refusals", flush=True)
    return code


def check_validator_guards(work, level, built, selected):
    def probe(interface):
        return link_adapter(work, built["artifact"], level, built["exports"][interface])

    typed = probe(VALIDATOR_GUARDS_INTERFACE)
    render = probe(VALIDATOR_GUARDS_C_INTERFACE)
    padding = probe(VALIDATOR_PADDING_C_INTERFACE)
    row = selected["validate"]
    body = row[field_spans(row)[1]]
    start = body.index(b"let trailing_zero")
    source = body[:body.index(b"let kind = match opcode", start)].rstrip()
    assert start == 2194

    def request(body, at=start):
        return struct.pack("<I", at) + body

    receipt = kernel(typed, request(source))
    ranges = ((2223, 2224), (2277, 2278), (2357, 2358), (2425, 2426),
              (2476, 2477), (2610, 2614), (2628, 2632))
    assert receipt[:32] == sha256(source).digest()
    assert tuple(struct.iter_unpack("<2I", receipt[32:88])) == ranges
    record = b"VG1" + bytes((0, 0, 0, 0, 1)) + b"re"
    assert receipt[88:] == record
    code = kernel(render, request(source))
    unary_code = kernel(padding, request(source))
    assert unary_code == b"second != 0"
    assert b"bool trailing_zero = third == 0 && last_zero;" in code
    assert b"opcode == 'r' || opcode == 'e'" in code

    for slot, replacement, old_c, new_c in (
        (0, b"2", b"third == 0", b"third == 2"),
        (1, b"3", b"second != 0", b"second != 3"),
        (2, b"4", b"kinds[first] : 0", b"kinds[first] : 4"),
        (3, b"5", b"kinds[second] : 0", b"kinds[second] : 5"),
        (4, b"2", b"*end == current + 1", b"*end == current + 2"),
        (5, b"b's'", b"opcode == 'r'", b"opcode == 's'"),
        (6, b"b'w'", b"opcode == 'e'", b"opcode == 'w'"),
    ):
        first, last = ranges[slot]
        changed = source[:first] + replacement + source[last:]
        actual = kernel(typed, request(changed))
        assert actual[:32] == sha256(changed).digest()
        assert actual[32:88] == receipt[32:88]
        byte = replacement[2] if len(replacement) == 4 else int(replacement)
        at = 3 + slot
        assert actual[88:] == record[:at] + bytes((byte,)) + record[at + 1:]
        assert kernel(render, request(changed)) == code.replace(old_c, new_c, 1)
        assert kernel(padding, request(changed)) == unary_code.replace(old_c, new_c, 1)

    moved = b" " * 65536 + source
    shifted = kernel(typed, request(moved, start + 65536))
    assert shifted[:32] == sha256(moved).digest()
    assert tuple(struct.iter_unpack("<2I", shifted[32:88])) == tuple(
        (first + 65536, last + 65536) for first, last in ranges
    )
    assert shifted[88:] == record
    for before, after in (
        (b"third == 0 && last_zero", b"third == 0 && unary_padding"),
        (b"third == 0 && last_zero", b"third == 0 || last_zero"),
        (b"second == 0 && trailing_zero", b"second == 0 && last_zero"),
        (b"first < index", b"first <= index"),
        (b"kinds[first]", b"kinds[second]"),
        (b"block_end == index + 1", b"block_start == index + 1"),
        (b"opcode != closer", b"opcode == closer"),
        (b"third == 0", b"third == 10"),
        (b"opcode == b'r'", b"opcode == b'R'"),
        (b"opcode == b'r'", b"opcode == b'e'"),
        (b"return false;", b"return false"),
    ):
        changed = source[:start] + source[start:].replace(before, after, 1)
        assert changed != source
        for check in (typed, render, padding):
            kernel(check, request(changed), status=1)
    kernel(typed, request(source, len(source)), status=1)
    print(f"C11 validator record guards O{level}: 7 changed operands reached C11, "
          "7 U32 locations and 12 silent source refusals", flush=True)
    return code, unary_code


def check_validator_match(work, level, built, selected):
    def probe(interface):
        return link_adapter(work, built["artifact"], level, built["exports"][interface])

    typed = probe(VALIDATOR_MATCH_INTERFACE)
    render = probe(VALIDATOR_RULE_C_INTERFACE)
    row = selected["validate"]
    body = row[field_spans(row)[1]]
    start = body.index(b"let kind = match opcode")
    source = body[:body.index(b"b'r' if guards", start)].rstrip()
    assert start == 2680

    def request(body, at=start):
        return struct.pack("<I", at) + body

    receipt = kernel(typed, request(source))
    ranges = ((2718, 2848), (2861, 2874), (2887, 2964), (2977, 3031),
              (3044, 3100), (3113, 3169), (3182, 3262), (3275, 3541))
    assert receipt[:32] == sha256(source).digest()
    assert tuple(struct.iter_unpack("<2I", receipt[32:96])) == ranges
    rules = OPERAND_RULES[3:3 + 11 * 7]
    assert receipt[96:] == b"VM1" + rules
    assert rules[6::7] == bytes((1, 0, 0, 0, 0, 2, 0, 0, 0, 0, 3))

    def c_rows(records):
        return b"".join(
            ("    {" + "".join(f"0x{byte:02x}," for byte in records[at:at + 7]) + "},\n").encode()
            for at in range(0, len(records), 7)
        )

    assert kernel(render, request(source)) == c_rows(rules)
    for before, after, fields, value in (
        (b"b'c' => b'i'", b"b'c' => b'b'", (8,), ord("b")),
        (b"trailing_zero => b'i',", b"trailing_zero => b'b',", (15, 22, 29), ord("b")),
        (b"b'q' if guards && left == b'b'", b"b'q' if guards && left == b'i'", (51,), ord("i")),
        (b"trailing_zero => b'b',", b"trailing_zero => b'i',", (57, 64), ord("i")),
    ):
        changed = source[:start] + source[start:].replace(before, after, 1)
        assert changed != source and len(changed) == len(source)
        actual = kernel(typed, request(changed))
        assert actual[:32] == sha256(changed).digest()
        assert actual[32:96] == receipt[32:96]
        expected = bytearray(rules)
        for field in fields:
            expected[field] = value
        assert actual[96:] == b"VM1" + expected
        assert kernel(render, request(changed)) == c_rows(expected)

    moved = b" " * 65536 + source
    shifted = kernel(typed, request(moved, start + 65536))
    assert shifted[:32] == sha256(moved).digest()
    assert tuple(struct.iter_unpack("<2I", shifted[32:96])) == tuple(
        (first + 65536, last + 65536) for first, last in ranges
    )
    assert shifted[96:] == receipt[96:]
    for before, after in (
        (b"match opcode", b"match first"),
        (b"arity as Usize", b"count as Usize"),
        (b"b'c' => b'i'", b"b'c' => b'u'"),
        (b"| b'-'", b"| b'+'"),
        (b"first <= 1", b"first <= 2"),
        (b"left == b'i'", b"right == b'i'"),
        (b"second > index + 1", b"second >= index + 1"),
        (b"block_start = index + 1", b"block_start = second"),
        (b"block_end = second", b"block_end = first"),
        (b"closer = b'r';", b"closer = b'e';"),
        (b"closer = b'r';", b"closer = b'r'"),
    ):
        changed = source[:start] + source[start:].replace(before, after, 1)
        assert changed != source
        kernel(typed, request(changed), status=1)
        kernel(render, request(changed), status=1)
    kernel(typed, request(source, len(source)), status=1)
    print(f"C11 validator match O{level}: 8 source arms, 11 rules, "
          "4 operand perturbations and 12 silent source refusals", flush=True)
    return c_rows(rules)


def check_operands(work, level, fixture, scope, pin_bytes, selected, rust, command, graph_probe, entry_text, dispatch_text, state_text, loop_text, guard_text, padding_text, rule_text):
    lower = link_adapter(work, fixture, level, OPERAND_LOWER_EXPORT)
    emitter = link_adapter(work, fixture, level, OPERAND_EMIT_EXPORT)
    request = pin_bytes + selected["validate"]
    assert kernel(lower, request) == OPERAND_RULES
    c = kernel(emitter, request)
    assert c == kernel(emitter, request)
    assert guard_text in c and rule_text in c
    assert b"(!trailing_zero || " + padding_text + b")" in c
    root_emitter = link_adapter(work, fixture, level, VALIDATOR_EMIT_EXPORT)
    entry = kernel(root_emitter, request)
    assert entry and entry == kernel(root_emitter, request)
    assert entry_text in entry and dispatch_text in entry and state_text in entry and loop_text in entry
    reject_changed_requests(lower, emitter, pin_bytes, selected)
    reject_changed_requests(lower, root_emitter, pin_bytes, selected)

    # The selected validator's source guard uses both operand types.
    row = selected["validate"]
    body = field_spans(row)[1]
    match_source = row[body].split(b"let kind = match opcode {", 1)[1].split(b"if ends_block {", 1)[0]
    patterns = re.findall(rb"^ {12}(b'[^']'(?:\s*\|\s*b'[^']')*)\s+(?:if|=>)", match_source, re.M)
    source_opcodes = b"".join(op for pattern in patterns for op in re.findall(rb"b'(.)'", pattern))
    assert len(source_opcodes) == 29 and sorted(source_opcodes) == sorted(OPERAND_RULES[3::7]), source_opcodes
    wrong = row[body].replace(b"left == b'i' && right == b'i'", b"left == b'i' || right == b'i'", 1)
    assert wrong != row[body] and len(wrong) == body.stop - body.start
    for executable in (lower, emitter, root_emitter):
        kernel(executable, pin_bytes + row[:body.start] + wrong + row[body.stop:], status=1)

    bundle = link_adapter(work, fixture, level, BUNDLE_EMIT_EXPORT)
    span = kernel(bundle, pack_rows(selected[name] for name in ("span", "offset", "read")))
    capacity = kernel(link_adapter(work, fixture, level, CAPACITY_EMIT_EXPORT), selected["capacity"])
    span_rows = tuple(selected[name] for name in ("span", "offset", "read"))
    assert kernel(command, prepared_request(span_rows)) == span
    assert kernel(command, prepared_request((selected["capacity"],))) == capacity
    graph = (row, selected["capacity"], *span_rows)
    packet = prepared_request(graph)
    c_source = kernel(command, packet)
    assert c_source == b"".join((entry, c, scope, span, capacity))
    assert c_source == kernel(command, packet)
    source_anchors = re.findall(rb'call\("[0-9a-f]{64}", "[0-9a-f]{64}", [^\n()]+\)', row[body])
    assert len(source_anchors) == 5
    identity, ranges = verify_graph_sites(graph_probe, row, source_anchors)
    stale = row[:body.start] + wrong + row[body.stop:]
    kernel(graph_probe, stale, status=1)
    stale_entry = row.replace(b", 9_i32, size)", b", 7_i32, size)", 1)
    assert stale_entry != row and len(stale_entry) == len(row)
    kernel(root_emitter, pin_bytes + stale_entry, status=1)
    stale_dispatch = row.replace(b"input[2] == b'W'", b"input[2] == b'Y'", 1)
    assert stale_dispatch != row and len(stale_dispatch) == len(row)
    kernel(root_emitter, pin_bytes + stale_dispatch, status=1)
    stale_state = row.replace(b"let mut index: Usize = 0;", b"let mut index: Usize = 1;", 1)
    assert stale_state != row and len(stale_state) == len(row)
    kernel(root_emitter, pin_bytes + stale_state, status=1)
    stale_loop = row.replace(b"input[offset + 1] as Usize", b"input[offset + 2] as Usize", 1)
    assert stale_loop != row and len(stale_loop) == len(row)
    kernel(root_emitter, pin_bytes + stale_loop, status=1)
    stale_guards = row.replace(b"third == 0 && last_zero", b"third == 1 && last_zero", 1)
    assert stale_guards != row and len(stale_guards) == len(row)
    kernel(emitter, pin_bytes + stale_guards, status=1)
    stale_match = row.replace(b"b'c' => b'i',", b"b'c' => b'b',", 1)
    assert stale_match != row and len(stale_match) == len(row)
    kernel(emitter, pin_bytes + stale_match, status=1)
    wrong_pin = corrupt_hash(row, field_spans(row)[2].start)
    kernel(graph_probe, wrong_pin, status=1)
    malformed = (
        prepared_request(graph[:-1]),
        prepared_request((*graph[:-1], graph[3])),
        LOWERING_SNAPSHOT.encode() + packet[64:],
        prepared_request((stale, *graph[1:])),
        prepared_request((stale_entry, *graph[1:])),
        prepared_request((stale_dispatch, *graph[1:])),
        prepared_request((stale_state, *graph[1:])),
        prepared_request((stale_loop, *graph[1:])),
        prepared_request((stale_guards, *graph[1:])),
        prepared_request((stale_match, *graph[1:])),
        prepared_request((wrong_pin, *graph[1:])),
        prepared_request((row, graph[2], graph[1], *graph[3:])),
        packet[:-1],
        packet + bytes(16385 - len(packet)),
    )
    for refused in malformed:
        kernel(command, refused, status=1)
    print(f"Prepared validator O{level}: {len(packet)} bytes, {len(malformed)} silent refusals, "
          f"body {identity}, calls {ranges}", flush=True)

    programs = cases()
    scalar = programs["scalar arithmetic"][0]
    guard = programs["guard closes"][0]
    all_ops = program(
        frame_record("p"), constant(1), frame_record("+", 0, 1), frame_record("-", 2, 1),
        frame_record("*", 3, 1), frame_record("<", 0, 1), frame_record("=", 2, 3),
        frame_record("q", 5), frame_record("i", 4), arity=1,
    )
    known = [(scalar, True), (guard, True), (all_ops, True),
             (programs["use local outside guard"][0], False),
             (guard[:-5] + frame_record("i", 0), False),
             (guard[:-5] + frame_record("z"), False),
             (guard[:-5] + bytes((ord("i"), 1, 0, 1, 0)), False),
             (scalar[:-1], False), (scalar + b"\0", False)]
    loop_seeds, loops = loop_cases(programs)
    controls = {f"scalar {index}": pair for index, pair in enumerate(known)}
    controls.update(loops)
    storage_seeds, storage = storage_cases(programs)
    controls.update(storage)
    borrowed, borrowed_controls, calls, call_controls = borrowed_and_call_cases(programs)
    curated = {label: (frame, 255, valid) for label, (frame, valid) in controls.items()}
    curated.update(borrowed_controls)
    curated.update(call_controls)
    checks = "".join(
        f"    assert_eq!(validate(&{list(frame)}, {arity}), {str(valid).lower()}, {json.dumps(label)});\n"
        for label, (frame, arity, valid) in curated.items()
    )
    oracle = rust + b"""
fn main() {
    use std::io::{self, BufRead};
    CURATED
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut fields = line.split_ascii_whitespace();
        let length = fields.next().unwrap().parse::<usize>().unwrap();
        let arity = fields.next().unwrap().parse::<u8>().unwrap();
        let frame: Vec<u8> = fields.map(|byte| byte.parse().unwrap()).collect();
        assert_eq!(length, frame.len());
        println!("{}", usize::from(validate(&frame, arity)));
    }
}
""".replace(b"CURATED", checks.encode())
    frames = {frame for frame, _ in known}
    frames.add(program(*(constant(1),) * 256, version=b"LS1"))
    mutate_frames(frames, (scalar, guard, all_ops))
    assert len(frames) == 23_722
    lsl_frames = {frame for frame, _ in loops.values()} - frames
    mutate_frames(lsl_frames, loop_seeds)
    assert not frames & lsl_frames
    assert len(lsl_frames) == 29_845
    storage_frames = {frame for frame, _ in storage.values()} - frames - lsl_frames
    mutate_frames(storage_frames, storage_seeds)
    assert not storage_frames & (frames | lsl_frames)
    assert len(storage_frames) == 19_645
    borrowed_frames = {frame for frame, _, _ in borrowed_controls.values()}
    mutate_frames(borrowed_frames, (borrowed,))
    base_cases = {(255, frame) for frame in frames | lsl_frames | storage_frames}
    borrowed_cases = {(255, frame) for frame in borrowed_frames} - base_cases
    calls -= base_cases | borrowed_cases
    ordered = sorted(base_cases | borrowed_cases | calls)
    data = "".join(
        f"{len(frame)} {arity} " + " ".join(map(str, frame)) + "\n" for arity, frame in ordered
    ).encode()
    digest = compile_and_compare(work, level, c_source, oracle, OPERAND_CONSUMER, data, None)
    print(f"C11 assembled validator O{level}: {len(ordered)} frames, {len(source_opcodes)} source opcodes "
          f"({len(frames)} LS1/LSX, {len(lsl_frames)} LSL, {len(storage_frames)} storage, "
          f"{len(borrowed_cases)} borrowed-slice, {len(calls)} local-call cases), {digest}", flush=True)
    return c_source


def main():
    server_binary = Path(sys.argv[1]).resolve(strict=True)
    with tempfile.TemporaryDirectory() as temporary:
        work = Path(temporary)
        try:
            with server(server_binary, work / "state") as client:
                imported = {
                    name: client.call("import_package", {"path": str(historical_package(name))})
                    for name in ("builtin", "syscalls", "darwin_io", "stdlib", COMPILER, "bootstrap_spg_framing")
                }
                assert imported[COMPILER]["snapshot_id"] == COMPILER_SNAPSHOT
                fixture = client.call("import_package", {"path": str(LOWERING)})
                assert fixture["snapshot_id"] == LOWERING_SNAPSHOT
                _, pins = publish_exact_validator(client, COMPILER_SNAPSHOT)
                assert pins["validate"][0] == VALIDATOR
                observer = make_byte_observer(client, imported["bootstrap_spg_framing"])
                selected = observe_functions(observer, historical_package(COMPILER), pins)
                prepared = compiler_package(client, fixture, prepared_spg=True)
                sites = source_site_probe(client, fixture)
                admissions_probe = source_admission_probe(client, imported, fixture, pins)
                inputs = scope_cases()
                raw = "".join(" ".join(map(str, case)) + "\n" for case in inputs).encode()
                wanted = b"".join(expected_state(*case) for case in inputs)
                reference = None
                operand_reference = None
                for level in (0, 3):
                    settings = {"target": "linux-x86_64", "optimize": level == 3}
                    compiler = client.call("build_package", {"snapshot_id": COMPILER_SNAPSHOT, **settings})["artifact"]
                    built = client.call("build_package", {"snapshot_id": LOWERING_SNAPSHOT, **settings})
                    lower = link_adapter(work, built["artifact"], level, SCOPE_LOWER_EXPORT)
                    emitter = link_adapter(work, built["artifact"], level, SCOPE_EMIT_EXPORT)
                    modules, validator, args = project_validator_closure(compiler, pins, selected)
                    check_source_rejections(compiler, selected["validate"], args)
                    pin_bytes = "".join(args).encode()
                    request = pin_bytes + selected["validate"]
                    assert kernel(lower, request) == SCOPE_TAPE
                    c = kernel(emitter, request)
                    assert c == kernel(emitter, request)
                    if reference is not None:
                        assert c == reference
                    reference = c
                    digest = compile_and_compare(work, level, c, rust_consumer(modules, validator), CONSUMER, raw, wanted)
                    reject_changed_requests(lower, emitter, pin_bytes, selected)
                    command = client.call("build_package", {"snapshot_id": prepared["snapshot_id"], **settings})
                    assert not command.get("native_imports"), command
                    site_source = client.call("build_package", {"snapshot_id": sites["snapshot_id"], **settings})
                    admissions_built = client.call("build_package", {
                        "snapshot_id": admissions_probe["snapshot_id"], **settings,
                    })
                    check_source_admission(work, level, admissions_built, pins, selected)
                    graph_probe = link_adapter(work, site_source["artifact"], level, site_source["exports"][GRAPH_SITE_INTERFACE])
                    entry_text = check_validator_entry(work, level, admissions_built, selected, pins)
                    dispatch_text = check_validator_dispatch(work, level, admissions_built, selected, pins)
                    state_text = check_validator_state(work, level, admissions_built, selected)
                    loop_text = check_validator_loop(work, level, admissions_built, selected, pins)
                    guard_text, padding_text = check_validator_guards(work, level, admissions_built, selected)
                    rule_text = check_validator_match(work, level, admissions_built, selected)
                    operands = check_operands(
                        work, level, built["artifact"], c, pin_bytes, selected,
                        b"".join(modules) + validator, command["artifact"], graph_probe, entry_text, dispatch_text, state_text, loop_text,
                        guard_text, padding_text, rule_text,
                    )
                    if operand_reference is not None:
                        assert operands == operand_reference
                    operand_reference = operands
                    print(f"C11 validator scope O{level}: {len(inputs)} states, {digest}", flush=True)
        finally:
            shutdown_suite_daemons()
    print("bootstrap_c11_validator_scope_e2e: passed")


if __name__ == "__main__":
    main()
