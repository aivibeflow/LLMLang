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


def sockaddr_in_operations(plain):
    padding = [f"pad_{index}" for index in range(8)]
    padding_initializer = ", ".join(f"{name}: 0u8" for name in padding)
    shared = '{"borrow":"shared","type":"Structure<exact_wire.SockaddrIn>"}'
    exclusive = '{"borrow":"exclusive","type":"Structure<exact_wire.SockaddrIn>"}'
    return [
        structure("ipv4", "InAddr", [{"name": "s_addr", "type": "U32"}]),
        structure("sockaddr", "SockaddrIn", [
            {"name": "sin_family", "type": "U16"},
            {"name": "sin_port", "type": "U16"},
            {"name": "sin_addr", "type": {"struct_impl_hash": local("ipv4")}},
            *({"name": name, "type": "U8"} for name in padding),
        ]),
        layout("ipv4_layout", "ipv4", [{"name": "s_addr", "options": [{"byte_order": "net"}]}]),
        layout("sockaddr_layout", "sockaddr", [
            {"name": "sin_port", "options": [{"byte_order": "net"}]},
            {"name": "sin_addr", "options": [{"layout_hash": local("ipv4_layout")}]},
        ]),
        *select_type("ipv4_type", "InAddr", "ipv4_layout"),
        *select_type("sockaddr_type", "SockaddrIn", "sockaddr_layout"),
        *exported("make_sockaddr", "(family: U16, port: U16, address: U32) -> Structure<exact_wire.SockaddrIn>",
                  f"""{{ record::exact_wire::SockaddrIn {{
                      sin_family: family, sin_port: port,
                      sin_addr: record::exact_wire::InAddr {{ s_addr: address }},
                      {padding_initializer},
                  }} }}""", plain),
        *exported("sockaddr_family", f"(address: {shared}) -> U16", "{ address.sin_family }", plain),
        *exported("sockaddr_port", f"(address: {shared}) -> U16", "{ address.sin_port }", plain),
        *exported("sockaddr_ipv4", f"(address: {shared}) -> U32", "{ address.sin_addr.s_addr }", plain),
        *exported("set_sockaddr_port", f"(address: {exclusive}, port: U16) -> Unit",
                  "{ address.sin_port = port; }", plain),
    ]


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
            *exported("make_wire_header", "() -> Structure<exact_wire.Header>",
                      "{ record::exact_wire::Header { port: 0x1234u16, tag: 7u8 } }", plain),
            *exported("read", f"(packet: {shared}) -> U16", "{ packet.header.port }", plain),
            *exported("store", f"(packet: {exclusive}, port: U16) -> Unit", "{ packet.header.port = port; }", plain),
            *exported("constant_port", "() -> U16", """{
                let header = record::exact_wire::Header { port: 0x1234u16, tag: 7u8 };
                header.port
            }""", plain, c_symbol=False),
            *sockaddr_in_operations(plain),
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
        caller, caller_ids = check_dependency_calls(client, committed, ids, host)
        versioned = check_versioned_layouts(client, caller, caller_ids, committed, ids)

    source = root / "exact-layout.c"
    source.write_text(r'''
#include <assert.h>
#include <arpa/inet.h>
#include <stddef.h>
#include <string.h>

_Static_assert(sizeof(struct SOCKET_ADDRESS) == sizeof(struct sockaddr_in), "sockaddr_in size");
_Static_assert(_Alignof(struct SOCKET_ADDRESS) == _Alignof(struct sockaddr_in), "sockaddr_in alignment");
_Static_assert(sizeof(struct SOCKET_ADDRESS[2]) == sizeof(struct sockaddr_in[2]), "sockaddr_in stride");
_Static_assert(sizeof(struct IPV4_ADDRESS) == sizeof(struct in_addr), "in_addr size");
_Static_assert(_Alignof(struct IPV4_ADDRESS) == _Alignof(struct in_addr), "in_addr alignment");
_Static_assert(offsetof(struct IPV4_ADDRESS, llmlang_field_s_addr) == offsetof(struct in_addr, s_addr),
               "in_addr.s_addr offset");
#define CHECK_OFFSET(field) \
    _Static_assert(offsetof(struct SOCKET_ADDRESS, llmlang_field_ ## field) == \
                   offsetof(struct sockaddr_in, field), "sockaddr_in." #field " offset")
CHECK_OFFSET(sin_family);
CHECK_OFFSET(sin_port);
CHECK_OFFSET(sin_addr);
_Static_assert(offsetof(struct SOCKET_ADDRESS, llmlang_field_pad_0) == offsetof(struct sockaddr_in, sin_zero),
               "sockaddr_in.sin_zero start");
_Static_assert(offsetof(struct SOCKET_ADDRESS, llmlang_field_pad_7) ==
               offsetof(struct sockaddr_in, sin_zero) + sizeof(((struct sockaddr_in *)0)->sin_zero) - 1,
               "sockaddr_in.sin_zero end");

static void check_sockaddr_in(void)
{
    const uint16_t ports[] = {0, UINT16_MAX, 0x1234};
    const uint32_t addresses[] = {0, UINT32_MAX, UINT32_C(0xc000027b)};
    for (size_t i = 0; i < sizeof(ports) / sizeof(ports[0]); ++i) {
        struct SOCKET_ADDRESS wire = llmlang_c_exact_make_sockaddr(AF_INET, ports[i], addresses[i]);
        struct sockaddr_in native;
        memcpy(&native, &wire, sizeof(native));
        assert(native.sin_family == AF_INET);
        assert(ntohs(native.sin_port) == ports[i]);
        assert(ntohl(native.sin_addr.s_addr) == addresses[i]);
        const unsigned char *bytes = (const unsigned char *)&native.sin_port;
        assert(bytes[0] == ports[i] >> 8 && bytes[1] == (ports[i] & 0xff));
        assert(memcmp(native.sin_zero, (unsigned char[8]){0}, sizeof(native.sin_zero)) == 0);

        memset(&native, 0x55, sizeof(native));
        native.sin_family = AF_INET;
        native.sin_port = htons(ports[i]);
        native.sin_addr.s_addr = htonl(addresses[i]);
        memcpy(&wire, &native, sizeof(wire));
        assert(llmlang_c_exact_sockaddr_family(&wire) == AF_INET);
        assert(llmlang_c_exact_sockaddr_port(&wire) == ports[i]);
        assert(llmlang_c_exact_sockaddr_ipv4(&wire) == addresses[i]);

        native.sin_port = htons(0xfedc);
        llmlang_c_exact_set_sockaddr_port(&wire, 0xfedc);
        assert(memcmp(&wire, &native, sizeof(wire)) == 0);
    }
}

int main(void)
{
    check_sockaddr_in();
    struct WIRE_HEADER header = llmlang_c_exact_make_wire_header();
    assert(*(const unsigned char *)&header == 0x12);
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
        assert_signature_type(client, snapshot, ids["store"], ids["address_type"])
        assert_signature_type(client, snapshot, ids["make_wire_header"], ids["header_type"])
        check_versioned_layout_artifacts(client, root, *versioned)
        for optimize in (False, True):
            level = 3 if optimize else 0
            build = client.call("build_package", {"snapshot_id": snapshot, "target": "linux-x86_64",
                                                  "artifact_kind": "c_shared", "optimize": optimize})
            binary = root / f"exact-layout-O{level}"
            with step("compiler", f"independent exact-layout C O{level}"):
                subprocess.run(["cc", "-std=c17", "-Wall", "-Wextra", "-Werror", f"-O{level}",
                                "-include", build["header"], f'-DADDRESS=llmlang_record_{ids["address_type"]}',
                                f'-DWIRE_HEADER=llmlang_record_{ids["header_type"]}',
                                f'-DSOCKET_ADDRESS=llmlang_record_{ids["sockaddr_type"]}',
                                f'-DIPV4_ADDRESS=llmlang_record_{ids["ipv4_type"]}',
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
    return client.call("commit_workspace", scope(edited)), edited["identities"]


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


def check_versioned_layouts(client, left, left_ids, wire, wire_ids):
    def author(name, version, operations):
        workspace = client.call("create_package", {"name": name, "language_version": EDITION})
        return client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, name, [
            {"op": "set_version", "version": version, "expected_version": None},
            {"op": "put_contract", "id": "plain", "rules": []},
            *operations,
        ]))

    def depend(name, package):
        return {"op": "pin_dependency", "name": name, "version": package["version"], "expected_version": None}

    def call_into(ids, name):
        return f'call("{ids[name]}", "{ids["plain"]}")'

    plain = local("plain")
    native = author("exact_wire", "2", [
        structure("header", "Header", [{"name": "port", "type": "U16"}, {"name": "tag", "type": "U8"}]),
        layout("host_header", "header", []),
        *select_type("header_type", "Header", "host_header"),
        *exported("make_native", "() -> Structure<exact_wire.Header>",
                  "{ record::exact_wire::Header { port: 0x1234u16, tag: 7u8 } }", plain),
        *exported("native_port", "() -> U16",
                  "{ let header = record::exact_wire::Header { port: 0x1234u16, tag: 7u8 }; header.port }",
                  plain, c_symbol=False),
    ])
    native_ids = native["identities"]
    assert native_ids["header"] == wire_ids["header"]
    assert native_ids["host_header"] != wire_ids["wire_header"]
    assert native_ids["header_type"] != wire_ids["header_type"]
    native_package = client.call("commit_workspace", scope(native))

    def intermediate(name, dependency, ids, leaf):
        edited = author(name, "1", [
            depend("exact_wire", dependency),
            *exported("forward", "() -> U16", "{ let port = " + call_into(ids, leaf) + "; port }",
                      plain, owner=name, c_symbol=False),
        ])
        return client.call("commit_workspace", scope(edited)), edited["identities"]

    matching, matching_ids = intermediate("wire_same", wire, wire_ids, "constant_port")
    different, different_ids = intermediate("wire_other", native_package, native_ids, "native_port")
    both = author("wire_diamond", "1", [
        depend("wire_caller", left), depend("wire_same", matching),
        *exported("both_ports", "() -> U16",
                  "{ " + call_into(left_ids, "get_port") + "; " + call_into(matching_ids, "forward") + " }",
                  plain, owner="wire_diamond"),
    ])
    error = client.call("apply_change_set", apply_request(both["workspace_id"], both["revision"], "diamond-conflict", [
        depend("wire_other", different),
        *exported("other_port", "() -> U16", "{ " + call_into(different_ids, "forward") + " }",
                  both["identities"]["plain"], owner="wire_diamond"),
    ]), succeeds=False)
    assert all(text in error["message"] for text in (
        "conflicting layouts", native_ids["host_header"], wire_ids["wire_header"],
        "other_port -> wire_other.forward -> exact_wire.native_port -> body", "both_ports",
    )), error
    diamond = client.call("commit_workspace", scope(both))
    return native_package, native_ids, matching, diamond


def check_versioned_layout_artifacts(client, root, native_package, native_ids, matching, diamond):
    def import_snapshot(package):
        imported = client.call("import_package", {"path": package["package_path"]})
        assert imported["snapshot_id"] == package["snapshot_id"], imported
        return imported["snapshot_id"]

    native = import_snapshot(native_package)
    import_snapshot(matching)
    combined = import_snapshot(diamond)
    assert_signature_type(client, native, native_ids["make_native"], native_ids["header_type"])
    for snapshot, name, statement in (
        (native, "native-header", "assert(*(const unsigned char *)&header == 0x34);"),
        (combined, "diamond-layout", "assert(llmlang_c_exact_both_ports() == 0x1234);"),
    ):
        build = client.call("build_package", {"snapshot_id": snapshot, "target": "linux-x86_64",
                                              "artifact_kind": "c_shared", "optimize": True})
        source = root / f"{name}.c"
        setup = (f'struct llmlang_record_{native_ids["header_type"]} header = llmlang_c_exact_make_native();'
                 if snapshot == native else "")
        source.write_text(f"#include <assert.h>\nint main(void) {{ {setup} {statement} }}\n", encoding="utf-8")
        binary = root / name
        with step("compiler", f"independent {name} C O3"):
            subprocess.run(["cc", "-std=c17", "-Wall", "-Wextra", "-Werror", "-O3",
                            "-include", build["header"], source, build["artifact"], "-o", binary],
                           check=True, timeout=30)
        with step("process", f"independent {name} C O3"):
            subprocess.run([binary], check=True, timeout=10)


def assert_signature_type(client, snapshot, function_hash, type_hash):
    uri = f"llmlang://snapshot/{snapshot}/object"
    function = read_object(client, f"{uri}/functions/{function_hash}")["row"]
    pins = read_object(client, f'{uri}/function_signatures/{function["function_signature_hash"]}')["outgoing"]
    assert any(pin["uri"] == f"{uri}/structure_types/{type_hash}" for pin in pins), pins
