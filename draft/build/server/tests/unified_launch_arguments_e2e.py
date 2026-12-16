"""Verify, restore and run the unified ADR-032 argument dispatch."""
import argparse
import json
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory

from active_linux_io_boundary_e2e import LINUX_IO
from bootstrap_u149_repin_e2e import run_bound_queries
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import create, session
from unified_size_spelling_e2e import apply, digest, public_function
from unified_stdlib_byte_sequence_e2e import clean_git_package


PACKAGE = "startup_dispatch"
SIGNATURE = "(args: LaunchArgs) -> ExitStatus"
LAUNCHER = "006411aad9003952729bc9d717a10e96c6988a4e37dbd81de493d90fd37dc7c4"
RUN_FRAME = "55968948544817feadaeddee8153768c8cfa004bdd3e35ba8aefce0b8b4d9c45"
VALIDATOR = "8dc9f7c8411264f3d20a5d692a51828960aa010e4a3bbbdc89606a0f9a10dda4"
RENDERER = "bcf4453a3eca6a08e1cc5c336988377bc51d65a74c604afac9c72e1bb15a6ae3"
EMPTY_CONTRACT = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509"
STDLIB_VERSION = "252c0f5bbba1e3932c75d8ec7c3ffbb1f323c39f7717bb759cb94b507824d1f1"

DISPATCH = r"""{
    match slice::len(args) {
        0 => return 3,
        1 if &args[0][..] == b"\xff" => return 7,
        2 if &args[1][..] == b"" => return 9,
        2 if &args[1][..] == b"" => return 12,
        _ => return 1,
    }
}"""
MODE = r"""{
    let mode: U8 = match slice::len(args) {
        0 => 3,
        1 if &args[0][..] == b"\xff" => 255,
        2 if &args[1][..] == b"" => 9,
        2 if &args[1][..] == b"" => 12,
        _ => return 1,
    };
    return mode as I32;
}"""
CASES = [
    ([], 3), ([b""], 1), ([b"\xff"], 255), ([b"\xc3\xbf"], 1),
    ([b"\xff", b""], 9), ([b"", b"\xff"], 1), ([b"x", b"", b"x"], 1),
]


def operations(source, *, signature=SIGNATURE, arch="x86_64", os_name="linux", rules=()):
    rows = public_function(PACKAGE, "main", signature, source)
    for operation in rows:
        if operation["op"] in ("put_function", "bind"):
            operation.update(arch=arch, os=os_name)
    return [{"op": "put_contract", "id": "plain", "rules": list(rules)}, *rows]


def stored(client, pin):
    tables = client.call("inspect_spg", {"package_name": PACKAGE, "mode": "raw"})["tables"]
    row = tables["functions"][pin]
    assert tables["function_signatures"][row["functionSignatureHash"]]["functionSignatureContent"] == SIGNATURE
    assert pin == digest("llmlang-implementation/v2", {
        "function_signature_hash": row["functionSignatureHash"],
        "body_hash": row["bodyHash"],
        "provided_contract_hash": row["providedContractHash"],
        "arch": "x86_64",
        "os": "linux",
    })
    return row


