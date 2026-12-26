"""Check ADR-062 construction and selective proof reuse over ordinary HTTP MCP."""

import argparse
from pathlib import Path
from tempfile import TemporaryDirectory

from mcp_e2e import local, scope
from static_initializer import constructor, layouts, slot, initialize
from state_mutation_target import binary, field
from unified_cycle_e2e import apply, publish, verify
from unified_duplicates_e2e import create, session

OWNER = "statics"


def declaration(required):
    return [
        {"op": "put_state_contract", "id": "bound", "kind": "structure",
         "state_signature": {"roles": [{"name": "self", "shape": {
             "fields": [{"path": [key], "type": "I8"} for key in ("n", "other")]}}]},
         "rules": [{"kind": "invariant", "check_boundary": "operation_exit",
                    "predicate": binary("eq", field("other" if required else "n"), {"op": "int", "value": required})}]},
        {"op": "put_structure", "id": "state", "name": OWNER + ".State", "parents": [],
         "copy_policy": "copyable", "fields": [{"name": key, "type": "I8"} for key in ("n", "other")], "contract_hash": local("bound")},
    ]


def prepare(client):
    from unified_cycle_e2e import entry
    w = apply(client, create(client, OWNER), "types", *declaration(0), *layouts())
    ids = w["identities"]
    # An unrelated export keeps ordinary publication requirements explicit.
    w = apply(client, w, "export", *entry(OWNER, "answer", "() -> I32", "{ return 9i32; }", ids["empty"])[:-1])
    return w, {**ids, **w["identities"]}


def refusals(client, w, ids):
    def refuse(work, key, *ops):
        failure = client.call("apply_change_set", {**scope(work), "idempotency_key": key,
                              "operations": ops}, succeeds=False)
        assert failure["code"] in ("ValidationFailed", "InvalidArgument"), failure
        print(key, failure["message"][:100])

    for i, text in enumerate(("State { n: 0, other: 0 }", "counter()", "counter.n",
                              'call("abcd", "1234")', slot(ids, "0"*64)["canonical_initializer"])):
        refuse(w, f"invalid-{i}", dict(slot(ids, ids["answer"]), canonical_initializer=text))
    refuse(w, "wrong-result", slot(ids, ids["answer"]))
    fields = "n: 0i8, other: 0i8"
    for key, source in (("cycle", "counter.n"), ("effect", "unsafe { vendor::touch() }")):
        refuse(w, key, constructor(ids, fields, canonical_body="{ return " + source + "; }"))
    for key, op in [
        ("invariant", constructor(ids, "n: 1i8, other: 0i8")),
        ("argument", constructor(ids, "n: 0i8, other: x", signature=constructor(ids, fields)["signature"].replace("()", "(x: I8)"))),
    ]:
        attempt = apply(client, w, "author-" + key, op)
        refuse(attempt, key, slot(ids, attempt["identities"]["init"]))
        w = attempt
    # This workspace contains a deliberately invalid function and is never published.


def exercise(binary, state, store, certificates):
    with session(binary, state, store) as client:
        refusals(client, *prepare(client))
    with session(binary, state.parent / (store + "-valid"), store) as client:
        w, ids = prepare(client)
        w, init = initialize(client, w, ids, "n: 0i8, other: 0i8")
        call = slot(ids, init, "shared")
        for index, text in enumerate([call["canonical_initializer"][:-1] + ", 0i8)",
                                      call["canonical_initializer"].replace(ids["empty"], ids["bound"])]):
            client.call("apply_change_set", {**scope(w), "idempotency_key": f"bad-call-{index}",
                        "operations": [dict(call, canonical_initializer=text)]}, succeeds=False)
        # A different declaration with identical fields still has a different pin.
        twin = dict(declaration(0)[1], id="twin", name=OWNER + ".Twin", contract_hash=ids["bound"])
        client.call("apply_change_set", {**scope(w), "idempotency_key": "wrong-declaration",
                    "operations": [twin, dict(call, structure=local("twin"))]}, succeeds=False)
        w = apply(client, w, "shared", call)
        proof, = verify(client, w)["report"]["report"]["state_construction_checks"]
        assert proof["status"] == "VERIFIED" and proof["implementation_hash"] == init
        if certificates:
            assert proof["certificate_evidence"]["source"] == "generated"
        publish(client, w)


def nested(binary, state, store):
    """Reuse the nested AST with one contracted child and a host-order flag."""
    def bind(name, ident):
        return {"op": "bind_structure", "name": OWNER + "." + name, "structure": ident,
                "arch": "x86_64", "os": "linux", "expected_structure": None}

    with session(binary, state / "source", store) as client:
        w, ids = prepare(client)
        outer = apply(client, w, "wrapper", bind("State", ids["state"]),
                      {"op": "put_structure", "id": "outer", "name": OWNER + ".Wrapper", "parents": [],
                       "copy_policy": "copyable", "fields": [{"name": "ready", "type": "Bool"},
                          {"name": "count", "type": {"struct_impl_hash": ids["state"]}}]},
                      {"op": "put_structure_layout", "id": "outer_layout", "structure": local("outer"),
                       "target_abi_profile": {"abi": "linux-x86_64-sysv", "version": 1},
                       "fields": [{"name": "count", "options": [{"layout_hash": ids["layout"]}]}]},
                      {"op": "put_structure_type", "id": "outer_type", "layout": local("outer_layout")},
                      bind("Wrapper", local("outer")))
        outer_pin = outer["identities"]["outer"]
        shape = dict(ids, state=outer_pin)
        text = ("{ Record_" + outer_pin + " { ready: true, count: Record_" + ids["state"]
                + " { n: 0i8, other: -128i8 } } }")
        for i, wrong in enumerate((text.replace("0i8", "0u8"), text.replace("true", "counter.ready"),
                                   text.replace(ids["state"], outer_pin))):
            client.call("apply_change_set", {**scope(outer), "idempotency_key": f"bad-nested-{i}",
                         "operations": [constructor(shape, "", canonical_body=wrong)]}, succeeds=False)
        made = apply(client, outer, "make", constructor(shape, "", canonical_body=text))
        init = made["identities"]["init"]
        selected = apply(client, made, "nested", slot(shape, init))
        def inspect(c, w):
            check, = verify(c, w)["report"]["report"]["state_construction_checks"]
            assert check["implementation_hash"] == init and check["component_path"] == ["count"], check
            assert check["struct_impl_hash"] == ids["state"] and check["root_struct_impl_hash"] == outer_pin
            assert check["state"] == {"n": 0, "other": -128} and check["status"] == "VERIFIED"
            return check
        proof = inspect(client, selected)
        committed = publish(client, selected)
    with session(binary, state / "cold", store) as client:
        loaded = client.call("import_package", {"path": committed["package_path"]})
        assert loaded["version_hash"] == committed["version_hash"]
        hit = inspect(client, client.call("open_workspace", {"package_name": OWNER}))
        if "checked_certificate" in proof:
            assert hit["verification_run_reuse"]["source"] == "package"
            assert hit["checked_certificate"] == proof["checked_certificate"]


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--certificates", action="store_true")
    args = parser.parse_args()
    with TemporaryDirectory() as tmp:
        for store in ("file", "sqlite"):
            exercise(args.binary.resolve(strict=True), Path(tmp) / store, store, args.certificates)
            nested(args.binary.resolve(strict=True), Path(tmp) / (store + "-nested"), store)
