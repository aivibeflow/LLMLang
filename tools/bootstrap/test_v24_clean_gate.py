"""Exercise v24 evidence checks using simulated process receipts."""

from copy import deepcopy
from pathlib import Path
import shutil
from tempfile import TemporaryDirectory
import unittest

from bootstrap_conformance import BootstrapError, digest
from clean_live_gate import prove
from package_suite_receipt import EMPTY_SHA256, read_contracts
from test_package_suite_receipt import sample_observations
from v24_clean_gate import DEPENDENCIES, PACKAGE, POLICY, SCOPE, SNAPSHOT, SUPPORT_ROLES, check_abi, check_closure


EXAMPLES = Path(__file__).resolve().parents[2] / "draft/examples"


class V24EvidenceTest(unittest.TestCase):
    def setUp(self):
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = root = Path(temp.name).resolve()
        self.package = root / "v24-input/bootstrap_scalar"
        self.package.mkdir(parents=True)
        self.example_root = root / "examples"
        contracts = read_contracts(EXAMPLES)
        for name in contracts:
            shutil.copytree(EXAMPLES / name, self.example_root / name)
        self.observations = {name: sample_observations(cases) for name, cases in contracts.items()}
        frozen = self.write("v24-input/bootstrap_scalar/functions.dump", b"fixture input")
        self.modules = {f"implementation-{i}" for i in range(32)}
        self.inputs = {"files": {"bootstrap_scalar/functions.dump": digest(frozen)},
                       "bound_implementations": sorted(self.modules),
                       "example_files": {str(path.relative_to(self.example_root)): digest(path)
                                         for path in self.example_root.rglob("*") if path.is_file()}}
        self.inputs["abi"] = {"scope": "adr016-v24-canonical-abi", "packages": {}}
        abi = self.write("v24-abi.json", b'{"scope":"adr016-v24-canonical-abi","packages":{}}')
        self.host = self.write("v24-host-primitives.rs", b"// fixed host adapter\n")
        capture = self.write("live-capture-provenance.json", b"current-live-capture")
        self.frontend = {"sha256": "fresh-frontend", "abi_sha256": digest(abi), "support_preparation_sha256": "same-run-preparation",
                         "levels": {}, "native_abi": {"host_source_sha256": digest(self.host)},
                         "capture_origin": {"kind": "fresh-clean-run", "receipt_sha256": digest(capture)}}
        self.report = {"scope": SCOPE, "historical_inputs": [], "retired_seed_elf_sha256": ["retired"],
                       "levels": {}, "commands": [], "frontend_receipt_sha256": self.frontend["sha256"],
                       "abi_sha256": digest(abi), "host_source_sha256": digest(self.host)}
        self.linked_bytes = self.host.read_bytes() + b"".join(self.definition(name) for name in sorted(self.modules | POLICY | SUPPORT_ROLES))
        for level in ("O0", "O3"):
            self.frontend["levels"][level] = []
            self.report["levels"][level] = [self.stage(level, generation) for generation in (1, 2)]
            first, second = self.report["levels"][level]
            first["rebuilt"] = second["compiler"].copy()
            first["rebuild_link_command"] = second["link_command"]
            witness = self.executable(f"witness-{level}")
            witness["rust"] = str(self.write(f"witness-{level}.rs", self.linked_bytes))
            second["rebuilt"] = witness
            second["rebuild_link_command"] = f"link-witness-{level}"
            self.report["commands"].append({"name": f"link-witness-{level}", "exit": 0,
                                            "argv": ["rustc", witness["rust"], "-o", witness["path"]]})


    def write(self, name, data):
        path = self.root / name
        path.write_bytes(data)
        return path

    def executable(self, name):
        # Use a minimal header accepted by the ELF check. It is never run.
        head = b"\x7fELF\x02\x01" + b"\0" * 10 + b"\x02\0\x3e\0"
        path = self.write(name, head + name.encode())
        path.chmod(0o700)
        return {"path": str(path), "sha256": digest(path)}

    def emission(self, name, argv, output, *, executed=None, stdin=None):
        out = self.write(f"{name}.stdout", output)
        self.write(f"{name}.stderr", b"")
        self.report["commands"].append({"name": name, "argv": argv, "exit": 0,
                                        "stdout_sha256": digest(out), "stderr_sha256": EMPTY_SHA256,
                                        "dependency_root": str(self.package.parent), "executed_elf_sha256": executed,
                                        "stdin": {"path": str(stdin), "sha256": digest(stdin)} if stdin else None})
        return name

    def definition(self, name):
        return f"fn {name}(){{}}\n".encode()

    def stage(self, level, generation):
        suffix = f"{level}-{generation}"
        compiler = self.executable(f"compiler-{suffix}")
        producer = self.executable(f"producer-{suffix}") | {"origin": "authored"}
        compiler["rust"] = str(self.write(f"linked-{suffix}.rs", self.linked_bytes))
        link = f"link-{suffix}"
        self.report["commands"].append({"name": link, "exit": 0,
                                        "argv": ["rustc", compiler["rust"], "-o", compiler["path"]]})
        modules = {}
        for name in sorted(self.modules | POLICY):
            rust = self.write(f"{name}-{suffix}.rs", self.definition(name))
            command = self.emission(f"regenerate-{name}-{suffix}", [producer["path"], name], self.definition(name))
            modules[name] = {"origin": "authored", "emission": command, "rust": str(rust), "args": [name]}
        rebuild = self.emission(f"rebuild-{suffix}", [compiler["path"], str(self.package)],
                                self.linked_bytes, executed=compiler["sha256"])
        examples = {}
        for name, cases in self.observations.items():
            raw = f"fn {name}() {{}}".encode()
            emit = self.emission(f"example-{name}-{suffix}", [compiler["path"], str(self.example_root / name)],
                                 raw, executed=compiler["sha256"])
            rust = self.write(f"{name}-{suffix}.rs", raw)
            program = self.executable(f"{name}-{suffix}")
            link_example = f"link-example-{name}-{suffix}"
            self.report["commands"].append({"name": link_example, "exit": 0,
                                            "argv": ["rustc", str(rust), "-o", program["path"]]})
            examples[name] = {"emit_command": emit, "link_command": link_example, "rust": str(rust),
                              "program": program, "cases": [deepcopy(case) | {"executed_elf_sha256": program["sha256"]}
                                                           for case in cases]}
        front = {name: digest(Path(modules[name]["rust"])) for name in ("route_gate", "spg_exporter", "row_admission")}
        self.frontend["levels"][level].append({"producer_elf_sha256": producer["sha256"], "modules": front})
        support, emitted_support = {}, {}
        for role in SUPPORT_ROLES:
            raw = self.definition(role)
            body = self.write(f"{role}-{suffix}.body", role.encode())
            emitted_support[role] = digest(self.write(f"{role}-{suffix}.rs", raw))
            request = ["project-v24-support", SNAPSHOT, PACKAGE, role, digest(body), "signature", *DEPENDENCIES.values()]
            emit = self.emission(f"support-{role}-{suffix}", [compiler["path"], *request], raw,
                                 executed=compiler["sha256"], stdin=body)
            support[role] = {"origin": "derived-authored", "body": str(body), "signature": "signature", "emission": emit}
        support_origin = ({"kind": "same-run-authored-rewriter-preparation",
                           "receipt_sha256": self.frontend["support_preparation_sha256"]} if generation == 1 else
                          {"kind": "measured-package-producer", "generation": 1,
                           "producer_elf_sha256": digest(self.root / f"compiler-{level}-1")})
        return {"generation": generation, "compiler": compiler, "producer": producer, "link_command": link,
                "frontend_producer_elf_sha256": producer["sha256"], "linked_frontend": front.copy(),
                "support": support, "emitted_support_sha256": emitted_support, "input_support_sha256": emitted_support.copy(),
                "support_origin": support_origin,
                "rebuild_command": rebuild, "modules": {name: modules[name] for name in self.modules},
                "policy": {name: modules[name] for name in POLICY}, "host_inputs": {}, "examples": examples}

    def check(self):
        check_closure(self.report, self.root, self.inputs, {}, self.frontend)

    def test_complete_current_evidence(self):
        self.check()

    def test_seed_generated_exporter_and_gate_are_policy(self):
        for role in ("spg_exporter", "row_admission"):
            with self.subTest(role=role):
                policy = self.report["levels"]["O0"][0]["policy"][role]
                policy["origin"] = "stage0"
                with self.assertRaisesRegex(BootstrapError, f"{role}: compiler policy"):
                    self.check()
                policy["origin"] = "authored"

    def test_excluded_policy_cannot_be_classified_as_host(self):
        stage = self.report["levels"]["O0"][0]
        stage["host_inputs"]["spg_exporter"] = stage["policy"].pop("spg_exporter")
        with self.assertRaisesRegex(BootstrapError, "unaccounted compiler policy"):
            self.check()

    def test_unknown_host_archive_refused_even_if_named_sha(self):
        self.report["levels"]["O0"][0]["host_inputs"]["sha256"] = {"path": "/old"}
        with self.assertRaisesRegex(BootstrapError, "unapproved host input"):
            self.check()

    def test_mismatched_frozen_package_refused(self):
        (self.package / "functions.dump").write_bytes(b"wrong")
        with self.assertRaisesRegex(BootstrapError, "package and dependency files differ"):
            self.check()

    def test_missing_definition_refused(self):
        self.report["levels"]["O0"][0]["modules"].pop(next(iter(self.modules)))
        with self.assertRaisesRegex(BootstrapError, "incomplete compiler-owned definition set"):
            self.check()

    def test_stage2_must_use_stage1_output(self):
        stage = self.report["levels"]["O0"][1]
        Path(stage["compiler"]["rust"]).write_bytes(self.host.read_bytes() + b"historical file")
        with self.assertRaisesRegex(BootstrapError, "rebuild link did not use own-package output"):
            self.check()

    def test_directory_output_must_link_at_each_stage(self):
        stage = self.report["levels"]["O0"][1]
        link, = [item for item in self.report["commands"] if item["name"] == stage["rebuild_link_command"]]
        link["exit"] = 1
        with self.assertRaisesRegex(BootstrapError, "rebuild link did not use own-package output"):
            self.check()

    def test_stage_two_cannot_use_another_equivalent_elf(self):
        first, second = self.report["levels"]["O0"]
        wrong = self.executable("different-equivalent-compiler") | {"rust": first["rebuilt"]["rust"]}
        second["compiler"] = wrong
        with self.assertRaisesRegex(BootstrapError, "did not use the executable linked from Stage 1"):
            self.check()

    def test_policy_cannot_be_validated_by_unused_emission(self):
        stage = self.report["levels"]["O0"][0]
        compiled = Path(stage["compiler"]["rust"])
        compiled.write_bytes(compiled.read_bytes().replace(self.definition("row_admission"), b""))
        with self.assertRaisesRegex(BootstrapError, "row_admission: emitted module not linked"):
            self.check()

    def test_all_cases_must_use_the_same_compiler(self):
        stage = self.report["levels"]["O3"][1]
        emit = stage["examples"]["0003-calculator"]["emit_command"]
        command, = [item for item in self.report["commands"] if item["name"] == emit]
        command["argv"][0] = self.report["levels"]["O3"][0]["compiler"]["path"]
        with self.assertRaisesRegex(BootstrapError, "invalid emission command"):
            self.check()

    def test_same_path_cannot_hide_another_compiler_elf(self):
        stage = self.report["levels"]["O0"][1]
        emit = stage["examples"]["0001-hello-world"]["emit_command"]
        command, = [item for item in self.report["commands"] if item["name"] == emit]
        command["executed_elf_sha256"] = self.report["levels"]["O0"][0]["compiler"]["sha256"]
        with self.assertRaisesRegex(BootstrapError, "example used another compiler ELF"):
            self.check()

    def test_incomplete_examples_are_refused(self):
        self.report["levels"]["O3"][1]["examples"]["0003-calculator"]["cases"].pop()
        with self.assertRaisesRegex(BootstrapError, "missing, extra or duplicate"):
            self.check()

    def test_historical_program_cannot_supply_raw_cases(self):
        entry = self.report["levels"]["O3"][1]["examples"]["0002-echo"]
        entry["cases"][0]["executed_elf_sha256"] = "historical-echo"
        with self.assertRaisesRegex(BootstrapError, "raw cases used another program"):
            self.check()

    def test_other_example_table_cannot_be_substituted(self):
        (self.example_root / "0001-hello-world" / "functions.dump").write_bytes(b"unbound package")
        with self.assertRaisesRegex(BootstrapError, "checked-in example files differ"):
            self.check()

    def test_unknown_archive_in_actual_compiler_link_refused(self):
        stage = self.report["levels"]["O0"][0]
        link, = [item for item in self.report["commands"] if item["name"] == stage["link_command"]]
        link["argv"][1:1] = ["--extern", "reader=/old/reader.rlib"]
        with self.assertRaisesRegex(BootstrapError, "unapproved host archive"):
            self.check()

    def test_package_command_cannot_use_historical_dependencies(self):
        stage = self.report["levels"]["O3"][1]
        rebuild, = [item for item in self.report["commands"] if item["name"] == stage["rebuild_command"]]
        rebuild["dependency_root"] = "/old/dependencies"
        with self.assertRaisesRegex(BootstrapError, "wrong package dependency root"):
            self.check()

    def test_historical_input_refused(self):
        self.report["historical_inputs"] = ["historical.json"]
        with self.assertRaisesRegex(BootstrapError, "historical build inputs"):
            self.check()

    def test_other_frontend_producer_is_refused(self):
        self.report["levels"]["O0"][1]["frontend_producer_elf_sha256"] = self.frontend["levels"]["O0"][0]["producer_elf_sha256"]
        with self.assertRaisesRegex(BootstrapError, "different front-end producer"):
            self.check()

    def test_carried_gate_cannot_substitute_for_fresh_policy(self):
        self.report["levels"]["O3"][1]["linked_frontend"]["route_gate"] = "prepared-gate-rust"
        with self.assertRaisesRegex(BootstrapError, "carried or substituted front-end policy"):
            self.check()

    def test_pass_two_cannot_carry_prepared_package_support(self):
        first, second = self.report["levels"]["O3"]
        second["support_origin"] = first["support_origin"]
        with self.assertRaisesRegex(BootstrapError, "prepared package support carried beyond warmup"):
            self.check()

    def test_pass_two_cannot_substitute_live_support_hash(self):
        self.report["levels"]["O0"][1]["input_support_sha256"]["scanner"] = "other-scanner"
        with self.assertRaisesRegex(BootstrapError, "link did not use preceding live output"):
            self.check()

    def test_abi_may_not_supply_generated_rust(self):
        malicious = {"scope": "adr016-v24-canonical-abi", "packages": {}, "rust": "fn carried(){}"}
        with self.assertRaisesRegex(BootstrapError, "differs from frozen signature"):
            check_abi(malicious, self.inputs["abi"])

    def test_historical_frontend_receipt_is_refused(self):
        self.report["frontend_receipt_sha256"] = "other-run"
        with self.assertRaisesRegex(BootstrapError, "freshly checked front-end receipt"):
            self.check()

    def test_replay_cannot_issue_cold_success(self):
        self.frontend["capture_origin"] = {"kind": "explicit-replay"}
        with self.assertRaisesRegex(BootstrapError, "cold success requires the current run"):
            self.check()

    def test_replaced_host_adapter_fails_preflight(self):
        self.host.write_bytes(b"fn undeclared_body() {}")
        with self.assertRaisesRegex(BootstrapError, "wrong fixed host primitive adapter"):
            self.check()

    def test_v24_checkpoint_stops_without_building(self):
        output = self.root / "unstarted"
        with self.assertRaisesRegex(BootstrapError, "pinned fresh two-stage"):
            prove(self.root, output, {"v24": {}})
        self.assertFalse(output.exists())
