"""Capture production LLVM IR and check a narrow guarded divide-reuse transformation."""

import argparse
from collections import Counter
import ctypes as c
from hashlib import sha256
from itertools import product
import json
from os import environ
from pathlib import Path
import platform
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

from reuse import transform

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PACKAGE = "t49_ir"
MIN, MAX = -(1 << 31), (1 << 31) - 1
ZERO, OVERFLOW = 1 << 32, (1 << 32) + 1
SIGNATURES = {
    "checked": "(x: I32, d: I32, count: CMutPtr<U64>) -> I64",
    "subject": "(x: I32, d: I32, e: I32, enabled: Bool, replace: Bool, out: CMutPtr<I64>, count: CMutPtr<U64>) -> I64",
}
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from c_import_target import EDITION, PLAIN, VERSION, binding
from c_pointer_target import function
from mcp_e2e import apply_request, read_object, scope, server, shutdown_suite_daemons


def digest(raw):
    """Identify the exact typed, compiler and observation artifacts."""
    return sha256(raw).hexdigest()


def encoded(row):
    """Serialize one trace deterministically."""
    return json.dumps(row, sort_keys=True, separators=(",", ":")).encode()


def author(client, variant):
    """Publish exact source once per build and pin the checked callee behind the export."""
    bodies = {name: json.loads((HERE / f"{name}.body.json").read_bytes())["canonicalBody"].strip() for name in SIGNATURES}
    if variant == "eager":
        source = bodies["subject"]
        exact = "        let q = t49_ir::checked(x, d, count);\n        if q >= 4294967296i64 { return q; }\n"
        assert source.count(exact) == 1
        bodies["subject"] = source.replace(exact, "").replace("        if !enabled {", exact + "        if !enabled {")
    operations = [VERSION, PLAIN]
    for name, text in bodies.items():
        operations.extend((function(name, SIGNATURES[name], text), *binding(name, exported=name == "subject")))
    workspace = client.call("create_package", {"name": PACKAGE, "language_version": EDITION})
    change = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, variant, operations))
    inspect = f"llmlang://workspace/{change['workspace_id']}/object"
    check = client.call("verify_workspace", scope(change))["report"]["report"]
    assert check["status"] == "ASSUMPTIONS_RECORDED"
    objects = {}
    for name, body in bodies.items():
        identity = change["identities"][name]
        row = read_object(client, f"{inspect}/functions/{identity}")
        assert row["row"]["canonical_body"] == body
        sig_hash = row["row"]["function_signature_hash"]
        typed = read_object(client, f"{inspect}/function_signatures/{sig_hash}")["row"]
        assert typed["function_signature_content"] == SIGNATURES[name]
        callee = sorted({edge["uri"].rsplit("/", 1)[-1] for edge in row["outgoing"] if edge["relation"] == "Callee"})
        assert callee == ([change["identities"]["checked"]] if name == "subject" else [])
        objects[name] = {"implementation": identity, "typed": typed, "body": body, "callees": callee,
                         "contract": row["row"]["provided_contract_hash"], "content": row["content_hash"],
                         "primitive": [p for p in check["primitive_boundaries"] if p["implementation_hash"] == identity]}
    published = client.call("commit_workspace", scope(change))
    return published, {"status": check["status"], "objects": objects}


def capture(args, directory, variant):
    """Collect the module emitted by rustc before the custom one-call elimination."""
    directory.mkdir()
    env = {"RUSTC": str(HERE / "capture.py"), "LLMLANG_T49_RUSTC": str(args.rustc),
           "LLMLANG_T49_CAPTURE": str(directory.resolve())}
    try:
        with patch.dict(environ, env):
            with server(args.server, directory / "catalog") as client:
                package, subject = author(client, variant)
                artifact = client.call("build_package", {"snapshot_id": package["snapshot_id"],
                                                          "target": "linux-x86_64", "artifact_kind": "c_shared",
                                                          "optimize": False})
    finally:
        shutdown_suite_daemons()
    return Path(artifact["artifact"]), subject


