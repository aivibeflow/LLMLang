"""Qualify the public T07 state transitions with a real native LLMLang provider and independent oracle."""

import argparse
from collections import Counter, deque
import gzip
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import subprocess
from tempfile import TemporaryDirectory
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from mcp_e2e import apply_request, local, read_object, scope, server, shutdown_suite_daemons
from state_mutation_target import binary, bind, field, function

PIN = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
ASSIGNMENT = ROOT / "agent-test-tasks/examples/T07-stock-ledger.md"
TEMPLATE = HERE / "drive.rs"
NAMES = ("available", "held", "sold", "total")
TRANSFERS = ((0, 1), (1, 0), (1, 2))
OPERATIONS = ("hold", "release", "sell")
VARIANTS = ("reference", "shortage_debits", "sale_restock")
EXPECTED_MISMATCHES = {"reference": 0, "shortage_debits": 26565, "sale_restock": 8855}


def digest(content):
    """Identify an exact source or result stream."""
    return sha256(content).hexdigest()


def next_state(values, operation, count):
    """Independently specify one token transfer or complete rollback on insufficiency."""
    origin, destination = TRANSFERS[operation]
    if values[origin] < count:
        return (1, *values)
    changed = list(values)
    changed[origin] -= count
    changed[destination] += count
    return (0, *changed)


def reachable(total):
    """Enumerate states by valid command prefixes from the public initial condition."""
    initial = (total, 0, 0, total)
    pending = deque([initial])
    seen = {initial}
    while pending:
        current = pending.popleft()
        for operation in range(3):
            for count in range(1, 21):
                _, *after = next_state(current, operation, count)
                state = tuple(after)
                if state not in seen:
                    seen.add(state)
                    pending.append(state)
    return seen


def body(operation, variant):
    """Author one exact typed native receiver update and its selected diagnostic fault."""
    left, right = (NAMES[index] for index in TRANSFERS[operation])
    if operation == 2 and variant == "sale_restock":
        right = "available"
    shortage = f"self.{left} = self.{left} - q; " if operation == 0 and variant == "shortage_debits" else ""
    return (f"{{ if self.{left} < q {{ {shortage}return 1i64; }} "
            f"self.{left} = self.{left} - q; self.{right} = self.{right} + q; 0i64 }}")


def invariant(fields):
    """Declare domain and conservation checks on the public state shape."""
    a, h, s, t = [field(name) for name in NAMES]
    quantity = {"op": "int", "value": 0}
    summed = binary("add", binary("add", a, h), s)
    nonnegative = binary("and", binary("ge", a, quantity), binary("and", binary("ge", h, quantity), binary("ge", s, quantity)))
    return {"op": "put_state_contract", "id": "stock_rules", "kind": "structure",
            "state_signature": {"roles": [{"name": "self", "shape": {"fields": [
                {"path": [entry["name"]], "type": entry["type"]} for entry in fields]}}]},
            "rules": [{"kind": "invariant", "check_boundary": "operation_exit",
                       "predicate": binary("and", nonnegative, binary("eq", summed, t))}]}


def author(client, variant, contracted):
    """Submit the T07 bodies and optionally attach their common structure invariant."""
    package = "t07_" + variant + ("_contracted" if contracted else "")
    record = f"{package}.Stock"
    owned = f"Structure<{record}>"
    receiver = json.dumps({"borrow": "exclusive", "type": owned}, separators=(",", ":"))
    workspace = client.call("create_package", {"name": package, "language_version": "2.5.8.1.1"})
    fields = [{"name": name, "type": "I64"} for name in NAMES]
    declaration = {"op": "put_structure", "id": "stock", "name": record, "parents": [],
                   "fields": fields, "copy_policy": "forbidden"}
    if contracted:
        declaration["contract_hash"] = local("stock_rules")
    construction = (f"{{ record::{package}::Stock {{ available: a, held: h, sold: s, total: t }} }}" if not contracted else
                    f"{{ record::{package}::Stock {{ available: 3i64, held: 0i64, sold: 0i64, total: 3i64 }} }}")
    signature = f"() -> {owned}" if contracted else f"(a: I64, h: I64, s: I64, t: I64) -> {owned}"
    operations = [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        *([invariant(fields)] if contracted else []), declaration,
        {"op": "bind_structure", "name": record, "structure": local("stock"), "expected_structure": None},
        function("construct", signature, construction), *bind("construct"),
    ]
    for index, operation in enumerate(OPERATIONS):
        operations.extend((function(operation, f"(self: {receiver}, q: I64) -> I64", body(index, variant)), *bind(operation)))
    edit = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "stock", operations))
    for index, operation in enumerate(OPERATIONS):
        uri = f"llmlang://workspace/{edit['workspace_id']}/object/functions/{edit['identities'][operation]}"
        assert read_object(client, uri)["row"]["canonical_body"] == body(index, variant)
    return edit


