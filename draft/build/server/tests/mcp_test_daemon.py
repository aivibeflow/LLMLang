"""Start an isolated HTTP server for MCP integration tests."""

from contextlib import contextmanager
import os
import secrets
import selectors
import subprocess
import tempfile


@contextmanager
def daemon(executable, *args, env=None, shutdown_timeout=10, startup_timeout=10):
    token = secrets.token_urlsafe(32)
    env = {**(os.environ if env is None else env), "LLMLANG_MCP_TOKEN": token}
    command = [executable, "--daemon", "--listen", "127.0.0.1:0", *args]
    with tempfile.TemporaryFile(mode="w+t") as stdout:
        with subprocess.Popen(command, env=env, stdin=subprocess.DEVNULL, stdout=stdout,
                              stderr=subprocess.PIPE, text=True) as process:
            try:
                with selectors.DefaultSelector() as selector:
                    selector.register(process.stderr, selectors.EVENT_READ)
                    assert selector.select(startup_timeout), "Daemon did not report readiness"
                    startup = process.stderr.readline().strip()
                prefix = "llmlang-server: listening on "
                assert startup.startswith(prefix), startup
                yield startup.removeprefix(prefix), token
            finally:
                process.terminate()
                try:
                    _, stderr = process.communicate(timeout=shutdown_timeout)
                except subprocess.TimeoutExpired:
                    process.kill()
                    process.communicate()
                    raise
            assert process.returncode == 0, (process.returncode, stderr)
        stdout.seek(0)
        assert stdout.read() == ""
