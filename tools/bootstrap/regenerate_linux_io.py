"""Author and cold-replay the reviewed Linux I/O packages with the current MCP daemon."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory


ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))

from mcp_e2e import local, scope
from active_linux_file_seek_e2e import (
    author as author_file_seek,
    check_binding as check_file_seek_binding,
    observe as observe_file_seek,
)
from active_linux_io_boundary_e2e import LINUX_FILE, LINUX_IO, TRANSFER_ERROR
from unified_cycle_e2e import publish
from unified_duplicates_e2e import create, session
from unified_named_syscall_e2e import BODY, SIGNATURE, TARGET, WRAPPERS
from unified_size_spelling_e2e import apply, digest, public_function
from unified_stdlib_byte_sequence_e2e import clean_git_package


REVIEW = ROOT / "draft/reports/implementation-073-075-linux-transfer-review.json"
LSEEK_REVIEW = ROOT / "draft/reports/implementation-073-075-linux-lseek-review.json"
METADATA_REVIEW = REVIEW.with_name("implementation-073-075-linux-metadata-review.json")
METADATA = {"stat": (4, "filename, statbuf"), "fstat": (5, "fd, statbuf")}
PLAIN = {"op": "put_contract", "id": "plain", "rules": []}
OPERANDS = {
    "read": (0, "fd, buf, count"),
    "write": (1, "fd, buf, count"),
    "open": (2, "path, flags, mode"),
    "close": (3, "fd"),
    "fcntl": (72, "fd, cmd, arg"),
    "openat": (257, "dfd, path, flags, mode"),
}
HISTORY_FILES = {"verification_runs.dump", "verification_runs.index.pb"}
STDLIB_ARCHIVE = ROOT / "draft/packages/stdlib"
STDLIB_SOURCES = {
    **LINUX_IO,
    "stderr": "82b274493d26bc975456543af8c457404b456a1e6054abe95207c58a263c9e65",
    "close": "8508c0c6631f9b02a4a33a85454599b44b3a0a0ba69659b1b937af95b7609dc8",
    "dispose": "c5a8150dd3cedc57b118bd05ccf800ddfbe32a73f5aff0b76f18ae68eb35d7ac",
    "write": "76aa5e88d18e07ff8ca9c2171c27413f339ed6b9533191f5e12bf5d8e8e35b34",
}
STDLIB_SOURCE_FILES = ("functions.json", "function_signatures.json", "constants.json")
LINUX_ABI = {"abi": "linux-x86_64-sysv", "version": 1}


def require(condition, message):
    """Stop output staging when the replay no longer matches the reviewed inputs."""
    if not condition:
        raise ValueError(message)


def linux_function(package, name, signature, source):
    """Scope the implementation and selected binding together."""
    operations = public_function(package, name, signature, source)
    operations[0] |= TARGET
    operations[-1] |= TARGET
    return operations


def author_builtin(client, reviewed):
    """Recreate the exact reviewed builtin publication through ordinary authoring."""
    operations = [PLAIN, *linux_function("builtin", "syscall", SIGNATURE, BODY)]
    for name, signature in WRAPPERS:
        source = f"{{ builtin__{name}() }}"
        if name == "trap":
            operations.extend(public_function("builtin", name, signature, source))
        else:
            operations.extend(linux_function("builtin", name, signature, source))
    staged = apply(client, create(client, "builtin"), "author-builtin", operations)
    result = publish(client, staged)
    require(result["version_hash"] == reviewed["selected_builtin_version"]
            and staged["identities"]["syscall"] == reviewed["selected_builtin_implementation"]
            and result["imports"] == {}, "authored builtin differs from the reviewed publication")
    return result


def author_syscalls(client, builtin, review, seek_review, *, metadata=None):
    """Publish the reviewed returning wrappers and check each conditional premise."""
    staged = apply(client, create(client, "syscalls"), "retain-builtin", [
        PLAIN,
        {"op": "put_import", "library": "builtin", "type": "native_package", "version": builtin["version_hash"]},
        {"op": "put_interface", "id": "raw", "name": "builtin.syscall",
         "signature": SIGNATURE, "public_contract": local("plain")},
    ])
    transfers = {name: row["unified_candidate"] for name, row in review["transfers"].items()}
    reviewed = transfers | review["descriptors"]
    require(set(reviewed) == set(OPERANDS), "reviewed Linux operation membership differs")
    seek = seek_review["wrapper"]
    require(seek_review["builtin"]["version_hash"] == builtin["version_hash"]
            and seek_review["builtin"]["imports"] == builtin["imports"], "lseek requires the exact raw publication")
    for name, signature, source in (
        ("wrong_offset", seek["signature"].replace("offset: I64", "offset: U64"),
         "{ builtin::syscall(8, fd, offset, whence) }"),
        ("wrong_number", seek["signature"], "{ builtin::syscall(9, fd, offset, whence) }"),
        ("wrong_selector", seek["signature"], "{ builtin::syscall(8, whence, offset, fd) }"),
    ):
        refused = apply(client, staged, name, [PLAIN, *linux_function("syscalls", name, signature, source)], succeeds=False)
        require(refused["code"] in ("InvalidArguments", "ValidationFailed"), f"wrong lseek body reached staging: {refused}")
    require(client.call("inspect_workspace", {"workspace_id": staged["workspace_id"]})["revision"] == staged["revision"],
            "a rejected lseek body changed the workspace")
    operations = [PLAIN]
    for name, (number, args) in OPERANDS.items():
        operations.extend(linux_function(
            "syscalls", name, reviewed[name]["signature"], f"{{ builtin::syscall({number}, {args}) }}",
        ))
    operations.extend(linux_function("syscalls", "lseek", seek["signature"], "{ builtin::syscall(8, fd, offset, whence) }"))
    extra = METADATA if metadata is not None else {}
    for name, (number, args) in extra.items():
        wrapper = metadata["wrappers"][name]
        operations.extend(linux_function("syscalls", name, wrapper["signature"],
                                         f"{{ builtin::syscall({number}, {args}) }}"))
    staged = apply(client, staged, "author-syscalls", operations)
    checked = client.call("verify_workspace", scope(staged))["report"]
    require(checked["ok"] and checked["report"]["status"] == "ASSUMPTIONS_RECORDED",
            "the Linux syscall wrappers require their recorded primitive assumptions")
    evidence = checked["report"]["ordinary_transfers"]
    identities = {}
    for name in (*OPERANDS, "lseek", *extra):
        implementation = staged["identities"][name]
        checked_call = evidence[implementation]
        correspondence = checked_call["correspondence"]
        if name in extra:
            wrapper = metadata["wrappers"][name]
            comparison = wrapper["comparison"]["impl_hash"]
            catalog = metadata["catalog"]["digest"]
            obligation = wrapper["ordinary"]["primitive_obligation"]
            fact, = (rule["predicate"]["syscall_boundary"] for rule in metadata["catalog"]["contract_rules"].values()
                     if rule["predicate"]["syscall_boundary"]["implementation_hash"] == comparison)
            require(implementation == wrapper["ordinary"]["impl_hash"]
                    and staged["identities"][name + "_api"] == wrapper["interface_hash"]
                    and checked_call["obligation_hash"] == obligation["obligation_hash"]
                    and correspondence["verification_context_hash"] == obligation["verification_context_hash"]
                    and correspondence["conditional_metadata"] == {
                        "assumptions": fact["assumptions"], "rule": fact["entry"], "frame": metadata["frame"],
                    }, f"{name}: wrong ABI, primitive edge or metadata premise")
        elif name == "lseek":
            catalog = seek_review["candidate_catalog"]["digest"]
            comparison = seek["comparison"]["impl_hash"]
            primitive_obligation = seek["ordinary"]["primitive_obligation"]
            require(implementation == seek["ordinary"]["impl_hash"]
                    and staged["identities"]["lseek_api"] == seek["interface_hash"]
                    and checked_call["obligation_hash"] == primitive_obligation["obligation_hash"]
                    and correspondence["verification_context_hash"] == primitive_obligation["verification_context_hash"],
                    "lseek changed the reviewed implementation, interface or primitive edge")
            seek_rule, = seek_review["candidate_catalog"]["contract_rules"].values()
            source = seek_rule["predicate"]["syscall_boundary"]
            require(correspondence["conditional_seek"] == {
                "historical_rule_hash": seek_review["historical"]["rule"]["ruleHash"],
                "assumptions": source["assumptions"], "rule": source["entry"],
            }, "lseek changed the conditional kernel premise")
        else:
            catalog = review["proposed_catalog" if name in transfers else "descriptor_catalog"]["digest"]
            comparison = reviewed[name]["implementation_hash"]
        require(checked_call["status"] == "CONDITIONAL"
                and correspondence["catalog_digest"] == catalog
                and correspondence["reviewed_implementation_hash"] == comparison,
                f"{name}: missing exact conditional correspondence")
        identities[name] = {
            "status": checked_call["status"],
            "implementation_hash": implementation,
            "interface_hash": staged["identities"][f"{name}_api"],
            "obligation_hash": checked_call["obligation_hash"],
            "primitive_contract_hash": checked_call["primitive_contract_hash"],
            "query_hash": checked_call["query_hash"],
        }
    return publish(client, staged), identities


def check_named_syscalls(client, implementations):
    """Check decoded named text and the original seven-word ordinary calls."""
    functions = client.call("inspect_spg", {"package_name": "syscalls", "mode": "raw"})["tables"]["functions"]
    checked = {}
    transfers = {"read": "exclusive", "write": "shared"}
    extra = METADATA if METADATA.keys() & implementations.keys() else {}
    for name, (number, args) in (OPERANDS | {"lseek": (8, "fd, offset, whence")} | extra).items():
        implementation = implementations[name]["implementation_hash"]
        row = functions[implementation]
        source = f"{{ builtin::syscall({number}, {args}) }}"
        require(row.get("canonicalTextVersion") == 1 and row.get("canonicalBody") == source,
                f"{name}: expected the exact versioned named syscall text")
        semantic = row["semanticBody"]
        statement, = semantic["body"]["statements"]
        call = statement["value"]
        parameter_count = len(args.split(", "))
        words = [{"kind": "integer", "ty": "usize", "value": str(number)},
                 *({"kind": "binding", "id": index} for index in range(parameter_count)),
                 *({"kind": "integer", "ty": "usize", "value": "0"} for _ in range(6 - parameter_count))]
        require(statement["kind"] == "return" and call["kind"] == "package_call"
                and call["arguments"] == words and row["adapterReference"] == call["reference"],
                f"{name}: named syscall changed the ordinary call")
        if name in extra:
            require(call["signature"]["abi_operands"][2] == {"kind": "stat_output_address"}
                    and semantic["body"]["parameters"][1] == "ScopedStatOutput",
                    f"{name}: missing fixed output loan")
        if name in transfers:
            require(call["signature"]["abi_operands"][2] == {
                "kind": "buffer_address", "extent_operand": 3, "role": transfers[name],
            }, f"{name}: named transfer changed the buffer role and count")
        require(row["bodyHash"] == digest("llmlang-semantic-ast/v1", semantic),
                f"{name}: named syscall changed the body identity")
        checked[name] = {"implementation_hash": implementation, "body_hash": row["bodyHash"]}
    return checked


def record_layout(pin):
    """Declare the default selected target layout and derive its nominal type."""
    return [
        {"op": "put_structure_layout", "id": "layout", "structure": pin,
         "target_abi_profile": LINUX_ABI, "fields": []},
        {"op": "put_structure_type", "id": "record_type", "layout": local("layout")},
    ]


def author_stdio(client, syscalls, review):
    """Rekey the archived File, cleanup and Linux stdio bodies through ordinary authoring."""
    sources = {name: json.loads((STDLIB_ARCHIVE / name).read_text(encoding="utf-8"))
               for name in STDLIB_SOURCE_FILES}
    functions = {row["implHash"]: row for row in sources["functions.json"]}
    signatures = {row["functionSignatureHash"]: row["functionSignatureContent"]
                  for row in sources["function_signatures.json"]}
    constants = {row["name"]: row for row in sources["constants.json"]}
    enum_names = ("FileAccess", "IoError", "ReadOutcome")
    prepare = [
        PLAIN,
        {"op": "put_contract", "id": "prefix",
         "rules": [{"kind": "ensures", "predicate": "read_writes_prefix(dst)"}]},
        {"op": "put_import", "library": "syscalls", "type": "native_package",
         "version": syscalls["version_hash"]},
    ]
    for name in ("read", "write", "close", "fcntl"):
        candidates = review["transfers"] if name in ("read", "write") else review["descriptors"]
        candidate = candidates[name]
        signature = candidate.get("unified_candidate", candidate)["signature"]
        prepare.append({"op": "put_interface", "id": f"{name}_syscall",
                        "name": f"syscalls.{name}", "signature": signature,
                        "public_contract": local("plain")})
    for name in enum_names:
        declaration = constants[f"stdlib.{name}"]["canonicalDeclaration"]["enumeration"]
        prepare.append({"op": "put_enum", "id": name, "name": f"stdlib.{name}",
                        "copy_policy": "copyable",
                        "variants": [{"payload": [], **variant} for variant in declaration["variants"]]})
    staged = apply(client, create(client, "stdlib"), "stdio-prototypes", prepare)
    declarations = staged["identities"]
    aliases = {constants[f"stdlib.{name}"]["constantHash"]: declarations[name] for name in enum_names}
    require(all(prior == current for prior, current in aliases.items()),
            "the selected stdlib enum declaration differs from the archived type")
    staged = apply(client, staged, "stdio-records", [
        {"op": "put_structure", "id": "File", "name": "stdlib.File", "parents": [],
         "copy_policy": "forbidden", "cleanup": "dispose",
         "resource": {"field": "fd", "profile": "linux_file_descriptor"},
         "fields": [{"name": "fd", "type": "I32"},
                    {"name": "access", "type": {"constant_hash": declarations["FileAccess"]}}]},
        {"op": "put_structure", "id": "TransferError", "name": "stdlib.TransferError", "parents": [],
         "copy_policy": "copyable",
         "fields": [{"name": "cause", "type": {"constant_hash": declarations["IoError"]}},
                    {"name": "transferred", "type": "U64"}]},
    ])
    file, error = (staged["identities"][name] for name in ("File", "TransferError"))
    aliases.update({LINUX_FILE: file, TRANSFER_ERROR: error})

    def function(name):
        """Apply only the derived nominal pins and active size spelling to the archived source."""
        row = functions[STDLIB_SOURCES[name]]
        require((row["arch"], row["os"]) == ("x86_64", "linux"),
                f"{name}: archived stdio target differs")
        signature = signatures[row["functionSignatureHash"]]
        source = row["canonicalBody"]
        for old, current in aliases.items():
            signature = signature.replace(old, current)
            source = source.replace(old, current)
        # The reviewed templates have exactly one size cast and no size
        # signatures. Never rewrite identifier substrings or other source.
        if name == "write_all":
            cast = "transferred as Usize .."
            require(source.count(cast) == 1, "write_all: archived size cast differs")
            source = source.replace(cast, "transferred as USize ..")
        require("Usize" not in signature and "Usize" not in source,
                f"{name}: unreviewed historical size spelling")
        operations = linux_function("stdlib", name, signature, source)
        operations[1]["name"] = f"stdlib.File.{name}" if name == "dispose" else f"stdlib.io.{name}"
        contract = declarations["prefix" if name == "read" else "plain"]
        operations[0]["provided_contract"] = contract
        operations[1]["public_contract"] = contract
        return operations

    staged = apply(client, staged, "stdio-file-layout", record_layout(file))
    staged = apply(client, staged, "stdio-cleanup", [
        {"op": "bind_structure_type", "name": "stdlib.File", "target_abi_profile": LINUX_ABI,
         "chosen_type": staged["identities"]["record_type"], "expected_type": None},
        *function("dispose"),
    ])
    staged = apply(client, staged, "stdio-transfer-bindings", [
        operation for name in ("stdin", "stdout", "stderr", "read", "write", "close")
        for operation in function(name)
    ])
    staged = apply(client, staged, "stdio-write-all", [*record_layout(error), *function("write_all")])
    report = client.call("verify_workspace", scope(staged))["report"]
    require(report["ok"] and all(report["report"].get(key) == status for key, status in {
        "file_cleanup_native_source": "CHECKED",
        "file_acquisition_native_source": "CHECKED_CONDITIONAL",
        "file_read_native_source": "CHECKED_CONDITIONAL",
        "file_write_native_source": "CHECKED_CONDITIONAL",
        "file_write_all_native_source": "CHECKED_CONDITIONAL",
        "file_close_native_source": "CHECKED_CONDITIONAL",
    }.items()), f"stdio requires acquisition, transfer and cleanup checks: {report}")
    return publish(client, staged)


def build(client, publication, optimize, expected=None):
    """Use exact publication and native build pins for one optimization level."""
    args = {
        "package_name": publication["package_name"], "target": "linux-x86_64", "optimize": optimize,
        "expected_version_hash": publication["version_hash"], "expected_imports": publication["imports"],
    }
    if expected is not None:
        args["expected_build_inputs"] = expected
    return client.call("build_package", args)


def archive_files(path):
    """Hash the complete archive file set for independent authoring comparison."""
    return {
        p.relative_to(path).as_posix(): hashlib.sha256(p.read_bytes()).hexdigest()
        for p in sorted(path.rglob("*")) if p.is_file()
    }


def check_stdio_exports(exports, *, include_file_seek=False):
    """Require the staged Linux stream and transfer exports with private cleanup."""
    expected = {f"stdlib.io.{name}" for name in STDLIB_SOURCES if name != "dispose"}
    if include_file_seek:
        expected.add("stdlib.io.seek")
    require(set(exports) == expected, "regenerated Linux stdio exports differ")


def compile_witness(work, built, level, name, program):
    """Link a native consumer against the exact restored Rust library."""
    source = work / f"{name}-{level}.rs"
    executable = source.with_suffix("")
    library = work / f"librestored_{name}_{level}.rlib"
    shutil.copyfile(built["artifact"], library)
    source.write_text(program, encoding="utf-8")
    compiled = subprocess.run([
        os.environ.get("RUSTC", "rustc"), "--edition=2021", "--target", "x86_64-unknown-linux-gnu",
        "-C", f"opt-level={level[1:]}", str(source), "--extern", f"restored={library}",
        "-o", str(executable),
    ], capture_output=True, timeout=60)
    require(compiled.returncode == 0, f"{level}: {name} witness compilation failed: {compiled.stderr!r}")
    return executable


def observe_lseek(work, built, level):
    """Check bounded kernel outcomes and the shared open-file description."""
    lseek = built["exports"]["syscalls.lseek"]
    executable = compile_witness(work, built, level, "lseek", f"""
