"""Regenerate the two exact v24 front-end modules via the captured producers' public route."""

import argparse
from hashlib import sha256
import json
from pathlib import Path

from bootstrap import hello_stage_cycle as hello, seed_suite
from bootstrap_conformance import Run, digest, executable, require

import v24_full_lowerer_admission as pins
import v24_own_package as own
import v24_row_policy as policy
import v24_spg_export as exporter


OPERATION = "project-v24-front-end-policy"
GATE_PACKAGE = "bootstrap_v24_frontend_route_gate"
GATE_DIRECTORY = "v24-front-end-route-gate-spg"
OLD_OPERATION = "project-launcher-projector"
HOST_SHA_SOURCE = "b01059d58763a9af4df2000c6325aeee891b8982ea9d37985efa53751e334de0"
SHA_ARCHIVES = {"O0": "583ab4aee1fcbd770c7d083e6be1e6531b0e502f1c869c141db88b9aae06b110",
                "O3": "59e9dfc7c043cd6bc479623f2cadbd1174b532ec86b15b78b2fac1d18fa73d23"}
EXPORTER_RUST = "9c7430f1a28b445b5b5feb810301c840904bdc2bdd2610daf7288d1f5e317360"
ADMISSION_MODULE = "776e0d74c7aff7df08aa94e58155c6b3e0bfe1f7aeb6114740f32a39e83a573f"
DEP_NAMES = ("builtin", "stdlib")
DEPS = tuple(pins.DEPENDENCIES[name] for name in DEP_NAMES)
HERE = Path(__file__).resolve().parent
MAIN = b"\nfn main() -> std::process::ExitCode {"

GATE_SNAPSHOT = "24cd11e91fbed95126b78a0b13e8744aed005284122792917bd6801929e96d71"
GATE_IMPLEMENTATION = "b0c894ff72357b43b9a107308b9c0d3ba13167491fdfca5bc38396e2efee9a0e"
GATE_FRAME = "5fff844fcec911562601cbdf330fc91dd59ddccd65ddfde4be0bab394b31e2b9"


def policy_row(source, role, package, snapshot, implementation, checksum):
    folder = HERE / package
    frame, _ = hello.selected_frame(folder)
    selected, stored_body, contract, signature, arch, os, declared, source_signature = hello.split_frame(frame)
    if role == "exporter":
        body = exporter.selected_source(folder, source, snapshot)
    elif role == "admission":
        body = policy.selected_policy(folder, source, snapshot)
    else:
        manifest = json.loads((folder / "manifest.json").read_bytes())
        dependencies = {
            name: json.loads((source / seed_suite.PACKAGES / name / "package.json").read_bytes())["selection"]["version"]
            for name in DEP_NAMES
        }
        require(manifest["profile"] == "llmlang.spg.tables.v15" and manifest["dependencies"] == dependencies,
                "invalid stored gate dependency selection")
        body = stored_body
    require(stored_body == body and selected.decode() == implementation and sha256(frame).hexdigest() == checksum
            and not arch and not os and contract.decode() == pins.CONTRACT
            and declared == signature and source_signature.decode() == hello.SIGNATURE,
            "wrong authenticated policy source")
    metadata = json.loads((folder / "package.json").read_bytes())
    package_name = {"exporter": exporter.PROFILE, "admission": policy.PROFILE, "gate": GATE_PACKAGE}[role]
    require(metadata["name"] == package_name and metadata["snapshot_id"] == snapshot,
            "wrong authenticated policy snapshot")
    argv = (OPERATION, snapshot, package_name, implementation, contract.decode(), signature.decode(), *DEPS)
    return {"role": role, "snapshot": snapshot, "source": package, "body_sha256": sha256(body).hexdigest(),
            "frame": frame, "frame_sha256": checksum, "argv": argv, "signature_text": source_signature.decode()}


