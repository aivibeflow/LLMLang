"""Audit the pinned unified captured-cycle receipt and optionally replay its ELFs."""

import argparse
from collections import Counter
from copy import deepcopy
from hashlib import sha256
import json
import signal
from pathlib import Path
import subprocess
import sys
import tempfile

from bootstrap import unified_package_cycle as suite
from bootstrap.native_example_cases import observe_cases
from bootstrap_conformance import BootstrapError, digest, native_artifact, require


REVISION = "675e644e0f5aa1ae55420be05a040ac0f3e152fe"
TREE = "e56426a9371c15b6a7be13eeb0832cf074960b5f"
RECEIPT = "fbc30ff4f96beeecac6e21ff744a2633e5a2ad680199a2f2fe9ef6119222ee6d"
COUNTS = {"hello": 5, "echo": 9, "calculator": 27}
EMPTY = sha256(b"").hexdigest()


def git(checkout, *args):
    return subprocess.check_output(["/usr/bin/git", "-C", checkout, *args], timeout=30)


def checked_cases(checkout, root):
    require(git(checkout, "rev-parse", f"{REVISION}^{{tree}}").decode().strip() == TREE, "unified source tree differs")
    revision = suite.hello.SOURCE
    require(git(checkout, "rev-parse", f"{revision}^{{tree}}").decode().strip() == suite.hello.TREE,
            "contract fixture tree differs")
    cases = {}
    for route, package in suite.EXAMPLES.items():
        inputs = {name: git(checkout, "show", f"{revision}:{(package / name).as_posix()}")
                  for name in ("contract_rules.json", "package.json")}
        for name, data in inputs.items():
            require((root / "source" / package / name).read_bytes() == data, f"{route}: archived {name} differs")
        contract = json.loads(inputs["contract_rules.json"])
        cases[route] = sorted((entry["predicate"]["process"] for entry in contract
                               if entry["kind"] == "process_case"), key=lambda case: case["id"])
        require(len(cases[route]) == COUNTS[route] == len({entry["id"] for entry in cases[route]}),
                f"{route}: checked-in case inventory differs")
    return cases


def check_cases(cases, observed, label):
    require(Counter(case["id"] for case in cases) == Counter(case["case"] for case in observed),
            f"{label}: contract ID inventory differs")
    by_id = {case["case"]: case for case in observed}
    for case in cases:
        row = by_id[case["id"]]
        streams = {name: case.get(name, {}).get("hexBytes") for name in ("stdout", "stderr")}
        require(row["argv_hex"] == case.get("args", []) and row["stdin_hex"] == case.get("stdin", "")
                and row["stdout_sink"] == case["stdoutSink"]
                and row["expected"] == streams | {"exit": case["exit"]},
                f"{label} {case['id']}: invocation differs from checked-in contract")
        outcome = row["observed"]
        require(row["matched"] and all(value is None or outcome[name] == value
                                       for name, value in streams.items()), f"{label}: contract stream mismatch")
        status = outcome["exit"]
        if "code" in case["exit"]:
            require(status == case["exit"]["code"], f"{label}: exact exit code differs")
        else:
            require(case["exit"] == {"nonzero": True}
                    and (status > 0 or (case["stdoutSink"] == "broken_pipe" and status == -signal.SIGPIPE)),
                    f"{label}: expected exit failure")


def check_stage(root, suffix, stage, commands, cases, baseline):
    require(stage["packages"].keys() == cases.keys(), f"{suffix}: package inventory differs")
    compiler = root / f"compiler-{suffix}"
    for route, relative in suite.EXAMPLES.items():
        row = stage["packages"][route]
        command = commands[f"{route}-package-{suffix}"]
        require(row["compiler_elf_sha256"] == stage["launcher_elf_sha256"]
                and command["argv"] == [str(compiler), str(root / "source" / relative)],
                f"{suffix} {route}: mixed compiler identity")
        require(command["exit"] == 0 and command["stderr_sha256"] == EMPTY
                and command["stdout_sha256"] == row["rust_sha256"],
                f"{suffix} {route}: wrong package emission receipt")
        check_cases(cases[route], row["cases"], f"{suffix} {route}")
        require(row["cases"] == baseline[route], f"{suffix} {route}: raw runtime observation differs from native baseline")


