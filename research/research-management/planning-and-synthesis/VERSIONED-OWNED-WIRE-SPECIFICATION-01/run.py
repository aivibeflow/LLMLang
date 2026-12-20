"""Build a fixed C ABI boundary and execute the preregistered compatibility matrix."""

import argparse
from hashlib import sha256
from itertools import product
import json
import os
from pathlib import Path
import platform
import re
import subprocess
from tempfile import TemporaryDirectory


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
PROVIDER = "libowned_wire_fixture.so"
NUMBER_FIELDS = {"provider", "settlement", "settled_token", "owner_before", "owner_after",
                 "cleanup", "owner_after_recovery"}


def command(*argv, env=None, cwd=HERE, check=True):
    return subprocess.run(argv, cwd=cwd, env=env, capture_output=True, text=True, check=check, timeout=30)


def identity(path):
    body = Path(path).read_bytes()
    return {"bytes": len(body), "sha256": sha256(body).hexdigest()}


def build(options, work):
    """Compile the independently selected providers and one unchanged consumer."""
    library_dirs = {}
    for number in PROTOCOL["providers"]:
        directory = work / f"v{number}"
        directory.mkdir()
        command(options.gcc, "-std=c17", "-O2", "-fPIC", "-shared", "-Wall", "-Wextra", "-Werror",
                f"-DAPI_VERSION={number}", f"-Wl,-soname,{PROVIDER}", "-Wl,-z,defs",
                "provider.c", "-o", directory / PROVIDER)
        library_dirs[number] = directory
    binary = work / "wire-client"
    result = command(options.rustc, "--edition=2021", "--crate-name", "wire_client",
                     "-C", "opt-level=2", "-C", f"linker={options.gcc}", "-C", "debuginfo=0",
                     f"--remap-path-prefix={work}=/fixture-build", "-L", f"native={library_dirs[1]}",
                     "-l", "dylib=owned_wire_fixture", "client.rs", "-o", binary)
    assert not result.stderr
    arrays = command(options.readelf, "-dW", binary).stdout
    used = re.findall(r"\(NEEDED\).*\[([^]]+)\]", arrays)
    assert PROVIDER in used and "(RUNPATH)" not in arrays and "(RPATH)" not in arrays
    exported = {}
    for version, path in library_dirs.items():
        output = command(options.readelf, "-sW", path / PROVIDER).stdout
        exported[version] = sorted(set(re.findall(r"GLOBAL\s+DEFAULT\s+\d+\s+(fixture_\w+)", output)))
    assert exported[1] == exported[2] == ["fixture_emit", "fixture_probe", "fixture_revision", "fixture_settle"]
    env = environment(library_dirs[1])
    linked = command("/usr/bin/ldd", binary, env=env).stdout
    paths = {label: path for label, path in re.findall(r"([^\s]+) => (/\S+) \(", linked)}
    assert paths.pop(PROVIDER) == str(library_dirs[1] / PROVIDER)
    interpreter, = re.findall(r"\[Requesting program interpreter: ([^\]]+)\]",
                              command(options.readelf, "-lW", binary).stdout)
    return binary, library_dirs, {
        "client": identity(binary),
        "providers": {version: identity(path / PROVIDER) for version, path in library_dirs.items()},
        "needed": used,
        "exports": exported,
        "interpreter": {"path": interpreter, **identity(interpreter)},
        "linked_system": {key: identity(path) for key, path in sorted(paths.items())},
    }


def environment(path):
    """Allow only the selected test library in the search override."""
    return {**os.environ, "LC_ALL": "C", "LD_PRELOAD": "", "LD_AUDIT": "", "LD_LIBRARY_PATH": str(path)}


def execute(binary, location, fixture, fields):
    version, request, token, transport, policy = fields
    result = command(binary, fixture, request, str(token), transport, policy, env=environment(location))
    assert not result.stderr
    parsed = dict(row.split("=", 1) for row in result.stdout.splitlines())
    assert parsed.pop("loaded") == str(location / PROVIDER)
    observed = {key: int(value) if key in NUMBER_FIELDS else value for key, value in parsed.items()}
    assert observed["provider"] == version
    return dict(request=request, token=token, transport=transport, policy=policy, **observed)


def main(options):
    prior = PROTOCOL["previous_source_evidence"]
    pinned = command("git", "show", f'{PROTOCOL["baseline"]}:{prior}', cwd=ROOT).stdout.encode()
    assert pinned == (ROOT / prior).read_bytes()
    assert platform.machine() == "x86_64"
    tool_paths = {"rustc": options.rustc, "gcc": options.gcc, "readelf": options.readelf}
    with TemporaryDirectory(prefix="llmlang-wire-specification-", dir=options.scratch) as scratch:
        work = Path(scratch)
        binary, dirs, artifact = build(options, work)
        fixture = work / "private-readonly-payload"
        data = b"fixture owner\n"
        fixture.write_bytes(data)
        fixture.chmod(0o400)
        rows = []
        for fields in product(PROTOCOL["providers"], PROTOCOL["requests"], PROTOCOL["wire"]["tokens"],
                              PROTOCOL["transports"], PROTOCOL["policies"]):
            rows.append(execute(binary, dirs[fields[0]], fixture, fields))
        assert fixture.read_bytes() == data
        empty = work / "unavailable"
        empty.mkdir()
        omitted = command(binary, fixture, "released", "291", "identity", "closed",
                          env=environment(empty), check=False)
        assert omitted.returncode == 127 and not omitted.stdout and PROVIDER in omitted.stderr
    print(json.dumps({
        "baseline": PROTOCOL["baseline"],
        "protocol_sha256": identity(HERE / "protocol.json")["sha256"],
        "prior_source_evidence": identity(ROOT / prior),
        "tools": {name: {**identity(path), "version": command(path, "--version").stdout.splitlines()[0]}
                  for name, path in tool_paths.items()},
        "host": {"machine": platform.machine(), "kernel": platform.release(), "python": platform.python_version()},
        "inputs": {name: identity(HERE / name) for name in ("client.rs", "provider.c")},
        "artifacts": artifact,
        "missing_library": {"exit": omitted.returncode, "stdout_bytes": len(omitted.stdout), "soname": PROVIDER},
        "payload_sha256": sha256(data).hexdigest(),
        "rows": rows,
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rustc", required=True, type=Path)
    parser.add_argument("--gcc", default=Path("/usr/bin/gcc"), type=Path)
    parser.add_argument("--readelf", default=Path("/usr/bin/readelf"), type=Path)
    parser.add_argument("--scratch", default=Path("/dev/shm"), type=Path)
    main(parser.parse_args())