def exact_mode_dispatch(package):
    compiler = {row["implHash"]: row for row in json.loads((package / "functions.json").read_text())}
    signatures = {item["functionSignatureHash"]: item["functionSignatureContent"]
                  for item in json.loads((package / "function_signatures.json").read_text())}
    row = compiler[LAUNCHER]
    frame = compiler[RUN_FRAME]
    assert signatures[row["functionSignatureHash"]] == SIGNATURE
    assert signatures[frame["functionSignatureHash"]] == "() -> U8"
    assert frame["providedContractHash"] == EMPTY_CONTRACT and (frame["arch"], frame["os"]) == ("x86_64", "linux")
    calls = re.findall(r'\bcall\s*\(\s*"([0-9a-f]{64})"\s*,\s*"([0-9a-f]{64})"', frame["canonicalBody"])
    assert [pin for pin, _ in calls] == [VALIDATOR, VALIDATOR, RENDERER, RENDERER, VALIDATOR, RENDERER]
    for pin, required in calls:
        assert compiler[pin]["providedContractHash"] == required == EMPTY_CONTRACT
    verify_frame_windows(frame["canonicalBody"])
    source = row["canonicalBody"]
    stdlib = package.parent / "stdlib"
    names = set(re.findall(r"stdlib\s*::\s*io\s*::\s*(\w+)", source))
    assert names == LINUX_IO.keys()
    interfaces = {interface["interfaceHash"]: interface
                  for interface in json.loads((stdlib / "interfaces.json").read_text())}
    functions = {function["implHash"]: function
                 for function in json.loads((stdlib / "functions.json").read_text())}
    for name, pin in LINUX_IO.items():
        function = functions[pin]
        assert (function["arch"], function["os"]) == ("x86_64", "linux")
        binding, = (binding for binding in json.loads((stdlib / "bindings.json").read_text())
                    if binding["implHash"] == pin and interfaces[binding["interfaceHash"]]["name"] == f"stdlib.io.{name}")
        assert binding["versionHash"] == STDLIB_VERSION
        assert interfaces[binding["interfaceHash"]]["publicContractHash"] == function["providedContractHash"]
    print(json.dumps({"historical_linux_io": LINUX_IO, "stdlib_version": STDLIB_VERSION}, sort_keys=True))
    mode = re.search(r"let mode\s*:\s*U8\s*=\s*match\s+slice\s*::\s*len\s*\(args\)\s*\{.*?\}\s*;", source, re.S)[0]
    # Observe the selected mode as an exit status. The stock launcher's
    # subsequent processing and I/O stay outside this dispatch witness.
    cases = [([], 0), ([b"project-call"], 1), ([b"bad"], 1)]
    for length, flag, status in re.findall(r'(\d+) if &\s*args\s*\[0\]\s*\[\.\.\]\s*== b"([^"]+)"\s*=>\s*(\d+)', mode):
        args = [flag.encode(), *([b"\xff"] * (int(length) - 1))]
        cases.extend(((args, int(status)), (args + [b""], 1), ([b"?" + args[0], *args[1:]], 1)))
    assert len(cases) == 36, cases
    start, stop = source.index("let full_lowerer ="), source.index("let mut input")
    preflight = source[start:stop]
    exact_pins = [value.encode() for value in re.findall(r'b"([0-9a-f]{64})"', preflight)]
    assert len(exact_pins) == 5
    arguments = [b"project-launcher-projector", *exact_pins]
    cases.append((arguments, 11))
    for offset in range(1, len(arguments)):
        modified = arguments.copy()
        modified[offset] = b"f" * 64
        cases.append((modified, 11 if offset == 1 else 1))
    cases.append(([b"project-validator-projector", *exact_pins], 10))
    return "{ " + mode + " " + preflight + " return mode as I32; }", cases, source


def verify_frame_windows(source):
    normalized = "".join(source.split())
    assert "letsplit=5+(bytes[3]asUsize)*256+(bytes[4]asUsize)" in normalized
    assert "ifsplit<14||split>used||used-split<9{return1;}" in normalized
    assert "Ok(())=>0,Err(_)=>2" in normalized
    prelude = """
(set-logic QF_LIA)
(declare-const used Int)
(declare-const hi Int)
(declare-const lo Int)
(define-fun split () Int (+ 5 (* 256 hi) lo))
(assert (<= 5 used 1284))
(assert (<= 0 hi 255))
(assert (<= 0 lo 255))
(assert (<= 14 split used))
"""
    queries = [
        ("two-borrowed-frames", "(>= (- used split) 9)", "(and (<= 5 split used) (<= 9 (- split 5)) (<= 9 (- used split)))", "unsat"),
        ("truncated-caller", "(< (- used split) 9)", "(<= 9 (- used split))", "sat"),
    ]
    observed = run_bound_queries([
        (name, f"{prelude}\n(assert {condition})\n(assert (not {claim}))", expected)
        for name, condition, claim, expected in queries
    ])
    print(f"Historical run_frame windows and call order: {observed}", flush=True)


