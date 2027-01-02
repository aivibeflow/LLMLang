"""Compare candidate REAPI action keys and a normal authenticated artifact transfer."""

import argparse
from base64 import b64encode
from contextlib import contextmanager
from hashlib import sha256
import http.client
from importlib.util import module_from_spec, spec_from_file_location
import json
import os
import re
from pathlib import Path
import secrets
import socket
import subprocess
from tempfile import TemporaryDirectory
import time
import tomllib
from unittest.mock import patch
from zipfile import ZipFile

from google.protobuf import descriptor_pool, message_factory
from google.protobuf.descriptor_pb2 import FileDescriptorSet


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
CLOSURE = HERE.parents[2] / "research-management/RT-00/REAPI-IMPORT-CLOSURE-01"
NATIVE = HERE.parent / "CONSUMED-CONTRACT-SHARED-LIBRARY-01"
BASELINE = "3794e115ab7bd27d3b887c9633e86ebd3e6139c8"
RELEASE_URL = ("https://github.com/buchgr/bazel-remote/releases/download/v2.6.4/"
               "bazel-remote-2.6.4-linux-amd64")
RELEASE_SHA = "6a6b64666c2238ec6b49b7b29f5e41e4149de09417a0028897c9bffe40376876"
RELEASE_COMMIT = "7586516bfab045373eeece55048e441976fc8a27"
RELEASE_SIZE = 24_318_062
UPSTREAM_HTTP_SOURCE_SHA = "f17e4a87931a47d5460fd95317668a4a4a0a602c49d0f2c2366d9070e5a24891"
REAPI_PACKAGE = "build.bazel.remote.execution.v2"
OUTPUT_NAMES = {"artifact": "library.so", "header": "library.h"}
OTHER_READY_TOOL = "b2a8f359f7068d6e40f9dfc88b22ef29172a359f77ef2d81d8a2bcb435c32fb4"


def load_source(name, path):
    spec = spec_from_file_location(name, path)
    module = module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def canonical(data):
    return json.dumps(data, sort_keys=True, separators=(",", ":")).encode("ascii")


def digest(raw):
    return sha256(raw).hexdigest()


def descriptor(archives):
    old = load_source("reapi_closure", CLOSURE / "check.py")
    previous = json.loads((CLOSURE / "evidence.json").read_bytes())
    for name, expected in old.PINNED_SHA256.items():
        assert digest((archives / name).read_bytes()) == expected
    sources, edges, _ = old.archive_closure(archives, old.registry_inputs(archives))
    with TemporaryDirectory(prefix="llmlang-encode-reapi-") as temp:
        stage = Path(temp)
        compiler = stage / "protoc"
        with ZipFile(archives / "protoc-33.4-linux-x86_64.zip") as code:
            compiler.write_bytes(code.read("bin/protoc"))
        compiler.chmod(0o700)
        proto = stage / "proto"
        for name, (_, raw) in sources.items():
            path = proto / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(raw)
        result = stage / "closure.pb"
        build = old.compile_(compiler, proto, result)
        assert build.returncode == 0, build.stderr
        raw = result.read_bytes()
    assert digest(raw) == previous["protoc"]["descriptor_sha256"]
    descriptor_set = FileDescriptorSet.FromString(raw)
    assert {item.name: list(item.dependency) for item in descriptor_set.file} == edges
    pool = descriptor_pool.DescriptorPool()
    for file in descriptor_set.file:
        pool.Add(file)
    kinds = ("Action", "ActionResult", "Command", "Digest", "Directory")
    return {name: message_factory.GetMessageClass(pool.FindMessageTypeByName(f"{REAPI_PACKAGE}.{name}"))
            for name in kinds}, digest(raw), old.REMOTE_PIN


