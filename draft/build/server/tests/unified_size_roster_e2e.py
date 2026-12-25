"""Refuse stale authority before changing a File catalog or publishing Darwin declarations."""

import argparse
from pathlib import Path
import shutil
import sys
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "tools/bootstrap"))
import regenerate_size_roster as roster


def check(binary, work):
    paths, _, _ = roster.inventory()
    source = paths["darwin_io"]
    witness = roster.EVIDENCE
    roster.check_evidence(source, witness)
    stale = work / "changed.json"
    for group, field, value in [
        ("system_linkages", "linkage", "static"),
        ("system_linkages", "source_digest", "a" * 64),
        ("abi_proofs", "abi", "linux-x86_64-sysv"),
        ("abi_proofs", "source_digest", "b" * 64),
    ]:
        document = roster.read(witness)
        document[group][0][field] = value
        roster.save(stale, document)
        try:
            roster.check_evidence(source, stale)
        except AssertionError:
            continue
        raise AssertionError(f"substituted witness accepted for {group}.{field}")

    state = work / "file"
    scope = "darwin_io@0.3.0"
    with roster.io.session(binary, state) as client:
        old = client.call("import_package", {"path": str(source)})
        assert old["snapshot_id"] == roster.DARWIN
    saved = state / "packages/darwin_io/0.3.0"
    shutil.copytree(source, saved)
    before = roster.io.archive_files(state)
    for group, message in [
        ("abi_proofs", "no ABI proof for macos-aarch64-c"),
        ("system_linkages", f"missing proven system linkage for {roster.SYSTEM}"),
    ]:
        document = roster.read(witness)
        document[group] = []
        roster.save(stale, document)
        error = roster.migrate(binary, state, scope, stale)
        assert message in error["refusal"], error
        assert before == roster.io.archive_files(state)
    first = roster.migrate(binary, state, scope, witness)
    assert first["converted"] == ["darwin_io"]
    assert first["publications"][roster.DARWIN]["version_hash"] == roster.DECLARATIONS
    assert roster.io.archive_files(source) == roster.io.archive_files(saved)
    package = saved.parent / "@unified"
    clone = roster.io.clean_git_package(work / "git", {"package_path": package, "package_name": "darwin_io"})
    expected = None
    for backend in ("file", "sqlite"):
        with roster.io.session(binary, work / ("cold-" + backend), backend) as client:
            result = client.call("import_package", {"path": str(clone)})
            assert result["verification_status"] == "unchecked"
            assert result["version_hash"] == roster.DECLARATIONS and result["imports"] == roster.SHARED
            rows = roster.declarations(client, clone)
            if expected is not None:
                assert rows == expected
            expected = rows
    print("Matched ten exact declarations on both cold stores. No Darwin binary was built.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error("replay requires assertions")
    with TemporaryDirectory() as tmp:
        check(args.server.resolve(strict=True), Path(tmp))
