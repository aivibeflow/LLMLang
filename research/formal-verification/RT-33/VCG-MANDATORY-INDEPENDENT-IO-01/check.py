"""Replay the exact independent-libc leaf selected by required Server io."""

import argparse
import ast
from hashlib import file_digest, sha256
import json
import os
from pathlib import Path
import platform
import struct
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
PIN = "9048fc90632ccc58660bcb3f3eebf4dd26ed01c6"
BUILD = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
ARCHIVED_CI = "6cde2554e638bd9cd9027eb991c2488b218580ee"
SERVER_SHA256 = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
PACKAGES = ("builtin", "libc", "syscalls", "darwin_io", "stdlib")
TESTS = "draft/build/server/tests"
MODULES = ("mcp_e2e.py", "libc_io_target.py", "shared_errno_target.py",
           "libc_fixtures.py", "pthread_target.py")
SUPPORT = ("draft/build/server/mcp_client.py", "draft/build/server/tests/mcp_test_daemon.py",
           "draft/build/server/run_timing.py", "draft/build/server/atomic_builtins.py",
           "draft/build/server/libc_errno_location.py")
WORKFLOWS = (".github/workflows/ci-required.yml", ".github/workflows/llmlang-server.yml",
             ".github/workflows/llmlang-linux-syscalls.yml")
PAYLOADS = (b"abc", b"abx", b"abc" + bytes(4093), b"abc" + bytes(4092) + b"\xff")


def require(condition, message):
    if not condition:
        raise ValueError(message)


def digest(data):
    return sha256(data).hexdigest()


def file_hash(path):
    with path.open("rb") as source:
        return file_digest(source, "sha256").hexdigest()


def git(root, *args):
    return subprocess.check_output(["git", "-C", root, *args])


def maintainer_body(path):
    module = ast.parse(path.read_text())
    author = next(node for node in module.body
                  if isinstance(node, ast.FunctionDef) and node.name == "author_independent")
    fields = [node.value.value for node in author.body if isinstance(node, ast.Assign)
              and len(node.targets) == 1 and isinstance(node.targets[0], ast.Name)
              and node.targets[0].id == "source" and isinstance(node.value, ast.Constant)]
    require(len(fields) == 1 and isinstance(fields[0], str), "independent fixture body shape differs")
    return fields[0]


def elf_observation(path):
    """Independently inspect the exact statically linked ELF and executable text."""
    data = path.read_bytes()
    fields = struct.unpack_from("<16sHHIQQQIHHHHHH", data)
    ident, _, machine, _, _, program_position, section_position, _, _, program_size, program_count, section_size, section_count, names_index = fields
    require(ident[:6] == b"\x7fELF\x02\x01" and machine == 62, "unexpected ELF profile")
    segments = [struct.unpack_from("<I", data, program_position + index * program_size)[0]
                for index in range(program_count)]
    require(2 not in segments and 3 not in segments, "dynamic or interpreter program header")
    sections = [struct.unpack_from("<IIQQQQIIQQ", data, section_position + index * section_size)
                for index in range(section_count)]
    _, _, _, _, offset, length, *_ = sections[names_index]
    names = data[offset:offset + length]
    text = [(position, size) for name, _, _, _, position, size, *_ in sections
            if names[name:names.index(b"\0", name)] == b".text"]
    require(len(text) == 1, "ELF text section missing or ambiguous")
    position, size = text[0]
    return {"artifact_bytes": len(data), "elf_sha256": digest(data), "text_sha256": digest(data[position:position + size]),
            "machine": machine, "program_header_types": segments}


def expected_payload(data):
    """Re-derive the bounded input/output contract independently of the fixture assertions."""
    accepted = len(data) in (3, 4096) and data[:3] == b"abc" and not any(data[3:])
    return (0, b"abc", b"") if accepted else (38, b"", b"")


def standalone_oracle(output, fixture):
    artifact = Path(output["artifact"])
    original = subprocess.run
    cases = []

    def observed(args, *extra, **options):
        result = original(args, *extra, **options)
        if args == [artifact] and "input" in options:
            payload = options["input"]
            actual = (result.returncode, result.stdout, result.stderr)
            require(actual == expected_payload(payload), f"independent expected behavior differs: {actual}")
            cases.append({"input_bytes": len(payload), "input_sha256": digest(payload),
                          "exit": actual[0], "stdout_hex": actual[1].hex(), "stderr_hex": actual[2].hex()})
        return result

    with patch("subprocess.run", side_effect=observed):
        fixture(output)
    require([case["input_sha256"] for case in cases] == [digest(payload) for payload in PAYLOADS],
            "maintained independent case roster differs")
    return cases


