"""One offline qualification pass. Run from the pinned repository root."""
from hashlib import new
import json
import os
from pathlib import Path
import platform
import shutil
import signal
import subprocess
import sys
from time import monotonic_ns
import tomllib
from zipfile import ZipFile

STUDY = Path(__file__).resolve().parent
BASE = "023c590405e6527689e015389b48e3b2ae882f51"
SDK = "33212bb99a2bf003973d41106c7e8fe94208a12958ff601d4a476be379403c85a7dc9183a6ec64dfb44ded7102965be09f35add1758e68e9251bae7891d7b7bf"
BOOGIE = "f3efd91c962f680a771285860ca7550d6304bf543c31d4eccc353dc45a4a0469"
WHEEL = "794843e4946ade1561e40a75ffc1163b45d36b493fd6cc269ad1d6a65bddb8e5"
LOCK = "ea9db76288df58b696d713508d2745c8d8a7d12e8b1469bfe78a54035547f6aa"


def run(log, *args, timeout=15):
    start = monotonic_ns()
    call = {"argv": list(map(str, args))}
    log["commands"].append(call)
    try:
        result = subprocess.run(args, text=True, capture_output=True, timeout=timeout)
        call.update(exit=result.returncode, stderr=result.stderr)
        if args[0] == "cargo" and args[1] == "metadata":
            call["stdout_sha256"] = new("sha256", result.stdout.encode()).hexdigest()
        else:
            call["stdout"] = result.stdout
        result.check_returncode()
        return result.stdout.strip()
    finally:
        call["elapsed_ns"] = monotonic_ns() - start


def verify(log, path, expected=None, algorithm="sha256"):
    with path.open("rb") as stream:
        digest = new(algorithm)
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(block)
    actual = digest.hexdigest()
    log["digests"][str(path)] = actual
    assert run(log, algorithm + "sum", path).split()[0] == actual, path
    assert expected is None or expected == actual, path


def qualify(log, directory):
    os.environ.pop("LIBRARY_PATH", None)
    log["platform"] = platform.platform()
    log["python"] = sys.version
    assert (platform.system(), platform.machine()) == ("Linux", "x86_64")
    assert sys.version_info[:2] == (3, 12)
    assert Path(os.environ["CARGO_HOME"]).resolve() == directory / "cargo"
    log["revision"] = run(log, "git", "rev-parse", "HEAD")
    run(log, "git", "merge-base", "--is-ancestor", BASE, "HEAD")
    run(log, "git", "diff", "--exit-code", BASE, "--", "draft", STUDY / "run.py",
        STUDY / "audit.py", STUDY / "schedule.json", STUDY / "protocol.md")
    verify(log, Path(__file__).resolve())
    manifest = Path("draft/build/server/Cargo.toml")
    lock = manifest.with_name("Cargo.lock")
    verify(log, lock, LOCK)
    crates = [row for row in tomllib.loads(lock.read_text())["package"]
              if row.get("source", "").startswith("registry+")]
    assert len(crates) == 140
    for row in crates:
        filename = f"{row['name']}-{row['version']}.crate"
        archive, = (directory / "cargo/registry/cache").glob("*/" + filename)
        verify(log, archive, row["checksum"])
    verify(log, directory / "sdk.tar.gz", SDK, "sha512")
    package = directory / "boogie.3.5.5.nupkg"
    verify(log, package, BOOGIE)
    installed = directory / "boogie/.store/boogie/3.5.5/boogie/3.5.5"
    verify(log, installed / package.name, BOOGIE)
    with ZipFile(package) as source:
        payload = [name for name in source.namelist() if name.startswith("tools/") and not name.endswith("/")]
        assert len(payload) == 48
        for name in payload:
            assert source.read(name) == (installed / name).read_bytes(), name
    wheel, = directory.glob("z3_solver-4.13.3.0-*x86_64.whl")
    verify(log, wheel, WHEEL)
    with ZipFile(wheel) as source:
        binary, = [name for name in source.namelist() if name.endswith("/bin/z3")]
        assert source.read(binary) == (directory / "solver/bin/z3").read_bytes()
    for tool in ("rustc", "cargo", "rustup", "cc", "ar", "ld", "objcopy", "sha256sum",
                 "sha512sum", "dotnet", "boogie", "z3"):
        path = Path(shutil.which(tool)).resolve()
        log["tools"][tool] = str(path)
        verify(log, path)
        version = run(log, tool, "/version" if tool == "boogie" else "--version")
        if tool in ("cargo", "rustc"):
            assert version.startswith(tool + " 1.85.1 ")
        if tool == "dotnet":
            assert path == directory / "sdk/dotnet" and version == "8.0.428"
        if tool == "boogie":
            assert path == directory / "boogie/boogie" and "version 3.5.5.0," in version
        if tool == "z3":
            assert path == directory / "solver/bin/z3" and version == "Z3 version 4.13.3 - 64 bit"
    assert run(log, "rustup", "which", "rustc") == log["tools"]["rustc"]
    assert run(log, "cc", "-print-file-name=librtprobe.a") == "librtprobe.a"
    assert not Path("librtprobe.a").exists()
    metadata = run(log, "cargo", "metadata", "--locked", "--offline", "--format-version",
                   "1", "--manifest-path", manifest, timeout=45)
    assert json.loads(metadata)["resolve"]["root"]


def expired(*_):
    raise TimeoutError('offline qualification exceeded 120 seconds')


def main():
    if not __debug__ or len(sys.argv) != 3:
        raise SystemExit("python3 -B qualify.py ISOLATED_ROOT NEW_RECEIPT.json")
    start = monotonic_ns()
    log = dict(commands=[], digests={}, tools={}, qualified=False)
    with Path(sys.argv[2]).open("x") as dest:
        signal.signal(signal.SIGALRM, expired)
        signal.alarm(120)
        try:
            qualify(log, Path(sys.argv[1]).resolve())
            log["qualified"] = True
        except Exception as error:
            log["error"] = repr(error)
            raise
        finally:
            signal.alarm(0)
            log["elapsed_ns"] = monotonic_ns() - start
            json.dump(log, dest, indent=2)
            dest.write("\n")


if __name__ == "__main__":
    main()
