"""Publish the first Linux x86-64 I/O and errno packages through LLMLang MCP."""

import argparse
import json
from pathlib import Path

from atomic_builtins import EDITION, PTHREAD_CREATE, PTHREAD_JOIN, publish as publish_builtins
from mcp_client import connect


ABI = "linux-x86_64-sysv"
VERSION = "2.5.8.1.1-io.13"
READ = "(fd: I32, buffer: CMutPtr<U8>, count: U64) -> I64"
WRITE = "(fd: I32, buffer: CConstPtr<U8>, count: U64) -> I64"
RAW_FD_SIGNATURE = "(fd: I32) -> I64"
FD_SIGNATURE = "(fd: I32) -> I32"
RAW_DUP3 = "(oldfd: I32, newfd: I32, flags: I32) -> I64"
DUP3 = "(oldfd: I32, newfd: I32, flags: I32) -> I32"
LSEEK = "(fd: I32, offset: I64, whence: I32) -> I64"
RAW_TRUNCATE = "(path: CConstPtr<U8>, length: I64) -> I64"
TRUNCATE = "(path: CConstPtr<U8>, length: I64) -> I32"
RAW_FTRUNCATE = "(fd: I32, length: I64) -> I64"
FTRUNCATE = "(fd: I32, length: I64) -> I32"
RAW_OPENAT = "(dirfd: I32, path: CConstPtr<U8>, flags: I32, mode: U16) -> I64"
OPENAT = "(dirfd: I32, path: CConstPtr<U8>, flags: I32, mode: U32) -> I32"
ERRNO = "() -> CMutPtr<I32>"


def export(name, signature, body, *, c_symbol=None, c_signature=None):
    plain = {"local": "plain"}
    interface = {"op": "put_interface", "id": f"{name}_interface", "name": name, "public_contract": plain}
    operations = [
        {"op": "put_function", "id": name, "signature": signature, "canonical_body": body,
         "provided_contract": plain, "arch": "x86_64", "os": "linux"},
        interface,
        {"op": "bind", "interface": {"local": interface["id"]}, "implementation": {"local": name},
         "expected_implementation": None, "arch": "x86_64", "os": "linux"},
    ]
    if c_symbol:
        declaration = {"abi": ABI, "symbol": c_symbol}
        if c_signature:
            declaration["signature"] = c_signature
        operations.append({"op": "put_export", "interface": {"local": interface["id"]},
                           "declaration": declaration})
    return operations


def publish_package(call, name, dependencies, declarations):
    workspace = call("create_package", {"name": name, "language_version": EDITION})
    operations = [
        {"op": "set_version", "version": VERSION, "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        *({"op": "pin_dependency", "name": dependency, "version": package["version"],
           "expected_version": None} for dependency, package in dependencies.items()),
        *declarations,
    ]
    updated = call("apply_change_set", {
        "workspace_id": workspace["workspace_id"], "expected_revision": workspace["revision"],
        "idempotency_key": VERSION, "operations": operations,
    })
    return call("commit_workspace", {
        "workspace_id": workspace["workspace_id"], "expected_revision": updated["revision"],
    })


