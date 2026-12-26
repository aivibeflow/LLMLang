"""Build exact ADR-062 initializer calls through ordinary HTTP MCP authoring."""
import json

from mcp_e2e import local
from unified_cycle_e2e import apply


def layouts(structure=local("state")):
    return [{"op": "put_structure_layout", "id": "layout", "structure": structure,
             "target_abi_profile": {"abi": "linux-x86_64-sysv", "version": 1}, "fields": []},
            {"op": "put_structure_type", "id": "type", "layout": local("layout")},
            {"op": "put_contract", "id": "empty", "rules": []}]


def constructor(ids, fields, **changes):
    pin = ids["state"]
    return dict({"op": "put_function", "id": "init", "provided_contract": ids.get("claim", ids["empty"]),
                 "signature": '() -> {"struct_impl_hash":"' + pin + '"}',
                 "arch": "x86_64", "os": "linux",
                 "canonical_body": "{ return Record_" + pin + " { " + fields + " }; }"}, **changes)


def slot(ids, implementation, name="counter", previous=None):
    required = ids.get("claim", ids["empty"])
    call = f'call("{implementation}", "{required}")'
    op = {"op": "put_static_variable", "structure": ids["state"], "name": name,
          "canonical_initializer": call, "id": name}
    if previous:
        op.update(previous=previous, expected_hash=json.loads(previous)[2])
    return op


def initialize(client, workspace, ids, fields, name="counter", previous=None):
    body = apply(client, workspace, "constructor-" + fields, constructor(ids, fields))
    implementation = body["identities"]["init"]
    return apply(client, body, "call-" + name + fields, slot(ids, implementation, name, previous)), implementation
