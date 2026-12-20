"""Execute equal-result protocol and lifetime controls through the normal native import."""

import argparse
import ctypes
from errno import EBADF
import fcntl
from hashlib import file_digest, sha256
import json
import os
from pathlib import Path
import platform
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "392073a00dc38b816ed86e3ba59c2dc0d38447de"
PLAN_SHA256 = "2f5e34ab8044283e2f1397b5fc024cc5bbcec5a389edca83213ba7009aaf41b6"
TESTS = "draft/build/server/tests/"
SOURCE_INPUTS = (TESTS + "c_import_target.py", TESTS + "mcp_e2e.py", TESTS + "mcp_test_daemon.py",
                 "draft/build/server/mcp_client.py", "draft/build/server/run_timing.py",
                 "research/semantic-representation/RT-06/NATIVE-INPUT-RECOMPUTATION-01/evidence.json")
SERVER_INPUT = SOURCE_INPUTS[-1]
LIBRARY = "public_lifetime"
SYMBOL = "settle_pipe"
PACKAGE = "lifetime_fixture"
PROFILE = ("split_writes", "single_write", "missing_commit", "retained_read_end", "retained_write_end")
PREFIX = (b"", b"X", b"XY", b"XYZ")


def sha(path):
    """Record the actual exact file bytes using bounded memory."""
    with path.open("rb") as handle:
        return file_digest(handle, "sha256").hexdigest()


def need(ok, message):
    """Fail a changed assumption or unexpected observation with its location."""
    if not ok:
        raise ValueError(message)


def inputs():
    """Check exact prior public protocol and authoring dependencies from Git."""
    digests = {}
    for path in SOURCE_INPUTS:
        archived = subprocess.check_output(["git", "show", f"{PIN}:{path}"], cwd=ROOT)
        digests[path] = sha256(archived).hexdigest()
        need(digests[path] == sha(ROOT / path), f"changed source: {path}")
    return digests


def is_closed(fd):
    """Detect whether this exact descriptor is still owned after the provider returns."""
    try:
        fcntl.fcntl(fd, fcntl.F_GETFD)
    except OSError as error:
        need(error.errno == EBADF, "unexpected descriptor observation failure")
        return True
    return False


def observe(call, prefix):
    """Separate an observer endpoint from two descriptor roles owned by the call."""
    read_end, write_end = os.pipe()
    observer = os.dup(read_end)
    try:
        os.set_blocking(observer, False)
        if prefix:
            need(os.write(write_end, prefix) == len(prefix), "setup prefix write failed")
        result = call(read_end, write_end)
        read_closed, write_closed = is_closed(read_end), is_closed(write_end)
        content = os.read(observer, 32)
        try:
            eof = os.read(observer, 1) == b""
        except BlockingIOError:
            eof = False
        return {"prefix": prefix.decode("ascii"), "value": result, "stream": content.decode("ascii"),
                "end_of_file": eof, "read_end_closed": read_closed, "write_end_closed": write_closed}
    finally:
        for descriptor in (read_end, write_end, observer):
            if not is_closed(descriptor):
                os.close(descriptor)


def oracle(name, prefix):
    """Derive expected public observations from the declared effect and ownership of each variant."""
    data = prefix.decode("ascii") + ("R" if name == "missing_commit" else "RC")
    read_settled = name != "retained_read_end"
    write_settled = name != "retained_write_end"
    return {"prefix": prefix.decode("ascii"), "value": 42, "stream": data,
            "end_of_file": write_settled, "read_end_closed": read_settled, "write_end_closed": write_settled}


def dispositions(row):
    """Distinguish promised value, progress and complete cleanup."""
    return {"value": row["value"] == 42, "progress": row["stream"] == row["prefix"] + "RC",
            "cleanup": row["end_of_file"] and row["read_end_closed"] and row["write_end_closed"]}


def author(client, archive, c_api, mcp):
    """Create and publish the fixed LLMLang caller using normal workspace methods."""
    w = client.call("create_package", {"name": PACKAGE, "language_version": c_api.EDITION})
    native = c_api.declaration("transfer", SYMBOL, archive)
    signature = "(read_end: I32, write_end: I32) -> I32"
    native["signature"] = signature
    native["c_import"]["signature"]["parameters"] = ["int", "int"]
    edited = client.call("apply_change_set", mcp.apply_request(w["workspace_id"], 0, "author", [
        c_api.VERSION, c_api.PLAIN, native, *c_api.binding("transfer", target=True),
        {"op": "put_function", "id": "run", "signature": signature, "provided_contract": mcp.local("plain"),
         "canonical_body": "{ lifetime_fixture::transfer(read_end, write_end) }"},
        *c_api.binding("run", exported=True),
    ]))
    report = client.call("verify_workspace", mcp.scope(edited))["report"]["report"]
    assumed, = [item for item in report["primitive_boundaries"] if item["primitive"] == "c_import"]
    need(report["status"] == "ASSUMPTIONS_RECORDED" and assumed["status"] == "ASSUMED",
         "fixture no longer models a conditional foreign boundary")
    need(assumed["primitive_contract"]["declaration"]["symbol"] == SYMBOL, "different foreign symbol")
    identities = edited["identities"]
    root = f"llmlang://workspace/{w['workspace_id']}/object"
    caller = mcp.read_object(client, f"{root}/functions/{identities['run']}")
    checked = {(row["relation"], row["uri"].split("/object/")[1]) for row in caller["outgoing"]
               if row["relation"] in ("Callee", "RequiredContract")}
    need(("Callee", f"functions/{identities['transfer']}") in checked and len(checked) == 2,
         "ordinary public call does not bind the exact import")
    return client.call("commit_workspace", mcp.scope(edited)), {
        "caller": sorted(checked), "identities": identities,
        "primitive_contract": assumed["primitive_contract_hash"], "verdict": report["status"]}


