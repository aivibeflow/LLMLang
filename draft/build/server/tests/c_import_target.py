"""Exercise a pinned C archive through both directions of the hosted C ABI."""

import hashlib
from pathlib import Path
import re
import subprocess

from mcp_e2e import apply_request, local, scope, server


EDITION = "2.5.8.1.1"
ABI = "linux-x86_64-sysv"
VERSION = {"op": "set_version", "version": "1", "expected_version": None}
PLAIN = {"op": "put_contract", "id": "plain", "rules": []}


def file_digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def make_archive(root, name, source, *flags):
    c_source = root / f"{name}.c"
    c_source.write_text(source)
    obj = root / f"{name}.o"
    archive = root / f"lib{name}.a"
    subprocess.run(["cc", "-std=c17", "-Wall", "-Wextra", "-Werror", "-fPIC",
                    *flags, "-c", c_source, "-o", obj], check=True, timeout=30)
    subprocess.run(["ar", "rcs", archive, obj], check=True, timeout=10)
    return archive


def binding(name, *, target=False, exported=False):
    interface = {"op": "put_interface", "id": f"{name}_api", "name": name,
                 "public_contract": local("plain")}
    bind = {"op": "bind", "interface": local(f"{name}_api"), "implementation": local(name),
            "expected_implementation": None}
    if target:
        bind.update(arch="x86_64", os="linux")
    operations = [interface, bind]
    if exported:
        operations.append({"op": "put_export", "interface": local(f"{name}_api"),
                           "declaration": {"abi": ABI, "symbol": f"llmlang_c_{name}"}})
    return operations


def declaration(name, symbol, archive):
    return {"op": "put_function", "id": name, "signature": "(value: I32) -> I32",
            "provided_contract": local("plain"), "arch": "x86_64", "os": "linux",
            "c_import": {"abi": ABI, "linkage": "static_archive", "symbol": symbol,
                         "archive_sha256": file_digest(archive),
                         "signature": {"parameters": ["int"], "result": "int"}}}


def check_c_imports(executable, root, python):
    root = Path(root)
    provider = make_archive(root, "independent_provider", """
extern int llmlang_c_feedback(int);
int transform(int value) { return llmlang_c_feedback(value) + 1; }
""")
    alternate = make_archive(root, "alternate_provider", "int transform(int x) { return x + 100; }\n")
    unrelated = make_archive(root, "unrelated_provider", "int different(int x) { return x; }\n")
    foreign_target = make_archive(root, "other_target", "int transform(int x) { return x; }\n", "-m32")
    state = root / "c-import-author"
    with server(executable, state, python) as client:
        workspace = client.call("create_package", {"name": "c_provider", "language_version": EDITION})
        provider_id = workspace["workspace_id"]
        imported = declaration("transform", "transform", provider)
        pointer = declaration("pointer", "transform", provider)
        pointer["signature"] = "(value: ConstPtr<U8>) -> I32"
        pointer["c_import"].pop("signature")
        for label, change, diagnostic in (
            ("async", {**imported, "signature": "async " + imported["signature"]}, "ordinary concrete synchronous"),
            ("movable", {**imported, "signature": imported["signature"] + " effects(suspends, movable)"},
             "ordinary concrete synchronous"),
            ("alias", {**imported, "signature": "(value: U64) -> I32"}, "C type int requires LLMLang I32"),
            ("scope", {**imported, "arch": ""}, "exact function target"),
            ("body", {**imported, "canonical_body": "{ 1i32 }"}, "cannot also have a source body"),
            ("pointer", pointer, "unsupported C import type"),
        ):
            error = client.call("apply_change_set", apply_request(provider_id, 0, label,
                                [VERSION, PLAIN, change]), succeeds=False)
            assert diagnostic in error["message"], error
        definitions = [
            imported, *binding("transform", target=True),
            declaration("alternate", "transform", alternate), *binding("alternate", target=True),
            declaration("missing", "transform", unrelated), *binding("missing", target=True),
            declaration("other_target", "transform", foreign_target), *binding("other_target", target=True),
        ]
        authored = client.call("apply_change_set", apply_request(provider_id, 0, "provider", [
            VERSION, PLAIN, *definitions,
        ]))
        dependency = client.call("commit_workspace", scope(authored))
        movable = client.call("create_package", {"name": "c_movable_consumer", "language_version": EDITION})
        rejected = client.call("apply_change_set", apply_request(movable["workspace_id"], 0, "movable-foreign", [
            VERSION, PLAIN,
            {"op": "pin_dependency", "name": "c_provider", "version": dependency["version"], "expected_version": None},
            {"op": "put_function", "id": "movable_foreign",
             "signature": "(value: I32) -> I32 effects(suspends, movable)",
             "canonical_body": "{ c_provider::transform(value) }", "provided_contract": local("plain")},
        ]), succeeds=False)
        assert "movable fiber requires an explicitly movable direct provider" in rejected["message"], rejected
        consumer = author_consumer(client, dependency, "transform", also="alternate")
        missing_symbol = author_consumer(client, dependency, "missing")
        wrong_target = author_consumer(client, dependency, "other_target")

    packages = [Path(snapshot["package_path"]) for snapshot in (dependency, consumer, missing_symbol, wrong_target)]
    original = [{p.name: p.read_bytes() for p in path.iterdir() if p.is_file()} for path in packages]
    with server(executable, root / "c-import-fresh", python) as fresh:
        for path, snapshot in zip(packages, (dependency, consumer, missing_symbol, wrong_target)):
            imported = fresh.call("import_package", {"path": str(path)})
            assert imported["snapshot_id"] == snapshot["snapshot_id"]
        args = {"snapshot_id": consumer["snapshot_id"], "target": "linux-x86_64", "artifact_kind": "c_shared"}
        verify_failed_build(fresh, args, {}, "missing C import archive")
        supplied = {file_digest(provider): str(provider), file_digest(alternate): str(alternate)}
        verify_failed_build(fresh, args, {**supplied, file_digest(provider): str(unrelated)}, "SHA-256 mismatch")
        verify_failed_build(fresh, {**args, "snapshot_id": missing_symbol["snapshot_id"]},
                            {file_digest(unrelated): str(unrelated)}, "must define function symbol transform exactly once")
        verify_failed_build(fresh, {**args, "snapshot_id": wrong_target["snapshot_id"]},
                            {file_digest(foreign_target): str(foreign_target)}, "requires x86-64 ELF relocatable")
        for optimize in (False, True):
            output = fresh.call("build_package", {**args, "optimize": optimize,
                                "native_archives": supplied})
            assert {item["archive_sha256"] for item in output["native_imports"].values()} == set(supplied)
            assert all(item["symbol"] == "transform" for item in output["native_imports"].values())
            check_artifact(root, output)
    assert original == [{p.name: p.read_bytes() for p in path.iterdir() if p.is_file()} for path in packages]
    with server(executable, root / "c-import-system", python) as client:
        check_system_archive(client)
        check_aggregate_imports(client, root)


