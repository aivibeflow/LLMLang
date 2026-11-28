"""Check finite byte-level observations on an explicitly selected executable."""

import contextlib
import json
from pathlib import Path
import os
import resource
import signal
import subprocess
import sys
import tempfile


def limit_output():
    resource.setrlimit(resource.RLIMIT_FSIZE, (1024 * 1024, 1024 * 1024))


def observe(artifact, case):
    with tempfile.TemporaryDirectory(prefix="llmlang-process-case-") as directory:
        with contextlib.ExitStack() as stack:
            captured = stack.enter_context(tempfile.TemporaryFile())
            errors = stack.enter_context(tempfile.TemporaryFile())
            stdin = stack.enter_context(tempfile.TemporaryFile())
            stdin.write(bytes.fromhex(case["stdin"]))
            stdin.seek(0)
            sink = case["stdout_sink"]
            if sink == "capture":
                stdout = captured
            elif sink == "full":
                stdout = stack.enter_context(open("/dev/full", "wb"))
            else:
                read_fd, write_fd = os.pipe()
                os.close(read_fd)
                stdout = stack.enter_context(os.fdopen(write_fd, "wb"))
            with subprocess.Popen(
                [os.fsencode(artifact), *(bytes.fromhex(arg) for arg in case["args"])],
                stdin=stdin, stdout=stdout, stderr=errors, cwd=directory, env={},
                preexec_fn=limit_output, start_new_session=True,
            ) as child:
                try:
                    code = child.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    return {"status": "TIMEOUT"}
                finally:
                    with contextlib.suppress(ProcessLookupError):
                        os.killpg(child.pid, signal.SIGKILL)
            stdout_bytes = None
            if sink == "capture":
                captured.seek(0)
                stdout_bytes = captured.read().hex()
            errors.seek(0)
            return {"stdout": stdout_bytes, "stderr": errors.read().hex(), "exit": code}


def check(artifact, obligation):
    case = obligation["case"]
    actual = observe(artifact, case)
    status = actual.get("status")
    if status is None:
        expected = case["exit"]
        code = actual["exit"]
        exit_ok = (
            code > 0 or (case["stdout_sink"] == "broken_pipe" and code == -signal.SIGPIPE)
        ) if expected == "nonzero" else code == expected
        streams_ok = all(case.get(key) is None or case[key] == actual[key]
                         for key in ("stdout", "stderr"))
        status = "PASSED" if exit_ok and streams_ok else "FAILED"
    return {**obligation, "status": status, "observed": actual}


def main():
    artifact = Path(sys.argv[1]).resolve()
    print(json.dumps([check(artifact, case) for case in json.load(sys.stdin)], separators=(",", ":")))


if __name__ == "__main__":
    main()
