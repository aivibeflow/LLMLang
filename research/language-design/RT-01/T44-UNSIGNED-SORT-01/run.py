"""Check exact in-place sort bodies, ordered memory observations and durable proof identities."""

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

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
RT07 = ROOT / "research/formal-verification/RT-07"
MODELS = (RT07 / "DAFNY-P03-NATIVE-SORT-01/Range.lean",
          RT07 / "DAFNY-P03-ORDERED-PASSES-01/Passes.lean", HERE / "Trace.lean")
TEMPLATE = HERE / "sort.body.json"
PACKAGE = "t44_sort"
BASE = "values: CMutPtr<I64>, lo: U64, hi: U64"
ALPHABET = (-(2 ** 63), -1, 0, 1, 2 ** 63 - 1)
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from c_import_target import EDITION, PLAIN, VERSION, binding
from c_pointer_target import function
from mcp_e2e import apply_request, read_object, scope, server, shutdown_suite_daemons


def digest(raw):
    """Identify exact project sources, tool bytes and observation records."""
    return sha256(raw).hexdigest()


def encoded(value):
    """Encode structured evidence in stable field order."""
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode()


def lean_replay(lean, work):
    """Load the two prior P03 models and check the unsigned range trace specialization."""
    work.mkdir()
    axioms = []
    for model in MODELS:
        shutil.copyfile(model, work / model.name)
        options = ["-o", model.stem + ".olean"] if model != MODELS[-1] else []
        output = subprocess.check_output([str(lean), "-DwarningAsError=true", *options, model.name],
                                         cwd=work, env=dict(environ, LEAN_PATH=str(work)), text=True, timeout=120)
        axioms.append(output.splitlines())
    assert list(map(len, axioms)) == [6, 10, 9]
    allowed = {"propext", "Classical.choice", "Quot.sound"}
    assert all(set(row.partition("[")[2].rstrip("]").split(", ")) <= allowed
               for model in axioms for row in model if "[" in row)
    return axioms


def measure(kind, index, value):
    """Emit a native memory event into the independent monitor buffer."""
    return (f"\n                    *out = {kind}i64; *c_offset(out, 1i64) = {index} as I64;"
            f" *c_offset(out, 2i64) = {value}; out = c_offset(out, 3i64);")


def observe(source, final_operand):
    """Record every actual array access, including the second store's operand."""
    marked = source.replace("    let mut head", "    let mut out = trace;\n    let mut head", 1)
    accesses = {
        "let challenger = *c_offset(values, scan as I64);": (0, "scan", "challenger"),
        "let incumbent = *c_offset(values, best as I64);": (0, "best", "incumbent"),
        "let left = *c_offset(values, head as I64);": (0, "head", "left"),
        "let right = *c_offset(values, best as I64);": (0, "best", "right"),
        "*c_offset(values, head as I64) = right;": (1, "head", "right"),
        f"*c_offset(values, best as I64) = {final_operand};": (1, "best", final_operand),
    }
    for read_or_write, event in accesses.items():
        assert marked.count(read_or_write) == 1
        marked = marked.replace(read_or_write, read_or_write + measure(*event))
    return marked


def bodies():
    """Generate the ordinary subject and two independent source-level controls."""
    ordinary = json.loads(TEMPLATE.read_bytes())["canonicalBody"].strip()
    marked = observe(ordinary, "left")
    swap = "*c_offset(values, best as I64) = "
    assert ordinary.count(swap + "left;") == 1
    duplicate = observe(ordinary.replace(swap + "left;", swap + "right;"), "right")
    preface = """    if lo > 0u64 && lo < hi {
        let outside = lo - 1u64;
        unsafe {
            let saved = *c_offset(values, outside as I64);""" + measure(0, "outside", "saved") + """
            let other = if saved == 0i64 { 1i64 } else { 0i64 };
            *c_offset(values, outside as I64) = other;""" + measure(1, "outside", "other") + """
            *c_offset(values, outside as I64) = saved;""" + measure(1, "outside", "saved") + """
        }
    }
"""
    restored = marked.replace("    let mut head", preface + "    let mut head", 1)
    return {"ordinary": ordinary, "trace": marked, "duplicate": duplicate, "restore": restored}