def rejection_controls(root, suffix, stage, commands, cases, baseline):
    def expect_failure(mutated_stage, mutated_commands, text):
        try:
            check_stage(root, suffix, mutated_stage, mutated_commands, cases, baseline)
        except BootstrapError as error:
            require(text in str(error), f"negative rejected at the wrong check: {error}")
        else:
            raise BootstrapError(f"negative passed: {text}")

    mixed = deepcopy(stage)
    mixed["packages"]["echo"]["compiler_elf_sha256"] = stage["producer_elf_sha256"]
    expect_failure(mixed, commands, "mixed compiler identity")
    path_mix = deepcopy(commands)
    path_mix[f"calculator-package-{suffix}"]["argv"][0] = str(root / "other-compiler")
    expect_failure(stage, path_mix, "mixed compiler identity")
    missing = deepcopy(stage)
    missing["packages"]["calculator"]["cases"].pop()
    expect_failure(missing, commands, "contract ID inventory differs")
    duplicate = deepcopy(stage)
    records = duplicate["packages"]["hello"]["cases"]
    records[1] = records[0]
    expect_failure(duplicate, commands, "contract ID inventory differs")
    return ["mixed compiler hash", "mixed compiler path", "omitted case", "duplicate case"]


def pinned_json(path, label):
    require(digest(path) == suite.PINNED[label], f"{label}: wrong upstream receipt pin")
    return json.loads(path.read_bytes())


def modules_for_stage(upstream, level, generation):
    origins = {}
    for route, receipt in upstream.items():
        records = receipt["stage_passes" if route == "calculator" else "passes"][level]
        matching = [item for item in records if item["generation"] == generation]
        require(len(matching) == 1, f"{route} {level}-{generation}: ambiguous upstream generation")
        item, = matching
        key = {"hello": "regenerated_module_sha256", "echo": "echo_compiler_module_sha256",
               "calculator": "calculator_module_sha256"}[route]
        product = {"hello": "hello_rust_sha256", "echo": "emitted_echo_rust_sha256",
                   "calculator": "calculator_rust_sha256"}[route]
        row = {"hello": "authored_source_row_sha256", "echo": "echo_module_row_sha256",
               "calculator": "portable_row_sha256"}[route]
        origins[route] = item[key], item[product], receipt[row]
    return origins


def replay(elf, args, cwd, env, data=b""):
    result = subprocess.run([elf, *args], cwd=cwd, env=env, input=data, capture_output=True, timeout=20)
    require(result.returncode == 0 and not result.stderr, f"{elf.name}: replay failed")
    return result.stdout


def checked_program(root, path, pin):
    artifact = root / path
    require(native_artifact(artifact)["sha256"] == pin, f"{artifact.name}: captured ELF differs")
    return artifact


