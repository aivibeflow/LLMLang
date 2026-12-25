"""Exercise caller-owned Linux metadata on the exact ordinary MCP publication path."""

import argparse
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "tools/bootstrap"))
import regenerate_linux_io as io
from bootstrap_current_dependency_e2e import author_hello, check_hello
from active_linux_stat_layout_e2e import snapshot, identities as layout_identities
import bootstrap_current_stdio_preflight_e2e as forwards
from unified_stdlib_byte_sequence_e2e import fixture, operations, ORIGINAL, SEARCH_RULE, rows
from unified_bootstrap_guard_projector_e2e import current_spelling
from unified_compound_text_e2e import stock_body


def author_open(client, builtin, review, metadata, *, providers_ready=False):
    w = client.call("open_workspace", {"package_name": "stdlib"})

    def shipped(name, prefix):
        sig, src, contract = stock_body(prefix)
        ops = io.linux_function("stdlib", name, current_spelling(sig), current_spelling(src))
        rules = [
            {"kind": r["kind"], "predicate": r["predicate"]["expression"]}
            for r in rows("contract_rules")
            if r["contractHash"] == contract
        ]
        ops[0]["provided_contract"] = ops[1]["public_contract"] = io.local(name + "_contract")
        return [{"op": "put_contract", "id": name + "_contract", "rules": rules}, *ops]

    _, sig, src = fixture("first_byte", ORIGINAL)
    (creation,) = (c for c in rows("constants") if c["name"] == "stdlib.FileCreation")
    prepare = [
        io.PLAIN,
        {"op": "put_import", "library": "builtin", "type": "native_package", "version": builtin["version_hash"]},
        {
            "op": "put_interface",
            "id": "trap",
            "name": "builtin.trap",
            "signature": "() -> Never",
            "public_contract": io.local("plain"),
        },
        {
            "op": "put_enum",
            "id": "creation",
            "name": "stdlib.FileCreation",
            "copy_policy": "copyable",
            "variants": [
                {"payload": [], **v} for v in creation["canonicalDeclaration"]["enumeration"]["variants"]
            ],
        },
        *operations("first_byte", sig, src, SEARCH_RULE),
        *shipped("append_bytes", "b2328050"),
    ]
    if providers_ready:
        prepare = [io.PLAIN, *(op for op in prepare if op["op"] == "put_enum")]
    for name in ["stat", "fstat", "openat"]:
        wrapper = metadata["wrappers"].get(name) or review["descriptors"][name]
        prepare.append(
            {
                "op": "put_interface",
                "id": name,
                "name": "syscalls." + name,
                "signature": wrapper["signature"],
                "public_contract": io.local("plain"),
            }
        )
    w = io.apply(client, w, "open-providers", prepare)
    (options,) = (r for r in rows("structures") if r["canonicalDeclaration"]["name"] == "stdlib.OpenOptions")
    fields = [
        {"name": f["name"], "type": f["kind"].get("scalar") or {"constant_hash": f["kind"]["constantHash"]}}
        for f in options["canonicalDeclaration"]["fields"]
    ]
    w = io.apply(
        client,
        w,
        "open-options",
        [
            {
                "op": "put_structure",
                "id": "options",
                "name": "stdlib.OpenOptions",
                "parents": [],
                "copy_policy": "copyable",
                "fields": fields,
            },
            *([] if providers_ready else shipped("cstring_from_bytes", "b4199476")),
        ],
    )
    opt = w["identities"]["options"]
    w = io.apply(client, w, "open-layout", io.record_layout(opt))
    graph = snapshot(client, w)[1]["tables"]
    (file,) = (pin for pin, r in graph["structures"].items() if r["canonicalDeclaration"]["name"] == "stdlib.File")
    (original,) = (r for r in rows("functions") if "openat" in r["canonicalBody"])
    (sig,) = (
        r["functionSignatureContent"]
        for r in rows("function_signatures")
        if r["functionSignatureHash"] == original["functionSignatureHash"]
    )
    sig = sig.replace(options["structImplHash"], opt).replace(io.LINUX_FILE, file)
    source = original["canonicalBody"].replace(io.LINUX_FILE, file)
    ops = io.linux_function("stdlib", "open", sig, source)
    ops[1]["name"] = "stdlib.io.open"
    before = snapshot(client, w)
    for label, old, new in [
        ("short", "0u64 ; 18", "0u64 ; 17"),
        ("shared", "& mut metadata", "& metadata"),
        ("status", "status == 0", "status >= 0"),
        ("word", "metadata [3]", "metadata [4]"),
        ("descriptor", "resource :: get (& file) as U32", "1u32"),
        ("flags", "0i32", "2i32"),
    ]:
        changed = source.replace(old, new)
        assert changed != source, label
        refused = io.apply(
            client, w, "open-" + label, [io.PLAIN, {**ops[0], "canonical_body": changed}, *ops[1:]], succeeds=False
        )
        assert refused["code"] == "ValidationFailed", refused
        assert before == snapshot(client, w)
    stale = io.apply(
        client,
        w,
        "stale-open",
        [
            {"op": "put_import", "library": "syscalls", "type": "native_package", "version": "f" * 64},
            io.PLAIN,
            *ops,
        ],
        succeeds=False,
    )
    assert stale["code"] in ("ValidationFailed", "MissingDependency"), stale
    assert before == snapshot(client, w)
    w = io.apply(client, w, "public-open", [io.PLAIN, *ops])
    print("open", w["identities"]["open"])
    checked = client.call("verify_workspace", io.scope(w))
    verified = checked["report"]
    assert verified["ok"], verified
    pin = w["identities"]["open"]
    proof = verified["report"]["file_open"][pin]
    assert verified["report"]["file_open_native_source"] == proof["status"] == "CHECKED_CONDITIONAL"
    assert len(proof["obligations"]) == 4 and proof["caller_impl_hash"] == pin
    assert set(proof["providers"]) == {"openat", "stat", "fstat"}
    for name in ("stat", "fstat"):
        role = proof["providers"][name]
        assert role["catalog_digest"] == metadata["catalog"]["digest"]
        assert role["conditional_metadata"]["frame"] == metadata["frame"]
        assert role["ordinary_implementation_hash"] == metadata["wrappers"][name]["ordinary"]["impl_hash"]
    checks = [c for c in checked["dependency_upgrade"]["checks"] if c["caller_impl_hash"] == pin]
    assert len(checks) == 3
    assert {c["call_site"] for c in checks} == {"/canonical_body/body/" + name for name in proof["providers"]}
    assert all(c["implementation_proof"]["query_hash"] == proof["query_hash"] for c in checks)
    print("open evidence", proof["query_hash"])
    return io.publish(client, w)


