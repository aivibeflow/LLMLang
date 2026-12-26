"""Replay private checked C loans and assert ordinary MCP refuses publication."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess

import regenerate_linux_io as io
from check_linux_errno import VERSION, EXPECTED, BASE, providers, package_tables, session, author

CHECKED = io.ROOT / "draft/src/server/foreign_loan/checked.rs"
QUERIES = {
    "openat": "cafed362a590d079ebff1885d1f26674993c1e02e4ac9708694c14fc326360f3",
    "read": "db9e0af1eb576e4422918e763306e0e60a0b06c14975cbe6a2bb98592c64a38d",
    "write": "1bc3d8348b40fb4dd817eb04a7cc9e859ad067ad393de23738c3d3173e1d1867",
}
ROWS = {
    "read": (
        "(fd: I32, buffer: CMutPtr<U8>, count: U64) -> I64",
        "exclusive_initialized_owner(buffer, count)",
        "read_prefix_with_errno(fd, buffer, count)",
        "fd as U32, loan::exclusive(buffer, count), count as USize",
    ),
    "write": (
        "(fd: I32, buffer: CConstPtr<U8>, count: U64) -> I64",
        "shared_initialized_owner(buffer, count)",
        "write_count_with_errno(fd, buffer, count)",
        "fd as U32, loan::shared(buffer, count), count as USize",
    ),
    "openat": (
        "(dirfd: I32, path: CConstPtr<U8>, flags: I32, mode: U32) -> I32",
        "shared_padded_nul_owner(path)",
        "open_with_errno(dirfd, path, flags, mode)",
        "dirfd, loan::padded_c_string(path), flags, mode as U16",
    ),
}


def refusal(c):
    ws = c.call("open_workspace", dict(package_name="libc"))
    t = package_tables(c, "syscalls")
    ops = [io.PLAIN]
    for role in ROWS:
        (api,) = (a for a in t["interfaces"].values() if a["name"] == "syscalls." + role)
        ops.append(
            dict(
                op="put_interface",
                id="provider_" + role,
                name=api["name"],
                signature=t["function_signatures"][api["functionSignatureHash"]]["functionSignatureContent"],
                public_contract=io.local("plain"),
            )
        )
    ws = io.apply(c, ws, "links_raw", ops)
    plans = {}
    for role, (sig, pre, post, args) in ROWS.items():
        bad, ok = ("-1i32", "raw as I32") if role == "openat" else ("-1i64", "raw")
        source = f"{{unsafe {{let raw=syscalls::{role}({args}); if raw >= -4095i64 && raw < 0i64 {{ libc::errno_set((-raw) as I32); {bad} }} else {{ {ok} }} }} }}"
        fn, api, bind = io.linux_function("libc", role, sig, source)
        contract = dict(
            io.PLAIN, rules=[dict(kind="requires", predicate=pre), dict(kind="ensures", predicate=post)]
        )
        error = io.apply(c, ws, role + "pending", [contract, fn, api, bind], succeeds=False)
        plan = error["verification"]["foreign_loan"]
        assert plan["status"] == "REFUSED" and plan["provider_version"] == BASE["syscalls"]
        assert plan["errno_set"] == EXPECTED["errno_set"] and len(plan["missing_provider_premises"]) == 2
        assert plan["reference"]["required_interface_hash"] == ws["identities"]["provider_" + role]
        assert (
            plan["fixture_hash"]
            == hashlib.sha256(json.dumps(CHECKED.read_text(), ensure_ascii=False).encode()).hexdigest()
        )
        assert plan["builtin_version"] == BASE["builtin"]
        assert plan["extent"]["readable_padding"] == (7 if role == "openat" else 0)
        assert len(plan["extent"]["consequences"]) == 3
        assert plan["query_hash"] == QUERIES[role]
        plans[role] = plan
        print(role, plan["query_hash"], flush=True)
        for i, (old, new) in enumerate(
            [
                ("-4095", "-4096"),
                ("(-raw)", "raw"),
                ("loan::", "loan::unchecked_"),
                {"read": ("loan::exclusive", "loan::shared"),
                 "write": ("loan::shared", "loan::exclusive"),
                 "openat": ("loan::padded_c_string", "loan::shared")}[role],
                ("libc::errno_set", "libc::errno_get"),
                ("mode as U16", "0u16") if role == "openat" else ("count as USize", "1usize"),
            ]
        ):
            assert old in source
            e = io.apply(
                c,
                ws,
                role + "bad" + str(i),
                [contract, dict(fn, canonical_body=source.replace(old, new))],
                succeeds=False,
            )
            assert "changed raw loan" in str(e), e
        for i, changes in enumerate(
            [
                [io.PLAIN, fn],
                [dict(contract, rules=contract["rules"][1:]), fn],
                [contract, dict(fn, os="darwin")],
            ]
        ):
            e = io.apply(c, ws, role + "scope" + str(i), changes, succeeds=False)
            assert (
                "unregistered function architecture or OS target" if i == 2 else "raw loan requires exact"
            ) in str(e), e
    return plans


def native(work, syscalls, libc, plans):
    uses = []
    slots = []
    cmd = [os.environ.get("RUSTC", "rustc"), "--edition=2021", "--test"]
    for alias, build, roles in [
        ("kernel", syscalls, ROWS),
        ("slots", libc, ["errno_get", "errno_set", "errno_location", "close"]),
    ]:
        lib = work / f"lib{alias}.rlib"
        shutil.copyfile(build["artifact"], lib)
        if alias == "kernel":
            cmd.extend(["--extern", f"{alias}={lib}"])
        for role in roles:
            symbol = build["exports"][build["package_name"] + "." + role]
            pin = plans[role]["expected_implementation"] if alias == "kernel" else EXPECTED[role]
            assert symbol == "llmlang_source_" + pin
            if alias == "kernel":
                uses.append(f"use kernel::{symbol} as raw_{role};")
            else:
                slots.append(f"use slots::{symbol} as {role};")
    # The two restored rlibs share a StableCrateId. Isolate one in a
    # private DSO compiled by the same rustc. These are Rust-only test links.
    bridge = work / "bridge.rs"
    bridge.write_text("\n".join(slots) + """
