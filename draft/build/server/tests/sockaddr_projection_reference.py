"""Independently encode and exercise the historical SockaddrIn constructor."""

import argparse
from pathlib import Path
import subprocess
import tempfile

from bootstrap_decimal_reference import binding, integer, return_value
from bootstrap_length_reference import fingerprint
from mcp_e2e import DRAFT, server, shutdown_suite_daemons


RECORD_TYPE = "085edcd51b07aa3bf1a622afd8768b333ee8d478bb7eb54b8ee7d31ada062936"


def constructor_hash():
    def op(operator, left, right):
        return dict(kind="checked_arithmetic", operator=operator, left=left, right=right)

    port = binding(0)
    radix = integer(256, "u16")
    high = op("divide", port, radix)
    low = op("subtract", port, op("multiply", high, radix))
    swapped = op("add", op("multiply", low, radix), high)
    fields = [
        ("family", "u16", integer(2, "u16")),
        ("port", "u16", swapped),
        ("address", "u32", integer(0x0100007F, "u32")),
        ("padding_first", "u32", integer(0, "u32")),
        ("padding_second", "u32", integer(0, "u32")),
    ]
    record = dict(kind="record_literal", type_hash=RECORD_TYPE,
                  fields=[dict(name=name, ty=ty, value=value) for name, ty, value in fields])
    return fingerprint(["u16"], f"Record_{RECORD_TYPE}", return_value(record))


def observe(executable):
    with tempfile.TemporaryDirectory(prefix="llmlang-sockaddr-projection-") as temp:
        root = Path(temp)
        try:
            with server(executable, root) as client:
                imported = client.call("import_package", {"path": str(DRAFT / "packages" / "linux_net")})
                build = client.call("build_package", {
                    "snapshot_id": imported["snapshot_id"], "target": "linux-x86_64",
                })
                constructor = build["exports"]["linux_net.sockaddr_in_loopback"]
                size = build["exports"]["linux_net.sockaddr_in_size"]
                source = root / "observe.rs"
                source.write_text(f"""
use std::io::{{self, Write}};
fn main() -> io::Result<()> {{
    let mut out = io::stdout().lock();
    assert_eq!(llmlang_native::{size}(), 16);
    for port in 0..=u16::MAX {{
        let address = llmlang_native::{constructor}(port);
        assert_eq!(std::mem::size_of_val(&address), 16);
        out.write_all(&address.family.to_le_bytes())?;
        out.write_all(&address.port.to_le_bytes())?;
        out.write_all(&address.address.to_le_bytes())?;
        out.write_all(&address.padding_first.to_le_bytes())?;
        out.write_all(&address.padding_second.to_le_bytes())?;
    }}
    Ok(())
}}
""", encoding="utf-8")
                probe = root / "observe"
                subprocess.run(["rustc", "--edition=2021", source, "--extern",
                                f"llmlang_native={build['artifact']}", "-o", probe],
                               check=True, timeout=30)
                observed = subprocess.check_output([probe], timeout=10)
                expected = b"".join(b"\x02\0" + port.to_bytes(2, "big") + b"\x7f\0\0\x01" + bytes(8)
                                    for port in range(1 << 16))
                assert len(observed) == len(expected)
                assert observed == expected
                print(f"MCP/Rust constructor matched the independent byte oracle for {1 << 16} ports")
        finally:
            shutdown_suite_daemons()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--server", type=Path)
    args = parser.parse_args()
    print("sockaddr_in_loopback", constructor_hash())
    if args.server:
        observe(args.server.resolve())
