"""Invoke synchronous C function pointers in independently compiled artifacts."""

from pathlib import Path
import subprocess

from c_import_target import EDITION, PLAIN, VERSION, binding, declaration, file_digest, make_archive
from c_pointer_target import function
from mcp_e2e import apply_request, local, scope, server


TRANSFORM = "CFunction<I32,I32,I32>"
FEEDBACK = "(left: I32, right: I32) -> I32"


def check_c_callbacks(executable, root):
    archive = make_archive(root, "independent_callbacks", """
#include <stdint.h>
typedef int32_t (*Transform)(int32_t, int32_t);

static int32_t subtract(int32_t left, int32_t right) {
    return left - right;
}

Transform find_transform(int32_t enabled) {
    return enabled ? subtract : 0;
}

int32_t run_transform(Transform callback, int32_t left, int32_t right) {
    return callback ? callback(left, right) + 1 : -2;
}
""")
    # The author and fresh-import blocks share the suite catalog.
    with server(executable, root) as client:
        workspace = client.call("create_package", {"name": "callback_abi", "language_version": EDITION})
        workspace_id = workspace["workspace_id"]
        definitions = [VERSION, PLAIN]
        for name, signature in (
            ("find_transform", f"(enabled: I32) -> {TRANSFORM}"),
            ("run_transform", f"(callback: {TRANSFORM}, left: I32, right: I32) -> I32"),
        ):
            foreign = declaration(name, name, archive)
            foreign["signature"] = signature
            foreign["c_import"].pop("signature")
            definitions.extend([foreign, *binding(name, target=True)])
        for label, signature, body, diagnostic in (
            ("safe", f"(callback: {TRANSFORM}) -> I32", "{ c_invoke(callback, 42i32, 1i32); 0i32 }",
             "C function pointer calls require an unsafe block"),
            ("empty", "() -> I32", "{ unsafe { c_invoke(); } 0i32 }", "c_invoke requires a function pointer"),
            ("prototype", "(callback: CFunction<Unit,I32>) -> I32", "{ 0i32 }",
             "unsupported C function pointer type"),
        ):
            error = client.call("apply_change_set", apply_request(workspace_id, 0, label, [
                *definitions, function("invalid", signature, body),
            ]), succeeds=False)
            assert diagnostic in error["message"], error

        reject_owned_buffer_signatures(client, workspace_id, archive)

        # A C pointer operation keeps the helper on the native source path.
        feedback_body = """{
            let probe: CConstPtr<U8> = c_null();
            if c_is_null(probe) { return left * 2i32 + right; }
            0i32
        }"""
        definitions.extend([
            function("feedback_impl", FEEDBACK, feedback_body),
            *binding("feedback_impl"),
            function("suspending_feedback", f"{FEEDBACK} effects(suspends)", feedback_body),
        ])
        exports = [
            ("feedback", FEEDBACK, "{ return callback_abi::feedback_impl(left, right); }"),
            ("pick", f"(enabled: I32) -> {TRANSFORM}", "{ unsafe { callback_abi::find_transform(enabled) } }"),
            ("relay", f"(callback: {TRANSFORM}, left: I32, right: I32) -> I32",
             "{ unsafe { callback_abi::run_transform(callback, left, right) } }"),
            ("ordered", f"(callback: {TRANSFORM}, state: CMutPtr<I32>) -> I32", """{
                unsafe {
                    match c_invoke(callback,
                        { *state = *state * 10i32 + 1i32; *state },
                        { *state = *state * 10i32 + 2i32; *state }) {
                        Some(result) => result,
                        None => -77i32,
                    }
                }
            }"""),
            ("notify", "(callback: CFunction<Unit>) -> Bool", """{
                match unsafe { c_invoke(callback) } {
                    Some(()) => true,
                    None => false,
                }
            }"""),
            ("buffer_byte", "(p: CConstPtr<U8>) -> U8", """{
                unsafe { *p }
            }"""),
            ("visit_buffer", "(callback: CFunction<CMutPtr<U8>,U64,CMutPtr<U8>>, p: CMutPtr<U8>, count: U64) -> CMutPtr<U8>", """{
                if c_is_null(p) || count == 0u64 { return c_null_mut(); }
                unsafe {
                    match c_invoke(callback, p, count) {
                        Some(result) => {
                            *p = 90u8;
                            result
                        }
                        None => c_null_mut(),
                    }
                }
            }"""),
            ("read_via", "(callback: CFunction<CConstPtr<I32>,I32>, p: CConstPtr<I32>) -> I32", """{
                match unsafe { c_invoke(callback, p) } {
                    Some(result) => result,
                    None => -99i32,
                }
            }"""),
        ]
        for name, signature, body in exports:
            definitions.extend([function(name, signature, body), *binding(name, exported=True)])
        updated = client.call("apply_change_set", apply_request(workspace_id, 0, "callbacks", definitions))
        check_suspending_callback_rejected(client, updated)
        verification = client.call("verify_workspace", scope(updated))["report"]["report"]
        assert {row["primitive"] for row in verification["primitive_boundaries"]} == {"c_import", "unsafe_source"}
        snapshot = client.call("commit_workspace", scope(updated))
        check_arity_rejected(client)
        loaded = client.call("import_package", {"path": snapshot["package_path"]})
        assert loaded["snapshot_id"] == snapshot["snapshot_id"]
        for optimize in (False, True):
            output = client.call("build_package", {
                "snapshot_id": snapshot["snapshot_id"], "target": "linux-x86_64", "artifact_kind": "c_shared",
                "optimize": optimize, "native_archives": {file_digest(archive): str(archive)},
            })
            level = 3 if optimize else 0
            run_independent_c(root, output, level)
            check_explicit_sysv_callbacks(root, output, level)


