"""Check nested static proof reuse, storage-free relays and interrupted publication."""

import argparse
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from mcp_e2e import local, scope
from state_mutation_target import binary, field
from unified_adoption_e2e import persisted
from unified_cycle_e2e import apply, entry, publish, verify
from unified_duplicates_e2e import create, session
from unified_lifecycle_repin_e2e import opened, pin
from unified_static_selection_e2e import (
    LEAF, ROOT, TARGET, author, checks, content, declarations, invariant, slot,
)
from unified_stdlib_byte_sequence_e2e import clean_git_package

RELAY = "static_relay"
MIN, MAX = -(2**63), 2**64 - 1
REQUEST = {"package_name": ROOT, "target": "linux-x86_64", "optimize": False}


def pair(name, n, ids=None):
    lhs, rhs = [slot(v)["canonical_initializer"] for v in (n, 5)]
    value = f"Pair {{ first: {lhs}, second: {rhs}, min: {MIN}, max: {MAX} }}"
    op = {"op": "put_static_variable", "id": name, "name": name,
          "structure": ids["Pair"] if ids else local("Pair"), "canonical_initializer": value}
    if ids:
        op.update(previous=ids[name], expected_hash=json.loads(ids[name])[2])
    return op


def leaf(client):
    paths = [[key, "base", "n"] for key in ("first", "second")]
    ordered = binary("le", *(dict(field("n"), path=p) for p in paths))
    rule = invariant("outer", paths, binary("and", ordered, binary("lt", field("min"), field("max"))))
    rule["state_signature"]["roles"][0]["shape"]["fields"].extend([
        {"path": ["min"], "type": "I64"}, {"path": ["max"], "type": "U64"}])
    record = {"op": "put_structure", "name": LEAF + ".Pair", "id": "Pair", "copy_policy": "copyable",
              "contract_hash": local("outer"), "parents": [],
              "fields": [{"name": k, "type": {"struct_impl_hash": local("State")}} for k in ("first", "second")]
              + [{"name": "min", "type": "I64"}, {"name": "max", "type": "U64"}]}
    w = apply(client, create(client, LEAF), "pairs", {"op": "put_contract", "id": "plain", "rules": []},
              *declarations(LEAF), rule, record, pair("spare", 0), pair("counter", 0))
    ids = w["identities"]
    f, api, bind, _ = entry(LEAF, "value", "() -> I32", "{ return 8i32; }", ids["plain"])
    w = apply(client, w, "bindings", dict(f, **TARGET), api, dict(bind, **TARGET))
    ids = {**ids, **w["identities"]}
    assert count(verify(client, w), ids, 0) == 0
    return publish(client, w), ids


def count(report, ids, n):
    projection = report["publication_projection"]["projection"]
    expected = []
    for name, value in (("counter", n), ("spare", 0)):
        h = content(LEAF, pair(name, value), ids["Pair"])
        assert json.loads(ids[name]) == [LEAF, name, h]
        expected.append({"name": name, "content_hash": h})
    assert projection["static_variables"] == expected
    raw = report["report"]["report"]
    rows = raw["state_construction_checks"]
    assert len(rows) == 14
    for item in expected:
        group = {tuple(r["component_path"]): r for r in rows
                 if r["static_revision"]["content_hash"] == item["content_hash"]}
        assert set(group) == {()} | {(k,) + suffix for k in ("first", "second")
                                      for suffix in ((), ("base",), ("other",))}
        assert all(r["status"] == "VERIFIED" and r["static_revision"]["name"] == item["name"]
                   for r in group.values())
        assert group[()]["state"]["min"] == MIN and group[()]["state"]["max"] == MAX
    return raw["reused_state_checks"]


def relay(client, provider):
    w = apply(client, create(client, RELAY), "pin", pin(provider),
              {"op": "put_contract", "id": "plain", "rules": []},
              {"op": "put_interface", "id": "need", "name": LEAF + ".value",
               "signature": "() -> I32", "public_contract": local("plain")})
    f, api, bind, _ = entry(RELAY, "value", "() -> I32", f"{{ return {LEAF}::value(); }}",
                            w["identities"]["plain"])
    return publish(client, apply(client, w, "forward", dict(f, **TARGET), api, dict(bind, **TARGET)))


