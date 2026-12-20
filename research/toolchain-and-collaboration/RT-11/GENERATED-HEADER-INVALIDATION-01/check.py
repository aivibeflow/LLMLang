"""Compare ordinary C export headers and real downstream compiler invalidation."""

import argparse
from hashlib import file_digest, sha256
import json
import os
from pathlib import Path
import platform
import shlex
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
import time
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
BODY = json.loads((HERE / "bodies.json").read_text())["identity"]["canonicalBody"]
SYMBOL = "llmlang_c_header_choice"
PROFILE = "2.5.8.1.1"
NAME = "generated_header_invalidation"
TRACE = "research/toolchain-and-collaboration/RT-11/CONSUMED-CONTRACT-SHARED-LIBRARY-01/trace_rustc.py"
VALUES = (0, 3, 10)


def identity(path):
    """Read exact delivered bytes, size and digest."""
    with path.open("rb") as stream:
        return {"sha256": file_digest(stream, "sha256").hexdigest(), "bytes": path.stat().st_size}


def source_check(checkout, server):
    """Pin the public authoring path and exact compiler observer."""
    assert identity(server)["sha256"] == PROTOCOL["server_sha256"]
    assert not subprocess.check_output(["git", "-C", checkout, "diff", "--name-only",
                                        PROTOCOL["server_source"], PROTOCOL["baseline"], "--",
                                        "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock"])
    hashes = {}
    for path in (TRACE, "draft/build/server/tests/mcp_e2e.py", "draft/build/server/tests/mcp_test_daemon.py",
                 "draft/build/server/mcp_client.py"):
        raw = subprocess.check_output(["git", "-C", checkout, "show", f"{PROTOCOL['baseline']}:{path}"])
        assert raw == (checkout / path).read_bytes()
        hashes[path] = sha256(raw).hexdigest()
    sys.path.insert(0, str(checkout / "draft/build/server/tests"))
    return hashes


def author(mcp, client, case):
    """Publish each exact signature and contract with one unchanged canonical body."""
    workspace = client.call("create_package", {"name": NAME, "language_version": PROFILE})
    contract = mcp.local("exact")
    interface = mcp.local("probe_api")
    signature = f"(value: {case['type']}) -> {case['type']}"
    applied = client.call("apply_change_set", mcp.apply_request(workspace["workspace_id"], 0, "setup", [
        {"op": "set_version", "version": case["version"], "expected_version": None},
        {"op": "put_contract", "id": "exact", "rules": [
            {"kind": "requires", "predicate": f"0 <= value <= {case['maximum']}"},
            {"kind": "ensures", "predicate": "result == value"},
        ]},
        {"op": "put_function", "id": "probe", "signature": signature,
         "canonical_body": BODY, "provided_contract": contract},
        {"op": "put_interface", "id": "probe_api", "name": "probe", "public_contract": contract},
        {"op": "bind", "interface": interface, "implementation": mcp.local("probe"),
         "expected_implementation": None},
        {"op": "put_export", "interface": interface, "declaration": {"abi": "linux-x86_64-sysv", "symbol": SYMBOL}},
    ]))
    preview = client.call("verify_workspace", mcp.scope(applied))
    assert preview["report"]["ok"] and preview["report"]["report"]["status"] == "VERIFIED", preview
    published = client.call("commit_workspace", mcp.scope(applied))
    information = client.call("inspect_spg", {"snapshot_id": published["snapshot_id"], "table": "functions"})
    pins = applied["identities"]
    found = information["tables"]["functions"][pins["probe"]]
    assert found["canonicalBody"] == BODY and found["providedContractHash"] == pins["exact"]
    return {"published": published, "body": BODY, "signature": signature,
            "contract": pins["exact"], "implementation": pins["probe"], "ordinary_verification": "VERIFIED"}


def traces(log):
    """Count compiler invocations with a real generated translation unit."""
    if not log.exists():
        return []
    return [row for line in log.read_text().splitlines() if "source" in (row := json.loads(line))]


