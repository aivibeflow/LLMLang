"""Model-check the emitted hosted push implementation over small prefix states."""

import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

import run_timing


RUNTIME = Path(__file__).resolve().parents[3] / "src/server/native_runtime_std.rs"
HARNESS = """
include!("runtime.rs");

fn identity(value: &Box<usize>) -> (usize, *const usize) {
    (**value, &**value)
}

fn main() {
    // Enumerate all (capacity, initialized length) states through capacity 8.
    // The independently computed post-state is expressed in element identities.
    for capacity in 0..=8 {
        for initialized in 0..=capacity {
            let mut owner = llmlang_allocate_values(capacity).expect("small reservation");
            let mut original = Vec::new();
            for index in 0..initialized {
                let value = Box::new(index);
                original.push(identity(&value));
                llmlang_allocation_push(&mut owner, value).expect("setup push");
            }

            let value = Box::new(initialized);
            let input = identity(&value);
            let result = llmlang_allocation_push(&mut owner, value);
            let prefix: Vec<_> = llmlang_allocation_prefix(&owner).iter().map(identity).collect();
            assert_eq!(llmlang_allocation_capacity(&owner), capacity);
            if initialized < capacity {
                assert!(result.is_ok(), "insert must succeed");
                original.push(input);
                assert_eq!(prefix, original, "successful push changed the expected prefix");
            } else {
                let returned = result.expect_err("push on full owner must return its input");
                assert_eq!(identity(&returned), input, "full push changed the returned identity");
                assert_eq!(prefix, original, "full push changed the initialized prefix");
            }
        }
    }
}
"""


def check_typed_push_transition():
    compiler = os.environ.get("LLMLANG_REAL_RUSTC", os.environ.get("RUSTC", "rustc"))
    runtime = RUNTIME.read_text(encoding="utf-8")
    cases = (
        ("emitted runtime", None, None),
        (
            "rotate on success",
            ("owner.initialized.push(value);", "owner.initialized.push(value);\n"
             "        owner.initialized.rotate_left(1);"),
            "successful push changed the expected prefix",
        ),
        (
            "rotate on full",
            ("return Err(value);", "if owner.initialized.len() > 1 { owner.initialized.rotate_left(1); }\n"
             "            return Err(value);"),
            "full push changed the initialized prefix",
        ),
    )
    with TemporaryDirectory(prefix="llmlang-allocation-transition-") as directory:
        root = Path(directory)
        harness = root / "probe.rs"
        harness.write_text(HARNESS, encoding="utf-8")
        executable = root / "probe"
        for name, mutation, expected_diagnostic in cases:
            candidate = runtime
            if mutation:
                before, after = mutation
                assert runtime.count(before) == 1, (name, before)
                candidate = runtime.replace(before, after)
            (root / "runtime.rs").write_text(candidate, encoding="utf-8")
            with run_timing.step("compiler", f"rustc typed allocation transition {name}"):
                subprocess.run(
                    [compiler, "--edition=2021", "-Awarnings", str(harness),
                     "-o", str(executable)], check=True, timeout=30,
                )
            probe = subprocess.run([executable], capture_output=True, text=True, timeout=10)
            if expected_diagnostic is None:
                assert probe.returncode == 0, (name, probe.stderr)
            else:
                assert probe.returncode != 0 and expected_diagnostic in probe.stderr, (
                    name, probe.returncode, probe.stderr,
                )
