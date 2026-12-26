"""Observe one denied reservation in the exact retained guarded renderer."""
import argparse
import json
from pathlib import Path
import platform
import re
import resource
import signal

import bootstrap_guarded_renderer_cases as fixtures
import renderer_append_reservation_e2e as established


FIXTURES = Path(__file__).resolve().parent / "fixtures"
DRIVER = FIXTURES / "renderer_whole_reservation_driver.rs"
CALIBRATION = FIXTURES / "renderer_whole_reservation_calibration.rs"


def pin(path):
    return {"file": path.name, "sha256": established.digest(path.read_bytes())}


def exact_input(args, profile, report):
    case = args.capture_dir / f"ordinary-o{profile}.rs"
    invocation = args.capture_dir / f"ordinary-o{profile}-rustc.json"
    flags = json.loads(invocation.read_text())
    assert flags["rustc"]["sha256"] == established.RUSTC_HASH
    options = flags["arguments"]
    assert options[-3] == "-o" and Path(options[-1]).name == "package.rs"
    expected = ["--edition=2021", "--target", established.RUST_TARGET,
                "--crate-name", "llmlang_native", "--crate-type", "bin",
                "-C", "overflow-checks=yes", "-C", "target-cpu=x86-64", "-C", "debuginfo=2"]
    if profile:
        expected += ["-C", "opt-level=3"]
    assert options[:-3] == expected
    content = case.read_bytes()
    assert established.digest(content) == report["execution"]["executable_rust_sha256"]
    assembly, separator, _ = content.rpartition(b"\nfn main () {")
    assert separator
    preimage = json.dumps(assembly.decode(), ensure_ascii=False, separators=(",", ":")).encode()
    assert established.digest(preimage) == report["assembled_rust_hash"]
    return assembly, expected, case, invocation


def authenticate_path(assembly, frame, expected):
    renderer = f"fn llmlang_source_{established.RENDERER}".encode()
    append = f"llmlang_source_{established.APPEND}".encode()
    assert assembly.count(renderer) == 1
    body = assembly[assembly.index(renderer):]
    assert body.count(append + b" (") == 96
    header = expected.split(b"\n", 1)[0] + b"\n"
    assert len(header) == 49 and assembly.count(b'b"' + header[:-1] + b'\\n"') == 1
    assert re.search(rb"let mut b10 : Vec < u8 > = llmlang_source_[0-9a-f]{64} \(b9\)", body)
    site = append + b' (& mut b10 , & (b"    let ") [..])'
    assert body.count(site) == 1
    assert body.index(site) > body.index(b"while ((b11) < (b4))")
    assert frame == b"LSW\x02c\0\0\0\0"
    assert b'Vec :: reserve (output , < [_] > :: len (source))' in assembly
    return site.decode(), body.index(site)


