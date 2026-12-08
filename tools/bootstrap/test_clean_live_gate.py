"""Focused failure controls for the clean live gate, without Cargo builds."""

from copy import deepcopy
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest

from clean_live_gate import (
    BootstrapError, LOWERER_ROW, LOWERER_RUST, READER_SNAPSHOT, READER_TOOLS, RECEIVER,
    SEED_SNAPSHOT, HELLO_CONTRACTS, Run, check_hello, check_live, digest, read_receipt,
)


def live_receipt():
    emission = {"rust_sha256": LOWERER_RUST}
    measurement = {"generation": 1, "launcher": {"runtime_outputs": {"command": emission.copy()}},
                   "producer": {
        "compiler_owned_inputs": {"lower_command_entry": emission.copy()},
        "outputs": {"active-lowerer": emission.copy()},
        "live_lowerer_requests": {"active-lowerer": {
            "producer_stdout_sha256": LOWERER_RUST, "original_row_sha256": LOWERER_ROW,
            "field_exporter_status": 0, "reader_status": 0, "producer_status": 0,
        }},
    }}
    proof = {
        "stage0_only_compiler_modules": {"after": {"total": 0}},
        "retired_seed_elf_sha256": ["seed-elf"], "checked_execution_elf_sha256": ["producer-elf"],
        "passes": [measurement, {**deepcopy(measurement), "generation": 2}],
        "negative_link_controls": {"producer_without_lower_command_entry": {}},
    }
    return {
        "lowerer_input_mode": "live_authored_carrier_pipe", "live_receiver_revision": READER_TOOLS,
        "live_receiver_rust_sha256": RECEIVER, "seed_snapshot": SEED_SNAPSHOT,
        "reader_snapshot": READER_SNAPSHOT, "levels": {"O0": proof, "O3": deepcopy(proof)},
    }


def hello_receipts(root):
    cases = [{"case": name, "matched": True} for name in sorted(HELLO_CONTRACTS)]
    proof = {"levels": {}}
    report = {"native_reference": {"cases": cases}, "passes": {}, "commands": [],
              "authored_source_row_sha256": "hello-row"}
    for label in ("O0", "O3"):
        proof["levels"][label] = {"retired_seed_elf_sha256": ["retired"], "passes": [],
                                  "stage0_compiler_owned_outputs": {"seed": {"rust_sha256": "seed-source"}}}
        report["passes"][label] = []
        for generation in (1, 2):
            suffix = f"{label}-{generation}"
            producer, launcher, source, module = (root / f"{name}-{suffix}{extension}" for name, extension in
                                                  (("producer", ""), ("compiler", ""), ("hello", ".rs"),
                                                   ("regenerate", ".stdout")))
            module.write_bytes(b"fn lowered() {}")
            launcher.with_suffix(".rs").write_bytes(b"mod hello_projector { pub(super) " + module.read_bytes() + b"}")
            producer.write_bytes(b"completed producer")
            launcher.write_bytes(b"completed launcher")
            source.write_bytes(b"fn main() {}")
            proof["levels"][label]["passes"].append({
                "producer": {"assembled_rust_sha256": "producer-source"},
                "launcher": {"assembled_rust_sha256": "launcher-source", "matched_compiler_frames": 22},
            })
            report["passes"][label].append({
                "generation": generation, "hello_cases": deepcopy(cases), "frozen_frames": 22,
                "original_producer_rust_sha256": "producer-source", "original_launcher_rust_sha256": "launcher-source",
                "producer_sha256": digest(producer), "launcher_sha256": digest(launcher),
                "regenerated_module_sha256": digest(module), "hello_rust_sha256": digest(source),
            })
            report["commands"].append({"name": f"regenerate-{suffix}", "argv": [str(producer)], "exit": 0,
                                       "stdin": {"sha256": "hello-row"}, "stdout_sha256": digest(module)})
    live = root / "live.json"
    live.write_text(json.dumps(proof), encoding="utf-8")
    report["cycle_receipt_sha256"] = digest(live)
    return live, report, proof


