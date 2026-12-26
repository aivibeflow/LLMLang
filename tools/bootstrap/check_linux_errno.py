"""Publish the Linux errno accessors and descriptor adapters through ordinary MCP."""

import argparse
from pathlib import Path
import subprocess

import regenerate_linux_io as io
from bootstrap_stock_launcher_process_e2e import session
from check_linux_byte_output import author as diagnostic
from check_linux_raw_write import BASE, providers
from unified_first_block_e2e import package_tables
from unified_cycle_e2e import verify

EXPECTED = {
    "errno_location": "966547bc0ab815088734eca87d0129a5b21cb684338c48fe6069eb38d426dc0c",
    "errno_get": "f94dd24c9b3944221daaff2144bec2f806f58c31dc6d338d2a0ea5af6f250812",
    "errno_set": "2bce5495193319104bc541d4f3d22dbec3b2b77083eb25b092f3b06883d2fbde",
    "close": "646d8bab92158c8c4e158af4908ff56638b00625ca8bdd299c6b49fcb464de82",
    "lseek": "5508735daf28f40b2f7c31f09cff7177c35ac934713b2010b6de456cf29048c7",
}
VERSION = "4f379209c5e3ea3ab5c839fdd87b6630b07e2851d6a53e9b6177ec6019d71589"
SLOT = """{ let task = builtin::libc_task_errno_slot();
let thread_slot = builtin::libc_thread_errno_slot();
if c_is_null(task) { thread_slot } else { task } }"""
OPS = {
    "errno_location": ("() -> CMutPtr<I32>", "current_errno_origin()", SLOT),
    "errno_get": ("safe () -> I32", "reads_current_errno()", f"{{ let slot={SLOT}; *slot }}"),
    "errno_set": (
        "safe (value: I32) -> Unit",
        "writes_current_errno(value)",
        f"{{ let slot={SLOT}; *slot=value; }}",
    ),
    "close": (
        "(fd: I32) -> I32",
        "close_with_errno(fd)",
        f"""{{let raw=syscalls::close(fd as U32);
if raw >= -4095i64 && raw < 0i64 {{ let slot={SLOT}; *slot=(-raw) as I32; -1i32 }} else {{0i32}} }}""",
    ),
    "lseek": (
        "(fd: I32, offset: I64, whence: I32) -> I64",
        "seek_with_errno(fd, offset, whence)",
        f"""{{let raw=syscalls::lseek(fd as U32, offset, whence as U32);
if raw >= -4095i64 && raw < 0i64 {{ let slot={SLOT}; *slot=(-raw) as I32; -1i64 }} else {{raw}} }}""",
    ),
}


