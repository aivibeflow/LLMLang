"""Check ordered first-failure semantics and replay exact native subjects."""

import argparse
from collections import Counter
import ctypes as c
from hashlib import sha256
from itertools import chain, product
import json
import mmap
from pathlib import Path
import platform
import re
import resource
import signal
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from c_import_target import EDITION, PLAIN, VERSION, binding
from c_pointer_target import function
from mcp_e2e import apply_request, read_object, scope, server, shutdown_suite_daemons

LOW = -(1 << 63)
HIGH = (1 << 63) - 1
VALUES = (LOW, LOW + 1, -2, -1, 0, 1, 2, HIGH - 1, HIGH)
SIGNATURE = "(values: CConstPtr<I64>, n: U64)"
OBSERVATIONS = ("first overflowing prefix", "ordered reads through failure", "read-only frame", "U64 cursor")
EXAMPLES = ((), (HIGH, 1, -1), (LOW, -1, 1), (HIGH, -1, 1), (LOW, 1, -1), (LOW, HIGH, 1))


def digest(raw):
    """Identify the exact input bytes or a canonical result stream."""
    return sha256(raw).hexdigest()


def encoded(value):
    """Encode compact evidence independently of JSON field order."""
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode()


def oracle(items):
    """Use mathematical prefix sums and independently derive the permitted read indices."""
    totals = [sum(items[:i + 1]) for i in range(len(items))]
    for index, total in enumerate(totals):
        if not LOW <= total <= HIGH:
            return ("Overflow", index), list(range(index + 1))
    return ("Sum", totals[-1] if totals else 0), list(range(len(items)))


def wrapping_body(source):
    """Produce a wrapping control with representable arithmetic on either boundary."""
    first = source.index("        if value > ")
    last = source.index("        remaining -=", first)
    wrapped = """        if value > 0i64 && sum > 9223372036854775807i64 - value {
            sum = -9223372036854775808i64 + (sum - (9223372036854775807i64 - value) - 1i64);
        } else if value < 0i64 && sum < -9223372036854775808i64 - value {
            sum = 9223372036854775807i64 + (sum - (-9223372036854775808i64 - value)) + 1i64;
        } else {
            sum += value;
        }
"""
    return source[:first] + wrapped + source[last:]


def author(client, variant, source):
    """Inspect native enum source and publish three scalar views of its result."""
    package = "t41_" + variant
    work = client.call("create_package", {"name": package, "language_version": EDITION})
    tag = f"constant::{package}::Outcome"
    operations = [VERSION, PLAIN,
                  {"op": "put_enum", "id": "outcome", "name": f"{package}.Outcome", "copy_policy": "copyable",
                   "variants": [{"name": "Sum", "payload": ["I64"]},
                                {"name": "Overflow", "payload": ["U64"]}]},
                  function("sum_checked", SIGNATURE + f" -> Enum<{package}.Outcome>", source),
                  *binding("sum_checked")]
    for name, result, success, failure in (
        ("tag", "I32", "0i32", "1i32"), ("total", "I64", "value", "0i64"),
        ("index", "U64", "0u64", "index"),
    ):
        success_param = "value" if success == "value" else "_ignored"
        failure_param = "index" if failure == "index" else "_ignored"
        projection = (f"{{ match unsafe {{ {package}::sum_checked(values, n) }} {{ "
                      f"{tag}::Sum({success_param}) => {success}, {tag}::Overflow({failure_param}) => {failure} }} }}")
        operations.extend((function(name, f"{SIGNATURE} -> {result}", projection), *binding(name, exported=True)))
    edited = client.call("apply_change_set", apply_request(work["workspace_id"], 0, variant, operations))
    row_path = f"llmlang://workspace/{work['workspace_id']}/object"
    identity = edited["identities"]["sum_checked"]
    stored = read_object(client, f"{row_path}/functions/{identity}")
    sig_hash = stored["row"]["function_signature_hash"]
    signature = read_object(client, f"{row_path}/function_signatures/{sig_hash}")["row"]
    canonical_body = stored["row"]["canonical_body"]
    expected_body = source.replace(tag, "Constant_" + edited["identities"]["outcome"])
    assert re.sub(r"\s+", "", canonical_body) == re.sub(r"\s+", "", expected_body), canonical_body
    parameters, result = signature["function_signature_content"].split(" -> ")
    assert parameters == SIGNATURE and json.loads(result) == {"constant_hash": edited["identities"]["outcome"]}
    check = client.call("verify_workspace", scope(edited))["report"]["report"]
    premise, = (item for item in check["primitive_boundaries"] if item["implementation_hash"] == identity)
    assert premise["primitive"] == "unsafe_source" and premise["status"] == "ASSUMED"
    assert check["status"] == "ASSUMPTIONS_RECORDED"
    published = client.call("commit_workspace", scope(edited))
    manifest = json.loads((Path(published["package_path"]) / "manifest.json").read_bytes())
    subject = {"implementation": identity, "signature_id": sig_hash, "signature": signature,
               "body_sha256": digest(source.encode()), "canonical_body": canonical_body,
               "stored_content": stored["content_hash"],
               "provided_contract": stored["row"]["provided_contract_hash"], "premise": premise,
               "verification": check["status"], "profile": manifest}
    return published, subject


