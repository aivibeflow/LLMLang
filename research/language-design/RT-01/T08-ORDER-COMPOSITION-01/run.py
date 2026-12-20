"""Check public order lifecycle transitions using compiled stock and pricing providers."""

import argparse
from collections import Counter, deque
import gzip
from hashlib import sha256
from itertools import product
import json
import os
from pathlib import Path
import platform
import runpy
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
T07 = HERE.parent / "T07-STOCK-LEDGER-01/run.py"
T05 = HERE.parent / "T05-T06-PROVIDER-REPLAY-01/run.py"
STOCK = runpy.run_path(str(T07))
PRICE = runpy.run_path(str(T05))
TEMPLATE = HERE / "drive.rs"
PRICES = (606, 250)
EMPTY = (0, 0, 0, 0, 0)
VARIANTS = ("reference", "claim_failed_id", "double_ship")
EXPECTED_MISMATCHES = {"reference": 0, "claim_failed_id": 3968, "double_ship": 192}
COMMANDS = [(0, order, item, quantity, member) for order, item, quantity, member in
            product((1, 2), (1, 2), (1, 2, 3), (0, 1))] + [(operation, order, 0, 0, 0) for operation, order in
                                                           product((1, 2), (1, 2))]


def digest(content):
    """Identify the exact public source or ordered result bytes."""
    return sha256(content).hexdigest()


def derive_stock(totals, orders):
    """Project stock from immutable totals and order records without applying incremental updates."""
    result = []
    for item, total in enumerate(totals, 1):
        held = sum(quantity for state, product_id, quantity, _, _ in orders if state == 1 and product_id == item)
        sold = sum(quantity for state, product_id, quantity, _, _ in orders if state == 3 and product_id == item)
        result.extend((total - held - sold, held, sold))
    return tuple(result)