def trust_input(gate):
    # This static descriptor deliberately lives outside the row it pins.
    value = (gate["snapshot"].encode() + gate["argv"][3].encode()
             + bytes.fromhex(gate["frame_sha256"]) + len(gate["frame"]).to_bytes(4, "little"))
    literal = "".join(f"\\x{byte:02x}" for byte in value)
    return f'const TRUSTED_ROUTE_GATE: &[u8] = b"{literal}";\n'.encode()


def link(run, args, source, binary, opt, options=(), *, status=0):
    return run.command(f"link-{binary.name}", args.rustc, "--edition=2021", "--target", own.TARGET,
                       "-C", f"linker={args.linker}", "-C", f"opt-level={opt}", "-C", "overflow-checks=yes",
                       *options, source, "-o", binary, exit_status=status)


def warm_gate(run, args, level, opt, capture, component, body):
    extracted = own.exact_component(capture, b"fn lower_authenticated_source(", component["rust_sha256"])
    setup = write_input(run, f"warmup-{level}.rs", own.REWRITER_WRAPPER + extracted + b"\n")
    compiler = setup.with_suffix("")
    link(run, args, setup, compiler, opt)
    emitted = run.command(f"warm-gate-{level}", compiler, hello.SIGNATURE, stdin_path=body)
    require(not emitted.stderr and emitted.stdout.startswith(hello.HEADER), "authored route gate warmup failed")
    elf = digest(compiler)
    compiler.unlink()
    return emitted.stdout, {"kind": "single_archived_rewriter_warmup", "compiler_elf_sha256": elf,
                            "component": component, "body_sha256": digest(body),
                            "rust_sha256": sha256(emitted.stdout).hexdigest(), "executable_removed": True}


def gate_module(rust):
    return (b"\nmod front_end_policy_gate {\nuse super::{projector_append, projector_bytes};\n"
            b"pub(super) fn admit(input: &[u8]) -> Vec<u8> { lower_command_entry(input) }\n"
            + rust + b"\n}\n")


def write_input(run, name, data):
    path = run.root / name
    path.write_bytes(data)
    return path


def refuse(run, name, executable_path, argv, path):
    result = run.command(name, executable_path, *argv, stdin_path=path, exit_status=1)
    require(not (result.stdout or result.stderr), f"{name}: expected a silent refusal")


def probe_policy(run, producer, label, row, alternate):
    argv, payload = row["argv"], row["frame"]
    name = row["role"]
    fixture = write_input(run, f"{name}-{label}.frame", payload)
    result = run.command(f"emit-{name}-{label}", producer, *argv, stdin_path=fixture)
    require(not result.stderr and result.stdout.startswith(hello.HEADER), f"{name}: incomplete exporter definition")
    refusal_names = []
    for offset, key in enumerate(("snapshot", "package", "implementation", "contract", "signature", "builtin", "stdlib"), 1):
        changed = (*argv[:offset], "0" * 64, *argv[offset + 1:])
        refuse(run, f"{name}-{key}-{label}", producer, changed, fixture)
        refusal_names.append(key)
    refuse(run, f"{name}-dependency-order-{label}", producer,
           (*argv[:-2], *reversed(argv[-2:])), fixture)
    refusal_names.append("dependency-order")
    for key, content in (("truncated", payload[:-1]), ("altered-source", payload[:73] + bytes((payload[73] ^ 1,)) + payload[74:]),
                         ("other-policy", alternate["frame"]), ("overflow", payload.ljust(16_385, b"\0"))):
        refuse(run, f"{name}-{key}-{label}", producer, argv, write_input(run, f"{name}-{key}-{label}.frame", content))
        refusal_names.append(key)
    refuse(run, f"{name}-wrong-operation-{label}", producer, ("project-v24-unknown-policy", *argv[1:]), fixture)
    refusal_names.append("wrong-operation")
    refuse(run, f"{name}-legacy-route-{label}", producer, (OLD_OPERATION, *argv[3:]), fixture)
    refusal_names.append("legacy-route")
    return result.stdout, refusal_names


