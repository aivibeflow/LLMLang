"""Validate the unified launcher proof against fresh live captures and the pinned packages."""

import json
from pathlib import Path
import signal

from bootstrap_conformance import digest, require


PACKAGES = {
    "0001-hello-world": (
        5, "58da64c0065c0b98706c5bd807eb8be9528812fad3d9bc6415e93dbdf3950375",
        "b95aa205594d5612b6fcfecaaf349e63ae39e06e02a62d03f7a0faf7e9d8705a",
    ),
    "0002-echo": (
        9, "b60b169b7ac668ab38951698f6c33323ef12c0804ead767551b0dfaa52f00227",
        "ddf943bafd22ff4c4eda1f7c9620666badfe71694ea004b56c1003b3ffd78605",
    ),
    "0003-calculator": (
        27, "a1d16f49cbb4e603a42722000fd9359d0f96dcc2bdff3120859bf3780d41c1dc",
        "0c1d3a9d3b4ad0749f1413d000395a563c1343ef9ffdd7601332651173d73ee8",
    ),
}
EMPTY_SHA256 = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"


def read_contracts(example_root):
    """Read exactly the process contracts in the three pinned example packages."""
    contracts = {}
    all_ids = set()
    for name, (count, snapshot, rules_sha256) in PACKAGES.items():
        package = example_root / name
        manifest = json.loads((package / "package.json").read_bytes())
        require((manifest["name"], manifest["snapshot_id"]) == (name, snapshot),
                f"{name}: package identity differs from the shared suite")
        rules = package / "contract_rules.json"
        require(digest(rules) == rules_sha256, f"{name}: contract bytes differ from the shared suite")
        cases = [rule["predicate"]["process"] for rule in json.loads(rules.read_bytes())
                 if rule["kind"] == "process_case"]
        ids = {case["id"] for case in cases}
        require(len(cases) == len(ids) == count and ids.isdisjoint(all_ids),
                f"{name}: missing or duplicate shared contract IDs")
        contracts[name] = {case["id"]: case for case in cases}
        all_ids.update(ids)
    return contracts


def checked_cases(cases, contracts, label):
    """Require the complete raw process observations, independent of receipt verdicts."""
    indexed = {case["case"]: case for case in cases}
    require(len(cases) == len(indexed) and indexed.keys() == contracts.keys(),
            f"{label}: missing, extra or duplicate contract IDs")
    for name, case in indexed.items():
        raw = contracts[name]
        sink = raw["stdoutSink"]
        expected = {stream: raw.get(stream, {}).get("hexBytes") for stream in ("stdout", "stderr")}
        require(case["argv_hex"] == raw.get("args", []) and case["stdin_hex"] == raw.get("stdin", "")
                and case["stdout_sink"] == sink and case["expected"] == expected | {"exit": raw["exit"]},
                f"{label}/{name}: process inputs differ from the pinned contract")
        actual = case["observed"]
        stderr, stdout, status = (actual[field] for field in ("stderr", "stdout", "exit"))
        require(isinstance(stderr, str) and bytes.fromhex(stderr).hex() == stderr
                and (isinstance(stdout, str) and bytes.fromhex(stdout).hex() == stdout
                     if sink == "capture" else stdout is None),
                f"{label}/{name}: incomplete raw streams")
        expected_exit = raw["exit"]
        require(type(status) is int and (
            status == expected_exit["code"] if "code" in expected_exit else
            expected_exit == {"nonzero": True} and
            (status > 0 or (sink == "broken_pipe" and status == -signal.SIGPIPE))
        ), f"{label}/{name}: wrong exit status")
        require(case["matched"] is True and all(expected[key] is None or expected[key] == actual[key]
                                                for key in expected), f"{label}/{name}: wrong raw streams")
    return indexed


def artifact(root, name):
    path = Path(name)
    require(path.is_absolute() and path.is_relative_to(root) and path.resolve(strict=True) == path
            and path.is_file(), f"expected a regular same-run artifact: {name}")
    return path


def emission(root, command, argv):
    require(command["argv"] == argv and type(command["exit"]) is int and command["exit"] == 0
            and command["stderr_sha256"] == EMPTY_SHA256, f"{command['name']}: invalid emission command")
    label = command["name"]
    require(Path(label).name == label, "invalid emission log name")
    path = artifact(root, root / f"{label}.stdout")
    require(artifact(root, root / f"{label}.stderr").stat().st_size == 0,
            f"{label}: compiler emitted a diagnostic")
    emitted = path.read_bytes()
    require(emitted and digest(path) == command["stdout_sha256"], f"{label}: absent or changed emission")
    return emitted


