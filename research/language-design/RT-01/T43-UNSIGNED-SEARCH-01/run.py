"""Check unsigned binary search, exact typed source and a native interval monitor."""

import argparse
from collections import Counter
import ctypes as c
from hashlib import sha256
from itertools import combinations_with_replacement
import json
from os import environ
from pathlib import Path
import platform
import re
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
P02 = ROOT / "research/formal-verification/RT-07/DAFNY-P02-NATIVE-SEARCH-01/Search.lean"
PROOF = HERE / "Unsigned.lean"
TEMPLATE = HERE / "search.body.json"
PACKAGE = "t43_search"
NORMAL_SIG = "(values: CConstPtr<I64>, n: U64, key: I64)"
TRACE_SIG = "(values: CConstPtr<I64>, n: U64, key: I64, trace: CMutPtr<U64>)"
MISSING = (1 << 64) - 1
ALPHABET = (-(1 << 63), -13, -7, -1, 0, 1, 7, 13, (1 << 63) - 1)
KEYS = tuple(sorted(set(ALPHABET) | {ALPHABET[0] + 1, -8, -2, 2, 8, ALPHABET[-1] - 1}))
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from c_import_target import EDITION, PLAIN, VERSION, binding
from c_pointer_target import function
from mcp_e2e import apply_request, read_object, scope, server, shutdown_suite_daemons


def digest(raw):
    """Identify an exact subject, proof artifact or observation stream."""
    return sha256(raw).hexdigest()


def encoded(value):
    """Encode observations in deterministic value order."""
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode()


def check_lean(lean, folder):
    """Replay both the reused search theorem and the unsigned trace proof."""
    folder.mkdir()
    for source in (P02, PROOF):
        shutil.copyfile(source, folder / source.name)
    environment = dict(environ, LEAN_PATH=str(folder))
    commands = (["-o", "Search.olean", P02.name], [PROOF.name])
    results = [subprocess.check_output([str(lean), "-DwarningAsError=true", *command],
                                       cwd=folder, env=environment, text=True, timeout=60).splitlines()
               for command in commands]
    assert [len(group) for group in results] == [4, 7]
    allowed = {"propext", "Classical.choice", "Quot.sound"}
    assert all(set(line.partition("[")[2].rstrip("]").split(", ")) <= allowed
               for group in results for line in group if "[" in line)
    return results


def sources():
    """Create a trace-only extension and an explicitly stalled native control."""
    body = json.loads(TEMPLATE.read_bytes())["canonicalBody"].strip().replace("@PACKAGE@", PACKAGE)
    start = "    while lo < hi"
    read = "        let value"
    instrumented = body.replace(start, "    let mut out = trace;\n" + start, 1).replace(read, """        unsafe {
            *out = lo;
            *c_offset(out, 1i64) = hi;
            *c_offset(out, 2i64) = middle;
            out = c_offset(out, 3i64);
        }
""" + read, 1)
    update = "lo = middle + 1u64;"
    assert body.count(update) == 1 and instrumented != body
    return {"search": (NORMAL_SIG, body), "traced": (TRACE_SIG, instrumented),
            "stalled": (NORMAL_SIG, body.replace(update, "lo = middle;", 1))}


