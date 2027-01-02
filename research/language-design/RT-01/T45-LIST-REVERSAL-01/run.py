"""Check a typed arena reversal against independent walks and ordered link writes."""

import argparse
from collections import Counter
import ctypes as c
from hashlib import sha256
from itertools import chain, permutations, product
import json
from pathlib import Path
import platform
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PROOF = HERE / "Chain.lean"
TEMPLATE = HERE / "reverse.body.json"
PACKAGE = "t45_reverse"
IDS = (1, 2, 4, 6, 8, 9)
BASE = "ends: CMutPtr<U64>, links: CMutPtr<U64>"
TRACE_END = (1 << 64) - 1
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from c_import_target import EDITION, PLAIN, VERSION, binding
from c_pointer_target import function
from mcp_e2e import apply_request, read_object, scope, server, shutdown_suite_daemons


def digest(raw):
    """Bind exact source and tool bytes in the evidence."""
    return sha256(raw).hexdigest()


def encoded(value):
    """Use a stable serialization for the ordered observations."""
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode()


def sources():
    """Add a separate monitor and create the next-only variant of the instrumented loop."""
    ordinary = json.loads(TEMPLATE.read_bytes())["canonicalBody"].strip()
    begin = "        let mut node = entry_head;"
    first = "            *c_offset(links, slot) = next;"
    last = "            node = next;"
    assert all(ordinary.count(anchor) == 1 for anchor in (begin, first, last))
    record = """            *out = node;
            *c_offset(out, 1i64) = previous;
            *c_offset(out, 2i64) = next;
            *c_offset(out, 3i64) = @NEW_PREV@;
            *c_offset(out, 4i64) = previous;
            out = c_offset(out, 5i64);
"""
    added = ordinary.replace(begin, begin + "\n        let mut out = trace;")
    monitored = added.replace(last, record.replace("@NEW_PREV@", "next") + last)
    forward_only = added.replace(first + "\n", "").replace(last, record.replace("@NEW_PREV@", "previous") + last)
    return {"ordinary": ordinary, "monitored": monitored, "forward_only": forward_only}


def author(client):
    """Inspect exact Unit bodies, publish scalar wrappers and save the unsafe-use premises."""
    workspace = client.call("create_package", {"name": PACKAGE, "language_version": EDITION})
    operations, signatures, bodies = [VERSION, PLAIN], {}, sources()
    for label, text in bodies.items():
        monitored = label != "ordinary"
        sig = "(" + BASE + (", trace: CMutPtr<U64>" if monitored else "") + ")"
        signatures[label] = sig
        forwarded = "ends, links" + (", trace" if monitored else "")
        exported = label + "_observe"
        operations.extend((function(label, sig + " -> Unit", text), *binding(label),
                           function(exported, sig + " -> I32",
                                    f"{{ unsafe {{ {PACKAGE}::{label}({forwarded}); }} 0i32 }}"),
                           *binding(exported, exported=True)))
    changed = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "reverse-chains", operations))
    base = f"llmlang://workspace/{workspace['workspace_id']}/object"
    verification = client.call("verify_workspace", scope(changed))["report"]["report"]
    assert verification["status"] == "ASSUMPTIONS_RECORDED"
    receipt = {}
    for label, text in bodies.items():
        impl = changed["identities"][label]
        stored = read_object(client, f"{base}/functions/{impl}")
        assert stored["row"]["canonical_body"] == text
        sig = stored["row"]["function_signature_hash"]
        signature = read_object(client, f"{base}/function_signatures/{sig}")["row"]
        assert signature["function_signature_content"] == signatures[label] + " -> Unit"
        primitive, = [item for item in verification["primitive_boundaries"] if item["implementation_hash"] == impl]
        assert primitive["primitive"] == "unsafe_source" and primitive["status"] == "ASSUMED"
        receipt[label] = {"implementation": impl, "signature": signature, "canonical_body": text,
                          "content": stored["content_hash"], "contract": stored["row"]["provided_contract_hash"],
                          "boundary": primitive}
    published = client.call("commit_workspace", scope(changed))
    manifest = json.loads((Path(published["package_path"]) / "manifest.json").read_bytes())
    return published, {"subjects": receipt, "manifest": manifest, "status": verification["status"]}


def walk(cells, endpoint, direction, size, allowed):
    """Stop at one past the original length, or as soon as an outside or repeated ID appears."""
    visited = []
    current = endpoint
    for _ in range(size + 1):
        if not current:
            return "end", visited
        if current not in allowed or current in visited:
            return "invalid", visited
        visited.append(current)
        current = cells[current][direction]
    return "limit", visited


