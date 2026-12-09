"""Focused receipt controls using the checked-in process contracts."""

from copy import deepcopy
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest

if not __package__:
    sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from bootstrap.hello_world_fields import SOURCE
from bootstrap.native_launch_producer import archive
from bootstrap_conformance import BootstrapError, digest

if __package__:
    from .cold_package_suite import authenticated_publication, checked_publications, normalized
    from .package_suite_receipt import EMPTY_SHA256, PACKAGES, check_package_suite, checked_cases, read_contracts
else:
    from cold_package_suite import authenticated_publication, checked_publications, normalized
    from package_suite_receipt import EMPTY_SHA256, PACKAGES, check_package_suite, checked_cases, read_contracts


def archived_examples(root):
    checkout = Path(__file__).resolve().parents[2]
    examples = Path("draft/examples")
    archive(checkout, SOURCE, [examples / name for name in PACKAGES], root)
    return root / examples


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
        self.examples = archived_examples(root / "pinned")
        self.contracts = read_contracts(self.examples)
        self.cycle = {"levels": {}, "hello_capture": {}}
        sample = {name: sample_observations(cases) for name, cases in self.contracts.items()}
        self.report = {"passes": {}, "commands": []}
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
                    emit = self.command(f"emit-{token}", [str(compiler), str(self.examples / name)], rust.read_bytes())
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
        check_package_suite(self.report, self.live, self.captures, self.root, self.examples)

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

    def test_unspecified_native_result_still_requires_raw_stage_parity(self):
        package = self.report["passes"]["O3"][1]["packages"]["0001-hello-world"]
        case = next(item for item in package["cases"] if item["case"] == "hello-full-stdout")
        self.assertEqual(case["expected"]["exit"], {"nonzero": True})
        case["observed"]["exit"] = 2
        checked_cases(package["cases"], self.contracts["0001-hello-world"], "hello")
        with self.assertRaisesRegex(BootstrapError, "raw process results differ"):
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

    def test_fresh_publication_binding_needs_no_historical_files(self):
        example = Path("draft/examples/0001-hello-world")
        files = self.root / example
        files.mkdir(parents=True)
        checked = files / "functions.dump"
        checked.write_bytes(b"known source")
        package = self.root / "portable-package"
        package.mkdir()
        snapshot, implementation, contract, signature, dep = ("1"*64, "2"*64, "3"*64, "4"*64, "5"*64)
        manifest = package / "package.json"
        manifest.write_text(json.dumps({"snapshot_id": snapshot}))
        pins = ("project-hello-module", snapshot, implementation, contract, signature, dep)
        parts = [implementation.encode(), b"authored", contract.encode(), signature.encode(), b"", b"",
                 signature.encode(), b"(input: ByteSlice) -> ByteVec"]
        inventory = [("root/functions.dump", checked.stat().st_size, digest(checked), "F")]
        def publication(selected=pins, rows=inventory):
            frame = b"".join(len(part).to_bytes(4, "little") + part for part in parts)
            return authenticated_publication(self.root, example, package, frame, parts, selected, rows,
                                             "(input: ByteSlice) -> ByteVec", contract, body="authored")
        expected = publication()
        comparisons = self.root / "old-comparisons"
        self.assertFalse(comparisons.exists())
        comparisons.mkdir()
        (comparisons / "hello-stage-cycle.json").write_text('{"source_snapshot": "wrong"}')
        self.assertEqual(publication(), expected)
        with self.assertRaisesRegex(BootstrapError, "authenticated metadata"):
            publication((*pins[:2], "9"*64, *pins[3:]))
        with self.assertRaisesRegex(BootstrapError, "authoritative bytes differ"):
            publication(rows=[("root/functions.dump", 1, digest(checked), "F")])
        with self.assertRaisesRegex(BootstrapError, "duplicate authoritative inventory"):
            publication(rows=inventory * 2)
        parts[1] = b"substitute"
        with self.assertRaisesRegex(BootstrapError, "authenticated metadata"):
            publication()

    def test_verifier_must_consume_the_gate_publications(self):
        reports, receipts = {}, {}
        for route in ("hello", "echo", "calculator"):
            path = str(self.root / route / "portable-package")
            reports[route] = {"pins": [route], "sha256": route + "-row", "publication": path,
                              "authoritative_files": [[route]], "authority_sha256": route + "-authority"}
            receipts[route] = {"pins": [route], "row_sha256": route + "-row", "portable_package": path,
                               "inventory": [[route]], "authority_sha256": route + "-authority"}
        checked_publications({"module_rows": reports}, receipts)
        reports["echo"]["authority_sha256"] = "wrong"
        with self.assertRaisesRegex(BootstrapError, "authenticated different fresh publication inputs"):
            checked_publications({"module_rows": reports}, receipts)

    def test_unlinked_or_copied_module_refused(self):
        compiler = self.report["passes"]["O3"][1]["compiler"]
        Path(compiler["rust"]).write_bytes(b"// no regenerated module")
        with self.assertRaisesRegex(BootstrapError, "module lacks fresh"):
            self.check()


if __name__ == "__main__":
    unittest.main()