#[no_mangle] pub fn test_slot_location()->Result<*mut i32,()> { unsafe{errno_location()}.map_err(|_|()) }
#[no_mangle] pub fn test_slot_set(n:i32)->Result<(),()> { errno_set(n).map_err(|_|()) }
#[no_mangle] pub fn test_slot_get()->Result<i32,()> { errno_get().map_err(|_|()) }
#[no_mangle] pub fn test_slot_close(n:i32)->Result<i32,()> { close(n).map_err(|_|()) }
""")
    subprocess.run(
        [
            cmd[0],
            "--edition=2021",
            "--crate-type=cdylib",
            bridge,
            "--extern",
            f"slots={work/'libslots.rlib'}",
            "-o",
            work / "libbridge.so",
        ],
        check=True,
        timeout=60,
    )
    cmd.extend(["-L", str(work), "-ldylib=bridge", "-C", "link-arg=-Wl,-rpath,$ORIGIN"])
    uses.append("""
unsafe extern "Rust" {
    safe fn test_slot_location()->Result<*mut i32,()>;
    safe fn test_slot_set(n:i32)->Result<(),()>;
    safe fn test_slot_get()->Result<i32,()>;
    safe fn test_slot_close(n:i32)->Result<i32,()>;
}
use test_slot_location as errno_location;
use test_slot_set as errno_set;
use test_slot_get as errno_get;
use test_slot_close as close;
""")
    src = work / "loans.rs"
    shutil.copyfile(CHECKED, work / "checked.rs")
    src.write_text(
        "\n".join(uses) + "\nmod checked;\n" + Path(__file__).with_name("linux_loan_witness.rs").read_text()
    )
    exe = work / "loans"
    subprocess.run(cmd + [src, "-o", exe], check=True, timeout=60)
    subprocess.run([exe], cwd=work, check=True, timeout=15)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    for k in ["server", "catalog", "work"]:
        p.add_argument(k, type=Path)
    p.add_argument("--libc", type=Path, help="clean six-function libc checkout for this runtime")
    a = p.parse_args()
    if not __debug__:
        p.error("requires assertions")
    server, work, catalog = a.server.resolve(), a.work.resolve(), a.catalog.resolve()
    if a.libc:
        checkout = a.libc.resolve()
    else:
        with session(server, work / "author") as c:
            providers(c, catalog)
            pub = author(c)
        checkout = io.clean_git_package(work, pub)
    with session(server, work / "cold") as c:
        providers(c, catalog)
        pub = c.call("import_package", dict(path=str(checkout)))
        assert pub["version_hash"] == VERSION
        plans = refusal(c)
        (work / "plans.json").write_text(json.dumps(plans, sort_keys=True, indent=2))
        syscalls = io.build(
            c,
            dict(
                package_name="syscalls",
                version_hash=BASE["syscalls"],
                imports={"builtin:native_package": BASE["builtin"]},
            ),
            False,
        )
        libc = io.build(c, pub, False)
        assert set(libc["exports"]) == {"libc." + r for r in [*EXPECTED, "errno_message"]}
        native(work, syscalls, libc, plans)


if __name__ == "__main__":
    main()
