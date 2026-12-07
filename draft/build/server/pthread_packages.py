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


def local(name):
    return {"local": name}


def policy(name, signature, body, predicate):
    contract = f"{name}_contract"
    return [
        {"op": "put_contract", "id": contract, "rules": [{"kind": "ensures", "predicate": predicate}]},
        {"op": "put_function", "id": name, "signature": signature, "canonical_body": body,
         "provided_contract": local(contract)},
    ]


def declarations(*, publication=PUBLISH_OUTPUT, validation=CREATE_STATUS):
    return [
        *policy("create_status", "(handle_present: Bool, entry_present: Bool, has_attributes: Bool) -> I32",
                validation,
                "((not handle_present or not entry_present) and result == 22) or "
                "(handle_present and entry_present and "
                "((has_attributes and result == 95) or (not has_attributes and result == 0)))"),
        *policy("publish_output", "(status: I32, output_present: Bool) -> Bool", publication,
                "result == (status == 0 and output_present)"),
    ]


def wrappers(ids):
    create = f'call("{ids["create_status"]}", "{ids["create_status_contract"]}"'
    publish_output = f'call("{ids["publish_output"]}", "{ids["publish_output_contract"]}"'
    yield "pthread_create", PTHREAD_CREATE, f"""{{
        let entry_present = match entry {{ Some(_) => true, None => false }};
        let input_status = {create}, !c_is_null(handle), entry_present, !c_is_null(attributes));
        if input_status != 0i32 {{ return input_status; }}
        let mut candidate = 0u64;
        let status = unsafe {{ builtin::thread_pthread_create(&mut candidate as CMutPtr<U64>, attributes, entry, context) }};
        if {publish_output}, status, true) {{ unsafe {{ *handle = candidate; }} }}
        status
    }}"""
    yield "pthread_join", PTHREAD_JOIN, f"""{{
        let mut candidate: CMutPtr<Void> = c_null_mut();
        let status = unsafe {{ builtin::thread_pthread_join(handle, &mut candidate as CMutPtr<CMutPtr<Void>>) }};
        if {publish_output}, status, !c_is_null(result)) {{ unsafe {{ *result = candidate; }} }}
        status
    }}"""


def publish(call, package=DRAFT / "packages/libc", *, version):
    original = call("import_package", {"path": str(package)})
    interfaces = {row["name"]: row for row in json.loads((package / "interfaces.json").read_text())}
    bindings = {row["interfaceHash"]: row for row in json.loads((package / "bindings.json").read_text())
                if row["arch"] == "x86_64" and row["os"] == "linux"}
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
        print(json.dumps(publish(call, args.package, version=args.version)))


if __name__ == "__main__":
    main()
