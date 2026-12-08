"""Focused receipt controls using the checked-in process contracts."""

from copy import deepcopy
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest

if not __package__:
    sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from bootstrap_conformance import BootstrapError, digest

if __package__:
    from .cold_package_suite import normalized, reference_paths
    from .package_suite_receipt import EMPTY_SHA256, check_package_suite, checked_cases, read_contracts
else:
    from cold_package_suite import normalized, reference_paths
    from package_suite_receipt import EMPTY_SHA256, check_package_suite, checked_cases, read_contracts


EXAMPLES = Path(__file__).resolve().parents[2] / "draft/examples"


def sample_observations(expected):
    rows = []
    for name, raw in expected.items():
        streams = {key: raw.get(key, {}).get("hexBytes") for key in ("stdout", "stderr")}
        rows.append({"case": name, "argv_hex": raw.get("args", []), "stdin_hex": raw.get("stdin", ""),
                     "stdout_sink": raw["stdoutSink"], "expected": streams | {"exit": raw["exit"]},
                     "observed": {"stdout": (streams["stdout"] or "") if raw["stdoutSink"] == "capture" else None,
                                  "stderr": streams["stderr"] or "", "exit": raw["exit"].get("code", 1)},
                     "matched": True})
    return rows


class PackageSuiteReceiptTest(unittest.TestCase):
    def setUp(self):
        directory = TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = root = Path(directory.name).resolve()
        self.captures = root / "captures"
        self.captures.mkdir()
        self.live = root / "live.json"
        self.contracts = read_contracts(EXAMPLES)
        self.cycle = {"levels": {}, "hello_capture": {}}
        sample = {name: sample_observations(cases) for name, cases in self.contracts.items()}
        self.report = {"native_reference": sample, "passes": {}, "commands": []}
        for level in ("O0", "O3"):
            self.report["passes"][level] = []
            self.cycle["levels"][level] = {
                "retired_seed_elf_sha256": ["retired"], "stage0_compiler_owned_outputs": {"ref": {"rust_sha256": "seed"}},
                "negative_link_controls": {str(i): {} for i in range(23)},
                "stage0_only_compiler_modules": {"after": {"total": 0}}, "passes": [],
            }
            for generation in (1, 2):
                suffix = f"{level}-{generation}"
                compiler = self.write(f"compiler-{suffix}", b"new compiler")
                producer = self.write(f"producer-{suffix}", b"new producer")
                compilation = f"build-{suffix}"
                stage = {"generation": generation, "frozen_frames": 22,
                         "compiler": {"path": str(compiler), "sha256": digest(compiler),
                                      "rust": str(compiler.with_suffix(".rs")), "build_command": compilation},
                         "producer": {"path": str(producer), "sha256": digest(producer)}, "packages": {}}
                self.report["commands"].append({"name": compilation, "exit": 0,
                                                "argv": ["rustc", stage["compiler"]["rust"], "-o", str(compiler)]})
                measured = {"generation": generation}
                for role, stem in (("producer", "producer"), ("launcher", "compiler")):
                    capture = self.write(f"captures/{stem}-{suffix}.rs", f"{role}-{suffix}".encode())
                    sha = digest(capture)
                    self.cycle["hello_capture"][capture.name] = sha
                    stage[f"original_{role}_rust_sha256"] = sha
                    measured[role] = {"assembled_rust_sha256": sha, "matched_compiler_frames": 22}
                self.cycle["levels"][level]["passes"].append(measured)
                modules = []
                for name in sample:
                    token = f"{suffix}-{name}"
                    rust = self.write(f"{token}.rs", f"// completed {name}".encode())
                    emit = self.command(f"emit-{token}", [str(compiler), str(EXAMPLES / name)], rust.read_bytes())
                    module = f"// module from {name}\n".encode()
                    modules.append(module)
                    project = self.command(f"regenerate-{token}", [str(producer), "project", name], module)
                    frame = self.write(f"{token}.frame", name.encode())
                    project["stdin"] = {"path": str(frame), "sha256": digest(frame)}
                    stage["packages"][name] = {
                        "emit_command": emit["name"], "rust_path": str(rust), "rust_sha256": digest(rust),
                        "cases": deepcopy(sample[name]), "projection_command": project["name"],
                        "projection_args": ["project", name], "authored_row_sha256": digest(frame),
                        "regenerated_module_sha256": project["stdout_sha256"],
                    }
                self.write(compiler.with_suffix(".rs").name, b"".join(modules))
                self.report["passes"][level].append(stage)
        self.publish_live()

    def write(self, name, data):
        path = self.root / name
        path.write_bytes(data)
        return path

    def command(self, name, argv, stdout):
        emitted = self.write(f"{name}.stdout", stdout)
        self.write(f"{name}.stderr", b"")
        result = {"name": name, "argv": argv, "exit": 0, "stderr_sha256": EMPTY_SHA256,
                  "stdout_sha256": digest(emitted)}
        self.report["commands"].append(result)
        return result

    def publish_live(self):
        self.live.write_text(json.dumps(self.cycle), encoding="utf-8")
        self.report["cycle_receipt_sha256"] = digest(self.live)

    def check(self):
        check_package_suite(self.report, self.live, self.captures, self.root, EXAMPLES)

    def test_three_packages_four_compilers_all_41_raw_contracts(self):
        self.assertEqual([len(items) for items in self.contracts.values()], [5, 9, 27])
        self.check()

    def test_missing_duplicate_and_extra_contract_ids_refused(self):
        contracts = self.contracts["0002-echo"]
        cases = sample_observations(contracts)
        for bad in (cases[:-1], [*cases[:-1], cases[0]], [*cases[:-1], cases[-1] | {"case": "unknown"}]):
            with self.subTest(ids=[item["case"] for item in bad]):
                with self.assertRaisesRegex(BootstrapError, "missing, extra or duplicate"):
                    checked_cases(bad, contracts, "echo")

    def test_raw_bytes_and_exit_are_verified_even_with_matched_flag(self):
        package = self.report["passes"]["O3"][1]["packages"]["0001-hello-world"]
        capture = next(case for case in package["cases"] if case["stdout_sink"] == "capture")
        capture["observed"]["stdout"] = ""
        with self.assertRaisesRegex(BootstrapError, "wrong raw streams"):
            self.check()
        capture["observed"]["stdout"] = capture["expected"]["stdout"]
        capture["observed"]["exit"] = 9
        with self.assertRaisesRegex(BootstrapError, "wrong exit status"):
            self.check()

    def test_mismatched_captures_and_wrong_live_receipt_refused(self):
        self.report["cycle_receipt_sha256"] = "old"
        with self.assertRaisesRegex(BootstrapError, "different live receipt"):
            self.check()
        self.publish_live()
        self.write("captures/compiler-O3-2.rs", b"other capture")
        with self.assertRaisesRegex(BootstrapError, "captures differ"):
            self.check()

    def test_package_specific_compiler_refused_even_with_identical_bytes(self):
        stages = self.report["passes"]["O3"]
        other = self.write("another-compiler", b"new compiler")
        name = stages[1]["packages"]["0003-calculator"]["emit_command"]
        invocation, = (item for item in self.report["commands"] if item["name"] == name)
        invocation["argv"][0] = str(other)
        with self.assertRaisesRegex(BootstrapError, "invalid emission command"):
            self.check()

    def test_reused_generation_executable_refused(self):
        stages = self.report["passes"]["O3"]
        stages[1]["compiler"] = stages[0]["compiler"]
        with self.assertRaisesRegex(BootstrapError, "compiler or producer identity differs"):
            self.check()

    def test_complete_rust_byte_drift_refused(self):
        package = self.report["passes"]["O3"][1]["packages"]["0003-calculator"]
        name = package["emit_command"]
        invocation, = (item for item in self.report["commands"] if item["name"] == name)
        changed = b"// Complete source, changed bytes, same contract output"
        Path(package["rust_path"]).write_bytes(changed)
        log = self.write(f"{name}.stdout", changed)
        package["rust_sha256"] = invocation["stdout_sha256"] = digest(log)
        with self.assertRaisesRegex(BootstrapError, "complete Rust differs"):
            self.check()

    def test_unified_receipt_refuses_reported_compiler_mismatch(self):
        examples = {"hello": Path("draft/examples/0001-hello-world"),
                    "echo": Path("draft/examples/0002-echo"),
                    "calculator": Path("draft/examples/0003-calculator")}
        source = self.write("compiler-O0-1.rs", b"// linked Rust")
        stage = {"generation": 1, "launcher_rust_sha256": digest(source),
                 "launcher_elf_sha256": "unified", "linked_modules": dict.fromkeys(examples, "module"),
                 "package_refusals": [str(index) for index in range(11)],
                 "packages": {name: {"compiler_elf_sha256": "separate"} for name in examples}}
        report = {"commands": [], "stages": {"O0": [stage]}}
        live = {"levels": {"O0": {"passes": [{}]}}}
        with self.assertRaisesRegex(BootstrapError, "package used another compiler"):
            normalized(report, live, self.root, examples)

    def test_comparison_receipts_must_be_explicit_and_exact(self):
        self.write("hello-stage-cycle.json", b"{}")
        with self.assertRaisesRegex(BootstrapError, "missing or changed reference"):
            reference_paths(self.root)

    def test_unlinked_or_copied_module_refused(self):
        compiler = self.report["passes"]["O3"][1]["compiler"]
        Path(compiler["rust"]).write_bytes(b"// no regenerated module")
        with self.assertRaisesRegex(BootstrapError, "module lacks fresh"):
            self.check()


if __name__ == "__main__":
    unittest.main()
