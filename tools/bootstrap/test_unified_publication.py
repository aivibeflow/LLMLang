"""Check the publication verifier's negative cases on one real authored package."""

import argparse
import json
from pathlib import Path
import shutil
import struct
from tempfile import TemporaryDirectory

from bootstrap import hello_stage_cycle as cycle, unified_publication as publication
from bootstrap_conformance import BootstrapError, require


def refuse(root, profile, body, diagnostic):
    try:
        publication.authenticate(root, profile, body)
    except BootstrapError as error:
        require(diagnostic in str(error), f"wrong refusal: {error}")
        return
    raise BootstrapError(f"accepted invalid publication: {diagnostic}")


def change_binding(root):
    path = root / "bindings.dump"
    raw = cycle.raw_record(path, raw_limit=publication.WIRE_MAX + 1)
    wire = publication.wire_bytes(raw)
    wire[4] = b"0" * 64
    key, row = publication.logical_row("bindings", wire)
    digest = publication.content_hash(key, row)
    rebuilt = b"".join(bytes(((tag << 3) | 2, len(value))) + value for tag, value in wire.items())
    # A complete literals-only LZ4 block, with no dependence on output
    # from the decoder being tested.
    length = len(rebuilt)
    extension = length - 15
    require(0 <= extension < 255, "unexpected binding test fixture size")
    block = bytes((0xf0, extension)) + rebuilt
    path.write_bytes(publication.MAGIC + struct.pack("<II", len(block), length) + bytes.fromhex(digest) + block)
    (root / "bindings.index.json").write_text(json.dumps({digest: 8}) + "\n")


def verify(package):
    metadata = publication.strict_json(package / "package.json")
    profile = metadata["name"]
    frame, _ = cycle.selected_frame(package, raw_limit=18432)
    body = cycle.split_frame(frame)[1].decode()
    require(publication.authenticate(package, profile, body)[-1] == frame, "authentic fixture differs")
    with TemporaryDirectory() as temp:
        base = Path(temp)
        for name in ("wrong-snapshot", "wrong-index", "wrong-body", "rehash-binding", "truncated"):
            shutil.copytree(package, base / name)

        bad = base / "wrong-snapshot"
        metadata["snapshot_id"] = "0" * 64
        (bad / "package.json").write_text(json.dumps(metadata))
        refuse(bad, profile, body, "snapshot differs")

        bad = base / "wrong-index"
        index = bad / "functions.index.json"
        pin, = publication.strict_json(index)
        index.write_text(json.dumps({pin: 9}))
        refuse(bad, profile, body, "index does not describe dump")

        refuse(base / "wrong-body", profile, body + "\n", "body or function selection differs")
        bad = base / "rehash-binding"
        change_binding(bad)
        refuse(bad, profile, body, "binding row")

        bad = base / "truncated"
        dump = bad / "verification_runs.dump"
        dump.write_bytes(dump.read_bytes()[:-1])
        refuse(bad, profile, body, "invalid frame length")
    print(f"{profile}: 5 publication refusals passed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("packages", type=Path, nargs="+")
    for package in parser.parse_args().packages:
        verify(package)
