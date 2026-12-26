"""Exact selected ADR-062 declarations, construction and linked startup via HTTP MCP."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory

from mcp_e2e import local, scope
from state_mutation_target import binary, field
from unified_cycle_e2e import apply, entry, publish, verify
from unified_duplicates_e2e import create, session
from unified_lifecycle_repin_e2e import opened, pin
from unified_stdlib_byte_sequence_e2e import clean_git_package

TARGET = {"arch": "x86_64", "os": "linux"}
LEAF, LEFT, RIGHT, ROOT = ("static_leaf", "static_left", "static_right", "static_root")


def canonical(value):
    return json.dumps(value, separators=(",", ":"), sort_keys=True)


def invariant(name, paths, predicate):
    return {"op": "put_state_contract", "id": name, "kind": "structure",
            "state_signature": {"roles": [{"name": "self", "shape": {
                "fields": [{"path": path, "type": "I8"} for path in paths]}}]},
            "rules": [{"kind": "invariant", "check_boundary": "operation_exit", "predicate": predicate}]}


def record(owner, tag, part, contract):
    return {"op": "put_structure", "id": tag, "name": owner + "." + tag, "copy_policy": "copyable",
            "parents": [{"name": "base", "struct_impl_hash": part}],
            "fields": [{"name": "ready", "type": "Bool"}, {"name": "other", "type": {"struct_impl_hash": part}},
                       {"name": "serial", "type": "U64" if tag == "Wide" else "U32"}],
            "contract_hash": contract}


def declarations(owner):
    low, high = [["base", "n"], ["other", "n"]]
    return [
        invariant("valid", [["n"]], binary("ge", field("n"), {"op": "int", "value": 0})),
        {"op": "put_structure", "id": "part", "name": owner + ".Part", "parents": [],
         "copy_policy": "copyable", "fields": [{"name": "n", "type": "I8"}], "contract_hash": local("valid")},
        invariant("ordered", [low, high], binary("le", dict(field("n"), path=low), dict(field("n"), path=high))),
        record(owner, "State", local("part"), local("ordered")),
    ]


def slot(n, previous=None, tag="State", structure=None, name="counter"):
    source = f"{tag} {{ base: Part {{ n: {n} }}, ready: true, other: Part {{ n: 7 }}, serial: 17 }}"
    op = {"op": "put_static_variable", "id": name, "name": name, "structure": structure or local(tag),
          "canonical_initializer": source}
    if previous:
        op.update(previous=previous, expected_hash=json.loads(previous)[2])
    return op


def content(owner, op, structure):
    row = {"name": op["name"], "struct_impl_hash": structure, "canonical_initializer": op["canonical_initializer"]}
    payload = canonical({"key": canonical([owner, op["name"]]), "content": row})
    return sha256(b"llmlang-spg-content/v1\0" + payload.encode()).hexdigest()


def author(client, owner, providers, n):
    ops = [{"op": "put_contract", "id": "plain", "rules": []}, *declarations(owner), slot(n)]
    for p in providers:
        name = p["package_name"]
        ops.extend([pin(p), {"op": "put_interface", "id": "need_" + name, "name": name + ".value",
                            "signature": "() -> I32", "public_contract": local("plain")}])
    w = apply(client, create(client, owner), "rows", *ops)
    ids = w["identities"]
    assert json.loads(ids["counter"]) == [owner, "counter", content(owner, slot(n), ids["State"])]
    ops = []
    for i, p in enumerate(providers or [None]):
        name = "other" if i else "value"
        body = "{ return " + (p["package_name"] + "::value()" if p else "8i32") + "; }"
        func, api, bind, _ = entry(owner, name, "() -> I32", body, ids["plain"])
        ops.extend([dict(func, **TARGET), dict(api, id=name + "_api"),
                    dict(bind, **TARGET, interface=local(name + "_api"))])
    if owner == ROOT:
        ops.extend(entry(owner, "main", "() -> ExitStatus", "{ return 17i32; }", ids["plain"]))
    w = apply(client, w, "code", *ops)
    report = verify(client, w)
    pub = publish(client, w)
    print(owner, pub["version_hash"], flush=True)
    return pub, {**ids, **w["identities"]}, report


def checks(report, ids, n):
    selected = report["publication_projection"]["projection"]["static_variables"]
    assert selected == [{"name": "counter", "content_hash": json.loads(ids["counter"])[2]}]
    raw = report["report"]["report"]
    rows = raw["state_construction_checks"]
    assert len(rows) == 3
    checks = {tuple(c["component_path"]): c for c in rows}
    assert set(checks) == {("base",), ("other",), ()}
    root = checks[()]
    assert root["state"] == {"base.n": n, "other.n": 7, "ready": True, "serial": 17}
    assert checks[("base",)]["state"] == {"n": n} and checks[("other",)]["state"] == {"n": 7}
    for path, row in checks.items():
        assert row["status"] == "VERIFIED" and "implementation_hash" not in row
        assert row["root_struct_impl_hash"] == ids.get("Wide", ids["State"])
        assert row["contract_hash"] == ids["valid" if path else "ordered"]
        assert row["static_revision"]["content_hash"] == json.loads(ids["counter"])[2]
    return raw["reused_state_checks"]


def image(report):
    view = report["publication_projection"]["build_closures"]["targets"]["x86_64-linux"]
    assert view["available"], view
    proof = view["capability_graph"]["inventory"]["static_startup"]
    assert proof["digest"] == sha256(canonical(["adr-062/private-image/v1", proof["image"]]).encode()).hexdigest()
    keys = [(owner, json.loads(key)) for owner, key in view["initialization_order"]]
    for (owner, (package, name, digest)), row in zip(keys, proof["image"]["slots"], strict=True):
        assert (owner, package, name, digest) == (row["owner"], row["package"], row["name"], row["content_hash"])
        assert len(row["invariants"]) == 3
        assert proof["image"]["layouts"][row["struct_impl_hash"]]["layout_hash"] == row["layout_hash"]
    return proof


def build(client, report, level, expected=None):
    request = {"package_name": ROOT, "target": "linux-x86_64", "optimize": bool(level)}
    if expected is not None:
        request["expected_build_inputs"] = expected
    built = client.call("build_package", request)
    assert built["verification_status"] == "unchecked"
    proof = image(report)
    assert built["build_inputs"]["static_startup"] == proof
    slots = proof["image"]["slots"]
    assert [r["package"] for r in slots] == [LEAF, LEFT, RIGHT, ROOT]
    assert all(r["name"] == "counter" for r in slots) and len(set(r["content_hash"] for r in slots)) == 4
    leaf, left, right, root = [r["owner"] for r in slots]
    assert proof["image"]["dependencies"] == {root: [left, right], left: [leaf], right: [leaf]}
    assert subprocess.run([built["artifact"]], timeout=10).returncode == 17
    return built["build_inputs"]


def invalid(client, ids):
    refusals = {}
    w = opened(client, LEAF)
    op = slot(0, ids["counter"], structure=ids["State"])
    for label, change in [
        ("stale", {"expected_hash": "0" * 64}), ("missing_type", {"structure": "1" * 64}),
        ("nested_violation", {"canonical_initializer": slot(-1)["canonical_initializer"]}),
        ("outer_violation", {"canonical_initializer": slot(8)["canonical_initializer"]}),
        ("range", {"canonical_initializer": slot(128)["canonical_initializer"]}),
        ("noncanonical", {"canonical_initializer": slot("01")["canonical_initializer"]}),
        ("call", {"canonical_initializer": slot("get()")["canonical_initializer"]}),
        ("static_read", {"canonical_initializer": slot("counter")["canonical_initializer"]}),
        ("missing_parent", {"canonical_initializer": op["canonical_initializer"].replace("base: Part { n: 0 }, ", "")}),
        ("duplicate", {"previous": None, "expected_hash": None, "canonical_initializer": slot(1)["canonical_initializer"]}),
    ]:
        error = client.call("apply_change_set", {**scope(w), "idempotency_key": label,
                            "operations": [dict(op, **change)]}, succeeds=False)
        if label.endswith("_violation"):
            assert "violates invariant" in error["message"], error
        refusals[label] = error["code"]
    return refusals


def change(client, owner, ids, n, wide=False):
    w = opened(client, owner)
    ops = [record(owner, "Wide", ids["part"], ids["ordered"])] if wide else []
    tag = "Wide" if wide else "State"
    op = slot(n, ids["counter"], tag, local(tag) if wide else ids[tag])
    w = apply(client, w, "revision", *ops, op)
    updated = {**ids, **w["identities"]}
    assert json.loads(updated["counter"]) == [owner, "counter", content(owner, op, updated[tag])]
    report = verify(client, w)
    checks(report, updated, n)
    warm = verify(client, w)
    assert checks(warm, updated, n) >= 3
    assert report["publication_projection"]["projection"]["implementations"] == [ids["value"]]
    return publish(client, w), updated, report


def replace_proof(state, report):
    # Keep a valid local receipt envelope around a different subobject path.
    rows = report["report"]["report"]["state_construction_checks"]
    row, = (c for c in rows if c["component_path"] == ["base"])
    stale = dict(row, component_path=["fake"])
    for path in (state / "proof-cache").iterdir():
        if not path.is_file():
            continue
        data = path.read_bytes()
        current = sha256(canonical([path.name, [row]]).encode()).hexdigest().encode()
        if current in data:
            updated = sha256(canonical([path.name, [stale]]).encode()).hexdigest().encode()
            assert data.count(b"base") == 1
            path.write_bytes(data.replace(current, updated).replace(b"base", b"fake"))
            return path, data
    raise AssertionError("construction receipt missing")


def refuse_storage(client, work, original):
    failures = {}
    for name, file in [("initializer", "static_variables.dump"), ("index", "static_variables.index.pb"),
                       ("selection", "versions.dump"), ("missing", "static_variables.dump")]:
        fixture = work / name / LEAF
        shutil.copytree(original, fixture)
        path = fixture / file
        if name == "missing":
            path.unlink()
        else:
            data = path.read_bytes()
            if name == "initializer":
                assert b"serial: 17" in data
                data = data.replace(b"serial: 17", b"serial: 18", 1)
            else:
                data = data[:-1] + bytes([data[-1] ^ 1])
            path.write_bytes(data)
        failures[name] = client.call("import_package", {"path": str(fixture)}, succeeds=False)["code"]
    return failures


def exercise(server, work, store):
    state = work / "author"
    with session(server, state, store) as client:
        leaf, ids, initial = author(client, LEAF, [], 0)
        assert initial["publication_projection"]["projection"]["implementations"] == [ids["value"]]
        assert checks(initial, ids, 0) == 0
        errors = invalid(client, ids)
        reopened = opened(client, LEAF)
        warm = verify(client, reopened)
        reused = checks(warm, ids, 0)
        path, data = replace_proof(state, initial)
        repaired = verify(client, reopened)
        assert checks(repaired, ids, 0) == reused - 1 and path.read_bytes() == data
        original = image(initial)
        narrow = original["image"]["layouts"][ids["State"]]["layout_descriptor"]
        assert narrow["field_offsets"] == [0, 1, 2, 4] and narrow["size"] == 8
        revised, updated, changed = change(client, LEAF, ids, 1)
        assert checks(changed, updated, 1) == reused - 3
        assert image(changed)["image"]["layouts"] == original["image"]["layouts"]
        assert image(changed)["digest"] != original["digest"]
        wide, final, wider = change(client, LEAF, updated, 1, True)
        assert len({x["version_hash"] for x in (leaf, revised, wide)}) == 3
        geom = image(wider)["image"]["layouts"][final["Wide"]]["layout_descriptor"]
        assert geom["field_offsets"] == [0, 1, 2, 8] and geom["size"] == 16
        left, relay, _ = author(client, LEFT, [wide], 2)
        right, _, _ = author(client, RIGHT, [wide], 3)
        root, _, top = author(client, ROOT, [left, right], 4)
        old = build(client, top, 0)
        updated_left, _, _ = change(client, LEFT, relay, 5)
        assert left["version_hash"] != updated_left["version_hash"]
        request = {"package_name": ROOT, "target": "linux-x86_64", "optimize": False}
        errors["missing_provider"] = client.call("build_package", request, succeeds=False)["code"]
        w = apply(client, opened(client, ROOT), "repin", pin(updated_left))
        selected = verify(client, w)
        app = publish(client, w)
        assert root["version_hash"] == app["version_hash"] and root["imports"] != app["imports"]
        errors["stale_inputs"] = client.call("build_package", dict(request, expected_build_inputs=old),
                                             succeeds=False)["code"]
        current = build(client, selected, 0)
        assert current["generated_source_sha256"] != old["generated_source_sha256"]
        assert current["static_startup"]["digest"] != old["static_startup"]["digest"]
        assert current["static_startup"]["image"]["layouts"] == old["static_startup"]["image"]["layouts"]
        stale = json.loads(json.dumps(current))
        stale["static_startup"]["image"]["slots"][0]["layout_hash"] = "0" * 64
        stale["static_startup"]["digest"] = sha256(canonical(
            ["adr-062/private-image/v1", stale["static_startup"]["image"]]).encode()).hexdigest()
        errors["wrong_layout"] = client.call("build_package", dict(request, expected_build_inputs=stale),
                                             succeeds=False)["code"]
        assert all(errors[k] == "MissingDependency" for k in ("stale_inputs", "wrong_layout", "missing_provider"))
        pubs = [wide, updated_left, right, app]
    paths = {p["package_name"]: clean_git_package(work / p["package_name"], p) for p in pubs}
    with session(server, work / "clean", store) as client:
        errors.update(refuse_storage(client, work / "invalid", paths[LEAF]))
        for pub in pubs:
            loaded = client.call("import_package", {"path": str(paths[pub["package_name"]])})
            assert loaded["version_hash"] == pub["version_hash"] and loaded["imports"] == pub["imports"]
    with session(server, work / "clean", store) as client:
        checks(verify(client, opened(client, LEAF)), final, 1)
        cold = verify(client, opened(client, ROOT))
        assert image(cold) == image(selected)
        assert build(client, cold, 0, current) == current
        assert build(client, cold, 3)["static_startup"] == current["static_startup"]
    return {"versions": {p["package_name"]: p["version_hash"] for p in pubs},
            "leaf_history": [p["version_hash"] for p in (leaf, revised, wide)],
            "startup": current["static_startup"], "source": current["generated_source_sha256"],
            "refused": errors, "native": "unchecked"}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("--evidence", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory() as tmp:
        runs = [exercise(args.server.resolve(strict=True), Path(tmp) / store, store) for store in ("file", "sqlite")]
    assert runs[0] == runs[1]
    if args.evidence:
        args.evidence.write_text(json.dumps(runs[0], sort_keys=True, indent=2) + "\n")
    print(runs[0]["versions"], runs[0]["startup"]["digest"], runs[0]["refused"])
