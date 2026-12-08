"""Supply fresh authored inputs to the pinned unified package verifier."""

import argparse
import json
from pathlib import Path
import shutil
import sys
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from bootstrap_conformance import BootstrapError, digest, require
from package_suite_receipt import EMPTY_SHA256, check_package_suite


REFERENCES = {
    "hello_receipt": ("hello-stage-cycle.json", "702235e52474a9b6292677380fb84047b1a62385eb7e8cb16a134ae1c93b3936"),
    "echo_receipt": ("echo-stage-cycle.json", "5e34a942fadf4e467f6b5cf73bbcd3cfd666884247cd2d4e7980f3e624c50217"),
    "calculator_receipt": ("calculator-stage-cycle.json",
                           "a530b3fac148775e2233e07d5d11e8c8d1a43fc96ae69c0d397b5b1d7f6066e3"),
    "native_receipt": ("native-baseline.json", "c2d5b9caa6166d0a89fa5685b23d2c2aeaede74fb5204de9e864482ee21f8e21"),
}


def reference_paths(directory):
    paths = {key: directory / name for key, (name, _) in REFERENCES.items()}
    for key, path in paths.items():
        require(path.is_file() and digest(path) == REFERENCES[key][1], f"missing or changed reference: {path.name}")
    return paths


def publish_modules(args, inputs, references, unified, echo):
    from bootstrap_conformance import Run

    inputs.mkdir()
    cycle, fields, calc = unified.cycle, unified.hello, unified.calc_cycle
    source = inputs / "source"
    source.mkdir()
    packages = unified.seed_suite.PACKAGES
    fields.archive(args.checkout, fields.SOURCE,
                   [*unified.EXAMPLES.values(), *(packages / name for name in unified.seed_suite.DEPENDENCIES)], source)
    fields.archive(args.checkout, fields.READER, [packages / "bootstrap_spg_framing"], source)
    rows = fields.reader_rows(source)
    result = {}
    for route, example in unified.EXAMPLES.items():
        run = Run(inputs / route, inputs)
        run.environment.update(RUSTC=str(args.rustc), Z3=str(args.z3))
        if route == "calculator":
            calc.compile_portable(run, args, source, source / example, unified.calc.package_rows(source / example))
        elif route == "echo":
            frame, records = cycle.selected_frame(source / example)
            frame_path = run.root / "selected-example.frame"
            frame_path.write_bytes(frame)
            require(digest(frame_path) == echo.echo.FIELD_SHA, "pinned Echo example field bytes differ")
            body, _ = echo.authored_echo(source, cycle, fields, rows, frame, records)
            cycle.publish_portable(run, args, source, body, profile=echo.PROFILE)
        else:
            body, _ = cycle.authored_module(source, rows)
            cycle.publish_portable(run, args, source, body)
        key = f"{route}_receipt"
        reference = run.root / references[key].name
        shutil.copyfile(references[key], reference)
        result[key] = reference
    return result


