"""Check nullable raw C pointers and the unsafe boundary through MCP."""

from pathlib import Path
import subprocess

from c_import_target import EDITION, PLAIN, VERSION, binding, declaration, file_digest, make_archive
from mcp_e2e import apply_request, local, scope, server


def function(name, signature, body):
    return {"op": "put_function", "id": name, "signature": signature,
            "canonical_body": body, "provided_contract": local("plain")}


def check_c_pointers(executable, root, python):
    archive = make_archive(root, "independent_pointers", """
#include <stdint.h>
int32_t get_slot(const int32_t *p) { return p == 0 ? -1 : *p; }
int32_t *next_slot(int32_t *p) { return p == 0 ? 0 : p + 1; }
""")
    with server(executable, root / "c-pointer-author", python) as client:
        package = "pointer_abi"
        workspace = client.call("create_package", {"name": package, "language_version": EDITION})
        provider = []
        for name, signature in (
            ("get_slot", "(p: CConstPtr<I32>) -> I32"),
            ("next_slot", "(p: CMutPtr<I32>) -> CMutPtr<I32>"),
        ):
            foreign = declaration(name, name, archive)
            foreign["signature"] = signature
            foreign["c_import"].pop("signature")
            provider.extend([foreign, *binding(name, target=True)])
        for label, signature, body, diagnostic in (
            ("import", "(p: CConstPtr<I32>) -> I32", "{ pointer_abi::get_slot(p) }",
             "calls to unsafe functions require an unsafe block"),
            ("offset", "(p: CConstPtr<I32>) -> CConstPtr<I32>", "{ c_offset(p, 1i64) }",
             "C pointer offset requires an unsafe block"),
            ("nested", "(p: CConstPtr<CMutPtr<U8>>) -> I32", "{ 0i32 }", "unsupported C pointer type"),
            ("async", "async (p: CConstPtr<I32>) -> I32", "{ 0i32 }", "C pointer signatures require a synchronous function"),
            ("suspend", "async () -> I32", "{ unsafe { 0i32 } }", "unsafe blocks require a synchronous"),
        ):
            rejected = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, label, [
                VERSION, PLAIN, *provider, function("invalid", signature, body),
            ]), succeeds=False)
            assert diagnostic in rejected["message"], rejected
        edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "pointer-abi", [
            VERSION, PLAIN, *provider,
            function("fill", "(p: CMutPtr<I32>, value: I32) -> CMutPtr<I32>", """{
                if c_is_null(p) { return c_null_mut(); }
                unsafe {
                    let next = pointer_abi::next_slot(p);
                    let input = pointer_abi::get_slot(p as CConstPtr<I32>);
                    *next = input + value;
                    next
                }
            }"""), *binding("fill", exported=True),
            function("read_at", "(p: CConstPtr<I32>, address: I64) -> I32", """{
                if c_is_null(p) { return -1i32; }
                unsafe { *c_offset(p, address) }
            }"""), *binding("read_at", exported=True),
            function("null_byte", "() -> CConstPtr<U8>", "{ c_null() }"),
            *binding("null_byte", exported=True),
            function("read_stack", "() -> I32", """{
                let mut value = 17i32;
                let p = &mut value as CMutPtr<I32>;
                unsafe {
                    *p = 22i32;
                    pointer_abi::get_slot(p as CConstPtr<I32>)
                }
            }"""), *binding("read_stack", exported=True),
        ]))
        report = client.call("verify_workspace", scope(edited))["report"]["report"]
        assert {row["primitive"] for row in report["primitive_boundaries"]} == {"c_import", "unsafe_source"}
        assert all(row["status"] == "ASSUMED" for row in report["primitive_boundaries"])
        indirect = client.call("apply_change_set", apply_request(workspace["workspace_id"], edited["revision"],
                               "unsafe-through-wrapper", [
            {**function("invalid", "() -> I32", "{ pointer_abi::read_stack() }"),
             "provided_contract": edited["identities"]["plain"]},
        ]), succeeds=False)
        assert "calls to unsafe functions require an unsafe block" in indirect["message"], indirect
        main = client.call("commit_workspace", scope(edited))
        check_invalid_dereferences(client)
    path = Path(main["package_path"])
    before = {item.name: item.read_bytes() for item in path.iterdir() if item.is_file()}
    with server(executable, root / "c-pointer-fresh", python) as fresh:
        loaded = fresh.call("import_package", {"path": str(path)})
        assert loaded["snapshot_id"] == main["snapshot_id"]
        for optimize in (False, True):
            output = fresh.call("build_package", {
                "snapshot_id": loaded["snapshot_id"], "target": "linux-x86_64", "artifact_kind": "c_shared",
                "optimize": optimize, "native_archives": {file_digest(archive): str(archive)},
            })
            check_pointer_artifact(root, output)
    assert before == {item.name: item.read_bytes() for item in path.iterdir() if item.is_file()}


def check_invalid_dereferences(client):
    for name, signature, body, message in (
        ("unscoped_deref", "(p: CConstPtr<I32>) -> I32", "{ *p }", "dereference of raw pointer"),
        ("write_to_const", "(p: CConstPtr<I32>) -> I32", "{ unsafe { *p = 7i32; } 0i32 }",
         "cannot assign to"),
    ):
        workspace = client.call("create_package", {"name": name, "language_version": EDITION})
        edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, name, [
            VERSION, PLAIN, function("test", signature, body), *binding("test"),
        ]))
        committed = client.call("commit_workspace", scope(edited))
        error = client.call("build_package", {
            "snapshot_id": committed["snapshot_id"], "target": "linux-x86_64",
        }, succeeds=False)
        assert error["code"] == "BuildFailed" and message in error["message"], error


def check_pointer_artifact(root, output):
    header = Path(output["header"])
    library = Path(output["artifact"])
    text = header.read_text()
    assert "sizeof(void *) == 8" in text and "_Alignof(void *) == 8" in text
    source = root / "pointer_consumer.c"
    source.write_text(f"""
#include "{header.name}"
#include <assert.h>

int main(void) {{
    int32_t *(*fill)(int32_t *, int32_t) = llmlang_c_fill;
    int32_t (*read_at)(const int32_t *, int64_t) = llmlang_c_read_at;
    const uint8_t *(*null_byte)(void) = llmlang_c_null_byte;
    int32_t cells[2];
    cells[0] = 14;
    assert(fill(cells, -3) == &cells[1]);
    assert(cells[0] == 14 && cells[1] == 11);
    assert(read_at(cells, INT64_C(1)) == 11);
    assert(read_at(cells + 1, INT64_C(-1)) == 14);
    assert(fill(NULL, 10) == NULL);
    assert(read_at(NULL, INT64_C(0)) == -1);
    assert(null_byte() == NULL);
    assert(llmlang_c_read_stack() == 22);
}}
""")
    binary = root / "pointer_consumer"
    subprocess.run(["cc", "-std=c17", "-Wall", "-Wextra", "-Werror", "-I", header.parent,
                    source, library, "-o", binary], check=True, timeout=30)
    subprocess.run([binary], check=True, timeout=10)