use restored::{lseek} as lseek;
use std::fs::OpenOptions;
use std::io::{{Seek, SeekFrom, Write}};
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixStream;

fn main() {{
    let path = std::env::args_os().nth(1).unwrap();
    let mut file = OpenOptions::new().create_new(true).read(true).write(true).open(path).unwrap();
    file.write_all(b"01234567").unwrap();
    let mut alias = file.try_clone().unwrap();
    let fd = file.as_raw_fd() as u32;
    let set = lseek(fd, 3, 0).unwrap();
    let shared = alias.stream_position().unwrap();
    let current = lseek(fd, -2, 1).unwrap();
    let end = lseek(fd, -1, 2).unwrap();
    let beyond = lseek(fd, 64, 0).unwrap();
    assert_eq!(alias.seek(SeekFrom::Current(0)).unwrap(), 64);
    let size = file.metadata().unwrap().len();
    let negative = lseek(fd, -1, 0).unwrap();
    let minimum = lseek(fd, i64::MIN, 1).unwrap();
    let invalid_whence = lseek(fd, 0, 99).unwrap();
    assert_eq!(alias.stream_position().unwrap(), 64);
    let invalid_fd = lseek(u32::MAX, 0, 0).unwrap();
    let (socket, _peer) = UnixStream::pair().unwrap();
    let unseekable = lseek(socket.as_raw_fd() as u32, 0, 0).unwrap();
    println!("{{:?}}", [set, shared as i64, current, end, beyond, size as i64,
        negative, minimum, invalid_whence, invalid_fd, unseekable]);
}}
""")
    observed = subprocess.run([executable, work / f"seek-file-{level}"], capture_output=True, timeout=15)
    require((observed.returncode, observed.stderr) == (0, b""), f"{level}: lseek witness failed: {observed}")
    expected = {"set": 3, "shared_position": 3, "current_negative": 1, "end_negative": 7,
                "past_end": 64, "size": 8, "negative_result": -22, "minimum_offset": -22,
                "invalid_whence": -22, "invalid_fd": -9, "socket": -29}
    returns = json.loads(observed.stdout)
    require(returns == list(expected.values()), f"{level}: lseek observations differ: {returns}")
    return dict(zip(expected, returns, strict=True))


def observe_stderr(work, built, level):
    """Exercise stderr acquisition and consuming close in the restored library."""
    exports = built["exports"]
    stderr, write_all, close = (exports[f"stdlib.io.{name}"] for name in ("stderr", "write_all", "close"))
    message = "restored Linux stderr\n"
    executable = compile_witness(work, built, level, "stderr", f"""
