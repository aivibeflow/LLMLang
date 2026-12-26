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
# Diagnostic identities only. Neither this runner nor the server accepts
# a review digest as permission to borrow foreign storage.
REVIEWS = {
    "read": "3ecaeb67ee6583fc75bbd7812d0bdd3f32a7ff3bc38a71f56aea86d94187bf2a",
    "write": "f54b225623bc3d0b40f73bc0a436364407426b55dc5082051138119064024484",
    "openat": "17d2fe85088c6d1bb5d3ee1288967065ad23d215dcf17f6e491d131b13b00c6f",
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


def check_digest(domain, packet):
    fields = packet.copy()
    key = fields.pop("query_hash")
    wire = json.dumps([domain, fields], ensure_ascii=False, separators=(",", ":"), sort_keys=True)
    assert hashlib.sha256(wire.encode()).hexdigest() == key


def check_review(review, role):
    assert review["status"] == "REFUSED" and review["role"] == role.capitalize()
    assert review["kernel_commit"] == "adc218676eef25575469234709c2d87185ca223a"
    assert review["target"] == ["x86_64", "linux"]
    assert review["provider_version"] == BASE["syscalls"] and review["builtin_version"] == BASE["builtin"]
    assert review["reference"]["qualified_interface"] == "syscalls." + role
    assert review["parameter"] == 1
    assert review["access"] == {"read": "WriteBuffer", "write": "ReadBuffer", "openat": "CString"}[role]
    scope = review["proposed_scope"]
    if role == "openat":
        assert scope["max_including_nul"] == 256 and scope["readable_padding"] == 7
        assert scope["flags_and_mode"] == [["O_RDONLY|O_CLOEXEC", 0],
                                           ["O_WRONLY|O_CREAT|O_EXCL|O_CLOEXEC", 0o600]]
    else:
        assert scope["count_parameter"] == 2 and scope["max_count"] == 16384
    assert "no retained or deferred access on any return" in review["provider_requires"]
    assert "exclude interference through observation" in review["caller_requires"]
    check_digest("linux-loan-review/v1", review)
    assert review["query_hash"] == REVIEWS[role]


def stale_imports(client, ws, role, operations):
    for package in ("syscalls", "builtin"):
        stale = dict(op="put_import", library=package, type="native_package", version="0" * 64)
        error = io.apply(client, ws, role + "-stale-" + package, [stale, *operations], succeeds=False)
        assert error == dict(code="ValidationFailed", message="raw loan requires exact Linux syscall selection"), error
    assert client.call("inspect_workspace", {"workspace_id": ws["workspace_id"]})["revision"] == ws["revision"]


def check_provider(tables, verified, review, role):
    """Reconcile a refused review subject with real MCP bindings and approved correspondence."""
    packet = json.loads(io.REVIEW.read_text())
    assert review["transfer_review_catalog"] == packet["combined_catalog_digest"]
    assert review["expected_primitive"] == packet["descriptor_catalog"]["selected_builtin_implementation"]
    ref = review["reference"]
    impl = review["expected_implementation"]
    binding, = (b for b in tables["bindings"].values()
                if b["interfaceHash"] == ref["required_interface_hash"]
                and (b["arch"], b["os"]) == ("x86_64", "linux"))
    assert binding["implHash"] == impl
    fn = tables["functions"][impl]
    assert fn["functionSignatureHash"] == ref["function_signature_hash"]
    assert fn["providedContractHash"] == ref["required_contract_hash"]
    call = fn["semanticBody"]["body"]["statements"][0]["value"]
    assert call["reference"]["qualified_interface"] == "builtin.syscall"
    operand = call["signature"]["abi_operands"][2]
    entry = verified["ordinary_transfers"][impl]
    primitive, = (b for b in verified["primitive_boundaries"] if b["primitive"] == "builtin__syscall")
    assert primitive["status"] == "ASSUMED" and primitive["implementation_hash"] == review["expected_primitive"]
    assert primitive["primitive_contract_hash"] == entry["primitive_contract_hash"]
    proof = entry["correspondence"]
    assert entry["status"] == proof["status"] == "CONDITIONAL"
    assert proof["ordinary_implementation_hash"] == impl
    assert proof["primitive_obligation_hash"] == entry["obligation_hash"]
    if role == "openat":
        assert operand == dict(kind="c_string_address"), operand
        assert proof["catalog_digest"] == packet["descriptor_catalog"]["digest"]
        prior = packet["descriptors"][role]
        assert prior["signature_hash"] == ref["function_signature_hash"]
    else:
        assert operand == dict(kind="buffer_address", extent_operand=3,
                               role="exclusive" if role == "read" else "shared")
        assert proof["catalog_digest"] == packet["proposed_catalog"]["digest"]
        prior = packet["transfers"][role]["unified_candidate"]
        assert prior["function_signature_hash"] == ref["function_signature_hash"]
        transfer = proof["conditional_transfer"]
        assert (transfer["buffer_parameter"], transfer["count_parameter"]) == (1, 2)
        assert transfer["requires_writable_buffer"] == (role == "read")
        assert bool(transfer["successful_read_frame"]) == (role == "read")
    assert proof["reviewed_implementation_hash"] == prior["implementation_hash"]


def linked_workspace(c):
    ws = c.call("open_workspace", dict(package_name="libc"))
    t = package_tables(c, "syscalls")
    syscall_ws = c.call("open_workspace", dict(package_name="syscalls"))
    checked = c.call("verify_workspace", io.scope(syscall_ws))["report"]
    assert checked["ok"] and checked["report"]["status"] == "ASSUMPTIONS_RECORDED"
    verified = checked["report"]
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
    return io.apply(c, ws, "links_raw", ops), t, verified


def refusal(c):
    ws, t, verified = linked_workspace(c)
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
        review = error["verification"]["loan_review"]
        check_review(review, role)
        check_provider(t, verified, review, role)
        print(role, "pending loan review", review["query_hash"], flush=True)
        assert plan["reference"] == review["reference"]
        assert plan["expected_implementation"] == review["expected_implementation"]
        stale_imports(c, ws, role, [contract, fn, api, bind])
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
    prelude = "\n".join(uses) + "\nmod checked;\n"
    src.write_text(prelude + Path(__file__).with_name("linux_loan_witness.rs").read_text())
    exe = work / "loans"
    subprocess.run(cmd + [src, "-o", exe], check=True, timeout=60)
    subprocess.run([exe], cwd=work, check=True, timeout=15)
    return prelude


def file_control(server, catalog, work, backend):
    from check_linux_stdlib_closure import refuse_read_exact
    from bootstrap_current_unified_regenerate import OPEN_STDLIB
    with session(server, work / ("file-control-" + backend), backend) as c:
        providers(c, catalog)
        publication = c.call("import_package", dict(path=str(catalog / "packages/stdlib/@unified")))
        assert publication["version_hash"] == OPEN_STDLIB
        assert publication["imports"] == {k + ":native_package": v for k, v in BASE.items()}
        refuse_read_exact(
            c, c.call("open_workspace", dict(package_name="stdlib")),
            expected_site="5fa403c8306b46c76e09e58121774c72e6a79480e0b7b1c0000dafd3136bd059",
        )


def main():
    p = argparse.ArgumentParser(description=__doc__)
    for k in ["server", "catalog", "work"]:
        p.add_argument(k, type=Path)
    p.add_argument("--file-control", action="store_true", help="also refuse read_exact on the combined Linux File catalog")
    p.add_argument("--libc", type=Path, help="clean six-function libc checkout for this runtime")
    a = p.parse_args()
    if not __debug__:
        p.error("requires assertions")
    server, work, catalog = a.server.resolve(), a.work.resolve(), a.catalog.resolve()
    if a.file_control:
        for backend in ("file", "sqlite"):
            file_control(server, catalog, work, backend)
    if a.libc:
        checkout = a.libc.resolve()
    else:
        with session(server, work / "author") as c:
            providers(c, catalog)
            pub = author(c)
        checkout = io.clean_git_package(work, pub)
    cold_replay(server, catalog, work, checkout, "file")


def cold_replay(server, catalog, work, checkout, backend):
    with session(server, work / "cold", backend) as c:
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
        return native(work, syscalls, libc, plans)


if __name__ == "__main__":
    main()
