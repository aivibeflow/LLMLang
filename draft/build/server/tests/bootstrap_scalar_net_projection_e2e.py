"""Regenerate the launcher entry and the portable projector dependency group."""

import argparse
import io
import json
import os
from pathlib import Path
import runpy
import subprocess
import tarfile
import tempfile

from bootstrap_scalar_call_projection_e2e import corrupt_hash, field_spans
from bootstrap_scalar_e2e import PACKAGES, kernel, run_rust
from bootstrap_scalar_lsc_e2e import EXAMPLES
from bootstrap_scalar_own_guard_e2e import rows
from bootstrap_scalar_own_launch_e2e import compiler_inputs
from bootstrap_scalar_own_validator_e2e import observe_functions
from bootstrap_scalar_recursive_emitter_e2e import compile_rust, digest, pins
from bootstrap_scalar_recursive_entry_e2e import TRANSPORT, missing_entry_control, prepare_producer, runtime_source
from bootstrap_scalar_recursive_launcher_e2e import RUNTIME, extract_parent, first_generation
from bootstrap_scalar_recursive_validator_e2e import run_cases
from mcp_e2e import server, shutdown_suite_daemons


# Rust emitted from the unchanged rows at 59732e043ee8d20d2024aad8f5274ace8863fa15.
# The original general projector produced these bytes before the scanner moved.
PARENT_SCANNER_RUST_SHA256 = {
    "token": "3a62c60ea79550f28e1064c57cc26ae476c7b78557b7796c4fa83baa7bfac0e0",
    "quoted": "46b2bfd7ee429c08d66eb5cd4cfbafe30005360d4ee57b0ec44412fd7947a659",
    "read_i32": "a79dd04565f2a0c454512af03ce4cfc032252cddd90e82eeaf800c413b88660b",
    "operator": "5ad8d28fec4cce7eac100e5958e201afa3966dc6d250acef32eac5d5ab0867ad",
    "parse_helper": "544af434c27209b499cb3c75fd521880f1e8705afe4d86e9c856df8978563dee",
}
# These exact bytes come from the general projector at the v20 parent.
PARENT_PROJECTOR_COMMIT = "6c7230836efe64fe04c82072f04636be83942c6d"
PARENT_PROJECTOR_RUST_SHA256 = {
    "validator_emitter": "4e2fb4eeec7de757fde2d55320cef0247e450b16a9cd109f4da8d1180f52e8d7",
    "frame_emitter": "5c111f3e0cfb411ccdd25552d13460ac305df284e765d17daf05ecfb481ffc7d",
    "parse_guard": "3664c3519f32051a0a30e69fa27942c0ff53465c29f36a0dd5dccc56fb7b756b",
    "project_offset": "d7a59fbcb60f8cb20bf2cedd5527e98041594e52788fdd1f8a76cc134277d664",
    "project_read": "2819f2cea6e2a0a2c5f9c4d0845e157603193f57d85a218d25d6be7debde57ab",
    "link_helper": "521be79903676d770dc9e90726694faec047cfdcb81d0f6e7e349488522661ba",
    "name_source": "4f50174ad146fcbe36762582d824bc78d15964a2c2f46ca3699fc9d65d77fdb9",
    "launch_projector": "67b03107cc486b0e273db32e1b4150506d138b8d4a73e56d352225794da1049e",
    "project_call": "8e9541a4763d7bd939d17ccdd263fce40c754884b36412a79fe255a6666f8590",
    "parse_caller": "d38994b18dfb276fbd8afa63995b0c8b7048899e3afdfeb320b4b1a1a1f82d46",
}
ROW_PARENT_COMMIT = "77c234a5bfedbaeb95de3520bf6735f345b2eb0a"
ROW_RUST_SHA256 = "875a6d0e902857b3ee930c368c05bd8c5040c197b51f4b89a28d0fb5a0300123"
ARCHIVED_CHECKER = "f44536836c8f7fc68d4860771312e6db07f6774a4ddd5e5a5dcd391b0caefaae"
ARCHIVED_CHECKER_ROW_SHA256 = "eeda79af1c7a9ecccbe556d35cf92a91aa38849b0e2b4cf1172813d30882857e"
ARCHIVED_CHECKER_RUST_SHA256 = "71a2f0eabfc0188fc4481bea145a1fc80f4aa0cc788c20b3149f46691fbbc390"
PARENT_RUST_SHA256 = {
    **PARENT_SCANNER_RUST_SHA256, **PARENT_PROJECTOR_RUST_SHA256, "row_projector": ROW_RUST_SHA256,
}
PORTABLE = ("field_end", "emitter_projector", *PARENT_RUST_SHA256)
REGENERATED = ("command_main", *PORTABLE)


