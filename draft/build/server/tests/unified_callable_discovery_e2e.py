"""ADR-054 exact callback selectors across ordinary MCP and clean Git recovery."""

import json
from pathlib import Path
import shutil
import sys
from tempfile import TemporaryDirectory

from mcp_e2e import local, scope
from unified_cycle_e2e import apply, publish, verify
from unified_duplicates_e2e import create, session
from unified_lifecycle_repin_e2e import pin
from unified_native_lifecycle_e2e import provider
from unified_parameter_discovery import LINUX, TOOL, exact, named, query
from unified_record_callback_repin_e2e import setup_record, bind, fn, LINUX as TARGET
from unified_record_mutation import declarations, operation
from unified_stdlib_byte_sequence_e2e import clean_git_package

CLIENT = dict(package_name="client")
VENDOR = dict(package_name="vendor")


def rejected(c, selection, params, code="InvalidArguments", **opts):
    e = c.call(TOOL, dict(scope=selection, target=LINUX, parameters=params, **opts), succeeds=False)
    assert e["code"] == code, e


def author(c):
    app, record, operand, thunk, plain, first, _, pub = setup_record(c, "shared_library_only")
    tables = c.call("inspect_spg", dict(workspace_id=app["workspace_id"], mode="raw"))["tables"]
    (layout,) = tables["structure_layouts"]
    member = f"Structure<{record}:{layout}>"
    cb = f"CFunction<{member},{member}>"
    (inner,) = [
        h
        for h, r in tables["function_signatures"].items()
        if r["functionSignatureContent"] == f"unsafe (value: {operand}) -> {operand}"
    ]
    (contract,) = [k for k in tables["contracts"] if k != plain]
    requirement = dict(signature_hash=inner, required_contract_hash=contract)
    params = [exact(json.loads(operand)), exact(dict(callable=requirement))]
    (consumer,) = query(c, scope(app), params)["matches"]
    assert "interface_name" not in consumer and consumer["contract_hash"] == plain
    carrier, foreign = query(c, scope(app), [exact(cb), params[0]])["matches"]
    assert foreign["impl_hash"] == first["identities"]["ffi"]
    assert carrier["function_signature_content"] == f"unsafe (n: {operand}, arg: {cb}) -> {operand}"
    assert foreign["function_signature_content"] == f"unsafe (x: {cb}, p: {operand}) -> {operand}"
    outer = f"unsafe (n: {operand}) -> {operand}"
    w = apply(
        c,
        app,
        "entry",
        fn("entry", outer, "{ return unsafe { vendor::adapt(" + thunk + ", n) }; }", plain, **TARGET),
        dict(op="put_interface", id="api", name="client.transform", signature=outer, public_contract=plain),
        bind("", "api", "entry", TARGET),
        dict(
            op="put_export",
            interface=local("api"),
            declaration=dict(abi="linux-x86_64-sysv", symbol="llmlang_c_transform"),
        ),
    )
    checks = verify(c, w)["dependency_upgrade"]["checks"]
    (retained,) = [row for row in checks if row["qualified_interface"] == "vendor.compute"]
    assert retained["status"] == "VERIFIED"
    pin_info = retained["retained_callback"]["inputs"]["requirement"]
    assert pin_info["required_contract_hash"] == contract and pin_info["function_signature_hash"] == inner
    client = publish(c, w)
    return [pub, client], (json.loads(operand), layout, cb, requirement, plain, [carrier, foreign, consumer])