def runtime(run, args, opt, label, bundle, files, emitted):
    # The exact pre-existing adapters are linked independently against
    # the two outputs from this complete producer. They contain raw I/O/SHA.
    exporter_io = (HERE / "v24_spg_export_io.rs").read_bytes()
    admission_io = (HERE / "v24_row_policy_io.rs").read_bytes()
    names = ", ".join(json.dumps(path.relative_to(bundle).as_posix()) for path in files)
    inventory = f"const FILES: &[&str] = &[{names}];\nconst FILE_BOUND: u64 = {exporter.FILE_BOUND};\n".encode()
    adapters = {"exporter": inventory + exporter_io, "admission": admission_io}
    modules = {"exporter": emitted["exporter"], "admission": policy.MODULE + emitted["admission"] + b"\n}\n"}
    outputs = {}
    for role, adapter in adapters.items():
        source = write_input(run, f"{role}-{label}.rs", adapter + b"\n" + modules[role])
        executable_path = source.with_suffix("")
        options = ("-C", f"link-arg={args.crypto}")
        link(run, args, source, executable_path, opt, options)
        mapped = run.command(f"host-sha-{role}-{label}", "/usr/bin/ldd", executable_path)
        locations = [line.split("=>", 1)[1].strip().split()[0] for line in mapped.stdout.decode().splitlines()
                     if line.strip().startswith("libcrypto.so.3 =>")]
        require(len(locations) == 1 and Path(locations[0]).resolve(strict=True) == args.crypto,
                "generated module did not load the pinned SHA primitive")
        output = run.root / label
        output.mkdir(exist_ok=True)
        filename = "exporter-policy.rs" if role == "exporter" else "selected-row-provider.rs"
        (output / filename).write_bytes(modules[role])
        omission = write_input(run, f"omit-{role}-{label}.rs", adapter)
        absent = omission.with_suffix("")
        failed = link(run, args, omission, absent, opt, options, status=1)
        expected = b"lower_command_entry" if role == "exporter" else b"v24_row_policy"
        require(expected in failed.stderr and not absent.exists(), f"{role}: omission did not fail its required symbol")
        outputs[role] = executable_path

    for name, row in policy.ROWS.items():
        request = policy.request(row)
        original = policy.oracle(bundle, row)
        piped = policy.pipe(run, f"pipe-{name}-{label}",
                            (outputs["exporter"], exporter.OPERATION, bundle, *request[1:6]),
                            (outputs["admission"], *request), (0, 0))
        require(piped == original, f"{name}: regenerated exporter-and-admission disagrees")
        bad = (*request[:5], "0" * 64, *request[6:])
        blocked = policy.pipe(run, f"pipe-{name}-wrong-signature-{label}",
                              (outputs["exporter"], exporter.OPERATION, bundle, *request[1:6]),
                              (outputs["admission"], *bad), (0, 1))
        require(not blocked, f"{name}: runtime wrong signature emitted")
    return {role: {"module_rust_sha256": sha256(modules[role]).hexdigest(), "elf_sha256": digest(path),
                   "missing_module_link_refused": True} for role, path in outputs.items()}


