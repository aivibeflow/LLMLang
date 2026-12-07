"""Exercise authored fixed-order fields through a fresh System V shared library."""

import subprocess

from mcp_e2e import apply_request, local, read_object, scope, server
from run_timing import step


EDITION = "2.5.9.1.1"
TARGET = {"abi": "linux-x86_64-sysv", "version": 1}
SCOPE = {"arch": "x86_64", "os": "linux"}


def structure(identifier, name, fields):
    return {"op": "put_structure", "id": identifier, "name": f"exact_wire.{name}",
            "parents": [], "fields": fields, "copy_policy": "copyable"}


def layout(identifier, record, fields):
    return {"op": "put_structure_layout", "id": identifier, "structure": local(record),
            "target_abi_profile": TARGET, "fields": fields}


def select_type(identifier, name, layout_id):
    return [{"op": "put_structure_type", "id": identifier, "layout": local(layout_id)},
            {"op": "bind_structure_type", "name": f"exact_wire.{name}", "target_abi_profile": TARGET,
             "chosen_type": local(identifier), "expected_type": None}]


def exported(name, signature, body, plain, *, c_symbol=True, owner="exact_wire"):
    function = {"op": "put_function", "id": name, "signature": signature, "canonical_body": body,
                "provided_contract": plain, **SCOPE}
    interface = {"op": "put_interface", "id": f"{name}_api", "name": f"{owner}.{name}",
                 "public_contract": plain}
    operations = [function, interface, {
        "op": "bind", "interface": local(interface["id"]), "implementation": local(name),
        "expected_implementation": None, **SCOPE,
    }]
    if c_symbol:
        operations.append({"op": "put_export", "interface": local(interface["id"]),
                           "declaration": {"abi": TARGET["abi"], "symbol": f"llmlang_c_exact_{name}"}})
    return operations


