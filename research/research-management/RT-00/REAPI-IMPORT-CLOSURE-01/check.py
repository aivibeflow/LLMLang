"""Recover and independently compile the exact pinned REAPI descriptor import closure."""

import argparse
import base64
from collections import Counter
from hashlib import sha1, sha256
import json
from importlib.metadata import version
from pathlib import Path
import platform
import re
import subprocess
import tarfile
from tempfile import TemporaryDirectory
from zipfile import ZipFile

from google.protobuf.descriptor_pb2 import FileDescriptorSet

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
LOCAL_PIN = "5b6da0d4791c625e167ed3740517958f8c27f7a8"
REMOTE_PIN = "e0c0554bfc8a37abf336c3e78070684367738e1d"
GOOGLE_PIN = "c0fcb35628690e9eb15dcefae41c651c67cd050b"
PROTOBUF_PIN = "edaa823d8b36a8656d7b2b9241b7d0bfe50af878"
GOOGLE_VERSION = "0.0.0-20260130-c0fcb356"
PROTOBUF_VERSION = "33.4"
ROOT_PROTO = "build/bazel/remote/execution/v2/remote_execution.proto"
SOURCE_ROOT = "research/references/snapshots/REAPI/remote_execution.proto"
SEMVER = "build/bazel/semver/semver.proto"
PINNED_SHA256 = {
    "MODULE.bazel": "530fdc5efb7e6edc347830fbf32d7afb86f3d7bf9d07f640105f0178fc86be21",
    "MODULE.bazel.lock": "6218cc4705ca071b35bf9fa515507442d81c54d97b085fdf2fc8eae24ddff89f",
    "semver.proto": "22b2af125690142af1c8152ba3a4ca15ffaa1265111dedc6e39b5412989b5be1",
    "protoc-33.4-linux-x86_64.zip": "c0040ea9aef08fdeb2c74ca609b18d5fdbfc44ea0042fcfbfb38860d35f7dd66",
}
IMPORTS = re.compile(rb'^\s*import(?:\s+(?:public|weak))?\s+"([^"\n]+)"\s*;', re.MULTILINE)
CONTROL = (SEMVER, "google/api/annotations.proto", "google/protobuf/any.proto")


def digest(content):
    """Bind exact archived or compiled bytes."""
    return sha256(content).hexdigest()


def git_blob(content):
    """Recover the Git object identity from a standalone upstream source file."""
    return sha1(f"blob {len(content)}\0".encode() + content).hexdigest()


def local_blob(path):
    """Read the immutable research checkout without consuming the live working copy."""
    return subprocess.check_output(["git", "-C", ROOT, "show", f"{LOCAL_PIN}:{path}"])


def check_integrity(content, token):
    """Compare an archive or registry patch with its pinned content-integrity metadata."""
    kind, expected = token.split("-", 1)
    assert kind == "sha256"
    assert sha256(content).digest() == base64.b64decode(expected, validate=True)


def registry_inputs(directory):
    """Read the two source descriptors pinned by the upstream registry lock."""
    module = (directory / "MODULE.bazel").read_text()
    lock = json.loads((directory / "MODULE.bazel.lock").read_bytes())["registryFileHashes"]
    assert 'bazel_dep(name = "protobuf", version = "30.0")' in module
    assert f'bazel_dep(name = "googleapis", version = "{GOOGLE_VERSION}")' in module
    registries = {}
    for name, number in (("googleapis", GOOGLE_VERSION), ("protobuf", PROTOBUF_VERSION)):
        uri = f"https://bcr.bazel.build/modules/{name}/{number}/source.json"
        bytes_ = (directory / f"{name}-bcr-source.json").read_bytes()
        assert lock[uri] == digest(bytes_)
        candidates = [key for key in lock if f"/modules/{name}/" in key and key.endswith("/source.json")]
        assert candidates == [uri]
        registries[name] = json.loads(bytes_)
    return registries