def invalid(client, ids):
    w = opened(client, LEAF)
    edit = pair("counter", 0, ids)
    literal = edit["canonical_initializer"]
    for name, value, reason in [
        ("outer", pair("counter", 6)["canonical_initializer"], "violates invariant"),
        ("bounds", literal.replace(str(MIN), "3").replace(str(MAX), "2"), "violates invariant"),
        ("overflow", literal.replace(str(MAX), str(MAX + 1)), "canonical U64"),
        ("underflow", literal.replace(str(MIN), str(MIN - 1)), "canonical I64"),
    ]:
        err = client.call("apply_change_set", {**scope(w), "idempotency_key": name,
                          "operations": [dict(edit, canonical_initializer=value)]}, succeeds=False)
        assert reason in err["message"], err
    for name, kind, value, reason in [
        ("array", {"fixed_array": {"element": "I64", "length": 2}}, "[1, 2]", "ADR-068"),
        ("enum", {"constant_hash": local("Flag")}, "Flag::on", "ADR-062"),
    ]:
        ops = [{"op": "put_enum", "name": LEAF + ".Flag", "id": "Flag", "copy_policy": "copyable",
                "variants": [{"name": "off", "payload": []}, {"name": "on", "payload": []}]}] if name == "enum" else []
        ops += [{"op": "put_structure", "name": LEAF + ".Blocked", "id": "Blocked", "parents": [],
                 "copy_policy": "copyable", "fields": [{"name": "item", "type": kind}]},
                {"op": "put_static_variable", "name": "blocked", "id": "blocked", "structure": local("Blocked"),
                 "canonical_initializer": f"Blocked {{ item: {value} }}"}]
        err = client.call("apply_change_set", {**scope(w), "idempotency_key": name, "operations": ops}, succeeds=False)
        assert reason in err["message"], err


def build(client, report, pubs, optimize=False, expected=None):
    request = dict(REQUEST, optimize=optimize)
    if expected is not None:
        request["expected_build_inputs"] = expected
    built = client.call("build_package", request)
    inputs = built["build_inputs"]
    closure = report["publication_projection"]["build_closures"]["targets"]["x86_64-linux"]
    assert inputs["static_startup"] == closure["capability_graph"]["inventory"]["static_startup"]
    image = inputs["static_startup"]["image"]
    owners = [f"{name}[unified:{name}]" for name in (LEAF, RELAY)] + [ROOT + "[candidate]"]
    assert image["owners"] == {owner: {k: pub[k] for k in ("version_hash", "imports")}
                              for owner, pub in zip(owners, pubs, strict=True)}
    assert image["dependencies"] == {owners[2]: [owners[1]], owners[1]: [owners[0]]}
    assert [(r["package"], r["name"], len(r["invariants"])) for r in image["slots"]] == [
        (LEAF, "counter", 7), (LEAF, "spare", 7), (ROOT, "counter", 3)]
    assert built["verification_status"] == "unchecked"
    assert subprocess.run([built["artifact"]], timeout=10).returncode == 17
    return inputs


def exercise(server, work, store):
    state = work / "author"
    with session(server, state, store) as client:
        a, ids = leaf(client)
        invalid(client, ids)
        initial = clean_git_package(work / "original", a)
        b = relay(client, a)
        c, top_ids, top = author(client, ROOT, [b], 4)
        old = build(client, top, [a, b, c])
        print(store, "initial", old["static_startup"]["digest"], flush=True)
        pending = opened(client, ROOT)
        assert checks(verify(client, pending), top_ids, 4) >= 3
        warm = count(verify(client, opened(client, LEAF)), ids, 0)
        assert warm >= 14
        w = apply(client, opened(client, LEAF), "initializer", pair("counter", 1, ids))
        original_ids = ids
        ids = {**ids, **w["identities"]}
        assert count(verify(client, w), ids, 1) == warm - 7
        revised = publish(client, w)
        changed = clean_git_package(work / "changed", revised)
        assert client.call("build_package", REQUEST, succeeds=False)["code"] == "MissingDependency"
        second = publish(client, apply(client, opened(client, RELAY), "repin", pin(revised)))
        assert second["version_hash"] == b["version_hash"] and second["imports"] != b["imports"]
        stale = client.call("commit_workspace", scope(pending), succeeds=False)
        assert stale["code"] == "Conflict" and "verified dependency selections changed" in stale["message"], stale
        top = verify(client, opened(client, ROOT))
        assert checks(top, top_ids, 4) >= 3
        middle = build(client, top, [revised, second, c])
        before, after = [i["static_startup"]["image"]["slots"] for i in (old, middle)]
        assert before[0] != after[0] and before[1:] == after[1:]
        # Move the provider function only. Relay and root versions stay fixed.
        f, _, bind, _ = entry(LEAF, "value", "() -> I32", "{ return 9i32; }", ids["plain"])
        w = apply(client, opened(client, LEAF), "body", dict(f, **TARGET),
                  dict(bind, **TARGET, interface=ids["entry"], expected_implementation=ids["value"]))
        assert count(verify(client, w), ids, 1) == warm
        final = publish(client, w)
        assert final["version_hash"] != revised["version_hash"]
        selected = publish(client, apply(client, opened(client, RELAY), "repin", pin(final)))
        assert selected["version_hash"] == b["version_hash"] and selected["imports"] != second["imports"]
        pubs = [final, selected, c]
        top = verify(client, opened(client, ROOT))
        assert checks(top, top_ids, 4) >= 3
        current = build(client, top, pubs)
        assert after == current["static_startup"]["image"]["slots"]
        assert middle["static_startup"]["digest"] != current["static_startup"]["digest"]
        assert client.call("build_package", dict(REQUEST, expected_build_inputs=middle),
                           succeeds=False)["code"] == "MissingDependency"
        pending = opened(client, ROOT)
        verify(client, pending)
        for filename in ("static_variables.dump", "static_variables.index.pb"):
            path = Path(final["package_path"]) / filename
            data = path.read_bytes()
            try:
                path.write_bytes(data[:-1])
                for tool, args in [("verify_workspace", scope(pending)), ("commit_workspace", scope(pending)),
                                   ("build_package", dict(REQUEST, expected_build_inputs=current))]:
                    err = client.call(tool, args, succeeds=False)
                    assert err["code"] == "ValidationFailed" and LEAF in err["message"], (tool, err)
            finally:
                path.write_bytes(data)
        assert checks(verify(client, pending), top_ids, 4) >= 3
    paths = [clean_git_package(work / p["package_name"], p) for p in pubs]
    with session(server, work / "restore", store) as client:
        for path in paths:
            client.call("import_package", {"path": str(path)})
    with session(server, work / "restore", store) as client:
        count(verify(client, opened(client, LEAF)), ids, 1)
        restored = verify(client, opened(client, ROOT))
        assert build(client, restored, pubs, expected=current) == current
        assert build(client, restored, pubs, True)["static_startup"] == current["static_startup"]
    evidence = {"initial": a["version_hash"], "changed": revised["version_hash"],
                "versions": {p["package_name"]: p["version_hash"] for p in pubs},
                "startup": [v["static_startup"]["digest"] for v in (old, middle, current)],
                "counter": [json.loads(item["counter"])[2] for item in (original_ids, ids)],
                "spare": json.loads(ids["spare"])[2],
                "warm": warm, "native": "unchecked"}
    return evidence, (initial, changed, original_ids, ids)