def check_launcher_read_window(source):
    """Prove launcher arithmetic conditional on the existing read contract."""
    capacity = int(re.search(r"\[0_u8;\s*(\d+)\]", source)[1])
    limits = re.search(r"let limit:\s*Usize\s*=\s*match mode\s*\{([^}]+)\}", source)[1]
    limits = [int(value) for value in re.findall(r"=>\s*(\d+)", limits)]
    assert limits and max(limits) == capacity
    assert "buffer[used..limit]" in source and "if used == limit { return 1 ; }" in source
    prelude = f"""
(set-logic QF_LIA)
(declare-const limit Int)
(declare-const used Int)
(declare-const count Int)
(assert (or {' '.join(f'(= limit {limit})' for limit in limits)}))
(assert (<= 0 used))
(assert (< used limit))
"""
    edge = "(<= 1 count (- limit used))"
    tests = [
        ("exclusive-destination", "true", f"(<= 0 used limit {capacity})", "unsat"),
        ("successful-read", edge, "(< used (+ used count) (+ limit 1))", "unsat"),
        ("short-read-preserves-next-window", f"(and {edge} (< (+ used count) limit))",
         "(<= 0 (+ used count) limit)", "unsat"),
        ("full-read-exit", f"(and {edge} (= (+ used count) limit))", "(not (< (+ used count) limit))", "unsat"),
        ("fabricated-success-nine-for-eight", "(and (= (- limit used) 8) (= count 9))",
         "(<= (+ used count) limit)", "sat"),
    ]
    return run_bound_queries([
        (name, f"{prelude}\n(assert {premise})\n(assert (not {goal}))", outcome)
        for name, premise, goal, outcome in tests
    ])


