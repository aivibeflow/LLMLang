"""Compile the adapter against an actual MCP-selected Linux package."""
import json
import select
from pathlib import Path
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
DRAFT = HERE.parents[3] / "draft"
sys.path.insert(0, str(DRAFT / "build/server/tests"))
from mcp_e2e import server, shutdown_suite_daemons


def harness(build):
    package = DRAFT / "packages/stdlib"

    def rows(table):
        return json.loads((package / f"{table}.json").read_text())

    selected, = (row["structImplHash"] for row in rows("structure_bindings")
                 if row["name"] == "stdlib.File" and
                 (row["arch"], row["os"]) == ("x86_64", "linux"))
    symbols = {name: build["exports"]["stdlib.io." + name]
               for name in ("stdin", "read", "read_exact", "close")}
    symbols["File"] = "Record_" + selected
    transfer, = (row["structImplHash"] for row in rows("structures")
                 if row["canonicalDeclaration"]["name"] == "stdlib.TransferError")
    symbols["TransferError"] = "Record_" + transfer
    for row in rows("constants"):
        if row["name"] in ("stdlib.IoError", "stdlib.ReadOutcome"):
            symbols[row["name"].split(".")[1]] = "Constant_" + row["constantHash"]
    source = ["#![allow(dead_code, unexpected_cfgs)]", "mod native {"]
    source.extend(f"pub use llmlang_native::{symbol} as {name};"
                  for name, symbol in symbols.items())
    source.append("}")
    for name in ("read_quota", "mediated_read", "provider"):
        path = (HERE if name == "provider" else DRAFT / "src/server") / f"{name}.rs"
        source.append(f"#[path = {json.dumps(str(path))}] mod {name};")
    scheduler = DRAFT / "src/server/native_local_tasks.rs"
    source.append(f"include!({json.dumps(str(scheduler))});")
    source.append("use __llmlang_local_tasks as runtime;")
    source.append((HERE / "controls.rs").read_text())
    return "\n".join(source)


def check(executable, tmp):
    try:
        with server(executable, tmp / "state", timeout=90) as client:
            for package in ("builtin", "syscalls", "darwin_io", "stdlib"):
                selected = client.call("import_package", {
                    "path": str(DRAFT / "packages" / package)})
            build = client.call("build_package", {
                "snapshot_id": selected["snapshot_id"], "target": "linux-x86_64"})
            src = tmp / "check.rs"
            src.write_text(harness(build))
            binary = tmp / "check"
            subprocess.run(["rustc", "--edition=2021", "--extern",
                            "llmlang_native=" + build["artifact"], str(src),
                            "-o", str(binary)], check=True, timeout=60)
    finally:
        shutdown_suite_daemons()

    # The inherited open description is shared. No provider accounting API
    # participates in this assertion about actual descriptor movement.
    with tempfile.TemporaryFile(buffering=0) as file:
        file.write(b"\0q\xffXY")
        file.seek(0)
        subprocess.run([binary, "file"], stdin=file, check=True, timeout=10)
        assert file.tell() == 5
    for action in ("claim", "discard"):
        # Keep the pipe open after a short prefix. Release only when the
        # owner has cancelled the child and checked the outstanding hold.
        with subprocess.Popen([binary, action], stdin=subprocess.PIPE,
                              stdout=subprocess.PIPE) as proc:
            try:
                proc.stdin.write(b"ab")
                proc.stdin.flush()
                assert select.select([proc.stdout], [], [], 5)[0]
                assert proc.stdout.readline() == b"release\n"
                proc.stdin.close()
                assert proc.wait(timeout=5) == 0
            finally:
                if proc.poll() is None:
                    proc.kill()


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("assertions required")
    with tempfile.TemporaryDirectory() as directory:
        check(str(Path(sys.argv[1]).resolve()), Path(directory))
    print("stdlib delivery controls passed")