def publish(client, authored):
    """Inspect all stored bodies and retain the native enum behind a scalar export."""
    work = client.call("create_package", {"name": PACKAGE, "language_version": EDITION})
    tag = f"constant::{PACKAGE}::Outcome"
    actions = [VERSION, PLAIN,
               {"op": "put_enum", "id": "outcome", "name": f"{PACKAGE}.Outcome", "copy_policy": "copyable",
                "variants": [{"name": "Found", "payload": ["U64"]}, {"name": "Missing", "payload": []}]}]
    for name, (signature, body) in authored.items():
        actions.extend((function(name, signature + f" -> Enum<{PACKAGE}.Outcome>", body), *binding(name)))
        supplied = "values, n, key, trace" if name == "traced" else "values, n, key"
        observed = (f"{{ match unsafe {{ {PACKAGE}::{name}({supplied}) }} {{ "
                    f"{tag}::Found(index) => index, {tag}::Missing => {MISSING}u64 }} }}")
        actions.extend((function(name + "_observe", signature + " -> U64", observed),
                        *binding(name + "_observe", exported=True)))
    edited = client.call("apply_change_set", apply_request(work["workspace_id"], 0, "unsigned-search", actions))
    iri = f"llmlang://workspace/{work['workspace_id']}/object"
    check = client.call("verify_workspace", scope(edited))["report"]["report"]
    assert check["status"] == "ASSUMPTIONS_RECORDED"
    subjects = {}
    for name, (declared, text) in authored.items():
        identity = edited["identities"][name]
        stored = read_object(client, f"{iri}/functions/{identity}")
        body = stored["row"]["canonical_body"]
        expected = text.replace(tag, "Constant_" + edited["identities"]["outcome"])
        assert re.sub(r"\s+", "", body) == re.sub(r"\s+", "", expected), body
        sig_hash = stored["row"]["function_signature_hash"]
        typed = read_object(client, f"{iri}/function_signatures/{sig_hash}")["row"]
        parameters, result = typed["function_signature_content"].split(" -> ")
        assert parameters == declared and json.loads(result) == {"constant_hash": edited["identities"]["outcome"]}
        primitive, = [one for one in check["primitive_boundaries"] if one["implementation_hash"] == identity]
        assert primitive["primitive"] == "unsafe_source" and primitive["status"] == "ASSUMED"
        subjects[name] = {"implementation": identity, "typed": typed, "contract": stored["row"]["provided_contract_hash"],
                          "canonical_body": body, "canonical_content": stored["content_hash"], "premise": primitive}
    snapshot = client.call("commit_workspace", scope(edited))
    manifest = json.loads((Path(snapshot["package_path"]) / "manifest.json").read_bytes())
    return snapshot, {"verification": check["status"], "functions": subjects, "manifest": manifest}


def observation(library, name):
    """Load the native loop and represent Missing with a disjoint ABI sentinel."""
    call = getattr(library, f"llmlang_c_{name}_observe")
    call.restype = c.c_uint64
    call.argtypes = [c.POINTER(c.c_int64), c.c_uint64, c.c_int64]
    if name == "traced":
        call.argtypes.append(c.POINTER(c.c_uint64))
    return call


def validate_trace(entries, values, key):
    """Check observed interval and midpoint transitions against a linear membership oracle."""
    matches = {index for index, value in enumerate(values) if value == key}
    low, high = 0, len(values)
    for ordinal, (incoming, upper, middle) in enumerate(entries, 1):
        assert (incoming, upper) == (low, high)
        assert low <= middle < high and middle == (low + high) // 2
        assert matches <= set(range(low, high))
        if values[middle] == key:
            assert middle in matches and ordinal == len(entries)
            return middle
        next_interval = (middle + 1, high) if values[middle] < key else (low, middle)
        assert next_interval[1] - next_interval[0] < high - low
        low, high = next_interval
    assert low == high and not matches
    return MISSING


