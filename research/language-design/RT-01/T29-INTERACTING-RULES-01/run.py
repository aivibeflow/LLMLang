"""Check the production offer, fee and expiry boundary across exact scalar and host paths."""

import argparse
from collections import Counter
import ctypes
import gzip
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import platform
import runpy
import struct
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
T14 = HERE.parent / "T14-POLICY-CUTOVER-01/run.py"
POLICIES = runpy.run_path(str(T14))
PRICE = POLICIES["PRICE"]
T28 = HERE.parent / "T28-HISTORICAL-MIGRATION-01"
VARIANTS = ("reference", "fee_on_gross", "extend_tie")
ENCODING = 100000


def digest(data):
    """Identify exact input and observation bytes."""
    return sha256(data).hexdigest()


def oracle(gross, member):
    """Derive the joint amount and lifetime directly from the public rule table."""
    ordinary = 150 if gross >= 1500 else 0
    earned = min(gross // 12, 250) if member else 0
    cost = gross - max(ordinary, earned)
    return cost + 80 * (cost < 1500), 5 + 3 * (earned > ordinary)


def authored_rules():
    """State exact encoded outcomes without depending on the source implementation's control flow."""
    low_share = "(gross + 100080 - result)"
    high_share = "(gross + 100000 - result)"
    return (
        "gross >= 12 or result == gross + 80",
        "member or gross >= 1500 or result == gross + 80",
        f"not member or gross < 12 or gross >= 1500 or (12 * {low_share} <= gross and gross < 12 * ({low_share} + 1))",
        "gross < 1500 or gross >= 1650 or result == gross - 70",
        "member or gross < 1650 or result == gross - 150",
        "not member or gross < 1650 or gross >= 1812 or result == gross - 150",
        f"not member or gross < 1812 or gross >= 3000 or (12 * {high_share} <= gross and gross < 12 * ({high_share} + 1))",
        "not member or gross < 3000 or result == gross - 250 + 100000",
    )


def authored_source(provider, variant):
    """Retain the exact policy-2 call and coordinate shipping and duration on its result."""
    target = f'call("{provider["function"]}", "{provider["contract"]}", gross, member)'
    basis = "gross" if variant == "fee_on_gross" else "net"
    compare = ">=" if variant == "extend_tie" else ">"
    return f"""{{
        let rebate = {target};
        let net = gross - rebate;
        if gross < 1500 {{
            if member {{
                if rebate {compare} 0 {{ return net + 100080; }}
            }}
            return net + 80;
        }}
        if member {{
            if rebate {compare} 150 {{
                if {basis} < 1500 {{ return net + 100080; }}
                return net + 100000;
            }}
        }}
        if {basis} < 1500 {{ return net + 80; }}
        return net;
    }}"""


def provider(client):
    """Publish the unchanged T14 edition-2 rebate semantics with its exact scalar contract."""
    work = client.call("create_package", {"name": "pricing", "language_version": PRICE["VERSION"]})
    edited = PRICE["change"](client, work, "pricing-version-2", [PRICE["edition"]("2"), *PRICE["declaration"](
        "pricing", "rebate", PRICE["REBATE_SIGNATURE"], POLICIES["NEW_SOURCE"], PRICE["REBATE_DOMAIN"], POLICIES["NEW_CONTRACT"])])
    result = client.call("commit_workspace", PRICE["scope"](edited))
    archive = json.loads((T14.parent / "evidence.json").read_bytes())
    assert edited["identities"] == archive["new"]["provider"]
    return result, edited["identities"]


def author(client, provider_ids, variant, strong):
    """Check the compound scalar contract or build the separate finite native control."""
    label = f"t29_{variant}" + ("_contracted" if strong else "")
    work = client.call("create_package", {"name": label, "language_version": PRICE["VERSION"]})
    operations = [PRICE["edition"]("1"), PRICE["select"]("2"), *PRICE["declaration"](
        label, "quote", PRICE["REBATE_SIGNATURE"], authored_source(provider_ids, variant),
        PRICE["REBATE_DOMAIN"], authored_rules() if strong else ())]
    edit = PRICE["change"](client, work, label, operations)
    report = client.call("verify_workspace", PRICE["scope"](edit))
    raw = report["report"]["report"]
    status = raw["status"]
    allowed = status == "VERIFIED"
    publication = client.call("commit_workspace", PRICE["scope"](edit), succeeds=allowed)
    calls = [row for row in raw.get("calls", []) if row["caller_impl_hash"] == edit["identities"]["function"]]
    PRICE["check_call"]({"calls": calls}, edit["identities"]["function"], provider_ids)
    aliases = {name for name, ids in raw["identities"].items() if ids["implementation_hash"] == edit["identities"]["function"]}
    checks = [check for check in raw["checks"] if check["function"] in aliases]
    return label, publication, {"ids": edit["identities"], "proof": status, "calls": calls, "checks": checks,
                                 "publication": "accepted" if allowed else publication["code"]}


def native(client, label, package, optimize):
    """Load the exact compiled price and deadline pair from the native host ABI."""
    built = client.call("build_package", {"snapshot_id": package["snapshot_id"], "target": "linux-x86_64",
                                          "artifact_kind": "c_shared", "optimize": optimize})
    actual = getattr(ctypes.CDLL(built["artifact"]), f"llmlang_c_{label}_quote")
    actual.argtypes = (ctypes.c_int64, ctypes.c_bool)
    actual.restype = ctypes.c_int64
    return actual


def decoded(value):
    """Separate the integer total from the single lifetime bit at the host boundary."""
    qualifier, total = divmod(value, ENCODING)
    assert qualifier in (0, 1)
    return total, 5 + 3 * qualifier


def pricing(entry):
    """Check both values independently over the complete gross and membership domain."""
    counts, witnesses, raw = Counter(), {}, bytearray()
    for gross, member in product(range(40001), (False, True)):
        received = entry(gross, member)
        actual = decoded(received)
        expected = oracle(gross, member)
        raw.extend(struct.pack(">q", received))
        if actual != expected:
            fields = tuple(index for index, pair in enumerate(zip(actual, expected, strict=True)) if pair[0] != pair[1])
            kind = {(0,): "price", (1,): "duration", (0, 1): "both"}[fields]
            counts[kind] += 1
            witnesses.setdefault(kind, {"gross": gross, "member": member, "expected": expected, "actual": actual})
    return bytes(raw), {"mismatches": counts, "first": witnesses, "sha256": digest(raw)}


def archived_price():
    """Read both historical policy nets and replies through the T28 decoded observation."""
    payload = gzip.decompress((T28 / "generated/migration.jsonl.gz").read_bytes())
    receipt = json.loads((T28 / "evidence.json").read_bytes())
    assert digest(payload) == receipt["observations_sha256"]
    first = json.loads(payload.splitlines()[0])["reopened"]
    selected = [row for row in first["live"] if row[0] in (1, 2)]
    replies = [row for row in first["other"]["journal"] if row[0] in (1, 2)]
    assert [(order[3], order[4], json.loads(reply[-1])) for order, reply in zip(selected, replies, strict=True)] == [
        (1, 1112, [1, 1112]), (2, 1212, [1, 1212])]
    return tuple(row[4] for row in selected)


def lifecycle(entry, previous, fault="none"):
    """Exercise immutable receipts and exact expiry/replay composition in a bounded host."""
    prices = {1: 1800, 2: 1812, 3: 0, 4: 606}
    stock = {item: [2, 0, 0] for item in prices}
    stock[4][2] = 2
    totals = {item: sum(row) for item, row in stock.items()}
    old, recent = previous
    orders = {8: {"price": old, "deadline": 6, "policy": 1, "member": False, "phase": "Expired", "lines": ((4, 2),)},
              10: {"price": recent, "deadline": 7, "policy": 2, "member": False, "phase": "Shipped", "lines": ((4, 2),)}}
    journal = {8: (("hold", 8, False, ((4, 2),)), ("Held", old)), 10: (("hold", 10, False, ((4, 2),)), ("Held", recent))}
    history = (
        (4, 1, ("hold", 1, True, ((1, 1),)), ("Held", 1650), ()),
        (4, 2, ("hold", 2, True, ((2, 1),)), ("Held", 1661), ()),
        (4, 3, ("hold", 3, False, ((3, 1), (3, 2))), ("Shortage",), ()),
        (4, 4, ("hold", 1, False, ((3, 3),)), ("Duplicate",), ()),
        (4, 5, ("hold", 3, False, ((3, 1),)), ("Held", 80), ()),
        (9, 1, ("hold", 1, True, ((1, 1),)), ("Held", 1650), (1, 3)),
        (9, 1, ("hold", 1, False, ((1, 1),)), ("Conflict",), ()),
        (9, 6, ("ship", 2), ("Shipped",), ()),
        (9, 0, ("receipt", 2), ("Receipt", 1661), ()),
        (9, 0, ("receipt", 8), ("Receipt", old), ()),
        (9, 8, ("hold", 8, False, ((4, 2),)), ("Held", old), ()),
        (9, 0, ("receipt", 10), ("Receipt", recent), ()),
        (9, 10, ("hold", 10, False, ((4, 2),)), ("Held", recent), ()),
        (9, 0, ("receipt", 7), ("Missing",), ()),
        (1000, 7, ("hold", 4, True, ((2, 1),)), ("Held", 1661), ()),
        (1000, 9, ("cancel", 4), ("Cancelled",), ()),
        (1000, 0, ("receipt", 4), ("Receipt", 1661), ()),
    )
    observations = []
    first = None
    for step, (tick, key, cmd, expected, prior_expiry) in enumerate(history, 1):
        def take_down(order, phase, sold=False):
            """Move the original basket off active stock while leaving its saved retail amount intact."""
            for product_id, quantity in order["lines"]:
                stock[product_id][1] -= quantity
                stock[product_id][2 if sold else 0] += quantity
            order["phase"] = phase

        if fault == "skip_expiry_on_replay" and key in journal:
            pending = ()
        else:
            pending = tuple(sorted(order for order, info in orders.items() if info["phase"] == "Held" and info["deadline"] <= tick))
            for order in pending:
                take_down(orders[order], "Expired")
        action, order, *args = cmd
        if action == "receipt":
            if order in orders:
                saved = orders[order]
                true = saved["price"]
                if fault == "reprice_receipt":
                    true, _ = decoded(entry(sum(prices[item] * q for item, q in saved["lines"]), saved["member"]))
                reply = ("Receipt", true)
            else:
                reply = ("Missing",)
        elif key in journal:
            original, saved = journal[key]
            reply = saved if original == cmd else ("Conflict",)
        else:
            if action == "hold":
                member, lines = args
                total_by_product = Counter()
                for item, quantity in lines:
                    total_by_product[item] += quantity
                if order in orders:
                    reply = ("Duplicate",)
                elif any(quantity > stock[item][0] for item, quantity in total_by_product.items()):
                    reply = ("Shortage",)
                else:
                    gross = sum(prices[item] * quantity for item, quantity in lines)
                    total, period = decoded(entry(gross, member))
                    for item, quantity in total_by_product.items():
                        stock[item][0] -= quantity
                        stock[item][1] += quantity
                    orders[order] = {"price": total, "deadline": tick + period, "policy": 3, "member": member,
                                     "phase": "Held", "lines": lines}
                    reply = ("Held", total)
            elif order not in orders or orders[order]["phase"] != "Held":
                reply = ("Missing",)
            else:
                phase = "Shipped" if action == "ship" else "Cancelled"
                take_down(orders[order], phase, action == "ship")
                reply = (phase,)
            journal[key] = (cmd, reply)
        assert all(sum(row) == totals[item] and min(row) >= 0 for item, row in stock.items())
        observations.append({"step": step, "tick": tick, "command": cmd, "reply": reply, "expiry": pending,
                             "stock": {k: tuple(v) for k, v in stock.items()}, "orders": {k: v.copy() for k, v in orders.items()}})
        if reply != expected or pending != prior_expiry:
            first = step
            break
    return {"first_divergence": first, "trace": observations}


def main():
    """Verify exact price clauses, exhaust the public gross domain and compose logical expiry."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda name: Path(name).resolve(strict=True))
    parser.add_argument("--generated", type=Path)
    args = parser.parse_args()
    previous = archived_price()
    evidence, streams = {}, {}
    with TemporaryDirectory(prefix="llmlang-t29-") as folder:
        try:
            with PRICE["server"](args.server, Path(folder)) as client:
                _, pins = provider(client)
                for variant in VARIANTS:
                    label, package, proof = author(client, pins, variant, True)
                    native_proof = proof
                    if proof["proof"] != "VERIFIED":
                        label, package, native_proof = author(client, pins, variant, False)
                    assert native_proof["proof"] == "VERIFIED"
                    first, second = (native(client, label, package, opt) for opt in (False, True))
                    raw, decision = pricing(first)
                    assert (raw, decision) == pricing(second)
                    assert bool(decision["mismatches"]) == (variant != "reference")
                    streams[variant] = raw
                    evidence[variant] = decision | {"contracted": proof, "native": native_proof["ids"]}
                    if variant == "reference":
                        controls = {fault: lifecycle(first, previous, fault) for fault in ("none", "skip_expiry_on_replay", "reprice_receipt")}
                        assert controls == {fault: lifecycle(second, previous, fault) for fault in controls}
                        assert [case["first_divergence"] for case in controls.values()] == [None, 6, 10]
                        assert controls["none"]["trace"][-1]["orders"][4]["deadline"] == 1008
        finally:
            PRICE["shutdown_suite_daemons"]()
    if args.generated:
        args.generated.mkdir()
        for name, raw in streams.items():
            (args.generated / f"{name}.words.gz").write_bytes(gzip.compress(raw, mtime=0))
    print(json.dumps({"server_revision": POLICIES["PIN"], "server_sha256": digest(args.server.read_bytes()),
                      "python": platform.python_version(), "cases_per_variant_and_build": 80002,
                      "provider": pins, "outcomes": evidence, "host_controls": controls,
                      "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes()) for path in (
                          Path(__file__), T14, T28 / "evidence.json", T28 / "generated/migration.jsonl.gz",
                          ROOT / "agent-test-tasks/examples/T29-interacting-rules.md")}},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