def author(client):
    """Publish the exact four Unit cores and separate status C ABI wrappers."""
    workspace = client.call("create_package", {"name": PACKAGE, "language_version": EDITION})
    candidates = bodies()
    operations = [VERSION, PLAIN]
    signatures = {}
    for label, source in candidates.items():
        monitored = label != "ordinary"
        signatures[label] = "(" + BASE + (", trace: CMutPtr<I64>" if monitored else "") + ")"
        exposed = label + "_observe"
        actual = "values, lo, hi" + (", trace" if monitored else "")
        operations.extend([function(label, signatures[label] + " -> Unit", source), *binding(label),
                           function(exposed, signatures[label] + " -> I32",
                                    f"{{ unsafe {{ {PACKAGE}::{label}({actual}); }} 0i32 }}"),
                           *binding(exposed, exported=True)])
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "unsigned-sort", operations))
    base = f"llmlang://workspace/{workspace['workspace_id']}/object"
    verified = client.call("verify_workspace", scope(edited))["report"]["report"]
    assert verified["status"] == "ASSUMPTIONS_RECORDED"
    subjects = {}
    for label, source in candidates.items():
        identity = edited["identities"][label]
        row = read_object(client, f"{base}/functions/{identity}")
        assert row["row"]["canonical_body"] == source, row["row"]["canonical_body"]
        sig_hash = row["row"]["function_signature_hash"]
        typed = read_object(client, f"{base}/function_signatures/{sig_hash}")["row"]
        assert typed["function_signature_content"] == signatures[label] + " -> Unit"
        boundary, = [value for value in verified["primitive_boundaries"] if value["implementation_hash"] == identity]
        assert boundary["primitive"] == "unsafe_source" and boundary["status"] == "ASSUMED"
        subjects[label] = {"identity": identity, "signature": typed, "body_sha256": digest(source.encode()),
                           "contract": row["row"]["provided_contract_hash"], "primitive": boundary,
                           "stored_content": row["content_hash"], "canonical_body": source}
    published = client.call("commit_workspace", scope(edited))
    return published, {"status": verified["status"], "subjects": subjects,
                       "manifest": json.loads((Path(published["package_path"]) / "manifest.json").read_bytes())}


def expected(data, lo, hi, label):
    """Evaluate each candidate as a Python array with separately logged physical reads and writes."""
    working, events = list(data), []

    def read(index):
        """Record the exact value read at the checked address."""
        observed = working[index]
        events.append((0, index, observed))
        return observed

    def write(index, value):
        """Record an intermediate store before updating the oracle memory."""
        events.append((1, index, value))
        working[index] = value

    if label == "restore" and 0 < lo < hi:
        saved = read(lo - 1)
        write(lo - 1, int(saved == 0))
        write(lo - 1, saved)
    for head in range(lo, hi):
        best = head
        for scan in range(head + 1, hi):
            if read(scan) < read(best):
                best = scan
        if best != head:
            left, right = read(head), read(best)
            write(head, right)
            write(best, right if label == "duplicate" else left)
    return working, events


