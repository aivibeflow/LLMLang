"""Replay the actual shipped length migration and a common process oracle."""

import argparse
from hashlib import sha256
from io import BytesIO
import json
import os
from pathlib import Path
import platform
import subprocess
import sys
import tarfile
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
MIGRATION = "3030a92c"
PATHS = ("draft/packages/builtin", "draft/packages/syscalls", "draft/examples/0009-syscall-hello-world")
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from mcp_e2e import TestSession, connect_http, daemon


def commit(revision):
    """Resolve the historic Git commit that supplied the exact package tree."""
    return subprocess.check_output(["git", "rev-parse", revision], text=True).strip()


def archive(revision, directory):
    """Extract and hash the exact three tracked package directories."""
    payload = subprocess.check_output(["git", "archive", revision, "--", *PATHS])
    with tarfile.open(fileobj=BytesIO(payload)) as tar:
        tar.extractall(directory, filter="data")
    files = {p.relative_to(directory).as_posix(): sha(p) for p in sorted(directory.rglob("*")) if p.is_file()}
    item = directory / PATHS[-1]
    function, = json.loads((item / "functions.json").read_text())
    manifest = json.loads((item / "manifest.json").read_text())
    snapshot = json.loads((item / "package.json").read_text())["snapshot_id"]
    return {"revision": revision, "exact_file_count": len(files),
            "file_manifest_sha256": sha256(json.dumps(files, sort_keys=True).encode()).hexdigest(),
            "function": function, "dependencies": manifest["dependencies"], "snapshot": snapshot}


def sha(path):
    """Return the exact source or tool identity used by this fixture."""
    return sha256(path.read_bytes()).hexdigest()


def oracle(path):
    """Run the same stdout, stderr and full-device cases for each executable."""
    success = subprocess.run([str(path)], capture_output=True, check=False, timeout=10)
    assert (success.returncode, success.stdout, success.stderr) == (0, b"Hello, world!\n", b""), success
    with open("/dev/full", "wb") as full:
        failure = subprocess.run([str(path)], stdout=full, stderr=subprocess.PIPE, check=False, timeout=10)
    assert (failure.returncode, failure.stderr) == (1, b""), failure
    return {"stdout": success.stdout.decode(), "exit": success.returncode, "full_exit": failure.returncode}


def package(binary, root, state, expected, can_build):
    """Import the entire archived closure before observing the native result."""
    with daemon(binary, "--state-store", "memory", "--state-dir", state) as (url, token), \
            connect_http(url, token=token, timeout=100) as transport:
        client = TestSession(transport, state)
        imports = [client.call("import_package", {"path": str(root / pkg)}) for pkg in PATHS]
        assert imports[-1]["snapshot_id"] == expected
        result = client.call("build_package", {"snapshot_id": expected, "target": "linux-x86_64", "optimize": False},
                             succeeds=can_build)
        return {"imports": [row["snapshot_id"] for row in imports],
                "observation": oracle(Path(result["artifact"])) if can_build else
                               {"code": result["code"], "message": result["message"]}}


def compile_and_run(options, work):
    """Run authored language equivalents on both sides of a length API change."""
    results = {}
    for step in ("before", "after"):
        output = work / "out"
        cxx_flag = ("-DMIGRATED",) if step == "after" else ()
        rust_flag = ("--cfg", "migrated") if step == "after" else ()
        go_text = (HERE / "hello.go").read_text()
        if step == "after":
            go_text = go_text.replace("byteLength(message)", "len(message)")
        translated = work / "hello.go"
        translated.write_text(go_text)
        builds = {
            "C++": (options.cxx, "-std=c++17", "-O2", *cxx_flag, HERE / "hello.cc", "-o", output),
            "Rust": (options.rustc, "--edition=2021", "-C", "opt-level=2", *rust_flag, HERE / "hello.rs", "-o", output),
            "Go": (options.go, "build", "-trimpath", "-o", output, translated),
        }
        profile = {}
        for language, command in builds.items():
            env = os.environ | {"GOENV": "off", "GOTOOLCHAIN": "local", "CGO_ENABLED": "0"}
            subprocess.run(list(map(str, command)), check=True, cwd=work, env=env, capture_output=True, timeout=90)
            profile[language] = oracle(output)
        results[step] = profile
    return results


def main():
    """Join actual package migration with independently authored matched process cases."""
    parser = argparse.ArgumentParser(description=__doc__)
    for tool in ("historical", "current", "cxx", "rustc", "go"):
        parser.add_argument(tool, type=lambda value: Path(value).absolute())
    options = parser.parse_args()
    revisions = {"before": commit(MIGRATION + "^"), "after": commit(MIGRATION)}
    with TemporaryDirectory(prefix="llmlang-length-migration-") as scratch:
        work = Path(scratch)
        package_rows = {name: archive(revision, work / name) for name, revision in revisions.items()}
        before = package_rows["before"]["function"]
        after = package_rows["after"]["function"]
        assert before["canonicalBody"].count("builtin::len") == 2
        assert before["canonicalBody"].replace("builtin::len", "slice::len") == after["canonicalBody"]
        assert before["providedContractHash"] == after["providedContractHash"] and before["implHash"] != after["implHash"]
        native = {}
        for label, binary, step, can_build in (
            ("historical_before", options.historical, "before", True),
            ("current_before_refused", options.current, "before", False),
            ("current_after", options.current, "after", True),
        ):
            native[label] = package(binary, work / step, work / label, package_rows[step]["snapshot"], can_build)
        assert native["current_before_refused"]["observation"] == {
            "code": "MissingImplementation", "message": "builtin__len has been retired. Use slice::len",
        }
        matches = compile_and_run(options, work)
    print(json.dumps({"python": platform.python_version(), "kernel": platform.release(),
                      "tools_sha256": {name: sha(path) for name, path in vars(options).items()},
                      "source_sha256": {path.name: sha(path) for path in (
                          Path(__file__), HERE / "hello.go", HERE / "hello.rs", HERE / "hello.cc")},
                      "historical_packages": package_rows, "toolchain": native, "language_controls": matches}, indent=2))


if __name__ == "__main__":
    main()