def archive_closure(directory, registry):
    """Follow every import of the single research subject through the verified source archives."""
    root_data = local_blob(SOURCE_ROOT)
    snapshot = json.loads(local_blob("research/references/SNAPSHOT-MANIFEST.json"))
    entry, = (file for source in snapshot["sources"] if source["commit"] == REMOTE_PIN
              for file in source["files"] if file["source"] == ROOT_PROTO)
    assert git_blob(root_data) == entry["upstream_blob_sha"]
    semver = (directory / "semver.proto").read_bytes()
    assert git_blob(semver) == "44f83f857648afe2fc789aad4c0280b2231243e7"
    patches = {}
    for filename, integrity in registry["googleapis"]["patches"].items():
        raw = (directory / filename).read_bytes()
        check_integrity(raw, integrity)
        paths = [line[4:].split("\t", 1)[0] for line in raw.decode().splitlines() if line.startswith("+++ ")]
        assert paths and not any(path.endswith(".proto") for path in paths)
        patches[filename] = {"sha256": digest(raw), "updated_paths": paths}
    assert not any(path.endswith(".proto") for path in registry["googleapis"]["overlay"])
    assert not registry["protobuf"].get("patches") and not registry["protobuf"].get("overlay")
    google_archive = directory / "googleapis-c0fcb356.zip"
    proto_archive = directory / "protobuf-33.4.bazel.tar.gz"
    for name, path in (("googleapis", google_archive), ("protobuf", proto_archive)):
        check_integrity(path.read_bytes(), registry[name]["integrity"])
    files = {ROOT_PROTO: ("REAPI", root_data), SEMVER: ("REAPI", semver)}
    with ZipFile(google_archive) as google, tarfile.open(proto_archive, "r:gz") as proto:
        queue, graph = [ROOT_PROTO], {}
        while queue:
            path = queue.pop()
            if path in graph:
                continue
            if path not in files:
                if path.startswith("google/protobuf/"):
                    location = f"{registry['protobuf']['strip_prefix']}/src/{path}"
                    member = proto.getmember(location)
                    assert member.isfile()
                    with proto.extractfile(member) as stream:
                        files[path] = ("protobuf", stream.read())
                else:
                    assert path.startswith("google/") and ".." not in Path(path).parts
                    location = f"{registry['googleapis']['strip_prefix']}/{path}"
                    files[path] = ("googleapis", google.read(location))
            graph[path] = [match.decode() for match in IMPORTS.findall(files[path][1])]
            queue.extend(graph[path])
    assert files.keys() == graph.keys() and len(graph[ROOT_PROTO]) == 8
    return files, graph, patches


def compile_(compiler, tree, descriptor):
    """Invoke the exact compiler with an explicit complete or deliberately incomplete include tree."""
    return subprocess.run([compiler, f"--proto_path={tree}", "--include_imports",
                           f"--descriptor_set_out={descriptor}", ROOT_PROTO],
                          cwd=tree, text=True, capture_output=True, timeout=45)


def compilation(directory, files, graph):
    """Confirm the full import set and check omission controls with the same native compiler."""
    with TemporaryDirectory(prefix="llmlang-reapi-closure-") as folder:
        work = Path(folder)
        compiler = work / "protoc"
        with ZipFile(directory / "protoc-33.4-linux-x86_64.zip") as release:
            compiler.write_bytes(release.read("bin/protoc"))
        compiler.chmod(0o700)
        tree = work / "proto"
        output = work / "closure.pb"
        compiler_version = subprocess.check_output([compiler, "--version"], text=True).strip()
        assert compiler_version == "libprotoc 33.4"
        for name, (_, data) in files.items():
            path = tree / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
        compiled = compile_(compiler, tree, output)
        assert compiled.returncode == 0, compiled.stderr
        raw = output.read_bytes()
        content = FileDescriptorSet.FromString(raw)
        names = {item.name: list(item.dependency) for item in content.file}
        assert names == graph and len(names) == len(content.file)
        root, = (item for item in content.file if item.name == ROOT_PROTO)
        controls = {}
        for name in CONTROL:
            path = tree / name
            path.unlink()
            output.unlink(missing_ok=True)
            rejected = compile_(compiler, tree, output)
            assert rejected.returncode != 0 and name in rejected.stderr and "not found" in rejected.stderr.lower(), rejected
            assert not output.exists()
            path.write_bytes(files[name][1])
            controls[name] = {"exit": rejected.returncode, "missing_import_reported": True}
        return {"compiler": compiler_version, "compiler_sha256": digest(compiler.read_bytes()),
                "descriptor_sha256": digest(raw), "descriptor_bytes": len(raw), "file_descriptors": len(names),
                "source_messages": len(root.message_type), "source_services": [service.name for service in root.service],
                "omission_controls": controls}


def main():
    """Produce a stable record without copying the upstream archives into the research corpus."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("upstream", type=lambda value: Path(value).resolve(strict=True))
    args = parser.parse_args()
    directory = args.upstream
    for name, expected in PINNED_SHA256.items():
        assert digest((directory / name).read_bytes()) == expected, name
    registry = registry_inputs(directory)
    files, graph, patches = archive_closure(directory, registry)
    outcome = compilation(directory, files, graph)
    summary = {"pin": LOCAL_PIN, "upstream": {"remote_apis": REMOTE_PIN, "googleapis": GOOGLE_PIN, "protobuf": PROTOBUF_PIN},
               "python": platform.python_version(), "descriptor_reader": version("protobuf"), "registry": registry,
               "metadata_inputs": PINNED_SHA256, "googleapis_patches": patches,
               "source_distribution": Counter(origin for origin, _ in files.values()), "protoc": outcome,
               "inputs": {name: {"source": origin, "sha256": digest(data), "git_blob": git_blob(data),
                                  "imports": graph[name]} for name, (origin, data) in files.items()},
               "sources_sha256": {name: digest((HERE / name).read_bytes()) for name in ("check.py", "acquire.sh")}}
    print(json.dumps(summary, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
