"""Cross-store Git replay of admitted V16 and unified layout, export and data roots."""
from hashlib import sha256
import json
from pathlib import Path
import shutil
import struct
import subprocess
import sys
from tempfile import TemporaryDirectory

from bootstrap_spg_framing_e2e import MAGIC, independent_decoder
from exact_layout_target import EDITION, TARGET, exported, layout, select_type, structure
from linux_net_package import operations
from unified_cycle_e2e import apply, create, local, publish, scope, session, verify
from unified_recovery_e2e import durable_state, replace_frame
from unified_static_contract_e2e import declaration, slot
from unified_stdlib_byte_sequence_e2e import clean_git_package


PLAIN = {"op": "put_contract", "id": "plain", "rules": []}
LIMIT = {"op": "put_constant", "id": "limit", "name": "statics.limit", "type": "I32", "value": "17"}
FAMILIES = ("structures", "structure_layouts", "structure_types", "structure_bindings", "exports")


# Retained publications include their original verification history.
# Newly timed runs vary independently of the selected declaration bytes.
RETAINED = {
    "linux_net": ("v15", "29a22c8ec5b03134256c98ee758b8715f29359a9823ff10f357ea3ffc17864c4"),
    "darwin_io": ("v17", "ef37ccba3c10209756d44018be66800a7a78e15e6e3e202c683415d992d8ec6b"),
}
AUTHORED = {
    "exact_wire": ("v16", "2a0c0011a9802981da4d5b9feeac4722a11a4047266cf9163edb8fe9f061d3d9"),
    "linux_net": ("unified", "c14488b5c231c04545ebc85b4b8d868d8aecef21dd534c8f648f672131b52f24"),
    "statics": ("unified", "0f6eef0fd92964db68a6882ed0d3f83dea69edbf994c44853ee366ab342939d6"),
}


def check_wire(path, vector, *, retained):
    profile, expected = vector
    manifest = "manifest.pb" if profile == "unified" else "manifest.json"
    if profile != "unified":
        assert json.loads((path / manifest).read_bytes())["profile"] == "llmlang.spg.tables." + profile
    names = sorted(f.name for f in path.iterdir()
                   if (f.name == manifest or f.suffix == ".dump" or ".index." in f.name)
                   and (retained or not f.name.startswith("verification_runs.")))
    tables = {"v15": 15, "v16": 15, "v17": 16, "unified": 17}[profile]
    assert len(names) == 1 + 2 * (tables - int(not retained)), names
    digest = sha256()
    for name in names:
        digest.update(name.encode() + b"\0" + sha256((path / name).read_bytes()).digest())
    assert digest.hexdigest() == expected, (path, profile, digest.hexdigest())


def historical_state(state, store):
    if store == "file":
        assert not any((state / name).exists() for name in ("state.pb", "pending.pb", "pending.json"))
        return (state / "state.json").read_bytes()
    payload = durable_state(state, store)
    assert payload.startswith(b"{")
    return payload


def retained_exchange(binary, root):
    """Import historical declarations without native target execution."""
    sources = {}
    for name, vector in RETAINED.items():
        path = Path(__file__).resolve().parents[3] / "packages" / name
        checkout = clean_git_package(root / name, dict(package_name=name, package_path=path))
        check_wire(checkout, vector, retained=True)
        sources[name] = checkout
    expected = {}
    for store in ("file", "sqlite"):
        state = root / store
        with session(binary, state, store) as client:
            for name, checkout in sources.items():
                metadata = json.loads((checkout / "package.json").read_bytes())
                package = client.call("import_package", {"path": str(checkout)})
                assert package["snapshot_id"] == metadata["snapshot_id"]
                rows = inspect(client, package)
                assert expected.setdefault(name, rows) == rows
                if name == "darwin_io":
                    provider, = rows["imports"].values()
                    assert provider["provider"] == dict(abi="macos-aarch64-c", library="System",
                                                        linkage="system_library")
                    assert len(rows["functions"]) == 10
                else:
                    assert "imports" not in rows and len(rows["structure_bindings"]) == 1
            saved = historical_state(state, store)
            bad = root / ("mixed-" + store)
            shutil.copytree(sources["linux_net"], bad)
            for file in ("imports.dump", "imports.index.json"):
                shutil.copyfile(sources["darwin_io"] / file, bad / file)
                err = client.call("import_package", {"path": str(bad)}, succeeds=False)
                assert err["code"] == "ValidationFailed" and "v15 cannot carry " + file in err["message"], err
                assert historical_state(state, store) == saved
                (bad / file).unlink()
            # A stale V15 profile name must not hide the V17 provider table.
            mixed = root / ("relabel-" + store)
            shutil.copytree(sources["darwin_io"], mixed)
            manifest = mixed / "manifest.json"
            manifest.write_bytes(manifest.read_bytes().replace(b"tables.v17", b"tables.v15"))
            err = client.call("import_package", {"path": str(mixed)}, succeeds=False)
            assert "v15 cannot carry imports." in err["message"], err
            assert historical_state(state, store) == saved
        with session(binary, state, store) as client:
            for name, path in sources.items():
                metadata = json.loads((path / "package.json").read_bytes())
                assert inspect(client, metadata) == expected[name]
                check_wire(path, RETAINED[name], retained=True)
        print(store, "restored V15 and V17, refused three mixed-profile imports")