def reject_owned_buffer_signatures(client, workspace_id, archive):
    foreign = declaration("owned_import", "run_transform", archive)
    foreign["signature"] = "(value: Allocation<U8>) -> I32"
    foreign["c_import"].pop("signature")
    error = client.call("apply_change_set", apply_request(
        workspace_id, 0, "owned-import", [VERSION, PLAIN, foreign],
    ), succeeds=False)
    assert "unsupported C import type" in error["message"] and "Allocation<U8>" in error["message"], error

    for name, signature, body in (
        ("owned_parameter", "(value: Allocation<U8>) -> I32", "{ 0i32 }"),
        ("owned_result", "() -> Allocation<U8>", "{ allocation::values(1) }"),
    ):
        error = client.call("apply_change_set", apply_request(workspace_id, 0, name, [
            VERSION, PLAIN, function(name, signature, body), *binding(name, exported=True),
        ]), succeeds=False)
        assert "no supported C export representation" in error["message"], error
        assert "Allocation<U8>" in error["message"], error


def check_suspending_callback_rejected(client, updated):
    ids = updated["identities"]
    exact_effect = {
        **function("feedback_exact", FEEDBACK,
                   f'{{ return call("{ids["suspending_feedback"]}", "{ids["plain"]}", left, right); }}'),
        "provided_contract": ids["plain"],
    }
    for label, operations, diagnostic in (
        ("named-suspension", [
            {"op": "bind", "interface": ids["feedback_impl_api"],
             "implementation": ids["suspending_feedback"],
             "expected_implementation": ids["feedback_impl"]},
        ], "stackful suspension requires a declared suspending caller"),
        ("exact-suspension", [
            exact_effect,
            {"op": "bind", "interface": ids["feedback_impl_api"],
             "implementation": local("feedback_exact"),
             "expected_implementation": ids["feedback_impl"]},
        ], "checked scalar calls require a synchronous function"),
    ):
        error = client.call("apply_change_set", apply_request(
            updated["workspace_id"], updated["revision"], label, operations,
        ), succeeds=False)
        assert diagnostic in error["message"], (label, error)
        current = client.call("inspect_workspace", {"workspace_id": updated["workspace_id"]})
        assert current["revision"] == updated["revision"], current


def check_arity_rejected(client):
    workspace = client.call("create_package", {"name": "callback_wrong_arity", "language_version": EDITION})
    updated = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "arity", [
        VERSION, PLAIN,
        function("wrong", f"(callback: {TRANSFORM}) -> I32",
                 "{ unsafe { c_invoke(callback, 1i32); } 0i32 }"),
        *binding("wrong"),
    ]))
    snapshot = client.call("commit_workspace", scope(updated))
    rejected = client.call("build_package", {
        "snapshot_id": snapshot["snapshot_id"], "target": "linux-x86_64",
    }, succeeds=False)
    assert rejected["code"] == "BuildFailed" and "mismatched types" in rejected["message"], rejected