def load(path):
    """Load each field of the tagged result through the supported SysV scalar boundary."""
    library = c.CDLL(str(path))
    functions = {}
    for name, kind in (("tag", c.c_int32), ("total", c.c_int64), ("index", c.c_uint64)):
        method = getattr(library, f"llmlang_c_{name}")
        method.argtypes = (c.POINTER(c.c_int64), c.c_uint64)
        method.restype = kind
        functions[name] = method
    return functions


def native(fields, pointer, count):
    """Observe a single tag and then the corresponding payload on the same stable view."""
    discriminator = fields["tag"](pointer, count)
    assert discriminator in (0, 1)
    if discriminator:
        return "Overflow", fields["index"](pointer, count)
    return "Sum", fields["total"](pointer, count)


def guard_child(path, direction):
    """Protect the next page to distinguish an early return from a late physical read."""
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    page = mmap.PAGESIZE
    pages = mmap.mmap(-1, 2 * page)
    anchor = c.c_char.from_buffer(pages)
    base = c.addressof(anchor)
    prefix = (c.c_int64 * 2).from_address(base + page - 16)
    prefix[:] = (HIGH, 1) if direction == "upper" else (LOW, -1)
    protect = c.CDLL(None, use_errno=True).mprotect
    protect.argtypes = (c.c_void_p, c.c_size_t, c.c_int)
    protect.restype = c.c_int
    assert protect(base, page, mmap.PROT_READ) == 0
    assert protect(base + page, page, 0) == 0
    assert native(load(path), prefix, 3) == ("Overflow", 1)