def verify(args):
    args.rustc, args.linker = map(executable, (args.rustc, args.linker))
    for name in ("checkout", "live_receipt", "suite_receipt", "captures", "suite", "crypto"):
        setattr(args, name, getattr(args, name).resolve(strict=True))
    require(digest(args.live_receipt) == args.live_receipt_sha256
            and digest(args.suite_receipt) == args.suite_receipt_sha256 and digest(args.crypto) == args.crypto_sha256,
            "wrong measured proof or host SHA provider")
    live = json.loads(args.live_receipt.read_bytes())
    suite = json.loads(args.suite_receipt.read_bytes())
    require(live["lowerer_input_mode"] == "live_authored_carrier_pipe"
            and suite["input_pins"]["cycle_receipt"] == digest(args.live_receipt)
            and suite["input_pins"]["sha_rust"] == HOST_SHA_SOURCE
            and digest(args.rustc) == suite["input_pins"]["rustc"]
            and digest(args.linker) == suite["input_pins"]["linker"], "incompatible measured host provenance")
    run = Run(args.output.resolve(), args.output.resolve())
    root, bundle = policy.frozen_source(run, args.checkout)
    files = exporter.inventory(bundle)
    require(exporter.authority(files) == exporter.EXPECTED_AUTHORITY, "wrong v24 bundle authority")
    rows = (
        policy_row(root, "exporter", "v24-spg-export-spg", exporter.POLICY_SNAPSHOT,
                   exporter.POLICY_IMPLEMENTATION, exporter.POLICY_FRAME),
        policy_row(root, "admission", "v24-row-policy-spg", policy.POLICY_SNAPSHOT,
                   policy.POLICY_IMPLEMENTATION, policy.POLICY_FRAME_SHA256),
        policy_row(root, "gate", GATE_DIRECTORY, GATE_SNAPSHOT, GATE_IMPLEMENTATION, GATE_FRAME),
    )
    gate_row = rows[-1]
    gate_input = write_input(run, "canonical-gate.body", hello.split_frame(gate_row["frame"])[1])
    trust = trust_input(gate_row)
    write_input(run, "trusted-route-gate.rs", trust)
    host = (HERE / "v24_frontend_regeneration_io.rs").read_bytes()
    frozen = live["authenticated_source_rows"]["active-checker"]
    checked_frame = args.suite / "active-checker.frame"
    require(digest(checked_frame) == frozen["framed_row_sha256"], "wrong frozen checker frame")
    second_frame = args.suite / "checker-rewriter.frame"
    require(digest(second_frame) == live["authenticated_source_rows"]["checker-rewriter"]["framed_row_sha256"],
            "wrong frozen rewriter frame")
    for item in (checked_frame, second_frame):
        write_input(run, item.name, item.read_bytes())

    stages, shared, warmups = {}, {}, {}
    for opt in (0, 3):
        level = f"O{opt}"
        sha_archive = args.suite / f"libmaintained_sha_{opt}.rlib"
        require(digest(sha_archive) == SHA_ARCHIVES[level], "wrong immutable measured SHA archive")
        options = ("--extern", f"llmlang_native={sha_archive}")
        stages[level] = []
        for step in live["levels"][level]["passes"]:
            generation = step["generation"]
            label = f"{level}-pass{generation}"
            producer = step["producer"]
            capture_path = args.captures / f"producer-{level}-{generation}.rs"
            capture = capture_path.read_bytes()
            require(sha256(capture).hexdigest() == producer["assembled_rust_sha256"] and capture.count(MAIN) == 1,
                    f"{label}: captured complete producer differs")
            component = producer["compiler_owned_inputs"]["lower_authenticated_source"]
            if generation == 1:
                gate, preparation = warm_gate(run, args, level, opt, capture, component, gate_input)
                warmups[level] = preparation
                gate_origin = {"kind": "warmup", "producer_elf_sha256": preparation["compiler_elf_sha256"]}
            else:
                previous_stage = stages[level][-1]
                require(previous_stage["generation"] + 1 == generation, "expected the preceding measured generation")
                previous_gate = run.root / f"{level}-pass{generation - 1}" / "route-gate-definition.rs"
                gate = previous_gate.read_bytes()
                gate_origin = {"kind": "measured_public_producer", "generation": previous_stage["generation"],
                               "producer_elf_sha256": previous_stage["producer_elf_sha256"]}
                require(sha256(gate).hexdigest() == previous_stage["emitted_gate_rust_sha256"],
                        "gate link input differs from preceding producer output")
            linked_gate = gate_module(gate)
            complete = capture.replace(MAIN, b"\nfn original_main() -> std::process::ExitCode {", 1)
            candidate = complete + b"\n" + trust + host
            source = write_input(run, f"producer-{label}.rs", candidate + linked_gate)
            binary = source.with_suffix("")
            link(run, args, source, binary, opt, options)
            missing = write_input(run, f"omit-route-{label}.rs", candidate)
            absent = missing.with_suffix("")
            control = link(run, args, missing, absent, opt, options, status=1)
            require(b"front_end_policy_gate" in control.stderr and not absent.exists(), "route gate omission did not fail")
            previous = run.command(f"frozen-checker-{label}", binary, OLD_OPERATION, *frozen["pins"],
                                   stdin_path=checked_frame)
            require(not previous.stderr and sha256(previous.stdout).hexdigest()
                    == producer["outputs"]["active-checker"]["rust_sha256"], "existing producer route drifted")
            emitted, refusals = {}, {}
            for index, row in enumerate(rows):
                role = row["role"]
                alternate = rows[(index + 1) % len(rows)]
                emitted[role], refusals[role] = probe_policy(run, binary, label, row, alternate)
                require(emitted[role] == shared.setdefault(role, emitted[role]), f"{role}: regenerated Rust differs")
            require(sha256(emitted["exporter"]).hexdigest() == EXPORTER_RUST
                    and sha256(policy.MODULE + emitted["admission"] + b"\n}\n").hexdigest() == ADMISSION_MODULE,
                    "complete regenerated module differs from the prior runtime proof")
            require(emitted["gate"] == gate, f"{label}: recursive gate Rust differs from linked input")
            linked = runtime(run, args, opt, label, bundle, files, emitted)
            output = run.root / label
            trust_refused = generation == 2
            if trust_refused:
                altered = trust_input({**gate_row, "frame_sha256": "00" * 32})
                invalid = write_input(run, f"wrong-trust-{label}.rs", complete + b"\n" + altered + host + linked_gate)
                invalid_producer = invalid.with_suffix("")
                link(run, args, invalid, invalid_producer, opt, options)
                refuse(run, f"wrong-trust-gate-{label}", invalid_producer, gate_row["argv"],
                       run.root / f"gate-{label}.frame")
            (output / "route-gate-definition.rs").write_bytes(emitted["gate"])
            (output / "front-end-policy-gate.rs").write_bytes(gate_module(emitted["gate"]))
            stages[level].append({"generation": generation, "full_capture_rust_sha256": digest(capture_path),
                                  "full_extended_producer_sha256": digest(source), "producer_elf_sha256": digest(binary),
                                  "compiler_owned_rewriter": component, "sha_archive_sha256": digest(sha_archive),
                                  "input_gate_origin": gate_origin, "linked_gate_rust_sha256": sha256(gate).hexdigest(),
                                  "emitted_gate_rust_sha256": sha256(emitted["gate"]).hexdigest(),
                                  "old_public_checker_matched": True, "route_gate_omission_refused": True,
                                  "wrong_gate_trust_refused": trust_refused,
                                  "refusals": refusals, "linked": linked})
        require([step["generation"] for step in stages[level]] == [1, 2], "expected both measured producer captures")

    receipt = {"kind": "adr016-v24-front-end-regeneration", "v24_data_source": pins.SOURCE,
               "policy_rows": [{name: value for name, value in row.items() if name != "frame"} for row in rows],
               "gate_warmups": warmups, "gate_source_body_sha256": digest(gate_input),
               "trusted_gate_data_sha256": sha256(trust).hexdigest(),
               "route_io_sha256": sha256(host).hexdigest(), "suite_receipt_sha256": digest(args.suite_receipt),
               "live_receipt_sha256": digest(args.live_receipt), "runtime_host_sha256": digest(args.crypto),
               "runtime_adapters": {path: digest(HERE / path) for path in ("v24_spg_export_io.rs", "v24_row_policy_io.rs")},
               "stages": stages, "commands": run.commands}
    (run.root / "v24-front-end-regeneration.json").write_text(json.dumps(receipt, indent=2) + "\n")
    print("The route gate and both front-end policies regenerated through both measured passes at O0 and O3")
    return 0


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "output", "live-receipt", "suite-receipt", "captures", "suite", "rustc", "linker", "crypto"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    for name in ("live-receipt-sha256", "suite-receipt-sha256", "crypto-sha256"):
        parser.add_argument(f"--{name}", required=True)
    return verify(parser.parse_args())


if __name__ == "__main__":
    raise SystemExit(main())
