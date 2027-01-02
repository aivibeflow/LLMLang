"""Build ordinary typed descriptor transfers and execute the pinned native workload."""

import argparse
from hashlib import sha256
from itertools import product
import json
import os
from pathlib import Path
import platform
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
BASE = "research/research-management/planning-and-synthesis"
PREVIOUS = f"{BASE}/DESCRIPTOR-RENUMBER-INTERACTIONS-01"
PIN = PROTOCOL["baseline"]
SERVER_ROOT = "draft/build/server"
TESTS = f"{SERVER_ROOT}/tests"
RECORD = "typed_descriptor.Descriptor"
TARGET = "linux-x86_64"
INPUTS = ("draft/src/server", "draft/src/library", f"{SERVER_ROOT}/Cargo.toml",
          f"{SERVER_ROOT}/Cargo.lock", f"{SERVER_ROOT}/mcp_client.py",
          f"{TESTS}/mcp_e2e.py", f"{TESTS}/mcp_test_daemon.py",
          f"{TESTS}/associated_operations_target.py", f"{TESTS}/c_import_target.py")


def git(checkout, *args):
    return subprocess.check_output(["git", "-C", checkout, *args])


def pinned(checkout, name):
    return git(checkout, "show", f"{PIN}:{name}")


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def transfer_source(original):
    """Replace only the workload's original transfer function and append observation counters."""
    old = """    if (dup2((int)from, (int)to) < 0) return errno;
    return mode == 1 && from != to ? input_close(from) : 0;"""
    replacement = """    return llmlang_c_transfer((int)mode, (int)from, (int)to);"""
    assert original.count(old) == 1
    original = original.replace(old, replacement)
    original = original.replace(
        "int input_transfer(u32 mode, u32 from, u32 to) {",
        "extern int llmlang_c_transfer(int, int, int);\n"
        "extern int llmlang_c_event_count(int);\n\n"
        "int input_transfer(u32 mode, u32 from, u32 to) {"
    )
    end = r'    fputs("]}\n", out);'
    assert original.count(end) == 1
    return original.replace(end, r'    fprintf(out, "],\"provider_calls\":[%d,%d]}\n",'
                            "\n            llmlang_c_event_count(1), llmlang_c_event_count(0));")


def create_definition(name, symbol, parameters, *, unsafe=False):
    from c_import_target import ABI
    from mcp_e2e import local

    signature = "(" + ", ".join(f"{name}: I32" for name in parameters) + ") -> I32"
    if unsafe:
        signature = "unsafe " + signature
    return {"op": "put_function", "id": name, "signature": signature,
            "provided_contract": local("plain"), "arch": "x86_64", "os": "linux",
            "c_import": {"abi": ABI, "linkage": "static_archive", "symbol": symbol,
                         "library": "typed_descriptor_provider",
                         "signature": {"parameters": ["int"] * len(parameters), "result": "int"}}}