def link(args, module, rustlib):
    """Assemble the exact module and link its emitted PIC object against the same Rust runtime."""
    obj, result = module.with_suffix(".o"), module.with_suffix(".so")
    subprocess.run([str(args.llc), "-filetype=obj", "-relocation-model=pic", str(module), "-o", str(obj)],
                   check=True, timeout=45)
    subprocess.run([str(args.cc), "-shared", "-Wl,-z,defs", str(obj), str(rustlib),
                    f"-Wl,-rpath,{rustlib.parent}", "-o", str(result)], check=True, timeout=45)
    return result


def oracle(values, variant):
    """Evaluate mathematically checked division and preserve the complete semantic event prefix."""
    x, d, e, enable, replace = values
    trace, count = [1], 0

    def quotient(denominator):
        """Truncate toward zero and increment a separate successful-divide counter."""
        nonlocal count
        if denominator == 0:
            return ZERO
        if x == MIN and denominator == -1:
            return OVERFLOW
        count += 1
        absolute = abs(x) // abs(denominator)
        return -absolute if (x < 0) != (denominator < 0) else absolute

    if variant != "eager" and not enable:
        return x, [1, 2], 0
    q = quotient(d)
    if q in (ZERO, OVERFLOW):
        return q, trace, count
    if not enable:
        return x, [1, 2], count
    trace.extend((3, q))
    if variant == "optimized" and not replace:
        r = q
    else:
        r = quotient(e if replace or variant == "wrong-operand" else d)
    if r in (ZERO, OVERFLOW):
        return r, trace, count
    trace.extend((4, r))
    total = q + r
    return (total if MIN <= total <= MAX else OVERFLOW), trace, count


def load(path):
    """Use the ABI on the precise native or re-linked module."""
    export = c.CDLL(str(path)).llmlang_c_subject
    export.argtypes = [c.c_int32, c.c_int32, c.c_int32, c.c_bool, c.c_bool,
                       c.POINTER(c.c_int64), c.POINTER(c.c_uint64)]
    export.restype = c.c_int64
    return export


def observe(export, values):
    """Observe result, exact event prefix and the separate count while checking memory guards."""
    data = (c.c_int64 * 7)(*([-939] * 7))
    start = c.cast(c.byref(data, 8), c.POINTER(c.c_int64))
    count = c.c_uint64(0)
    outcome = export(*values, start, c.byref(count))
    markers = list(data[1:-1])
    length = next((i for i, value in enumerate(markers) if value == -939), len(markers))
    assert (data[0], data[-1]) == (-939, -939) and markers[length:] == [-939] * (len(markers) - length)
    return outcome, markers[:length], count.value


def run_matrix(routes):
    """Compare three valid routes and two controls against distinct value/trace/count oracles."""
    functions = {name: load(file) for name, file in routes.items()}
    alphabet = (MIN, MIN + 1, -(1 << 30), -7, -3, -2, -1, 0, 1, 2, 3, 7, 1 << 30, MAX - 1, MAX)
    observations = {name: sha256() for name in functions}
    counts = {name: Counter() for name in functions}
    examples = {}
    for values in product(alphabet, alphabet, alphabet, (False, True), (False, True)):
        original = oracle(values, "original")
        for name, fn in functions.items():
            got = observe(fn, values)
            expected = oracle(values, "original" if name == "rustc-native" else name)
            assert got == expected, (name, values, got, expected)
            observations[name].update(encoded([values, got]) + b"\n")
            stats = counts[name]
            stats.update(cases=1, semantic_disagreements=int(got[:2] != original[:2]),
                         result_disagreements=int(got[0] != original[0]),
                         equal_result_bad_trace=int(got[0] == original[0] and got[1] != original[1]),
                         counter_disagreements=int(got[2] != original[2]), zero=int(got[0] == ZERO),
                         overflow=int(got[0] == OVERFLOW))
            stats[f"divides_{got[2]}"] += 1
            if got[:2] != original[:2]:
                examples.setdefault(name, [values, original, got])
            if values in ((-7, 3, 0, True, False), (-7, 3, 0, True, True),
                          (7, 0, 0, False, True), (MIN, -1, 1, True, False),
                          (MAX, 1, 0, True, False), (7, 3, 1, False, False)):
                examples.setdefault(str(values), {})[name] = got
    assert observations["original"].hexdigest() == observations["rustc-native"].hexdigest()
    assert counts["optimized"]["semantic_disagreements"] == 0 and counts["optimized"]["counter_disagreements"] > 0
    assert counts["eager"]["semantic_disagreements"] and counts["wrong-operand"]["equal_result_bad_trace"] > 0
    return {"alphabet": alphabet, "counts": counts, "examples": examples,
            "stream_sha256": {name: stream.hexdigest() for name, stream in observations.items()}}