def check_exact_layouts(executable, root):
    shared = '{"borrow":"shared","type":"Structure<exact_wire.Address>"}'
    exclusive = '{"borrow":"exclusive","type":"Structure<exact_wire.Address>"}'
    with server(executable, root / "exact-layout-author") as client:
        workspace = client.call("create_package", {"name": "exact_wire", "language_version": EDITION})
        workspace_id = workspace["workspace_id"]
        plain = local("plain")
        authored = client.call("apply_change_set", apply_request(workspace_id, 0, "wire-address", [
            {"op": "set_version", "version": "1", "expected_version": None},
            {"op": "put_contract", "id": "plain", "rules": []},
            structure("header", "Header", [{"name": "port", "type": "U16"}, {"name": "tag", "type": "U8"}]),
            structure("address", "Address", [{"name": "header", "type": {"struct_impl_hash": local("header")}},
                                            {"name": "word", "type": "U64"}]),
            layout("wire_header", "header", [{"name": "port", "options": [{"byte_order": "net"}]}]),
            layout("host_header", "header", []),
            layout("wire_address", "address", [
                {"name": "header", "options": [{"layout_hash": local("wire_header")}]},
                {"name": "word", "options": [{"byte_order": "le"}]},
            ]),
            {"op": "put_structure_type", "id": "host_type", "layout": local("host_header")},
            *select_type("header_type", "Header", "wire_header"),
            *select_type("address_type", "Address", "wire_address"),
            *exported("make", "(port: U16, tag: U8, word: U64) -> Structure<exact_wire.Address>", """{
                record::exact_wire::Address {
                    header: record::exact_wire::Header { port: port, tag: tag },
                    word: word,
                }
            }""", plain),
            *exported("read", f"(packet: {shared}) -> U16", "{ packet.header.port }", plain),
            *exported("store", f"(packet: {exclusive}, port: U16) -> Unit", "{ packet.header.port = port; }", plain),
            *exported("constant_port", "() -> U16", """{
                let header = record::exact_wire::Header { port: 0x1234u16, tag: 7u8 };
                header.port
            }""", plain, c_symbol=False),
        ]))
        ids = authored["identities"]
        bad = client.call("apply_change_set", apply_request(workspace_id, authored["revision"], "borrow-wire", [
            *exported("bad", f"(packet: {shared}) -> U16", "{ let field = &packet.header.port; 0u16 }",
                      ids["plain"], c_symbol=False),
        ]), succeeds=False)
        assert "references to exact fields require host byte order" in bad["message"], bad

        for label, signature, body in (
            ("wrong_result", f"(packet: {shared}) -> U16", "{ false }"),
            ("wrong_store", f"(packet: {exclusive}, port: U32) -> Unit", "{ packet.header.port = port; }"),
            ("moved_borrow", f"(packet: {exclusive}, port: U16) -> Unit", "{ packet; packet.header.port = port; }"),
        ):
            refused = client.call("apply_change_set", apply_request(workspace_id, authored["revision"], label, [
                *exported(label, signature, body, ids["plain"], c_symbol=False),
            ]), succeeds=False)
            diagnostic = ("exact field operations cannot consume a record borrow" if label == "moved_borrow"
                          else "exact field value has a different type from its use")
            assert diagnostic in refused["message"], refused

        host = '{"borrow":"shared","type":{"type_hash":"' + ids["host_type"] + '"}}'
        conflict = client.call("apply_change_set", apply_request(workspace_id, authored["revision"], "mixed-layout", [
            *exported("host_read", f"(packet: {host}) -> U16", "{ packet.port }",
                      ids["plain"], c_symbol=False),
        ]), succeeds=False)
        assert all(text in conflict["message"] for text in (
            "conflicting layouts", ids["host_header"], ids["wire_header"], "host_read", "signature",
        )), conflict

        verified = client.call("verify_workspace", scope(authored))
        assert verified["report"]["ok"], verified
        committed = client.call("commit_workspace", scope(authored))
        check_transitive_conflict(client, committed, ids, shared, host)
        caller = check_dependency_calls(client, committed, ids, host)

    source = root / "exact-layout.c"
    source.write_text(r'''
#include <assert.h>
#include <string.h>

int main(void)
{
    struct ADDRESS packet = llmlang_c_exact_make(0x1234, 7, UINT64_C(0x1122334455667788));
    unsigned char *bytes = (unsigned char *)&packet;
    const unsigned char word[] = {0x88, 0x77, 0x66, 0x55, 0x44, 0x33, 0x22, 0x11};
    assert(sizeof packet == 16 && _Alignof(struct ADDRESS) == 8);
    assert(bytes[0] == 0x12 && bytes[1] == 0x34 && bytes[2] == 7);
    assert(memcmp(bytes + 8, word, sizeof word) == 0);
    bytes[0] = 0xfe;
    bytes[1] = 0xdc;
    assert(llmlang_c_exact_read(&packet) == 0xfedc);
    unsigned char before[sizeof packet];
    memcpy(before, bytes, sizeof before);
    llmlang_c_exact_store(&packet, 0xabcd);
    assert(llmlang_c_exact_read(&packet) == 0xabcd);
    assert(bytes[0] == 0xab && bytes[1] == 0xcd);
    assert(memcmp(before + 2, bytes + 2, sizeof before - 2) == 0);
}
''', encoding="utf-8")
    with server(executable, root / "exact-layout-fresh") as client:
        imported = client.call("import_package", {"path": committed["package_path"]})
        snapshot = imported["snapshot_id"]
        assert snapshot == committed["snapshot_id"], imported
        imported_caller = client.call("import_package", {"path": caller["package_path"]})
        assert imported_caller["snapshot_id"] == caller["snapshot_id"], imported_caller
        uri = f"llmlang://snapshot/{snapshot}/object"
        function = read_object(client, f'{uri}/functions/{ids["store"]}')
        signature = function["row"]["function_signature_hash"]
        pins = read_object(client, f"{uri}/function_signatures/{signature}")["outgoing"]
        assert any(pin["uri"] == f'{uri}/structure_types/{ids["address_type"]}' for pin in pins), pins
        for optimize in (False, True):
            level = 3 if optimize else 0
            build = client.call("build_package", {"snapshot_id": snapshot, "target": "linux-x86_64",
                                                  "artifact_kind": "c_shared", "optimize": optimize})
            binary = root / f"exact-layout-O{level}"
            with step("compiler", f"independent exact-layout C O{level}"):
                subprocess.run(["cc", "-std=c17", "-Wall", "-Wextra", "-Werror", f"-O{level}",
                                "-include", build["header"], f'-DADDRESS=llmlang_record_{ids["address_type"]}',
                                source, build["artifact"], "-o", binary], check=True, timeout=30)
            with step("process", f"independent exact-layout C O{level}"):
                subprocess.run([binary], check=True, timeout=10)
            run_dependency_call(client, imported_caller["snapshot_id"], root, level, optimize)


