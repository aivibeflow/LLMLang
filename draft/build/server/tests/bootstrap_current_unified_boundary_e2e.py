"""Probe the checked unified compiler's own package and named rows from cold stores."""

import argparse
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

from bootstrap_current_cold_boundary_e2e import call_projection_cases
from bootstrap_first_block_validator_leaves_e2e import DEPENDENCIES, archive_files, restore
from bootstrap_renderer_reference import render
from bootstrap_spg_framing_e2e import MAGIC, field_bytes, frames, independent_decoder
from bootstrap_stock_launcher_closure_e2e import selected
from bootstrap_stock_launcher_process_e2e import COMPILER, HELPER, record
from mcp_e2e import TestSession, connect_http
from mcp_test_daemon import daemon
from unified_first_block_e2e import package_tables
from unified_size_spelling_e2e import digest

sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "tools"))
from bootstrap.hello_stage_cycle import varint, wire_spans
from check_unified_vectors import stored_value

HOSTED = "llmlang.stage0.linux-x86_64.v1"
TARGET = "linux-x86_64"
VERSION = "7ba1fd1f0be18106aa61b89c90880e818ee616fc4cd15082137dde7f9f5364c5"
MAIN = "b16dd743f5ec31f5b4f9ad5de44304da24e17c2f4b0b6b8a8de86d58bcdc7a46"


def probe(executable, args, output, label, data=None):
    stdin = subprocess.DEVNULL if data is None else None
    result = subprocess.run([executable, *args], stdin=stdin, input=data, capture_output=True, timeout=120)
    if data is not None:
        (output / f"{label}.stdin").write_bytes(data)
    (output / f"{label}.stdout").write_bytes(result.stdout)
    (output / f"{label}.stderr").write_bytes(result.stderr)
    return {
        "args": list(map(str, args)), "status": result.returncode,
        "stdin_sha256": None if data is None else sha256(data).hexdigest(),
        "stdout_sha256": sha256(result.stdout).hexdigest(), "stdout_size": len(result.stdout),
        "stderr": result.stderr.decode(),
    }, result


def bundle_inputs(bundle, catalog, base, archive, publication):
    def copy(name, source, expected):
        shutil.copytree(source, bundle / name)
        return {"package_name": name, "path": name, "version_hash": expected["version_hash"],
                "imports": expected["imports"]}

    bundles = {"profile": HOSTED, "package": copy(COMPILER, archive, publication), "dependencies": []}
    for name in DEPENDENCIES:
        item = base["publications"][name]
        location = catalog / "packages" / name / "@unified"
        assert archive_files(location) == item["archive_files"]
        bundles["dependencies"].append(copy(name, location, item))
    return bundles


def archived_function_rows(package, *, ast_only=None):
    """Read named records directly and account for AST rows when explicitly requested."""
    dump = (package / "functions.dump").read_bytes()
    assert dump.startswith(MAGIC)
    decode = independent_decoder()
    result = {}
    for block in frames(dump):
        raw = decode(MAGIC + block)
        if ast_only is not None:
            offset = 0
            for expected_tag in (10, 18):
                tag, offset = varint(raw, offset)
                assert tag == expected_tag
                length, offset = varint(raw, offset)
                offset += length
            tag, _ = varint(raw, offset)
            if tag == 26:
                first, *_ = wire_spans(raw, (1, 2, 3, 4, 5, 6, 7))
                pin = raw[slice(*first)].decode("ascii")
                assert pin not in ast_only
                ast_only.add(pin)
                continue
        spans = wire_spans(raw, (1, 2, 4, 5, 6, 7, 8))
        pin, signature, body_hash, contract, arch, os_name, named = (raw[slice(*span)] for span in spans)
        assert named.startswith(b"\x08\x01\x12")
        length, start = varint(named, 3)
        assert 0 < length <= len(named) - start
        identity = pin.decode("ascii")
        assert identity not in result
        result[identity] = tuple(part.decode() for part in (
            signature, body_hash, contract, arch, os_name, named[start:start + length],
        ))
    return result


