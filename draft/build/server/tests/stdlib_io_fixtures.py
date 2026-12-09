"""Runtime checks for stdlib I/O fixtures."""

import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryFile


def check_stdio_fixture(executable):
    for payload in (bytes(range(256)) * 137, b""):
        result = subprocess.run([executable, "--stdio"], input=payload, capture_output=True, timeout=10)
        assert (result.returncode, result.stdout, result.stderr) == (0, payload, b"diagnostic\n"), result

    if sys.platform == "linux":
        with TemporaryFile() as shared:
            # This extra inheritable descriptor must survive the fixture's exec.
            control = os.dup(shared.fileno())
            try:
                result = subprocess.run([executable, "--stdio-close-on-exec", str(control)],
                                        stdin=shared, stdout=shared, stderr=shared,
                                        pass_fds=(control,), timeout=10)
            finally:
                os.close(control)
            shared.seek(0)
            assert result.returncode == 0, (result, shared.read())

        with TemporaryFile() as shared:
            shared.write(b"ABCD--")
            shared.seek(1)
            result = subprocess.run([executable, "--stdio-shared-position"], stdin=shared, stdout=shared,
                                    stderr=subprocess.PIPE, timeout=10)
            assert (result.returncode, result.stderr) == (0, b""), result
            assert shared.tell() == 6
            shared.seek(0)
            assert shared.read() == b"ABCxy-"

        for eof in (False, True):
            read_end, write_end = os.pipe2(os.O_NONBLOCK)
            with os.fdopen(read_end, "rb") as reader, os.fdopen(write_end, "wb", buffering=0) as writer:
                writer.write(b"\x00\xff")
                # Leaving the writer open makes the empty pipe return EAGAIN.
                if eof:
                    writer.close()
                case = "--stdin-eof" if eof else "--stdin-would-block"
                result = subprocess.run([executable, case], stdin=reader, capture_output=True, timeout=10)
                assert (result.returncode, result.stdout, result.stderr) == (0, b"", b""), (case, result)

    read_end, write_end = os.pipe()
    path_only = os.open("/dev/null", os.O_PATH) if hasattr(os, "O_PATH") else None
    try:
        cases = [("stdin", write_end), ("stdout", read_end), ("stderr", read_end)]
        if path_only is not None:
            cases.append(("stdin", path_only))
        for name, descriptor in cases:
            result = subprocess.run([executable, f"--invalid-{name}"], **{name: descriptor}, timeout=10)
            assert result.returncode == 0, (name, result)
    finally:
        os.close(read_end)
        os.close(write_end)
        if path_only is not None:
            os.close(path_only)


def check_mediated_sync_read(artifact, exports, aliases, work, opt_level):
    """Exercise scoped delivery using the published Linux read_exact export."""
    fixtures = Path(__file__).with_name("fixtures")
    server = Path(__file__).resolve().parents[3] / "src" / "server"
    harness = work / "mediated_sync_read.rs"
    imports = [f"use llmlang_native::{exports[name]} as {name};" for name in ("open", "read_exact", "close")]
    imports.extend(
        f"use llmlang_native::{aliases[name]} as {name};"
        for name in ("File", "FileAccess", "FileCreation", "IoError", "OpenOptions")
    )
    modules = [
        f"#[allow(dead_code)]\n#[path = {json.dumps(str(server / (name + '.rs')))}]\nmod {name};"
        for name in ("read_quota", "mediated_read", "live_lease")
    ]
    modules.append(
        "#[allow(dead_code, unexpected_cfgs)]\nmod managed_executor {\n"
        f"include!({json.dumps(str(server / 'native_local_tasks.rs'))});\n"
        "pub(super) use self::__llmlang_local_tasks::{task_cancel, task_cancel_new, "
        "task_completion, task_completion_wait, task_current_cancel_requested, "
        "task_offload_i64, task_run_cancellable_pair_i64, "
        "task_run_movable_pair_i64, task_run_pair_i64, task_switch_worker, task_yield, "
        "task_cancel_movable_child_i64, task_completion_is_ready, task_movable_child_completion, "
        "task_run_movable_scope_i64, task_submit_movable_child_i64, task_take_movable_result_i64, TaskCompletion};\n}"
    )
    harness.write_text("\n".join([
        *imports, *modules,
        (fixtures / "mediated_sync_read.rs").read_text(),
        (fixtures / "managed_live_lease.rs").read_text(),
        (fixtures / "movable_live_lease.rs").read_text(),
    ]))
    executable = work / "mediated_sync_read"
    subprocess.run([
        os.environ["LLMLANG_REAL_RUSTC"], "--edition=2021", "--test", "--cfg", "llmlang_managed_read_fixture",
        "-C", f"opt-level={opt_level}",
        "--extern", f"llmlang_native={artifact}", harness, "-o", executable,
    ], check=True, timeout=40)
    (work / "mediated-input").write_bytes(b"\x00\xffABC")
    subprocess.run([executable, "--skip", "managed_executor::"], cwd=work, check=True, timeout=10)