class CleanLiveGateTest(unittest.TestCase):
    def test_accept_exact_two_pass_proof(self):
        check_live(live_receipt())

    def test_refuse_linked_fixture_mode(self):
        receipt = live_receipt()
        receipt["lowerer_input_mode"] = "authored_carrier_stdout_then_linked_fixture"
        with self.assertRaisesRegex(BootstrapError, "live runtime input route"):
            check_live(receipt)

    def test_refuse_partial_proof(self):
        for failure in ("optimization", "pass", "controls", "retired", "stage0"):
            with self.subTest(failure=failure):
                receipt = live_receipt()
                level = receipt["levels"]["O3"]
                if failure == "optimization":
                    del receipt["levels"]["O3"]
                elif failure == "pass":
                    level["passes"].pop()
                elif failure == "controls":
                    level["negative_link_controls"].clear()
                elif failure == "retired":
                    level["checked_execution_elf_sha256"].append("seed-elf")
                else:
                    level["stage0_only_compiler_modules"]["after"]["total"] = 1
                with self.assertRaises(BootstrapError):
                    check_live(receipt)

    def test_refuse_failed_pipeline_or_wrong_lowerer(self):
        for field in ("field_exporter_status", "reader_status", "producer_status", "original_row_sha256"):
            with self.subTest(field=field):
                receipt = live_receipt()
                producer = receipt["levels"]["O0"]["passes"][1]["producer"]
                producer["live_lowerer_requests"]["active-lowerer"][field] = None
                with self.assertRaisesRegex(BootstrapError, "exact live lowerer emission"):
                    check_live(receipt)
        receipt = live_receipt()
        producer = receipt["levels"]["O3"]["passes"][1]["producer"]
        producer["compiler_owned_inputs"]["lower_command_entry"]["rust_sha256"] = "wrong"
        with self.assertRaisesRegex(BootstrapError, "exact live lowerer emission"):
            check_live(receipt)

    def test_refuse_rust_byte_drift_between_optimization_levels(self):
        receipt = live_receipt()
        launcher = receipt["levels"]["O3"]["passes"][1]["launcher"]
        launcher["runtime_outputs"]["command"]["rust_sha256"] = "wrong"
        with self.assertRaisesRegex(BootstrapError, "O0/O3 emitted Rust differs"):
            check_live(receipt)

    def test_refuse_missing_wrong_scope_and_symlink_receipts(self):
        with TemporaryDirectory() as directory:
            path = Path(directory) / "receipt.json"
            with self.assertRaisesRegex(BootstrapError, "was not generated"):
                read_receipt(path, "expected")
            path.write_text(json.dumps({"scope": "expected"}), encoding="utf-8")
            self.assertEqual(read_receipt(path, "expected"), {"scope": "expected"})
            with self.assertRaisesRegex(BootstrapError, "wrong receipt scope"):
                read_receipt(path, "other")
            link = path.with_suffix(".link")
            link.symlink_to(path)
            with self.assertRaisesRegex(BootstrapError, "was not generated"):
                read_receipt(link, "expected")

    def test_hello_requires_same_run_and_all_five_raw_contracts(self):
        with TemporaryDirectory() as directory:
            root = Path(directory)
            live, report, _ = hello_receipts(root)
            check_hello(report, live, root)
            invalid = deepcopy(report)
            invalid["cycle_receipt_sha256"] = "prior-run"
            with self.assertRaisesRegex(BootstrapError, "different live receipt"):
                check_hello(invalid, live, root)
            report["native_reference"]["cases"].pop()
            with self.assertRaisesRegex(BootstrapError, "raw Hello contracts"):
                check_hello(report, live, root)

    def test_hello_rejects_seed_module_or_missing_link(self):
        with TemporaryDirectory() as directory:
            root = Path(directory)
            live, report, proof = hello_receipts(root)
            wrong_link = root / "compiler-O3-2.rs"
            previous = wrong_link.read_bytes()
            wrong_link.write_bytes(b"no module")
            with self.assertRaisesRegex(BootstrapError, "module lacks measured producer provenance"):
                check_hello(report, live, root)
            wrong_link.write_bytes(previous)
            module_sha = report["passes"]["O3"][1]["regenerated_module_sha256"]
            proof["levels"]["O0"]["stage0_compiler_owned_outputs"]["seed"]["rust_sha256"] = module_sha
            live.write_text(json.dumps(proof), encoding="utf-8")
            report["cycle_receipt_sha256"] = digest(live)
            with self.assertRaisesRegex(BootstrapError, "module lacks measured producer provenance"):
                check_hello(report, live, root)

    def test_hello_rejects_complete_rust_drift_even_with_equal_process_results(self):
        with TemporaryDirectory() as directory:
            root = Path(directory)
            live, report, _ = hello_receipts(root)
            rust = root / "hello-O3-2.rs"
            rust.write_bytes(b"fn main() { /* difference */ }")
            report["passes"]["O3"][1]["hello_rust_sha256"] = digest(rust)
            with self.assertRaisesRegex(BootstrapError, "Hello Rust differs"):
                check_hello(report, live, root)

    def test_stage_error_keeps_logs_without_success_receipt(self):
        with TemporaryDirectory() as directory:
            path = Path(directory)
            python = {"path": sys.executable}
            plan = {"cargo_home": directory, "host_tools": {"rustc": python, "z3": python, "linker": python}}
            run = Run(path / "out", plan)
            with self.assertRaisesRegex(BootstrapError, "refusal failed with status 7"):
                run.step("refusal", sys.executable, "-c", "import sys; sys.stderr.write('refused'); sys.exit(7)")
            self.assertEqual((run.output / "refusal.stderr").read_text(), "refused")
            self.assertFalse((run.output / "clean-checkout-live-cycle.json").exists())
            stdout = run.step("success", sys.executable, "-c", "print('success')")
            self.assertEqual(run.commands[0]["stdout_sha256"], digest(stdout))
            with self.assertRaises(FileExistsError):
                Run(run.output, plan)


if __name__ == "__main__":
    unittest.main()