def selector(package):
    if "snapshot_id" in package:
        return {"snapshot_id": package["snapshot_id"]}
    return {"package_name": package["package_name"]}


def inspect(client, package):
    return client.call("inspect_spg", dict(selector(package), mode="raw"))["tables"]


def author(client):
    # The exact-layout language edition still uses the V16 registration.
    args = dict(name="exact_wire", language_version=EDITION)
    error = client.call("create_package", dict(args, unified=True), succeeds=False)
    assert error["code"] == "UnsupportedProfile", error
    draft = client.call("create_package", args)
    for op in (LIMIT, slot(1)):
        error = client.call("apply_change_set", dict(scope(draft), idempotency_key=op["id"],
                            operations=[op]), succeeds=False)
        assert "unsupported exact-layout capability" in error["message"], error
    wire = apply(client, draft, "wire",
                 {"op": "set_version", "version": "1", "expected_version": None}, PLAIN,
                 structure("header", "Header", [dict(name="port", type="U16"), dict(name="tag", type="U8")]),
                 layout("wire", "header", [dict(name="port", options=[dict(byte_order="net")])]),
                 *select_type("ty", "Header", "wire"),
                 *exported("make_wire_header", "() -> Structure<exact_wire.Header>",
                           "{ record::exact_wire::Header { port: 0x1234u16, tag: 7u8 } }", local("plain")))
    verify(client, wire)
    legacy = dict(client.call("commit_workspace", scope(wire)), package_name="exact_wire")

    record, = (op for op in operations() if op["op"] == "put_structure")
    function, api, binding, export = exported("value", "() -> I32", "{ return 3i32; }",
                                               local("plain"), owner="linux_net")
    net = apply(client, create(client, "linux_net"), "selected", record, layout("wire", "address", []),
                dict(op="put_structure_type", id="ty", layout=local("wire")),
                dict(op="bind_structure_type", name=record["name"], chosen_type=local("ty"),
                     expected_type=None, target_abi_profile=TARGET),
                PLAIN, function, dict(api, signature=function["signature"]), binding, export)
    verify(client, net)
    current = publish(client, net)
    selected = author_data(client, 7)
    for draft, package in ((wire, legacy), (net, current)):
        rows = inspect(client, package)
        version, = rows["versions"]
        ids = draft["identities"]
        binding, = rows["structure_bindings"].values()
        assert binding["typeHash"] == ids["ty"] and binding["versionHash"] == version
        assert binding["targetAbiProfile"] == {"abi": TARGET["abi"], "version": "1"}
        assert rows["structure_types"][ids["ty"]]["layoutHash"] == ids["wire"]
        assert all(len(rows[table]) == 1 for table in FAMILIES)
        assert next(iter(rows["exports"].values()))["versionHash"] == version
    return legacy, current, selected


def author_data(client, value):
    draft = create(client, "statics")
    request = {"workspace_id": draft["workspace_id"], "mode": "raw"}
    before = client.call("inspect_spg", request)
    invalid = dict(slot(value), canonical_initializer="State { n: 0, other: read() }")
    failure = client.call("apply_change_set", dict(scope(draft), idempotency_key="initializer-call",
                          operations=[*declaration(0), invalid]), succeeds=False)
    assert failure["code"] in ("InvalidArguments", "ValidationFailed"), failure
    assert client.call("inspect_spg", request) == before
    data = apply(client, draft, "data", *declaration(0), slot(value),
                 dict(LIMIT, value=str(value + 10)))
    proof, = verify(client, data)["report"]["report"]["state_construction_checks"]
    assert proof["status"] == "VERIFIED" and proof["state"] == {"n": 0, "other": value}
    selected = publish(client, data)
    records = inspect(client, selected)
    assert records["constants"][data["identities"]["limit"]]["canonicalDeclaration"] == {
        "literal": {"type": "I32", "signedValue": str(value + 10)}}
    manifest = records["versions"][selected["version_hash"]]["selectedManifest"]
    assert manifest["constants"] == [data["identities"]["limit"]]
    assert manifest["static_variables"] == [{
        "name": "counter", "content_hash": json.loads(data["identities"]["slot"])[2]}]
    return selected


def files(path):
    return {item.name: item.read_bytes() for item in path.iterdir()}


def mutations(package, original):
    historical = "snapshot_id" in package
    if historical:
        manifest = json.loads(original["manifest.json"])
        assert manifest["profile"] == "llmlang.spg.tables.v16"
        manifest["language_version"] = "2.5.8.1.1"
        yield {"manifest.json": json.dumps(manifest).encode()}
    else:
        yield {"manifest.pb": original["manifest.pb"].replace(b"2.5.8.1.1", b"2.5.9.1.1")}
    decode = independent_decoder()
    families = ("constants", "static_variables") if package["package_name"] == "statics" else FAMILIES
    for table in families:
        name = table + ".dump"
        dump = original[name]
        start = len(MAGIC)
        size, = struct.unpack_from("<I", dump, start)
        assert start + 40 + size == len(dump)
        raw = decode(dump)
        for changed in (raw + b"\xf8\x07\x01", raw[:-1]):
            yield {name: replace_frame(dump, start, len(dump), changed)}
        index = table + (".index.json" if historical else ".index.pb")
        yield {name: MAGIC, index: original["constants.index.json"] if historical else b""}


