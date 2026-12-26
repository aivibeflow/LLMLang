"""Restore one named dependency graph from Git and exercise refusal before publication."""
from contextlib import closing
from copy import deepcopy
from pathlib import Path
import shutil
import sqlite3
import struct
import subprocess
import sys
from tempfile import TemporaryDirectory

from bootstrap_spg_framing_e2e import independent_decoder, MAGIC
from unified_cycle_e2e import author, check_publication_links
from unified_duplicates_e2e import session
from unified_stdlib_byte_sequence_e2e import clean_git_package


def damaged_functions(dump, entry):
    """Change one Protobuf record in a valid literal-only LZ4 block.

    The decoder must reject the typed record before comparing the frame
    digest. All other frames retain their bytes and their relative order.
    """
    decode = independent_decoder()
    offset = len(MAGIC)
    while offset < len(dump):
        size, = struct.unpack_from("<I", dump, offset)
        end = offset + 40 + size
        raw = decode(MAGIC + dump[offset:end])
        if entry["canonicalBody"].encode() in raw:
            break
        offset = end
    else:
        raise AssertionError("missing named caller")
    direct, package = (r["reference"] for r in entry["scalarReferences"])
    direct_pin = direct["impl_hash"].encode()
    interface = package["required_interface_hash"].encode()
    zero = b"0" * 64
    for before, after in [
        (b"\x08\x01\x12", b"\x08\x7f\x12"),  # unsupported text version
        (b"\x08\x01\x12", b"\x10\x01\x12"),  # missing version
        (b"\x0a@" + direct_pin, b"\x0a@" + zero),
        (b"\x0a@" + direct_pin, b"\x32@" + direct_pin),  # no direct pin
        (b"\x12@" + direct["required_contract_hash"].encode(), b"\x12@" + zero),
        (interface, zero),
        (b"\x1a@" + interface, b"\x32@" + interface),  # no package interface
        (package["function_signature_hash"].encode(), zero),
        (entry["implHash"].encode(), zero),
        (entry["bodyHash"].encode(), zero),
    ]:
        assert raw.count(before) == 1
        edited = raw.replace(before, after)
        yield replace_frame(dump, offset, end, edited)


def replace_frame(dump, offset, end, edited):
    assert len(edited) >= 15
    repeat, rest = divmod(len(edited) - 15, 255)
    block = b"\xf0" + b"\xff" * repeat + bytes([rest]) + edited
    frame = struct.pack("<II", len(block), len(edited)) + dump[offset + 8:offset + 40] + block
    assert independent_decoder()(MAGIC + frame) == edited
    return dump[:offset] + frame + dump[end:]


def semantic_variants(path):
    """Exercise canonical decoding before frame hashes and graph checks after them."""
    unknown = b"\xf8\x07\x01"  # unknown field 127, varint 1
    manifest = (path / "manifest.pb").read_bytes()
    current, other = b"2.5.8.1.1", b"2.5.9.1.1"
    assert manifest.count(current) == 2
    for changed, reason in (
        (manifest + unknown, "noncanonical unified manifest"),
        (manifest.replace(current, other, 1), "profile must equal language_version"),
        (manifest.replace(current, other), "function signature hash mismatch"),
        (manifest[:-1], "unreadable Protobuf"),
    ):
        yield {"manifest.pb": changed}, reason
    for table in ("imports", "bindings", "interfaces", "contracts", "contract_rules",
                  "function_signatures", "versions", "verification_obligations", "verification_runs"):
        name = table + ".dump"
        dump = (path / name).read_bytes()
        start = len(MAGIC)
        size, = struct.unpack_from("<I", dump, start)
        end = start + 40 + size
        raw = independent_decoder()(dump[:end])
        yield {name: replace_frame(dump, start, end, raw + unknown)}, "noncanonical"
    # Well-formed empty tables with matching indexes leave dangling references.
    for table, reason in (("contracts", "contract_rules["),
                          ("verification_obligations", "verification run references a missing obligation"),
                          ("bindings", "selected binding")):
        yield {table + ".dump": MAGIC, table + ".index.pb": b""}, reason