def observe_normal_build(args, directory):
    ordinary = load_source("shared_library_cohort", NATIVE / "run.py")
    fixture = ordinary.load_fixture()
    verified = json.loads((NATIVE / "evidence.json").read_bytes())
    ids = {name: fixture.file_digest(getattr(args, name))
           for name in ("server", "boogie", "z3", "rustc")}
    assert ids == verified["tools_sha256"], ids
    other = fixture.file_digest(args.other_server)
    assert other == OTHER_READY_TOOL
    assert ordinary.source_boundaries() == verified["git_source_identities"]
    calls, outputs, emitted, dynamic_imports = [], [], [], []
    original = ordinary.observe_build

    def capture(session, subject, log, proof_log, *, incumbent=None):
        results, files = original(session, subject, log, proof_log, incumbent=incumbent)
        paths, _, _ = files
        calls.append(results)
        outputs.append({OUTPUT_NAMES[role]: path.read_bytes() for role, path in paths.items()})
        dynamic = subprocess.check_output(["readelf", "-d", str(paths["artifact"])], text=True)
        dynamic_imports.append(re.findall(r"\(NEEDED\).*?\[([^]]+)\]", dynamic))
        emitted.append(log.with_name("observed-package.rs").read_bytes())
        assert digest(emitted[-1]) == results["compiled"][0]["source_sha256"]
        return results, files

    ordinary.observe_build = capture
    ordinary.HERE = HERE
    env = {"BOOGIE": str(args.boogie), "Z3": str(args.z3), "RUSTC": str(args.rustc)}
    try:
        with patch.dict(os.environ, env):
            providers, snapshots, authoring = fixture.author(args, directory)
            clean = ordinary.route(fixture, args, directory / "fresh", providers, snapshots, prime=False)
            warm = ordinary.route(fixture, args, directory / "warm", providers, snapshots, prime=True)
    finally:
        fixture.shutdown_suite_daemons()
    assert clean == verified["fresh"] and warm == verified["primed"]
    assert len(outputs) == 4 and all(row == outputs[0] for row in outputs)
    assert emitted[0] != emitted[1] and emitted[0] == emitted[2] == emitted[3]
    assert dynamic_imports[0] and all(row == dynamic_imports[0] for row in dynamic_imports)
    return calls[0], outputs, emitted, authoring, ids, other, dynamic_imports[0]


def action_matrix(classes, measured, generated, authoring, tools, other):
    components = tomllib.loads(subprocess.check_output(
        ["git", "show", f"{BASELINE}:language-components.toml"], cwd=ROOT, text=True,
    ))["components"]
    after = authoring["edited"]["edge"]
    base = {
        "profile": "linux-x86_64-c-shared-release",
        "source_edge": after,
        "language_version": "2.5.8.1.1",
        "ordered_registry": components,
        "dependency_binding_version": "2",
        "tools": tools,
    }
    swapped = [components[1], components[0], *components[2:]]
    cases = {
        "exact": (base, generated[0]),
        "consumed_dependency_and_source": (
            base | {"source_edge": authoring["baseline"]["edge"], "dependency_binding_version": "1"},
            generated[1],
        ),
        "registry_order": (base | {"ordered_registry": swapped}, generated[0]),
        "producer_tool_identity": (base | {"tools": tools | {"server": other}}, generated[0]),
    }
    args = measured["compiled"][0]["arguments"]
    assert args[-3:] == ["-o", "$OUTPUT/program", "$SOURCE/package.rs"]
    command_args = ["toolchain/build-shared-fixture", *args[:-3], "-o", "library.so", "package.rs"]
    fields = {}
    for label, (metadata, source) in cases.items():
        command = classes["Command"](
            arguments=command_args, output_paths=sorted(OUTPUT_NAMES.values()),
        )
        command_raw = command.SerializeToString(deterministic=True)
        root = classes["Directory"]()
        inputs = {"action-scope.json": canonical(metadata), "package.rs": source}
        for name, raw in sorted(inputs.items()):
            file = root.files.add(name=name)
            file.digest.hash = digest(raw)
            file.digest.size_bytes = len(raw)
        root_raw = root.SerializeToString(deterministic=True)
        action = classes["Action"](
            command_digest=classes["Digest"](hash=digest(command_raw), size_bytes=len(command_raw)),
            input_root_digest=classes["Digest"](hash=digest(root_raw), size_bytes=len(root_raw)),
        )
        encoded = action.SerializeToString(deterministic=True)
        parsed = classes["Action"].FromString(encoded)
        assert parsed == action and parsed.input_root_digest.hash == digest(root_raw)
        # The native command observes one ELF. This fixture's publication
        # boundary includes the header materialized by the normal Toolchain.
        named = canonical({"source": digest(source), "scope": metadata,
                           "ordered_command": command_args, "deliverables": sorted(OUTPUT_NAMES.values())})
        fields[label] = {
            "named_encoding_sha256": digest(named),
            "reapi_action_digest": digest(encoded),
            "reapi_action_hex": encoded.hex(),
            "reapi_command_digest": digest(command_raw),
            "reapi_input_root_digest": digest(root_raw),
            "declared_files": {file.name: {"hash": file.digest.hash, "bytes": file.digest.size_bytes}
                               for file in root.files},
        }
    for key in ("named_encoding_sha256", "reapi_action_digest", "reapi_input_root_digest"):
        assert len({item[key] for item in fields.values()}) == len(cases)
    assert len({item["reapi_command_digest"] for item in fields.values()}) == 1
    return fields


