"""Check local host-field loans before committing and after C ABI lowering."""

import subprocess

from exact_layout_target import EDITION, TARGET, exported
from mcp_e2e import apply_request, local, scope, server
from run_timing import step


PACKAGE = "exact_loan"
SHARED = '{"borrow":"shared","type":"Structure<exact_loan.Packet>"}'
EXCLUSIVE = '{"borrow":"exclusive","type":"Structure<exact_loan.Packet>"}'


def check_exact_host_borrows(executable, root):
    with server(executable, root / "exact-loan-author") as client:
        workspace = client.call("create_package", {"name": PACKAGE, "language_version": EDITION})
        workspace_id = workspace["workspace_id"]
        plain = local("plain")
        authored = client.call("apply_change_set", apply_request(workspace_id, 0, "host-borrows", [
            {"op": "set_version", "version": "1", "expected_version": None},
            {"op": "put_contract", "id": "plain", "rules": []},
            {"op": "put_structure", "id": "header", "name": f"{PACKAGE}.Header", "parents": [],
             "fields": [{"name": "count", "type": "U16"}, {"name": "fixed", "type": "U16"},
                        {"name": "sequence", "type": "U32"}], "copy_policy": "copyable"},
            {"op": "put_structure", "id": "packet", "name": f"{PACKAGE}.Packet", "parents": [],
             "fields": [{"name": "header", "type": {"struct_impl_hash": local("header")}}],
             "copy_policy": "copyable"},
            {"op": "put_structure_layout", "id": "header_layout", "structure": local("header"),
             "target_abi_profile": TARGET, "fields": [{"name": "fixed", "options": [{"byte_order": "le"}]}]},
            {"op": "put_structure_layout", "id": "packet_layout", "structure": local("packet"),
             "target_abi_profile": TARGET,
             "fields": [{"name": "header", "options": [{"layout_hash": local("header_layout")}]}]},
            {"op": "put_structure_type", "id": "packet_type", "layout": local("packet_layout")},
            {"op": "bind_structure_type", "name": f"{PACKAGE}.Packet", "target_abi_profile": TARGET,
             "chosen_type": local("packet_type"), "expected_type": None},
            *exported("borrow_count", f"(packet: {SHARED}) -> U16",
                      "{ let slot = &packet.header.count; *slot }", plain, owner=PACKAGE),
            *exported("borrow_swap_count", f"(packet: {EXCLUSIVE}, count: U16) -> U32", """{
                let slot = &mut packet.header.count;
                let sequence = &mut packet.header.sequence;
                *slot = count;
                *sequence
            }""", plain, owner=PACKAGE),
        ]))
        ids = authored["identities"]
        for label, signature, body, diagnostic in (
            ("fixed_ref", f"(packet: {SHARED}) -> U16",
             "{ let slot = &packet.header.fixed; *slot }", "require host byte order"),
            ("shared_place", f"(packet: {SHARED}) -> U16",
             "{ let slot = &mut packet.header.count; *slot }", "requires writable exact record storage"),
            ("shared_store", f"(packet: {EXCLUSIVE}) -> Unit",
             "{ let slot = &packet.header.count; *slot = 1u16; }", "requires an exclusive field reference"),
            ("overlap", f"(packet: {EXCLUSIVE}) -> U16", """{
                let first = &mut packet.header.count;
                let second = &mut packet.header.count;
                *first = 1u16;
                *second
            }""", "cannot borrow"),
            ("write_while_borrowed", f"(packet: {EXCLUSIVE}) -> U16", """{
                let slot = &packet.header.count;
                packet.header.count = 1u16;
                *slot
            }""", "cannot assign"),
            ("escape", f"(packet: {SHARED}) -> U16",
             "{ let slot = &packet.header.count; slot }", "has a different type from its use"),
            ("retained_alias", f"(packet: {SHARED}) -> U16",
             "{ let slot = &packet.header.count; let alias = slot; *alias }", "require a direct local borrow binding"),
        ):
            refused = client.call("apply_change_set", apply_request(workspace_id, authored["revision"], label, [
                *exported(label, signature, body, ids["plain"], owner=PACKAGE, c_symbol=False),
            ]), succeeds=False)
            assert diagnostic in refused["message"], refused
        verified = client.call("verify_workspace", scope(authored))
        assert verified["report"]["ok"], verified
        committed = client.call("commit_workspace", scope(authored))

    source = root / "exact-loan.c"
    source.write_text(r"""
#include <assert.h>
#include <string.h>

int main(void)
{
    struct PACKET packet = {0};
    packet.llmlang_field_header.llmlang_field_count = 0x1234;
    packet.llmlang_field_header.llmlang_field_sequence = UINT32_C(0x56789abc);
    packet.llmlang_field_header.llmlang_field_fixed = 0xfedc;
    struct PACKET expected = packet;
    expected.llmlang_field_header.llmlang_field_count = 0xabcd;
    assert(llmlang_c_exact_borrow_count(&packet) == 0x1234);
    assert(llmlang_c_exact_borrow_swap_count(&packet, 0xabcd) == UINT32_C(0x56789abc));
    assert(llmlang_c_exact_borrow_count(&packet) == 0xabcd);
    assert(memcmp(&expected, &packet, sizeof(packet)) == 0);
}
""", encoding="utf-8")
    with server(executable, root / "exact-loan-fresh") as client:
        imported = client.call("import_package", {"path": committed["package_path"]})
        assert imported["snapshot_id"] == committed["snapshot_id"], imported
        for optimize in (False, True):
            level = 3 if optimize else 0
            build = client.call("build_package", {"snapshot_id": imported["snapshot_id"], "target": "linux-x86_64",
                                                  "artifact_kind": "c_shared", "optimize": optimize})
            binary = root / f"exact-loan-O{level}"
            with step("compiler", f"independent exact field loan C O{level}"):
                subprocess.run(["cc", "-std=c17", "-Wall", "-Wextra", "-Werror", f"-O{level}",
                                "-include", build["header"], f'-DPACKET=llmlang_record_{ids["packet_type"]}',
                                source, build["artifact"], "-o", binary], check=True, timeout=30)
            with step("process", f"independent exact field loan C O{level}"):
                subprocess.run([binary], check=True, timeout=10)