def recover(server, unit, work, store, evidence, fixture):
    initial, changed, old_ids, new_ids = fixture
    for tool in ("import_package", "commit_workspace"):
        for step in ("publication-journal", "publication-switched"):
            state = work / (tool + "-" + step)
            with session(server, state, store) as client:
                client.call("import_package", {"path": str(initial)})
                draft = opened(client, LEAF)
                count(verify(client, draft), old_ids, 0)
                if tool == "commit_workspace":
                    draft = apply(client, draft, "edit", pair("counter", 1, old_ids))
                    count(verify(client, draft), new_ids, 1)
                    args = scope(draft)
                else:
                    args = {"path": str(changed), "expected_current": {
                        "version_hash": evidence["initial"], "imports": {}}}
            # Only the process-exit hook needs the test executable.
            request = {"root": str(state), "request": {"sqlite": store == "sqlite", "tool": tool, "args": args}}
            child = subprocess.run([unit, "--exact", "transaction_tests::unified_replacements_recover_after_process_exit"],
                                   env={**os.environ, "LLMLANG_TEST_TRANSACTION_STEP": step,
                                        "LLMLANG_TEST_TRANSACTION_INPUT": json.dumps(request)},
                                   capture_output=True, timeout=90)
            assert child.returncode == 76, child
            assert "pending" in persisted(state, store)
            switched = step == "publication-switched"
            expected = evidence["changed" if switched else "initial"]
            with session(server, state, store) as client:
                active = client.call("inspect_spg", {"package_name": LEAF, "mode": "raw"})
                assert active["version_hash"] == expected
                ids = new_ids if switched else old_ids
                assert set(active["tables"]["static_variables"]) == {ids["spare"], ids["counter"]}
                count(verify(client, opened(client, LEAF)), ids, int(switched))
                if switched and tool == "import_package":
                    assert client.call("commit_workspace", scope(draft), succeeds=False)["code"] == "Conflict"
            assert set(persisted(state, store)) == {"state"}
            print(store, tool, step, expected, flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("unit", type=Path)
    parser.add_argument("--evidence", type=Path)
    args = parser.parse_args()
    server, unit = args.server.resolve(strict=True), args.unit.resolve(strict=True)
    runs = []
    with TemporaryDirectory() as tmp:
        for store in ("file", "sqlite"):
            work = Path(tmp) / store
            result, fixture = exercise(server, work, store)
            recover(server, unit, work, store, result, fixture)
            runs.append(result)
    assert runs[0] == runs[1]
    if args.evidence:
        args.evidence.write_text(json.dumps(runs[0], sort_keys=True, indent=2) + "\n")
    print(runs[0])