def check(c, data):
    record, layout, cb, requirement, plain, expected = data
    a, b = exact(record), exact(cb)
    pin = exact(dict(callable=requirement))
    page = query(c, CLIENT, [a, b], limit=1)
    rest = query(c, CLIENT, [b, a], cursor=page["next_cursor"])
    rows = page["matches"] + rest["matches"]
    assert rows == query(c, CLIENT, [b, a])["matches"] and "next_cursor" not in rest
    assert rows[1]["interface_name"] == "vendor.adapt"
    assert query(c, VENDOR, [a, b])["matches"][1] == rows[1]
    assert not query(c, CLIENT, [a, b], target=None)["matches"]
    assert not query(c, CLIENT, [a, b], target="macos-aarch64")["matches"]
    (consumer,) = query(c, CLIENT, [pin, a])["matches"]
    assert query(c, CLIENT, [a, pin], target=None)["matches"] == [consumer]
    for row, old in zip([*rows, consumer], expected, strict=True):
        for key in ("impl_hash", "function_signature_hash", "function_signature_content", "contract_hash"):
            assert row[key] == old[key]
        owner = c.call("inspect_spg", dict(package_name=row["package_name"], mode="raw"))
        assert row["version_hash"] == owner["version_hash"]
        assert (
            row["function_signature_content"]
            == owner["tables"]["function_signatures"][row["function_signature_hash"]][
                "functionSignatureContent"
            ]
        )
    for changed in (
        dict(requirement, signature_hash=consumer["function_signature_hash"]),
        dict(requirement, required_contract_hash=plain),
    ):
        assert not query(c, CLIENT, [a, exact(dict(callable=changed))])["matches"]
    for other in (cb.replace(layout, "e" * 64, 1), cb.replace(record["struct_impl_hash"], "d" * 64, 1)):
        assert not query(c, CLIENT, [a, exact(other)])["matches"]
    for selectors in (
        [a, a],
        [b, b],
        [b],
        [pin, pin],
        [a, dict(pin, passing="shared")],
        [dict(b, passing="exclusive"), a],
    ):
        assert not query(c, CLIENT, selectors)["matches"], selectors
    for bad in (
        dict(callable=dict(requirement, abi="C")),
        dict(callable=[*requirement.values()]),
        dict(callable={"signature_hash": requirement["signature_hash"]}),
        dict(callable=requirement, extra=1),
        dict(option=dict(callable=requirement)),
        cb.replace(layout, "short"),
        "CFunction<Structure<vendor.Pair>,Unit>",
    ):
        rejected(c, CLIENT, [a, exact(bad)])
    rejected(c, CLIENT, [a, pin], cursor=page["next_cursor"])
    return page, rest, consumer


def damage(c, state, data, pages):
    a, b = exact(data[0]), exact(data[2])
    cursor = pages[0]["next_cursor"]
    for owner, key in (
        ("client", "function_signatures.index.pb"),
        ("vendor", "structure_layouts.index.pb"),
        ("vendor", "function_features.pb"),
    ):
        path = state / "packages" / owner / "@unified" / key
        original = path.read_bytes()
        try:
            path.write_bytes(bytes([original[0] ^ 255]) + original[1:])
            rejected(c, CLIENT, [a, b], "ValidationFailed", cursor=cursor)
        finally:
            path.write_bytes(original)
        assert query(c, CLIENT, [b, a], cursor=cursor) == pages[1]


def names(c):
    roots = []
    for owner in ("east", "west"):
        ops = declarations(owner)
        ops.append(
            dict(
                op="bind_structure",
                name=owner + ".Range",
                structure=local("range"),
                expected_structure=None,
                **TARGET,
            )
        )
        base = apply(c, create(c, owner), "declare", *ops)
        w = apply(c, base, "updates", *operation(base, owner))
        roots.append((publish(c, w), base["identities"]["range"], w["identities"]["replace"]))
    assert roots[0][1] != roots[1][1]
    draft = apply(c, create(c, "both"), "select", *(pin(item[0]) for item in roots))
    selection = scope(draft)
    for publication, record, implementation in roots:
        owner = publication["package_name"]
        a = named(owner + ".Range", "shared")
        b = exact(dict(struct_impl_hash=record), "exclusive")
        (row,) = query(c, selection, [a, b])["matches"]
        assert query(c, selection, [b, a])["matches"] == [row]
        assert row["impl_hash"] == implementation and row["package_name"] == owner
        assert not query(c, selection, [a, a])["matches"]
    assert not query(c, selection, [named("east.Range"), named("west.Range")])["matches"]
    rejected(c, selection, [named("Range")])


def run(binary, root):
    state = root / "author"
    directory = state / "native-libraries/linux-x86_64"
    directory.mkdir(parents=True)
    library = provider(directory, "shared", 0)
    with session(binary, state) as c:
        pubs, data = author(c)
        pages = check(c, data)
        copies = [clean_git_package(root / p["package_name"], p) for p in pubs]
        print("provider and caller", *[p["version_hash"] for p in pubs], flush=True)
    for store in ("file", "sqlite"):
        fresh = root / store
        native = fresh / "native-libraries/linux-x86_64"
        native.mkdir(parents=True)
        shutil.copy2(library, native)
        with session(binary, fresh, store) as c:
            for p, path in zip(pubs, copies):
                restored = c.call("import_package", dict(path=str(path)))
                assert restored["version_hash"] == p["version_hash"] and restored["imports"] == p["imports"]
            assert check(c, data) == pages
        with session(binary, fresh, store) as c:
            assert check(c, data) == pages
            damage(c, fresh, data, pages)
            names(c)
            print(store, "restored, restarted, exact selectors and corruption checks passed", flush=True)


if __name__ == "__main__":
    with TemporaryDirectory() as tmp:
        run(Path(sys.argv[1]).resolve(), Path(tmp))
