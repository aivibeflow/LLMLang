"""Exercise the emitted SIMD runtime on the host and optional QEMU CPU models."""

import argparse
from pathlib import Path
import os
import re
import subprocess
from tempfile import TemporaryDirectory


def run(command, **kwargs):
    return subprocess.check_output(command, text=True, timeout=60, **kwargs)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--qemu", help="Path to qemu-x86_64 for optional feature controls")
    parser.add_argument("--benchmark", action="store_true")
    args = parser.parse_args()
    here = Path(__file__).resolve().parent
    runtime = here.parents[2] / "src/server/native_simd.rs"
    fixture = (here / "fixtures/simd.rs").read_text()
    source = runtime.read_text().replace(
        "\n}\n\npub use llmlang_simd::",
        "\n" + fixture + "\n}\n\npub use llmlang_simd::", 1,
    ) + """
fn main() {
    if std::env::args().nth(1).as_deref() == Some("benchmark") {
        llmlang_simd::benchmark();
    } else {
        llmlang_simd::verify();
    }
}
"""
    with TemporaryDirectory(prefix="llmlang-simd-") as tmp:
        path = Path(tmp)
        rust = path / "simd.rs"
        rust.write_text(source)
        for optimization in ("0", "3"):
            artifact = path / f"simd-{optimization}"
            flags = ["-C", f"opt-level={optimization}"]
            if optimization == "3":
                flags += ["-C", "lto=fat"]
            run([os.environ.get("RUSTC", "rustc"), "--edition=2021", "-A", "dead_code", *flags, rust, "-o", artifact])
            print(run([artifact]).strip())
            if args.qemu:
                configs = [("qemu64,-pni,-ssse3,-sse4.1,-sse4.2,-sse4a", 0),
                           ("qemu64,+sse4a,-pni,-ssse3,-sse4.1,-sse4.2", 32),
                           ("qemu64,+pni,+ssse3,+sse4.1,+sse4.2,-sse4a", 30)]
                for cpu, expected in configs:
                    env = {**os.environ, "LLMLANG_TEST_SSE_FEATURES": str(expected)}
                    print(run([args.qemu, "-cpu", cpu, artifact], env=env).strip())
            if optimization == "3":
                assembly = run(["objdump", "-d", artifact])
                sections = re.split(r"(?m)^\s*[0-9a-f]+ <([^>]+)>:\s*$", assembly)
                for instruction, owner in [
                    ("haddpd", "haddpd_native"), ("pshufb", "pshufb_native"),
                    ("pmulld", "pmulld_native"), ("crc32", "crc32c_native"), ("extrq", "extrq_native"),
                ]:
                    scopes = [name for name, text in zip(sections[1::2], sections[2::2])
                              if re.search(rf"\b{instruction}\w*\s+[%$0-9]", text)]
                    assert scopes and all(owner in name for name in scopes), (instruction, scopes)
                if args.benchmark:
                    print("path,bytes,offset,min_ns,median_ns,max_ns")
                    print(run([artifact, "benchmark"]).strip())


if __name__ == "__main__":
    main()
