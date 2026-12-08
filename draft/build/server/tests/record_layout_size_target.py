"""Check that record size queries agree with a separate C compiler."""

import os
import subprocess

from associated_operations_target import EDITION, PLAIN, function, publish_as, version
from mcp_e2e import apply_request, local, scope, server
from run_timing import step


def check_record_layout_size(executable, root):
    # The author loop and the build block share the suite catalog. The size-5
    # author commit is rejected, so only the size-8 run publishes the package
    # and the versions cannot collide.
    owner = "record_layout_size"
    record = f"{owner}.Padded"
    fields = [{"name": "first", "type": "U8"}, {"name": "second", "type": "U32"}]
    query = f"{{ return size_of::<record::{owner}::Padded>(); }}"
    for size in (5, 8):
        with server(executable, root) as client:
            workspace = client.call("create_package", {"name": owner, "language_version": EDITION})
            candidate = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "record", [
                version("1"), PLAIN,
                {"op": "put_structure", "id": "record", "name": record, "parents": [], "fields": fields,
                 "copy_policy": "copyable"},
                {"op": "bind_structure", "name": record, "structure": local("record"),
                 "expected_structure": None},
                {"op": "put_contract", "id": "contract", "rules": [
                    {"kind": "ensures", "predicate": f"result == {size}"},
                ]},
                function("size", "() -> U64", query, local("contract")),
                *publish_as("size", contract=local("contract")),
            ]))
            report = client.call("verify_workspace", scope(candidate))["report"]["report"]
            if size == 5:
                assert report["status"] == "REJECTED", report
                client.call("commit_workspace", scope(candidate), succeeds=False)
            else:
                assert report["status"] == "VERIFIED", report
                package = client.call("commit_workspace", scope(candidate))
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