def trials(artifact):
    """Use both native routes over every sorted input in the finite test matrix."""
    library = c.CDLL(str(artifact))
    search = observation(library, "search")
    trace_search = observation(library, "traced")
    assert search(None, 0, 0) == MISSING
    assert trace_search(None, 0, 0, None) == MISSING
    counts, ordered, exemplars = Counter(), sha256(), []
    for length in range(6):
        for values in combinations_with_replacement(ALPHABET, length):
            data = (c.c_int64 * (length + 2))(19, *values, -19)
            pointer = c.cast(c.byref(data, 8), c.POINTER(c.c_int64))
            for key in KEYS:
                trace = (c.c_uint64 * (3 * length + 2))(*([MISSING] * (3 * length + 2)))
                result = search(pointer, length, key)
                monitored = trace_search(pointer, length, key, trace)
                raw = list(trace)
                n = raw.index(MISSING)
                assert n % 3 == 0 and raw[n:] == [MISSING] * (len(raw) - n)
                entries = list(zip(raw[:n:3], raw[1:n:3], raw[2:n:3], strict=True))
                expected = validate_trace(entries, values, key)
                assert result == monitored == expected and tuple(data) == (19, *values, -19)
                assert result == MISSING or (entries and result == entries[-1][2])
                counts["cases"] += 1
                counts["probes"] += len(entries)
                counts["hits"] += result != MISSING
                counts["misses"] += result == MISSING
                counts["duplicate_hits"] += result != MISSING and values.count(key) > 1
                record = (values, key, result, entries)
                ordered.update(encoded(record) + b"\n")
                if (values, key) in (((), 0), ((7, 7, 7), 7), ((7, 7, 7), -7), ((ALPHABET[0], ALPHABET[-1]), ALPHABET[0])):
                    exemplars.append(record)
    try:
        subprocess.run([sys.executable, "-B", str(Path(__file__).resolve()), "--stall", str(artifact)],
                       check=True, capture_output=True, timeout=1.5)
    except subprocess.TimeoutExpired as error:
        assert error.stdout == b"entering native loop\n"
        stall = {"deadline_s": 1.5, "native": "deadline expired", "verified_repeated_interval": [0, 1]}
    else:
        raise AssertionError("native stalled control returned")
    return {"counts": counts, "examples": exemplars, "observations_sha256": ordered.hexdigest(), "stall": stall}


def main():
    """Check the arithmetic and trace model, exact native subjects and the separately instrumented route."""
    parser = argparse.ArgumentParser(description=__doc__)
    for tool in ("server", "lean"):
        parser.add_argument(tool, type=lambda value: Path(value).resolve(strict=True))
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-t43-") as temporary:
        folder = Path(temporary)
        axioms = check_lean(args.lean, folder / "proof")
        try:
            with server(args.server, folder / "catalog") as client:
                snapshot, subjects = publish(client, sources())
                builds = {}
                for optimize, level in ((False, "O0"), (True, "O3")):
                    build = client.call("build_package", {"snapshot_id": snapshot["snapshot_id"],
                                                          "target": "linux-x86_64", "artifact_kind": "c_shared",
                                                          "optimize": optimize})
                    builds[level] = trials(Path(build["artifact"]))
                assert builds["O0"] == builds["O3"]
        finally:
            shutdown_suite_daemons()
    interpretation = {"reused_model": digest(P02.read_bytes()), "unsigned_model": digest(PROOF.read_bytes()),
                      "premises": ["stable sorted I64 input", "valid contiguous 8-byte address span",
                                   "source-to-Lean interpretation", "native lowering"],
                      "proof_scope": ["unsigned bounds", "strict decrease", "retained matches", "bounded trace", "frame"]}
    print(json.dumps({"alphabet": ALPHABET, "keys": KEYS, "subjects": subjects, "axioms": axioms, "builds": builds,
                      "binding": digest(encoded({"subject": subjects["functions"]["search"], **interpretation})),
                      "interpretation": interpretation, "python": platform.python_version(),
                      "lean": subprocess.check_output([str(args.lean), "--version"], text=True).strip(),
                      "tools": {name: digest(path.read_bytes()) for name, path in vars(args).items()},
                      "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes()) for path in (
                          Path(__file__), TEMPLATE, PROOF, P02, ROOT / "agent-test-tasks/examples/T43-binary-search.md")}},
                     sort_keys=True, indent=2))


if __name__ == "__main__":
    if sys.argv[1:2] == ["--stall"]:
        call = observation(c.CDLL(sys.argv[2]), "stalled")
        print("entering native loop", flush=True)
        call((c.c_int64 * 1)(1), 1, 2)
    else:
        main()
