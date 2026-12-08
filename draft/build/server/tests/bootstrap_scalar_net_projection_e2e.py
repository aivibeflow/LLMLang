"""Regenerate the launcher entry and both portable projector leaves."""

import argparse
import json
import os
from pathlib import Path
import runpy
import subprocess
import tempfile

from bootstrap_scalar_call_projection_e2e import corrupt_hash, field_spans
from bootstrap_scalar_e2e import PACKAGES, kernel, run_rust
from bootstrap_scalar_lsc_e2e import EXAMPLES
from bootstrap_scalar_own_launch_e2e import compiler_inputs
from bootstrap_scalar_own_validator_e2e import observe_functions
from bootstrap_scalar_recursive_emitter_e2e import compile_rust, digest
from bootstrap_scalar_recursive_entry_e2e import TRANSPORT, missing_entry_control, prepare_producer, runtime_source
from bootstrap_scalar_recursive_launcher_e2e import RUNTIME, extract_parent, first_generation
from bootstrap_scalar_recursive_validator_e2e import run_cases
from mcp_e2e import server, shutdown_suite_daemons


LEAVES = ("field_end", "emitter_projector")
REGENERATED = ("command_main", *LEAVES)


def portable_requests(observer, receipt):
    deps = tuple(receipt["dependencies"][name] for name in ("builtin", "stdlib"))
    identities = {
        name: tuple(receipt["source_rows"][name][key] for key in ("implementation", "contract", "signature"))
        for name in LEAVES
    }
    observed = observe_functions(observer, PACKAGES / "bootstrap_scalar", identities)
    argv = {name: ("project-launcher-projector", *identities[name], *deps) for name in LEAVES}
    emitter = observed["emitter_projector"]
    body = field_spans(emitter)[1]
    altered = emitter[body].replace(b"0123456789abcdef", b"0123456789abcde0", 1)
    assert altered != emitter[body]
    wrong_contract = list(argv["field_end"])
    wrong_contract[2] = corrupt_hash(wrong_contract[2].encode(), 0).decode()
    return [
        *[(name, argv[name], observed[name], 0) for name in LEAVES],
        ("field-end-wrong-contract", wrong_contract, observed["field_end"], 1),
        ("emitter-projector-altered-source", argv["emitter_projector"],
         emitter[:body.start] + altered + emitter[body.stop:], 1),
    ]


def missing_symbol_control(work, name, source, level, symbol, archive=None):
    path = work / f"missing-{name}-O{level}.rs"
    path.write_bytes(source)
    output = path.with_suffix("")
    args = [
        os.environ.get("RUSTC", "rustc"), "--edition=2021", "--target", "x86_64-unknown-linux-gnu",
        "-C", f"opt-level={level}", "-C", "overflow-checks=yes",
    ]
    if archive is not None:
        args += ["--extern", f"llmlang_native={archive}"]
    proc = subprocess.run([*args, str(path), "-o", str(output)], cwd=work, capture_output=True, timeout=45)
    assert proc.returncode != 0 and b"E0425" in proc.stderr and symbol.encode() in proc.stderr, proc.stderr
    assert not output.exists()
    return {"exit_status": proc.returncode, "diagnostic": "E0425", "missing_symbol": symbol,
            "rust_sha256": digest(source)}