def expected_net(item, quantity, member):
    """Calculate the public quote without using the compiled pricing dependency."""
    gross = PRICES[item - 1] * quantity
    return gross - max(100 if gross >= 1000 else 0, min(gross // 12, 250) if member else 0)


def step(totals, orders, command):
    """Specify exact precedence and order-map transitions with no incremental stock mutations."""
    action, identifier, item, quantity, member = command
    index = identifier - 1
    phase, *_ = record = orders[index]
    changed = list(orders)
    if action == 0:
        if phase:
            return (2, 0), orders
        if derive_stock(totals, orders)[3 * (item - 1)] < quantity:
            return (3, 0), orders
        net = expected_net(item, quantity, member)
        changed[index] = (1, item, quantity, member, net)
        return (1, net), tuple(changed)
    if not phase:
        return (6, 0), orders
    if phase != 1:
        return (7, 0), orders
    changed[index] = (2 if action == 1 else 3, *record[1:])
    return (4 if action == 1 else 5, 0), tuple(changed)


def reachable(totals):
    """Enumerate every state reached by a valid command history in the declared bounded grid."""
    initial = (EMPTY, EMPTY)
    todo = deque([initial])
    known = {initial}
    while todo:
        before = todo.popleft()
        for command in COMMANDS:
            _, after = step(totals, before, command)
            if after not in known:
                known.add(after)
                todo.append(after)
    return sorted(known)


def matrix():
    """Export each one-step comparison and independent expected full state in deterministic order."""
    inputs, results, coordinates = [], [], []
    state_count = 0
    for totals in product(range(4), repeat=2):
        states = reachable(totals)
        state_count += len(states)
        for orders in states:
            stock = derive_stock(totals, orders)
            for command in COMMANDS:
                reply, after = step(totals, orders, command)
                inputs.append(",".join(map(str, (*totals, *stock, *orders[0], *orders[1], *command))))
                results.append((*reply, *derive_stock(totals, after), *after[0], *after[1]))
                coordinates.append((totals, orders, command))
    return ("\n".join(inputs) + "\n").encode(), results, coordinates, state_count


def build(client, stock, checkout, optimize, folder, rustc):
    """Link the separately built LLMLang stock and T05 quote providers into the host comparison."""
    target = {"target": "linux-x86_64", "optimize": optimize}
    artifact = client.call("build_package", {"snapshot_id": stock["snapshot_id"], **target})
    pricing = client.call("build_package", {"snapshot_id": checkout["snapshot_id"], "artifact_kind": "c_shared", **target})
    shared = Path(pricing["artifact"])
    code = TEMPLATE.read_text()
    for label in ("construct", *STOCK["OPERATIONS"]):
        code = code.replace(f"@{label}@", artifact["exports"][f"t07_reference.{label}"])
    source = folder / f"order-{optimize}.rs"
    binary = source.with_suffix("")
    source.write_text(code)
    subprocess.run([rustc, "--edition=2021", source, "--extern", f"stock_native={artifact['artifact']}",
                    "-L", f"native={shared.parent}", "-l", f"dylib:+verbatim={shared.name}",
                    "-C", f"link-arg=-Wl,-rpath,{shared.parent}", "-o", binary], check=True, timeout=60)
    return binary


def audit(result, expected, inputs):
    """Compare full post-state and the actual tagged reply, retaining a stable witness."""
    expected_tags, mismatch_tags = Counter(), Counter()
    error = None
    for line, wanted, at in zip(result.decode("ascii").splitlines(), expected, inputs, strict=True):
        observed = tuple(map(int, line.split(",")))
        expected_tags[wanted[0]] += 1
        if observed != wanted:
            mismatch_tags[wanted[0]] += 1
            if error is None:
                error = {"totals": at[0], "orders": at[1], "command": at[2], "expected": wanted, "observed": observed}
    return {"row_sha256": digest(result), "cases": len(expected), "mismatch_count": sum(mismatch_tags.values()),
            "expected_reply_tags": expected_tags, "mismatches_by_reply_tag": mismatch_tags, "first_mismatch": error}


def example(output, coordinates):
    """Follow the exact public example through its native outcomes in the complete matrix."""
    totals, orders = (3, 0), (EMPTY, EMPTY)
    commands = ((0, 1, 1, 2, 1), (0, 2, 1, 2, 0), (1, 1, 0, 0, 0),
                (2, 1, 0, 0, 0), (0, 2, 1, 2, 0), (2, 2, 0, 0, 0))
    expected_replies = ((1, 1111), (3, 0), (4, 0), (7, 0), (1, 1112), (5, 0))
    lines = output.decode("ascii").splitlines()
    observations = []
    for command, expected_reply in zip(commands, expected_replies, strict=True):
        index = coordinates.index((totals, orders, command))
        observed = tuple(map(int, lines[index].split(",")))
        assert observed[:2] == expected_reply
        orders = observed[8:13], observed[13:18]
        observations.append({"command": command, "reply": observed[:2], "stocks": observed[2:8], "orders": orders})
    assert observations[-1]["stocks"] == (1, 0, 2, 0, 0, 0)
    return observations


def main():
    """Run the two native builds with all three order-lifecycle subjects."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda path: Path(path).resolve(strict=True))
    parser.add_argument("--generated", type=Path)
    args = parser.parse_args()
    if args.generated:
        args.generated.mkdir()
    data, expected, coordinates, states = matrix()
    assert states == 5936 and len(expected) == 166208
    rows, raw = {}, {}
    rustc = os.environ.get("RUSTC", "rustc")
    with TemporaryDirectory(prefix="llmlang-t08-") as folder:
        work = Path(folder)
        try:
            with STOCK["server"](args.server, work / "catalog") as client:
                edits = STOCK["author"](client, "reference", False)
                stock = client.call("commit_workspace", STOCK["scope"](edits))
                _, pricing_ids = PRICE["provider"](client, "base")
                caller = PRICE["consumer"](client, "checkout", "1", pricing_ids)
                stock_archive = json.loads((T07.parent / "evidence.json").read_bytes())
                assert edits["identities"] == stock_archive["runs"]["reference"]["ids"]
                pricing_archive = json.loads((T05.parent / "evidence.json").read_bytes())["results"]
                assert pricing_ids == pricing_archive["providers"]["base"]
                checkout_report = PRICE["observe"](client, caller)
                assert checkout_report["status"] == "VERIFIED"
                PRICE["check_call"](checkout_report, caller["identities"]["function"], pricing_ids)
                assert checkout_report["calls"] == pricing_archive["base"]["checkout"]["calls"]
                checkout = PRICE["commit"](client, caller, "1")
                for optimize in (False, True):
                    binary = build(client, stock, checkout, optimize, work, rustc)
                    for variant in VARIANTS:
                        output = subprocess.run([binary, variant], input=data, capture_output=True, check=True, timeout=90)
                        assert not output.stderr
                        result = audit(output.stdout, expected, coordinates)
                        assert result["mismatch_count"] == EXPECTED_MISMATCHES[variant]
                        if not optimize:
                            rows[variant] = result
                            raw[variant] = output.stdout
                        else:
                            assert output.stdout == raw[variant] and result == rows[variant]
        finally:
            STOCK["shutdown_suite_daemons"]()
    if args.generated:
        (args.generated / "inputs.csv.gz").write_bytes(gzip.compress(data, mtime=0))
        for variant, stream in raw.items():
            (args.generated / f"{variant}.csv.gz").write_bytes(gzip.compress(stream, mtime=0))
    print(json.dumps({"server_revision": STOCK["PIN"], "server_sha256": digest(args.server.read_bytes()),
                      "python": platform.python_version(), "rustc": subprocess.check_output([rustc, "--version"], text=True).strip(),
                      "stocks": [0, 1, 2, 3], "quantities": [1, 2, 3], "state_count": states,
                      "command_count_per_state": len(COMMANDS), "input_sha256": digest(data), "optimizations": ["O0", "O3"],
                      "stock_ids": edits["identities"], "pricing_ids": pricing_ids, "checkout_ids": caller["identities"],
                      "checkout_call": checkout_report["calls"], "variants": rows,
                      "public_example": example(raw["reference"], coordinates),
                      "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes()) for path in (
                          Path(__file__), TEMPLATE, T07, T05, T07.parent / "evidence.json", T05.parent / "evidence.json",
                          ROOT / "agent-test-tasks/examples/T08-order-lifecycle.md")},
                     }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
