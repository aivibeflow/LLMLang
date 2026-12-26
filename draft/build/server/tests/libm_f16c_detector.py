"""Exercise the shipped feature gate with simulated CPUID and XCR0 responses."""
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory


def check_detector(root):
    runtime = (Path(__file__).resolve().parents[3] / "src/server/native_simd.rs").read_text()
    # Substitute only the two boundary operations. Each process starts with
    # a cold cache. Neither real instruction is executed by the model.
    imports = "use core::arch::x86_64::*;"
    assert runtime.count(imports) == 1
    source = root / "detector.rs"
    source.write_text(runtime.replace(imports, "use super::{__cpuid, _xgetbv};") + r"""
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

static LEAF: AtomicUsize = AtomicUsize::new(0);
static XCR: AtomicUsize = AtomicUsize::new(0);
fn mask() -> usize { std::env::args().nth(1).unwrap().parse().unwrap() }
struct Cpu { eax: u32, ecx: u32 }

unsafe fn __cpuid(leaf: u32) -> Cpu {
    let m = mask();
    match leaf {
        0 => Cpu { eax: (m & 1) as u32, ecx: 0 },
        1 => {
            assert_ne!(m & 1, 0);
            LEAF.fetch_add(1, Relaxed);
            // Independent feature bits, with unrelated capabilities present.
            let ecx = ((m as u32 >> 1) & 15) << 26 | 0x03ff_ffff;
            Cpu { eax: 0, ecx }
        }
        0x8000_0000 => Cpu { eax: 0x8000_0000, ecx: 0 },
        _ => panic!("unavailable CPUID leaf"),
    }
}

unsafe fn _xgetbv(index: u32) -> u64 {
    let m = mask();
    assert_eq!(index, 0);
    assert_eq!(m & 31, 31, "queried XCR0 before establishing feature prerequisites");
    XCR.fetch_add(1, Relaxed);
    1 | (((m >> 5) & 3) as u64) << 1
}

fn main() {
    for _ in 0..2 {
        assert_eq!(llmlang_simd::cpu_supports(llmlang_simd::F16C), mask() == 127);
    }
    assert_eq!(LEAF.load(Relaxed), mask() & 1);
    assert_eq!(XCR.load(Relaxed), usize::from(mask() & 31 == 31));
}
""")
    executable = root / "detector"
    subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021", "-Adead_code",
                    "-o", executable, source], check=True, timeout=30)
    for mask in range(128):
        subprocess.run([executable, str(mask)], check=True, timeout=5)
    print("Passed 128 simulated F16C capability combinations, including cached reads")


if __name__ == "__main__":
    with TemporaryDirectory() as directory:
        check_detector(Path(directory))
