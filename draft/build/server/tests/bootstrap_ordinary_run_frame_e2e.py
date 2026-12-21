"""Publish the exact Linux run_frame, replay it cold, and check its ordinary export."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

from bootstrap_current_frame_preflight_e2e import COMPILER, EMPTY, TARGET, stock_launcher
from bootstrap_first_block_validator_leaves_e2e import STDLIB, restore
from bootstrap_ordinary_validator_boundary_e2e import refuse_edit
from bootstrap_renderer_reference import render
from bootstrap_reserved_renderer_e2e import stage_frame
from unified_cycle_e2e import publish
from unified_duplicates_e2e import session
from unified_first_block_e2e import open_workspace, package_tables
from unified_size_spelling_e2e import digest, public_function
from unified_stdlib_byte_sequence_e2e import clean_git_package

RENDERER_VERSION = "eb998e163b80b6225d7105c4356bbf00a9a40bef35bab3dacbe16b5af973187e"
FRAME = f"{COMPILER}.run_frame"


def inspect(client, implementation):
    row = package_tables(client, COMPILER)["functions"][implementation]
    assert row["canonicalTextVersion"] == 1
    assert row["semanticBody"]["body"]["kind"] == "ordinary_run_frame"
    assert "let mut input" in row["canonicalBody"] and "let mut stdout" in row["canonicalBody"]
    assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"])
    assert implementation == digest("llmlang-implementation/v2", {
        "function_signature_hash": row["functionSignatureHash"], "body_hash": row["bodyHash"],
        "provided_contract_hash": row["providedContractHash"], **TARGET,
    })
    return row


def run_export(work, artifact, level, symbol):
    fixture = Path(__file__).with_name("fixtures") / "bootstrap_run_frame_driver.rs"
    source = work / f"frame_driver_{level}.rs"
    source.write_text(fixture.read_text().replace("__frame", symbol))
    executable = source.with_suffix("")
    build = subprocess.run([
        os.environ.get("RUSTC", "rustc"), "--edition=2021", "-C", f"opt-level={level}",
        str(source), "--extern", f"llmlang_native={artifact['artifact']}", "-o", str(executable),
    ], capture_output=True, timeout=60)
    assert build.returncode == 0, build.stderr.decode()

    single = b"LSW\0c\0\0\0\0"
    helper = b"LSW\0c\0\0\0\x07"
    paired = b"LSC" + len(helper).to_bytes(2, "big") + helper + single
    single_output = render(single, False, 255)
    paired_output = render(helper, True, 255) + render(single, False, helper[3])
    assert single_output and paired_output
    for data, args, status, expected in (
        (single, [], 0, single_output), (paired, [], 0, paired_output),
        (single, ["164931"], 2, b""), (paired, ["329862"], 2, b""),
        (b"", [], 1, b""), (b"\0" * 1285, [], 1, b""),
    ):
        result = subprocess.run([executable, *args], input=data, capture_output=True, timeout=15)
        assert (result.returncode, result.stdout, result.stderr) == (status, expected, b""), result
    # A read-only stdout would refuse acquisition. The allocator observer
    # still has to see the denial before that provider can run.
    with open("/dev/null", "rb") as read_only:
        for data, size in ((single, "164931"), (paired, "329862")):
            result = subprocess.run([executable, size], input=data, stdout=read_only,
                                    stderr=subprocess.PIPE, timeout=15)
            assert (result.returncode, result.stderr) == (2, b""), result
    descriptor = os.open(work, os.O_RDONLY | os.O_DIRECTORY)
    try:
        result = subprocess.run([executable], stdin=descriptor, capture_output=True, timeout=15)
        assert (result.returncode, result.stdout, result.stderr) == (2, b"", b""), result
    finally:
        os.close(descriptor)
    with open("/dev/full", "wb") as full:
        result = subprocess.run([executable], input=single, stdout=full, stderr=subprocess.PIPE, timeout=15)
        assert (result.returncode, result.stderr) == (2, b""), result


def replay(client, work, catalog, base, archive, publication, implementation, row, evidence):
    assert client.call("inspect_spg", {})["packages"] == []
    restore(client, catalog, base, owner=(archive, publication))
    assert inspect(client, implementation) == row
    owner = package_tables(client, COMPILER)
    _, signature, source = stock_launcher()
    definition, interface, binding = public_function(COMPILER, "main", signature, source)
    error = refuse_edit(client, open_workspace(client, COMPILER), "stock-launcher", [
        {**definition, "provided_contract": EMPTY, **TARGET},
        {**interface, "public_contract": EMPTY}, {**binding, **TARGET},
    ], "compiler launcher requires verified command continuation and run_frame")
    assert error["verification"]["compiler_launcher_receive"]["frame_reference"]["qualified_interface"] == FRAME
    assert package_tables(client, COMPILER) == owner
    for level in (0, 3):
        artifact = client.call("build_package", {
            "package_name": COMPILER, "target": "linux-x86_64", "optimize": level == 3,
            "expected_version_hash": publication["version_hash"], "expected_imports": publication["imports"],
        })
        assert artifact["ordinary_run_frame"][implementation] == evidence
        assert artifact["build_inputs"]["generated_source_sha256"] == evidence["subject"]["rust_sha256"]
        assert artifact["exports"][FRAME] == f"llmlang_source_{implementation}"
        assert f"{COMPILER}.main" not in artifact["exports"]
        run_export(work, artifact, level, artifact["exports"][FRAME])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("first_block", type=Path)
    parser.add_argument("renderer_archive", type=Path)
    parser.add_argument("renderer_receipt", type=Path)
    parser.add_argument("--capture-dir", type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error("the replay requires Python assertions")
    server = args.server.resolve(strict=True)
    catalog = args.first_block.resolve(strict=True)
    renderer_archive = args.renderer_archive.resolve(strict=True)
    base = json.loads((catalog / "replay.json").read_text())
    renderer = json.loads(args.renderer_receipt.read_text())["evidence"]
    with TemporaryDirectory(prefix="ordinary-run-frame-") as directory:
        work = Path(directory)
        capture = args.capture_dir.resolve() if args.capture_dir else None
        with session(server, work / "author", shutdown_timeout=60) as client:
            restore(client, catalog, base, owner=(renderer_archive, {
                "version_hash": RENDERER_VERSION, "imports": {"stdlib:native_package": STDLIB},
            }))
            owner = package_tables(client, COMPILER)
            staged, implementation, evidence = stage_frame(client, open_workspace(client, COMPILER),
                                                            package_tables(client, "stdlib"), owner, renderer)
            publication = publish(client, staged)
            row = inspect(client, implementation)
            archive = clean_git_package((capture or work) / "archive", publication)
        print(f"Committed {implementation} at {publication['version_hash']}", flush=True)
        env = {}
        if capture:
            (capture / "frame.json").write_text(json.dumps({
                "row": row, "evidence": evidence, "publication": publication,
            }))
            rustc = shutil.which(os.environ.get("RUSTC", "rustc"))
            assert rustc
            wrapper = work / "capture-rustc"
            wrapper.write_text(f"""#!{sys.executable}
import hashlib, os, sys
from pathlib import Path
source = next((Path(arg) for arg in sys.argv[1:] if Path(arg).name == "package.rs"), None)
if source is not None:
    data = source.read_bytes()
    Path({str(capture)!r}, hashlib.sha256(data).hexdigest() + ".rs").write_bytes(data)
os.execv({rustc!r}, [{rustc!r}, *sys.argv[1:]])
""")
            wrapper.chmod(0o700)
            env["RUSTC"] = str(wrapper)

        def check(backend):
            state = work / backend
            with session(server, state, backend, shutdown_timeout=60) as client:
                replay(client, state, catalog, base, archive, publication, implementation, row, evidence)
            print(f"{backend}: cold named record and frame export passed at O0 and O3", flush=True)

        with patch.dict(os.environ, env), ThreadPoolExecutor(max_workers=2) as pool:
            list(pool.map(check, ("file", "sqlite")))
        print(json.dumps({"version_hash": publication["version_hash"], "implementation": implementation,
                          "rust": evidence["subject"]["rust_sha256"]}, indent=2))


if __name__ == "__main__":
    main()