def request(port, method, route, *, body=None, authorization=None, headers=None):
    connection = http.client.HTTPConnection("127.0.0.1", port, timeout=10)
    try:
        request_headers = headers or {}
        if authorization is not None:
            request_headers = request_headers | {"Authorization": authorization}
        connection.request(method, route, body=body, headers=request_headers)
        response = connection.getresponse()
        return response.status, response.read()
    finally:
        connection.close()


@contextmanager
def verified_binary(local_binary):
    fd = os.memfd_create("rt11-bazel-remote", flags=0)
    try:
        with os.fdopen(os.dup(fd), "wb") as target:
            if local_binary is None:
                subprocess.run(["curl", "-fsSL", "--max-time", "60", RELEASE_URL + "?rt11-binary=2.6.4"],
                               stdout=target, check=True)
            else:
                with local_binary.open("rb") as original:
                    for chunk in iter(lambda: original.read(1 << 20), b""):
                        target.write(chunk)
        os.lseek(fd, 0, os.SEEK_SET)
        with os.fdopen(os.dup(fd), "rb") as reader:
            image = sha256()
            for chunk in iter(lambda: reader.read(1 << 20), b""):
                image.update(chunk)
        assert image.hexdigest() == RELEASE_SHA and os.fstat(fd).st_size == RELEASE_SIZE
        yield fd
    finally:
        os.close(fd)


def credentials(accounts):
    return {
        name: "Basic " + b64encode(f"{name}:{password}".encode()).decode()
        for name, password in accounts.items()
    }


@contextmanager
def remote(directory, fd, accounts):
    passwd = directory / "cache-users"
    passwd.touch(mode=0o600)
    with passwd.open("w") as credentials_file:
        for name, password in accounts.items():
            hashed = subprocess.check_output(["openssl", "passwd", "-apr1", "-stdin"],
                                             input=f"{password}\n", text=True).strip()
            credentials_file.write(f"{name}:{hashed}\n")
    cache = directory / "cache"
    log = directory / "cache.log"
    with socket.socket() as reservation:
        reservation.bind(("127.0.0.1", 0))
        _, port = reservation.getsockname()
    with log.open("w") as out:
        proc = subprocess.Popen([
            f"/proc/self/fd/{fd}", "--dir", str(cache), "--max_size", "1",
            "--http_address", f"127.0.0.1:{port}", "--grpc_address", "none",
            "--htpasswd_file", str(passwd), "--enable_ac_key_instance_mangling",
        ], stdout=out, stderr=subprocess.STDOUT, pass_fds=(fd,))
    auth = credentials(accounts)
    try:
        for _ in range(250):
            status = log.read_text()
            try:
                response, _ = request(port, "GET", "/status", authorization=auth["reader"])
                if response == 200:
                    break
            except ConnectionRefusedError:
                pass
            if proc.poll() is not None:
                raise RuntimeError(status)
            time.sleep(0.02)
        else:
            raise RuntimeError(f"No ready bazel-remote service: {status}")
        yield port, auth
    finally:
        proc.terminate()
        proc.wait(timeout=10)


def compare_cache_read(classes, port, selected, reader, result, clean):
    fetched, raw = request(port, "GET", selected, authorization=reader)
    assert fetched == 200, fetched
    returned_result = classes["ActionResult"].FromString(raw)
    observed_worker = returned_result.execution_metadata.worker
    assert re.fullmatch(r"127\.0\.0\.1:\d+", observed_worker), observed_worker
    returned_result.ClearField("execution_metadata")
    assert returned_result == result
    statuses = {"authenticated_action_lookup": fetched}
    for file in result.output_files:
        received, contents = request(port, "GET", f"/cas/{file.digest.hash}", authorization=reader)
        assert received == 200 and len(contents) == file.digest.size_bytes
        assert digest(contents) == file.digest.hash and contents == clean[file.path]
        statuses[f"retrieve_{file.path}"] = received
    return statuses


