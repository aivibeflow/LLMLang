"""Check exact native summaries and complete sequential versus chunked event traces."""

import argparse
from collections import Counter
import ctypes as c
from functools import cache
from hashlib import sha256
from itertools import accumulate, product
import json
from pathlib import Path
import platform
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PACKAGE = "t48_chunks"
U32 = (1 << 32) - 1
SENTINEL = -71
COMMAND = "commands: CConstPtr<I64>"
OUT = "out: CMutPtr<I64>"
SIGNATURES = {
    "summarize": f"({COMMAND}, start: U64, stop: U64, credits: CMutPtr<U64>, debits: CMutPtr<U64>, minimum: CMutPtr<U64>, maximum: CMutPtr<U64>) -> I32",
    "emit": f"({OUT}, index: U64, kind: I64, balance: I64) -> I32",
    "process": f"({COMMAND}, start: U64, stop: U64, opening: I64, cap: I64, {OUT}) -> I64",
    "chunked": f"({COMMAND}, lengths: CConstPtr<U64>, groups: U64, opening: I64, cap: I64, {OUT}) -> I64",
    "merge": ("(left_credits: U64, left_debits: U64, left_low: U64, left_high: U64, "
              "right_credits: U64, right_debits: U64, right_low: U64, right_high: U64, out: CMutPtr<U64>) -> I32"),
}
DIRECT = {"summarize": set(), "emit": set(), "process": {"emit"}, "merge": set(),
          "chunked": {"summarize", "process", "emit"}}
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from c_import_target import EDITION, PLAIN, VERSION, binding
from c_pointer_target import function
from mcp_e2e import apply_request, read_object, scope, server, shutdown_suite_daemons


def digest(raw):
    """Pin exact templates, proof sources and ordered observation streams."""
    return sha256(raw).hexdigest()


def encoded(value):
    """Serialize a row with a stable representation of values."""
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode()


def authored(variant):
    """Change a single certificate or the position of successful trace records."""
    bodies = {name: json.loads((HERE / f"{name}.body.json").read_bytes())["canonicalBody"].strip() for name in SIGNATURES}
    source = bodies["chunked"]
    if variant == "net_only":
        location = "let safe = deficit <= balance as U64 && surplus <= (cap - balance) as U64;"
        assert source.count(location) == 1
        bodies["chunked"] = source.replace(location, """let safe = if credited >= debited {
                credited - debited <= (cap - balance) as U64
            } else { debited - credited <= balance as U64 };""")
    elif variant == "reordered":
        location = "    balance\n}"
        assert source.count(location) == 1
        bodies["chunked"] = source.replace(location, """    let mut first = 0u64;
    let mut last = index;
    unsafe {
        while first + 1u64 < last {
            last -= 1u64;
            let a = (first * 3u64) as I64;
            let b = (last * 3u64) as I64;
            let mut field = 0i64;
            while field < 3i64 {
                let saved = *c_offset(out, a + field);
                *c_offset(out, a + field) = *c_offset(out, b + field);
                *c_offset(out, b + field) = saved;
                field += 1i64;
            }
            first += 1u64;
        }
    }
    balance
}""")
    return bodies


def publish(client, variant):
    """Inspect exact bodies, typed signatures, direct call edges and source disposition."""
    operations = [VERSION, PLAIN]
    bodies = authored(variant)
    for name, text in bodies.items():
        operations.extend((function(name, SIGNATURES[name], text), *binding(name, exported=name != "emit")))
    created = client.call("create_package", {"name": PACKAGE, "language_version": EDITION})
    edited = client.call("apply_change_set", apply_request(created["workspace_id"], 0, variant, operations))
    workspace = f"llmlang://workspace/{edited['workspace_id']}/object"
    check = client.call("verify_workspace", scope(edited))["report"]["report"]
    assert check["status"] == "ASSUMPTIONS_RECORDED"
    functions = {}
    for name, code in bodies.items():
        identity = edited["identities"][name]
        row = read_object(client, f"{workspace}/functions/{identity}")
        assert row["row"]["canonical_body"] == code
        sig = row["row"]["function_signature_hash"]
        typed = read_object(client, f"{workspace}/function_signatures/{sig}")["row"]
        assert typed["function_signature_content"] == SIGNATURES[name]
        callee = sorted({edge["uri"].rsplit("/", 1)[-1] for edge in row["outgoing"] if edge["relation"] == "Callee"})
        assert callee == sorted(edited["identities"][label] for label in DIRECT[name])
        functions[name] = {"body": code, "impl": identity, "typed": typed, "callees": callee,
                           "contract": row["row"]["provided_contract_hash"],
                           "primitive": [item for item in check["primitive_boundaries"]
                                         if item["implementation_hash"] == identity]}
    package = client.call("commit_workspace", scope(edited))
    return package, {"status": check["status"], "subjects": functions,
                     "manifest": json.loads((Path(package["package_path"]) / "manifest.json").read_bytes())}