def build(client, published, log, incumbent=None):
    """Run the ordinary Toolchain and observe the emitted files and compiler call."""
    before = len(traces(log))
    incumbent_before = ({path: (path.stat().st_ino, identity(path)) for path in incumbent}
                        if incumbent is not None else {})
    result = client.call("build_package", {"snapshot_id": published["snapshot_id"], "target": "linux-x86_64",
                                          "artifact_kind": "c_shared", "runtime_profile": "auto",
                                          "optimize": True})
    calls = traces(log)[before:]
    assert len(calls) == 1 and calls[0]["source"] == "package.rs"
    assert result["snapshot_id"] == published["snapshot_id"] and result["verification_status"] == "unchecked"
    library, header = (Path(result[name]) for name in ("artifact", "header"))
    assert header.read_text().count(SYMBOL) == 1
    with library.open("rb") as stream:
        assert stream.read(4) == b"\x7fELF"
    comparison = {}
    if incumbent_before:
        assert set(incumbent_before) == {library, header}
        for name, path in (("ELF", library), ("header", header)):
            old_inode, old_identity = incumbent_before[path]
            assert path.stat().st_ino != old_inode and identity(path) == old_identity
            comparison[name] = {"inode_replaced": True, "bytes_unchanged": True}
    return library, header, {"rustc_calls": calls, "ELF": identity(library), "header": identity(header),
                             "incumbent_replacement": comparison,
                             "build_verification_status": result["verification_status"]}


def prepare_c(root, gcc):
    """Give the real GNU Make rule one exact C source and an observed GCC launcher."""
    root.mkdir()
    for name in ("probe.c", "Makefile"):
        shutil.copyfile(HERE / name, root / name)
    trace = root / "gcc-events"
    wrapper = root / "observe-gcc"
    wrapper.write_text("#!/bin/sh\nprintf '%s\\n' \"$*\" >> " + shlex.quote(str(trace)) +
                       "\nexec " + shlex.quote(str(gcc)) + ' "$@"\n')
    wrapper.chmod(0o700)
    return root, trace, wrapper


def mtime_after(target, source, payload):
    """Use a real write and verify its observed timestamp follows an incumbent object."""
    for _ in range(30):
        target.write_bytes(payload)
        if not source.exists() or target.stat().st_mtime_ns > source.stat().st_mtime_ns:
            return
        time.sleep(0.01)
    raise AssertionError("Header timestamp did not move after the incumbent object")


def downstream(c_state, gcc, make, selected_header, measured_elf, width, expected_actions, *, force_touch=False):
    """Run ordinary Make and a separate exact native consumer observation."""
    root, trace, wrapper = c_state
    source = root / "selected.h"
    object_file = root / "probe.o"
    actual_header = selected_header.read_bytes()
    byte_change = not source.exists() or source.read_bytes() != actual_header
    if byte_change or force_touch:
        mtime_after(source, object_file, actual_header)
    assert source.read_bytes() == actual_header
    count = len(trace.read_text().splitlines()) if trace.exists() else 0
    subprocess.run([make, "--no-print-directory", "all", f"CC={wrapper}"], cwd=root,
                   stdout=subprocess.DEVNULL, check=True)
    actions = trace.read_text().splitlines()[count:]
    assert len(actions) == expected_actions, actions
    depfile = (root / "probe.d").read_text()
    assert depfile.splitlines()[0].split() == ["probe.o:", "probe.c", "selected.h"], depfile
    executable = root / "probe"
    subprocess.run([gcc, "-o", executable, object_file, measured_elf], cwd=root, check=True)
    env = os.environ | {"LD_LIBRARY_PATH": str(measured_elf.parent)}
    values = [int(value) for value in subprocess.check_output([executable], cwd=root, env=env, text=True).splitlines()]
    assert values == [width, *VALUES]
    executable.unlink()
    return {"header_bytes_changed": byte_change, "header_rewritten": byte_change or force_touch,
            "gcc_compile_actions": actions, "depfile": depfile, "object": identity(object_file),
            "native_output": values}


def observe(client, record, rust_log, gcc, make, c_state, fresh, saved_headers, label, width, expected_actions,
            *, keep=False, incumbent=None):
    """Build one ELF at a time, consume its exact generated header, and compare fresh C."""
    library, header, built = build(client, record["published"], rust_log, incumbent)
    try:
        warm = downstream(c_state, gcc, make, header, library, width, expected_actions)
        clean = downstream(fresh, gcc, make, header, library, width, 1)
        assert warm["object"] == clean["object"] and warm["native_output"] == clean["native_output"]
        saved = saved_headers / (label + ".h")
        shutil.copyfile(header, saved)
        touch = None
        if label == "changed_generated_abi":
            touch = downstream(c_state, gcc, make, header, library, width, 1, force_touch=True)
            assert touch["object"] == warm["object"] and not touch["header_bytes_changed"]
        return {"Toolchain": built, "warm_C": warm, "fresh_C": clean, "identical_header_rewrite": touch,
                "authoring": {name: value for name, value in record.items() if name != "published"},
                "snapshot": record["published"]["snapshot_id"]}, (library, header)
    finally:
        if not keep:
            library.unlink()
            header.unlink()


