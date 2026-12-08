"""Verify exact aggregate calls when the C compiler uses a different default ABI."""

import subprocess

from exact_layout_target import EDITION, TARGET, exported
from mcp_e2e import apply_request, local, scope, server
from run_timing import step


PACKAGE = "exact_sysv"


def record(identifier, name, fields, nested=None):
    layout_id = identifier + "_layout"
    type_id = identifier + "_type"
    return [
        {"op": "put_structure", "id": identifier, "name": f"{PACKAGE}.{name}", "parents": [],
         "fields": fields, "copy_policy": "copyable"},
        {"op": "put_structure_layout", "id": layout_id, "structure": local(identifier),
         "target_abi_profile": TARGET, "fields": nested or []},
        {"op": "put_structure_type", "id": type_id, "layout": local(layout_id)},
        {"op": "bind_structure_type", "name": f"{PACKAGE}.{name}", "target_abi_profile": TARGET,
         "chosen_type": local(type_id), "expected_type": None},
    ]


def check_exact_c_abi(executable, root):
    plain = local("plain")
    shared = '{"borrow":"shared","type":"Structure<exact_sysv.Packet>"}'
    exclusive = '{"borrow":"exclusive","type":"Structure<exact_sysv.Packet>"}'
    with server(executable, root / "exact-sysv-author") as client:
        workspace = client.call("create_package", {"name": PACKAGE, "language_version": EDITION})
        authored = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "sysv", [
            {"op": "set_version", "version": "1", "expected_version": None},
            {"op": "put_contract", "id": "plain", "rules": []},
            *record("pair", "Pair", [{"name": "first", "type": "U32"}, {"name": "second", "type": "U32"},
                                     {"name": "third", "type": "U64"}]),
            *record("packet", "Packet", [{"name": "pair", "type": {"struct_impl_hash": local("pair")}},
                                         {"name": "marker", "type": "U64"}, {"name": "cookie", "type": "U64"}], [
                {"name": "pair", "options": [{"layout_hash": local("pair_layout")}]}]),
            *exported("swap_pair", "(input: Structure<exact_sysv.Pair>, third: U64) -> Structure<exact_sysv.Pair>",
                      """{ record::exact_sysv::Pair { first: input.second, second: input.first, third: third } }""",
                      plain, owner=PACKAGE),
            *exported("replace_packet", "(marker: U64, input: Structure<exact_sysv.Packet>, cookie: U64)"
                      " -> Structure<exact_sysv.Packet>",
                      """{ record::exact_sysv::Packet { pair: input.pair, marker: marker, cookie: cookie } }""",
                      plain, owner=PACKAGE),
            *exported("packet_marker", f"(input: {shared}) -> U64", "{ input.marker }", plain, owner=PACKAGE),
            *exported("store_packet", f"(marker: U64, output: {exclusive}, cookie: U64) -> Unit",
                      "{ output.marker = marker; output.cookie = cookie; }", plain, owner=PACKAGE),
        ]))
        ids = authored["identities"]
        verified = client.call("verify_workspace", scope(authored))
        assert verified["report"]["ok"], verified
        committed = client.call("commit_workspace", scope(authored))

    bridge = root / "exact-sysv-bridge.c"
    bridge.write_text(r"""
_Static_assert(sizeof(struct PAIR) == 16, "register aggregate size");
_Static_assert(sizeof(struct PACKET) == 32, "memory aggregate size");

typedef uint64_t (__attribute__((__sysv_abi__)) *read_packet_fn)(const struct PACKET *);
typedef void (__attribute__((__sysv_abi__)) *store_packet_fn)(uint64_t, struct PACKET *, uint64_t);
_Static_assert(__builtin_types_compatible_p(__typeof__(&llmlang_c_exact_packet_marker), read_packet_fn),
               "shared borrow must use a const pointer and the System V ABI");
_Static_assert(__builtin_types_compatible_p(__typeof__(&llmlang_c_exact_store_packet), store_packet_fn),
               "exclusive borrow must use a writable pointer and the System V ABI");

__attribute__((__sysv_abi__)) int check_exact_abi(void)
{
    struct PAIR input = { 11, 22, 33 };
    struct PAIR pair = llmlang_c_exact_swap_pair(input, 44);
    struct PACKET packet = { pair, 55, 66 };
    struct PACKET result = llmlang_c_exact_replace_packet(77, packet, 88);
    if (result.llmlang_field_pair.llmlang_field_first != 22
        || result.llmlang_field_pair.llmlang_field_second != 11
        || result.llmlang_field_pair.llmlang_field_third != 44
        || result.llmlang_field_marker != 77
        || result.llmlang_field_cookie != 88)
        return 1;

    const struct PACKET snapshot = packet;
    if (llmlang_c_exact_packet_marker(&snapshot) != 55)
        return 2;

    llmlang_c_exact_store_packet(99, &packet, 111);
    if (llmlang_c_exact_packet_marker(&packet) != 99
        || packet.llmlang_field_marker != 99
        || packet.llmlang_field_cookie != 111
        || packet.llmlang_field_pair.llmlang_field_first != 22
        || packet.llmlang_field_pair.llmlang_field_second != 11
        || packet.llmlang_field_pair.llmlang_field_third != 44)
        return 3;
    return 0;
}
""", encoding="utf-8")
    main = root / "exact-sysv-main.c"
    main.write_text("extern int check_exact_abi(void);\nint main(void) { return check_exact_abi(); }\n", encoding="utf-8")
    with server(executable, root / "exact-sysv-fresh") as client:
        imported = client.call("import_package", {"path": committed["package_path"]})
        assert imported["snapshot_id"] == committed["snapshot_id"], imported
        for optimize in (False, True):
            level = 3 if optimize else 0
            build = client.call("build_package", {"snapshot_id": imported["snapshot_id"], "target": "linux-x86_64",
                                                  "artifact_kind": "c_shared", "optimize": optimize})
            adapter = root / f"exact-sysv-bridge-O{level}.o"
            binary = root / f"exact-sysv-O{level}"
            with step("compiler", f"independent exact System V C bridge O{level}"):
                subprocess.run(["gcc", "-std=c17", "-Wall", "-Wextra", "-Werror", f"-O{level}", "-mabi=ms",
                                "-include", build["header"], f'-DPAIR=llmlang_record_{ids["pair_type"]}',
                                f'-DPACKET=llmlang_record_{ids["packet_type"]}',
                                "-c", bridge, "-o", adapter], check=True, timeout=30)
                subprocess.run(["cc", f"-O{level}", main, adapter, build["artifact"], "-o", binary],
                               check=True, timeout=30)
            with step("process", f"independent exact System V C bridge O{level}"):
                subprocess.run([binary], check=True, timeout=10)
        with step("compiler", "reject a non-LP64 target for the exact C header"):
            rejected = subprocess.run(["cc", "-U__LP64__", "-fsyntax-only", "-include", build["header"], "-x", "c", "-"],
                                      input="", capture_output=True, text=True, timeout=30)
        assert rejected.returncode != 0 and "require the Linux x86-64 System V LP64 target" in rejected.stderr, rejected