def trials(path, variant):
    """Capture the exhaustive native result stream over the declared finite alphabet."""
    fields = load(path)
    assert native(fields, None, 0) == ("Sum", 0)
    counts = Counter()
    results = sha256()
    examples = []
    for items in chain.from_iterable(product(VALUES, repeat=n) for n in range(5)):
        data = (c.c_int64 * (len(items) + 2))(73, *items, -53)
        before = tuple(data)
        start = c.cast(c.byref(data, c.sizeof(c.c_int64)), c.POINTER(c.c_int64))
        expected, reads = oracle(items)
        result = native(fields, start, len(items))
        assert tuple(data) == before
        if variant == "reference":
            assert result == expected, (items, result, expected)
        else:
            wrapped = ((sum(items) - LOW) % (1 << 64)) + LOW
            assert result == ("Sum", wrapped), (items, result, wrapped)
        counts["cases"] += 1
        counts["disagreements"] += result != expected
        counts["expected_" + expected[0]] += 1
        if expected[0] == "Overflow" and LOW <= sum(items) <= HIGH:
            counts["overflow_with_in_range_final_sum"] += 1
        record = (items, expected, reads, result)
        results.update(encoded(record) + b"\n")
        if items in EXAMPLES:
            examples.append(record)
    statuses = {}
    for direction in ("upper", "lower"):
        guarded = subprocess.run([sys.executable, "-B", str(Path(__file__).resolve()), "--guard",
                                  str(path), direction], capture_output=True, timeout=30)
        expected_exit = 0 if variant == "reference" else -signal.SIGSEGV
        assert guarded.returncode == expected_exit, (guarded.returncode, guarded.stderr)
        statuses[direction] = "Overflow(1)" if guarded.returncode == 0 else "SIGSEGV"
    return {"counts": counts, "stream_sha256": results.hexdigest(), "examples": examples, "guard": statuses}


def main():
    """Check Lean proof assumptions, then replay the reference and counterexample bodies."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda value: Path(value).resolve(strict=True))
    parser.add_argument("lean", type=lambda value: Path(value).resolve(strict=True))
    args = parser.parse_args()
    proof = HERE / "Prefix.lean"
    check = subprocess.check_output([str(args.lean), "-DwarningAsError=true", str(proof)], text=True, timeout=45)
    axioms = check.splitlines()
    assert len(axioms) == 7 and "sorryAx" not in check and "native_decide" not in check
    allowed = {"propext", "Classical.choice", "Quot.sound"}
    assert all(set(line.partition("[")[2].rstrip("]").split(", ")) <= allowed
               for line in axioms if "[" in line)
    template = json.loads((HERE / "sum.body.json").read_bytes())["canonicalBody"].strip()
    variants = {}
    with TemporaryDirectory(prefix="llmlang-t41-") as temporary:
        try:
            with server(args.server, Path(temporary) / "catalog") as client:
                for variant, raw in (("reference", template), ("wrapping", wrapping_body(template))):
                    published, subject = author(client, variant, raw.replace("@PACKAGE@", f"t41_{variant}"))
                    builds = {}
                    for optimize in (False, True):
                        build = client.call("build_package", {"snapshot_id": published["snapshot_id"],
                                                              "target": "linux-x86_64",
                                                              "artifact_kind": "c_shared", "optimize": optimize})
                        builds["O3" if optimize else "O0"] = trials(Path(build["artifact"]), variant)
                    assert builds["O0"] == builds["O3"]
                    variants[variant] = {"subject": subject, "observations": builds}
        finally:
            shutdown_suite_daemons()
    interpretation = {"profile": "linux-x86_64", "scope": OBSERVATIONS,
                      "premises": ("stable valid readable view", "nonwrapping address steps",
                                   "short-circuit guard interpretation", "source-to-native lowering"),
                      "model_sha256": digest(proof.read_bytes())}
    bindings = {name: digest(encoded({"subject": variant["subject"], "interpretation": interpretation}))
                for name, variant in variants.items()}
    assert bindings["reference"] != bindings["wrapping"]
    print(json.dumps({"tools": {name: digest(path.read_bytes()) for name, path in vars(args).items()},
                      "lean": subprocess.check_output([str(args.lean), "--version"], text=True).strip(),
                      "python": platform.python_version(),
                      "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes()) for path in (
                          Path(__file__), HERE / "sum.body.json", proof,
                          ROOT / "agent-test-tasks/examples/T41-checked-array-sum.md")},
                      "axioms": axioms, "bindings": bindings, "interpretation": interpretation,
                      "alphabet": VALUES, "variants": variants}, sort_keys=True, indent=2))


if __name__ == "__main__":
    if sys.argv[1:2] == ["--guard"]:
        guard_child(Path(sys.argv[2]), sys.argv[3])
    else:
        main()