def replay(artifact):
    """Compare actual Linux native results and monitor traces with frequency and frame oracles."""
    library = c.CDLL(str(artifact))
    functions = {}
    for label in bodies():
        call = getattr(library, f"llmlang_c_{label}_observe")
        call.argtypes = [c.POINTER(c.c_int64), c.c_uint64, c.c_uint64]
        if label != "ordinary":
            call.argtypes.append(c.POINTER(c.c_int64))
        call.restype = c.c_int32
        functions[label] = call
    assert functions["ordinary"](None, 0, 0) == 0 and functions["trace"](None, 0, 0, None) == 0
    summary = {name: Counter() for name in functions}
    streams = {name: sha256() for name in functions}
    samples = {}
    for length in range(5):
        for data in product(ALPHABET, repeat=length):
            for lo in range(length + 1):
                for hi in range(lo, length + 1):
                    ordered = list(data[:lo]) + sorted(data[lo:hi]) + list(data[hi:])
                    for label, call in functions.items():
                        block = (c.c_int64 * (length + 2))(41, *data, -23)
                        values = c.cast(c.byref(block, 8), c.POINTER(c.c_int64))
                        projected = ()
                        if label != "ordinary":
                            space = 3 * (length * length + 4 * length + 3) + 1
                            monitor = (c.c_int64 * space)(*([-7] * space))
                            projected = (monitor,)
                        assert call(values, lo, hi, *projected) == 0
                        assert block[0] == 41 and block[-1] == -23
                        final = list(block)[1:-1]
                        predicted, events = expected(data, lo, hi, label)
                        assert final == predicted and final[:lo] == list(data[:lo]) and final[hi:] == list(data[hi:])
                        losses = Counter(final[lo:hi]) != Counter(data[lo:hi])
                        assert not losses or label == "duplicate"
                        assert final == ordered or label == "duplicate"
                        observed = []
                        if projected:
                            recorded = list(monitor)
                            end = next(i for i in range(0, space, 3) if recorded[i] == -7)
                            assert recorded[end:] == [-7] * (space - end)
                            observed = list(zip(recorded[:end:3], recorded[1:end:3], recorded[2:end:3], strict=True))
                            assert observed == events, (label, data, lo, hi, observed, events)
                        outsider = [event for event in observed if not lo <= event[1] < hi]
                        assert bool(outsider) == (label == "restore" and 0 < lo < hi)
                        counts = summary[label]
                        counts["cases"] += 1
                        counts["reads"] += sum(kind == 0 for kind, _, _ in observed)
                        counts["writes"] += sum(kind == 1 for kind, _, _ in observed)
                        counts["frame_controls"] += bool(outsider)
                        counts["multiplicity_controls"] += losses
                        counts["ordered_but_wrong_multiplicity"] += losses and final[lo:hi] == sorted(final[lo:hi])
                        history = [data, lo, hi, final, observed]
                        streams[label].update(encoded(history) + b"\n")
                        if (data, lo, hi) in (((1, 0), 0, 2), ((1, 0, -1), 1, 3), ((0, 0, -1, 1), 1, 4)):
                            samples.setdefault(label, []).append(history)
    return {"counts": summary, "digest": {label: value.hexdigest() for label, value in streams.items()},
            "examples": samples}


def main():
    """Verify the unsigned adaptation and reconcile actual native memory observations."""
    parser = argparse.ArgumentParser(description=__doc__)
    for tool in ("server", "lean"):
        parser.add_argument(tool, type=lambda file: Path(file).resolve(strict=True))
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-t44-") as temporary:
        work = Path(temporary)
        axioms = lean_replay(args.lean, work / "lean")
        try:
            with server(args.server, work / "catalog") as client:
                published, subjects = author(client)
                builds = {}
                for optimize, label in ((False, "O0"), (True, "O3")):
                    artifact = client.call("build_package", {"snapshot_id": published["snapshot_id"],
                                                             "target": "linux-x86_64", "artifact_kind": "c_shared",
                                                             "optimize": optimize})
                    builds[label] = replay(Path(artifact["artifact"]))
                assert builds["O0"] == builds["O3"]
        finally:
            shutdown_suite_daemons()
    model = {"sources": {model.name: digest(model.read_bytes()) for model in MODELS},
             "premises": ["valid exclusive view", "nonwrapping addresses", "declared scan and swap interpretation",
                          "native lowering", "instrumented observation uses an independent output buffer"]}
    print(json.dumps({"alphabet": ALPHABET, "subjects": subjects, "builds": builds, "model": model,
                      "binding": digest(encoded({"subject": subjects["subjects"]["ordinary"], "model": model})),
                      "axioms": axioms, "python": platform.python_version(),
                      "lean": subprocess.check_output([str(args.lean), "--version"], text=True).strip(),
                      "tools": {name: digest(path.read_bytes()) for name, path in vars(args).items()},
                      "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes()) for path in (
                          Path(__file__), TEMPLATE, *MODELS, ROOT / "agent-test-tasks/examples/T44-in-place-sorting.md")}},
                     sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
