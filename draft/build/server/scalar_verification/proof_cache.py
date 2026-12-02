"""Local receipts for successful checks issued by this verifier."""

from functools import lru_cache
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import shutil
import sys
from tempfile import NamedTemporaryFile


def digest(value):
    return sha256(json.dumps(value, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def file_digest(path):
    with Path(path).open("rb") as source:
        checksum = sha256()
        for chunk in iter(lambda: source.read(1024 * 1024), b""):
            checksum.update(chunk)
    return checksum.hexdigest()


def tool_files(executable, managed=False):
    path = Path(executable).resolve()
    files = {path}
    if managed:
        # A .NET tool launcher is a shim. Include its managed payload and runtime.
        store = path.parent / ".store" / "boogie"
        files.update(item for item in store.rglob("*") if item.suffix in {".dll", ".json", ".so"})
        if path.with_suffix(".dll").is_file():
            files.update(item for item in path.parent.iterdir() if item.suffix in {".dll", ".json", ".so"})
        dotnet = shutil.which("dotnet")
        runtime = os.environ.get("DOTNET_ROOT_X64") or os.environ.get("DOTNET_ROOT")
        if runtime or dotnet:
            root = Path(runtime) if runtime else Path(dotnet).resolve().parent
            files.update(root.glob("host/fxr/*/libhostfxr.so"))
            files.update(root.glob("shared/Microsoft.NETCore.App/*/System.Private.CoreLib.dll"))
            files.update(root.glob("shared/Microsoft.NETCore.App/*/libcoreclr.so"))
    return {str(item): file_digest(item) for item in sorted(files) if item.is_file()}


@lru_cache(maxsize=1)
def z3_toolchain(z3):
    try:
        root = Path(z3.__file__).parent
        mappings = (line.split(maxsplit=5) for line in Path("/proc/self/maps").read_text().splitlines())
        libraries = {
            row[5] for row in mappings
            if len(row) == 6 and Path(row[5]).name.startswith("libz3.so")
        }
        if libraries:
            return [
                z3.get_full_version(), {path: file_digest(path) for path in sorted(libraries)},
                {path.name: file_digest(path) for path in sorted(root.glob("*.py"))},
            ]
    except OSError:
        pass
    return None


class VerifiedRows:
    def __init__(self, cache, toolchain):
        self.cache = cache
        self.toolchain = toolchain
        self.reused = 0

    @staticmethod
    def successful(rows):
        return isinstance(rows, list) and bool(rows) and all(
            isinstance(row, dict) and row.get("status") == "VERIFIED" for row in rows
        )

    def run(self, backend, inputs, check):
        if self.toolchain is None:
            return list(check())
        key = self.cache.key(backend, self.toolchain, inputs)
        receipt = self.cache.read(key)
        if receipt is not None and self.successful(receipt.get("rows")):
            self.reused += len(receipt["rows"])
            return receipt["rows"]
        rows = list(check())
        if self.successful(rows):
            self.cache.save(key, {"rows": rows})
        return rows


class ProofCache:
    def __init__(self, directory, scope, sources):
        self.directory = Path(directory)
        self.scope = digest([
            "llmlang-local-proof/v1", scope, platform.system(), platform.machine(),
            sys.version, file_digest("/proc/self/exe"), dict(os.environ),
            {str(path): file_digest(path) for path in sources},
        ])

    def key(self, backend, toolchain, inputs):
        return digest([self.scope, backend, toolchain, inputs])

    def read(self, key):
        try:
            receipt = json.loads((self.directory / key).read_bytes())
            proof = receipt["proof"]
            if receipt["digest"] == digest([key, proof]) and isinstance(proof, dict):
                return proof
        except (OSError, ValueError, TypeError, KeyError, RecursionError):
            pass
        return None

    def save(self, key, proof):
        temp_name = None
        try:
            self.directory.mkdir(mode=0o700, exist_ok=True)
            with NamedTemporaryFile(dir=self.directory, delete=False) as pending:
                temp_name = pending.name
                pending.write(json.dumps({"proof": proof, "digest": digest([key, proof])}).encode())
            os.replace(temp_name, self.directory / key)
        except OSError:
            if temp_name is not None:
                try:
                    Path(temp_name).unlink(missing_ok=True)
                except OSError:
                    pass
