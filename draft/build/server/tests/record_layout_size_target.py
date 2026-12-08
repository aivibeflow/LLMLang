"""Check that record size queries agree with a separate C compiler."""

import os
from pathlib import Path
import subprocess

from associated_operations_target import EDITION, PLAIN, function, publish_as, version
from mcp_e2e import apply_request, local, scope, server, shutdown_suite_daemons
from run_timing import step


def check_record_layout_size(executable, root):
    owner = "record_layout_size"
    record = f"{owner}.Padded"
    fields = [{"name": "first", "type": "U8"}, {"name": "second", "type": "U32"}]
    query = f"{{ return size_of::<record::{owner}::Padded>(); }}"
    cases = [
        ("exact", 8, "x86_64", "linux", "VERIFIED"),
        ("portable", 8, "", "", "UNSUPPORTED"),
        ("os-only", 8, "", "linux", "UNSUPPORTED"),
        ("arch-only", 8, "x86_64", "", "UNSUPPORTED"),
        ("wrong-value", 5, "x86_64", "linux", "REJECTED"),
    ]
    # Warm a proof receipt for the exact size before submitting the same
    # source and goal under insufficient scopes.
    for version_name, size, arch, platform, status in cases:
        with server(executable, root) as client:
            workspace = client.call("create_package", {"name": owner, "language_version": EDITION})
            candidate = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "record", [
                version(version_name), PLAIN,
                {"op": "put_structure", "id": "record", "name": record, "parents": [], "fields": fields,
                 "copy_policy": "copyable"},
                {"op": "bind_structure", "name": record, "structure": local("record"),
                 "expected_structure": None},
                {"op": "put_contract", "id": "contract", "rules": [
                    {"kind": "ensures", "predicate": f"result == {size}"},
                ]},
                {**function("size", "() -> U64", query, local("contract")), "arch": arch, "os": platform},
                publish_as("size", contract=local("contract"))[0],
                {**publish_as("size", contract=local("contract"))[1], "arch": arch, "os": platform},
            ]))
            report = client.call("verify_workspace", scope(candidate))["report"]["report"]
            assert report["status"] == status, report
            if status != "VERIFIED":
                if status == "UNSUPPORTED":
                    premise, = report["unsupported"]
                    assert premise["kind"] == "platform_premise", premise
                    assert "System V record layout" in premise["reason"], premise
                refused = client.call("commit_workspace", scope(candidate), succeeds=False)
                assert refused["code"] == "VerificationFailed", refused
                assert refused["verification"]["report"]["report"]["status"] == status, refused
            else:
                package = client.call("commit_workspace", scope(candidate))
                published = Path(package["package_path"])
                historical_runs = (published / "verification_runs.dump").read_bytes()
    assert (published / "verification_runs.dump").read_bytes() == historical_runs
    with server(executable, root) as client:
        for version_name, arch, platform in [("portable-linux", "", "linux"), ("portable-aarch64", "aarch64", "")]:
            workspace = client.call("create_package", {"name": owner, "language_version": EDITION})
            interface, binding = publish_as("portable", contract=local("contract"))
            candidate = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "portable", [
                version(version_name),
                {"op": "put_contract", "id": "contract", "rules": [
                    {"kind": "ensures", "predicate": "result == 8"},
                ]},
                {**function("portable", "() -> U64", "{ return 8u64; }", local("contract")),
                 "arch": arch, "os": platform},
                interface, {**binding, "arch": arch, "os": platform},
            ]))
            report = client.call("verify_workspace", scope(candidate))["report"]["report"]
            assert report["status"] == "VERIFIED", report
            if version_name == "portable-aarch64":
                assert report["reused_obligations"] == 2, report
            client.call("commit_workspace", scope(candidate))
    with server(executable, root) as client:
        loaded = client.call("import_package", {"path": package["package_path"]})
        build = client.call("build_package", {
            "snapshot_id": loaded["snapshot_id"], "target": "linux-x86_64",
        })
    source = root / "record-layout-size.rs"
    program = root / "record-layout-size"
    c_source = root / "record-layout-size.c"
    c_program = root / "record-layout-size-c"
    export = build["exports"][f"{owner}.size"]
    source.write_text(f'fn main() {{ println!("{{}}", llmlang_native::{export}().unwrap()); }}\n')
    c_source.write_text('''#include <stdint.h>
#include <stdio.h>
struct Padded { uint8_t first; uint32_t second; };
int main(void) { printf("%zu\\n", sizeof(struct Padded)); }
''')
    with step("compiler", "size_of record layout probe rustc"):
        subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021", source,
                        "--extern", f"llmlang_native={build['artifact']}", "-o", program],
                       check=True, timeout=30)
    with step("compiler", "size_of record layout probe cc"):
        subprocess.run(["cc", "-std=c17", "-Wall", "-Wextra", "-Werror", c_source, "-o", c_program],
                       check=True, timeout=30)
    with step("scenario", "compare LLMLang and C record sizes"):
        assert subprocess.check_output([program], timeout=10) == subprocess.check_output([c_program], timeout=10)

if __name__ == "__main__":
    import sys
    from tempfile import TemporaryDirectory

    with TemporaryDirectory() as directory:
        try:
            check_record_layout_size(sys.argv[1], Path(directory))
        finally:
            shutdown_suite_daemons()