def observe(work, built):
    """Retarget the pathname while retaining a descriptor to the original file."""
    executable = io.compile_witness(
        work,
        built,
        "O0",
        "metadata",
        f"""
use restored::{{{built['exports']['syscalls.stat']} as stat, {built['exports']['syscalls.fstat']} as fstat}};
use std::ffi::CString;
use std::fs::{{self, File}};
use std::os::fd::AsRawFd;
use std::os::unix::fs::symlink;

#[repr(C)]
struct Guarded(u64, [u64; 18], u64);

fn main() {{
    let held = File::create("regular").unwrap();
    let fd = held.as_raw_fd() as u32;
    let path = CString::new("alias").unwrap();
    let mut out = Guarded(11, [0; 18], 22);
    assert_eq!(stat(&path, &mut out.1).unwrap(), -2);
    assert_eq!((out.0, out.2), (11, 22));
    symlink("regular", "alias").unwrap();
    assert_eq!(stat(&path, &mut out.1).unwrap(), 0);
    assert_eq!(out.1[3] & 0o170000, 0o100000);
    assert_eq!((out.0, out.2), (11, 22));
    fs::remove_file("alias").unwrap();
    symlink(".", "alias").unwrap();
    assert_eq!(stat(&path, &mut out.1).unwrap(), 0);
    assert_eq!(out.1[3] & 0o170000, 0o040000);
    assert_eq!((out.0, out.2), (11, 22));
    assert_eq!(fstat(fd, &mut out.1).unwrap(), 0);
    assert_eq!(out.1[3] & 0o170000, 0o100000);
    assert_eq!((out.0, out.2), (11, 22));
    assert_eq!(fstat(u32::MAX, &mut out.1).unwrap(), -9);
    assert_eq!((out.0, out.2), (11, 22));
}}
""",
    )
    subprocess.run([executable], cwd=work, check=True, timeout=15)


