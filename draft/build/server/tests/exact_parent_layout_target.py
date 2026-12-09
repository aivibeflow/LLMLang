"""Compare ordered exact parent subobjects against independently declared C records."""

import subprocess

from exact_layout_target import EDITION, TARGET, exported
from mcp_e2e import apply_request, local, read_object, scope, server
from run_timing import step


PACKAGE = "exact_parents"
OWNED = f"Structure<{PACKAGE}.Diamond>"
SHARED = '{"borrow":"shared","type":"' + OWNED + '"}'
EXCLUSIVE = '{"borrow":"exclusive","type":"' + OWNED + '"}'
WRAPPED_EXCLUSIVE = '{"borrow":"exclusive","type":"Structure<' + PACKAGE + '.WrappedDiamond>"}'


def record(identifier, name, fields, parents=(), order=()):
    layout = f"{identifier}_layout"
    kind = f"{identifier}_type"
    options = [{"name": alias, "options": [{"layout_hash": local(f"{parent}_layout")}]}
               for alias, parent in parents]
    options.extend({"name": field, "options": [{"byte_order": encoding}]} for field, encoding in order)
    return [
        {"op": "put_structure", "id": identifier, "name": f"{PACKAGE}.{name}",
         "parents": [{"name": alias, "struct_impl_hash": local(parent)} for alias, parent in parents],
         "fields": [{"name": field, "type": kind} for field, kind in fields], "copy_policy": "copyable"},
        {"op": "put_structure_layout", "id": layout, "structure": local(identifier),
         "target_abi_profile": TARGET, "fields": options},
        {"op": "put_structure_type", "id": kind, "layout": local(layout)},
        {"op": "bind_structure_type", "name": f"{PACKAGE}.{name}", "target_abi_profile": TARGET,
         "chosen_type": local(kind), "expected_type": None},
    ]