use restored::{{{stderr} as stderr, {write_all} as write_all, {close} as close}};
extern "C" {{ fn fcntl(fd: i32, command: i32, ...) -> i32; }}

fn descriptor_flags(fd: i32) -> i32 {{
    const F_GETFD: i32 = 1;
    unsafe {{ fcntl(fd, F_GETFD) }}
}}

fn main() {{
    const STDERR: i32 = 2;
    const FD_CLOEXEC: i32 = 1;
    const EBADF: i32 = 9;
    let original_flags = descriptor_flags(STDERR);
    assert!(original_flags >= 0);
    if std::env::args().nth(1).as_deref() == Some("read-only") {{
        assert!(stderr().unwrap().is_err());
    }} else {{
        let mut output = stderr().unwrap().unwrap();
        let fd = output.__llmlang_resource_get() as i32;
        assert!(fd > STDERR);
        assert_eq!(descriptor_flags(fd), FD_CLOEXEC);
        assert!(write_all(&mut output, b{json.dumps(message)}).unwrap().is_ok());
        close(output).unwrap().unwrap();
        assert_eq!(descriptor_flags(fd), -1);
        assert_eq!(std::io::Error::last_os_error().raw_os_error(), Some(EBADF));
    }}
    assert_eq!(descriptor_flags(STDERR), original_flags);
}}
""")
    written = subprocess.run([executable], capture_output=True, timeout=15)
    require((written.returncode, written.stdout, written.stderr) == (0, b"", message.encode()),
            f"{level}: restored stderr capture differs: {written}")
    with open(os.devnull, "rb") as read_only:
        refused = subprocess.run([executable, "read-only"], stdout=subprocess.PIPE, stderr=read_only, timeout=15)
    require((refused.returncode, refused.stdout) == (0, b""),
            f"{level}: restored stderr accepted a read-only descriptor: {refused}")
    return {
        "captured_stderr": {"status": written.returncode, "bytes_hex": written.stderr.hex()},
        "read_only_stderr": {"status": refused.returncode, "acquisition_refused": True},
        "owned_close": {"duplicate_closed": True, "original_stderr_open": True},
    }


def author(server, state, store, archives, review, seek_review, *, include_file_seek=False):
    """Author the three packages and return their selected identities and build inputs."""
    with session(server, state, store) as client:
        builtin = author_builtin(client, review["descriptor_catalog"])
        syscalls, implementations = author_syscalls(client, builtin, review, seek_review)
        stdlib = author_stdio(client, syscalls, review)
        publications = {}
        result = {"publications": publications, "syscall_implementations": implementations}
        result["named_syscall_records"] = check_named_syscalls(client, implementations)
        if include_file_seek:
            stdlib, implementation, query_hash = author_file_seek(client, seek_review)
            require(stdlib["imports"] == {"syscalls:native_package": syscalls["version_hash"]},
                    "File seek changed the exact stdlib dependency")
            result["file_seek"] = {"implementation_hash": implementation, "query_hash": query_hash,
                                   "status": "CHECKED_CONDITIONAL"}
        history = {}
        for package in (builtin, syscalls, stdlib):
            name = package["package_name"]
            archive = archives / name
            shutil.copytree(package["package_path"], archive)
            builds = {level: build(client, package, level == "O3") for level in ("O0", "O3")}
            receipts = {level: result["build_inputs"] for level, result in builds.items()}
            exports = builds["O0"]["exports"]
            require(builds["O3"]["exports"] == exports, f"{name}: optimization changed selected exports")
            if name == "stdlib":
                check_stdio_exports(exports, include_file_seek=include_file_seek)
                if include_file_seek:
                    for built in builds.values():
                        check_file_seek_binding(built, stdlib, implementation, implementations["lseek"])
            files = archive_files(archive)
            history[name] = {filename: files.pop(filename) for filename in sorted(HISTORY_FILES)}
            publications[name] = {
                "package_name": name, "version_hash": package["version_hash"], "imports": package["imports"],
                "archive_files": files, "build_inputs": receipts, "exports": exports,
            }
        return result, history


def replay(server, state, store, paths, receipt):
    """Import the generated bytes into an empty catalog and replay every native receipt."""
    observations = {level: {} for level in ("O0", "O3")}
    witness = state.parent / f"{store}-stdio-witness"
    witness.mkdir()
    with session(server, state, store) as client:
        require(client.call("inspect_spg", {})["packages"] == [], "cold catalog already contains a publication")
        for name in ("syscalls", "stdlib"):
            refused = client.call("import_package", {"path": str(paths[name])}, succeeds=False)
            require(refused["code"] == "MissingDependency", f"cold {name} import accepted a missing dependency")
        for name in ("builtin", "syscalls", "stdlib"):
            publication = receipt["publications"][name]
            restored = client.call("import_package", {"path": str(paths[name])})
            require(all(restored[key] == publication[key] for key in ("version_hash", "imports")),
                    f"{name}: cold import changed publication inputs")
            if name == "syscalls":
                require(check_named_syscalls(client, receipt["syscall_implementations"])
                        == receipt["named_syscall_records"], "cold named syscall records changed")
            for level, recorded in publication["build_inputs"].items():
                built = build(client, publication, level == "O3", recorded)
                require(built["build_inputs"] == recorded, f"{name}: cold {level} receipt changed")
                require(built["exports"] == publication["exports"], f"{name}: cold {level} exports changed")
                if name == "syscalls":
                    observations[level]["lseek"] = observe_lseek(witness, built, level)
                if name == "stdlib":
                    observations[level].update(observe_stderr(witness, built, level))
                    if "file_seek" in receipt:
                        check_file_seek_binding(built, publication, receipt["file_seek"]["implementation_hash"],
                                                receipt["syscall_implementations"]["lseek"])
                        observe_file_seek(witness / f"file-seek-{level}", int(level[1:]), built)
                        observations[level]["file_seek"] = {"regular_file": "matched", "socket": "matched"}
    return observations


def regenerate(server, output, *, include_file_seek=False):
    """Compare publication bytes and replay receipts before exposing the generated archives."""
    require(not include_file_seek or __debug__, "File seek replay requires Python assertions")
    review = json.loads(REVIEW.read_text(encoding="utf-8"))
    seek_review = json.loads(LSEEK_REVIEW.read_text(encoding="utf-8"))
    require(review["target"] == "linux-x86_64", "reviewed Linux target differs")
    require(not output.exists(), f"output already exists: {output}")
    with TemporaryDirectory(dir=output.parent, prefix=".linux-io-") as directory:
        work = Path(directory)
        generated = work / "generated"
        first, file_history = author(server, work / "file-author", "file", generated / "packages", review, seek_review,
                                     include_file_seek=include_file_seek)
        second, sqlite_history = author(server, work / "sqlite-author", "sqlite", work / "second-packages", review,
                                         seek_review, include_file_seek=include_file_seek)
        require(first == second, "File and SQLite authoring produced different publication content or build inputs")
        restored = {}
        for name in first["publications"]:
            archive = generated / "packages" / name
            restored[name] = clean_git_package(work / f"{name}-git", {
                "package_name": name, "package_path": archive,
            })
            require(archive_files(restored[name]) == archive_files(archive), f"{name}: Git changed package bytes")
        native = {store: replay(server, work / f"{store}-cold", store, restored, first)
                  for store in ("file", "sqlite")}
        require(native["file"]["O0"] == native["file"]["O3"] == native["sqlite"]["O0"] == native["sqlite"]["O3"],
                "cold Linux I/O observations differ by backend or optimization")
        first["schema"] = "llmlang-linux-io-regeneration/v2"
        first["target"] = TARGET
        first["review_sha256"] = hashlib.sha256(REVIEW.read_bytes()).hexdigest()
        first["lseek_review_sha256"] = hashlib.sha256(LSEEK_REVIEW.read_bytes()).hexdigest()
        first["stdlib_source_sha256"] = {
            name: hashlib.sha256((STDLIB_ARCHIVE / name).read_bytes()).hexdigest()
            for name in STDLIB_SOURCE_FILES
        }
        first["recipe_sha256"] = hashlib.sha256(Path(__file__).read_bytes()).hexdigest()
        first["server_sha256"] = hashlib.sha256(server.read_bytes()).hexdigest()
        first["archive_authoring_history"] = {"file": file_history, "sqlite": sqlite_history}
        first["runtime_observations"] = native
        (generated / "replay.json").write_text(json.dumps(first, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        generated.rename(output)
    for name, publication in first["publications"].items():
        print(f"{name} {publication['version_hash']}")
    print(f"Restored File and SQLite build receipts from clean Git. Output {output}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path, help="current llmlang-server built with unified-conformance")
    parser.add_argument("output", type=Path, help="new directory for the reviewed Linux archives and receipts")
    parser.add_argument("--include-file-seek", action="store_true", help="publish and replay the checked Linux File.seek caller")
    args = parser.parse_args()
    regenerate(args.server.resolve(strict=True), args.output.resolve(), include_file_seek=args.include_file_seek)
