"""Publish the Linux x86-64 IPv4 socket address helpers."""

import argparse
import json

from mcp_client import connect_http


PACKAGE = "linux_net"
VERSION = "0.1.2"
EDITION = "2.5.8.1.1"
TARGET = {"arch": "x86_64", "os": "linux"}
ADDRESS = f"{PACKAGE}.SockaddrIn"
FIELDS = [("family", "U16"), ("port", "U16"), ("address", "U32"),
          ("padding_first", "U32"), ("padding_second", "U32")]
LOOPBACK_BODY = """{
    record::linux_net::SockaddrIn {
        family: 2u16,
        port: (port - (port / 256u16) * 256u16) * 256u16 + port / 256u16,
        address: 0x0100007fu32,
        padding_first: 0u32,
        padding_second: 0u32,
    }
}"""

# AF_INET is native-order. The address and port use network byte order.
LOOPBACK_RESULT = (
    "record_result(family = 2, port = (port - (port / 256) * 256) * 256 + port / 256, "
    "address = 127 + 256 * 256 * 256, padding_first = 0, padding_second = 0)"
)


def local(id):
    return {"local": id}


def operations(loopback_body=LOOPBACK_BODY, size=16):
    return [
        {"op": "set_version", "version": VERSION, "expected_version": None},
        {"op": "put_structure", "id": "address", "name": ADDRESS, "parents": [],
         "fields": [{"name": name, "type": kind} for name, kind in FIELDS], "copy_policy": "copyable"},
        {"op": "bind_structure", "name": ADDRESS, "structure": local("address"),
         "expected_structure": None},
        {"op": "put_contract", "id": "loopback", "rules": [{"kind": "ensures", "predicate": LOOPBACK_RESULT}]},
        {"op": "put_contract", "id": "address_size", "rules": [{"kind": "ensures", "predicate": f"result == {size}"}]},
        *export("sockaddr_in_loopback", f"(port: U16) -> Structure<{ADDRESS}>", loopback_body, local("loopback")),
        *export("sockaddr_in_size", "() -> U64", "{ total_scalar({ return size_of::<record::linux_net::SockaddrIn>(); }) }",
                local("address_size")),
    ]


def export(name, signature, body, contract):
    return [
        {"op": "put_function", "id": name, "signature": signature, "canonical_body": body,
         "provided_contract": contract, **TARGET},
        {"op": "put_interface", "id": f"{name}_interface", "name": name, "public_contract": contract},
        {"op": "bind", "interface": local(f"{name}_interface"), "implementation": local(name),
         "expected_implementation": None, **TARGET},
    ]


def publish(call):
    workspace = call("create_package", {"name": PACKAGE, "language_version": EDITION})
    workspace_id = workspace["workspace_id"]
    final = call("apply_change_set", {"workspace_id": workspace_id, "expected_revision": 0,
                                      "idempotency_key": "linux-net", "operations": operations()})
    selection = {"workspace_id": workspace_id, "expected_revision": final["revision"]}
    return call("commit_workspace", selection)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--url", default="http://127.0.0.1:8765/mcp")
    args = parser.parse_args()
    with connect_http(args.url) as client:
        def call(name, arguments):
            result = client.call_tool(name, arguments)
            if result.get("isError", False):
                raise RuntimeError(result)
            return result["structuredContent"]
        print(json.dumps(publish(call)))


if __name__ == "__main__":
    main()
