"""Private native comparison against an MCP-built builtin, never a package emitter."""

import re
import subprocess
import regenerate_linux_io as io

# Limit executable input to the reviewed historical text and type tables.
LIBC = {
    "functions": "dc12ac48bc69dba004e8871347e479d195305b97f675ddd9324e9364639712e3",
    "function_signatures": "8510d4c88d5799368edfc3df2f3fcf58d1dbcfba53a4fd7ad139c29191cdc1e2",
}


def operand(word):
    kind = word["kind"]
    if kind == "integer":
        return word["source"]
    if kind == "buffer":
        return "*mut u8" if word["writable"] else "*const u8"
    if kind == "c_string":
        return "*const u8"
    if kind == "c_string_array":
        return "*const *const u8"
    io.require(kind == "pointer", "unknown register operand")
    # This checks address width and mutability only. No opaque type is
    # dereferenced here. pipe2 is the sole typed pointer used by the witness.
    ty = "i32" if word["pointee"] == "I32" else "core::ffi::c_void"
    return ("*mut " if word["mutable"] else "*const ") + ty


def comparison(packet, old):
    functions = []
    for row in packet["rows"].values():
        if row["mode"] != "ordinary":
            continue
        params, args = [], []
        for i, word in enumerate(row["projection"]["words"]):
            if word["kind"] == "zero":
                args.append("0")
            else:
                io.require(word["parameter"] == i, "changed argument order")
                params.append(f"a{i}: {operand(word)}")
                args.append(f"a{i} as usize")
        io.require(
            len(args) == 6 and row["number"] == row["projection"]["number_operand"], "wrong register vector"
        )
        functions.append(
            f"pub unsafe fn {row['name']}({', '.join(params)}) -> i64 {{super::raw({row['number']}, {', '.join(args)})}}"
        )
    io.require(len(functions) == 355, "missing ordinary ABI comparison")
    tables = {}
    for name, digest in LIBC.items():
        table = old.read(old.PACKAGES / "libc" / f"{name}.json")
        io.require(old.digest(table) == digest, "changed libc tables")
        tables[name] = table
    signatures = {r["functionSignatureHash"]: r["functionSignatureContent"] for r in tables["function_signatures"]}
    callers = {}
    for f in tables["functions"]:
        body = f["canonicalBody"]
        match = re.search(r"syscalls::(\w+)\(", body)
        if match:
            name = match[1]
            io.require(name not in callers and all(f[k] == v for k, v in io.TARGET.items()), "libc scope drift")
            signature = signatures[f["functionSignatureHash"]]
            callers[name] = f"unsafe fn {name}{signature} " + body.replace("Usize", "USize")
    io.require(len(callers) == 14, "incomplete libc syscall callers")
    return "pub mod syscalls {\n" + "\n".join(functions) + "\n}\n" + "\n".join(callers.values())


def exercise(client, work, packet, old):
    source = comparison(packet, old)
    witness = io.ROOT / "tools/bootstrap/linux_provider_witness.rs"
    for level in ("O0", "O3"):
        built = client.call(
            "build_package",
            dict(
                package_name="builtin",
                target="linux-x86_64",
                optimize=level == "O3",
                expected_imports={},
                expected_version_hash=packet["builtin"]["version_hash"],
            ),
        )
        program = (
            "use restored::"
            + built["exports"]["builtin.syscall"]
            + " as raw;\n"
            + source
            + "\n"
            + witness.read_text()
        )
        exe = io.compile_witness(work, built, level, "linux_abi", program)
        subprocess.run([exe, work / f"probe-{level}"], check=True, timeout=10)
    print("Compiled 355 register comparisons and exercised 14 private libc callers at O0/O3")