def check_package_suite(report, live_path, capture_root, root, example_root):
    """Validate normalized unified-launcher evidence without executing a compiler."""
    require(report["cycle_receipt_sha256"] == digest(live_path), "suite used a different live receipt")
    live = json.loads(live_path.read_bytes())
    hashes = live["hello_capture"]
    require(hashes.keys() == {path.name for path in capture_root.iterdir()}
            and all(digest(artifact(capture_root, capture_root / name)) == wanted for name, wanted in hashes.items()),
            "suite captures differ from the live receipt")
    require(set(report["passes"]) == set(live["levels"]) == {"O0", "O3"},
            "missing unified compiler optimization level")
    require(report["native_reference"].keys() == PACKAGES.keys(), "native baseline package inventory differs")
    contracts = read_contracts(example_root)
    baseline = {name: checked_cases(report["native_reference"][name], cases, f"native/{name}")
                for name, cases in contracts.items()}
    commands = {item["name"]: item for item in report["commands"]}
    require(len(commands) == len(report["commands"]), "duplicate suite command receipt")
    retired = {sha for level in live["levels"].values() for sha in level["retired_seed_elf_sha256"]}
    seed_modules = {item["rust_sha256"] for level in live["levels"].values()
                    for item in level["stage0_compiler_owned_outputs"].values()}
    rust_by_package, module_by_package = {}, {}
    executable_files = set()

    for label, passes in report["passes"].items():
        level = live["levels"][label]
        require(len(level["negative_link_controls"]) == 23
                and level["stage0_only_compiler_modules"]["after"]["total"] == 0,
                f"{label}: missing self-source omission controls")
        require([item["generation"] for item in passes] == [1, 2]
                and [item["generation"] for item in level["passes"]] == [1, 2],
                f"{label}: missing measured compiler generations")
        for stage, measured in zip(passes, level["passes"], strict=True):
            suffix = f"{label}-{stage['generation']}"
            for role, stem in (("producer", "producer"), ("launcher", "compiler")):
                measured_sha = measured[role]["assembled_rust_sha256"]
                require(stage[f"original_{role}_rust_sha256"] == measured_sha
                        == hashes[f"{stem}-{suffix}.rs"], f"{suffix}: measured {role} capture differs")
            require(stage["frozen_frames"] == measured["launcher"]["matched_compiler_frames"] == 22,
                    f"{suffix}: missing self-source frame parity")

            compiler = artifact(root, stage["compiler"]["path"])
            producer = artifact(root, stage["producer"]["path"])
            identities = {(item.st_dev, item.st_ino) for item in (compiler.stat(), producer.stat())}
            require(len(identities) == 2 and identities.isdisjoint(executable_files)
                    and digest(compiler) == stage["compiler"]["sha256"] not in retired
                    and digest(producer) == stage["producer"]["sha256"] not in retired,
                    f"{suffix}: compiler or producer identity differs")
            executable_files.update(identities)
            compiler_source = artifact(root, stage["compiler"]["rust"])
            build = commands[stage["compiler"]["build_command"]]
            require(build["exit"] == 0 and build["argv"][-3:] == [str(compiler_source), "-o", str(compiler)],
                    f"{suffix}: linked compiler source differs")
            compiler_rust = compiler_source.read_bytes()
            require(stage["packages"].keys() == PACKAGES.keys(), f"{suffix}: package inventory differs")
            for name, package in stage["packages"].items():
                context = f"{suffix}/{name}"
                checked = checked_cases(package["cases"], contracts[name], context)
                require(checked == baseline[name], f"{context}: exact process results differ from the native baseline")
                emitted = emission(root, commands[package["emit_command"]], [str(compiler), str(example_root / name)])
                rust = artifact(root, package["rust_path"])
                require(rust.read_bytes() == emitted and digest(rust) == package["rust_sha256"],
                        f"{context}: source differs from the compiler's complete output")
                require(rust_by_package.setdefault(name, emitted) == emitted,
                        f"{context}: complete Rust differs across compiler generations or optimization levels")

                projected = commands[package["projection_command"]]
                module = emission(root, projected, [str(producer), *package["projection_args"]])
                framed = artifact(root, projected["stdin"]["path"])
                require(digest(framed) == projected["stdin"]["sha256"] == package["authored_row_sha256"]
                        and projected["stdout_sha256"] == package["regenerated_module_sha256"] not in seed_modules
                        and compiler_rust.count(module) == 1,
                        f"{context}: package module lacks fresh producer and launcher provenance")
                require(module_by_package.setdefault(name, module) == module,
                        f"{context}: regenerated module differs across compiler generations or optimization levels")
