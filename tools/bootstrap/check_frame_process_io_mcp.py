"""Check v24 frame process failures on Linux x86-64.

Run python3 -B tools/bootstrap/check_frame_process_io_mcp.py /path/to/llmlang-server
from the repository root with the normal MCP build toolchain and C11 cc.
The C probe isolates one transfer and startup signal handling. The authored
v24 executable supplies the reference status and frame semantics.
"""

import argparse
import os
from pathlib import Path
import signal
import subprocess
import sys
import tempfile


HERE = Path(__file__).resolve().parent
SERVER = HERE.parents[1] / "draft" / "build" / "server"
sys.path[:0] = [str(SERVER / "tests"), str(SERVER)]

from bootstrap_scalar_e2e import COMPILER_SNAPSHOT, PACKAGES, check_compiler_import, kernel
from bootstrap_scalar_own_launch_e2e import assert_status, compare_processes, compiler_inputs
from mcp_e2e import server, shutdown_suite_daemons


def check_counted_startup(work, level, data):
    host = HERE / "host-boundary"
    for own_startup in (False, True):
        variant = "program-startup" if own_startup else "default-startup"
        artifact = work / f"{variant}-O{level}"
        defines = ["-DLLMLANG_BOOTSTRAP_HOST_NO_ENTRY"] if own_startup else []
        subprocess.run([
            "cc", "-std=c11", "-D_POSIX_C_SOURCE=200809L", "-Wall", "-Wextra", "-Werror",
            f"-O{level}", *defines, host / "counted_host.c", host / "frame_process_io_probe.c",
            "-o", artifact,
        ], check=True, timeout=30)
        assert kernel(artifact, data) == data[:1]
        with open(os.devnull, "wb") as nonreadable:
            assert_status(artifact, 2, stdin=nonreadable, stdout=subprocess.PIPE)
        with open("/dev/full", "wb") as full:
            assert_status(artifact, 2, input=data, stdout=full)
        read_end, write_end = os.pipe()
        os.close(read_end)
        closed_pipe = 2 if own_startup else -signal.SIGPIPE
        try:
            # Popen restores SIGPIPE before exec so the default case exercises SIG_DFL.
            assert_status(artifact, closed_pipe, input=data, stdout=write_end, restore_signals=True)
        finally:
            os.close(write_end)
        print(f"C O{level} {variant}: stdin=2, full=2, closed pipe={closed_pipe}", flush=True)


def check_process_io(client, work):
    for dependency in ("builtin", "syscalls", "stdlib"):
        client.call("import_package", {"path": str(PACKAGES / dependency)})
    check_compiler_import(client)
    native = [
        client.call("build_package", {
            "snapshot_id": COMPILER_SNAPSHOT, "target": "linux-x86_64", "optimize": optimize,
        })["artifact"]
        for optimize in (False, True)
    ]
    compare_processes(work, *native)
    print("Authored v24 O0/O3: frame outputs matched, stdin=2, full=2, closed pipe=2", flush=True)
    data, _ = compiler_inputs()["scalar arithmetic"]
    for level in (0, 3):
        check_counted_startup(work, level, data)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("daemon", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as directory:
        work = Path(directory)
        try:
            with server(args.daemon.resolve(strict=True), work / "state") as client:
                check_process_io(client, work)
        finally:
            shutdown_suite_daemons()


if __name__ == "__main__":
    main()