def publish(call, *, pinned_fiber=False, blocking_offload=False, stackless_handoff=False):
    builtin = publish_builtins(call, host_threads=True, libc=True, pinned_fiber=pinned_fiber,
                               blocking_offload=blocking_offload, stackless_handoff=stackless_handoff)
    syscalls = publish_package(call, "linux.syscalls", {"builtin": builtin}, [
        *export("read", READ, "{ unsafe { builtin::libc_linux_read(fd, buffer, count) } }"),
        *export("write", WRITE, "{ unsafe { builtin::libc_linux_write(fd, buffer, count) } }"),
        *export("close", RAW_FD_SIGNATURE, "{ unsafe { builtin::libc_linux_close(fd) } }"),
        *export("lseek", LSEEK, "{ unsafe { builtin::libc_linux_lseek(fd, offset, whence) } }"),
        *export("dup", RAW_FD_SIGNATURE, "{ unsafe { builtin::libc_linux_dup(fd) } }"),
        *export("dup3", RAW_DUP3, "{ unsafe { builtin::libc_linux_dup3(oldfd, newfd, flags) } }"),
        *export("truncate", RAW_TRUNCATE, "{ unsafe { builtin::libc_linux_truncate(path, length) } }"),
        *export("ftruncate", RAW_FTRUNCATE, "{ unsafe { builtin::libc_linux_ftruncate(fd, length) } }"),
        *export("openat", RAW_OPENAT, "{ unsafe { builtin::libc_linux_openat(dirfd, path, flags, mode) } }"),
    ])
    operations = export("errno_location", ERRNO, "{ unsafe { builtin::libc_errno_location() } }",
                        c_symbol="llmlang_c_errno_location",
                        c_signature={"parameters": [], "result": "int_ptr"})
    operations.extend(export("errno_get", "() -> I32", "{ builtin::libc_errno_get() }"))
    operations.extend(export("errno_set", "(value: I32) -> Unit", "{ builtin::libc_errno_set(value) }"))
    for name, signature, buffer in (("read", READ, "void_ptr"), ("write", WRITE, "const_void_ptr")):
        abi_signature = {"parameters": ["int", buffer, "size_t"], "result": "ssize_t"}
        operations.extend(export(name, signature, f"""{{
            unsafe {{
                let raw = linux::syscalls::{name}(fd, buffer, count);
                if raw < 0i64 {{
                    *libc::errno_location() = (-raw) as I32;
                    -1i64
                }} else {{
                    raw
                }}
            }}
        }}""", c_symbol=f"llmlang_c_{name}", c_signature=abi_signature))
    operations.extend(export("close", FD_SIGNATURE, """{
        unsafe {
            let raw = linux::syscalls::close(fd);
            if raw < 0i64 {
                *libc::errno_location() = (-raw) as I32;
                -1i32
            } else {
                0i32
            }
        }
    }""", c_symbol="llmlang_c_close", c_signature={"parameters": ["int"], "result": "int"}))
    operations.extend(export("lseek", LSEEK, """{
        unsafe {
            let raw = linux::syscalls::lseek(fd, offset, whence);
            if raw >= -4095i64 && raw < 0i64 {
                *libc::errno_location() = (-raw) as I32;
                -1i64
            } else {
                raw
            }
        }
    }""", c_symbol="llmlang_c_lseek",
                             c_signature={"parameters": ["int", "off_t", "int"], "result": "off_t"}))
    for name, signature, operands, c_parameters in (
        ("dup", FD_SIGNATURE, "fd", ["int"]),
        ("dup3", DUP3, "oldfd, newfd, flags", ["int"] * 3),
    ):
        operations.extend(export(name, signature, f"""{{
        unsafe {{
            let raw = linux::syscalls::{name}({operands});
            if raw < 0i64 {{
                *libc::errno_location() = (-raw) as I32;
                -1i32
            }} else {{
                raw as I32
            }}
        }}
    }}""", c_symbol=f"llmlang_c_{name}", c_signature={"parameters": c_parameters, "result": "int"}))
    for name, signature, operand, c_operand in (
        ("truncate", TRUNCATE, "path", "const_char_ptr"),
        ("ftruncate", FTRUNCATE, "fd", "int"),
    ):
        operations.extend(export(name, signature, f"""{{
        unsafe {{
            let raw = linux::syscalls::{name}({operand}, length);
            if raw < 0i64 {{
                *libc::errno_location() = (-raw) as I32;
                -1i32
            }} else {{
                0i32
            }}
        }}
    }}""", c_symbol=f"llmlang_c_{name}",
                                 c_signature={"parameters": [c_operand, "off_t"], "result": "int"}))
    operations.extend(export("openat", OPENAT, """{
        unsafe {
            let raw = linux::syscalls::openat(dirfd, path, flags, mode as U16);
            if raw < 0i64 {
                *libc::errno_location() = (-raw) as I32;
                -1i32
            } else {
                raw as I32
            }
        }
    }""", c_symbol="llmlang_c_openat",
                             c_signature={"parameters": ["int", "const_char_ptr", "int", "mode_t"],
                                          "result": "int"}))
    operations.extend(export("pthread_create", PTHREAD_CREATE,
                             "{ unsafe { builtin::thread_pthread_create(handle, attributes, entry, context) } }",
                             c_symbol="llmlang_c_pthread_create",
                             c_signature={"parameters": [None] * 4, "result": "int"}))
    operations.extend(export("pthread_join", PTHREAD_JOIN,
                             "{ unsafe { builtin::thread_pthread_join(handle, result) } }",
                             c_symbol="llmlang_c_pthread_join",
                             c_signature={"parameters": [None] * 2, "result": "int"}))
    library = publish_package(call, "libc", {"builtin": builtin, "linux.syscalls": syscalls}, operations)
    return {"builtin": builtin, "linux.syscalls": syscalls, "libc": library}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--server", required=True, type=Path)
    parser.add_argument("--state-dir", required=True, type=Path)
    parser.add_argument("--python", default="python3")
    args = parser.parse_args()
    with connect([args.server, "--state-dir", args.state_dir, "--python", args.python]) as client:
        def call(name, arguments):
            reply = client.call_tool(name, arguments)
            if reply.get("isError"):
                raise RuntimeError(reply["content"][0]["text"])
            return reply["structuredContent"]
        print(json.dumps(publish(call), indent=2))


if __name__ == "__main__":
    main()
