"""Check the runtime errno selector across independently linked ELF artifacts."""

import os
from pathlib import Path
import subprocess

from c_import_target import binding, declaration, file_digest, make_archive
from libc_packages import export, publish, publish_package
from mcp_e2e import server


def check_shared_errno(executable, root, python):
    source = Path(__file__).with_name("fixtures") / "shared_errno_callback.c"
    archive = make_archive(root, "shared_errno_callback", source.read_text(), "-O2")
    probe = declaration("probe", "probe_shared_errno", archive)
    probe["signature"] = "(expected: I32, expected_error: I32) -> U64"
    probe["c_import"].pop("signature")

    with server(executable, root / "shared-errno-author", python) as client:
        packages = publish(client.call)
        consumer = publish_package(client.call, "shared_errno", {
            "builtin": packages["builtin"], "libc": packages["libc"],
        }, [
            probe, *binding("probe", target=True),
            *export("observe", "(expected: I32, expected_error: I32) -> U64",
                    "{ shared_errno::probe(expected, expected_error) }"),
            *export("child", "async (expected: I32) -> I64", """{
                let address = shared_errno::observe(0i32, 0i32);
                if address == 0u64 { return -1i64; }
                libc::errno_set(expected + 24i32);
                builtin::task_yield().await;
                if libc::errno_get() != expected + 24i32 { return -2i64; }
                if shared_errno::observe(expected + 24i32, expected) != address { return -3i64; }
                if libc::errno_get() != expected { return -4i64; }
                expected as I64
            }"""),
            *export("main", "() -> ExitStatus", """{
                let slot = unsafe { libc::errno_location() };
                libc::errno_set(87i32);
                if shared_errno::observe(87i32, 0i32) != slot as U64 { return 1; }
                let results = builtin::task_run_pair_i64(shared_errno::child(9i32), shared_errno::child(11i32));
                match results {
                    Some(pair) => { if pair.first != 9i64 || pair.second != 11i64 { return 2; } },
                    None => return 3,
                }
                if unsafe { libc::errno_location() } != slot { return 4; }
                if shared_errno::observe(87i32, 0i32) != slot as U64 { return 5; }
                0
            }"""),
        ])

    with server(executable, root / "shared-errno-fresh", python) as client:
        for package in (*packages.values(), consumer):
            restored = client.call("import_package", {"path": package["package_path"]})
            assert restored["snapshot_id"] == package["snapshot_id"], restored
        for optimize in (False, True):
            target = {"target": "linux-x86_64", "optimize": optimize}
            library = client.call("build_package", {
                **target, "snapshot_id": packages["libc"]["snapshot_id"], "artifact_kind": "c_shared",
            })
            program = client.call("build_package", {
                **target, "snapshot_id": consumer["snapshot_id"],
                "native_archives": {file_digest(archive): str(archive)},
            })
            provider = program["runtime_provider"]
            assert provider == library["runtime_provider"], (program, library)
            assert Path(provider["artifact"]).is_file(), provider
            for output in (library, program):
                dynamic = subprocess.check_output(["readelf", "-d", output["artifact"]], text=True)
                assert f"Shared library: [{provider['soname']}]" in dynamic, dynamic
            subprocess.run([program["artifact"]], check=True, timeout=10,
                           env={**os.environ, "LLMLANG_TEST_LIBC_PATH": library["artifact"]})