def author(client, provider, check_move):
    from associated_operations_target import PLAIN, borrow, function, publish_as, version
    from c_import_target import binding
    from mcp_e2e import apply_request, local, scope

    bodies = {name: record["canonicalBody"] for name, record in json.loads((HERE / "bodies.json").read_text()).items()}
    descriptor = f"Structure<{RECORD}>"
    workspace = client.call("create_package", {"name": "typed_descriptor", "language_version": "2.5.8.1.1"})
    before = [
        version(provider), PLAIN,
        {"op": "put_structure", "id": "descriptor", "name": RECORD, "fields": [{"name": "fd", "type": "I32"}],
         "parents": [], "copy_policy": "forbidden", "cleanup": "dispose"},
        {"op": "bind_structure", "name": RECORD, "structure": local("descriptor"), "expected_structure": None},
        create_definition("duplicate", f"study_{provider}", ("source", "destination"), unsafe=True),
        *binding("duplicate", target=True),
        create_definition("tracked_close", "study_release", ("fd",), unsafe=True),
        *binding("tracked_close", target=True),
        create_definition("observer", "study_event_count", ("operation",)),
        *binding("observer", target=True),
        function("dispose", f"safe (self: {borrow(descriptor, 'exclusive')}) -> Unit", bodies["dispose"]),
        *publish_as("dispose", f"{RECORD}.dispose"),
        function("consume", f"safe (self: {descriptor}) -> I32", bodies["consume"]),
        *publish_as("consume", f"{RECORD}.consume"),
    ]
    refusal = None
    if check_move:
        # Ordinary authoring stores the source. Native type checking is a
        # separate published build boundary and the control never executes.
        separate = client.call("create_package", {"name": "typed_descriptor", "language_version": "2.5.8.1.1"})
        invalid = [version("double-consume-control"), *before[1:],
            function("double_consume_refused", "(source: I32) -> I32", bodies["double_consume_refused"]),
            *binding("double_consume_refused", exported=True),
        ]
        submitted = client.call("apply_change_set", apply_request(separate["workspace_id"], 0, "invalid", invalid))
        controlled = client.call("commit_workspace", scope(submitted))
        answer = client.call("build_package", {"snapshot_id": controlled["snapshot_id"], "target": TARGET,
                                               "artifact_kind": "c_shared"}, succeeds=False)
        assert answer["code"] == "BuildFailed" and "moved value" in answer["message"], answer
        refusal = {"authoring_revision": submitted["revision"], "compiled": answer["code"],
                   "native_diagnostic": "moved value", "executed": False}
    ops = before + [
        function("transfer", "(mode: I32, source: I32, destination: I32) -> I32", bodies["transfer"]),
        *binding("transfer", exported=True),
        function("event_count", "(operation: I32) -> I32", bodies["event_count"]),
        *binding("event_count", exported=True),
    ]
    authored = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "valid", ops))
    verified = client.call("verify_workspace", scope(authored))
    observed_report = verified["report"]["report"]
    assert verified["report"]["ok"] and observed_report["status"] == "ASSUMPTIONS_RECORDED", verified
    assumed = sorted(row["primitive_contract"]["declaration"]["symbol"] for row in observed_report["primitive_boundaries"]
                     if row["status"] == "ASSUMED" and row["primitive"] == "c_import")
    assert assumed == sorted([f"study_{provider}", "study_release", "study_event_count"]), assumed
    passed = client.call("commit_workspace", scope(authored))
    imported = client.call("import_package", {"path": passed["package_path"]})
    assert imported["snapshot_id"] == passed["snapshot_id"]
    ids = authored["identities"]
    package = client.call("inspect_spg", {"snapshot_id": imported["snapshot_id"]})["tables"]
    exact = {key: {"implementation": ids[key], "canonicalBody": package["functions"][ids[key]]["canonicalBody"]}
             for key in ("dispose", "consume", "transfer", "event_count")}
    return passed["snapshot_id"], {"identities": ids, "bodies": exact, "assumed_imports": assumed,
                                   "verify_status": observed_report["status"], "move_control": refusal}