def run(args, root, gcc, make, headers):
    """Execute the normal warm and clean routes, preserving applicable action counts."""
    import mcp_e2e as mcp

    rust = args.rustc.resolve()
    observer = root / "rustc"
    observer.write_text("#!/bin/sh\nexec " + shlex.join(
        [sys.executable, "-B", str(args.checkout.resolve() / TRACE)]) + ' "$@"\n')
    observer.chmod(0o700)
    journal = root / "rust-events.jsonl"
    environment = {"RUSTC": str(observer), "LLMLANG_SHARED_REAL_RUSTC": str(rust),
                   "LLMLANG_SHARED_COMPILER_JOURNAL": str(journal)}
    warm_c = prepare_c(root / "C-warm", gcc)
    records = {}
    try:
        with patch.dict(os.environ, environment):
            with mcp.server(args.server.resolve(), root / "ordinary-warm") as warm:
                exact = {case["name"]: author(mcp, warm, case) for case in PROTOCOL["variants"]}
                assert exact["original"]["contract"] != exact["changed_provided_contract"]["contract"]
                cases = (("original", "original", 4, 1), ("repeat_original", "original", 4, 0),
                         ("changed_provided_contract", "changed_provided_contract", 4, 0),
                         ("changed_generated_abi", "changed_generated_abi", 8, 1))
                incumbent = None
                for label, author_name, width, actions in cases:
                    fresh = prepare_c(root / ("C-fresh-" + label), gcc)
                    original = label == "original"
                    records[label], files = observe(warm, exact[author_name], journal, gcc, make, warm_c,
                                                    fresh, headers, label, width, actions,
                                                    keep=original, incumbent=incumbent)
                    incumbent = files if original else None
            with mcp.server(args.server.resolve(), root / "ordinary-clean") as clean:
                source = exact["changed_generated_abi"]
                imported = clean.call("import_package", {"path": source["published"]["package_path"]})
                assert imported["verification_status"] == "unchecked"
                assert imported["snapshot_id"] == source["published"]["snapshot_id"]
                library, header, artifact = build(clean, imported, journal)
                assert artifact == records["changed_generated_abi"]["Toolchain"]
                final = downstream(prepare_c(root / "C-clean-reimport", gcc), gcc, make, header, library, 8, 1)
                assert final["object"] == records["changed_generated_abi"]["warm_C"]["object"]
                records["fresh_reimport"] = {"Toolchain": artifact, "fresh_C": final, "snapshot": imported["snapshot_id"]}
                library.unlink()
                header.unlink()
    finally:
        mcp.shutdown_suite_daemons()
    original, edited, changed = (records[label] for label in ("original", "changed_provided_contract",
                                                             "changed_generated_abi"))
    assert original["Toolchain"]["header"] == edited["Toolchain"]["header"] != changed["Toolchain"]["header"]
    assert original["warm_C"]["object"] == edited["warm_C"]["object"] != changed["warm_C"]["object"]
    return records


def main():
    """Pin all executable inputs and write the raw action observations."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, default=Path.cwd())
    parser.add_argument("--server", type=Path, required=True)
    parser.add_argument("--rustc", type=Path, required=True)
    parser.add_argument("--headers", type=Path, required=True)
    args = parser.parse_args()
    hashes = source_check(args.checkout.resolve(), args.server.resolve())
    gcc, make = (Path(shutil.which(name)) for name in ("gcc", "make"))
    args.headers.mkdir(exist_ok=True)
    with TemporaryDirectory(prefix="llmlang-generated-header-") as directory:
        observed = run(args, Path(directory), gcc, make, args.headers)
    print(json.dumps({"baseline": PROTOCOL["baseline"], "server_sha256": PROTOCOL["server_sha256"],
                      "runner_sha256": identity(Path(__file__))["sha256"],
                      "tools": {name: identity(path)["sha256"] for name, path in
                                (("rustc", args.rustc), ("gcc", gcc), ("make", make))},
                      "input_sha256": hashes, "python": platform.python_version(), "rows": observed},
                     sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