def normalized(report, live, root, examples):
    """Map the pinned verifier's logs to the gate's receipt checks."""
    commands = {item["name"]: item for item in report["commands"]}
    require(len(commands) == len(report["commands"]), "duplicate command in unified receipt")
    passes = {}
    for label, stages in report["stages"].items():
        passes[label] = []
        for stage, origin in zip(stages, live["levels"][label]["passes"], strict=True):
            suffix = f"{label}-{stage['generation']}"
            require(set(stage["packages"]) == set(stage["linked_modules"]) == examples.keys()
                    and len(stage["package_refusals"]) == 11
                    and len(set(stage["package_refusals"])) == 11, f"{suffix}: unified package controls differ")
            compiler = root / f"compiler-{suffix}"
            producer = root / f"producer-{suffix}"
            require(digest(compiler.with_suffix(".rs")) == stage["launcher_rust_sha256"],
                    f"{suffix}: launcher source receipt differs")
            packages = {}
            for route, product in stage["packages"].items():
                require(product["compiler_elf_sha256"] == stage["launcher_elf_sha256"],
                        f"{suffix}/{route}: package used another compiler")
                for control in ("wrong-pin", "other-package-row"):
                    rejected = commands[f"{route}-{control}-{suffix}"]
                    require(rejected["exit"] == 1 and rejected["argv"][0] == str(producer)
                            and rejected["stdout_sha256"] == rejected["stderr_sha256"] == EMPTY_SHA256,
                            f"{suffix}/{route}: missing producer refusal")
                frame = report["module_rows"][route]
                packages[examples[route].name] = {
                    "cases": product["cases"], "rust_sha256": product["rust_sha256"],
                    "rust_path": str(root / f"{route}-{suffix}.rs"),
                    "emit_command": f"{route}-package-{suffix}",
                    "projection_command": f"regenerate-{route}-{suffix}", "projection_args": frame["pins"],
                    "regenerated_module_sha256": stage["linked_modules"][route], "authored_row_sha256": frame["sha256"],
                }
            passes[label].append({
                "generation": stage["generation"], "frozen_frames": stage["frozen_v22_frames"],
                "original_producer_rust_sha256": origin["producer"]["assembled_rust_sha256"],
                "original_launcher_rust_sha256": origin["launcher"]["assembled_rust_sha256"],
                "compiler": {"path": str(compiler), "sha256": stage["launcher_elf_sha256"],
                             "rust": str(compiler.with_suffix(".rs")), "build_command": f"build-compiler-{suffix}"},
                "producer": {"path": str(producer), "sha256": stage["producer_elf_sha256"]},
                "packages": packages,
            })
    return {"cycle_receipt_sha256": report["input_pins"]["cycle_receipt"], "commands": report["commands"],
            "native_reference": {examples[key].name: cases for key, cases in report["native_baseline"].items()},
            "passes": passes}


def prove(args):
    import bootstrap
    from bootstrap import unified_package_cycle as unified

    bootstrap.__path__.append(str(args.echo_tools / "tools/bootstrap"))
    from bootstrap import echo_stage_cycle as echo

    references = reference_paths(args.reference_receipts)
    historical_pins = {key: pin for key, (_, pin) in REFERENCES.items()}
    require(all(unified.PINNED[key] == pin for key, pin in historical_pins.items()),
            "comparison receipts differ from the pinned verifier")
    # No compiler artifacts come from the comparison directory. Each reference
    # receipt is paired with a new authored publication by the current daemon.
    publications = publish_modules(args, args.output.with_name("package-publications"), references, unified, echo)
    for key, path in {**publications, "native_receipt": references["native_receipt"]}.items():
        setattr(args, key, path)
    measured = ("cycle_receipt", "frame_parity", "sha_rust", "reader")
    input_pins = unified.PINNED | {key: digest(getattr(args, key)) for key in measured}
    with patch.object(unified, "PINNED", input_pins):
        report_path = unified.verify(args)
    report = json.loads(report_path.read_bytes())
    require(report["scope"] == "captured-measured-cycle-unified-package-suite"
            and report["input_pins"] == input_pins, "wrong unified package receipt")
    live = json.loads(args.cycle_receipt.read_bytes())
    check_package_suite(normalized(report, live, args.output, unified.EXAMPLES),
                        args.cycle_receipt, args.captures, args.output, args.output / "source/draft/examples")
    provenance = args.output / "cold-input-provenance.json"
    provenance.write_text(json.dumps({
        "scope": "adr016-cold-unified-package-inputs",
        "unified_receipt_sha256": digest(report_path),
        "live_receipt_sha256": digest(args.cycle_receipt),
        "publication_roots": {key: str(path.parent / "portable-package") for key, path in publications.items()},
        "comparison_receipts": historical_pins,
        "native_comparison_origin": "historical-native-observations",
        "retained_native_replays": sorted(report["native_replays"]),
    }, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    return provenance


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    names = ("checkout", "output", "captures", "cycle-receipt", "frame-parity", "sha-rust",
             "reader", "server", "rustc", "linker", "z3", "echo-tools", "reference-receipts")
    for name in names:
        parser.add_argument(f"--{name}", type=Path, required=True)
    try:
        print(prove(parser.parse_args()))
    except (BootstrapError, KeyError, TypeError, ValueError, OSError) as error:
        parser.exit(1, f"{error}\n")


if __name__ == "__main__":
    main()
