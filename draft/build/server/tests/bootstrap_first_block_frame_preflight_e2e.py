"""Replay the conditional frame preflight in the restored 26-row compiler workspace.

Supply the combined Linux I/O and vector receipt and the retained output of
bootstrap_first_block_validator_leaves_e2e.py. The probe does not publish.
"""

import argparse
from hashlib import sha256
import json
from pathlib import Path
from tempfile import TemporaryDirectory

from bootstrap_current_frame_preflight_e2e import (
    APPEND,
    COMPILER,
    RENDERER,
    RUN_FRAME,
    TARGET,
    VALIDATOR,
    archived_source,
    check_staged_frame,
    expect_refusal,
    import_receipt,
    session,
    stage_frame_dependencies,
)
from bootstrap_first_block_validator_leaves_e2e import BASE_OWNER, COMPONENT, PROVIDERS, STDLIB, archive_files
from unified_first_block_e2e import open_workspace, package_tables


def check_backend(server, directory, backend, linux_io, io_receipt, leaves, leaf_receipt, source):
    with session(server, directory, backend, shutdown_timeout=60) as client:
        assert not client.call("inspect_spg", {})["packages"]
        tables = import_receipt(client, linux_io, io_receipt)
        stdlib = io_receipt["publications"]["stdlib"]
        assert stdlib["version_hash"] == STDLIB and APPEND in stdlib["exports"]

        publication = leaf_receipt["publication"]
        archive = leaves / "packages" / COMPILER / "@unified"
        assert archive_files(archive) == publication["archive_files"]
        imported = client.call("import_package", {"path": str(archive)})
        assert imported["version_hash"] == publication["version_hash"] == COMPONENT
        assert imported["imports"] == publication["imports"] == {"stdlib:native_package": STDLIB}

        owner = package_tables(client, COMPILER)
        functions = owner["functions"]
        assert len(functions) == 26
        assert set(leaf_receipt["provider_pins"].values()) <= functions.keys()
        assert not {RUN_FRAME, VALIDATOR, RENDERER} & functions.keys()
        workspace = open_workspace(client, COMPILER)
        assert expect_refusal(
            client, workspace, "missing-stdin", source, "requires the exact stdlib.io.stdin prototype",
            code="InvalidArguments", functions=functions,
        ) is None

        workspace, interfaces, records, append = stage_frame_dependencies(
            client, workspace, tables, stdlib, source, functions=functions,
        )
        assert append is not None
        queries = check_staged_frame(
            client, workspace, tables, stdlib, source, interfaces, records, append, functions=functions,
        )

        changed = source.replace("used - split < 9", "used - split < 8", 1)
        assert changed != source
        assert expect_refusal(
            client, workspace, "changed-window", changed,
            "preserve the ordered header and both bounded record windows", functions=functions,
        ) is None
        assert package_tables(client, COMPILER) == owner
        print(f"{backend}: exact run_frame and three controls refused atomically; "
              f"conditional I/O, window, ownership and append queries: {queries}", flush=True)
        return queries


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path, help="unified-conformance daemon")
    parser.add_argument("linux_io", type=Path, help="combined Linux I/O and vector receipt directory")
    parser.add_argument("leaves", type=Path, help="retained 26-row validator leaf receipt directory")
    args = parser.parse_args()
    io_receipt = json.loads((args.linux_io / "replay.json").read_text())
    assert io_receipt["schema"] == "llmlang-linux-io-regeneration/v2" and io_receipt["target"] == TARGET
    leaf_receipt = json.loads((args.leaves / "replay.json").read_text())
    assert leaf_receipt["schema"] == "llmlang-first-block-validator-leaves/v1"
    assert leaf_receipt["target"] == TARGET and leaf_receipt["base"] == BASE_OWNER
    assert leaf_receipt["provider_pins"] == {name: pin for name, (_, pin) in PROVIDERS.items()}
    source = archived_source()
    assert sha256(source.encode()).hexdigest() == "77970f394d261e8f65b3a5f4558618d288e1ffaa82a695fd71d3d1b23a0b83d6"
    with TemporaryDirectory(prefix="bootstrap-first-block-frame-preflight-") as temporary:
        queries = {
            check_backend(args.server, Path(temporary) / backend, backend, args.linux_io, io_receipt,
                          args.leaves, leaf_receipt, source)
            for backend in ("file", "sqlite")
        }
    assert len(queries) == 1, queries


if __name__ == "__main__":
    main()