def observe_open(work, built):
    executable = io.compile_witness(
        work,
        built,
        "O0",
        "open",
        rf"""
use restored::{{
    {built["exports"]["stdlib.io.open"]} as open,
    Record_2a72ee77f894887df7b026e17b95d70c14a0e456b1bff0b4c8f8a1b051832f5d as Options,
    Constant_04b5a3a9134a00dd5838b21caa93d8ef8129f2d276a89344b0f35e4b0db2771b as Access,
    Constant_62b29fe74322e8e1c75efe95e0a318ce30f47e23fdf1b5c3fd91433506903f5b as Creation,
    Constant_1388b92c579697fab97647513904002f7b4e2e13f70940381f8bf22e67f228c7 as Error,
}};
use std::fs;
use std::os::unix::net::UnixListener;
extern "C" {{ fn fcntl(fd: i32, cmd: i32, ...) -> i32; }}
fn main() {{
    let options = |access, creation, truncate, append| Options {{access, creation, truncate, append}};
    let read = options(Access::ReadOnly, Creation::OpenExisting, false, false);
    let new = options(Access::WriteOnly, Creation::CreateNew, false, false);
    let append = options(Access::WriteOnly, Creation::OpenExisting, false, true);
    let truncate = options(Access::WriteOnly, Creation::OpenExisting, true, false);
    fs::write("original", b"retained").unwrap();
    let _listener = UnixListener::bind("socket").unwrap();
    let count = || fs::read_dir("/proc/self/fd").unwrap().count();
    let before = count();
    assert!(matches!(open(b"missing", read), Ok(Err(Error::NotFound))));
    assert!(matches!(open(b"original\0tail", read), Ok(Err(Error::InvalidInput))));
    assert!(matches!(open(b"original", new), Ok(Err(Error::AlreadyExists))));
    for invalid in [
        options(Access::ReadOnly, Creation::OpenOrCreate, false, false),
        options(Access::ReadOnly, Creation::OpenExisting, true, false),
        options(Access::ReadOnly, Creation::OpenExisting, false, true),
    ] {{
        assert!(matches!(open(b"missing", invalid), Ok(Err(Error::InvalidInput))));
    }}
    assert!(!fs::exists("missing").unwrap());
    for _ in 0..32 {{
        assert!(matches!(open(b".", read), Ok(Err(Error::NotRegularFile))));
        assert!(matches!(open(b"socket", read), Ok(Err(Error::NotRegularFile))));
        assert_eq!(count(), before);
    }}
    for (path, options) in [(b"original".as_slice(), append), (b"new".as_slice(), new)] {{
        let Ok(Ok(file)) = open(path, options) else {{ panic!("failed to acquire file") }};
        let fd = file.__llmlang_resource_get();
        assert_eq!(unsafe {{ fcntl(fd, 1) }}, 1);
        drop(file);
        assert_eq!(unsafe {{ fcntl(fd, 1) }}, -1);
        assert_eq!(std::io::Error::last_os_error().raw_os_error(), Some(9));
    }}
    assert_eq!(fs::read("original").unwrap(), b"retained");
    assert!(matches!(open(b"original", truncate), Ok(Ok(_))));
    assert_eq!(fs::metadata("original").unwrap().len(), 0);
    assert_eq!(count(), before);
}}
""",
    )
    subprocess.run([executable], cwd=work, check=True, timeout=20)