def check_source_identities(tables, manifest, archived):
    version = manifest["language_version"]
    registry = manifest["language_component_registry_digest"]
    assert tables["functions"].keys() == archived.keys()
    for pin, row in tables["functions"].items():
        signature = row["functionSignatureHash"]
        signature_text = tables["function_signatures"][signature]["functionSignatureContent"]
        signature_input = f"llmlang-function-signature/v2\0{version}\0sha256:{registry}\0{signature_text}"
        assert signature == sha256(signature_input.encode()).hexdigest(), signature
        assert row["canonicalTextVersion"] == 1 and row["canonicalBody"], pin
        assert archived[pin] == (signature, row["bodyHash"], row["providedContractHash"],
                                 row["arch"], row["os"], row["canonicalBody"]), pin
        assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"]), pin
        identity = {"function_signature_hash": signature, "body_hash": row["bodyHash"],
                    "provided_contract_hash": row["providedContractHash"]}
        if (row["arch"], row["os"]) != ("", ""):
            identity.update(arch=row["arch"], os=row["os"])
        assert pin == row["implHash"] == digest("llmlang-implementation/v2", identity), pin


def check_link_selection(inputs, index, tables, *, extra_members=()):
    packages = {item["package_name"]: item for item in (index["package"], *index["dependencies"])}
    expected = {}
    for importer, item in packages.items():
        for slot, version in item["imports"].items():
            provider, kind = slot.rsplit(":", 1)
            assert kind == "native_package" and packages[provider]["version_hash"] == version
            expected[(importer, provider)] = (version, packages[provider]["imports"])
    edges = inputs["resolved_dependencies"]
    assert len(edges) == len(expected)
    assert {(edge["importer"], edge["library"]): (edge["version_hash"], edge["imports"])
            for edge in edges} == expected

    chosen = inputs["bindings"]
    assert {row["package_name"] for row in chosen} == set(packages)
    interfaces = {(row["package_name"], row["interface_hash"]) for row in chosen}
    assert len(chosen) == len(interfaces) == 49 + len(extra_members)
    assert set(extra_members) <= {row["impl_hash"] for row in chosen if row["package_name"] == COMPILER}
    assert {row["impl_hash"] for row in chosen if row["package_name"] == COMPILER} == set(
        tables[COMPILER]["functions"]
    )

    def matches(row):
        return row["arch"] in ("", "x86_64") and row["os"] in ("", "linux")

    def specificity(row):
        return bool(row["arch"]) + bool(row["os"])

    for row in chosen:
        owner = tables[row["package_name"]]
        candidates = [binding for binding in owner["bindings"].values()
                      if binding["interfaceHash"] == row["interface_hash"] and matches(binding)
                      and matches(owner["functions"][binding["implHash"]])]
        rank = max(map(specificity, candidates))
        binding, = (entry for entry in candidates if specificity(entry) == rank)
        assert binding["implHash"] == row["impl_hash"], row


def source_frame(tables, pin):
    row = tables["functions"][pin]
    contract, signature = row["providedContractHash"], row["functionSignatureHash"]
    signature_text = tables["function_signatures"][signature]["functionSignatureContent"]
    values = (pin, row["canonicalBody"], contract, signature, row["arch"], row["os"], signature, signature_text)
    return (pin, contract, signature), field_bytes([value.encode() for value in values])