def check_rollback(client, store, package, source, expected, bad):
    shutil.copytree(source, bad)
    before = durable_state(client.state_dir, store)
    original = files(source)
    request = {"path": str(bad)}
    if "version_hash" in package:
        request["expected_current"] = {key: package[key] for key in ("version_hash", "imports")}
    count = 0
    for changes in mutations(package, original):
        for name, payload in changes.items():
            (bad / name).write_bytes(payload)
        err = client.call("import_package", request, succeeds=False)
        assert err["code"] == "ValidationFailed" and "content hash mismatch" not in err["message"], err
        assert durable_state(client.state_dir, store) == before
        assert not (client.state_dir / "pending-package").exists()
        assert inspect(client, package) == expected
        for name in changes:
            (bad / name).write_bytes(original[name])
        count += 1
    return count


def native(client, package, directory):
    legacy = "snapshot_id" in package
    for level in (0, 3):
        built = client.call("build_package", dict(selector(package), target="linux-x86_64",
                            artifact_kind="c_shared", optimize=bool(level)))
        body = """struct WIRE wire = llmlang_c_exact_make_wire_header();
            unsigned char *p = (unsigned char *)&wire;
            return !(sizeof wire == 4 && _Alignof(struct WIRE) == 2 &&
                     p[0] == 0x12 && p[1] == 0x34 && p[2] == 7);""" if legacy else (
            "return llmlang_c_exact_value() != 3;")
        binary = directory / f"{package['package_name']}-O{level}"
        ty, = inspect(client, package)["structure_types"]
        subprocess.run(["cc", "-std=c17", "-Wall", "-Werror", f"-O{level}",
                        "-include", built["header"], f"-DWIRE=llmlang_record_{ty}",
                        "-x", "c", "-", "-x", "none", built["artifact"], "-o", binary],
                       input=f"int main(void) {{ {body} }}", text=True, check=True, timeout=30)
        subprocess.run([binary], check=True, timeout=10)


def exercise(binary, root):
    previous = {}
    for source, target in (("file", "sqlite"), ("sqlite", "file")):
        work = root / source
        with session(binary, work / "author", source) as client:
            packages = author(client)
            rows = [inspect(client, p) for p in packages]
            paths = [clean_git_package(work / p["package_name"], p) for p in packages]
            for p, path in zip(packages, paths):
                check_wire(path, AUTHORED[p["package_name"]], retained=False)
                stable = {k: v for k, v in files(path).items()
                          if not k.startswith("verification_runs.") and k != "package.json"}
                assert previous.setdefault(p["package_name"], stable) == stable
        with session(binary, work / "successor", source) as client:
            successor = author_data(client, 8)
            changed = inspect(client, successor)
            replacement = clean_git_package(work / "changed", successor)
            assert changed["structures"] == rows[2]["structures"]
            for table in ("versions", "static_variables", "constants"):
                assert changed[table].keys().isdisjoint(rows[2][table])
        state = work / "restored"
        with session(binary, state, target) as client:
            for p, path, expected in zip(packages, paths, rows):
                imported = client.call("import_package", dict(path=str(path)))
                key = "snapshot_id" if "snapshot_id" in p else "version_hash"
                assert imported[key] == p[key] and inspect(client, p) == expected
        with session(binary, state, target) as client:
            refused = 0
            for p, path, expected in zip(packages, paths, rows):
                assert inspect(client, p) == expected
                refused += check_rollback(client, target, p, path, expected, work / ("bad-" + p["package_name"]))
                if "version_hash" in p:
                    live = state / "packages" / p["package_name"] / "@unified"
                    assert files(live) == files(path)
            for p in packages[:2]:
                native(client, p, work)
        with session(binary, state, target) as client:
            assert [inspect(client, p) for p in packages] == rows
            prior = packages[2]
            expected = {key: prior[key] for key in ("version_hash", "imports")}
            installed = client.call("import_package", {"path": str(replacement), "expected_current": expected})
            assert installed["version_hash"] == successor["version_hash"]
            saved = durable_state(state, target)
            stale = client.call("import_package", {"path": str(paths[2]), "expected_current": expected},
                                succeeds=False)
            assert "stale unified publication" in stale["message"], stale
            assert durable_state(state, target) == saved
        with session(binary, state, target) as client:
            assert inspect(client, successor) == changed
            assert files(state / "packages" / "statics" / "@unified") == files(replacement)
        print(source, "to", target, "restored 3 packages, refused", refused, "imports, passed 4 C runs")


if __name__ == "__main__":
    with TemporaryDirectory() as directory:
        binary = Path(sys.argv[1]).resolve()
        retained_exchange(binary, Path(directory) / "retained")
        exercise(binary, Path(directory))