def exercise(server, work):
    review = json.loads(io.REVIEW.read_text())
    seek = json.loads(io.LSEEK_REVIEW.read_text())
    metadata = json.loads(io.METADATA_REVIEW.read_text())
    assert metadata["frame"]["layout_hash"] == layout_identities()[0]["layout"]
    with io.session(server, work / "state", "file", shutdown_timeout=45) as client:
        builtin = io.author_builtin(client, review["descriptor_catalog"])
        syscalls, implementations = io.author_syscalls(client, builtin, review, seek, metadata=metadata)
        print("syscalls", syscalls["version_hash"])
        assert len(io.check_named_syscalls(client, implementations)) == 9
        observe(work, io.build(client, syscalls, False))
        print("stat and fstat passed")
        stdlib = io.author_stdio(client, syscalls, review)
        print("stdlib", stdlib["version_hash"])
        stdlib, seek_pin, _ = io.author_file_seek(client, seek)
        previous = stdlib["version_hash"]
        stdlib = author_open(client, builtin, review, metadata)
        print("public stdlib", stdlib["version_hash"])
        native = io.build(client, stdlib, False)
        io.check_file_seek_binding(native, stdlib, seek_pin, implementations["lseek"])
        assert stdlib["imports"] == {
            "syscalls:native_package": syscalls["version_hash"],
            "builtin:native_package": builtin["version_hash"],
        }
        for role in ("stat", "fstat", "openat", "close"):
            assert {
                "package_name": "syscalls",
                "interface_hash": implementations[role]["interface_hash"],
                "impl_hash": implementations[role]["implementation_hash"],
            } in native["build_inputs"]["bindings"]
        observe_open(work, native)
        print("public open passed")
        hello, _, rules = author_hello(client, stdlib)
        assert len(rules) == 5
        check_hello(client, hello, previous, "O0", io.build(client, hello, False))
        print("hello", hello["version_hash"])
        provider = {**stdlib, "build_inputs": {"O0": native["build_inputs"]}}
        stdio, proofs = forwards.author_forwards(
            client, provider, forwards.package_tables(client, "stdlib"), forwards.archive_sources()
        )
        print("stdio", stdio["version_hash"])
        packages = [builtin, syscalls, stdlib, hello, stdio]
        paths = [io.clean_git_package(work / ("git-" + p["package_name"]), p) for p in packages]
        receipts = [io.build(client, p, False)["build_inputs"] for p in packages]

    cold = work / "restored"
    cold.mkdir()
    with io.session(server, work / "cold", "file", shutdown_timeout=45) as client:
        for package, path, receipt in zip(packages, paths, receipts, strict=True):
            restored = client.call("import_package", {"path": str(path)})
            assert all(restored[k] == package[k] for k in ("version_hash", "imports"))
            artifact = io.build(client, package, False, receipt)
            assert artifact["build_inputs"] == receipt
            if package == syscalls:
                assert len(io.check_named_syscalls(client, implementations)) == 9
                observe(cold, artifact)
            elif package == stdlib:
                observe_open(cold, artifact)
                io.observe_file_seek(cold / "seek", 0, artifact)
            elif package == hello:
                check_hello(client, hello, previous, "O0", artifact)
            elif package == stdio:
                stdin, stdout = (proofs[n]["implementation"] for n in ("stdin", "stdout"))
                forwards.observe(cold, 0, artifact, "stdin", stdin)
                forwards.observe(cold, 0, artifact, "stdout", stdout)
                forwards.observe_read(cold, 0, artifact, proofs["read"]["implementation"], stdin)
                forwards.observe_write_all(cold, 0, artifact, proofs["write_all"]["implementation"], stdin, stdout)
            print("cold File O0 matched", package["package_name"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory() as directory:
        exercise(args.server.resolve(strict=True), Path(directory))