def workflow_selection(root):
    current = {relative: digest(git(root, "show", f"{PIN}:{relative}")) for relative in WORKFLOWS}
    for relative in WORKFLOWS[1:]:
        require(current[relative] == digest(git(root, "show", f"{ARCHIVED_CI}:{relative}")),
                "maintained workflow branch differs")
    patch_text = git(root, "diff", ARCHIVED_CI, PIN, "--", WORKFLOWS[0]).decode()
    added = [line for line in patch_text.splitlines() if line.startswith("+") and not line.startswith("+++")]
    require(any("check_research_registry.py" in line for line in added)
            and not any(line.startswith("-") and not line.startswith("---") for line in patch_text.splitlines()),
            "unexpected required workflow delta")
    tree = ast.parse((root / TESTS / "mcp_e2e.py").read_text())
    function = next(node for node in tree.body if isinstance(node, ast.FunctionDef) and node.name == "exercise_io")
    selectors = [node.value.args[0].id for node in function.body if isinstance(node, ast.Expr)
                 and isinstance(node.value, ast.Call) and isinstance(node.value.func, ast.Attribute)
                 and node.value.func.attr == "scenario"]
    require(selectors == ["check_libc_io", "check_shared_errno"], "current mandatory io fixture selection differs")
    archive_path = ("research/formal-verification/RT-33/VCG-MANAGED-CI-COVERAGE-01/evidence.json")
    matrix = json.loads(git(root, "show", f"{PIN}:{archive_path}"))
    rows = matrix["inventory"]["branches"]
    require(len(rows) == 8, "mandatory legacy cohort size differs")
    return {"current_workflows_sha256": current, "required_workflow_added_lines": added,
            "io_selector": selectors, "managed_cohort": {key: row["hosted_name"] for key, row in rows.items()},
            "prior_coverage_receipt_sha256": digest(git(root, "show", f"{PIN}:{archive_path}"))}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("checkout", "server"):
        parser.add_argument(arg, type=lambda raw: Path(raw).resolve(strict=True))
    args = parser.parse_args()
    checkout = args.checkout
    require(file_hash(args.server) == SERVER_SHA256, "unexpected prepared server binary")
    build_paths = ("draft/src/server", "draft/src/library",
                   "draft/build/server/Cargo.toml", "draft/build/server/Cargo.lock")
    require(not git(checkout, "diff", "--name-only", BUILD, PIN, "--", *build_paths),
            "build inputs differ from the prepared server's archival source")
    tracked = [*WORKFLOWS, *SUPPORT, *(f"{TESTS}/{name}" for name in MODULES),
               *(f"draft/packages/{package}" for package in PACKAGES)]
    require(not git(checkout, "diff", "--name-only", PIN, "--", *tracked),
            "live checkout differs for pinned experiment inputs")
    fixture_hashes = {name: file_hash(checkout / TESTS / name) for name in MODULES}
    support_hashes = {relative: file_hash(checkout / relative) for relative in SUPPORT}
    tool_hashes = {name: file_hash(path) for name, path in {
        "server": args.server, "boogie": Path(os.environ["BOOGIE"]),
        "z3": Path(os.environ["Z3"]), "dotnet": Path(os.environ["DOTNET_ROOT"]) / "dotnet",
    }.items()}
    route = workflow_selection(checkout)
    source = maintainer_body(checkout / TESTS / "libc_io_target.py")
    sys.path.insert(0, str(checkout / TESTS))
    from mcp_e2e import TestSession, read_object, server, shutdown_suite_daemons
    from libc_fixtures import load_libc
    from libc_io_target import author_independent, run_independent

    observations = {}
    original = TestSession.call

    def record(client, method, payload, **kwargs):
        result = original(client, method, payload, **kwargs)
        if method == "apply_change_set" and any(op.get("canonical_body") == source
                                               for op in payload.get("operations", [])):
            identity = result["identities"]["main"]
            uri = f"llmlang://workspace/{result['workspace_id']}/object/functions/{identity}"
            object_row = read_object(client, uri)
            require(object_row["row"]["canonical_body"] == source, "stored source differs")
            observations["authored"] = {"implementation": identity, "signature_hash":
                                        object_row["row"]["function_signature_hash"],
                                        "body_sha256": digest(source.encode()),
                                        "dependency_versions": {
                                            op["name"]: op["version"] for op in payload["operations"]
                                            if op["op"] == "pin_dependency"
                                        }}
        if method == "verify_workspace" and "authored" in observations:
            report = result["report"]["report"]
            primitives = {entry["primitive"]: entry["status"] for entry in report["primitive_boundaries"]}
            syscalls = {entry["syscall_contract"]["entry"]["syscall"]:
                        {"status": entry["status"], "number": entry["syscall_contract"]["entry"]["number"]}
                        for entry in report["syscall_boundaries"]}
            observations["verification"] = {"status": report["status"],
                                            "report_keys": sorted(report),
                                            "reported_direct_obligations": report.get("direct_obligations"),
                                            "primitives": primitives, "syscalls": syscalls}
        if method == "commit_workspace" and "verification" in observations:
            observations["publication"] = {"snapshot_id": result["snapshot_id"],
                                           "verification_status": result.get("verification_status")}
        return result

    package_trees = {name: git(checkout, "rev-parse", f"{PIN}:draft/packages/{name}").decode().strip()
                     for name in PACKAGES}
    results = {}
    with TemporaryDirectory(prefix="llmlang-mandatory-io-") as directory:
        work = Path(directory)
        scratch = work / "scratch"
        scratch.mkdir()
        sampled_paths = []
        try:
            with patch.dict(os.environ, {"TMPDIR": str(scratch)}), patch.object(TestSession, "call", record):
                with server(args.server, work / "state") as client:
                    packages = load_libc(client.call, key="libc-io")
                    observations["resolved_input_snapshots"] = {
                        name: {"snapshot_id": row["snapshot_id"], "version": row["version"]}
                        for name, row in packages.items()
                    }
                    independent = author_independent(client, packages)
                    receipt = client.call("import_package", {"path": independent["package_path"]})
                    require(receipt["snapshot_id"] == independent["snapshot_id"], "independent import differs")
                    observations["reimport"] = {"snapshot_id": receipt["snapshot_id"],
                                                "verification_status": receipt.get("verification_status")}
                    for label, optimize in (("O0", False), ("O3", True)):
                        request = {"snapshot_id": independent["snapshot_id"], "target": "linux-x86_64",
                                   "optimize": optimize, "runtime_profile": "independent"}
                        output = client.call("build_package", request)
                        require("runtime_provider" not in output, "unexpected runtime provider")
                        results[label] = {"request": request, "elf": elf_observation(Path(output["artifact"])),
                                          "cases": standalone_oracle(output, run_independent)}
                        sampled_paths.append(sum(path.stat().st_size for path in work.rglob("*")
                                                 if path.is_file() and not path.is_symlink()))
                        artifact = Path(output["artifact"]).resolve()
                        if artifact.is_relative_to(work):
                            artifact.unlink()
        finally:
            shutdown_suite_daemons()
    require(results["O0"]["elf"]["text_sha256"] != results["O3"]["elf"]["text_sha256"],
            "optimization did not affect executable text")
    require(observations["verification"]["status"] == "PARTIALLY_VERIFIED"
            and observations["reimport"]["verification_status"] == "unchecked",
            "unexpected verification or reimport disposition")
    require(len(observations["verification"]["syscalls"]) == 14
            and all(row["status"] == "ASSUMED" for row in observations["verification"]["syscalls"].values()),
            "unexpected independent syscall qualification")
    print(json.dumps({"profile": "maintained independent-libc subroute under managed tooling",
                      "baseline": PIN, "server_build_source": BUILD, "route": route,
                      "python": platform.python_version(), "arch": platform.machine(),
                      "package_trees": package_trees,
                      "fixture_sources_sha256": fixture_hashes,
                      "support_sources_sha256": support_hashes,
                      "tool_sha256": tool_hashes, "observations": observations, "optimizations": results,
                      "maximum_sampled_scratch_bytes": max(sampled_paths)},
                     sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