def transport(classes, action_cases, clean, candidate, directory, fd):
    result = classes["ActionResult"](exit_code=0)
    accounts = {name: secrets.token_urlsafe(32) for name in ("writer", "reader")}
    action = action_cases["exact"]["reapi_action_digest"]
    selected = f"/project/ac/{action}"
    with remote(directory, fd, accounts) as (port, auth):
        absent, _ = request(port, "GET", selected, authorization=auth["reader"])
        assert absent == 404
        statuses = {"initial_action_lookup": absent}
        for role, contents in sorted(candidate.items()):
            file = result.output_files.add(path=role)
            file.digest.hash = digest(contents)
            file.digest.size_bytes = len(contents)
            status, _ = request(port, "PUT", f"/cas/{file.digest.hash}", body=contents,
                                authorization=auth["writer"])
            assert status in (200, 201, 204), status
            statuses[f"store_{role}"] = status
        wire = result.SerializeToString(deterministic=True)
        stored, _ = request(port, "PUT", selected, body=wire, authorization=auth["writer"])
        assert stored in (200, 201, 204), stored
        statuses["store_result"] = stored
        statuses.update(compare_cache_read(classes, port, selected, auth["reader"], result, clean))
        unauth, _ = request(port, "GET", selected)
        assert unauth == 401, unauth
        statuses["missing_credential_action_lookup"] = unauth
        other, _ = request(port, "GET", f"/other-project/ac/{action}", authorization=auth["reader"])
        assert other == 404, other
        statuses["different_action_namespace"] = other
        for label, item in action_cases.items():
            if label != "exact":
                status, _ = request(port, "GET", f"/project/ac/{item['reapi_action_digest']}",
                                    authorization=auth["reader"])
                assert status == 404, (label, status)
                statuses[f"variant_{label}"] = status
    with remote(directory, fd, {"reader": accounts["reader"]}) as (port, renewed_auth):
        old_writer, _ = request(port, "GET", selected, authorization=auth["writer"])
        assert old_writer == 401, old_writer
        statuses["removed_writer_after_provider_restart"] = old_writer
        restarted = compare_cache_read(classes, port, selected, renewed_auth["reader"], result, clean)
        statuses |= {f"after_restart_{key}": status for key, status in restarted.items()}
    return {
        "protocol": "bazel-remote HTTP CAS and Action Cache, no remote execution",
        "release_commit": RELEASE_COMMIT, "release_sha256": RELEASE_SHA, "result_sha256": digest(wire),
        "pinned_http_source_sha256": UPSTREAM_HTTP_SOURCE_SHA,
        "clean_library_and_header_match_received_bytes": True,
        "server_added_execution_metadata_worker": "loopback socket address",
        "statuses": statuses,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("archives", "server", "boogie", "z3", "rustc", "other_server"):
        parser.add_argument(name, type=lambda path: Path(path).resolve(strict=True))
    parser.add_argument("--cache-binary", type=lambda path: Path(path).resolve(strict=True))
    args = parser.parse_args()
    classes, schema_sha, schema_rev = descriptor(args.archives)
    with TemporaryDirectory(prefix="llmlang-authorized-action-") as temp:
        directory = Path(temp)
        with TemporaryDirectory(prefix="native-", dir=directory) as native:
            measured, outputs, emitted, authoring, tools, other, dynamic_imports = (
                observe_normal_build(args, Path(native))
            )
        comparisons = action_matrix(classes, measured, emitted, authoring, tools, other)
        with verified_binary(args.cache_binary) as fd:
            delivery = transport(classes, comparisons, outputs[0], outputs[2], directory, fd)
    print(json.dumps({
        "baseline": BASELINE, "reapi_revision": schema_rev, "reapi_descriptor_sha256": schema_sha,
        "normal_clean_artifacts": measured["artifact"], "normal_native_return": measured["result"],
        "ordinary_elf_dynamic_libraries": dynamic_imports,
        "normal_source_before": authoring["baseline"]["edge"], "normal_source_after": authoring["edited"]["edge"],
        "compile_tool_digests": tools, "alternative_installed_server_sha256": other,
        "candidate_action_comparisons": comparisons, "observed_transport": delivery,
    }, sort_keys=True, indent=2))


if __name__ == "__main__":
    assert __debug__
    main()