def check_exact_parent_layout(executable, root):
    plain = local("plain")
    with server(executable, root / "exact-parents-author") as client:
        workspace = client.call("create_package", {"name": PACKAGE, "language_version": EDITION})
        workspace_id = workspace["workspace_id"]
        authored = client.call("apply_change_set", apply_request(workspace_id, 0, "diamond", [
            {"op": "set_version", "version": "1", "expected_version": None},
            {"op": "put_contract", "id": "plain", "rules": []},
            *record("base", "Base", [("port", "U16"), ("counter", "U32")], order=[("port", "net")]),
            *record("left", "Left", [("left_tag", "U8")], parents=[("base", "base")]),
            *record("right", "Right", [("right_tag", "U16")], parents=[("base", "base")]),
            *record("diamond", "Diamond", [("revision", "U64")], parents=[("z_left", "left"), ("a_right", "right")]),
            *record("wrapped", "WrappedDiamond", [("stamp", "U32")], parents=[("diamond", "diamond")]),
            *exported("make_diamond", f"(left: U16, right: U16) -> {OWNED}", f"""{{
                record::{PACKAGE}::Diamond {{
                    revision: 99u64,
                    a_right: record::{PACKAGE}::Right {{
                        right_tag: 51u16, base: record::{PACKAGE}::Base {{ port: right, counter: 42u32 }},
                    }},
                    z_left: record::{PACKAGE}::Left {{
                        left_tag: 53u8, base: record::{PACKAGE}::Base {{ port: left, counter: 17u32 }},
                    }},
                }}
            }}""", plain, owner=PACKAGE),
            *exported("read_left_port", f"(value: {SHARED}) -> U16",
                      "{ value.z_left.base.port }", plain, owner=PACKAGE),
            *exported("read_left_short", f"(value: {SHARED}) -> U16",
                      "{ value.z_left.port }", plain, owner=PACKAGE),
            *exported("read_left_tag", f"(value: {SHARED}) -> U8",
                      "{ value.left_tag }", plain, owner=PACKAGE),
            *exported("replace_right_tag", f"(value: {EXCLUSIVE}, next: U16) -> U16",
                      "{ let tag = &mut value.right_tag; let prior = *tag; *tag = next; prior }",
                      plain, owner=PACKAGE),
            *exported("read_right_port", f"(value: {SHARED}) -> U16",
                      "{ value.a_right.base.port }", plain, owner=PACKAGE),
            *exported("write_left_port", f"(value: {EXCLUSIVE}, port: U16) -> Unit",
                      "{ value.z_left.base.port = port; }", plain, owner=PACKAGE),
            *exported("write_right_counter", f"(value: {EXCLUSIVE}, next: U32) -> U32",
                      "{ let counter = &mut value.a_right.base.counter; let prior = *counter; *counter = next; prior }",
                      plain, owner=PACKAGE),
            *exported("read_parent_loan", f"(value: {SHARED}) -> U16",
                      "{ let right = &value.a_right.base; right.port }", plain, owner=PACKAGE),
            *exported("write_sibling_parent_loans", f"(value: {EXCLUSIVE}, next: U32) -> U32",
                      "{ let left = &mut value.z_left.base; let right = &mut value.a_right.base; "
                      "left.counter = next; let prior = right.counter; right.counter = left.counter; prior }",
                      plain, owner=PACKAGE),
            *exported("write_transitive_parent_loans",
                      f"(value: {WRAPPED_EXCLUSIVE}, left_next: U32, right_next: U32) -> U32", """{
                let common = &mut value.diamond;
                let left = &mut common.z_left;
                let right = &mut common.a_right;
                let left_base = &mut left.base;
                let right_base = &mut right.base;
                let prior = right_base.counter;
                left_base.counter = left_next;
                right_base.counter = right_next;
                prior
            }""", plain, owner=PACKAGE),
            *exported("construct_independent_base", f"(value: {SHARED}) -> Structure<{PACKAGE}.Base>",
                      f"{{ record::{PACKAGE}::Base {{ port: value.z_left.base.port, counter: value.z_left.base.counter }} }}",
                      plain, owner=PACKAGE),
        ]))
        ids = authored["identities"]
        view = {"workspace_id": workspace_id}
        before_refusals = client.call("inspect_workspace", view)
        for name, signature, body, diagnostic in (
            ("ambiguous_port", f"(value: {SHARED}) -> U16", "{ value.port }",
             "ambiguous inherited field port: qualify z_left.base.port or a_right.base.port"),
            ("ambiguous_counter", f"(value: {EXCLUSIVE}) -> U32", "{ let field = &mut value.counter; *field }",
             "ambiguous inherited field counter: qualify z_left.base.counter or a_right.base.counter"),
            ("unknown_field", f"(value: {SHARED}) -> U16", "{ value.missing_port }",
             "unknown exact record field missing_port"),
            ("shared_write", f"(value: {SHARED}, next: U16) -> Unit", "{ value.right_tag = next; }",
             "exact field assignment requires an exclusive record and scalar field"),
            ("return_parent", f"(value: {OWNED}) -> Structure<{PACKAGE}.Base>", "{ value.z_left.base }",
             "a parent subobject cannot be used as an independent record value"),
            ("bind_parent", f"(value: {SHARED}) -> U16", "{ let parent = value.a_right; parent.base.port }",
             "a parent subobject cannot be used as an independent record value"),
            ("shared_parent_loan_write", f"(value: {EXCLUSIVE}, next: U32) -> Unit",
             "{ let loan = &value.a_right.base; loan.counter = next; }",
             "exact field assignment requires an exclusive record and scalar field"),
            ("overlapping_parent_loans", f"(value: {EXCLUSIVE}, next: U32) -> U32",
             "{ let left = &mut value.z_left.base; let other = &mut value.z_left.base; "
             "left.counter = next; other.counter }",
             "more than once at a time"),
            ("escape_parent_loan", f"(value: {SHARED}) -> Structure<{PACKAGE}.Base>",
             "{ let loan = &value.a_right.base; loan }",
             "a parent subobject cannot be used as an independent record value"),
            ("overlapping_transitive_parent_loans", f"(value: {WRAPPED_EXCLUSIVE}, next: U32) -> U32",
             "{ let common = &mut value.diamond; let left = &mut common.z_left; "
             "let nested = &mut common.z_left.base; left.base.counter = next; nested.counter }",
             "more than once at a time"),
            ("escape_transitive_parent_loan", f"(value: {WRAPPED_EXCLUSIVE}) -> Structure<{PACKAGE}.Base>",
             "{ let common = &mut value.diamond; let right = &mut common.a_right; "
             "let nested = &mut right.base; nested }",
             "a parent subobject cannot be used as an independent record value"),
            ("implicit_upcast", f"(value: {OWNED}) -> Structure<{PACKAGE}.Left>", "{ value }",
             "exact field value has a different type from its use"),
            ("borrow_fixed", f"(value: {SHARED}) -> U16",
             "{ let field = &value.a_right.base.port; *field }", "require host byte order"),
            ("borrow_inherited_fixed", f"(value: {SHARED}) -> U16",
             "{ let field = &value.z_left.port; *field }", "require host byte order"),
        ):
            refused = client.call("apply_change_set", apply_request(workspace_id, authored["revision"], name, [
                *exported(name, signature, body, ids["plain"], owner=PACKAGE, c_symbol=False),
            ]), succeeds=False)
            assert diagnostic in refused["message"], refused
        refused = client.call("apply_change_set", apply_request(workspace_id, authored["revision"], "redefined", [
            {"op": "put_structure", "id": "redefined", "name": f"{PACKAGE}.Redefined",
             "parents": [{"name": "diamond", "struct_impl_hash": ids["diamond"]}],
             "fields": [{"name": "port", "type": "U16"}], "copy_policy": "copyable"},
        ]), succeeds=False)
        assert "redefines inherited field port" in refused["message"], refused
        refused = client.call("apply_change_set", apply_request(workspace_id, authored["revision"], "wrong-parent-layout", [
            {"op": "put_structure_layout", "id": "wrong", "structure": ids["diamond"], "target_abi_profile": TARGET,
             "fields": [{"name": "z_left", "options": [{"layout_hash": ids["right_layout"]}]},
                        {"name": "a_right", "options": [{"layout_hash": ids["right_layout"]}]}]},
        ]), succeeds=False)
        assert "does not match declaration" in refused["message"], refused
        assert client.call("inspect_workspace", view) == before_refusals
        forwarded_body = '{ call("%s", "%s", value) }' % (ids["read_left_port"], ids["plain"])
        authored = client.call("apply_change_set", apply_request(
            workspace_id, authored["revision"], "forward-shared-parent-read", exported(
                "forward_left_port", f"(value: {SHARED}) -> U16", forwarded_body, ids["plain"], owner=PACKAGE,
            ),
        ))
        before_wrong_layout = client.call("inspect_workspace", view)
        shared_left = '{"borrow":"shared","type":"Structure<' + PACKAGE + '.Left>"}'
        refused = client.call("apply_change_set", apply_request(
            workspace_id, authored["revision"], "forward-wrong-layout", exported(
                "forward_wrong_layout", f"(value: {shared_left}) -> U16", forwarded_body, ids["plain"],
                owner=PACKAGE, c_symbol=False,
            ),
        ), succeeds=False)
        assert "exact field value has a different type from its use" in refused["message"], refused
        assert client.call("inspect_workspace", view) == before_wrong_layout
        verified = client.call("verify_workspace", scope(authored))
        assert verified["report"]["ok"], verified
        committed = client.call("commit_workspace", scope(authored))

    source = root / "exact-parents.c"
    source.write_text(r"""
#include <arpa/inet.h>
#include <assert.h>
#include <string.h>

struct native_base { uint16_t port; uint32_t counter; };
struct native_left { struct native_base base; uint8_t left_tag; };
struct native_right { struct native_base base; uint16_t right_tag; };
struct native_diamond { struct native_left z_left; struct native_right a_right; uint64_t revision; };
struct native_wrapped { struct native_diamond diamond; uint32_t stamp; };

#define RECORD(generated, native) \
    _Static_assert(sizeof(struct generated) == sizeof(struct native), #native " size"); \
    _Static_assert(_Alignof(struct generated) == _Alignof(struct native), #native " alignment")
#define MEMBER(generated, native, field) \
    _Static_assert(offsetof(struct generated, llmlang_field_ ## field) == offsetof(struct native, field), \
                   #native "." #field " offset")
RECORD(BASE, native_base);
RECORD(LEFT, native_left);
RECORD(RIGHT, native_right);
RECORD(DIAMOND, native_diamond);
RECORD(WRAPPED, native_wrapped);
MEMBER(BASE, native_base, port);
MEMBER(BASE, native_base, counter);
MEMBER(LEFT, native_left, base);
MEMBER(LEFT, native_left, left_tag);
MEMBER(RIGHT, native_right, base);
MEMBER(RIGHT, native_right, right_tag);
MEMBER(DIAMOND, native_diamond, z_left);
MEMBER(DIAMOND, native_diamond, a_right);
MEMBER(DIAMOND, native_diamond, revision);
MEMBER(WRAPPED, native_wrapped, diamond);
MEMBER(WRAPPED, native_wrapped, stamp);

int main(void)
{
    struct DIAMOND value = llmlang_c_exact_make_diamond(0x1234, 0xabcd);
    struct native_diamond mirror;
    memcpy(&mirror, &value, sizeof(mirror));
    assert(mirror.z_left.left_tag == 53 && mirror.a_right.right_tag == 51 && mirror.revision == 99);
    assert(ntohs(mirror.z_left.base.port) == 0x1234 && ntohs(mirror.a_right.base.port) == 0xabcd);
    assert(mirror.z_left.base.counter == 17 && mirror.a_right.base.counter == 42);

    mirror.a_right.base.port = htons(0xdcba);
    memcpy(&value, &mirror, sizeof(value));
    assert(llmlang_c_exact_read_left_port(&value) == 0x1234);
    assert(llmlang_c_exact_read_left_short(&value) == 0x1234);
    const struct DIAMOND forwarded = llmlang_c_exact_make_diamond(59, 0);
    assert(llmlang_c_exact_forward_left_port(&forwarded) == 59);
    assert(llmlang_c_exact_read_left_tag(&value) == 53);
    assert(llmlang_c_exact_read_right_port(&value) == 0xdcba);
    assert(llmlang_c_exact_read_parent_loan(&value) == 0xdcba);
    const struct BASE copy = llmlang_c_exact_construct_independent_base(&value);
    assert(ntohs(copy.llmlang_field_port) == 0x1234 && copy.llmlang_field_counter == 17);

    unsigned char expected[sizeof(value)];
    memcpy(expected, &value, sizeof(expected));
    const size_t port_offset = offsetof(struct native_diamond, z_left)
        + offsetof(struct native_left, base) + offsetof(struct native_base, port);
    const uint16_t wire_port = htons(0x2468);
    memcpy(expected + port_offset, &wire_port, sizeof(wire_port));
    llmlang_c_exact_write_left_port(&value, 0x2468);
    assert(memcmp(expected, &value, sizeof(value)) == 0);
    const size_t counter_offset = offsetof(struct native_diamond, a_right)
        + offsetof(struct native_right, base) + offsetof(struct native_base, counter);
    const uint32_t next_counter = UINT32_C(0xfedcba98);
    memcpy(expected + counter_offset, &next_counter, sizeof(next_counter));
    assert(llmlang_c_exact_write_right_counter(&value, next_counter) == 42);
    assert(memcmp(expected, &value, sizeof(value)) == 0);
    const size_t tag_offset = offsetof(struct native_diamond, a_right) + offsetof(struct native_right, right_tag);
    const uint16_t next_tag = 257;
    memcpy(expected + tag_offset, &next_tag, sizeof(next_tag));
    assert(llmlang_c_exact_replace_right_tag(&value, next_tag) == 51);
    assert(memcmp(expected, &value, sizeof(value)) == 0);
    const size_t left_counter_offset = offsetof(struct native_diamond, z_left)
        + offsetof(struct native_left, base) + offsetof(struct native_base, counter);
    const uint32_t sibling_counter = UINT32_C(0x76543210);
    memcpy(expected + left_counter_offset, &sibling_counter, sizeof(sibling_counter));
    memcpy(expected + counter_offset, &sibling_counter, sizeof(sibling_counter));
    assert(llmlang_c_exact_write_sibling_parent_loans(&value, sibling_counter) == next_counter);
    assert(memcmp(expected, &value, sizeof(value)) == 0);

    struct WRAPPED wrapped;
    memset(&wrapped, 0, sizeof(wrapped));
    memcpy(&wrapped.llmlang_field_diamond, &value, sizeof(value));
    wrapped.llmlang_field_stamp = UINT32_C(0xf0e1d2c3);
    unsigned char wrapped_expected[sizeof(wrapped)];
    memcpy(wrapped_expected, &wrapped, sizeof(wrapped_expected));
    const size_t diamond_offset = offsetof(struct native_wrapped, diamond);
    const uint32_t new_left = UINT32_C(0x7654fedc);
    const uint32_t new_right = UINT32_C(0x123489ab);
    memcpy(wrapped_expected + diamond_offset + left_counter_offset, &new_left, sizeof(new_left));
    memcpy(wrapped_expected + diamond_offset + counter_offset, &new_right, sizeof(new_right));
    assert(llmlang_c_exact_write_transitive_parent_loans(&wrapped, new_left, new_right) == sibling_counter);
    assert(memcmp(wrapped_expected, &wrapped, sizeof(wrapped)) == 0);
}
""", encoding="utf-8")
    with server(executable, root / "exact-parents-fresh") as client:
        imported = client.call("import_package", {"path": committed["package_path"]})
        snapshot = imported["snapshot_id"]
        assert snapshot == committed["snapshot_id"], imported
        uri = f"llmlang://snapshot/{snapshot}/object/structure_layouts"
        for key, selections in (
            ("wrapped", {"diamond": "diamond"}),
            ("diamond", {"z_left": "left", "a_right": "right"}),
            ("left", {"base": "base"}),
            ("right", {"base": "base"}),
        ):
            node = read_object(client, f'{uri}/{ids[f"{key}_layout"]}')
            fields = node["row"]["layout_descriptor"]["fields"]
            assert {alias: fields[alias]["layout_hash"] for alias in selections} == {
                alias: ids[f"{parent}_layout"] for alias, parent in selections.items()
            }, node
        tags = [f'-D{name.upper()}=llmlang_record_{ids[f"{name}_type"]}'
                for name in ("base", "left", "right", "diamond", "wrapped")]
        for optimize in (False, True):
            level = 3 if optimize else 0
            built = client.call("build_package", {"snapshot_id": snapshot, "target": "linux-x86_64",
                                                  "artifact_kind": "c_shared", "optimize": optimize})
            binary = root / f"exact-parents-O{level}"
            with step("compiler", f"independent exact parent C O{level}"):
                subprocess.run(["cc", "-std=c17", "-Wall", "-Wextra", "-Werror", f"-O{level}",
                                "-include", built["header"], *tags, source, built["artifact"], "-o", binary],
                               check=True, timeout=30)
            with step("process", f"independent exact parent C O{level}"):
                subprocess.run([binary], check=True, timeout=10)
