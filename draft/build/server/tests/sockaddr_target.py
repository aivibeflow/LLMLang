"""Verify socket address helpers and compare their output with Linux C ABI."""

import os
import subprocess

from associated_operations_target import EDITION, PLAIN, function, publish_as, version
from linux_net_package import LOOPBACK_BODY, PACKAGE, operations, publish
from mcp_e2e import DRAFT, apply_request, scope, server
from run_timing import step


def check_sockaddr_package(executable, root):
    # All sockaddr blocks share the suite catalog. The negative blocks only
    # apply rejected change sets, so the single linux_net publication cannot
    # collide, and their failure assertions do not depend on an empty catalog.
    for field, before, after in (
        ("family", "2u16", "3u16"),
        ("port", "(port - (port / 256u16) * 256u16) * 256u16 + port / 256u16", "port"),
        ("padding_first", "0u32", "1u32"),
    ):
        body = LOOPBACK_BODY.replace(f"{field}: {before}", f"{field}: {after}")
        with server(executable, root) as client:
            workspace = client.call("create_package", {"name": PACKAGE, "language_version": EDITION})
            candidate = client.call("apply_change_set", apply_request(
                workspace["workspace_id"], 0, "wrong-result", operations(loopback_body=body),
            ))
            rejected = client.call("commit_workspace", scope(candidate), succeeds=False)
            report = rejected["verification"]["report"]["report"]
            assert report["status"] == "REJECTED", report
            check = next(check for check in report["record_result_checks"] if check["kind"] == "body_conformance")
            assert check["result"][field] != check["expected"][field], check

    with server(executable, root) as client:
        workspace = client.call("create_package", {"name": PACKAGE, "language_version": EDITION})
        candidate = client.call("apply_change_set", apply_request(
            workspace["workspace_id"], 0, "wrong-size", operations(size=15),
        ))
        rejected = client.call("commit_workspace", scope(candidate), succeeds=False)
        assert rejected["verification"]["report"]["report"]["status"] == "REJECTED", rejected

    with server(executable, root) as client:
        published = publish(client.call)

    with server(executable, root) as client:
        restored = client.call("import_package", {"path": published["package_path"]})
        assert restored["snapshot_id"] == published["snapshot_id"], restored
        build = client.call("build_package", {
            "snapshot_id": restored["snapshot_id"], "target": "linux-x86_64",
        })
        build_tcp_consumer(client, published)

    constructor = build["exports"][f"{PACKAGE}.sockaddr_in_loopback"]
    size = build["exports"][f"{PACKAGE}.sockaddr_in_size"]
    rust_source = root / "socket-address-rust.rs"
    rust_source.write_text(f'''use std::io::{{self, Write}};
fn main() -> io::Result<()> {{
    let mut output = io::stdout().lock();
    let size = llmlang_native::{size}() as usize;
    for port in 0..=u16::MAX {{
        let address = llmlang_native::{constructor}(port);
        assert_eq!(size, std::mem::size_of_val(&address));
        let bytes = unsafe {{ std::slice::from_raw_parts(std::ptr::from_ref(&address).cast::<u8>(), size) }};
        output.write_all(bytes)?;
    }}
    Ok(())
}}
''')
    c_source = root / "socket-address-c.c"
    c_source.write_text('''#include <arpa/inet.h>
#include <netinet/in.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

int main(void) {
    for (uint32_t port = 0; port <= UINT16_MAX; ++port) {
        struct sockaddr_in address;
        memset(&address, 0, sizeof(address));
        address.sin_family = AF_INET;
        address.sin_port = htons(port);
        address.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
        if (fwrite(&address, sizeof(address), 1, stdout) != 1) return 1;
    }
}
''')
    rust_program = root / "socket-address-rust"
    c_program = root / "socket-address-c"
    with step("compiler", "socket address Rust ABI probe"):
        subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021", rust_source,
                        "--extern", f"llmlang_native={build['artifact']}", "-o", rust_program],
                       check=True, timeout=30)
    with step("compiler", "socket address C ABI probe"):
        subprocess.run(["cc", "-std=c17", "-Wall", "-Wextra", "-Werror", c_source, "-o", c_program],
                       check=True, timeout=30)
    with step("scenario", "compare socket address bytes for every port"):
        assert subprocess.check_output([rust_program], timeout=10) == subprocess.check_output([c_program], timeout=10)


def build_tcp_consumer(client, provider):
    packages = DRAFT / "packages"
    client.call("import_package", {"path": str(packages / "builtin")})
    syscalls = client.call("import_package", {"path": str(packages / "syscalls")})
    workspace = client.call("create_package", {"name": "socket_consumer", "language_version": EDITION})
    body = """{
        let mut addr = linux_net::sockaddr_in_loopback(0u16);
        let mut size = linux_net::sockaddr_in_size() as I32;
        let fd = unsafe { syscalls::socket(2, 1, 0) } as I32;
        if fd < 0 { return 2; }
        let bound = unsafe { syscalls::bind(fd, &mut addr as MutPtr<sockaddr>, size) };
        let named = unsafe { syscalls::getsockname(fd, &mut addr as MutPtr<sockaddr>, &mut size) };
        let closed = unsafe { syscalls::close(fd as U32) };
        if bound == 0 && named == 0 && closed == 0 && size == 16 && addr.port != 0u16 { 0 } else { 3 }
    }"""
    candidate = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "socket", [
        version("1"), PLAIN,
        {"op": "pin_dependency", "name": "syscalls", "version": syscalls["version"], "expected_version": None},
        {"op": "pin_dependency", "name": PACKAGE, "version": provider["version"], "expected_version": None},
        function("main", "() -> ExitStatus", body), *publish_as("main"),
    ]))
    published = client.call("commit_workspace", scope(candidate))
    for optimize in (False, True):
        artifact = client.call("build_package", {
            "snapshot_id": published["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
        })
        with step("scenario", f"bind a Linux IPv4 socket with a package address (optimize={optimize})"):
            subprocess.run([artifact["artifact"]], check=True, timeout=10)
