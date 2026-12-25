"""Publish and cold-replay the framing read and stdout buffer operations."""

import argparse
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from bootstrap_current_frame_preflight_e2e import EMPTY, retain_interfaces, retain_types
from bootstrap_current_unified_regenerate import io
from unified_first_block_e2e import package_tables
from unified_framing_vector_e2e import (
    BUILD, FRAMING, PLAIN, apply, clean_git_package, create, digest, function, publish,
    raw, session, source, verify,
)
from unified_record_program_e2e import PINS, check_records, historical_sources, linux_providers, stage_records, witness

READ = "1fad70e06a6e9a29ac81e9ebd7e6044105e3c5dd0485672a5e17121d897fdc82"
WRITE = "0f7252112d269092bf1a4dcbe2b567191ff43bab5187be817003af2d48e00fe8"
OLD_OPTIONS = "febd06e3ed1a6f90e91dd2c36e5cb035894a6dcd87f4d1c3e514c607379267d1"


PAIRS = {
    "read_file": ("55587ba6b58db6d332908f1da4f18f91251d09c562fc2ab1ece18ad2e74375c3",
                  "cc5337169421b6e16457646ea438c3bdbe2378d58b1f0de59bb39f89a1e87944"),
    "write_bytes": ("4b741ecf4fce02339194368fea54515e45b3e0cb342469ad7393e05fbd74e787",
                    "64c672df44d88490d01f521e3ae9e7ff9ea112cbe3aaf42416ee5ce3539fcb20"),
}


def check_bindings(client, receipt):
    for package, names in (("syscalls", ["stat", "fstat", "close", "openat"]),
                           ("stdlib", ["io.open", "io.read", "io.stdout", "io.write_all", "File.dispose"])):
        tables = package_tables(client, package)
        for name in names:
            api, = (row for row in tables["interfaces"].values() if row["name"] == package + "." + name)
            pin, = (row["implHash"] for row in tables["bindings"].values()
                    if row["interfaceHash"] == api["interfaceHash"] and (row["arch"], row["os"]) == ("x86_64", "linux"))
            expected = dict(package_name=package, interface_hash=api["interfaceHash"], impl_hash=pin)
            assert expected in receipt["bindings"], (name, expected, receipt["bindings"])


def retain_open(client, project, tables):
    project, _ = retain_types(client, project, tables)
    project, _, write = retain_interfaces(client, project, tables)
    creation, = (r for r in tables["constants"].values() if r["name"] == "stdlib.FileCreation")
    project = apply(client, project, "creation", [
        write,
        {"op": "put_enum", "id": "creation", "name": creation["name"], "copy_policy": "copyable",
         "variants": [{"payload": [], **v} for v in creation["canonicalDeclaration"]["enumeration"]["variants"]]},
    ])
    assert project["identities"]["creation"] == creation["constantHash"]
    options, = (r for r in tables["structures"].values() if r["canonicalDeclaration"]["name"] == "stdlib.OpenOptions")
    fields = [dict(name=f["name"], type=f["kind"].get("scalar") or dict(constant_hash=f["kind"]["constantHash"]))
              for f in options["canonicalDeclaration"]["fields"]]
    project = apply(client, project, "options", [
        {"op": "put_structure", "id": "options", "name": "stdlib.OpenOptions", "copy_policy": "copyable",
         "parents": [], "fields": fields},
    ])
    assert project["identities"]["options"] == options["structImplHash"]
    interface, = (r for r in tables["interfaces"].values() if r["name"] == "stdlib.io.open")
    assert interface["publicContractHash"] == EMPTY
    project = apply(client, project, "open-interface", [
        {"op": "put_interface", "id": "open", "name": "stdlib.io.open", "public_contract": EMPTY,
         "signature": tables["function_signatures"][interface["functionSignatureHash"]]["functionSignatureContent"]},
    ])
    assert project["identities"]["open"] == interface["interfaceHash"]
    return project, options["structImplHash"]


