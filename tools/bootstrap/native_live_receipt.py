"""Audit the pinned live source-command receipt and optionally retest all linked modules."""

import argparse
from hashlib import sha256
import json
import re
from pathlib import Path
import subprocess
import sys
import tempfile

from bootstrap_conformance import BootstrapError, require


REVISION = "37f892bddf5784d157f67dae25dbc2eda120424a"
TREE = "94f63ff4fc52da2d74bb5c09c2524a22435120d8"
ROW = "a888813cc0dec9ab73940e1ffaa3ea9525ea73e1c52bddd1bd784b17e7adb59e"
LOWERER = "8f2e3b70d032529ac2df2b4535dd0fc09a4f307fbb49789cfddcca2f420aae54"
RECEIVER = "e7c3658d473c0f7d86df0a25becdd16fa4b7a8794e4a036683d1e804567a7e50"
READER_REVISION = "d083ad2854822d63fdd47c87dd30e4514d8c1f13"
SNAPSHOT = "47fd0c59cb6e8a05cbea26e5ec116c4e76543cc82e5d6390ac69317f8ba93f37"
PRODUCER_INPUTS = {"field_end": "field_end", "lower_authenticated_source": "checker-rewriter",
                   "lower_command_entry": "active-lowerer", "project_command_entry": "active-checker"}
RUNTIME = {"capacity", "emit", "launch", "offset", "read", "span", "validate"}
LIVE_NEGATIVES = {"lowerer-altered-live-row", "lowerer-overflow-live-row", "lowerer-truncated-live-row",
                  "lowerer-wrong-live-contract", "lowerer-wrong-live-dependency", "lowerer-wrong-live-signature"}
EMPTY = sha256(b"").hexdigest()


def digest(data):
    return sha256(data).hexdigest()


def origin(link, output, elf, expected_origin, label):
    require(link == {**output, "origin": expected_origin} and output["producer_elf_sha256"] == elf,
            f"{label}: link provenance differs")


def check_pipe(producer, carrier, pins):
    live = producer["live_lowerer_requests"]
    positive = live["active-lowerer"]
    require(set(live) == {"active-lowerer", *LIVE_NEGATIVES}, "unexpected live cases")
    require(positive == {
        "field_exporter_status": 0, "field_exporter_elf_sha256": carrier["field_exporter_elf_sha256"],
        "reader_status": 0, "reader_elf_sha256": carrier["executed_elf_sha256"],
        "producer_status": 0, "producer_stdout_sha256": LOWERER, "original_row_sha256": ROW,
    }, "live lowerer receipt differs")
    cases = producer["cases"]
    require(len(cases) == 44 and cases["active-lowerer"] == {
        "argv": ["project-launcher-projector", *pins], "status": 0,
        "stdin_sha256": ROW, "stdout_sha256": LOWERER,
    }, "unexpected producer case inventory")
    for name in LIVE_NEGATIVES:
        row = live[name]
        require(row["field_exporter_status"] is None and row["reader_status"] == row["producer_status"] == 1
                and row["producer_stdout_sha256"] == cases[name]["stdout_sha256"] == EMPTY
                and row["original_row_sha256"] == cases[name]["stdin_sha256"] and cases[name]["status"] == 1,
                f"{name}: rejection differs")