@cache
def summary(commands):
    """Use unbounded integer prefix sums for both extrema and the exact net."""
    prefix = tuple(accumulate(commands, initial=0))
    return (sum(max(0, delta) for delta in commands), sum(-min(0, delta) for delta in commands),
            -min(prefix), max(prefix))


def combined(call, a, b):
    """Read the wide native encoded summary composition result."""
    output = (c.c_uint64 * 4)()
    assert call(*a, *b, output) == 0
    return tuple(output)


def partitioned(commands):
    """Enumerate nonempty chunk boundaries and inject empty chunks at every position."""
    seen = set()
    for cuts in product((False, True), repeat=max(0, len(commands) - 1)):
        boundaries = [0] + [i for i, yes in enumerate(cuts, 1) if yes] + [len(commands)]
        chunks = tuple(commands[a:b] for a, b in zip(boundaries, boundaries[1:]))
        if not commands:
            seen.add(())
        seen.add(chunks)
        for where in range(len(chunks) + 1):
            seen.add((*chunks[:where], (), *chunks[where:]))
    return sorted(seen)


def oracle(balance, cap, chunks, variant):
    """Independently interpret every command with unbounded arithmetic and an ordered trace."""
    events = []
    cursor = 0
    for commands in chunks:
        total = balance + sum(commands)
        bypass = variant == "net_only" and 0 <= total <= cap
        for amount in commands:
            candidate = balance + amount
            if not bypass and not 0 <= candidate <= cap:
                events.append((1 if candidate < 0 else 2, cursor, balance))
                return balance, events
            events.append((0, cursor, candidate))
            cursor += 1
            balance = candidate
    if variant == "reordered":
        events.reverse()
    return balance, events


def observed(call, args, capacity):
    """Read public records and check the untouched suffix of the native event buffer."""
    trace = (c.c_int64 * (3 * capacity + 2))(*([SENTINEL] * (3 * capacity + 2)))
    pointer = c.cast(c.byref(trace, 8), c.POINTER(c.c_int64))
    balance = call(*args, pointer)
    rows = []
    for ordinal in range(capacity):
        start = 1 + 3 * ordinal
        kind, index, after = trace[start:start + 3]
        if kind == SENTINEL:
            break
        assert kind in (0, 1, 2)
        rows.append((kind, index, after))
    assert trace[0] == SENTINEL and list(trace[1 + 3 * len(rows):]) == [SENTINEL] * (len(trace) - 1 - 3 * len(rows))
    return balance, rows


def boundaries(merge):
    """Exercise an exact U64 magnitude above I64, without materializing billions of commands."""
    count = (1 << 31) + 2
    chunk1 = ((count - 2) * U32, 0, 0, (count - 2) * U32)
    chunk2 = (2 * U32, 0, 0, 2 * U32)
    credit = combined(merge, chunk1, chunk2)
    assert credit == (count * U32, 0, 0, count * U32)
    withdraw = combined(merge, (0, chunk1[0], chunk1[0], 0), (0, chunk2[0], chunk2[0], 0))
    assert withdraw == (0, count * U32, count * U32, 0)
    neutral = combined(merge, (U32, U32, 0, U32), (0, chunk1[0], chunk1[0], 0))
    assert neutral == (U32, U32 + chunk1[0], chunk1[0], U32)
    assert (1 << 63) - 1 < credit[-1] < 1 << 64
    return {"repetitions": count, "amount": U32, "positive": credit, "negative": withdraw,
            "mixed": neutral, "cap5_first_rejection_after_zero": [2, 1, 0]}