def check_dependency_calls(client, wire, ids, host):
    workspace = client.call("create_package", {"name": "wire_caller", "language_version": EDITION})
    workspace_id = workspace["workspace_id"]
    body = f'{{ call("{ids["constant_port"]}", "{ids["plain"]}") }}'
    edited = client.call("apply_change_set", apply_request(workspace_id, 0, "wire-caller", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "pin_dependency", "name": "exact_wire", "version": wire["version"], "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        *exported("get_port", "() -> U16", body, local("plain"), owner="wire_caller"),
    ]))
    plain = edited["identities"]["plain"]
    bad_call = client.call("apply_change_set", apply_request(workspace_id, edited["revision"], "wrong-contract", [
        *exported("bad", "() -> U16", body.replace(ids["plain"], "a" * 64), plain, owner="wire_caller"),
    ]), succeeds=False)
    assert "identical empty provided and required contracts" in bad_call["message"], bad_call
    unknown_call = client.call("apply_change_set", apply_request(workspace_id, edited["revision"], "unknown-call", [
        *exported("unknown", "() -> U16", "{ indirect() }", plain, owner="wire_caller"),
    ]), succeeds=False)
    assert "require call(implementation, contract" in unknown_call["message"], unknown_call
    conflict = client.call("apply_change_set", apply_request(workspace_id, edited["revision"], "callee-layout-conflict", [
        *exported("host_port", f"(packet: {host}) -> U16", "{ packet.port }", plain, owner="wire_caller"),
    ]), succeeds=False)
    assert all(text in conflict["message"] for text in (
        "conflicting layouts", ids["host_header"], ids["wire_header"], "host_port", "get_port -> exact_wire.constant_port -> body",
    )), conflict
    checked = client.call("verify_workspace", scope(edited))
    assert checked["report"]["ok"], checked
    return client.call("commit_workspace", scope(edited))


def run_dependency_call(client, snapshot, root, level, optimize):
    build = client.call("build_package", {"snapshot_id": snapshot, "target": "linux-x86_64",
                                          "artifact_kind": "c_shared", "optimize": optimize})
    source = root / "exact-foreign-call.c"
    source.write_text("#include <assert.h>\nint main(void) { assert(llmlang_c_exact_get_port() == 0x1234); }\n",
                      encoding="utf-8")
    binary = root / f"exact-foreign-call-O{level}"
    with step("compiler", f"independent exact call C O{level}"):
        subprocess.run(["cc", "-std=c17", "-Wall", "-Wextra", "-Werror", f"-O{level}",
                        "-include", build["header"], source, build["artifact"], "-o", binary],
                       check=True, timeout=30)
    with step("process", f"independent exact call C O{level}"):
        subprocess.run([binary], check=True, timeout=10)


def check_transitive_conflict(client, wire, ids, shared, host):
    alias = client.call("create_package", {"name": "wire_catalog", "language_version": EDITION})
    aliased = client.call("apply_change_set", apply_request(alias["workspace_id"], 0, "wire-catalog", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "pin_dependency", "name": "exact_wire", "version": wire["version"], "expected_version": None},
        {"op": "bind_structure_type", "name": "exact_wire.Header", "target_abi_profile": TARGET,
         "chosen_type": ids["host_type"], "expected_type": None},
    ]))
    catalog = client.call("commit_workspace", scope(aliased))
    consumer = client.call("create_package", {"name": "wire_consumer", "language_version": EDITION})
    plain = local("plain")
    selected = client.call("apply_change_set", apply_request(consumer["workspace_id"], 0, "wire-consumer", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "pin_dependency", "name": "wire_catalog", "version": catalog["version"], "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        *exported("wire_read", f"(packet: {shared}) -> U16", "{ packet.header.port }",
                  plain, c_symbol=False, owner="wire_consumer"),
    ]))
    conflict = client.call("apply_change_set", apply_request(
        consumer["workspace_id"], selected["revision"], "mixed-transitive-layouts", [
        *exported("native_read", f"(packet: {host}) -> U16", "{ packet.port }",
                  selected["identities"]["plain"], c_symbol=False, owner="wire_consumer"),
    ]), succeeds=False)
    assert all(text in conflict["message"] for text in (
        "conflicting layouts", ids["host_header"], ids["wire_header"], "native_read", "wire_read", "header",
    )), conflict
    committed = client.call("commit_workspace", scope(selected))
    assert committed["version"] == "1", committed
