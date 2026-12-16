"""Verify, restore and run the unified ADR-032 argument dispatch."""
import argparse
import json
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory

from bootstrap_u149_repin_e2e import run_bound_queries
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import create, session
from unified_size_spelling_e2e import apply, digest, public_function
from unified_stdlib_byte_sequence_e2e import clean_git_package


PACKAGE = "startup_dispatch"
SIGNATURE = "(args: LaunchArgs) -> ExitStatus"
LAUNCHER = "006411aad9003952729bc9d717a10e96c6988a4e37dbd81de493d90fd37dc7c4"
STDLIB_VERSION = "252c0f5bbba1e3932c75d8ec7c3ffbb1f323c39f7717bb759cb94b507824d1f1"
LINUX_IO = {
    "stdin": "ec321dcc12dcdf629e856354e2145c2ecde1e96db20d6be3b00e836f736581a1",
    "read": "b128be45aa0496db2f3997e016f6f233849db009edcfa47c3a380fe94b7bcfcc",
    "stdout": "4716a49894069082456fea7cfebe68a87fcb1781996dc5f88aae2b87011c48cb",
    "write_all": "c3b81edff18abd50f7afe0b2351a5b8a975c51ba86597dba0ecbe72120d52504",
}
DISPATCH = r"""{
    match slice::len(args) {
        0 => return 3,
        1 if &args[0][..] == b"\xff" => return 7,
        2 if &args[1][..] == b"" => return 9,
        2 if &args[1][..] == b"" => return 12,
        _ => return 1,
    }
}"""
CASES = [
    ([], 3), ([b""], 1), ([b"\xff"], 7), ([b"\xc3\xbf"], 1),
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
    row = next(row for row in json.loads((package / "functions.json").read_text()) if row["implHash"] == LAUNCHER)
    signatures = json.loads((package / "function_signatures.json").read_text())
    assert any(item["functionSignatureHash"] == row["functionSignatureHash"]
               and item["functionSignatureContent"] == SIGNATURE for item in signatures)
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
    mode = re.search(r"let mode\s*:\s*U8\s*=\s*(match\s+slice\s*::\s*len\s*\(args\)\s*\{.*?\})\s*;", source, re.S)[1]
    # Observe the selected mode as an exit status. The stock launcher's
    # subsequent processing and I/O stay outside this dispatch witness.
    mode = re.sub(r"=>\s*([0-9]+)", r"=> return \1", mode)
    cases = [([], 0), ([b"project-call"], 1), ([b"bad"], 1)]
    for length, flag, status in re.findall(r'(\d+) if &\s*args\s*\[0\]\s*\[\.\.\]\s*== b"([^"]+)"\s*=>\s*return (\d+)', mode):
        args = [flag.encode(), *([b"\xff"] * (int(length) - 1))]
        cases.extend(((args, int(status)), (args + [b""], 1), ([b"?" + args[0], *args[1:]], 1)))
    assert len(cases) == 36, cases
    return "{ " + mode + " }", cases, source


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


def exercise(server, work, launcher):
    source, cases, full = exact_mode_dispatch(launcher) if launcher else (DISPATCH, CASES, None)
    native = {"package_name": PACKAGE, "target": "linux-x86_64"}
    with session(server, work / "author", "file") as client:
        assert client.call("inspect_spg", {})["packages"] == []
        workspace = create(client, PACKAGE)
        for label, changes, reason in (
            ("out-of-bounds", operations(DISPATCH.replace("args[0]", "args[1]")), "below the matched count"),
            ("mutable-borrow", operations(DISPATCH.replace("&args[0]", "&mut args[0]")), "ordered LaunchArgs"),
            ("different-owner", operations(DISPATCH.replace("args[0]", "other[0]")), "ordered LaunchArgs"),
            ("wrong-target", operations(DISPATCH, arch="aarch64", os_name="macos"), "Linux x86-64 scope"),
            ("fabricated-contract", operations(DISPATCH, rules=[{"kind": "ensures", "predicate": "false"}]),
             "empty provided contract"),
        ):
            error = apply(client, workspace, label, changes, succeeds=False)
            assert reason in error["message"], (label, error)

        if full is not None:
            error = apply(client, workspace, "original-full-launcher", operations(full), succeeds=False)
            assert "ordered LaunchArgs" in error["message"], error
            print(f"Exact launcher {LAUNCHER}: {error['message']}", flush=True)
            print(json.dumps({"conditional_read_window": check_launcher_read_window(full)}, sort_keys=True))
        stage = apply(client, workspace, "startup-dispatch", operations(source))
        verify(client, stage)
        package = publish(client, stage)
        pin = stage["identities"]["main"]
        original = stored(client, pin)
        assert original["canonicalTextVersion"] == 1
        assert "match slice::len(args)" in original["canonicalBody"]
        assert original["semanticBody"]["body"]["parameters"] == ["LaunchArgs"]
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
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-launch-arguments-") as directory:
        print(json.dumps(exercise(args.server.resolve(strict=True), Path(directory), args.launcher_package), sort_keys=True))
