"""Runtime checks for stdlib I/O fixtures."""

import json
import os
from pathlib import Path
import subprocess


def check_stdio_fixture(executable):
    for payload in (bytes(range(256)) * 137, b""):
        result = subprocess.run([executable, "--stdio"], input=payload, capture_output=True, timeout=10)
        assert (result.returncode, result.stdout, result.stderr) == (0, payload, b"diagnostic\n"), result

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
    imports = [f"use llmlang_native::{exports[name]} as {name};" for name in ("open", "read_exact")]
    imports.extend(
        f"use llmlang_native::{aliases[name]} as {name};"
        for name in ("File", "FileAccess", "FileCreation", "IoError", "OpenOptions")
    )
    modules = [
        f"#[allow(dead_code)]\n#[path = {json.dumps(str(server / (name + '.rs')))}]\nmod {name};"
        for name in ("read_quota", "mediated_read")
    ]
    harness.write_text("\n".join([*imports, *modules, (fixtures / "mediated_sync_read.rs").read_text()]))
    executable = work / "mediated_sync_read"
    subprocess.run([
        os.environ["LLMLANG_REAL_RUSTC"], "--edition=2021", "--test", "-C", f"opt-level={opt_level}",
        "--extern", f"llmlang_native={artifact}", harness, "-o", executable,
    ], check=True, timeout=40)
    (work / "mediated-input").write_bytes(b"\x00\xffABC")
    subprocess.run([executable], cwd=work, check=True, timeout=10)