def author(c):
    diagnostic(c, "libc")
    ws = c.call("open_workspace", dict(package_name="libc"))
    ops = [io.PLAIN]
    pins = {}
    for package, roles in [
        ("builtin", ["libc_task_errno_slot", "libc_thread_errno_slot"]),
        ("syscalls", ["close", "lseek"]),
    ]:
        table = package_tables(c, package)
        ops.append(dict(op="put_import", type="native_package", library=package, version=BASE[package]))
        for role in roles:
            (api,) = (a for a in table["interfaces"].values() if a["name"] == package + "." + role)
            name = "provider_" + role
            pins[name] = api["interfaceHash"]
            ops.append(
                dict(
                    op="put_interface",
                    id=name,
                    name=api["name"],
                    signature=table["function_signatures"][api["functionSignatureHash"]][
                        "functionSignatureContent"
                    ],
                    public_contract=io.local("plain"),
                )
            )
    ws = io.apply(c, ws, "links", ops)
    assert all(ws["identities"][n] == h for n, h in pins.items())
    ids = {}
    for role, (signature, predicate, expression) in OPS.items():
        src = "{ unsafe " + expression + " }"
        fn, api, bind = io.linux_function("libc", role, signature, src)
        contract = dict(io.PLAIN, rules=[dict(kind="ensures", predicate=predicate)])
        bad = [
            [io.PLAIN, fn],
            [contract, dict(fn, canonical_body=src.replace("c_is_null(task)", "!c_is_null(task)"))],
            [contract, dict(fn, os="darwin")],
        ]
        if role in ("close", "lseek"):
            for old, new in [("-4095", "-4096"), ("(-raw)", "raw"), ("fd as U32", "0u32")]:
                assert old in src
                bad.append([contract, dict(fn, canonical_body=src.replace(old, new))])
        for i, changes in enumerate(bad):
            err = io.apply(c, ws, role + "bad" + str(i), changes, succeeds=False)
            assert err["code"] in ("InvalidArguments", "ValidationFailed"), err
        ws = io.apply(c, ws, role, [contract, fn, api, bind])
        ids[role] = ws["identities"][role]
        assert ids[role] == EXPECTED[role], ids
    report = verify(c, ws)["report"]["report"]
    assert report["status"] == "PARTIALLY_VERIFIED"
    for role, pin in ids.items():
        checks = [s for s in report["syscall_checks"] if s["implementation_hash"] == pin]
        assert sorted(r["kind"] for r in checks) == ["body_conformance", "public_refinement"]
        for r in checks:
            assert r["status"] == "PROVED_UNDER_ASSUMPTION" and r["predicate"] == OPS[role][1]
            assert len(r["errno_adapter"]["assumptions"]) == (3 if role in ("close", "lseek") else 2)
        origins = [s for s in report["pointer_origin_checks"] if s["implementation_hash"] == pin]
        assert sorted(r["kind"] for r in origins) == ["body_conformance", "public_refinement"]
        for r in origins:
            assert r["status"] == "VERIFIED"
            assert r["access"] == {"errno_get": "read", "errno_set": "write", "errno_location": "location"}.get(
                role, "error_store"
            )
            assert r["primitive_assumptions"] == checks[0]["errno_adapter"]["assumptions"][-2:]
            assert r["errno_adapter"] == checks[0]["errno_adapter"]
    pub = io.publish(c, ws)
    assert pub["version_hash"] == VERSION and pub["imports"] == {k + ":native_package": v for k, v in BASE.items()}
    print(pub["version_hash"], pub["imports"], flush=True)
    return pub


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("server", "catalog", "work"):
        parser.add_argument(key, type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error("requires Python assertions")
    server, catalog, work = args.server.resolve(), args.catalog.resolve(), args.work.resolve()
    with session(server, work / "author") as c:
        providers(c, catalog)
        pub = author(c)
    checkout = io.clean_git_package(work, pub)
    with session(server, work / "cold") as c:
        providers(c, catalog)
        restored = c.call("import_package", dict(path=str(checkout)))
        assert restored["version_hash"] == pub["version_hash"] and restored["imports"] == pub["imports"]
        built = io.build(c, pub, False)
        symbols = built["exports"]
        assert set(symbols) == {"libc." + role for role in [*OPS, "errno_message"]}
        uses = "".join(f"use restored::{sym} as {role.split('.')[-1]};\n" for role, sym in symbols.items())
        source = (
            Path(__file__)
            .with_name("linux_byte_output_witness.rs")
            .read_text()
            .split("#[cfg(not(diagnostic))]")[0]
        )
        source = source.replace("#[cfg(diagnostic)]", "").replace("fn main()", "fn bounded_bytes()")
        witness = Path(__file__).with_name("linux_errno_witness.rs").read_text()
        exe = io.compile_witness(work, built, "O0", "errno", uses + source + witness)
        subprocess.run([exe], check=True, timeout=15)
        # Only the native Linux x86-64 personality runs here. Verify the
        # argument bits at the traced call as well as the returned result.
        for raw in [-(2**63), -4096, -4095, -1, 0, 2**63 - 1]:
            trace = work / f"seek-{raw}.log"
            subprocess.run(
                [
                    "strace",
                    "-qq",
                    "-e",
                    "trace=lseek",
                    "-e",
                    f"inject=lseek:retval={raw}",
                    "-o",
                    trace,
                    exe,
                    str(raw),
                ],
                check=True,
                timeout=10,
            )
            (line,) = (line for line in trace.read_text().splitlines() if "INJECTED" in line)
            assert line.startswith("lseek(-1, -9223372036854775808, 0xffffffff"), line
        print("cold File/O0 errno and syscall checks passed")


if __name__ == "__main__":
    main()