def observe(executable, output, bundle, tables, builds):
    records = {}
    for label, path in (("own-bundle", bundle), ("own-package", bundle / COMPILER)):
        item, result = probe(executable, [path], output, label)
        assert (result.returncode, result.stdout, result.stderr) == (1, b"", b""), result
        records[label] = item
    versions = {row["library"]: row["version_hash"] for row in builds["resolved_dependencies"]}
    links = (versions["builtin"], versions["stdlib"])
    dispatcher = selected(tables, "command_dispatch")
    dispatch = tables["functions"][dispatcher]["canonicalBody"]
    assert "let source_mode = 3_u8" in dispatch
    assert "starts [4] == ends [4] && starts [5] == ends [5]" in dispatch
    subjects = {name: selected(tables, name) for name in ("main", "row_projector")}
    assert all(pin not in dispatch for pin in subjects.values())
    subjects.update({f"function-{pin}": pin for pin in sorted(tables["functions"])
                     if pin not in subjects.values()})
    assert len(subjects) == 35
    for name, pin in subjects.items():
        keys, frame = source_frame(tables, pin)
        fits = len(frame) < 98305
        item, result = probe(executable, ["project-launcher-projector", *keys, *links],
                             output, name, frame)
        records[name] = {**item, "frame_bytes": len(frame), "fits_receive_window": fits,
                         "dispatcher": dispatcher,
                         "scope": [tables["functions"][pin][key] for key in ("arch", "os")]}
        if name in ("main", "row_projector"):
            assert fits
        assert (result.returncode, result.stdout, result.stderr) == (1, b"", b""), result
    _, data, expected = next(case for case in call_projection_cases() if case[2])
    item, result = probe(executable, ["project-call"], output, "project-call-control", data)
    assert (result.returncode, result.stdout, result.stderr) == (0, expected, b""), result
    records["project-call-control"] = item
    scalar = b"LSW\0c\0\0\0\x07"
    for label, data, expected in (("scalar-control", scalar, render(scalar, False, 255)),
                                  ("malformed-control", scalar[:-1], b"")):
        item, result = probe(executable, [], output, label, data)
        assert (result.returncode, result.stdout, result.stderr) == (0 if expected else 1, expected, b""), result
        records[label] = item
    return records


def record_compiler_inputs(work):
    compiler = shutil.which(os.environ.get("RUSTC", "rustc"))
    assert compiler
    script = work / "record-rustc"
    script.write_text(f"""#!{sys.executable}
from hashlib import sha256
import os
from pathlib import Path
import sys
for arg in sys.argv[1:]:
    source = Path(arg)
    if source.name == "package.rs" and source.is_file():
        data = source.read_bytes()
        Path({str(work)!r}, sha256(data).hexdigest() + ".rs").write_bytes(data)
os.execv({compiler!r}, [{compiler!r}, *sys.argv[1:]])
""")
    script.chmod(0o700)
    return {**os.environ, "RUSTC": str(script)}