def author(client, catalog, combined):
    base, requirements, _ = linux_providers(client, catalog)
    project = apply(client, create(client, FRAMING), "provider", requirements if combined else requirements[:1])
    pins = {}
    if combined:
        project, pins = stage_records(client, project)
    project, options = retain_open(client, project, package_tables(client, "stdlib"))
    changes = [PLAIN]
    for key, name in [(READ, "read_file"), (WRITE, "write_bytes")]:
        _, sig, body = source(FRAMING, key)
        sig = sig.replace("Usize", "USize")
        body = body.replace(OLD_OPTIONS, options).replace("Usize", "USize")
        changes.extend(function(name, sig, body))
        for before, after in ([("continue", "break"), ("length ..", "0 .."), (options, OLD_OPTIONS)]
                              if key == READ else [("return 2", "return 0"), ("&mut stdout", "&stdout")]):
            bad = body.replace(before, after)
            assert bad != body
            error = apply(client, project, "bad-" + digest("mutation", bad)[:12],
                          [PLAIN, *function(name, sig, bad)], succeeds=False)
            assert error["code"] in ("InvalidArguments", "ValidationFailed"), error
    project = apply(client, project, "file-buffers", changes)
    print("staged", project["identities"], flush=True)
    report = verify(client, project)["report"]["report"]
    assert report["file_buffer_native_source"] == "CHECKED_CONDITIONAL"
    framing = publish(client, project)
    records = raw(client, FRAMING)
    names = ("read_file", "write_bytes")
    assert set(records) == set(pins.values()) | {project["identities"][name] for name in names}
    check_records(records, pins)
    for name in names:
        pin = project["identities"][name]
        row = records[pin]
        assert row["providedContractHash"] == EMPTY and row["canonicalTextVersion"] == 1
        assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"])
        assert (pin, row["bodyHash"]) == PAIRS[name]
        identity = dict(body_hash=row["bodyHash"], function_signature_hash=row["functionSignatureHash"],
                        provided_contract_hash=EMPTY, arch="x86_64", os="linux")
        assert pin == digest("llmlang-implementation/v2", identity)
        print(name, pin, row["bodyHash"], flush=True)
    return (*base, framing), records


def observe(work, built):
    native = io.compile_witness(work, built, "O0", "file_buffer", rf"""
use restored::{{
    {built["exports"][FRAMING + ".read_file"]} as read_file,
    {built["exports"][FRAMING + ".write_bytes"]} as write_bytes,
}};
fn main() {{
    let count = || std::fs::read_dir("/proc/self/fd").unwrap().count();
    let before = count();
    let failed_sink = std::env::args().len() == 2;
    for _ in 0..16 {{
        let mut data = [0x99u8; 10];
        assert_eq!(read_file(b"sample", &mut data[1..9]).unwrap(), 7);
        assert_eq!(&data[1..6], b"ab\0cd");
        assert!(data[0] == 0x99 && data[6..] == [0x99;4]);
        data.fill(0x99);
        assert_eq!(read_file(b"sample", &mut data[..3]).unwrap(), 1);
        assert_eq!(&data[..3], b"ab\0");
        assert_eq!(read_file(b"sample", &mut data[..5]).unwrap(), 1);
        assert_eq!(read_file(b"empty", &mut data).unwrap(), 2);
        assert_eq!(read_file(b"missing", &mut data).unwrap(), 0);
        assert_eq!(read_file(b"sample\0tail", &mut data).unwrap(), 0);
        assert_eq!(read_file(b".", &mut data).unwrap(), 0);
        assert_eq!(write_bytes(b"ab\0cd").unwrap(), if failed_sink {{2}} else {{0}});
        assert_eq!(count(), before);
    }}
}}
""")
    (work / "sample").write_bytes(b"ab\0cd")
    (work / "empty").write_bytes(b"")
    result = subprocess.run([native], cwd=work,
                            capture_output=True, check=True, timeout=20)
    assert result.stdout == b"ab\0cd" * 16
    with open("/dev/full", "wb") as full, (work / "sample").open("rb") as readonly:
        for sink in (full, readonly):
            subprocess.run([native, "failed"], cwd=work, stdout=sink, check=True, timeout=20)


def exercise(server, catalog, work, stage0):
    if stage0:
        historical = historical_sources(stage0.resolve(strict=True), work, record_pins=PINS)
    target = {**BUILD, "package_name": FRAMING, "optimize": False}
    with session(server, work / "author", shutdown_timeout=60) as client:
        packages, records = author(client, catalog, bool(stage0))
        receipt = client.call("build_package", {
            **target, "expected_version_hash": packages[-1]["version_hash"],
        })["build_inputs"]
    with session(server, work / "cold", "sqlite", shutdown_timeout=60) as client:
        for p in packages:
            path = clean_git_package(work / p["package_name"], p)
            restored = client.call("import_package", {"path": str(path)})
            assert restored["version_hash"] == p["version_hash"] and restored["imports"] == p["imports"]
        assert raw(client, FRAMING) == records
        built = client.call("build_package", {**target, "expected_build_inputs": receipt})
        assert built["build_inputs"] == receipt
        check_bindings(client, receipt)
        if stage0:
            witness(work, built, historical[0])
        observe(work, built)
        print("recovered", packages[-1]["version_hash"], receipt["generated_source_sha256"], flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("catalog", type=Path)
    parser.add_argument("--stage0", type=Path, help="also publish and compare the twenty record programs")
    args = parser.parse_args()
    with TemporaryDirectory() as root:
        exercise(args.server.resolve(strict=True), args.catalog.resolve(strict=True), Path(root), args.stage0)