def author_consumer(client, dependency, name, *, also=None):
    workspace = client.call("create_package", {"name": f"c_consumer_{name}", "language_version": EDITION})
    expression = f"c_provider::{name}(value)"
    if also:
        expression += f" + c_provider::{also}(value)"
    source = {"op": "put_function", "id": "reenter", "signature": "(value: I32) -> I32",
              "canonical_body": f"{{ {expression} }}", "provided_contract": local("plain")}
    operations = [VERSION, PLAIN,
                  {"op": "pin_dependency", "name": "c_provider", "version": dependency["version"],
                   "expected_version": None}]
    denied = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "async-import", [
        *operations, {**source, "signature": "async " + source["signature"]},
    ]), succeeds=False)
    assert "requires a synchronous C import caller" in denied["message"], denied
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "consumer", [
        *operations, source, *binding("reenter", exported=True),
        {"op": "put_function", "id": "feedback", "signature": "(value: I32) -> I32",
         "canonical_body": "{ return value + 4i32; }", "provided_contract": local("plain")},
        *binding("feedback", exported=True),
    ]))
    report = client.call("verify_workspace", scope(edited))["report"]["report"]
    boundaries = [row for row in report["primitive_boundaries"] if row["primitive"] == "c_import"]
    assert len(boundaries) == (2 if also else 1), boundaries
    assert all(row["status"] == "ASSUMED" for row in boundaries), boundaries
    assert all(row["primitive_contract"]["declaration"]["symbol"] == "transform" for row in boundaries)
    return client.call("commit_workspace", scope(edited))


def verify_failed_build(client, args, archives, diagnostic):
    error = client.call("build_package", {**args, "native_archives": archives}, succeeds=False)
    assert error["code"] == "BuildFailed" and diagnostic in error["message"], error


def check_artifact(root, output):
    header = Path(output["header"])
    library = Path(output["artifact"])
    symbols = subprocess.check_output(["readelf", "--dyn-syms", "--wide", library], text=True)
    assert set(re.findall(r"\bllmlang_c_\w+", symbols)) == {"llmlang_c_feedback", "llmlang_c_reenter"}
    assert "transform" not in symbols
    all_symbols = subprocess.check_output(["readelf", "--syms", "--wide", library], text=True)
    assert len(set(re.findall(r"llmlang_import_[0-9a-f]{64}_transform", all_symbols))) == 2
    dynamic = subprocess.check_output(["readelf", "--dynamic", "--wide", library], text=True)
    assert "(NEEDED)" in dynamic and "independent_provider" not in dynamic and "TEXTREL" not in dynamic
    consumer = root / "import_consumer.c"
    consumer.write_text(f"""
#include "{header.name}"
#include <assert.h>

int main(void) {{
    assert(llmlang_c_feedback(10) == 14);
    assert(llmlang_c_reenter(10) == 125);
    assert(llmlang_c_reenter(-30) == 45);
}}
""")
    binary = root / "import_consumer"
    subprocess.run(["cc", "-std=c17", "-Wall", "-Wextra", "-Werror", "-I", header.parent,
                    consumer, library, "-o", binary], check=True, timeout=30)
    subprocess.run([binary], check=True, timeout=10)