def check_level(level, proof, retired, pins):
    before, after = (proof["stage0_only_compiler_modules"][phase] for phase in ("before", "after"))
    require(before["total"] == 1 and after == {"launcher": 0, "producer_only": 0, "total": 0}
            and set(proof["retired_seed_elf_sha256"]) == retired
            and proof["native_seed_executables_removed"] == len(retired), f"{level}: retirement differs")
    carrier = proof["authored_lowerer_carrier"]
    require(carrier["row_sha256"] == ROW and carrier["invocation"][-5:] == pins,
            f"{level}: authored gate input differs")
    generations = [proof["preparation"], *proof["passes"]]
    require([item["generation"] for item in generations] == [0, 1, 2], "unexpected generation count")
    executed = {proof["checker_warmup"]["elf_sha256"], carrier["field_exporter_elf_sha256"],
                carrier["executed_elf_sha256"]}
    behavior = []
    for before, current in zip(generations[:-1], generations[1:], strict=True):
        producer, launcher = current["producer"], current["launcher"]
        previous_producer, previous_launcher = before["producer"], before["launcher"]
        number = current["generation"]
        prior_origin = "preparation" if number == 1 else "pass_1"
        check_pipe(producer, carrier, pins)
        links = producer["compiler_owned_inputs"]
        require(set(links) == PRODUCER_INPUTS.keys(), f"{level}: producer link set differs")
        for symbol, row in PRODUCER_INPUTS.items():
            origin(links[symbol], previous_producer["outputs"][row],
                   previous_producer["executed_elf_sha256"], f"producer_{prior_origin}", symbol)
        links = launcher["compiler_owned_inputs"]
        require(len(links) == 26 and set(links) - RUNTIME == set(producer["outputs"]) - {
            "active-checker", "active-lowerer", "checker-rewriter",
        }, f"{level}: launcher link set differs")
        for name, link in links.items():
            if name in RUNTIME:
                origin(link, previous_launcher["runtime_outputs"][name],
                       previous_launcher["executed_elf_sha256"], f"launcher_{prior_origin}", name)
            else:
                origin(link, producer["outputs"][name], producer["executed_elf_sha256"],
                       f"producer_pass_{number}", name)
        require(launcher["matched_projections"] == 24 and launcher["matched_compiler_frames"] == 22,
                f"{level}: launcher trial count differs")
        behavior.append({
            "cases": producer["cases"],
            "producer_rust": producer["assembled_rust_sha256"], "launcher_rust": launcher["assembled_rust_sha256"],
            "runtime_output": {name: item["rust_sha256"] for name, item in launcher["runtime_outputs"].items()},
        })
    for generation in generations:
        executed.update(record["executed_elf_sha256"] for name, record in generation.items()
                        if name != "generation")
    require(not executed & retired and set(proof["checked_execution_elf_sha256"]) <= executed,
            f"{level}: a retired seed occurs in the execution receipt")
    check_pipe(proof["preparation"]["producer"], carrier, pins)
    controls = proof["negative_link_controls"]
    require(len(controls) == 23 and all(v["exit_status"] != 0 for v in controls.values())
            and all(controls[f"producer_without_{name}"]["diagnostic"] == "E0425" for name in PRODUCER_INPUTS)
            and controls["producer_without_live_receiver"]["diagnostic"] == "E0433",
            f"{level}: published omission results differ")
    return behavior, sorted(executed)


def spans(data, modules):
    # The upstream linker joins complete generated functions by LF.
    boundaries = sorted({0, len(data), *(i + side for i, byte in enumerate(data) if byte == 10
                                           for side in (0, 1))})
    wanted = {item["rust_sha256"]: name for name, item in modules.items()}
    require(len(wanted) == len(modules), "duplicate module Rust digests")
    found = {}
    for index, start in enumerate(boundaries):
        for stop in boundaries[index + 1:]:
            name = wanted.get(digest(data[start:stop]))
            if name is not None:
                require(name not in found, f"{name}: ambiguous span")
                found[name] = (start, stop)
    require(found.keys() == modules.keys(), f"missing Rust spans for {sorted(modules.keys() - found.keys())}")
    return found