def measure(work, prepared, entry_requests, requests, receipt):
    isolated = work / "seed-free"
    isolated.mkdir()
    for initial in prepared.values():
        initial["seed"].unlink()
    assert all(not initial["seed"].exists() for initial in prepared.values())

    for level, initial in prepared.items():
        label = f"O{level}"
        proof = receipt["levels"][label]
        stage0 = proof["stage0_compiler_owned_outputs"]
        expected = {}
        for name in REGENERATED:
            discarded = isolated / f"discarded-{label}-{name}.rs"
            discarded.write_bytes(initial["source_modules"].pop(name))
            expected[name] = digest(discarded.read_bytes())
            assert expected[name] == stage0[name]["rust_sha256"]
            discarded.unlink()
        assert len(initial["source_modules"]) == 16

        shared = initial["entry_producer"].pop("field_end")
        assert digest(shared) == expected["field_end"]
        producer_bootstrap = initial["entry_producer"]
        assert set(producer_bootstrap) == {"project_command_entry", "lower_command_entry"}
        projected = initial["baseline"]
        passes = []
        producer_dependencies = proof["entry_producer_stage0_inputs"]
        field_producer = proof["stage0_seed_elf_sha256"]
        runtime_producer = field_producer
        controls = {}
        for generation in (1, 2):
            if generation == 2:
                controls["producer_without_field_end"] = missing_symbol_control(
                    isolated, "producer-field-end", b"\n".join([*producer_bootstrap.values(), TRANSPORT]),
                    level, "field_end",
                )

            producer_source = isolated / f"producer-{label}-{generation}.rs"
            producer_source.write_bytes(b"\n".join([*producer_bootstrap.values(), shared, TRANSPORT]))
            producer = producer_source.with_suffix("")
            compile_rust(producer_source, producer, level)
            producer_elf = producer.read_bytes()
            assert producer_elf.startswith(bytes((0x7F,)) + b"ELF")
            producer_hash = digest(producer_elf)
            produced = run_cases(producer, entry_requests, cwd=isolated)
            for name in REGENERATED:
                case = "canonical-entry" if name == "command_main" else name
                assert digest(produced[case]) == expected[name], (label, name)
            replacements = {"command_main": produced["canonical-entry"],
                            **{name: produced[name] for name in LEAVES}}
            assert all(not (isolated / f"discarded-{label}-{name}.rs").exists() for name in REGENERATED)

            if generation == 1:
                without_main = isolated / f"missing-main-{label}.rs"
                without_main.write_bytes(runtime_source({
                    **initial["source_modules"], **{name: replacements[name] for name in LEAVES},
                }, projected))
                controls["launcher_without_entry"] = missing_entry_control(
                    isolated, without_main, without_main.with_suffix(""), initial["archive"], level,
                )
                controls["launcher_without_emitter_projector"] = missing_symbol_control(
                    isolated, "launcher-emitter-projector",
                    runtime_source({
                        **initial["source_modules"], "command_main": replacements["command_main"],
                        "field_end": replacements["field_end"],
                    }, projected), level, "lower_emitter", archive=initial["archive"],
                )

            source = isolated / f"compiler-{label}-{generation}.rs"
            source.write_bytes(runtime_source({**initial["source_modules"], **replacements}, projected))
            binary = source.with_suffix("")
            compile_rust(source, binary, level, archive=initial["archive"])
            inputs = {
                **{name: {**stage0[name], "origin": "stage0"} for name in initial["source_modules"]},
                **{name: {"origin": f"producer_pass_{generation}", "rust_sha256": digest(replacements[name]),
                          "producer_elf_sha256": producer_hash} for name in REGENERATED},
                **{name: {"origin": "stage0" if generation == 1 else "launcher_pass_1",
                          "rust_sha256": digest(projected[name]), "producer_elf_sha256": runtime_producer}
                   for name in RUNTIME},
            }
            projected = run_cases(binary, requests, cwd=isolated)
            assert projected == initial["baseline"]
            for name, (data, status) in compiler_inputs().items():
                assert kernel(binary, data, status=status) == initial["frames"][name], name
            run_rust(isolated, kernel(binary, projected["call"]), EXAMPLES)
            elf = binary.read_bytes()
            assert elf.startswith(bytes((0x7F,)) + b"ELF")
            runtime_producer = digest(elf)
            passes.append({
                "generation": generation,
                "producer": {
                    "executed_elf_sha256": producer_hash,
                    "assembled_rust_sha256": digest(producer_source.read_bytes()),
                    "compiler_owned_inputs": {
                        **{name: producer_dependencies[name] for name in producer_bootstrap},
                        "field_end": {"origin": "stage0_warmup" if generation == 1 else "producer_pass_1",
                                      "rust_sha256": digest(shared), "producer_elf_sha256": field_producer},
                    },
                    "outputs": {name: {"rust_sha256": digest(data), "producer_elf_sha256": producer_hash}
                                for name, data in replacements.items()},
                    "cases": {name: {"status": status, "argv": argv, "stdin_sha256": digest(data),
                                      "stdout_sha256": digest(produced[name])}
                              for name, argv, data, status in entry_requests},
                },
                "launcher": {
                    "executed_elf_sha256": runtime_producer,
                    "assembled_rust_sha256": digest(source.read_bytes()),
                    "compiler_owned_inputs": inputs,
                    "runtime_outputs": {name: {"rust_sha256": digest(projected[name]),
                                               "producer_elf_sha256": runtime_producer} for name in RUNTIME},
                    "matched_projections": len(requests),
                    "matched_compiler_frames": len(initial["frames"]),
                },
            })
            shared = replacements["field_end"]
            field_producer = producer_hash
            producer.unlink()
            producer_source.unlink()
            binary.unlink()

        proof.update({
            "native_seed_executables_removed": len(prepared),
            "discarded_stage0_launcher_rust": expected,
            "negative_link_controls": controls,
            "stage0_only_compiler_modules": {
                "before": {"launcher": 18, "producer_only": 2, "total": 20},
                "after": {"launcher": len(initial["source_modules"]), "producer_only": len(producer_bootstrap),
                          "total": len(initial["source_modules"]) + len(producer_bootstrap)},
            },
            "host_producer_transport_sha256": digest(TRANSPORT),
            "passes": passes,
        })
        print(f"{label}: 20→18 Stage 0-only compiler modules, three missing-module controls, "
              f"{len(entry_requests)} producer cases and {len(requests)} launcher projections per pass, "
              f"{len(initial['frames'])} compiler frames matched", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("reader_checkout", type=Path)
    parser.add_argument("--receipt", type=Path, help="write the verified execution receipt as JSON")
    args = parser.parse_args()
    reader = args.reader_checkout.resolve()
    observer_factory = runpy.run_path(
        str(reader / "draft/build/server/tests/bootstrap_spg_framing_e2e.py")
    )["make_byte_observer"]

    with tempfile.TemporaryDirectory() as directory:
        work = Path(directory)
        parent = extract_parent(work)
        try:
            with server(args.server.resolve(), work / "state") as client:
                packages = {
                    name: client.call("import_package", {"path": str(PACKAGES / name)})
                    for name in ("builtin", "syscalls", "stdlib", "bootstrap_scalar")
                }
                prior = client.call("import_package", {"path": str(parent)})
                provider = client.call("import_package", {"path": str(PACKAGES / "bootstrap_scalar_stdio")})
                reader_snapshot = client.call("import_package", {
                    "path": str(reader / "draft/packages/bootstrap_spg_framing"),
                })
                observer = observer_factory(client, reader_snapshot)
                prepared, requests, receipt = first_generation(
                    client, observer, packages, provider, parent, prior["snapshot_id"],
                )
                entry_requests = prepare_producer(
                    client, observer, packages, parent, prior["snapshot_id"], prepared, receipt,
                )
                entry_requests += portable_requests(observer, receipt)
                receipt["reader_snapshot"] = reader_snapshot["snapshot_id"]
                receipt["rustc_version"] = subprocess.check_output(
                    [os.environ.get("RUSTC", "rustc"), "--version"], text=True,
                ).strip()
        finally:
            shutdown_suite_daemons()
        measure(work, prepared, entry_requests, requests, receipt)
    if args.receipt is not None:
        args.receipt.write_text(json.dumps(receipt, indent=2, sort_keys=True) + "\n")
    print("bootstrap_scalar_net_projection_e2e: passed")


if __name__ == "__main__":
    main()
