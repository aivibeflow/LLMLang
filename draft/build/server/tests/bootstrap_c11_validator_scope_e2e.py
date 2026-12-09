"""Compare the authenticated v24 validator's bounded scope tail in C11 and Rust."""

from pathlib import Path
import re
import sys
import tempfile

from bootstrap_c11_fixture import compile_and_compare
from bootstrap_lowering_e2e import (
    LOWERING, LOWERING_SNAPSHOT, SCOPE_EMIT_EXPORT, SCOPE_LOWER_EXPORT, VALIDATOR, link_adapter, record,
)
from bootstrap_scalar_call_projection_e2e import corrupt_hash, field_spans
from bootstrap_scalar_e2e import COMPILER, COMPILER_SNAPSHOT, PACKAGES, kernel
from bootstrap_scalar_own_validator_e2e import (
    cases, check_source_rejections, observe_functions, project_validator_closure, publish_exact_validator,
)
from bootstrap_spg_framing_e2e import make_byte_observer
from mcp_e2e import server, shutdown_suite_daemons


CONSUMER = Path(__file__).with_name("fixtures") / "bootstrap_c11_scope_consumer.c"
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


def main():
    server_binary = Path(sys.argv[1]).resolve(strict=True)
    with tempfile.TemporaryDirectory() as temporary:
        work = Path(temporary)
        try:
            with server(server_binary, work / "state") as client:
                imported = {
                    name: client.call("import_package", {"path": str(PACKAGES / name)})
                    for name in ("builtin", "syscalls", "stdlib", COMPILER, "bootstrap_spg_framing")
                }
                assert imported[COMPILER]["snapshot_id"] == COMPILER_SNAPSHOT
                fixture = client.call("import_package", {"path": str(LOWERING)})
                assert fixture["snapshot_id"] == LOWERING_SNAPSHOT
                replay, pins = publish_exact_validator(client, COMPILER_SNAPSHOT)
                assert pins["validate"][0] == VALIDATOR
                observer = make_byte_observer(client, imported["bootstrap_spg_framing"])
                selected = observe_functions(observer, Path(replay["package_path"]), pins)
                inputs = scope_cases()
                raw = "".join(" ".join(map(str, case)) + "\n" for case in inputs).encode()
                wanted = b"".join(expected_state(*case) for case in inputs)
                reference = None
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
                    print(f"C11 validator scope O{level}: {len(inputs)} states, {digest}", flush=True)
        finally:
            shutdown_suite_daemons()
    print("bootstrap_c11_validator_scope_e2e: passed")


if __name__ == "__main__":
    main()
