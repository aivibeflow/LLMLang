"""Negative controls for the ADR-016 driver, independent of compiler availability."""

from __future__ import annotations

import hashlib
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import bootstrap_conformance as driver


class BootstrapControls(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.root = Path(self.directory.name)
        self.run = driver.Run(self.root / "run", self.root)
        self.rust = self.run.root / "emitted.rs"

    def emitter(self, stdout=b"", stderr=b"", status=0):
        script = self.root / "emitter"
        script.write_text(
            f"#!{sys.executable}\n"
            "import sys\n"
            f"sys.stdout.buffer.write({stdout!r})\n"
            f"sys.stderr.buffer.write({stderr!r})\n"
            f"sys.exit({status})\n",
            encoding="utf-8",
        )
        script.chmod(0o700)
        return script

    def test_bare_success_does_not_count_as_emission(self):
        with self.assertRaisesRegex(driver.BootstrapError, "did not emit Rust"):
            self.run.emit("empty", self.emitter(stdout=b"\n"), self.root, self.rust)
        self.assertFalse(self.rust.exists())

    def test_rejection_cannot_emit_rust(self):
        with self.assertRaisesRegex(driver.BootstrapError, "rejected input produced Rust"):
            self.run.emit("reject", self.emitter(b"fn main() {}", b"Unsupported", 1),
                          self.root, self.rust, 1)
        self.assertFalse(self.rust.exists())

    def test_unrelated_failure_does_not_satisfy_negative_case(self):
        case = {"name": "reject", "kind": "reject", "input": self.root,
                "diagnostic": "UnsupportedProfile", "exit": 1}
        with self.assertRaisesRegex(driver.BootstrapError, "missing expected diagnostic"):
            driver.check_cases(self.run, "stage0", self.emitter(stderr=b"panic", status=1), [case],
                               self.root, self.root)

    def test_different_rust_even_with_same_program_behavior_fails(self):
        self.rust.write_bytes(b"fn main() {}\n")
        other = self.run.root / "other.rs"
        other.write_bytes(b"fn main() {}\n\n")
        with self.assertRaisesRegex(driver.BootstrapError, "emitted Rust differs"):
            driver.check_equal(self.rust, other)

    def test_script_cannot_be_registered_as_a_native_stage(self):
        with self.assertRaisesRegex(driver.BootstrapError, "expected an x86-64 Linux ELF"):
            driver.native_artifact(self.emitter())

    def test_existing_output_directory_is_rejected(self):
        with self.assertRaises(FileExistsError):
            driver.Run(self.run.root, self.root)

    def test_manifest_with_only_negative_cases_is_rejected(self):
        cases = self.root / "cases.json"
        cases.write_text(json.dumps([
            {"name": "reject", "kind": "reject", "input": ".", "exit": 1, "diagnostic": "error"},
        ]), encoding="utf-8")
        with self.assertRaisesRegex(driver.BootstrapError, "both run and reject cases"):
            driver.read_cases(cases)

    def test_failed_preflight_exits_nonzero_and_creates_no_evidence(self):
        output = self.root / "attempt"
        result = subprocess.run(
            [sys.executable, "-B", str(Path(driver.__file__).resolve()), "--seed-only",
             "--seed-manifest", str(self.root / "Cargo.toml"), "--seed-bin", "test-seed",
             "--toolchain-bin", str(self.root / "missing"), "--cargo-home", str(self.root),
             "--cases", str(driver.FIXTURES), "--linker", "/usr/bin/cc", "--linker-sha256", "0" * 64, "--output", str(output)],
            check=False, capture_output=True, text=True,
        )
        self.assertEqual(result.returncode, 1, result)
        self.assertIn("bootstrap failed", result.stderr)
        self.assertFalse(output.exists())

    def test_binary_stdin_is_delivered_and_fingerprinted_without_changes(self):
        data = b"LS1\x00c\x80\x00\x00\x00\r\n"
        fixture = self.root / "input.ls1"
        fixture.write_bytes(data)
        process = self.run.command(
            "echo-bytes", sys.executable, "-c",
            "import sys; sys.stdout.buffer.write(sys.stdin.buffer.read())",
            stdin_path=fixture,
        )
        self.assertEqual(process.stdout, data)
        self.assertEqual(self.run.commands[-1]["stdin"],
                         {"path": str(fixture), "sha256": hashlib.sha256(data).hexdigest()})

    def test_kernel_rejection_cannot_emit_rust(self):
        cases = driver.read_cases(driver.KERNEL_FIXTURES, kernel_mode=True)
        reject = next(case for case in cases if case["kind"] == "reject")
        artifact = self.emitter(stdout=b"fn main() {}", status=1)
        with self.assertRaisesRegex(driver.BootstrapError, "rejected LS1 emitted Rust"):
            driver.check_kernel_cases(self.run, artifact, [reject], self.root, self.root)

    def test_kernel_rust_must_match_expected_bytes(self):
        cases = driver.read_cases(driver.KERNEL_FIXTURES, kernel_mode=True)
        positive = next(case for case in cases if case["kind"] == "run")
        artifact = self.emitter(stdout=positive["rust"].read_bytes() + b"\n")
        with self.assertRaisesRegex(driver.BootstrapError, "emitted Rust differs"):
            driver.check_kernel_cases(self.run, artifact, [positive], self.root, self.root)

    def test_wrong_solver_digest_is_rejected_before_the_build(self):
        output = self.root / "attempt"
        for name in ("rustc", "cargo"):
            (self.root / name).symlink_to(sys.executable)
        result = subprocess.run(
            [sys.executable, "-B", str(Path(driver.__file__).resolve()),
             "--kernel-input", str(self.root), "--seed-manifest", str(self.root / "Cargo.toml"),
             "--seed-bin", "test-seed", "--toolchain-bin", str(self.root), "--cargo-home", str(self.root),
             "--linker", sys.executable, "--linker-sha256", driver.digest(Path(sys.executable)),
             "--z3", sys.executable, "--z3-sha256", "0" * 64, "--output", str(output)],
            check=False, capture_output=True, text=True,
        )
        self.assertEqual(result.returncode, 1, result)
        self.assertIn("Z3 SHA-256 does not match the declared pin", result.stderr)
        self.assertFalse(output.exists())

    def test_reader_with_an_elf_interpreter_is_rejected_before_execution(self):
        readelf = self.emitter(stdout=b"  INTERP  /lib64/ld-linux-x86-64.so.2\n")
        with patch.object(driver, "build_seed_program", return_value=(self.root, {})):
            with self.assertRaisesRegex(driver.BootstrapError, "no ELF interpreter"):
                driver.check_reader(self.run, self.root, self.root, self.root, self.root,
                                    self.root, self.root, readelf)
        self.assertEqual([command["name"] for command in self.run.commands], ["reader-elf"])

    def test_bundle_rejects_package_with_an_unpinned_snapshot(self):
        sources = self.root / "sources"
        package = sources / driver.seed_suite.PACKAGES / "bootstrap_scalar"
        package.mkdir(parents=True)
        (package / "package.json").write_text(json.dumps({
            "name": "bootstrap_scalar", "snapshot_id": "0" * 64,
        }), encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "unexpected SPG package identity"):
            driver.seed_suite.write_bundle(self.root / "bundle", sources,
                                           "bootstrap_scalar", driver.seed_suite.HOSTED,
                                           snapshots=driver.seed_suite.SNAPSHOTS)

    def test_same_stage_file_cannot_pass_by_linking_it(self):
        seed = self.root / "seed"

        def link_stage(_label, _rustc, _linker, _source, output):
            if output.name == "stage1":
                output.touch()
            else:
                output.hardlink_to(output.with_name("stage1"))
            return {"path": str(output), "sha256": "stage"}

        with patch.object(self.run, "emit"), patch.object(self.run, "build", side_effect=link_stage):
            with self.assertRaisesRegex(driver.BootstrapError, "stage executables share the same file"):
                driver.rebuild(self.run, seed, self.root, [], self.root, self.root,
                               {"stage0": {"sha256": "seed"}})


if __name__ == "__main__":
    unittest.main()
