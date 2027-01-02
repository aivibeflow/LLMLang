"""Compare checked-in LLMLang copy behavior with two POSIX libc references."""

import argparse
import errno
from hashlib import sha256
import importlib.util
import json
import os
from pathlib import Path
import platform
import re
import resource
import signal
import stat
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
BASELINE = "a11b2835622dd619b0d11ae0bb140dd793632d5d"
sys.path.insert(0, str(ROOT / "draft" / "build" / "server" / "tests"))
from mcp_e2e import DRAFT, scope, server, shutdown_suite_daemons

PAYLOAD = (bytes(range(256)) + b"\0\xff\n") * 149
LIMIT = 8193
CASES = ("large", "empty", "exists", "missing-input", "missing-parent", "directory-input",
         "same-file", "hardlink", "size-limit", "size-limit-signal", "no-args")


def digest(data):
    return sha256(data).hexdigest()


def cap_size():
    resource.setrlimit(resource.RLIMIT_FSIZE, (LIMIT, LIMIT))


def cap_size_return_error():
    signal.signal(signal.SIGXFSZ, signal.SIG_IGN)
    cap_size()


def run_case(binary, work, name, native):
    """Materialize fixed independent inputs and compare exit and output state."""
    work.mkdir()
    input_path, destination = work / "input", work / "output"
    if name == "directory-input":
        input_path.mkdir()
    elif name != "missing-input":
        input_path.write_bytes(b"" if name == "empty" else PAYLOAD)
    if name == "missing-parent":
        destination = work / "absent" / "output"
    if name == "exists":
        destination.write_bytes(b"keep")
    if name == "same-file":
        destination = input_path
    if name == "hardlink":
        destination.hardlink_to(input_path)
    args = [] if name == "no-args" else [str(input_path), str(destination)]
    limit = {"size-limit": cap_size_return_error, "size-limit-signal": cap_size}.get(name)
    result = subprocess.run([binary, *args], cwd=work, capture_output=True, timeout=10,
                            umask=0o027, preexec_fn=limit)
    pattern = rb"Error: Kernel\(Errno\((\d+)\)\)\n" if native else rb"errno=(\d+)\n"
    code = re.fullmatch(pattern, result.stderr) if result.stderr else None
    assert not result.stderr or code, (name, result.stderr)
    failure = int(code[1]) if code else None
    target = destination.read_bytes() if destination.is_file() else None
    want = {
        "large": (0, None, PAYLOAD), "empty": (0, None, b""),
        "exists": (1, errno.EEXIST, b"keep"), "missing-input": (1, errno.ENOENT, None),
        "missing-parent": (1, errno.ENOENT, None), "directory-input": (1, errno.EISDIR, b""),
        "same-file": (1, errno.EEXIST, PAYLOAD), "hardlink": (1, errno.EEXIST, PAYLOAD),
        "size-limit": (1, errno.EFBIG, PAYLOAD[:LIMIT]),
        "size-limit-signal": (-signal.SIGXFSZ, None, PAYLOAD[:LIMIT]), "no-args": (2, None, None),
    }[name]
    assert (result.returncode, failure, target) == want, (name, result, failure, target and len(target))
    assert not result.stdout
    if input_path.is_file():
        assert input_path.read_bytes() == (b"" if name == "empty" else PAYLOAD)
    mode = stat.S_IMODE(destination.stat().st_mode) if target is not None else None
    if name in ("large", "empty", "directory-input", "size-limit", "size-limit-signal"):
        assert mode == 0o600
    return {
        "case": name, "exit": result.returncode, "errno": failure, "stderr": result.stderr.decode(),
        "output_mode": mode, "output_bytes": len(target) if target is not None else None,
        "output_sha256": digest(target) if target is not None else None,
        "same_inode_as_input": input_path.is_file() and destination.is_file() and input_path.samefile(destination),
    }


def build_native(binary, work, builds):
    """Import exact package dependencies and build the documented native example."""
    packages = DRAFT / "packages"
    example = DRAFT / "examples" / "0005-syscall-copy"
    with server(binary, work / "llmlang-state") as client:
        for source in (*(packages / name for name in ("builtin", "syscalls", "darwin_io", "stdlib", "libc")),
                       example):
            imported = client.call("import_package", {"path": str(source)})
        snapshot = imported["snapshot_id"]
        assert snapshot == json.loads((example / "package.json").read_text())["snapshot_id"]
        workspace = client.call("open_workspace", {"snapshot_id": snapshot})
        verification = client.call("verify_workspace", scope(workspace))["report"]
        for opt in (False, True):
            output = client.call("build_package", {"snapshot_id": snapshot, "target": "linux-x86_64",
                                                 "optimize": opt})
            assert output["verification_status"] == "unchecked"
            builds[f"llmlang-O{3 if opt else 0}"] = (Path(output["artifact"]), True)
    return snapshot, verification


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda p: Path(p).resolve())
    parser.add_argument("--musl-root", type=Path, required=True)
    parser.add_argument("--scratch", type=Path, default=Path("/tmp"))
    args = parser.parse_args()
    library_study = HERE.parent / "POSIX-CROSS-LIBC-01" / "run.py"
    spec = importlib.util.spec_from_file_location("posix_cross_libc", library_study)
    libc = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(libc)
    args.cc, args.readelf = "gcc", "readelf"
    with TemporaryDirectory(dir=args.scratch, prefix="llmlang-copy-") as root:
        work = Path(root)
        builds = {}
        specs, musl, specs_digest = libc.musl_specs(args.musl_root, work)
        glibc = Path(libc.invoke(["gcc", "-print-file-name=libc.a"], work).strip())
        for name, archive, flags in (("glibc", glibc, ()), ("musl", musl, (f"-specs={specs}",))):
            for opt in (0, 2):
                builds[f"{name}-O{opt}"] = (libc.checked_binary(args, work, name, archive, flags, HERE, opt), False)
        try:
            snapshot, verification = build_native(args.server, work, builds)
            rows = {
                name: {"artifact_sha256": libc.digest(binary), "cases": [
                    run_case(binary, work / f"{name}-{case}", case, native) for case in CASES
                ]}
                for name, (binary, native) in builds.items()
            }
        finally:
            shutdown_suite_daemons()
        first = rows["glibc-O0"]["cases"]
        assert all(all({k: v for k, v in obs.items() if k != "stderr"}
                       == {k: v for k, v in reference.items() if k != "stderr"}
                       for obs, reference in zip(route["cases"], first, strict=True))
                   for route in rows.values())
        print(json.dumps({
            "schema": "llmlang-posix-copy-differential/1", "baseline": BASELINE,
            "source_sha256": {name: libc.digest(HERE / name) for name in ("run.py", "probe.c")},
            "server_sha256": libc.digest(args.server), "snapshot": snapshot, "verification": verification,
            "kernel": platform.release(), "machine": platform.machine(), "python": platform.python_version(),
            "compiler": libc.invoke(["gcc", "--version"], work).splitlines()[0],
            "link_reader": libc.invoke(["readelf", "--version"], work).splitlines()[0],
            "filesystem": libc.invoke(["stat", "-f", "-c", "%T", root], work).strip(),
            "libcs": {"glibc_archive_sha256": libc.digest(glibc), "glibc": os.confstr("CS_GNU_LIBC_VERSION"),
                      "musl_archive_sha256": libc.digest(musl), "musl_specs_sha256": specs_digest},
            "payload_sha256": digest(PAYLOAD), "payload_bytes": len(PAYLOAD), "file_size_limit_bytes": LIMIT,
            "rows": rows,
        }, indent=2))


if __name__ == "__main__":
    main()
