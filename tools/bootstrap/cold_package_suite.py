"""Supply fresh authored inputs to the pinned unified package verifier."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import sys
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from bootstrap_conformance import BootstrapError, digest, require
from package_suite_receipt import EMPTY_SHA256, artifact, check_package_suite


def authenticated_publication(source, example, package, frame, parts, pins, inventory, signature, plain,
                              *, body=None, example_field_sha256=None):
    """Bind a portable row to the MCP publication and checked-in file inventory."""
    manifest = json.loads((package / "package.json").read_bytes())
    require(manifest["snapshot_id"] == pins[1] and parts[0] == pins[2].encode()
            and parts[2] == plain.encode() == pins[3].encode()
            and parts[3] == parts[6] == pins[4].encode() and parts[7] == signature.encode()
            and not (parts[4] or parts[5]) and (body is None or parts[1] == body.encode()),
            f"{example.name}: freshly published portable row does not match the authenticated metadata")
    require(all(len(value) == 64 and bytes.fromhex(value).hex() == value for value in pins[1:]),
            f"{example.name}: invalid publication selector")
    require(bool(inventory) and len({entry[0] for entry in inventory}) == len(inventory),
            f"{example.name}: empty or duplicate authoritative inventory")
    for name, size, checksum, *role in inventory:
        package_name, separator, relative = name.partition("/")
        require(separator and relative and package_name in {"root", "builtin", "stdlib", "syscalls"},
                f"{example.name}: invalid authoritative file path")
        root = source / (example if package_name == "root" else Path("draft/packages") / package_name)
        file = artifact(root, root / relative)
        require(type(size) is int and file.stat().st_size == size and digest(file) == checksum,
                f"{example.name}: authoritative bytes differ for {name}")
        if role:
            expected = {"root/functions.dump": "F", "root/function_signatures.dump": "S"}.get(name, "-")
            require(role == [expected], f"{example.name}: invalid authoritative file role")
    authority = sha256(b"".join(bytes.fromhex(item[2]) for item in inventory)).hexdigest()
    result = {"portable_package": str(package), "pins": list(pins), "row_sha256": sha256(frame).hexdigest(),
              "inventory": [list(item) for item in inventory], "authority_sha256": authority}
    if example_field_sha256 is not None:
        result["example_field_sha256"] = example_field_sha256
    return result


def publish_modules(args, inputs, unified, echo):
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
        package = run.root / "portable-package"
        body, example_field_sha256 = None, None
        if route == "calculator":
            frame, parts, pins, inventory = calc.compile_portable(
                run, args, source, source / example, unified.calc.package_rows(source / example),
            )
        else:
            if route == "echo":
                example_frame, records = cycle.selected_frame(source / example)
                frame_path = run.root / "selected-example.frame"
                frame_path.write_bytes(example_frame)
                example_field_sha256 = digest(frame_path)
                require(example_field_sha256 == echo.echo.FIELD_SHA, "pinned Echo example field bytes differ")
                body, inventory = echo.authored_echo(source, cycle, fields, rows, example_frame, records)
                snapshot, implementation = cycle.publish_portable(run, args, source, body, profile=echo.PROFILE)
                dependencies = ("builtin", "stdlib", "syscalls")
            else:
                body, inventory = cycle.authored_module(source, rows)
                snapshot, implementation = cycle.publish_portable(run, args, source, body)
                dependencies = ("builtin", "stdlib")
            frame, _ = cycle.selected_frame(package)
            require(0 < len(frame) <= 16384, f"{route}: portable row exceeds its existing transport bound")
            parts = cycle.split_frame(frame)
            pins = (f"project-{route}-module", snapshot, implementation, fields.PLAIN, parts[3].decode(),
                    *(unified.seed_suite.SNAPSHOTS[name] for name in dependencies))
        result[route] = authenticated_publication(
            source, example, package, frame, parts, pins, inventory, cycle.SIGNATURE, fields.PLAIN,
            body=body, example_field_sha256=example_field_sha256,
        )
    path = inputs / "fresh-publications.json"
    path.write_text(json.dumps({"cycle_receipt_sha256": digest(args.cycle_receipt), "publications": result},
                               indent=2, sort_keys=True) + "\n", encoding="utf-8")
    return path


def checked_publications(report, receipt):
    modules = report["module_rows"]
    require(modules.keys() == receipt.keys() == {"hello", "echo", "calculator"},
            "wrong authenticated publication inventory")
    for route, expected in receipt.items():
        actual = modules[route]
        fields = (("pins", "pins"), ("sha256", "row_sha256"), ("publication", "portable_package"),
                  ("authoritative_files", "inventory"), ("authority_sha256", "authority_sha256"))
        require(all(actual[observed] == expected[recorded] for observed, recorded in fields),
                f"{route}: unified verifier authenticated different fresh publication inputs")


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
            "passes": passes}


def prove(args):
    import bootstrap
    from bootstrap import unified_package_cycle as unified

    bootstrap.__path__.append(str(args.echo_tools / "tools/bootstrap"))
    from bootstrap import echo_stage_cycle as echo

    publications = publish_modules(args, args.output.with_name("package-publications"), unified, echo)
    recorded = json.loads(publications.read_bytes())
    for route, item in recorded["publications"].items():
        setattr(args, f"{route}_publication", Path(item["portable_package"]))
    measured = ("cycle_receipt", "frame_parity", "sha_rust", "reader")
    input_pins = unified.PINNED | {key: digest(getattr(args, key)) for key in measured}
    require(recorded["cycle_receipt_sha256"] == input_pins["cycle_receipt"],
            "publications refer to a different live cycle")
    with patch.object(unified, "PINNED", input_pins):
        report_path = unified.verify(args)
    report = json.loads(report_path.read_bytes())
    require(report["scope"] == "captured-measured-cycle-unified-package-suite"
            and report["input_pins"] == input_pins
            and not any(report[key] for key in ("reference_pins", "native_baseline", "native_replays")),
            "wrong fresh unified package receipt or unexpected historical observations")
    checked_publications(report, recorded["publications"])
    live = json.loads(args.cycle_receipt.read_bytes())
    check_package_suite(normalized(report, live, args.output, unified.EXAMPLES),
                        args.cycle_receipt, args.captures, args.output, args.output / "source/draft/examples")
    provenance = args.output / "cold-input-provenance.json"
    provenance.write_text(json.dumps({
        "scope": "adr016-cold-unified-package-inputs",
        "unified_receipt_sha256": digest(report_path),
        "live_receipt_sha256": digest(args.cycle_receipt),
        "fresh_publications_sha256": digest(publications),
        "native_parity": "unmeasured",
    }, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    return provenance


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    names = ("checkout", "output", "captures", "cycle-receipt", "frame-parity", "sha-rust",
             "reader", "server", "rustc", "linker", "z3", "echo-tools")
    for name in names:
        parser.add_argument(f"--{name}", type=Path, required=True)
    try:
        print(prove(parser.parse_args()))
    except (BootstrapError, KeyError, TypeError, ValueError, OSError) as error:
        parser.exit(1, f"{error}\n")


if __name__ == "__main__":
    main()
