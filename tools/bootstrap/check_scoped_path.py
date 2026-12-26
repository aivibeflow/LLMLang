"""Independent selected constructor replay and private, unchecked lifetime witness."""
from pathlib import Path
import re
import subprocess

from active_linux_open_acquisition_e2e import compile_rust
from check_linux_loans import check_digest
import current_linux_examples as group
from unified_cycle_e2e import publish, verify

io = group.io
PATH = "7b18c96da9b46d827de4ef40b31042a5843dae91f000d484b95583c597901c0b"


def check(path, main, links, participants):
    check_digest("adr060/private-path/v1", path)
    assert path["entry"] == main and path["status"] == "PRIVATE_SOURCE_ONLY"
    assert path["element_bits"] == 8 and path["bytes"] == list(b"input\0")
    assert path["constructor"] == PATH and PATH in participants[path["open"]]["calls"]
    assert path["item"] == participants[path["open"]]["item"]
    assert ".as_bytes_with_nul" in participants[path["open"]]["runtime_sites"]
    for name in ("openat", "stat"):
        assert [path["open"], "syscalls." + name, path[name]] in links


def verify_constructor(c, ws, path):
    report = verify(c, ws)["report"]["report"]
    original = report["file_open"][path["open"]]
    check_digest("llmlang-linux-file-open/v1", original)
    assert original["status"] == "CHECKED_CONDITIONAL"
    assert original["query_hash"] == path["original_query"] != path["query_hash"]
    assert "reserved" not in original["rust"] and PATH in original["rust"]
    checks = [r for r in report["sequence_checks"] if r["implementation_hash"] == PATH]
    assert len(checks) == 3 and all(r["status"] == "VERIFIED" and r["predicate"] == "owns_c_string(input)"
                                    for r in checks)
    assert {r["kind"] for r in checks} == {"body_conformance", "public_refinement", "call_refinement"}
    assert [r["caller_impl_hash"] for r in checks if "caller_impl_hash" in r] == [path["open"]]
    return dict(package_status=report["status"], checks=checks)


def author(c, work, path):
    ws = c.call("open_workspace", {"package_name": "stdlib"})
    row = group.package_tables(c, "stdlib")["functions"][PATH]
    fn = io.linux_function("stdlib", "cstring_from_bytes", "(input: ByteSlice) -> CStringResult",
                           row["canonicalBody"])[0]
    fn["provided_contract"] = row["providedContractHash"]
    for old, new in (("& [0u8]", "&[1u8]"), ("slice :: len (input) + 1", "slice::len(input)"),
                     ("stdlib :: first_byte (input , 0u8)", "stdlib::first_byte(input, 1u8)")):
        assert old in fn["canonical_body"]
        changed = dict(fn, canonical_body=fn["canonical_body"].replace(old, new))
        refusal = io.apply(c, ws, "changed-" + str(len(old)), [changed], succeeds=False)
        assert refusal["code"] == "ValidationFailed", refusal
    edited = io.apply(c, ws, "same-constructor", [fn])
    assert edited["identities"]["cstring_from_bytes"] == PATH
    result = verify_constructor(c, edited, path)
    pub = publish(c, edited)
    assert pub["version_hash"] == group.VERSIONS["stdlib"]
    return io.clean_git_package(work / "git-constructor", pub), result


def observe(c, folder, level, graph, path):
    folder.mkdir(parents=True)
    libs = {name: io.build(c, graph[name], bool(level)) for name in ("syscalls", "stdlib")}
    for name, key in (("syscalls", "openat"), ("stdlib", "constructor")):
        lib = libs[name]
        assert lib["verification_status"] == "unchecked"
        assert path[key] in {b["impl_hash"] for b in lib["build_inputs"]["bindings"]}
    calls = libs["syscalls"]["exports"]
    bridge = folder / "providers.rs"
    bridge.write_text(f"""
use llmlang_native::{{{calls['syscalls.openat']} as openat, {calls['syscalls.close']} as close}};
use std::ffi::{{c_char, CStr}};
#[no_mangle]
pub unsafe extern "C" fn exact_open(path: *const c_char) -> i64 {{
    openat(-100i32, CStr::from_ptr(path), 524288i32 | 2048i32 | 256i32, 438u16).unwrap()
}}
#[no_mangle]
pub extern "C" fn exact_close(fd: u32) -> i64 {{ close(fd).unwrap() }}
""")
    compile_rust(folder, level, bridge, folder / "libproviders.so", "--crate-type", "cdylib",
                 "--extern", "llmlang_native=" + libs["syscalls"]["artifact"])
    prepared = path["prepared"]
    assert prepared.startswith("{ ") and prepared.endswith(" }")
    error, = set(re.findall(r"Constant_[0-9a-f]{64}", prepared))
    converter = libs["stdlib"]["exports"]["stdlib.cstring_from_bytes"]
    driver = folder / "driver.rs"
    template = Path(__file__).with_name("scoped_path_witness.rs").read_text()
    driver.write_text(f"use llmlang_native::{converter} as selected_convert;\n"
                      + template.replace("CONSTRUCTOR", "llmlang_source_" + PATH)
                      .replace("ERROR", error).replace("// PREPARE", prepared[2:-2]))
    exe = folder / "driver"
    compile_rust(folder, level, driver, exe, "--extern", "llmlang_native=" + libs["stdlib"]["artifact"],
                 "-L", "native=" + str(folder), "-l", "dylib=providers", "-C", f"link-arg=-Wl,-rpath,{folder}")
    subprocess.run([exe], cwd=folder, timeout=15, check=True)
    return dict(status="unchecked", rejected=7, missing=True, opened_and_closed=True)


def summarize(constructor):
    """After exact store and recovery comparisons, omit machine-specific paths."""
    for check in constructor["checks"]:
        fingerprint = check["solver"]["fingerprint"]
        mapped = fingerprint.pop("mapped_files")
        assert mapped[fingerprint.pop("executable")] == fingerprint["executable_digest"]
        fingerprint["mapped_digests"] = sorted(mapped.values())