def native(client, published, variant, optimize, scratch, rustc):
    """Compile and run an independent Rust caller of the native Toolchain package."""
    artifact = client.call("build_package", {"snapshot_id": published["snapshot_id"], "target": "linux-x86_64",
                                              "optimize": optimize})
    template = TEMPLATE.read_text()
    for name in ("construct", *OPERATIONS):
        template = template.replace(f"@{name}@", artifact["exports"][f"t07_{variant}.{name}"])
    code = scratch / f"{variant}-{optimize}.rs"
    program = code.with_suffix("")
    code.write_text(template)
    subprocess.run([rustc, "--edition=2021", code, "--extern", f"llmlang_native={artifact['artifact']}", "-o", program],
                   check=True, timeout=50)
    result = subprocess.run([program, variant], capture_output=True, check=True, timeout=35)
    assert not result.stderr
    return result.stdout


def audit(data, reached):
    """Check an ordered exhaustive output stream against the independent reachability and transition oracles."""
    lines = data.decode("ascii").splitlines()
    expected = ((state, operation, count) for state in reached for operation in range(3) for count in range(1, 21))
    frequencies = Counter()
    mismatches = 0
    witness = None
    for line, (state, operation, count) in zip(lines, expected, strict=True):
        total, available, held, sold, action, quantity, *observed = map(int, line.split(","))
        assert (available, held, sold, total, action, quantity) == (*state, operation, count)
        wanted = next_state(state, operation, count)
        frequencies[f"{OPERATIONS[operation]}:{'ok' if wanted[0] == 0 else 'shortage'}"] += 1
        if tuple(observed) != wanted:
            mismatches += 1
            if witness is None:
                witness = {"before": state, "operation": OPERATIONS[operation], "quantity": count,
                           "expected": wanted, "observed": observed}
    return {"sha256": digest(data), "cases": len(lines), "expected_kinds": dict(frequencies),
            "mismatches": mismatches, "first_mismatch": witness}


def main():
    """Preserve public finite controls and the exact production verification boundary."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda path: Path(path).resolve(strict=True))
    parser.add_argument("--generated", type=Path)
    args = parser.parse_args()
    if args.generated is not None:
        args.generated.mkdir()
    rustc = os.environ.get("RUSTC", "rustc")
    states = [state for total in range(21) for state in sorted(reachable(total))]
    assert len(states) == 1771
    runs = {}
    with TemporaryDirectory(prefix="llmlang-t07-") as folder:
        scratch = Path(folder)
        try:
            with server(args.server, scratch / "server") as client:
                for variant in VARIANTS:
                    edit = author(client, variant, False)
                    report = client.call("verify_workspace", scope(edit))["report"]["report"]
                    assert report["status"] == "NO_OBLIGATIONS"
                    published = client.call("commit_workspace", scope(edit))
                    streams = [native(client, published, variant, optimize, scratch, rustc) for optimize in (False, True)]
                    assert streams[0] == streams[1]
                    observations = {str(level): audit(raw, states) for level, raw in zip((False, True), streams, strict=True)}
                    assert observations["False"]["cases"] == 106260
                    assert observations["False"]["mismatches"] == EXPECTED_MISMATCHES[variant]
                    if args.generated is not None:
                        (args.generated / f"{variant}.csv.gz").write_bytes(gzip.compress(streams[0], mtime=0))
                    runs[variant] = {"ids": edit["identities"], "verifier": report["status"], "native": observations}
                contracted = author(client, "reference", True)
                checked = client.call("verify_workspace", scope(contracted))
                proof = checked["report"]["report"]
                assert proof["status"] == "UNSUPPORTED"
                refused = client.call("commit_workspace", scope(contracted), succeeds=False)
                assert refused["code"] == "VerificationFailed"
                failures = [row["kind"] for row in checked["failures"]]
                assert failures == ["unsupported-state-contract"] * len(OPERATIONS)
                runs["contracted"] = {"identities": contracted["identities"], "verifier": proof["status"],
                                      "failures": failures, "publication": refused["code"]}
        finally:
            shutdown_suite_daemons()
    print(json.dumps({"server_revision": PIN, "server_sha256": digest(args.server.read_bytes()),
                      "python": platform.python_version(), "rustc": subprocess.check_output([rustc, "--version"], text=True).strip(),
                      "states": len(states), "runs": runs,
                      "sources_sha256": {str(p.relative_to(ROOT)): digest(p.read_bytes()) for p in (Path(__file__), TEMPLATE, ASSIGNMENT)},
                      }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