def inputs():
    cases = {row["name"]: row for row in fixtures.explicit_cases()}
    ordinary = cases["callee arity 2, helper False, opcode b'c'"]
    helper = cases["callee arity 2, helper True, opcode b'c'"]
    assert ordinary["frame"] == helper["frame"] and not ordinary["helper"] and helper["helper"]
    assert ordinary["arity"] == helper["arity"] == 2
    assert not cases["length-8"]["expected"]
    return bytes(ordinary["frame"]), bytes(ordinary["expected"]), bytes(helper["expected"]), b""


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for path in ("rustc", "receipt-log", "capture-dir", "corpus", "work-dir"):
        parser.add_argument(f"--{path}", type=lambda value: Path(value).resolve(), required=True)
    args = parser.parse_args()
    assert __debug__ and platform.machine() == "x86_64" and platform.system() == "Linux"
    assert pin(args.rustc)["sha256"] == established.RUSTC_HASH
    report = established.read_receipt(args.receipt_log)
    assert pin(args.corpus)["sha256"] == report["execution"]["corpus_sha256"]
    tool_version = established.run([str(args.rustc), "-vV"]).stdout.decode().strip()
    assert tool_version.splitlines()[0] == established.RUSTC_VERSION
    args.work_dir.mkdir()
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    frame, normal, helper, guard = inputs()
    constants = {"CASE_FRAME": frame, "EXPECTED_ORDINARY": normal,
                 "EXPECTED_HELPER": helper, "EXPECTED_GUARD": guard}
    declarations = "\n".join(f"const {key}: &[u8] = &{list(value)};" for key, value in constants.items())
    perturbed_root = declarations.encode() + b"\n" + DRIVER.read_bytes()
    enter = "enter exact guarded renderer\n"
    captured = "observed header allocation: 49 align=1\n"
    growth = "observed header-pointer growth: 49->98 align=1\n"
    denial = "synthetically denied exactly one growth\n"
    expected = {
        "allow": (0, f"returned: bytes={len(normal)} captures=1 growths=1 armed=false\n", enter+captured+growth),
        "guard": (0, "returned: bytes=0 captures=0 growths=0 armed=true\n", enter),
        "alternate_header": (0, f"returned: bytes={len(helper)} captures=0 growths=0 armed=true\n", enter),
        "deny": (-signal.SIGABRT, "", enter+captured+growth+denial+"memory allocation of 98 bytes failed\n"),
    }
    profiles = {}
    for profile in (0, 3):
        assembly, flags, original_source, invocation = exact_input(args, profile, report)
        exact_site, byte_offset = authenticate_path(assembly, frame, normal)
        original_binary = args.capture_dir / f"renderer{profile}"
        retained_binary = original_binary.is_file()
        if not retained_binary:
            original_binary = args.work_dir / f"ordinary-o{profile}"
            established.run([str(args.rustc), *flags, "-o", str(original_binary), str(original_source)])
        original = established.run([str(original_binary), str(args.corpus)])
        assert original.stderr == b"" and original.stdout == b"checked 66180 complete results (805504 bytes)\n"
        source = args.work_dir / f"observer-o{profile}.rs"
        source.write_bytes(assembly+b"\n"+perturbed_root)
        executable = args.work_dir / f"observer-o{profile}"
        command = [str(args.rustc), *flags, "-o", str(executable), str(source)]
        established.run(command)
        observed = {}
        for mode, outcome in expected.items():
            child = established.run([str(executable), mode], check=False)
            actual = (child.returncode, child.stdout.decode(), child.stderr.decode())
            assert actual == outcome, (profile, mode, actual, outcome)
            observed[mode] = {"returncode": actual[0], "stdout": actual[1], "stderr": actual[2]}
        calibration_call = b"trace_exact_append (& b10 , b\"    let \") ; "
        needle = b"let _ = " + exact_site.encode() + b" ;"
        assert assembly.count(needle) == 1
        traced_assembly = assembly.replace(needle, calibration_call + needle)
        assert traced_assembly.replace(calibration_call, b"", 1) == assembly
        traced = args.work_dir / f"site-calibration-o{profile}.rs"
        traced.write_bytes(traced_assembly+b"\n"+perturbed_root+b"\n"+CALIBRATION.read_bytes())
        traced_binary = args.work_dir / f"site-calibration-o{profile}"
        trace_command = [str(args.rustc), *flags, "-o", str(traced_binary), str(traced)]
        established.run(trace_command)
        calibrated = {}
        for mode in ("allow", "deny"):
            child = established.run([str(traced_binary), mode], check=False)
            marker = "selected append site before growth: captured pointer, 49 bytes, source=8\n"
            status, stdout, stderr = expected[mode]
            assert stderr.count(growth) == 1
            actual = (child.returncode, child.stdout.decode(), child.stderr.decode())
            assert actual == (status, stdout, stderr.replace(growth, marker+growth)), (profile, mode, actual)
            calibrated[mode] = {"returncode": actual[0], "stdout": actual[1], "stderr": actual[2]}
        profiles[f"O{profile}"] = {
            "exact_append_call_site": exact_site,
            "site_offset_relative_to_renderer": byte_offset,
            "ordinary_source": pin(original_source),
            "ordinary_rustc_invocation": pin(invocation),
            "ordinary_executable": pin(original_binary),
            "ordinary_artifact_origin": "retained_binary" if retained_binary else "rebuilt_from_authenticated_source",
            "ordinary_execution": original.stdout.decode(),
            "instrumented_source": pin(source),
            "instrumented_executable": pin(executable),
            "rustc_flags": flags,
            "observations": observed,
            "separate_site_calibration": {
                "source": pin(traced),
                "executable": pin(traced_binary),
                "observations": calibrated,
            },
        }
    print(json.dumps({
        "status": "BOUNDED_OBSERVATION_EXACT_GUARDED_RENDERER_WITH_SYNTHETIC_ALLOCATOR",
        "query_hash": report["query_hash"],
        "owner_inputs": report["owner_inputs"],
        "renderer_impl_hash": established.RENDERER,
        "append_impl_hash": established.APPEND,
        "append_contract_hash": established.APPEND_CONTRACT,
        "target": established.TARGET,
        "observations_per_profile": len(expected),
        "separate_calibrations_per_profile": 2,
        "ordinary_corpus_observations_per_profile": report["execution"]["observations_per_profile"],
        "body_hash": report["body_hash"],
        "selected_provider_context": report["ordinary_provider_context"]["selected_stdlib"],
        "checked_assembly_sha256": report["assembled_rust_hash"],
        "observer": pin(DRIVER),
        "calibration": pin(CALIBRATION),
        "receipt": pin(args.receipt_log),
        "runner": pin(Path(__file__).resolve()),
        "corpus": pin(args.corpus),
        "rustc": {**pin(args.rustc), "version": tool_version},
        "frame_hex": frame.hex(),
        "ordinary_oracle_bytes": normal.hex(),
        "helper_oracle_bytes": helper.hex(),
        "profiles": profiles,
        "reservation_policy": "OPEN",
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