def portable_requests(observer, receipt):
    deps = tuple(receipt["dependencies"][name] for name in ("builtin", "stdlib"))
    identities = {
        name: tuple(receipt["source_rows"][name][key] for key in ("implementation", "contract", "signature"))
        for name in PORTABLE
    }
    observed = observe_functions(observer, PACKAGES / "bootstrap_scalar", identities)
    argv = {name: ("project-launcher-projector", *identities[name], *deps) for name in PORTABLE}
    emitter = observed["emitter_projector"]
    body = field_spans(emitter)[1]
    altered = emitter[body].replace(b"0123456789abcdef", b"0123456789abcde0", 1)
    assert altered != emitter[body]
    wrong_contract = list(argv["field_end"])
    wrong_contract[2] = corrupt_hash(wrong_contract[2].encode(), 0).decode()
    integer = observed["read_i32"]
    integer_body = field_spans(integer)[1]
    target_at = integer.index(identities["token"][0].encode(), integer_body.start, integer_body.stop)
    signature = field_spans(integer)[7]
    wrong_type = integer.index(b"Usize", signature.start, signature.stop)
    projector = observed["project_call"]
    projector_body = field_spans(projector)[1]
    target_at_projector = projector.index(
        identities["parse_caller"][0].encode(), projector_body.start, projector_body.stop,
    )
    wrong_links = (*argv["validator_emitter"][:-1], corrupt_hash(deps[-1].encode(), 0).decode())
    return [
        ("call-projector-wrong-target", argv["project_call"], corrupt_hash(projector, target_at_projector), 1),
        ("validator-projector-wrong-snapshot", wrong_links, observed["validator_emitter"], 1),
        ("frame-projector-truncated", argv["frame_emitter"], observed["frame_emitter"][:-1], 1),
        ("integer-reader-wrong-call-target", argv["read_i32"], corrupt_hash(integer, target_at), 1),
        ("integer-reader-wrong-signature", argv["read_i32"],
         integer[:wrong_type] + b"Isize" + integer[wrong_type + len(b"Usize"):], 1),
        ("helper-parser-truncated", argv["parse_helper"], observed["parse_helper"][:-1], 1),
        *[(name, argv[name], observed[name], 0) for name in PORTABLE],
        ("field-end-wrong-contract", wrong_contract, observed["field_end"], 1),
        ("emitter-projector-altered-source", argv["emitter_projector"],
         emitter[:body.start] + altered + emitter[body.stop:], 1),
    ]