def execute_cases(path, common, directory):
    results = {}
    stdin_fixture = directory / "source.txt"
    stdout_fixture = directory / "destination.txt"
    for mode, mode_id in (("duplicate", 0), ("move", 1)):
        cases = {}
        for (shape, (source, destination, vacant)), (payload_id, payload) in product(
            common["request_shapes"].items(), common["payload_ascii"].items()
        ):
            stdin_fixture.write_text(payload, encoding="ascii")
            stdout_fixture.write_text(common["destination_ascii"], encoding="ascii")
            with stdin_fixture.open("rb") as source_file, stdout_fixture.open("rb") as destination_file:
                with tempfile.TemporaryFile() as evidence:
                    subprocess.run([path, str(mode_id), str(source), str(destination), str(int(vacant)),
                                    str(evidence.fileno())], stdin=source_file, stdout=destination_file,
                                   stderr=subprocess.PIPE, pass_fds=(evidence.fileno(),), timeout=20, check=True)
                    evidence.seek(0)
                    observed = json.load(evidence)
                observed["offsets"] = [
                    os.lseek(stream.fileno(), 0, os.SEEK_CUR) for stream in (source_file, destination_file)
                ]
            observed["file_bytes"] = [file.read_bytes().hex() for file in (stdin_fixture, stdout_fixture)]
            cases.setdefault(shape, {})[payload_id] = observed
        results[mode] = cases
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, required=True)
    parser.add_argument("--server", type=Path, required=True)
    parser.add_argument("--snapshots", type=Path, required=True)
    args = parser.parse_args()
    checkout, executable = args.checkout.resolve(strict=True), args.server.resolve(strict=True)
    assert digest(executable) == PROTOCOL["server_sha256"]
    assert not git(checkout, "diff", "--name-only", PROTOCOL["server_source"], PIN, "--", *INPUTS)
    assert not git(checkout, "diff", "--name-only", PIN, "--", *INPUTS)
    sys.path.insert(0, str(checkout / SERVER_ROOT))
    sys.path.insert(0, str(checkout / TESTS))
    from c_import_target import make_archive
    from mcp_e2e import server, shutdown_suite_daemons

    parent = {path: pinned(checkout, f"{PREVIOUS}/{path}") for path in (
        "case.h", "case.c", "linux.c", "protocol.json", "raw-observation.json.gz"
    )}
    common = json.loads(parent["protocol.json"])
    results, identities = {}, {}
    with tempfile.TemporaryDirectory(prefix="typed-descriptor-provider-") as temporary:
        scratch = Path(temporary)
        os.environ["TMPDIR"] = str(scratch)
        (scratch / "case.h").write_bytes(parent["case.h"])
        (scratch / "case.c").write_bytes(parent["case.c"])
        (scratch / "observer.c").write_text(transfer_source(parent["linux.c"].decode()))
        archive = make_archive(scratch, "typed_descriptor_provider", (HERE / "provider.c").read_text(), "-O2")
        try:
            with server(executable, scratch / "catalog") as client:
                client.install_archives(archive)
                for provider in ("dup2", "dup3"):
                    snapshot, provenance = author(client, provider, provider == "dup2")
                    identities[provider] = {"snapshot": snapshot, "artifacts": {}}
                    variants = {}
                    for level in ("0", "3"):
                        answer = client.call("build_package", {
                            "snapshot_id": snapshot, "target": TARGET,
                            "artifact_kind": "c_shared", "optimize": level == "3",
                        })
                        assert answer["verification_status"] == "unchecked" and answer["snapshot_id"] == snapshot
                        imports = sorted(row["symbol"] for row in answer["native_imports"].values())
                        assert imports == provenance["assumed_imports"]
                        library = Path(answer["artifact"])
                        path = scratch / f"{provider}-{level}"
                        subprocess.run(["cc", "-std=c17", "-Wall", "-Wextra", "-Werror", "-O2", "case.c",
                                        "observer.c", str(library), f"-Wl,-rpath,{library.parent}", "-o", path],
                                       cwd=scratch, timeout=30, capture_output=True, check=True)
                        identities[provider]["artifacts"][level] = {"library_sha256": digest(library),
                                                                     "linked_runner_sha256": digest(path)}
                        variants[level] = {"cases": execute_cases(path, common, scratch), "native_imports": imports,
                                           "verification_status": answer["verification_status"]}
                    results[provider] = {"variants": variants, "provenance": provenance}
        finally:
            shutdown_suite_daemons()
    args.snapshots.write_text(json.dumps(identities, indent=2, sort_keys=True) + "\n")
    print(json.dumps({"revision": PIN, "server": digest(executable), "python": platform.python_version(),
                      "source_inputs": {name: sha256(data).hexdigest() for name, data in parent.items()},
                      "new_inputs": {name: digest(HERE / name) for name in ("run.py", "bodies.json", "provider.c")},
                      "results": results}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
