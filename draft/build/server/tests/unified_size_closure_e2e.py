"""Repeat the scoped U149 publication and replay its exact O0 Linux import closure."""
import argparse
import copy
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

from bootstrap_current_unified_boundary_e2e import archived_function_rows, check_source_identities
import unified_stdlib_byte_sequence_e2e as seq

sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "tools/bootstrap"))
import regenerate_linux_io as io


def inspect(client, path, inputs, pins):
    tables = client.call("inspect_spg", {"package_name": "stdlib", "mode": "raw"})["tables"]
    check_source_identities(tables, inputs, archived_function_rows(path))
    for name, pin in pins.items():
        row = tables["functions"][pin]
        signature = row["functionSignatureHash"]
        text = tables["function_signatures"][signature]["functionSignatureContent"]
        old, expected, _ = seq.fixture(name, seq.ORIGINAL if name == "first_byte" else seq.UPDATE)
        assert text == expected and "USize" in text and "Usize" not in text
        check = seq.inspect if name == "first_byte" else seq.inspect_update
        check(client, pin, old)
        interface = seq.digest("llmlang-server-interface-v2", {
            "name": f"stdlib.{name}", "public_contract_hash": old["providedContractHash"],
            "function_signature_hash": signature,
        })
        assert interface in tables["interfaces"]
        assert [(b["package_name"], b["impl_hash"]) for b in inputs["bindings"]
                if b["interface_hash"] == interface] == [("stdlib", pin)]


def author(server, work, store):
    review = json.loads(io.REVIEW.read_bytes())
    seek = json.loads(io.LSEEK_REVIEW.read_bytes())
    with io.session(server, work / "state", store) as client:
        builtin = io.author_builtin(client, review["descriptor_catalog"])
        syscalls, impls = io.author_syscalls(client, builtin, review, seek)
        io.author_stdio(client, syscalls, review)
        opened = client.call("open_workspace", {"package_name": "stdlib"})
        changes = []
        for name, old, rule in [("first_byte", seq.ORIGINAL, seq.SEARCH_RULE),
                                ("append_byte", seq.UPDATE, seq.UPDATE_RULE)]:
            archived, signature, source = seq.fixture(name, old)
            member = seq.operations(name, signature, source, rule)
            stale = copy.deepcopy(member)
            stale[2].pop("signature")
            stale[2]["function_signature_hash"] = archived["functionSignatureHash"]
            error = seq.apply(client, opened, f"old-{name}", stale, succeeds=False)
            assert error["code"] == "ValidationFailed" and archived["functionSignatureHash"] in error["message"]
            changes.extend(member)
        staged = seq.apply(client, opened, "size-members", changes)
        report = seq.verify(client, staged)["report"]["report"]
        checks = report["sequence_checks"]
        assert len(checks) == 4 and {c["kind"] for c in checks} == {"body_conformance", "public_refinement"}
        assert report["file_write_all_native_source"] == "CHECKED_CONDITIONAL"
        root = seq.publish(client, staged)
        pins = {n: staged["identities"][n] for n in ("first_byte", "append_byte")}
        assert root["imports"] == {"syscalls:native_package": syscalls["version_hash"]}
        assert syscalls["imports"] == {"builtin:native_package": builtin["version_hash"]}
        paths, publications = {}, {}
        for pub in (builtin, syscalls, root):
            name = pub["package_name"]
            paths[name] = seq.clean_git_package(work / name, pub)
            files = io.archive_files(paths[name])
            assert files == io.archive_files(Path(pub["package_path"]))
            publications[name] = {**{k: pub[k] for k in ("package_name", "version_hash", "imports")},
                                  "files": {k: v for k, v in files.items() if k not in io.HISTORY_FILES}}
        built = io.build(client, root, False)
        assert built["verification_status"] == "unchecked"
        inputs = built["build_inputs"]
        assert len(inputs["resolved_dependencies"]) == 2
        assert {(e["importer"], e["library"], e["version_hash"]) for e in inputs["resolved_dependencies"]} == {
            ("stdlib", "syscalls", syscalls["version_hash"]), ("syscalls", "builtin", builtin["version_hash"])}
        inspect(client, paths["stdlib"], inputs, pins)
        return paths, (publications, inputs, pins, io.check_named_syscalls(client, impls), impls)


def cold(server, work, paths, receipt):
    publications, inputs, pins, records, impls = receipt
    with io.session(server, work / "cold", "sqlite") as client:
        assert client.call("inspect_spg", {})["packages"] == []
        for name in ("stdlib", "syscalls"):
            error = client.call("import_package", {"path": str(paths[name])}, succeeds=False)
            assert error["code"] == "MissingDependency", error
        for name, publication in publications.items():
            actual = client.call("import_package", {"path": str(paths[name])})
            assert actual["verification_status"] == "unchecked"
            assert all(actual[k] == publication[k] for k in ("imports", "version_hash"))
        assert records == io.check_named_syscalls(client, impls)
        inspect(client, paths["stdlib"], inputs, pins)
        stale = copy.deepcopy(inputs)
        next(b for b in stale["bindings"] if b["impl_hash"] == pins["first_byte"])["impl_hash"] = seq.ORIGINAL
        historical, = json.loads((io.ROOT / "draft/packages/syscalls/versions.json").read_bytes())
        assert historical["version"] == "39"
        for change in [{"expected_version_hash": seq.STDLIB_0942},
                       {"expected_imports": {"syscalls:native_package": historical["versionHash"]}},
                       {"expected_build_inputs": stale}]:
            error = client.call("build_package", {**seq.BUILD, "optimize": False, **change}, succeeds=False)
            assert error["code"] == "MissingDependency", error
        built = io.build(client, publications["stdlib"], False, inputs)
        assert built["verification_status"] == "unchecked"
        assert built["build_inputs"] == inputs
        io.observe_stderr(work, built, "O0")
        exports = built["exports"]
        runner = io.compile_witness(work, built, "O0", "sizes", f"""
fn main() {{
    let mut bytes = [3u8, 9];
    assert_eq!(restored::{exports['stdlib.append_byte']}(&mut bytes, 1u64, 7).unwrap(), 2u64);
    assert_eq!(restored::{exports['stdlib.append_byte']}(&mut bytes, u64::MAX, 8).unwrap(), u64::MAX);
    assert_eq!(restored::{exports['stdlib.first_byte']}(&bytes, 7).unwrap(), Some(1u64));
    assert_eq!(restored::{exports['stdlib.first_byte']}(&bytes, 8).unwrap(), None);
}}
""")
        subprocess.run([runner], check=True, timeout=30)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    binary = parser.parse_args().server.resolve(strict=True)
    if not __debug__:
        raise RuntimeError("replay requires assertions")
    with TemporaryDirectory() as directory:
        work = Path(directory)
        paths, receipt = author(binary, work / "file", "file")
        _, second = author(binary, work / "sqlite", "sqlite")
        assert receipt == second
        cold(binary, work, paths, receipt)
        print(json.dumps({"versions": {n: p["version_hash"] for n, p in receipt[0].items()},
                          "implementations": receipt[2]}, sort_keys=True))
