"""Publish the libc pthread argument and C output policy over the hosted thread boundary."""

import argparse
import json
from pathlib import Path

from atomic_builtins import PTHREAD_CREATE, PTHREAD_JOIN
from mcp_client import connect_http


DRAFT = Path(__file__).resolve().parents[2]
TARGET = {"arch": "x86_64", "os": "linux"}
CREATE_STATUS = """{
    total_scalar({
        if handle_present {
            if entry_present {
                if has_attributes { return 95i32; }
                return 0i32;
            }
        }
        return 22i32;
    })
}"""
PUBLISH_OUTPUT = """{
    total_scalar({
        if output_present { return status == 0i32; }
        return false;
    })
}"""


JOIN_DENIAL = """{ total_scalar({
    if self_join { return 35i32; }
    return 3i32;
}) }"""


def local(name):
    return {"local": name}


def policy(name, signature, body, predicate):
    contract = f"{name}_contract"
    return [
        {"op": "put_contract", "id": contract, "rules": [{"kind": "ensures", "predicate": predicate}]},
        {"op": "put_function", "id": name, "signature": signature, "canonical_body": body,
         "provided_contract": local(contract)},
    ]


def declarations(*, publication=PUBLISH_OUTPUT, validation=CREATE_STATUS, denial=JOIN_DENIAL):
    return [
        *policy("create_status", "(handle_present: Bool, entry_present: Bool, has_attributes: Bool) -> I32",
                validation,
                "((not handle_present or not entry_present) and result == 22) or "
                "(handle_present and entry_present and "
                "((has_attributes and result == 95) or (not has_attributes and result == 0)))"),
        *policy("publish_output", "(status: I32, output_present: Bool) -> Bool", publication,
                "result == (status == 0 and output_present)"),
        *policy("join_claim_denial", "(self_join: Bool) -> I32", denial,
                "(self_join and result == 35) or (not self_join and result == 3)"),
    ]


def wrappers(ids):
    create = f'call("{ids["create_status"]}", "{ids["create_status_contract"]}"'
    publish_output = f'call("{ids["publish_output"]}", "{ids["publish_output_contract"]}"'
    yield "pthread_create", PTHREAD_CREATE, f"""{{
        let entry_present = match entry {{ Some(_) => true, None => false }};
        let input_status = {create}, !c_is_null(handle), entry_present, !c_is_null(attributes));
        if input_status != 0i32 {{ return input_status; }}
        let callback = match entry {{ Some(value) => value, None => return 22i32 }};
        let started = match unsafe {{ thread::start_unregistered(callback, context) }} {{
            Ok(value) => value,
            Err(Some(os_status)) => return os_status,
            Err(None) => return 11i32,
        }};
        let identifier = thread::register_started(started);
        if {publish_output}, 0i32, true) {{ unsafe {{ *handle = identifier; }} }}
        0i32
    }}"""
    denial = f'call("{ids["join_claim_denial"]}", "{ids["join_claim_denial_contract"]}"'
    yield "pthread_join", PTHREAD_JOIN, f"""{{
        let claim = match unsafe {{ thread::claim_registered(handle) }} {{
            Ok(value) => value,
            Err(JoinClaimError::Missing) => return {denial}, false),
            Err(JoinClaimError::SelfJoin) => return {denial}, true),
        }};
        let pointer = match thread::wait_claimed(claim) {{
            Ok(value) => value,
            Err(_) => return 22i32,
        }};
        if {publish_output}, 0i32, !c_is_null(result)) {{ unsafe {{ *result = pointer; }} }}
        0i32
    }}"""


def retirement_operations(package, interfaces, bindings, workspace_id, read_resource):
    functions = {row["implHash"]: row for row in json.loads((package / "functions.json").read_text())}
    replaced = {
        (interfaces[name]["interfaceHash"], TARGET["arch"], TARGET["os"])
        for name in ("pthread_create", "pthread_join")
    }
    signatures = set()
    retained = {json.loads((package / "package.json").read_text())["selection"]["entry_point"]}
    for row in bindings:
        identity = row["implHash"]
        key = (row["interfaceHash"], row["arch"], row["os"])
        if key in replaced:
            signatures.add(functions[identity]["functionSignatureHash"])
        else:
            retained.add(identity)

    for identity, row in functions.items():
        if identity in retained or row["functionSignatureHash"] not in signatures:
            continue
        if not any(f"builtin::thread_pthread_{name}(" in row["canonicalBody"] for name in ("create", "join")):
            continue
        if any(identity in other["canonicalBody"] for other_id, other in functions.items() if other_id != identity):
            continue
        uri = f"llmlang://workspace/{workspace_id}/object/functions/{identity}"
        resource = read_resource(uri)
        yield {"op": "remove_object", "table": "functions", "identity": identity,
               "expected_hash": json.loads(resource["contents"][0]["text"])["content_hash"]}


def publish(call, package=DRAFT / "packages/libc", *, version, read_resource=None):
    original = call("import_package", {"path": str(package)})
    interfaces = {row["name"]: row for row in json.loads((package / "interfaces.json").read_text())}
    all_bindings = json.loads((package / "bindings.json").read_text())
    bindings = {row["interfaceHash"]: row for row in all_bindings
                if row["arch"] == TARGET["arch"] and row["os"] == TARGET["os"]}
    workspace = call("open_workspace", {"snapshot_id": original["snapshot_id"]})
    workspace_id = workspace["workspace_id"]
    policies = call("apply_change_set", {"workspace_id": workspace_id,
        "expected_revision": workspace["revision"], "idempotency_key": "pthread-policy",
        "operations": [
            {"op": "set_version", "version": version, "expected_version": original["version"]},
            *declarations(),
        ],
    })
    operations = []
    for name, signature, body in wrappers(policies["identities"]):
        interface = interfaces[name]
        pin = interface["interfaceHash"]
        operations.extend((
            {"op": "put_function", "id": name, "signature": signature, "canonical_body": body,
             "provided_contract": interface["publicContractHash"], **TARGET},
            {"op": "bind", "interface": pin, "implementation": local(name),
             "expected_implementation": bindings[pin]["implHash"], **TARGET},
        ))
    if read_resource is not None:
        operations.extend(retirement_operations(package, interfaces, all_bindings, workspace_id, read_resource))
    final = call("apply_change_set", {"workspace_id": workspace_id,
        "expected_revision": policies["revision"], "idempotency_key": "pthread-wrappers", "operations": operations,
    })
    return call("commit_workspace", {"workspace_id": workspace_id, "expected_revision": final["revision"]})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--url", default="http://127.0.0.1:8765/mcp")
    parser.add_argument("--package", type=Path, default=DRAFT / "packages/libc")
    parser.add_argument("--version", required=True)
    args = parser.parse_args()
    with connect_http(args.url) as client:
        def call(name, arguments):
            result = client.call_tool(name, arguments)
            if result.get("isError", False):
                raise RuntimeError(result)
            return result["structuredContent"]
        print(json.dumps(publish(call, args.package, version=args.version,
                                 read_resource=lambda uri: client.request("resources/read", uri=uri))))


if __name__ == "__main__":
    main()