def replay(server, stage0, catalog, receipt, output):
    base = json.loads((catalog / "replay.json").read_text())
    archive = Path(receipt["archive"]).resolve(strict=True)
    publication = receipt["publication"]
    assert publication["version_hash"] == VERSION
    bundle = output / "bundle"
    bundle.mkdir()
    index = bundle_inputs(bundle, catalog, base, archive, publication)
    wire = bundle / "stage0-bundle.pb"
    stale = {**index, "package": {**index["package"], "version_hash": "0" * 64}}
    assert stale["package"]["version_hash"] != publication["version_hash"]
    wire.write_bytes(stored_value(stale))
    wrong_pin, result = probe(stage0, [bundle], output, "stale-stage0-version")
    assert (result.returncode, result.stdout) == (1, b"")
    assert f"bundle publication pin mismatch for {COMPILER}".encode() in result.stderr
    wire.write_bytes(stored_value(index))
    seed, result = probe(stage0, [bundle], output, "standalone-stage0")
    assert (result.returncode, result.stdout, result.stderr) == (
        1, b"", b"UnsupportedProfile: Stage 0 does not support local constants\n",
    ), result
    requests = {"package_name": COMPILER, "target": TARGET, "expected_version_hash": publication["version_hash"],
                "expected_imports": publication["imports"]}
    source_records = archived_function_rows(bundle / COMPILER)

    def cold(store):
        work = output / store
        work.mkdir()
        with daemon(server, "--state-dir", work / "state", "--state-store", store,
                    env=record_compiler_inputs(work), shutdown_timeout=60) as (url, token), \
                connect_http(url, token=token, timeout=480) as connection:
            client = TestSession(connection, work / "state")
            assert client.call("inspect_spg", {})["packages"] == []
            restore(client, catalog, base, owner=(bundle / COMPILER, publication))
            assert record(client, "main", MAIN, ("written", "reservation")) == receipt["main"]
            assert record(client, "project_helper", HELPER, ("remaining", "suffix")) == receipt["helper"]
            tables = package_tables(client, COMPILER)
            dependencies = {name: package_tables(client, name) for name in DEPENDENCIES}
            names = ("functions", "bindings", "interfaces", "function_signatures",
                     "constants", "verification_obligations")
            records = {name: tables[name] for name in names}
            for name, rows in records.items():
                (work / f"{name}.json").write_text(json.dumps(rows, sort_keys=True))
            built = {}
            for level in (0, 3):
                build = client.call("build_package", {**requests, "optimize": level == 3})
                inputs = build["build_inputs"]
                check_source_identities(tables, inputs, source_records)
                check_link_selection(inputs, index, {COMPILER: tables, **dependencies})
                assert build["ordinary_compiler_launcher"][MAIN] == receipt["evidence"]
                rust_digest = inputs["generated_source_sha256"]
                assert rust_digest == receipt["evidence"]["subject"]["rust_sha256"]
                assert sha256((work / f"{rust_digest}.rs").read_bytes()).hexdigest() == rust_digest
                witness = work / f"o{level}"
                witness.mkdir()
                native = Path(build["artifact"])
                built[f"O{level}"] = {"build_inputs": inputs, "probes": observe(native, witness, bundle, tables, inputs),
                                      "artifact": str(native), "elf_sha256": sha256(native.read_bytes()).hexdigest()}
                print(f"{store} O{level}: own-package and main-row probes recorded", flush=True)
            return built, records

    with ThreadPoolExecutor(max_workers=2) as pool:
        file, sqlite = pool.map(cold, ("file", "sqlite"))
    assert file[1] == sqlite[1]
    for level in ("O0", "O3"):
        assert file[0][level]["build_inputs"] == sqlite[0][level]["build_inputs"]
        assert file[0][level]["probes"] == sqlite[0][level]["probes"]
    assert file[0]["O0"]["probes"] == file[0]["O3"]["probes"]
    rust_digest = receipt["evidence"]["subject"]["rust_sha256"]
    assert (output / "file" / f"{rust_digest}.rs").read_bytes() == (
        output / "sqlite" / f"{rust_digest}.rs"
    ).read_bytes()
    local_constants = file[1]["constants"]
    assert all(row["constantHash"] == key for key, row in local_constants.items())
    assert len(local_constants) == 3
    assert {row["name"] for row in local_constants.values()} == {
        "stdlib.FileAccess", "stdlib.IoError", "stdlib.ReadOutcome",
    }
    report = {
        "scope": "checked-current-unified-bootstrap-boundary", "bundle": index,
        "package_files": {name: archive_files(bundle / name) for name in (*DEPENDENCIES, COMPILER)},
        "seed_executables": {"stage0": sha256(stage0.read_bytes()).hexdigest(),
                             "server": sha256(server.read_bytes()).hexdigest()},
        "standalone_seed": seed, "stale_seed_pin": wrong_pin, "file": file[0], "sqlite": sqlite[0],
        "source_rows": len(file[1]["functions"]),
        "local_constants": {row["name"]: key for key, row in local_constants.items()},
        "stage2_linked": False,
    }
    (output / "boundary.json").write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("server", "stage0", "catalog", "publication_receipt", "output"):
        parser.add_argument(arg, type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error("the replay requires Python assertions")
    args.output.mkdir()
    replay(args.server.resolve(strict=True), args.stage0.resolve(strict=True),
           args.catalog.resolve(strict=True), json.loads(args.publication_receipt.read_text()),
           args.output.resolve(strict=True))