def run_independent_c(root, output, level):
    header = Path(output["header"])
    library = Path(output["artifact"])
    text = header.read_text()
    assert text.count("*llmlang_c_fn_CFunction_I32_I32_I32_)(") == 1
    assert "LLMLang C function pointer ABI mismatch" in text
    source = root / f"callback_consumer_O{level}.c"
    source.write_text(f"""
#include "{header.name}"
#include "{header.name}"
#include <assert.h>
#include <stdlib.h>
#include <string.h>

typedef int32_t (*Transform)(int32_t, int32_t);
typedef void (*Action)(void);
typedef int32_t (*Reader)(const int32_t *);
typedef uint8_t *(*BufferVisitor)(uint8_t *, uint64_t);

static int calls;
static unsigned buffer_visits;
static void mark(void) {{ ++calls; }}
static int32_t get_value(const int32_t *p) {{ return *p; }}

static uint8_t *visit_payload(uint8_t *p, uint64_t count) {{
    ++buffer_visits;
    assert(count == 3 && llmlang_c_buffer_byte(p) == 'A');
    p[count - 1] = '!';
    return &p[count - 1];
}}

static void check_c_owned_buffer(void) {{
    uint8_t *(*visit)(BufferVisitor, uint8_t *, uint64_t) = llmlang_c_visit_buffer;
    uint8_t *block = malloc(5);
    assert(block != NULL);
    memcpy(block, "xABQy", 5);
    uint8_t *payload = block + 1;

    assert(visit(visit_payload, NULL, 3) == NULL);
    assert(visit(visit_payload, payload, 0) == NULL);
    assert(visit(NULL, payload, 3) == NULL);
    assert(buffer_visits == 0 && memcmp(block, "xABQy", 5) == 0);

    uint8_t *last = visit(visit_payload, payload, 3);
    assert(last == payload + 2 && buffer_visits == 1);
    assert(memcmp(block, "xZB!y", 5) == 0);
    *last = '?';
    assert(memcmp(block, "xZB?y", 5) == 0);
    free(block);
}}

int main(void) {{
    Transform (*pick)(int32_t) = llmlang_c_pick;
    int32_t (*relay)(Transform, int32_t, int32_t) = llmlang_c_relay;
    int32_t (*ordered)(Transform, int32_t *) = llmlang_c_ordered;
    bool (*notify)(Action) = llmlang_c_notify;
    int32_t (*read_via)(Reader, const int32_t *) = llmlang_c_read_via;
    int32_t state = 0;
    Transform transform = pick(1);
    assert(transform && transform(10, 4) == 6);
    assert(pick(0) == NULL);
    assert(ordered(transform, &state) == -11 && state == 12);
    state = 0;
    assert(ordered(NULL, &state) == -77 && state == 12);
    assert(relay(llmlang_c_feedback, 20, 3) == 44);
    assert(relay(NULL, 20, 3) == -2);
    assert(notify(mark) && calls == 1);
    assert(!notify(NULL) && calls == 1);
    assert(read_via(get_value, &state) == 12);
    assert(read_via(NULL, NULL) == -99);
    check_c_owned_buffer();
}}
""")
    binary = root / f"callback_consumer_O{level}"
    subprocess.run(["cc", "-std=c17", "-Wall", "-Wextra", "-Werror", f"-O{level}", "-I", header.parent,
                    source, library, "-o", binary], check=True, timeout=30)
    subprocess.run([binary], check=True, timeout=10)


def check_explicit_sysv_callbacks(root, output, level):
    bridge = root / "callback_sysv_bridge.c"
    bridge.write_text("""
typedef int32_t (__attribute__((__sysv_abi__)) *Transform)(int32_t, int32_t);
typedef int32_t (__attribute__((__sysv_abi__)) *Reader)(const int32_t *);
typedef void (__attribute__((__sysv_abi__)) *Action)(void);
typedef Transform (__attribute__((__sysv_abi__)) *Pick)(int32_t);
typedef int32_t (__attribute__((__sysv_abi__)) *Relay)(Transform, int32_t, int32_t);

_Static_assert(__builtin_types_compatible_p(Transform, llmlang_c_fn_CFunction_I32_I32_I32_),
               "callback typedef must declare System V");
_Static_assert(__builtin_types_compatible_p(Pick, __typeof__(&llmlang_c_pick)),
               "callback-returning export must declare System V");
_Static_assert(__builtin_types_compatible_p(Relay, __typeof__(&llmlang_c_relay)),
               "callback-taking export must declare System V");
_Static_assert(__builtin_types_compatible_p(Transform, __typeof__(&llmlang_c_feedback)),
               "export used as a callback must declare System V");

static int calls;
static __attribute__((__sysv_abi__)) void mark(void) { ++calls; }
static __attribute__((__sysv_abi__)) int32_t read_value(const int32_t *value) { return *value; }

__attribute__((__sysv_abi__)) int check_callbacks(void)
{
    const int32_t value = 37;
    Transform transform = llmlang_c_pick(1);
    Reader reader = read_value;
    Action action = mark;
    if (!transform || transform(19, 4) != 15 || llmlang_c_pick(0) != NULL)
        return 1;
    if (llmlang_c_relay(llmlang_c_feedback, 20, 3) != 44)
        return 2;
    if (llmlang_c_read_via(reader, &value) != value)
        return 3;
    if (!llmlang_c_notify(action) || calls != 1 || llmlang_c_notify(NULL))
        return 4;
    return 0;
}
""", encoding="utf-8")
    main = root / "callback_sysv_main.c"
    main.write_text("extern int check_callbacks(void);\nint main(void) { return check_callbacks(); }\n",
                    encoding="utf-8")
    adapter = root / f"callback_sysv_O{level}.o"
    binary = root / f"callback_sysv_O{level}"
    subprocess.run(["gcc", "-std=c17", "-Wall", "-Wextra", "-Werror", f"-O{level}", "-mabi=ms",
                    "-include", output["header"], "-c", bridge, "-o", adapter], check=True, timeout=30)
    subprocess.run(["cc", f"-O{level}", main, adapter, output["artifact"], "-o", binary], check=True, timeout=30)
    subprocess.run([binary], check=True, timeout=10)