def matrix(artifact):
    """Reconcile endpoints, both traversals and every inside and outside field."""
    library = c.CDLL(str(artifact))
    routines = {}
    for label in ("ordinary", "monitored", "forward_only"):
        call = getattr(library, f"llmlang_c_{label}_observe")
        argc = 2 if label == "ordinary" else 3
        call.argtypes = [c.POINTER(c.c_uint64)] * argc
        call.restype = c.c_int32
        routines[label] = call
    counts = {label: Counter() for label in routines}
    digests = {label: sha256() for label in routines}
    examples = {}
    capacity = max(IDS)
    orders = chain.from_iterable(permutations(IDS, count) for count in range(len(IDS) + 1))
    for order, payload_case in product(orders, (0, 1)):
        permitted = set(order)
        inert = {node: (100 + node, 300 + node) for node in range(1, capacity + 1)}
        predecessors = (0, *order)[:-1]
        successors = (*order, 0)[1:]
        entry = inert | {node: (prior, later) for prior, node, later in
                         zip(predecessors, order, successors, strict=True)}
        endpoints = (order[0], order[-1]) if order else (0, 0)
        payload_values = (-(1 << 63), 13, (1 << 63) - 1)
        payload = tuple(-31 if not payload_case else payload_values[index % 3] for index in range(capacity))
        owned_payload = (c.c_int64 * capacity)(*payload)
        for label, advance in routines.items():
            begin, end = (c.c_uint64 * 2)(*endpoints), endpoints[::-1]
            flat = tuple(value for node in range(1, capacity + 1) for value in entry[node])
            arena = (c.c_uint64 * (2 * capacity + 2))(23, *flat, 31)
            links = c.cast(c.byref(arena, 8), c.POINTER(c.c_uint64))
            monitored = label != "ordinary"
            monitor = (c.c_uint64 * (5 * len(order) + 1))(*([TRACE_END] * (5 * len(order) + 1)))
            step = (monitor,) if monitored else ()
            assert advance(begin, links, *step) == 0
            assert tuple(begin) == end and (arena[0], arena[-1]) == (23, 31)
            after = {node: (arena[2 * node - 1], arena[2 * node]) for node in entry}
            changes = {}
            predicted = []
            for node in order:
                prev, next_ = entry[node]
                new_pair = (prev if label == "forward_only" else next_, prev)
                predicted.append((node, prev, next_, *new_pair))
                changes[node] = new_pair
            assert after == entry | changes and tuple(owned_payload) == payload
            assert all(after[node] == inert[node] for node in inert.keys() - permitted)
            observed = [tuple(monitor[i:i + 5]) for i in range(0, 5 * len(order), 5)] if monitored else []
            assert monitor[-1] == TRACE_END and (not monitored or observed == predicted)
            forward = walk(after, begin[0], 1, len(order), permitted)
            back = walk(after, begin[1], 0, len(order), permitted)
            assert forward == ("end", list(reversed(order)))
            fails = back != ("end", list(order))
            assert fails == (label == "forward_only" and len(order) > 1)
            if label != "forward_only":
                assert advance(begin, links, *step) == 0
                assert tuple(begin) == endpoints and tuple(arena) == (23, *flat, 31)
            result = [order, payload_case, end, forward, back, observed]
            digests[label].update(encoded(result) + b"\n")
            counts[label].update(cases=1, visited=len(observed), bad_backward_walks=int(fails),
                                 forward_walks=1, double_restores=int(label != "forward_only"))
            if order in ((), (8, 2, 9)) and payload_case == 0:
                examples.setdefault(label, []).append(result)
    return {"counts": counts, "examples": examples, "digests": {name: d.hexdigest() for name, d in digests.items()}}


def main():
    """Replay Lean proofs and compare all native cases across two optimization settings."""
    parser = argparse.ArgumentParser(description=__doc__)
    for option in ("server", "lean"):
        parser.add_argument(option, type=lambda name: Path(name).resolve(strict=True))
    args = parser.parse_args()
    report = subprocess.check_output([str(args.lean), "-DwarningAsError=true", str(PROOF)], text=True, timeout=40)
    assert len(report.splitlines()) == 10
    allowed = {"propext", "Classical.choice", "Quot.sound"}
    assert all(set(row.partition("[")[2].rstrip("]").split(", ")) <= allowed
               for row in report.splitlines() if "[" in row)
    with TemporaryDirectory(prefix="llmlang-t45-") as folder:
        try:
            with server(args.server, Path(folder) / "catalog") as client:
                published, exact = author(client)
                builds = {}
                for level, optimize in (("O0", False), ("O3", True)):
                    build = client.call("build_package", {"snapshot_id": published["snapshot_id"],
                                                          "target": "linux-x86_64", "artifact_kind": "c_shared",
                                                          "optimize": optimize})
                    builds[level] = matrix(Path(build["artifact"]))
                assert builds["O0"] == builds["O3"]
        finally:
            shutdown_suite_daemons()
    model = {"proof": digest(PROOF.read_bytes()), "premises": ["finite no-duplicate chain", "valid disjoint pointer spans",
              "flat ID-to-slot interpretation", "exclusive access", "unsafe source and compiler lowering"]}
    print(json.dumps({"source": exact, "model": model, "axioms": report.splitlines(), "builds": builds, "arena_ids": IDS,
                      "binding": digest(encoded({"subject": exact["subjects"]["ordinary"], "model": model})),
                      "tools": {name: digest(tool.read_bytes()) for name, tool in vars(args).items()},
                      "python": platform.python_version(),
                      "lean": subprocess.check_output([str(args.lean), "--version"], text=True).strip(),
                      "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes()) for path in (
                          Path(__file__), PROOF, TEMPLATE,
                          ROOT / "agent-test-tasks/examples/T45-linked-list-reversal.md")}}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
