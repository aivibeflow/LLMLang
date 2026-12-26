"""Replay a checked receive window for the exact current large compiler row."""

import argparse
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess

from bootstrap_checked_unified_seed_e2e import PROFILE, project_capacity, select_bindings
from bootstrap_current_unified_boundary_e2e import (
    archived_function_rows, bundle_inputs, check_link_selection, check_source_identities, probe, source_frame,
    stored_value,
)
from bootstrap_first_block_validator_leaves_e2e import DEPENDENCIES, restore
from bootstrap_stock_launcher_closure_e2e import selected
from bootstrap_stock_launcher_process_e2e import COMPILER, HELPER, author_main, execute, record, session
from unified_first_block_e2e import package_tables
from unified_stdlib_byte_sequence_e2e import clean_git_package

WINDOW = 131_073


def receive_trace(artifact, path, args, data, limit):
    result = subprocess.run([
        "strace", "-qq", "-s", "4", "-e", "trace=fcntl,read,close", "-o", path, artifact, *args,
    ], input=data, capture_output=True, timeout=15)
    assert (result.returncode, result.stdout, result.stderr) == (1, b"", b""), result
    lines = path.read_text().splitlines()
    start, = (index for index, line in enumerate(lines) if line.startswith("fcntl(0, F_DUPFD_CLOEXEC, 3)"))
    descriptor = int(lines[start].rsplit("=", 1)[1])
    close, = (index for index, line in enumerate(lines[start + 1:], start + 1)
              if re.match(rf"close\({descriptor}\)\s+= 0$", line))
    read = re.compile(rf"read\({descriptor}, .*, (\d+)\)\s+= (\d+)$")
    reads = [tuple(map(int, match.groups())) for line in lines[start + 1:close] if (match := read.match(line))]
    total = 0
    for requested, observed in reads:
        assert requested == limit - total and 0 <= observed <= requested, reads
        total += observed
    assert total == min(len(data), limit) and reads
    assert (reads[-1][1] == 0) == (len(data) < limit), reads
    assert not any(line.startswith("fcntl(1, F_DUPFD_CLOEXEC, 3)") for line in lines)
    return {"bytes": total, "eof": reads[-1][1] == 0, "reads": reads}