def main():
    """Archive the actual exact compiler artifacts and apply checked call elimination to their CFG."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "rustc", "llc", "cc", "lean"):
        parser.add_argument(name, type=lambda value: Path(value).resolve(strict=True))
    parser.add_argument("--generated", type=Path)
    args = parser.parse_args()
    sources = [HERE / file for file in ("checked.body.json", "subject.body.json", "reuse.py", "capture.py", "Proof.lean")]
    proof = sources[-1]
    axioms = subprocess.check_output([str(args.lean), "-DwarningAsError=true", str(proof)],
                                     text=True, timeout=45).splitlines()
    allowed = {"propext", "Classical.choice", "Quot.sound"}
    assert len(axioms) == 6 and all(set(row.partition("[")[2].rstrip("]").split(", ")) <= allowed
                                    for row in axioms if "[" in row)
    sysroot = Path(subprocess.check_output([str(args.rustc), "--print", "sysroot"], text=True).strip())
    rustlib, = (sysroot / "lib/rustlib/x86_64-unknown-linux-gnu/lib").glob("libstd-*.so")
    with TemporaryDirectory(prefix="llmlang-t49-") as temporary:
        folder = Path(temporary)
        compiled, subject = capture(args, folder / "ordinary", "original")
        eager, eager_subject = capture(args, folder / "eager", "eager")
        original = folder / "ordinary/original.ll"
        exact = subject["objects"]
        first, second = exact["subject"]["implementation"], exact["checked"]["implementation"]
        optimized, mutated, graph = transform(original.read_text(), first, second)
        try:
            transform(mutated, first, second)
        except ValueError as error:
            denied = str(error)
        else:
            raise AssertionError("stale operand was admitted by reuse decoder")
        optimized_path, wrong_path = folder / "optimized.ll", folder / "wrong-operand.ll"
        optimized_path.write_text(optimized)
        wrong_path.write_text(mutated)
        stats = run_matrix({"rustc-native": compiled, "original": link(args, original, rustlib),
                            "optimized": link(args, optimized_path, rustlib), "eager": eager,
                            "wrong-operand": link(args, wrong_path, rustlib)})
        retained = {"package.rs": folder / "ordinary/package.rs", "original.ll": original,
                    "optimized.ll": optimized_path, "wrong-operand.ll": wrong_path,
                    "eager.ll": folder / "eager/original.ll", "eager-package.rs": folder / "eager/package.rs"}
        identities = {name: digest(path.read_bytes()) for name, path in retained.items()}
        if args.generated:
            args.generated.mkdir()
            for name, path in retained.items():
                shutil.copyfile(path, args.generated / name)
    binding = {"subject": subject, "artifacts": identities, "model": digest(proof.read_bytes())}
    print(json.dumps({"subject": subject, "eager": eager_subject, "artifacts": identities,
                      "binding": digest(encoded(binding)), "axioms": axioms, "observations": stats,
                      "decoded": graph, "stale_operand": denied, "python": platform.python_version(),
                      "rust_std_sha256": digest(rustlib.read_bytes()),
                      "tools": {name: digest(getattr(args, name).read_bytes()) for name in ("server", "rustc", "llc", "cc", "lean")},
                      "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes()) for path in (
                          Path(__file__), *sources, ROOT / "agent-test-tasks/examples/T49-ir-optimization.md")}},
                     sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