def check_artifacts(args, root, scratch, receipt, level, stage, commands, cases, common, origins, cycle):
    generation = stage["generation"]
    suffix = f"{level}-{generation}"
    producer = checked_program(root, f"producer-{suffix}", stage["producer_elf_sha256"])
    compiler = checked_program(root, f"compiler-{suffix}", stage["launcher_elf_sha256"])
    require(producer != compiler, f"{suffix}: collapsed producer and launcher")
    source = compiler.with_suffix(".rs").read_bytes()
    require(sha256(source).hexdigest() == stage["launcher_rust_sha256"], f"{suffix}: launcher Rust differs")

    capture = args.captures / f"compiler-{suffix}.rs"
    record = [entry for entry in cycle["levels"][level]["passes"] if entry["generation"] == generation]
    require(len(record) == 1, f"{suffix}: ambiguous captured launcher generation")
    base_producer = (args.captures / f"producer-{suffix}.rs").read_bytes()
    producer_source = producer.with_suffix(".rs").read_bytes()
    producer_entry = b"\nfn main() -> std::process::ExitCode {"
    require(sha256(base_producer).hexdigest() == record[0]["producer"]["assembled_rust_sha256"]
            and producer_source.startswith(base_producer.replace(producer_entry,
                b"\nfn original_main() -> std::process::ExitCode {", 1)), f"{suffix}: captured producer source differs")
    producer_link = commands[f"build-producer-{suffix}"]
    require(producer_link["exit"] == 0
            and producer_link["argv"][-3:] == [str(producer.with_suffix(".rs")), "-o", str(producer)],
            f"{suffix}: wrong producer link invocation")
    base = capture.read_bytes()
    require(sha256(base).hexdigest() == record[0]["launcher"]["assembled_rust_sha256"]
            and source.startswith(base.replace(b"\nfn main() {", b"\nfn original_main() {", 1)),
            f"{suffix}: launcher did not preserve its captured source")
    require({stage["producer_elf_sha256"], stage["launcher_elf_sha256"]}.isdisjoint(
        cycle["levels"][level]["retired_seed_elf_sha256"]), f"{suffix}: retired seed used")
    link = commands[f"build-compiler-{suffix}"]
    require(link["exit"] == 0 and link["argv"][-3:] == [str(compiler.with_suffix(".rs")), "-o", str(compiler)]
            and digest(Path(link["argv"][0])) == suite.PINNED["rustc"], f"{suffix}: wrong launcher link invocation")
    archive = args.captures / (suite.cycle.ARCHIVE + ("-opt.rlib" if level == "O3" else ".rlib"))
    require(f"llmlang_native={archive}" in link["argv"]
            and digest(archive) == cycle["levels"][level]["host_link_inputs"]["stdio_archive_sha256"],
            f"{suffix}: wrong stdio link input")

    env = {"LC_ALL": "C", "LLMLANG_BOOTSTRAP_DEPENDENCIES": str(root / "source/draft/packages")}
    require(stage["linked_modules"].keys() == cases.keys() == receipt["module_rows"].keys(),
            f"{suffix}: module inventory differs")
    for route, relative in suite.EXAMPLES.items():
        row = stage["packages"][route]
        frame = root / f"{route}-compiler.frame"
        frame_pin = receipt["module_rows"][route]
        command = commands[f"regenerate-{route}-{suffix}"]
        module = (root / f"regenerate-{route}-{suffix}.stdout").read_bytes()
        scoped = (f"mod {route}_projector {{\nuse super::{{projector_append, projector_bytes}};\npub(super) ".encode()
                  + module + b"\n}\n")
        module_pin, rust_pin, row_pin = origins[route]
        require(command["argv"] == [str(producer), *frame_pin["pins"]]
                and command["stdin"] == {"path": str(frame), "sha256": digest(frame)}
                and digest(frame) == frame_pin["sha256"] == row_pin and command["exit"] == 0 and command["stderr_sha256"] == EMPTY
                and sha256(module).hexdigest() == command["stdout_sha256"] == stage["linked_modules"][route] == module_pin
                and source.count(scoped) == 1, f"{suffix} {route}: regenerated link origin differs")

        program = checked_program(root, f"{route}-{suffix}", row["program_elf_sha256"])
        rust = program.with_suffix(".rs").read_bytes()
        require(sha256(rust).hexdigest() == row["rust_sha256"] == rust_pin and rust == common.setdefault(route, rust),
                f"{suffix} {route}: complete Rust bytes differ")
        build = commands[f"build-{route}-{suffix}"]
        require(build["exit"] == 0 and build["argv"][-3:] == [str(program.with_suffix(".rs")), "-o", str(program)],
                f"{suffix} {route}: wrong program link")
        if args.replay:
            require(replay(producer, frame_pin["pins"], scratch, env, frame.read_bytes()) == module,
                    f"{suffix} {route}: replayed module differs")
            require(replay(compiler, [root / "source" / relative], scratch, env) == rust,
                    f"{suffix} {route}: replayed Rust differs")
            require(observe_cases(program, cases[route], scratch) == row["cases"],
                    f"{suffix} {route}: replayed raw runtime differs")