def replay(server, stage0, catalog, input_receipt, observer, work):
    base = json.loads((catalog / "replay.json").read_bytes())
    retained = json.loads(input_receipt.read_bytes())
    with session(server, work / "author") as client:
        assert client.call("inspect_spg", {})["packages"] == []
        restore(client, catalog, base, owner=(Path(retained["archive"]), retained["publication"]))
        helper = record(client, "project_helper", HELPER, ("suffix",))
        assert helper == retained["row"]
        publication, main, proof = author_main(client, large_window=True)
        subject = proof["subject"]
        assert subject["receive"]["buffer_capacity"] == WINDOW
        assert [entry["limit"] for entry in subject["receive"]["limit_certificates"]] == [
            WINDOW, 16385, 12289, 8193, 1285,
        ]
        archive = clean_git_package(work / "publication", publication)
    receipt = {"archive": str(archive), "publication": publication, "main": main, "helper": helper, "evidence": proof}
    (work / "receipt.json").write_text(json.dumps(receipt, sort_keys=True) + "\n")
    print("Published checked large-window main", publication["version_hash"], main["implHash"], flush=True)

    package_records = archived_function_rows(archive)
    index = {"package": publication, "dependencies": [
        {"package_name": name, **base["publications"][name]} for name in DEPENDENCIES
    ]}

    def cold(store):
        root = work / store
        root.mkdir()
        with session(server, root / "state", store) as client:
            assert client.call("inspect_spg", {})["packages"] == []
            restore(client, catalog, base, owner=(archive, publication))
            assert record(client, "main", main["implHash"], ("written", "reservation")) == main
            assert record(client, "project_helper", HELPER, ("suffix",)) == helper
            graph = package_tables(client, COMPILER)
            providers = {name: package_tables(client, name) for name in DEPENDENCIES}
            multi = selected(graph, "command_multi")
            keys, frame = source_frame(graph, multi)
            assert 98305 <= len(frame) < WINDOW
            links = tuple(base["publications"][library]["version_hash"] for library in ("builtin", "stdlib"))
            command = ["project-launcher-projector", *keys, *links]
            results = []
            for level in (0, 3):
                built = client.call("build_package", {
                    "package_name": COMPILER, "target": "linux-x86_64", "optimize": level == 3,
                    "expected_version_hash": publication["version_hash"], "expected_imports": publication["imports"],
                })
                manifest = built["build_inputs"]
                check_source_identities(graph, manifest, package_records)
                check_link_selection(manifest, index, {COMPILER: graph, **providers})
                assert built["ordinary_compiler_launcher"][main["implHash"]] == proof
                assert manifest["generated_source_sha256"] == subject["rust_sha256"]
                artifact = built["artifact"]
                execute(artifact, observer, root)
                case = root / f"o{level}"
                case.mkdir()
                project_capacity(artifact, graph, selected(graph, "capacity"), case)
                exact = receive_trace(artifact, case / "exact.strace", command, frame, WINDOW)
                full = receive_trace(artifact, case / "full.strace", command, b"\0" * WINDOW, WINDOW)
                ordinary = receive_trace(artifact, case / "ordinary.strace", ["project-call"], b"", 1285)
                results.append({"build": manifest, "exact": exact, "full": full, "ordinary": ordinary})
                print(store, f"O{level}", "read the complete command_multi frame", len(frame), flush=True)
        selection = select_bindings(graph["interfaces"], manifest["bindings"], len(package_records))
        return {"frame_sha256": sha256(frame).hexdigest(), "rows": len(graph["functions"]), "results": results,
                "selection": selection}

    with ThreadPoolExecutor(max_workers=2) as pool:
        file, sqlite = pool.map(cold, ("file", "sqlite"))
    assert file["frame_sha256"] == sqlite["frame_sha256"]
    assert file["selection"] == sqlite["selection"]
    for file_run, sqlite_run in zip(file["results"], sqlite["results"], strict=True):
        # The kernel can split pipe reads differently; the admitted byte counts
        # and final read outcome must agree.
        assert file_run["build"] == sqlite_run["build"]
        for label in ("exact", "full", "ordinary"):
            assert (file_run[label]["bytes"], file_run[label]["eof"]) == (
                sqlite_run[label]["bytes"], sqlite_run[label]["eof"])
    bundle = work / "checked-bundle"
    bundle.mkdir()
    index = bundle_inputs(bundle, catalog, base, archive, publication)
    (bundle / "stage0-bundle.pb").write_bytes(stored_value({**index, "profile": PROFILE}))
    selection = work / "binding-selection.json"
    selection.write_text(json.dumps(file["selection"], sort_keys=True) + "\n")
    seed, result = probe(stage0, [bundle, "--binding-selection", selection], work, "checked-stage0")
    assert (result.returncode, result.stderr) == (0, b""), result.stderr
    assert seed["stdout_sha256"] == subject["rust_sha256"]
    print("Standalone Stage 0 matched the enlarged launcher Rust", seed["stdout_sha256"], flush=True)
    (work / "large-window.json").write_text(json.dumps({
        "file": file, "sqlite": sqlite, "stage0": seed, "stage2_linked": False,
    }, sort_keys=True, indent=2) + "\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("server", "stage0", "catalog", "helper_receipt", "observer", "output"):
        parser.add_argument(arg, type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error("the replay requires Python assertions")
    args.output.mkdir()
    replay(args.server.resolve(strict=True), args.stage0.resolve(strict=True), args.catalog.resolve(strict=True),
           args.helper_receipt.resolve(strict=True), args.observer.resolve(strict=True),
           args.output.resolve(strict=True))
