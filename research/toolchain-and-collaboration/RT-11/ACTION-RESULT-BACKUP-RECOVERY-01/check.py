"""Check complete and missing-content restores through an authorized ordinary cache."""

import argparse
from hashlib import file_digest, sha256
import importlib.util
import json
import os
from pathlib import Path
import platform
import re
import secrets
import shutil
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
PINS = json.loads((HERE / "protocol.json").read_text())
OPTIONS = ("-std=c17", "-O2", "-ffreestanding", "-nostdinc", "-Wall", "-Wextra", "-Werror")
OUTPUTS = ("choice.h", "choice.o")
INSTANCE = "backup-fixture"
INPUTS = ("action.c", "choice.h")
INPUT_VALUES = (-53, -1, 0, 1, 61)


def digest(data):
    """Identify exact encoded bytes."""
    return sha256(data).hexdigest()


def hash_path(path):
    """Identify a loaded executable without copying the image."""
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def pinned(checkout):
    """Load the earlier ordinary service client after checking its exact archived source."""
    prior = Path(PINS["prior"])
    dependencies = (prior / "run.py",
                    Path("research/research-management/RT-00/REAPI-IMPORT-CLOSURE-01/check.py"),
                    Path("research/research-management/RT-00/REAPI-IMPORT-CLOSURE-01/evidence.json"))
    hashes = {}
    for path in dependencies:
        raw = subprocess.check_output(["git", "-C", checkout, "show", f"{PINS['baseline']}:{path}"])
        assert raw == (checkout / path).read_bytes()
        hashes[str(path)] = digest(raw)
    spec = importlib.util.spec_from_file_location("action_transport", checkout / prior / "run.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module, hashes


def toolchain():
    """Select and identify the actual compiler, front end and assembler."""
    gcc = Path(shutil.which("gcc"))
    cc1 = Path(subprocess.check_output([gcc, "-print-prog-name=cc1"], text=True).strip())
    assembler_name = subprocess.check_output([gcc, "-print-prog-name=as"], text=True).strip()
    assembler = Path(assembler_name if Path(assembler_name).is_absolute() else shutil.which(assembler_name))
    observed = {name + "_sha256": hash_path(path) for name, path in
                (("gcc", gcc), ("cc1", cc1), ("assembler", assembler))}
    assert observed == PINS["toolchain"]
    assert subprocess.check_output([gcc, "-dumpmachine"], text=True).strip() == "x86_64-linux-gnu"
    return gcc


def build(gcc, directory):
    """Run the exact public C action in an independent clean directory."""
    directory.mkdir()
    for name in INPUTS:
        shutil.copyfile(HERE / name, directory / name)
    dependencies = subprocess.check_output([gcc, *OPTIONS, "-M", "action.c"], cwd=directory, text=True)
    assert dependencies.split() == ["action.o:", "action.c", "choice.h"]
    subprocess.run([gcc, *OPTIONS, "-c", "action.c", "-o", "choice.o"], check=True, cwd=directory)
    return {name: (directory / name).read_bytes() for name in OUTPUTS}, dependencies.strip()


def native_probe(gcc, scratch, outputs):
    """Link the retrieved object separately and compare its bounded behavior."""
    with TemporaryDirectory(prefix="observer-", dir=scratch) as temporary:
        root = Path(temporary)
        for name, contents in outputs.items():
            (root / name).write_bytes(contents)
        shutil.copyfile(HERE / "probe.c", root / "probe.c")
        subprocess.run([gcc, "-std=c17", "-O2", "-Wall", "-Wextra", "-Werror",
                        "probe.c", "choice.o", "-o", "probe"], check=True, cwd=root)
        actual = [int(x) for x in subprocess.check_output([root / "probe"], text=True).splitlines()]
        expected = [81 - 44 * (value < 0) for value in INPUT_VALUES]
        assert actual == expected
        return actual


def encoded(classes, outputs):
    """Bind source data and actual scoped compiler command to real REAPI message bytes."""
    command = classes["Command"](
        arguments=["gcc", *OPTIONS, "-c", "action.c", "-o", "choice.o"], output_paths=list(OUTPUTS))
    scope = json.dumps({"profile": "c17-x86_64-gcc-object-and-header", "toolchain": PINS["toolchain"],
                        "outputs": list(OUTPUTS)}, sort_keys=True, separators=(",", ":")).encode()
    inputs = {name: (HERE / name).read_bytes() for name in INPUTS} | {"scope.json": scope}
    root = classes["Directory"]()
    for name, data in sorted(inputs.items()):
        file = root.files.add(name=name)
        file.digest.hash = digest(data)
        file.digest.size_bytes = len(data)
    command_raw = command.SerializeToString(deterministic=True)
    root_raw = root.SerializeToString(deterministic=True)
    action = classes["Action"](
        command_digest=classes["Digest"](hash=digest(command_raw), size_bytes=len(command_raw)),
        input_root_digest=classes["Digest"](hash=digest(root_raw), size_bytes=len(root_raw)))
    action_raw = action.SerializeToString(deterministic=True)
    manifest = classes["ActionResult"](exit_code=0)
    for name, data in sorted(outputs.items()):
        item = manifest.output_files.add(path=name)
        item.digest.hash = digest(data)
        item.digest.size_bytes = len(data)
    stored_inputs = inputs | {"Action": action_raw, "Command": command_raw, "Directory": root_raw}
    return stored_inputs, manifest


def put_blob(transport, port, user, content):
    """Use the cache's documented authorized content upload."""
    status, _ = transport.request(port, "PUT", f"/cas/{digest(content)}", body=content, authorization=user)
    assert status in {200, 201, 204}, status
    return status


def store_result(transport, port, user, action, wire):
    """Publish the authentic result under the same observed action key."""
    status, _ = transport.request(port, "PUT", action, body=wire, authorization=user)
    assert status in {200, 201, 204}, status
    return status


def receive(transport, classes, port, auth, action, expected, inputs, clean):
    """Observe the action decision and independently demand every addressed output."""
    read = auth["reader"]
    status, raw = transport.request(port, "GET", action, authorization=read)
    assert status in (200, 404), status
    if status == 200:
        result = classes["ActionResult"].FromString(raw)
        assert re.fullmatch(r"127\.0\.0\.1:\d+", result.execution_metadata.worker)
        result.ClearField("execution_metadata")
        assert result == expected
    input_hits = {}
    for name, data in inputs.items():
        observed, payload = transport.request(port, "GET", f"/cas/{digest(data)}", authorization=read)
        assert observed == 200 and payload == data
        input_hits[name] = observed
    received = {}
    output_status = {}
    for file in expected.output_files:
        observed, payload = transport.request(port, "GET", f"/cas/{file.digest.hash}", authorization=read)
        output_status[file.path] = observed
        if observed == 404:
            continue
        assert observed == 200 and len(payload) == file.digest.size_bytes
        assert digest(payload) == file.digest.hash and payload == clean[file.path]
        received[file.path] = payload
    return {"action_status": status, "input_hits": input_hits, "output_status": output_status,
            "reusable": status == 200 and len(received) == len(OUTPUTS)}, received


def fingerprint(directory):
    """Capture backup directory bytes without retaining private service state."""
    return {str(path.relative_to(directory)): hash_path(path) for path in sorted(directory.rglob("*"))
            if path.is_file()}


def restore(transport, classes, fd, root, gcc, accounts, inputs, clean, produced, expected):
    """Compare stopped complete backup, declared missing content and authorized repair."""
    action = f"/{INSTANCE}/ac/{digest(inputs['Action'])}"
    wire = expected.SerializeToString(deterministic=True)
    origin = root / "origin"
    origin.mkdir()
    rows = {}
    with transport.remote(origin, fd, accounts) as (port, auth):
        initial, _ = transport.request(port, "GET", action, authorization=auth["reader"])
        assert initial == 404
        for data in (inputs | produced).values():
            put_blob(transport, port, auth["writer"], data)
        store_result(transport, port, auth["writer"], action, wire)
        rows["origin"], returned = receive(transport, classes, port, auth, action, expected, inputs, clean)
        assert rows["origin"]["reusable"] and returned == clean
    base = origin / "cache"
    original_bytes = fingerprint(base)
    object_id = digest(clean["choice.o"])
    selected, = [path for path in original_bytes if object_id in Path(path).name]

    complete = root / "complete"
    complete.mkdir()
    shutil.copytree(base, complete / "cache")
    with transport.remote(complete, fd, accounts) as (port, auth):
        row, returned = receive(transport, classes, port, auth, action, expected, inputs, clean)
        assert row["reusable"]
        rows["independent_complete_backup"] = row | {"native_outputs": native_probe(gcc, root, returned)}

    partial = root / "partial"
    partial.mkdir()
    shutil.copytree(base, partial / "cache")
    (partial / "cache" / selected).unlink()
    assert fingerprint(partial / "cache") == {path: value for path, value in original_bytes.items()
                                              if path != selected}
    with transport.remote(partial, fd, accounts) as (port, auth):
        row, returned = receive(transport, classes, port, auth, action, expected, inputs, clean)
        assert not row["reusable"] and row["output_status"] == {"choice.h": 200, "choice.o": 404}
        assert returned == {"choice.h": clean["choice.h"]}
        rows["backup_missing_one_result_blob"] = row
        repair = put_blob(transport, port, auth["writer"], clean["choice.o"])
        lookup, _ = transport.request(port, "GET", action, authorization=auth["reader"])
        rewrite = None
        if lookup != 200:
            assert lookup == 404
            rewrite = store_result(transport, port, auth["writer"], action, wire)
        row, returned = receive(transport, classes, port, auth, action, expected, inputs, clean)
        assert row["reusable"]
        rows["repaired_via_ordinary_put"] = row | {
            "native_outputs": native_probe(gcc, root, returned), "blob_upload": repair,
            "action_after_blob_only": lookup, "action_rewrite": rewrite,
        }
    assert fingerprint(base) == original_bytes
    return {"origin_initial_action_status": initial, "cases": rows, "removed_blob_storage_path": selected,
            "original_backup_unchanged": True, "original_file_count": len(original_bytes),
            "action_result_sha256": digest(wire)}


def main():
    """Replay an ordinary local compiler and authenticated restore sequence."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--archives", required=True, type=Path)
    parser.add_argument("--cache-binary", type=Path)
    parser.add_argument("--checkout", default=Path.cwd(), type=Path)
    args = parser.parse_args()
    transport, source = pinned(args.checkout.resolve())
    gcc = toolchain()
    classes, descriptor, reapi_rev = transport.descriptor(args.archives.resolve())
    accounts = {role: secrets.token_urlsafe(32) for role in ("reader", "writer")}
    with TemporaryDirectory(prefix="llmlang-remote-result-recovery-") as directory:
        root = Path(directory)
        clean, dependencies = build(gcc, root / "clean")
        produced, producer_dependencies = build(gcc, root / "produced")
        assert clean == produced and dependencies == producer_dependencies
        expected_values = native_probe(gcc, root, clean)
        inputs, action_result = encoded(classes, produced)
        with transport.verified_binary(args.cache_binary) as fd:
            observations = restore(transport, classes, fd, root, gcc, accounts,
                                   inputs, clean, produced, action_result)
    def describe(value):
        return {name: {"bytes": len(data), "sha256": digest(data)} for name, data in value.items()}
    print(json.dumps({
        "experiment": PINS["id"], "baseline": PINS["baseline"], "cache_image_sha256": transport.RELEASE_SHA,
        "python": platform.python_version(), "compiler": subprocess.check_output([gcc, "--version"], text=True).splitlines()[0],
        "toolchain": PINS["toolchain"], "source_sha256": source, "reapi_descriptor_sha256": descriptor,
        "reapi_revision": reapi_rev, "local_dependency_observation": dependencies,
        "input_identity": describe(inputs), "output_identity": describe(clean),
        "exact_reapi_action_hex": inputs["Action"].hex(), "exact_reapi_result_hex": action_result.SerializeToString(
            deterministic=True).hex(), "clean_compiler_outputs_match": True,
        "probe_inputs": INPUT_VALUES, "native_expected_outputs": expected_values, **observations},
        indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