def matrix(artifact, variant):
    """Check each native chunk summary before comparing both processors on complete traces."""
    library = c.CDLL(str(artifact))
    sequential, chunked = library.llmlang_c_process, library.llmlang_c_chunked
    summarize, merge = library.llmlang_c_summarize, library.llmlang_c_merge
    values, ns = c.POINTER(c.c_int64), c.POINTER(c.c_uint64)
    sequential.argtypes = [values, c.c_uint64, c.c_uint64, c.c_int64, c.c_int64, values]
    chunked.argtypes = [values, ns, c.c_uint64, c.c_int64, c.c_int64, values]
    summarize.argtypes = [values, c.c_uint64, c.c_uint64, ns, ns, ns, ns]
    merge.argtypes = [c.c_uint64] * 8 + [ns]
    sequential.restype = chunked.restype = c.c_int64
    summarize.restype = merge.restype = c.c_int32
    inputs = [commands for length in range(5) for commands in product((-2, -1, 0, 1, 2), repeat=length)]
    inputs.extend(((-3, 5), (U32, -U32), (-U32, U32, 0), (0, U32, U32, U32), (-U32, 0, -U32)))
    counts, stream, examples = Counter(), sha256(), {}
    for commands in inputs:
        data = (c.c_int64 * len(commands))(*commands)
        cases = tuple(partitioned(commands))
        caps = (0, 1, 2, 3, 5) if max(map(abs, commands), default=0) <= 5 else (0, 5, U32)
        for chunks in cases:
            cursor = 0
            stitched = (0, 0, 0, 0)
            for part in chunks:
                stop = cursor + len(part)
                words = [c.c_uint64() for _ in range(4)]
                assert summarize(data, cursor, stop, *(c.byref(value) for value in words)) == 0
                measured = tuple(value.value for value in words)
                assert measured == summary(part)
                stitched = combined(merge, stitched, measured)
                assert stitched == summary(commands[:stop])
                counts["summaries"] += 1
                cursor = stop
            assert stitched == summary(commands) and cursor == len(commands)
            counts["partitions"] += 1
            lengths = tuple(map(len, chunks))
            groups = (c.c_uint64 * len(lengths))(*lengths)
            for cap in caps:
                openings = range(cap + 1) if cap <= 5 else (0, 5, U32)
                for balance in openings:
                    expected = oracle(balance, cap, (commands,), "reference")
                    exact = observed(sequential, (data, 0, len(commands), balance, cap), len(commands))
                    result = observed(chunked, (data, groups, len(chunks), balance, cap), len(commands))
                    assert exact == expected and result == oracle(balance, cap, chunks, variant)
                    assert tuple(data) == commands and tuple(groups) == lengths
                    changed = exact != result
                    counts.update(cases=1, changed=int(changed),
                                  same_balance_bad_trace=int(changed and exact[0] == result[0]),
                                  reference_rejections=int(bool(exact[1]) and exact[1][-1][0] != 0))
                    record = (balance, cap, chunks, exact, result)
                    stream.update(encoded(record) + b"\n")
                    if changed:
                        examples.setdefault("changed", record)
                    if (balance, cap, chunks) in ((4, 5, ((2, -2),)), (3, 5, ((), (-3,), (5,)))):
                        examples[str((balance, cap))] = record
    return {"counts": counts, "stream": stream.hexdigest(), "examples": examples, "symbolic": boundaries(merge)}


def main():
    """Check the equivalence theorem and measure the independently compiled native routes."""
    p = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "lean"):
        p.add_argument(name, type=lambda item: Path(item).resolve(strict=True))
    args = p.parse_args()
    proof = HERE / "Chunks.lean"
    axioms = subprocess.check_output([str(args.lean), "-DwarningAsError=true", str(proof)],
                                     timeout=45, text=True).splitlines()
    allowed = {"propext", "Classical.choice", "Quot.sound"}
    assert len(axioms) == 12 and all(set(row.partition("[")[2].rstrip("]").split(", ")) <= allowed
                                     for row in axioms if "[" in row)
    runs = {}
    with TemporaryDirectory(prefix="llmlang-t48-") as folder:
        for variant in ("reference", "net_only", "reordered"):
            try:
                with server(args.server, Path(folder) / variant) as client:
                    candidate, objects = publish(client, variant)
                    builds = {}
                    for level, optimize in (("O0", False), ("O3", True)):
                        output = client.call("build_package", {"snapshot_id": candidate["snapshot_id"],
                                                               "target": "linux-x86_64",
                                                               "artifact_kind": "c_shared", "optimize": optimize})
                        builds[level] = matrix(Path(output["artifact"]), variant)
                    assert builds["O0"] == builds["O3"]
                    runs[variant] = {"subjects": objects, "builds": builds,
                                     "binding": digest(encoded({"subjects": objects, "model": digest(proof.read_bytes())}))}
            finally:
                shutdown_suite_daemons()
    assert len({item["binding"] for item in runs.values()}) == len(runs)
    print(json.dumps({"axioms": axioms, "variants": runs, "python": platform.python_version(),
                      "lean": subprocess.check_output([str(args.lean), "--version"], text=True).strip(),
                      "tools": {name: digest(path.read_bytes()) for name, path in vars(args).items()},
                      "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes()) for path in (
                          Path(__file__), proof, *(HERE / (name + ".body.json") for name in SIGNATURES),
                          ROOT / "agent-test-tasks/examples/T48-equivalent-implementations.md")}},
                     sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
