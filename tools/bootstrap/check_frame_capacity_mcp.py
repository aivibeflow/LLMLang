"""Run with python3 tools/bootstrap/check_frame_capacity_mcp.py /path/to/llmlang-server.

Uses the checked-in builtin, syscalls, and stdlib packages. The two input
payloads are pinned v24 bytes. Their outer encoding is the format of
v24_own_directory_io.rs::push_frame, applied to a declaration and a single
stored function row for this fixture. The launcher assembles a different bundle.
"""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import struct
import subprocess
import sys
import tempfile


SERVER = Path(__file__).resolve().parents[2] / "draft" / "build" / "server"
sys.path[:0] = [str(SERVER / "tests"), str(SERVER)]

from libc_fixtures import PACKAGES, export, publish_package
from mcp_e2e import local, server, shutdown_suite_daemons


DECLARATION_SHA = "e081dcd1ddace7dfabef90974d03cfa1512ea42048178cbd24d2bad8c9cfde79"
ROW_ID = "6cbb014e1f107227c015c6622dc367cbe00bd0cd9fb4b90502a5e2af0b6dff67"
ROW_SHA = "4fba1643b1398d5dd2fabc4ae366fb07e0e5d8017be92c538aed8a141a7c568b"

# The checked end is shared by the reservation preflight and each frame append.
FRAME_END = """{
    if count > 4294967295usize { return None; }
    let room = !0usize - start;
    if room < 4usize || count > room - 4usize { return None; }
    Some(start + 4usize + count)
}"""

APPEND_FRAME = """{
    let start = allocation::len(output);
    let count = slice::len(input);
    let end = match frame_capacity_probe::frame_end(start, count) {
        Some(end) => end,
        None => return false,
    };
    if end > allocation::capacity(output) { return false; }
    let header = [
        count as u8,
        (count >> 8usize) as u8,
        (count >> 16usize) as u8,
        (count >> 24usize) as u8,
    ];
    stdlib::append_bytes(output, &header) && stdlib::append_bytes(output, input)
}"""

EMIT = """{
    let mut output: Allocation<U8> = allocation::values(capacity);
    if allocation::capacity(&output) != capacity { return false; }
    if !frame_capacity_probe::append_frame(&mut output, declaration) { return false; }
    let prefix = allocation::len(&output);
    if prefix != 4usize + slice::len(declaration) { return false; }
    let appended = frame_capacity_probe::append_frame(&mut output, row);
    let expected_len = if complete { capacity } else { prefix };
    if appended != complete || allocation::len(&output) != expected_len { return false; }
    let mut stdout = match stdlib::io::stdout() {
        Ok(output) => output,
        Err(_) => return false,
    };
    match stdlib::io::write_all(&mut stdout, allocation::prefix(&output)) {
        Ok(()) => true,
        Err(_) => false,
    }
}"""

MAIN = """{
    let declaration = @DECLARATION@;
    let row = @ROW@;
    if let Some(_) = frame_capacity_probe::frame_end(0usize, 4294967296usize) { return 1; }
    if let Some(_) = frame_capacity_probe::frame_end(!0usize - 3usize, 0usize) { return 2; }
    if let Some(_) = frame_capacity_probe::frame_end(!0usize - 4usize, 1usize) { return 3; }
    let prefix = match frame_capacity_probe::frame_end(0usize, slice::len(declaration)) {
        Some(end) => end,
        None => return 4,
    };
    let capacity = match frame_capacity_probe::frame_end(prefix, slice::len(row)) {
        Some(end) => end,
        None => return 5,
    };
    if !frame_capacity_probe::emit(declaration, row, capacity, true) { return 6; }
    if !frame_capacity_probe::emit(declaration, row, capacity - 1usize, false) { return 7; }
    0
}"""


def v24_inputs():
    package = SERVER / "tests/fixtures/bootstrap_rust_compiller"
    declaration = (package / "package.json").read_bytes()
    dump = (package / "functions.dump").read_bytes()
    offset = json.loads((package / "functions.index.json").read_bytes())[ROW_ID]
    compressed_size, = struct.unpack_from("<I", dump, offset)
    # Preserve the complete stored row, including the SPG lengths and identity.
    # Its size exercises a nonzero second byte in the outer length.
    row = dump[offset:offset + 40 + compressed_size]
    assert len(row) == 40 + compressed_size and row[8:40].hex() == ROW_ID
    assert sha256(declaration).hexdigest() == DECLARATION_SHA
    assert sha256(row).hexdigest() == ROW_SHA
    return declaration, row


def frame(payload):
    return struct.pack("<I", len(payload)) + payload


def byte_literal(payload):
    return 'b"' + "".join(f"\\x{byte:02x}" for byte in payload) + '"'


def check_frames(client):
    for dependency in ("builtin", "syscalls", "stdlib"):
        stdlib = client.call("import_package", {"path": str(PACKAGES / dependency)})
    declaration, row = v24_inputs()
    source = MAIN.replace("@DECLARATION@", byte_literal(declaration)).replace("@ROW@", byte_literal(row))
    package = publish_package(client.call, "frame_capacity_probe", {"stdlib": stdlib}, [
        *export("frame_end", "(start: Usize, count: Usize) -> Option<Usize>", FRAME_END),
        *export("append_frame", '(output: "&mut Allocation<U8>", input: ByteSlice) -> Bool', APPEND_FRAME),
        *export("emit", "(declaration: ByteSlice, row: ByteSlice, capacity: Usize, complete: Bool) -> Bool", EMIT),
        *export("main", "() -> ExitStatus", source),
        {"op": "set_entry_point", "implementation": local("main"), "expected_implementation": None},
    ])
    prefix = frame(declaration)
    expect = prefix + frame(row)
    for level in (0, 3):
        built = client.call("build_package", {
            "snapshot_id": package["snapshot_id"], "target": "linux-x86_64", "optimize": level == 3,
        })
        assert not built.get("native_imports"), built
        result = subprocess.run([built["artifact"]], capture_output=True, timeout=15)
        assert (result.returncode, result.stderr) == (0, b""), (level, result)
        assert result.stdout[:len(expect)] == expect, (level, "exact-capacity output", result.stdout)
        assert result.stdout[len(expect):] == prefix, (level, "one-short initialized prefix", result.stdout)
        print(f"O{level}: {len(expect)} exact bytes sha256={sha256(expect).hexdigest()}, "
              f"{len(prefix)} unchanged prefix bytes with one byte short, three size refusals", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("daemon", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as directory:
        try:
            with server(args.daemon.resolve(strict=True), Path(directory)) as client:
                check_frames(client)
        finally:
            shutdown_suite_daemons()


if __name__ == "__main__":
    main()