def check_system_archive(client):
    libc = Path(subprocess.check_output(["cc", "-print-file-name=libc.a"], text=True).strip())
    workspace = client.call("create_package", {"name": "c_host_archive", "language_version": EDITION})
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "system", [
        VERSION, PLAIN, declaration("absolute", "abs", libc), *binding("absolute", target=True),
        {"op": "put_function", "id": "main", "signature": "() -> ExitStatus",
         "canonical_body": "{ c_host_archive::absolute(-23i32) }", "provided_contract": local("plain")},
        *binding("main"),
    ]))
    committed = client.call("commit_workspace", scope(edited))
    result = client.call("build_package", {
        "snapshot_id": committed["snapshot_id"], "target": "linux-x86_64",
        "native_archives": {file_digest(libc): str(libc)},
    })
    program = subprocess.run([result["artifact"]], timeout=10)
    assert program.returncode == 23, (program.returncode, result)
    assert list(result["native_imports"].values())[0]["symbol"] == "abs"


def check_aggregate_imports(client, root):
    archive = make_archive(root, "independent_aggregates", """
#include <stddef.h>
#include <stdint.h>

typedef struct { double weight; int64_t count; } Mixed;
typedef struct { Mixed pair; uint8_t tag; } Packet;
_Static_assert(sizeof(Mixed) == 16 && offsetof(Mixed, count) == 8, "mixed layout");
_Static_assert(sizeof(Packet) == 24 && offsetof(Packet, tag) == 16, "packet layout");

Mixed update_mixed(Mixed input) {
    input.weight *= 2.0;
    input.count += 10;
    return input;
}

Packet update_packet(Packet input) {
    input.pair = update_mixed(input.pair);
    input.tag = 123;
    return input;
}
""")
    package = "c_import_records"
    workspace = client.call("create_package", {"name": package, "language_version": EDITION})

    def record(local_id, name, fields, policy="copyable"):
        name = f"{package}.{name}"
        return [
            {"op": "put_structure", "id": local_id, "name": name, "fields": fields, "parents": [],
             "copy_policy": policy},
            {"op": "bind_structure", "name": name, "structure": local(local_id), "expected_structure": None},
        ]

    def import_record(name, type_name):
        kind = f"Structure<{package}.{type_name}>"
        signature = f"(value: {kind}) -> {kind}"
        foreign = declaration(name, name, archive)
        foreign["signature"] = signature
        foreign["c_import"].pop("signature")
        return foreign

    denied = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "affine-record", [
        VERSION, PLAIN, *record("mixed", "Mixed", [{"name": "count", "type": "I64"}], policy="forbidden"),
        import_record("update_mixed", "Mixed"),
    ]), succeeds=False)
    assert "requires copy policy copyable" in denied["message"], denied

    operations = [VERSION, PLAIN, *record("mixed", "Mixed", [
        {"name": "weight", "type": "F64"}, {"name": "count", "type": "I64"},
    ]), *record("packet", "Packet", [
        {"name": "pair", "type": {"struct_impl_hash": local("mixed")}}, {"name": "tag", "type": "U8"},
    ])]
    for name in ("mixed", "packet"):
        foreign = import_record(f"update_{name}", name.capitalize())
        exported = f"around_{name}"
        operations.extend([
            foreign, *binding(foreign["id"], target=True),
            {"op": "put_function", "id": exported, "signature": foreign["signature"],
             "canonical_body": f"{{ {package}::{foreign['id']}(value) }}", "provided_contract": local("plain")},
            *binding(exported, exported=True),
        ])
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "aggregate-import", operations))
    committed = client.call("commit_workspace", scope(edited))
    shapes = edited["identities"]
    for optimize in (False, True):
        output = client.call("build_package", {
            "snapshot_id": committed["snapshot_id"], "target": "linux-x86_64", "artifact_kind": "c_shared",
            "optimize": optimize, "native_archives": {file_digest(archive): str(archive)},
        })
        library = Path(output["artifact"])
        header = Path(output["header"])
        consumer = root / "c_aggregate_import_consumer.c"
        consumer.write_text(f"""
#include "{header.name}"
#include <assert.h>

typedef struct llmlang_record_{shapes['mixed']} Mixed;
typedef struct llmlang_record_{shapes['packet']} Packet;
int main(void) {{
    Mixed input = {{ .llmlang_field_weight = 2.25, .llmlang_field_count = -7 }};
    Mixed changed = llmlang_c_around_mixed(input);
    assert(changed.llmlang_field_weight == 4.5 && changed.llmlang_field_count == 3);
    Packet packet = {{ .llmlang_field_pair = input, .llmlang_field_tag = 11 }};
    Packet result = llmlang_c_around_packet(packet);
    assert(result.llmlang_field_pair.llmlang_field_weight == 4.5);
    assert(result.llmlang_field_pair.llmlang_field_count == 3 && result.llmlang_field_tag == 123);
}}
""")
        binary = root / "c_aggregate_import_consumer"
        subprocess.run(["cc", "-std=c17", "-Wall", "-Wextra", "-Werror", "-I", header.parent,
                        consumer, library, "-o", binary], check=True, timeout=30)
        subprocess.run([binary], check=True, timeout=10)
