"""Restore the four named builtin wrappers and exercise the Linux syscall ABI."""

import argparse
import os
from pathlib import Path
import resource
import signal
import subprocess
from tempfile import TemporaryDirectory

from unified_cycle_e2e import publish
from unified_duplicates_e2e import create, session
from unified_size_spelling_e2e import apply, digest, public_function
from unified_stdlib_byte_sequence_e2e import clean_git_package


SIGNATURE = ("(number: USize, arg0: USize, arg1: USize, arg2: USize, "
             "arg3: USize, arg4: USize, arg5: USize) -> I64")
BODY = "{ builtin__syscall(number, arg0, arg1, arg2, arg3, arg4, arg5) }"
TARGET = {"arch": "x86_64", "os": "linux"}
BUILD = {"target": "linux-x86_64", "package_name": "builtin"}
WRAPPERS = (
    ("trap", "() -> Never"),
    ("libc_thread_errno_slot", "() -> CMutPtr<I32>"),
    ("libc_task_errno_slot", "() -> CMutPtr<I32>"),
)


def exercise(server, work):
    with session(server, work / "author", "file") as client:
        workspace = create(client, "builtin")
        for key, body in (("swapped-operands", BODY.replace("arg0, arg1", "arg1, arg0")),
                          ("wrong-arity", BODY.replace(", arg5", "")),
                          ("exact", BODY)):
            operations = public_function("builtin", "syscall", SIGNATURE, body)
            operations[0].update(TARGET)
            operations[2].update(TARGET)
            if key == "exact":
                for name, signature in WRAPPERS:
                    wrapper = public_function("builtin", name, signature, f"{{ builtin__{name}() }}")
                    if name != "trap":
                        wrapper[0].update(TARGET)
                        wrapper[2].update(TARGET)
                    operations.extend(wrapper)
            changes = [{"op": "put_contract", "id": "plain", "rules": []}, *operations]
            result = apply(client, workspace, key, changes, succeeds=key == "exact")
            if key != "exact":
                assert "expected the exact registered tail call" in result["message"], result
        package = publish(client, result)
        pin = result["identities"]["syscall"]
        records = client.call("inspect_spg", {"package_name": "builtin", "mode": "raw"})["tables"]["functions"]
        row = records[pin]
        assert row["canonicalBody"] == BODY and row["canonicalTextVersion"] == 1
        tail = row["semanticBody"]["body"]["statements"][0]["value"]
        assert row["primitiveReference"] == tail["reference"]
        assert tail["arguments"] == [{"kind": "binding", "id": i} for i in range(7)]
        assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"])
        for name, _ in WRAPPERS:
            wrapper = records[result["identities"][name]]
            assert wrapper["canonicalBody"] == f"{{ builtin__{name}() }}"
            assert wrapper["canonicalTextVersion"] == 1
            tail = wrapper["semanticBody"]["body"]["statements"][0]
            assert tail["kind"] == ("discard" if name == "trap" else "return")
            assert wrapper["primitiveReference"] == tail["value"]["reference"]
            assert "arguments" not in tail["value"]
            assert wrapper["bodyHash"] == digest("llmlang-semantic-ast/v1", wrapper["semanticBody"])
        receipts = {level: client.call("build_package", {
            **BUILD, "optimize": bool(level), "expected_version_hash": package["version_hash"],
        })["build_inputs"] for level in (0, 3)}

    path = clean_git_package(work, package)
    with session(server, work / "cold", "sqlite") as client:
        assert client.call("inspect_spg", {})["packages"] == []
        restored = client.call("import_package", {"path": str(path)})
        assert restored["version_hash"] == package["version_hash"]
        assert client.call("inspect_spg", {"package_name": "builtin", "mode": "raw"})["tables"]["functions"] == records
        wrong = client.call("build_package", {**BUILD, "expected_version_hash": "f" * 64}, succeeds=False)
        assert wrong["code"] == "MissingDependency", wrong
        for level, receipt in receipts.items():
            built = client.call("build_package", {
                **BUILD, "optimize": bool(level), "expected_build_inputs": receipt,
            })
            assert built["build_inputs"] == receipt
            execute(work, built, level)
    print(f"Restored four named builtin wrappers including {pin} and ran Linux syscall O0/O3 controls")


def execute(work, built, level):
    exports = built["exports"]
    # The two errno slots are source operations instantiated in LLMLang callers.
    assert set(exports) == {"builtin.syscall", "builtin.trap"}, exports
    symbol = exports["builtin.syscall"]
    trap = exports["builtin.trap"]
    source = work / f"io_{level}.rs"
    source.write_text(f"""
use std::io::{{Read, Write}};
use std::net::Shutdown;
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixStream;

fn main() {{
    if std::env::args().nth(1).as_deref() == Some("trap") {{
        unsafe {{ llmlang_native::{trap}() }}
    }}
    let (own, mut peer) = UnixStream::pair().unwrap();
    let fd = own.as_raw_fd() as usize;
    let syscall = |number, a, b, c| {{
        unsafe {{ llmlang_native::{symbol}(number, a, b, c, 0, 0, 0) }}
    }};
    peer.write_all(b"abcdef").unwrap();
    peer.shutdown(Shutdown::Write).unwrap();
    let mut buffer = [b'!'; 8];
    let pointer = buffer.as_mut_ptr() as usize;
    assert_eq!(syscall(0, fd, pointer, 8), 6);
    assert_eq!(&buffer, b"abcdef!!");
    assert_eq!(syscall(0, fd, pointer, 8), 0);
    assert_eq!(&buffer, b"abcdef!!");
    let payload = b"XYZ";
    assert_eq!(syscall(1, fd, payload.as_ptr() as usize, 3), 3);
    let mut received = [0; 3];
    peer.read_exact(&mut received).unwrap();
    assert_eq!(&received, payload);
    assert_eq!(syscall(0, usize::MAX, pointer, 8), -9);
    assert_eq!(syscall(1, usize::MAX, payload.as_ptr() as usize, 3), -9);
}}
""", encoding="utf-8")
    executable = source.with_suffix("")
    compilation = subprocess.run([
        os.environ.get("RUSTC", "rustc"), "--edition=2021", "-C", f"opt-level={level}",
        str(source), "--extern", f"llmlang_native={built['artifact']}", "-o", str(executable),
    ], capture_output=True, timeout=60)
    assert compilation.returncode == 0, compilation.stderr.decode()
    subprocess.run([executable], check=True, timeout=10)
    def disable_core_dump():
        resource.setrlimit(resource.RLIMIT_CORE, (0, 0))

    aborted = subprocess.run([executable, "trap"], timeout=10, preexec_fn=disable_core_dump)
    assert aborted.returncode == -signal.SIGABRT, aborted.returncode


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-named-syscall-") as directory:
        exercise(args.server.resolve(strict=True), Path(directory))