def checker_requests(work, client, observer, receipt):
    archive = subprocess.check_output(
        ["git", "archive", ROW_PARENT_COMMIT, "draft/packages/bootstrap_scalar"],
        cwd=PACKAGES.parent.parent,
    )
    directory = work / "checker-parent"
    with tarfile.open(fileobj=io.BytesIO(archive), mode="r:") as source:
        source.extractall(directory, filter="data")
    previous_package = directory / "draft/packages/bootstrap_scalar"
    previous_rows = json.loads((previous_package / "functions.json").read_text())
    archived, = (row for row in previous_rows if row["implHash"] == ARCHIVED_CHECKER)
    current = receipt["levels"]["O0"]["entry_producer_stage0_inputs"]["project_command_entry"]["implementation"]
    current_rows = rows(client, receipt["seed_snapshot"], "functions")
    archived_pins = pins(archived)
    active_pins = pins(current_rows[current])
    historical = observe_functions(observer, previous_package, {"checker": archived_pins})["checker"]
    active = observe_functions(observer, PACKAGES / "bootstrap_scalar", {"checker": active_pins})["checker"]
    assert digest(historical) == ARCHIVED_CHECKER_ROW_SHA256
    assert len(historical) <= 16384 and len(active) <= 16384
    links = tuple(receipt["dependencies"][name] for name in ("builtin", "stdlib"))
    old_argv = ("project-launcher-projector", *archived_pins, *links)
    active_argv = ("project-launcher-projector", *active_pins, *links)
    call = field_spans(historical)[1]
    mutated = historical.index(b"if !supported", call.start, call.stop) + len(b"if ")
    altered = historical[:mutated] + b" " + historical[mutated + 1:]
    assert historical[mutated:mutated + 1] == b"!"
    receipt["archived_checker_reference"] = {
        "commit": ROW_PARENT_COMMIT, "implementation": ARCHIVED_CHECKER,
        "framed_row_sha256": digest(historical), "rust_sha256": ARCHIVED_CHECKER_RUST_SHA256,
    }
    return [
        ("archived-checker", old_argv, historical, 0),
        ("archived-checker-altered-body", old_argv, altered, 1),
        ("active-checker-unadmitted", active_argv, active, 1),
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


# Only the assertions are handwritten. Every function they call is generated.
SCANNER_PROBE = br"""
fn main() {
    assert_eq!(token(b" \treturn!", 0, b"return"), 8);
    assert_eq!(token(b"returnx", 0, b"return"), 8);

    let hash = [b'a'; 64];
    let mut quoted_hash = [b'a'; 67];
    quoted_hash[0] = b' ';
    quoted_hash[1] = b'"';
    quoted_hash[66] = b'"';
    assert_eq!(quoted(&quoted_hash, 0, &hash), 67);
    assert_eq!(quoted(&quoted_hash[..66], 0, &hash), 67);
    assert_eq!(quoted(&quoted_hash, 0, &[b'b'; 64]), 68);

    let mut bytes = [0; 4];
    assert_eq!(read_i32(b" 2147483647_i32", 0, &mut bytes), 15);
    assert_eq!(bytes, [127, 255, 255, 255]);
    assert_eq!(read_i32(b"2147483648_i32", 0, &mut bytes), 15);
    assert_eq!(bytes, [127, 255, 255, 255]);
    assert_eq!(read_i32(b"0_i32", 0, &mut bytes[..3]), 6);

    assert_eq!(operator(b" *", 0), b'*');
    assert_eq!(operator(b" /", 0), 0);
    assert_eq!(parse_helper(b"{ return left + right; }"), b'+');
    assert_eq!(parse_helper(b"{ return left / right; }"), 0);
    assert_eq!(parse_helper(b"{ return left - right;"), 0);
}
"""


def run_scanner_probe(work, level, generation, replacements):
    source = work / f"scanner-probe-O{level}-{generation}.rs"
    binary = source.with_suffix("")
    source.write_bytes(b"\n".join([*(replacements[name] for name in PARENT_SCANNER_RUST_SHA256), SCANNER_PROBE]))
    compile_rust(source, binary, level)
    proc = subprocess.run([binary], cwd=work, capture_output=True, timeout=10)
    assert (proc.returncode, proc.stdout, proc.stderr) == (0, b"", b""), proc
    return {"assertions": 15, "assembled_rust_sha256": digest(source.read_bytes()),
            "executed_elf_sha256": digest(binary.read_bytes()), "exit_status": proc.returncode}


def run_archived_checker(work, level, generation, modules, entry_requests, expected):
    source = work / f"archived-checker-O{level}-{generation}.rs"
    binary = source.with_suffix("")
    source.write_bytes(b"\n".join([*modules, TRANSPORT]))
    compile_rust(source, binary, level)
    cases = [
        (name, argv, data, 1 if name == "row_projector" else status)
        for name, argv, data, status in entry_requests
        if name in ("canonical-entry", "entry-bad-snapshot", "row_projector")
    ]
    actual = run_cases(binary, cases, cwd=work)
    assert actual == {"canonical-entry": expected, "entry-bad-snapshot": b"", "row_projector": b""}
    return {
        "assembled_rust_sha256": digest(source.read_bytes()),
        "executed_elf_sha256": digest(binary.read_bytes()),
        "cases": {name: {"status": status, "stdout_sha256": digest(actual[name])}
                  for name, _argv, _data, status in cases},
    }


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
        assert all(expected[name] == prior for name, prior in PARENT_RUST_SHA256.items()), expected
        assert not initial["source_modules"]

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
            assert digest(produced["archived-checker"]) == ARCHIVED_CHECKER_RUST_SHA256
            replacements = {"command_main": produced["canonical-entry"],
                            **{name: produced[name] for name in PORTABLE}}
            assert all(not (isolated / f"discarded-{label}-{name}.rs").exists() for name in REGENERATED)

            if generation == 1:
                without_main = isolated / f"missing-main-{label}.rs"
                without_main.write_bytes(runtime_source({
                    **initial["source_modules"], **{name: replacements[name] for name in PORTABLE},
                }, projected))
                controls["launcher_without_entry"] = missing_entry_control(
                    isolated, without_main, without_main.with_suffix(""), initial["archive"], level,
                )
                symbols = {name: name for name in PARENT_RUST_SHA256}
                symbols.update({"emitter_projector": "lower_emitter",
                                "validator_emitter": "validator_emit", "frame_emitter": "frame_emit",
                                "row_projector": "project_row"})
                for name, symbol in symbols.items():
                    remaining = {key: data for key, data in replacements.items() if key != name}
                    controls[f"launcher_without_{name}"] = missing_symbol_control(
                        isolated, f"launcher-{name}",
                        runtime_source({**initial["source_modules"], **remaining}, projected),
                        level, symbol, archive=initial["archive"],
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
                    "archived_checker_rust_sha256": digest(produced["archived-checker"]),
                    "cases": {name: {"status": status, "argv": argv, "stdin_sha256": digest(data),
                                      "stdout_sha256": digest(produced[name])}
                              for name, argv, data, status in entry_requests},
                },
                "scanner_probe": run_scanner_probe(isolated, level, generation, replacements),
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
            passes[-1]["archived_checker_probe"] = {
                **run_archived_checker(
                    isolated, level, generation,
                    (produced["archived-checker"], producer_bootstrap["lower_command_entry"], shared),
                    entry_requests, produced["canonical-entry"],
                ),
                "archived_checker": {"origin": f"producer_pass_{generation}",
                                     "producer_elf_sha256": producer_hash,
                                     "rust_sha256": ARCHIVED_CHECKER_RUST_SHA256},
                "lower_command_entry": producer_dependencies["lower_command_entry"],
                "field_end": passes[-1]["producer"]["compiler_owned_inputs"]["field_end"],
            }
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
                "before": {"launcher": 1, "producer_only": 2, "total": 3},
                "after": {"launcher": len(initial["source_modules"]), "producer_only": len(producer_bootstrap),
                          "total": len(initial["source_modules"]) + len(producer_bootstrap)},
            },
            "host_producer_transport_sha256": digest(TRANSPORT),
            "passes": passes,
        })
        print(f"{label}: 3→2 Stage 0-only compiler modules, {len(controls)} missing-module controls, "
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
                portable = portable_requests(observer, receipt)
                entry_requests += portable + checker_requests(work, client, observer, receipt)
                validator_projectors = {
                    "token", "quoted", "read_i32", "validator_emitter", "frame_emitter",
                    "parse_guard", "project_offset", "project_read", "link_helper", "name_source",
                }
                validator_requests = [
                    (name, ("project-validator-projector", *argv[1:]), framed,
                     0 if name in validator_projectors else 1)
                    for name, argv, framed, _status in portable if name in PARENT_RUST_SHA256 and name != "row_projector"
                ]
                assert len(validator_requests) == len(PARENT_RUST_SHA256) - 1
                for level, initial in prepared.items():
                    legacy = run_cases(initial["seed"], validator_requests)
                    assert legacy == {
                        name: initial["source_modules"][name] if name in validator_projectors else b""
                        for name in PARENT_RUST_SHA256 if name != "row_projector"
                    }
                    receipt["levels"][f"O{level}"]["validator_projector_compatibility"] = {
                        name: {"argv": argv, "stdin_sha256": digest(framed), "status": status,
                               "stdout_sha256": digest(legacy[name])}
                        for name, argv, framed, status in validator_requests
                    }
                receipt["prior_projector_outputs"] = {
                    "commit": PARENT_PROJECTOR_COMMIT, "rust_sha256": PARENT_PROJECTOR_RUST_SHA256,
                }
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