def durable_state(state, store):
    if store == "file":
        assert not (state / "pending.pb").exists() and not (state / "pending.json").exists()
        return (state / "state.pb").read_bytes()
    with closing(sqlite3.connect((state / "state.sqlite3").as_uri() + "?mode=ro", uri=True)) as db:
        (key, payload), = db.execute("SELECT key, payload FROM server_state")
        assert key == "state"
        return payload


def tables(client, package):
    return client.call("inspect_spg", {"package_name": package["package_name"], "mode": "raw"})["tables"]


def exercise(binary, work):
    with session(binary, work / "author") as client:
        provider, consumer = author(client)
        name = consumer["package_name"]
        request = {"package_name": name, "target": "linux-x86_64"}
        built = client.call("build_package", request)
        expected = tables(client, consumer)
        entry, = [row for row in expected["functions"].values() if row.get("scalarReferences")]
        assert entry["canonicalTextVersion"] == 1
        paths = [clean_git_package(work / p["package_name"], p) for p in (provider, consumer)]
    bad = work / "incomplete"
    shutil.copytree(paths[1], bad)
    for store in ("file", "sqlite"):
        state = work / store
        live = state / "packages" / name / "@unified"
        with session(binary, state, store) as client:
            error = client.call("import_package", {"path": str(paths[1])}, succeeds=False)
            assert error["code"] == "MissingDependency", error
            client.call("import_package", {"path": str(paths[0])})
            before = client.call("inspect_spg", {})["packages"]
            durable = durable_state(state, store)
            variants = [({file: (bad / file).read_bytes()[:-1]}, None) for file in (
                "functions.dump", "functions.index.pb", "function_features.pb",
                "versions.dump", "verification_runs.dump", "package.pb", "imports.index.pb")]
            variants.extend(({"functions.dump": damaged}, None) for damaged in
                            damaged_functions((bad / "functions.dump").read_bytes(), entry))
            variants.extend(semantic_variants(bad))
            for changes, reason in variants:
                for file, damaged in changes.items():
                    (bad / file).write_bytes(damaged)
                error = client.call("import_package", {"path": str(bad)}, succeeds=False)
                assert error["code"] == "ValidationFailed", (list(changes), error)
                assert "content hash mismatch" not in error["message"], error
                assert reason is None or reason in error["message"], error
                assert client.call("inspect_spg", {})["packages"] == before
                assert durable_state(state, store) == durable
                assert not live.exists() and not (state / "pending-package").exists()
                for file in changes:
                    shutil.copyfile(paths[1] / file, bad / file)
            imported = client.call("import_package", {"path": str(paths[1])})
            assert imported["verification_status"] == "unchecked"
            assert tables(client, consumer) == expected
        with session(binary, state, store) as client:
            check_publication_links(client, consumer)
            exact = dict(request, expected_dependencies=built["resolved_dependencies"],
                         expected_build_inputs=built["build_inputs"])
            for field in ("bindings", "generated_source_sha256", "dependencies"):
                stale = deepcopy(exact)
                if field == "dependencies":
                    stale["expected_dependencies"].clear()
                elif field == "bindings":
                    stale["expected_build_inputs"][field].pop()
                else:
                    stale["expected_build_inputs"][field] = "0" * 64
                error = client.call("build_package", stale, succeeds=False)
                assert error["code"] == "MissingDependency", error
            restored = client.call("build_package", exact)
            assert restored["build_inputs"] == built["build_inputs"]
            assert restored["resolved_dependencies"] == built["resolved_dependencies"]
            run = subprocess.run([restored["artifact"]], capture_output=True, timeout=10)
            assert run.returncode == 3 and not run.stdout and not run.stderr, run
            saved = durable_state(state, store)
            original = (bad / "functions.dump").read_bytes()
            (bad / "functions.dump").write_bytes(original[:-1])
            error = client.call("import_package", {"path": str(bad)}, succeeds=False)
            assert error["code"] == "ValidationFailed" and durable_state(state, store) == saved
            (bad / "functions.dump").write_bytes(original)
            client.call("import_package", {"path": str(paths[1])})
            assert tables(client, consumer) == expected
            for file in paths[1].iterdir():
                assert file.read_bytes() == (live / file.name).read_bytes(), file
        print(store, "restored exact graph, history and native exit 3, refused", len(variants) + 2,
              "imports and 3 receipts")


if __name__ == "__main__":
    with TemporaryDirectory() as root:
        exercise(Path(sys.argv[1]).resolve(), Path(root))