def native_observations(executable):
    """Use a short-lived loader process so tested files can be removed after execution."""
    library = ctypes.CDLL(str(executable))
    function = library.llmlang_c_run
    function.argtypes = [ctypes.c_int32, ctypes.c_int32]
    function.restype = ctypes.c_int32
    return [observe(function, prefix) for prefix in PREFIX]


def build_variant(client, publication, name, mode, level, archive):
    """Build and observe the exact archive profile without retaining other shared images."""
    client.install_archives(archive)
    installed = client.state_dir / "native-libraries/linux-x86_64" / archive.name
    archive_pin = sha(archive)
    need(sha(installed) == archive_pin, "Toolchain archive input did not match")
    build = client.call("build_package", {"snapshot_id": publication["snapshot_id"],
                                         "target": "linux-x86_64", "artifact_kind": "c_shared",
                                         "optimize": level == 3})
    declaration, = build["native_imports"].values()
    need(declaration == {"abi": "linux-x86_64-sysv", "library": LIBRARY,
                         "linkage": "static_archive", "symbol": SYMBOL}, "changed native import route")
    executable = Path(build["artifact"]).resolve(strict=True)
    need(executable.is_relative_to(client.state_dir / "artifacts"), "refuse to remove non-fixture artifact")
    try:
        metadata = subprocess.check_output(["readelf", "-p", ".llmlang_provider_scope", executable],
                                           text=True, timeout=10)
        need(f"provider-profile={mode}" in metadata, "linked profile differed from the installed archive")
        artifact_pin = sha(executable)
        raw = json.loads(subprocess.check_output([sys.executable, "-B", str(Path(__file__).resolve()),
                                                  "--probe", executable], timeout=20))
        rows = []
        for observation, prefix in zip(raw, PREFIX, strict=True):
            need(observation == oracle(name, prefix),
                 f"native observation mismatch {name}/{level}/{prefix}: {observation}")
            rows.append(observation | {"public_disposition": dispositions(observation)})
    finally:
        executable.unlink()
    return {"archive_sha256": archive_pin, "linked_artifact_sha256": artifact_pin,
            "linked_profile": mode, "native_import": declaration, "rows": rows}


def execute(binary, root, c_api, mcp):
    """Rebuild the unchanged LLMLang snapshot against all exact native providers."""
    copies = {}
    source = (HERE / "provider.c").read_text()
    for mode, name in enumerate(PROFILE):
        directory = root / name
        directory.mkdir()
        copies[name] = c_api.make_archive(directory, LIBRARY, source, "-O2", f"-DPROFILE={mode}")
    need(len({sha(path) for path in copies.values()}) == 5, "native provider inputs must be distinct")
    results = {}
    try:
        with mcp.server(binary, root / "isolated") as client:
            publication, declaration = author(client, copies[PROFILE[0]], c_api, mcp)
            for mode, (name, archive) in enumerate(copies.items()):
                results[name] = {opt: build_variant(client, publication, name, mode, opt, archive)
                                 for opt in (0, 3)}
                need(results[name][0]["rows"] == results[name][3]["rows"], "optimization changed observations")
    finally:
        mcp.shutdown_suite_daemons()
    counts = {name: {key: sum(row["public_disposition"][key]
                             for opt in (0, 3) for row in levels[opt]["rows"])
                     for key in ("value", "progress", "cleanup")}
              for name, levels in results.items()}
    return {"public_boundary": declaration, "profiles": results, "satisfied_counts_of_eight": counts}


def main():
    """Pin exact artifacts and run the preregistered categorical comparisons."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda value: Path(value).resolve(strict=True))
    args = parser.parse_args()
    sources = inputs()
    plan = sha(HERE / "preregister.json")
    need(plan == PLAN_SHA256, "changed preregistration")
    prior = json.loads((ROOT / SERVER_INPUT).read_bytes())
    server_pin = sha(args.server)
    need(server_pin == prior["server_sha256"], "unmatched Toolchain executable")
    sys.path.insert(0, str(ROOT / TESTS))
    import c_import_target
    import mcp_e2e

    with TemporaryDirectory(prefix="llmlang-provider-lifetimes-") as directory:
        results = execute(args.server, Path(directory), c_import_target, mcp_e2e)
    evidence = {"pin": PIN, "preregister_sha256": plan, "server_sha256": server_pin,
                "source_sha256": sources, "python": platform.python_version(),
                "tools": {name: subprocess.check_output([name, "--version"], text=True).splitlines()[0]
                          for name in ("cc", "ar", "readelf")},
                "target": "linux-x86_64", "fixture_source_sha256": {
                    path.name: sha(path) for path in (Path(__file__), HERE / "provider.c")},
                **results}
    print(json.dumps(evidence, indent=2, sort_keys=True))


if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "--probe":
        print(json.dumps(native_observations(Path(sys.argv[2]))))
    else:
        main()
