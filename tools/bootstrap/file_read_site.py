"""Unchecked selected open/read/close observations. No new SPG operation."""
from pathlib import Path
from hashlib import sha256
import subprocess

from regenerate_linux_io import compile_witness
from check_memory_read_exact import ERROR, OUTCOME


def observe_file(work, built, level):
    imports = "".join(f"use restored::{built['exports']['stdlib.io.' + name]} as {name};\n"
                      for name in ("open", "read", "close"))
    imports += f"use restored::{{Constant_{ERROR} as Cause, Constant_{OUTCOME} as Outcome}};\n"
    source = imports + Path(__file__).with_suffix(".rs").read_text()
    exe = compile_witness(work, built, f"O{level}", "site", source)
    path = work / "site-data"
    trace = work / "site.trace"
    results = {}

    def run(name, data, count, disposition, expected, inject=None):
        path.write_bytes(data)
        args = ["strace", "-qq", "-yy", "-e", "trace=read,close", "-o", str(trace)]
        if inject:
            args += ["-e", f"inject=read:error={inject}:when={index}"]
        value = subprocess.check_output([*args, exe, path, str(count), disposition], text=True, timeout=15)
        assert value.strip() == expected, (name, value)
        calls = trace.read_text().splitlines()
        selected = [line for line in calls if f"<{path}>" in line]
        assert len([x for x in selected if x.startswith("close(")]) == 1, selected
        reads = [line for line in calls if line.startswith("read(")]
        indices = [i for i, line in enumerate(reads, 1) if line in selected]
        assert sum("INJECTED" in line for line in selected) == int(bool(inject))
        results[name] = [expected, len(indices), disposition]
        return indices

    assert not run("empty", b"abcdef", 0, "drop", "complete 0 0")
    assert len(run("complete", b"abcdef", 6, "close", "complete 6 0")) == 1
    assert len(run("eof", b"", 6, "drop", "eof 0 0")) == 1
    _, index = run("short", b"ab", 6, "close", "eof 2 0")
    assert len(run("retry", b"ab", 6, "drop", "eof 2 1", "EINTR")) == 3
    assert len(run("terminal", b"ab", 6, "close", "error 2 0", "EIO")) == 2
    return dict(status="unchecked", source=sha256(source.encode()).hexdigest(), cases=results)