def exercise(server, work, launcher, frame_control=False):
    source, cases, full = exact_mode_dispatch(launcher) if launcher else (MODE, CASES, None)
    native = {"package_name": PACKAGE, "target": "linux-x86_64"}
    with session(server, work / "author", "file") as client:
        assert client.call("inspect_spg", {})["packages"] == []
        workspace = create(client, PACKAGE)
        for label, candidate, reason in (
            ("out-of-bounds", MODE.replace("args[0]", "args[1]"), "below the matched count"),
            ("mutable-borrow", MODE.replace("&args[0]", "&mut args[0]"), "ordered LaunchArgs"),
            ("wrong-mode-type", MODE.replace("mode: U8", "mode: USize"), "requires U8"),
            ("mode-overflow", MODE.replace("=> 255", "=> 256"), "too large to fit"),
            ("wrong-binding", MODE.replace("return mode", "return unbound_mode"), "selected mode binding"),
            ("wrong-result", MODE.replace("mode as I32", "mode as U8"), "lossless U8 to I32"),
        ):
            error = apply(client, workspace, label, operations(candidate), succeeds=False)
            assert reason in error["message"], (label, error)

        if full is not None:
            arm = '6 if &args[0][..] == b"project-launcher-projector"'
            assert source.count(arm) == 1
            shortened = source.replace(arm, "4" + arm[1:])
            error = apply(client, workspace, "insufficient-mode-count", operations(shortened), succeeds=False)
            assert "exceeds a selected mode's count" in error["message"], error
            error = apply(client, workspace, "original-full-launcher", operations(full), succeeds=False)
            assert "missing exact unified Linux binding for bootstrap_rust_compiller.run_frame" in error["message"], error
            print(f"Exact launcher {LAUNCHER}: {error['message']}", flush=True)
            print(json.dumps({"conditional_read_window": check_launcher_read_window(full)}, sort_keys=True))
        frame_pin = None
        if frame_control:
            provider = public_function(PACKAGE, "run_frame", "() -> U8", "{ return 42u8; }")
            for operation in provider:
                if operation["op"] in ("put_function", "bind"):
                    operation.update(arch="x86_64", os="linux")
            workspace = apply(client, workspace, "frame-provider", [
                {"op": "put_contract", "id": "plain", "rules": []}, *provider,
            ])
            frame_pin = workspace["identities"]["run_frame"]
            contract = workspace["identities"]["plain"]
            continuation = "let full_lowerer" if full else "return mode as I32;"
            source = source.replace(continuation,
                                    f"if mode == 0 {{ return {PACKAGE}::run_frame() as I32; }} {continuation}", 1)
            wrong = source.replace(f"{PACKAGE}::run_frame()", f'call("{ "f" * 64 }", "{contract}")')
            refused = apply(client, workspace, "wrong-frame-pin", operations(wrong), succeeds=False)
            assert "missing exact unified run_frame implementation" in refused["message"], refused
            old = source.replace(f"{PACKAGE}::run_frame()", f'call("{RUN_FRAME}", "{contract}")')
            refused = apply(client, workspace, "historical-frame-pin", operations(old), succeeds=False)
            assert "missing exact unified run_frame implementation" in refused["message"], refused
            wrong_contract = source.replace(f"{PACKAGE}::run_frame()", f'call("{frame_pin}", "{ "f" * 64 }")')
            refused = apply(client, workspace, "wrong-frame-contract", operations(wrong_contract), succeeds=False)
            assert "exact unified Linux provider and contract" in refused["message"], refused
            cases = [(args, 42 if not args else code) for args, code in cases]
        stage = apply(client, workspace, "startup-dispatch", operations(source))
        verify(client, stage)
        package = publish(client, stage)
        pin = stage["identities"]["main"]
        original = stored(client, pin)
        assert original["canonicalTextVersion"] == 1
        assert "let mode: U8 = match slice::len(args)" in original["canonicalBody"]
        body = original["semanticBody"]["body"]
        assert body["parameters"] == ["LaunchArgs"]
        count, decision, mode, *preflight, result = body["statements"]
        assert count == {"kind": "let", "id": 1, "ty": "usize",
                         "initializer": {"kind": "slice_len", "operand": {"kind": "binding", "id": 0}}}
        assert mode == {"kind": "let", "id": 2, "ty": "u8",
                        "initializer": {"kind": "binding", "id": 2**31}}
        assert result == {"kind": "return", "value": {"kind": "integer_conversion", "source": "u8",
                          "target": "i32", "mode": "proof", "operand": {"kind": "binding", "id": 2}}}
        selected = []
        while decision["kind"] == "if":
            arm, = decision["then_branch"]
            assert arm["kind"] == "temp_let" and arm["id"] == 2**31 and arm["ty"] == "u8"
            selected.append(int(arm["initializer"]["value"]))
            decision, = decision["else_branch"]
        assert decision == {"kind": "return", "value": {"kind": "integer", "ty": "i32", "value": "1"}}
        if frame_control:
            call_branch, *preflight = preflight
            call = call_branch["then_branch"][0]["value"]["operand"]
            assert call["reference"]["impl_hash"] == frame_pin
            assert call["reference"]["required_contract_hash"] == contract
            assert call["signature"] == {"parameters": [], "result": "u8"}
            package_rows = client.call("inspect_spg", {"package_name": PACKAGE, "mode": "raw"})["tables"]
            reference, = (row for row in package_rows["verification_obligations"].values()
                          if row["kind"] == "call_compatibility" and row["callerImplHash"] == pin)
            assert reference["calleeImplHash"] == frame_pin
        if full:
            binding, guard = preflight
            assert binding["kind"] == "let" and binding["id"] == 3 and binding["ty"] == "bool"
            assert binding["initializer"]["kind"] == "logical_and"
            assert guard["kind"] == "if" and guard["condition"]["left"] == {"kind": "binding", "id": 3}
            assert "let full_lowerer = mode == 11" in original["canonicalBody"]
        else:
            assert not preflight
        assert selected == (list(range(12)) if full else [3, 255, 9, 12])
        assert original["bodyHash"] == digest("llmlang-semantic-ast/v1", original["semanticBody"])
        receipts = {level: client.call("build_package", {**native, "optimize": bool(level),
                   "expected_version_hash": package["version_hash"]})["build_inputs"] for level in (0, 3)}

    for backend in ("file", "sqlite"):
        path = clean_git_package(work / backend, package)
        with session(server, work / f"cold-{backend}", backend) as client:
            assert client.call("inspect_spg", {})["packages"] == []
            assert client.call("import_package", {"path": str(path)})["version_hash"] == package["version_hash"]
            assert stored(client, pin) == original
            refused = client.call("build_package", {**native, "expected_version_hash": "f" * 64}, succeeds=False)
            assert refused["code"] == "MissingDependency", refused
            for level, receipt in receipts.items():
                built = client.call("build_package", {**native, "optimize": bool(level), "expected_build_inputs": receipt})
                assert built["build_inputs"] == receipt
                for args, status in cases:
                    process = subprocess.run([built["artifact"], *args], timeout=10, capture_output=True)
                    assert (process.returncode, process.stdout, process.stderr) == (status, b"", b""), (args, process)
    return {"implementation": pin, "body_hash": original["bodyHash"], "version": package["version_hash"],
            "cases_per_build": len(cases)}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("--launcher-package", type=Path)
    parser.add_argument("--frame-control", action="store_true")
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-launch-arguments-") as directory:
        print(json.dumps(exercise(args.server.resolve(strict=True), Path(directory), args.launcher_package, args.frame_control), sort_keys=True))