def audit(args):
    root = args.proof_directory.resolve(strict=True)
    args.captures = args.captures.resolve(strict=True)
    path = root / "unified-package-cycle.json"
    require(digest(path) == RECEIPT, "unified receipt differs from pinned run")
    receipt = json.loads(path.read_bytes())
    require(receipt["scope"] == "captured-measured-cycle-unified-package-suite"
            and receipt["input_pins"] == suite.PINNED, "unexpected unified receipt profile")
    commands = {command["name"]: command for command in receipt["commands"]}
    require(len(commands) == len(receipt["commands"]), "duplicate command record")
    cases = checked_cases(args.checkout.resolve(strict=True), root)
    native = pinned_json(args.native_receipt, "native_receipt")
    baseline = receipt["native_baseline"]
    for route, relative in suite.EXAMPLES.items():
        row = native["programs"][relative.name]
        require(baseline[route] == row["cases"], f"{route}: historical native baseline differs")
        check_cases(cases[route], baseline[route], f"native {route}")
    require(set(receipt["native_replays"]) == {"hello", "echo"}, "unexpected native replay inventory")
    for route, item in receipt["native_replays"].items():
        require(item["cases"] == baseline[route], f"{route}: retained native replay differs")
    upstream = {route: pinned_json(getattr(args, f"{route}_receipt"), f"{route}_receipt") for route in suite.EXAMPLES}
    cycle = pinned_json(args.cycle_receipt, "cycle_receipt")
    common, configurations = {}, {}
    require(set(receipt["stages"]) == {"O0", "O3"}, "unexpected optimization inventory")
    first = receipt["stages"]["O0"][0]
    negatives = rejection_controls(root, "O0-1", first, commands, cases, baseline)
    with tempfile.TemporaryDirectory(prefix="adr016-unified-audit-") as scratch:
        for level, stages in receipt["stages"].items():
            require([stage["generation"] for stage in stages] == [1, 2], "unexpected measured generation inventory")
            for stage in stages:
                generation = stage["generation"]
                suffix = f"{level}-{generation}"
                check_stage(root, suffix, stage, commands, cases, baseline)
                origins = modules_for_stage(upstream, level, generation)
                check_artifacts(args, root, scratch, receipt, level, stage, commands, cases, common, origins, cycle)
                configurations[suffix] = {
                    "compiler": str(root / f"compiler-{suffix}"), "compiler_sha256": stage["launcher_elf_sha256"],
                    "producer_sha256": stage["producer_elf_sha256"], "modules": stage["linked_modules"],
                    "cases": sum(len(group["cases"]) for group in stage["packages"].values()),
                }
    return {"source_revision": REVISION, "receipt_sha256": RECEIPT, "scope": "unified-captured-cycle-audit",
            "configurations": configurations, "case_ids": {k: [r["id"] for r in v] for k, v in cases.items()},
            "complete_rust_sha256": {route: sha256(data).hexdigest() for route, data in common.items()},
            "calculator_native_baseline": "historical receipt",
            "replayed_captured_elfs": args.replay, "negative_controls": negatives}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "proof-directory", "captures", "native-receipt", "hello-receipt",
                 "echo-receipt", "calculator-receipt", "cycle-receipt"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    parser.add_argument("--replay", action="store_true", help="rerun captured producers, compilers and programs")
    try:
        print(json.dumps(audit(parser.parse_args()), sort_keys=True, indent=2))
    except (BootstrapError, OSError, ValueError, KeyError, subprocess.SubprocessError) as exc:
        print(exc, file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
