"""Check all bounded public T10 basket shapes over exact native stock and pricing libraries."""

import argparse
from collections import Counter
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
T08 = HERE.parent / "T08-ORDER-COMPOSITION-01/run.py"
T09 = HERE.parent / "T09-IDEMPOTENT-COMPOSITION-01/run.py"
DOMAIN = runpy.run_path(str(T08))
JOURNAL = runpy.run_path(str(T09))
STOCK, PRICE = DOMAIN["STOCK"], DOMAIN["PRICE"]
VARIANTS = ("reference", "partial_debit", "check_each_line", "per_line_rebates")
EXPECTED_MISMATCHES = {"reference": 0, "partial_debit": 16266, "check_each_line": 19884, "per_line_rebates": 2452}
PRICES = DOMAIN["PRICES"]
TEMPLATE = HERE / "drive.rs"


def digest(data):
    """Identify an immutable input or complete observation stream."""
    return sha256(data).hexdigest()


def expected(totals, member, lines):
    """Derive the original ordered lines' stock and pricing outcome independently."""
    counts = Counter()
    for product_id, amount in lines:
        counts[product_id] += amount
    held = tuple(counts[index] for index in (1, 2))
    empty = (totals[0], 0, 0, totals[1], 0, 0)
    if any(amount > initial for amount, initial in zip(held, totals, strict=True)):
        return (3, 0, *empty, 0, *empty, 0, *empty)
    available = tuple(initial - amount for amount, initial in zip(held, totals, strict=True))
    gross = sum(PRICES[product_id - 1] * amount for product_id, amount in lines)
    net = gross - max(100 if gross >= 1000 else 0, min(gross // 12, 250) if member else 0)
    return (1, net, available[0], held[0], 0, available[1], held[1], 0, 1, *empty, 1,
            available[0], 0, held[0], available[1], 0, held[1])


def grid():
    """Retain all ordered line lists including repetitions through the four-line bound."""
    items = list(product((1, 2), (1, 2, 3)))
    lines = [line for length in range(1, 5) for line in product(items, repeat=length)]
    cases = [(totals, member, order) for totals, member, order in product(product(range(5), repeat=2), (0, 1), lines)]
    encoded = [",".join(map(str, (*totals, member, *(word for item in order for word in item))))
               for totals, member, order in cases]
    return cases, ("\n".join(encoded) + "\n").encode()


def build(client, stock, pricing, optimize, folder, rustc):
    """Link the basket host adapter against the exact compiled stock and rebate artifacts."""
    selection = {"target": "linux-x86_64", "optimize": optimize}
    artifact = client.call("build_package", {"snapshot_id": stock["snapshot_id"], **selection})
    provider = client.call("build_package", {"snapshot_id": pricing["snapshot_id"], "artifact_kind": "c_shared", **selection})
    shared = Path(provider["artifact"])
    code = TEMPLATE.read_text()
    for name in ("construct", *STOCK["OPERATIONS"]):
        code = code.replace(f"@{name}@", artifact["exports"][f"t07_reference.{name}"])
    source = folder / f"basket-{optimize}.rs"
    binary = source.with_suffix("")
    source.write_text(code)
    subprocess.run([rustc, "--edition=2021", source, "--extern", f"stock_native={artifact['artifact']}",
                    "-L", f"native={shared.parent}", "-l", f"dylib:+verbatim={shared.name}",
                    "-C", f"link-arg=-Wl,-rpath,{shared.parent}", "-o", binary], check=True, timeout=60)
    return binary


def compare(raw, cases, goals):
    """Check reply, both reserved stocks, and the cancellation and shipment projections."""
    divergences, effects = Counter(), Counter()
    first = None
    for line, case, wanted in zip(raw.decode("ascii").splitlines(), cases, goals, strict=True):
        observed = tuple(map(int, line.split(",")))
        assert len(observed) == 22
        effects[wanted[0]] += 1
        if observed != wanted:
            divergences[wanted[0]] += 1
            if first is None:
                first = {"case": case, "expected": wanted, "observed": observed}
    return {"cases": len(cases), "expected_reply_tags": effects, "mismatches": sum(divergences.values()),
            "mismatches_by_reply": divergences, "first_mismatch": first, "sha256": digest(raw)}


def normalized(lines):
    """Lift the legacy singleton while retaining the order and repetitions of a list."""
    return lines if isinstance(lines[0], tuple) else (lines,)


def journal_payload(lines):
    """Encode membership and the complete normalized list for same-key comparison."""
    return (1, *(word for pair in normalized(lines) for word in pair))


def controls(raw, cases):
    """Check exact ordered request equality separately from stock aggregation and pricing invariance."""
    rows = {case: tuple(map(int, line.split(",")))
            for case, line in zip(cases, raw.decode("ascii").splitlines(), strict=True)}
    checked = 0
    for state, member, lines in cases:
        opposite = tuple(reversed(lines))
        if lines < opposite:
            assert rows[state, member, lines] == rows[state, member, opposite]
            checked += 1
    examples = {(2, 2): (((1, 1), (2, 2)), ((2, 2), (1, 1))),
                (2, 0): (((1, 1), (1, 2)), ((1, 3),))}
    identities = []
    for totals, pair in examples.items():
        original, changed = pair
        assert rows[totals, 1, original] == rows[totals, 1, changed] and original != changed
        journal = JOURNAL["Session"]()
        reply = rows[totals, 1, original][:2]
        journal.journal[1] = journal_payload(original), reply
        original_journal = dict(journal.journal)
        assert journal.prepare(1, journal_payload(original), "reference") == (reply, None)
        assert journal.prepare(1, journal_payload(changed), "reference") == ((8, 0), None)
        assert journal.journal == original_journal
        identities.append({"totals": totals, "stored": original, "new": changed,
                           "fresh_reply": reply, "same_key_actual": "Conflict"})
    assert journal_payload((1, 1)) == journal_payload(((1, 1),))
    assert rows[(2, 2), 1, ((1, 1), (2, 2))][:8] == (1, 1006, 1, 1, 0, 0, 2, 0)
    assert rows[(2, 2), 1, ((1, 1), (2, 3))][:8] == (3, 0, 2, 0, 0, 2, 0, 0)
    assert rows[(2, 2), 1, ((1, 1), (1, 2))][:8] == (3, 0, 2, 0, 0, 2, 0, 0)
    return {"reverse_order_pairs": checked, "distinct_key_controls": identities, "legacy_singleton_equal": True}


def main():
    """Capture a reproducible native matrix and independent bounded retry-identity controls."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda path: Path(path).resolve(strict=True))
    parser.add_argument("--generated", type=Path)
    args = parser.parse_args()
    if args.generated:
        args.generated.mkdir()
    cases, data = grid()
    assert len(cases) == 77700
    goals = [expected(*case) for case in cases]
    rustc = os.environ.get("RUSTC", "rustc")
    streams, outcomes = {}, {}
    with TemporaryDirectory(prefix="llmlang-t10-") as folder:
        work = Path(folder)
        try:
            with STOCK["server"](args.server, work / "catalog") as client:
                edits = STOCK["author"](client, "reference", False)
                stock = client.call("commit_workspace", STOCK["scope"](edits))
                pricing, price_ids = PRICE["provider"](client, "base")
                archive = json.loads((T08.parent / "evidence.json").read_bytes())
                assert edits["identities"] == archive["stock_ids"] and price_ids == archive["pricing_ids"]
                for optimize in (False, True):
                    driver = build(client, stock, pricing, optimize, work, rustc)
                    for variant in VARIANTS:
                        process = subprocess.run([driver, variant], input=data, check=True, capture_output=True, timeout=65)
                        assert not process.stderr
                        observed = compare(process.stdout, cases, goals)
                        assert observed["mismatches"] == EXPECTED_MISMATCHES[variant]
                        if not optimize:
                            streams[variant] = process.stdout
                            outcomes[variant] = observed
                        else:
                            assert process.stdout == streams[variant] and observed == outcomes[variant]
        finally:
            STOCK["shutdown_suite_daemons"]()
    if args.generated:
        (args.generated / "input.csv.gz").write_bytes(gzip.compress(data, mtime=0))
        for variant, raw in streams.items():
            (args.generated / f"{variant}.csv.gz").write_bytes(gzip.compress(raw, mtime=0))
    print(json.dumps({"server_revision": STOCK["PIN"], "server_sha256": digest(args.server.read_bytes()),
                      "python": platform.python_version(), "rustc": subprocess.check_output([rustc, "--version"], text=True).strip(),
                      "initial_stocks": [0, 1, 2, 3, 4], "line_quantities": [1, 2, 3], "max_lines": 4,
                      "input_sha256": digest(data), "optimizations": ["O0", "O3"],
                      "outcomes": outcomes, "ordered_identity_controls": controls(streams["reference"], cases),
                      "stock_ids": edits["identities"], "price_ids": price_ids,
                      "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes()) for path in (
                          Path(__file__), TEMPLATE, T08, T09, T08.parent / "evidence.json",
                          ROOT / "agent-test-tasks/examples/T10-atomic-multi-item-holds.md")},
                     }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