def check_captured(capture, rustc, receipt):
    require(digest(rustc.read_bytes()) == "f8d033fd72e878ec60493788c8bffec2e6c154dcab6f0cb4c145af8ada26a7ed",
            "captured omission rustc differs from the pinned tool")
    expected_sources = {}
    archives = {digest(path.read_bytes()): path for path in capture.glob("*.rlib")}
    observed = {}
    with tempfile.TemporaryDirectory(prefix="adr016-module-omission-") as work:
        source, elf = Path(work) / "omission.rs", Path(work) / "omission"
        for level, proof in receipt["levels"].items():
            observed[level] = {}
            for role, archive_sha in (
                ("producer", proof["authored_lowerer_carrier"]["reader_sha_archive_sha256"]),
                ("launcher", proof["host_link_inputs"]["stdio_archive_sha256"]),
            ):
                records = [step[role] for step in proof["passes"]]
                prefix = "producer" if role == "producer" else "compiler"
                sample, repeat = [(capture / f"{prefix}-{level}-{number}.rs").read_bytes() for number in (1, 2)]
                require(sample == repeat and all(digest(sample) == record["assembled_rust_sha256"]
                                                 for record in records), f"{level} {role}: captured Rust differs")
                require(sample == expected_sources.setdefault(role, sample),
                        f"{role}: captured Rust differs across optimization levels")
                fixtures = set(re.findall(rb'include_bytes!\("([^"]+)"\)', sample))
                expected_fixtures = {b"active-checker.frame", b"checker-rewriter.frame"} if role == "producer" else set()
                require(fixtures == expected_fixtures and b"host-fixture-exact" not in sample,
                        f"{level} {role}: unexpected measured fixture code")
                if role == "producer":
                    adapter = re.search(rb"mod v22_runtime_input \{\n(.*?)\n\}\n\nfn pinned_projection", sample, re.S)
                    require(adapter is not None and digest(adapter[1]) == RECEIVER
                            and b"std::io::stdin().lock(), llmlang_native::authenticated_sha256" in sample,
                            "measured producer receiver differs")
                    spans(sample[:adapter.start()], records[0]["compiler_owned_inputs"])
                    # The published suite removes each producer module and the receiver.
                    continue
                modules = spans(sample, records[0]["compiler_owned_inputs"])
                archive = archives.get(archive_sha)
                require(archive is not None, f"{level} {role}: missing pinned link archive {archive_sha}")
                for name, (start, stop) in sorted(modules.items()):
                    source.write_bytes(sample[:start] + sample[stop:])
                    checked = subprocess.run(
                        [rustc, "--edition=2021", "--target", "x86_64-unknown-linux-gnu",
                         "-C", f"opt-level={level[1:]}", "-C", "overflow-checks=yes",
                         "--extern", f"llmlang_native={archive}", str(source), "-o", str(elf)],
                        capture_output=True, timeout=45,
                    )
                    errors = [line for line in checked.stderr.decode(errors="replace").splitlines()
                              if line.startswith("error[")]
                    require(checked.returncode != 0 and not elf.exists() and errors
                            and re.match(r"error\[E(0425|0432|0601)\]", errors[0]),
                            f"{level} {role}:{name}: omission did not fail with a missing symbol")
                    observed[level][f"{role}:{name}"] = {
                        "exit_status": checked.returncode, "elf_created": elf.exists(),
                        "stderr_sha256": digest(checked.stderr),
                        "diagnostic": errors[0],
                        "omitted_rust_sha256": digest(source.read_bytes()),
                    }
                    elf.unlink(missing_ok=True)
    return observed


def audit(args):
    actual_tree = subprocess.run(
        ["git", "-C", args.checkout, "rev-parse", f"{REVISION}^{{tree}}"],
        capture_output=True, check=True, text=True, timeout=30,
    ).stdout.strip()
    require(actual_tree == TREE, "live proof source tree differs")
    raw = args.receipt.read_bytes()
    require(digest(raw) == args.receipt_sha256, "receipt digest differs")
    receipt = json.loads(raw)
    require(receipt["lowerer_input_mode"] == "live_authored_carrier_pipe"
            and receipt["live_receiver_revision"] == READER_REVISION
            and receipt["live_receiver_rust_sha256"] == RECEIVER
            and receipt["portable_transport_max_bytes"] == 16384
            and receipt["seed_snapshot"] == SNAPSHOT
            and set(receipt["levels"]) == {"O0", "O3"}, "unexpected live proof profile")
    row = receipt["authenticated_source_rows"]["active-lowerer"]
    require(row["framed_bytes"] == 91675 and row["framed_row_sha256"] == ROW, "unexpected lowerer row")
    retired = {proof["stage0_seed_elf_sha256"] for proof in receipt["levels"].values()}
    results = {level: check_level(level, proof, retired, row["pins"]) for level, proof in receipt["levels"].items()}
    require(results["O0"][0] == results["O3"][0] and results["O0"][0][0] == results["O0"][0][1],
            "measured Rust or case parity differs")
    omissions = check_captured(args.capture, args.rustc, receipt) if args.capture else None
    return {
        "source_revision": REVISION, "source_tree": TREE, "input_receipt_sha256": digest(raw),
        "scope": "live-source-command-cycle-receipt-audit",
        "row_bytes": 91675, "row_sha256": ROW,
        "rust_and_case_receipt_parity": True,
        "retired_seeds": sorted(retired),
        "levels": {level: {"measured_hashes": behavior[0], "executed_elf_sha256": executions}
                   for level, (behavior, executions) in results.items()},
        "captured_source_omissions": omissions,
        "published_omission_controls_per_level": 23,
        "clean_checkout_and_shared_suite": "pending",
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, required=True)
    parser.add_argument("--receipt", type=Path, required=True)
    parser.add_argument("--receipt-sha256", required=True)
    parser.add_argument("--capture", type=Path)
    parser.add_argument("--rustc", type=Path)
    args = parser.parse_args()
    if bool(args.capture) != bool(args.rustc):
        parser.error("provide both --capture and --rustc for module removal checks")
    try:
        print(json.dumps(audit(args), indent=2, sort_keys=True))
    except (BootstrapError, KeyError, OSError, ValueError, subprocess.SubprocessError) as exc:
        print(exc, file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
