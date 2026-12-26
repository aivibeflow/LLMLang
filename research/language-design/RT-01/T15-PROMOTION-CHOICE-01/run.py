"""Check T15 tagged promotion choices and the normalized retry identity on public inputs."""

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
T10 = HERE.parent / "T10-BASKET-COMPOSITION-01"
T05 = HERE.parent / "T05-T06-PROVIDER-REPLAY-01/run.py"
PRICE = runpy.run_path(str(T05))
BASKET = runpy.run_path(str(T10 / "run.py"))
TAG = ("Exclusive", "Bonus", "Base")
VARIANTS = ("reference", "stacked_exclusive", "always_exclusive", "wrong_tie_tag")
MISMATCHES = {"reference": {}, "stacked_exclusive": {"amount": 78646},
              "always_exclusive": {"both": 76558}, "wrong_tie_tag": {"tag": 24}}
PARAMETERS = "(gross: I64, member: Bool, bonus: Bool, exclusive: Bool)"
PACKED = struct.Struct(">BH")


def digest(data):
    """Identify exact source and observation streams."""
    return sha256(data).hexdigest()


def oracle(gross, member, bonus, exclusive):
    """Choose the first greatest eligible row in the public decision table."""
    base = max(100 * (gross >= 1000), min(gross // 12, 250) * member)
    rows = [(0, 180, exclusive and gross >= 1200), (1, base + 75, bonus and gross >= 600), (2, base, True)]
    tag, amount, _ = max((row for row in rows if row[2]), key=lambda row: row[1])
    return tag, amount


def body(package, pins, variant):
    """Construct the actual closed enum result with one selected source-side fault."""
    ctor = {name: f"constant::{package}::Decision::{name}" for name in TAG}
    comparison = "" if variant == "always_exclusive" else " && 180 >= offer"
    if variant == "wrong_tie_tag":
        comparison = " && 180 > offer"
    exclusive = "base + 180" if variant == "stacked_exclusive" else "180"
    base = """{
        let ordinary = if gross >= 1000 { 100 } else { 0 };
        let fare = if gross >= 3000 { 250 } else { gross / 12 };
        if member && fare > ordinary { fare } else { ordinary }
    }""" if pins is None else "pricing::rebate(gross, member)"
    source = f"""{{
        let base = {base};
        let bonus_eligible = bonus && gross >= 600;
        let offer = if bonus_eligible {{ base + 75 }} else {{ base }};
        if exclusive && gross >= 1200{comparison} {{ return {ctor['Exclusive']}({exclusive}); }}
        if bonus_eligible {{ return {ctor['Bonus']}(offer); }}
        {ctor['Base']}(base)
    }}"""
    return source if pins is None else PRICE["pinned_body"](source, pins)


def projection(package, identities):
    """Project the chooser's native enum into an integer at an exact call boundary."""
    binding = identities["choose"]
    contract = identities["plain"]
    arms = ", ".join(f"constant::{package}::Decision::{tag}(value) => {idx}i64 * 512 + value" for idx, tag in enumerate(TAG))
    return f'{{ match call("{binding}", "{contract}", gross, member, bonus, exclusive) {{ {arms} }} }}'


def author(client, pins, variant):
    """Publish the enum chooser and a scalar C ABI view of its actual returned value."""
    package = "t15_pinned" if pins else "t15_" + variant
    local = PRICE["local"]
    work = client.call("create_package", {"name": package, "language_version": PRICE["VERSION"]})
    operations = [PRICE["edition"]("1"), *([PRICE["select"]("1")] if pins else []),
                 {"op": "put_enum", "id": "decision", "name": f"{package}.Decision", "copy_policy": "copyable",
                  "variants": [{"name": tag, "payload": ["I64"]} for tag in TAG]},
                 {"op": "put_contract", "id": "plain", "rules": []},
                 {"op": "put_function", "id": "choose", "signature": f"{PARAMETERS} -> Enum<{package}.Decision>",
                  "provided_contract": local("plain"), "canonical_body": body(package, pins, variant)},
                 {"op": "put_interface", "id": "choice", "name": f"{package}.choose", "public_contract": local("plain")},
                 {"op": "bind", "interface": local("choice"), "implementation": local("choose"), "expected_implementation": None}]
    choice = PRICE["change"](client, work, f"choice-{variant}", operations)
    contract = choice["identities"]["plain"]
    source = projection(package, choice["identities"])
    boundary = [{"op": "put_function", "id": "observe", "signature": f"{PARAMETERS} -> I64",
                 "provided_contract": contract, "canonical_body": source},
                {"op": "put_interface", "id": "observer", "name": f"{package}.observe", "public_contract": contract},
                {"op": "bind", "interface": local("observer"), "implementation": local("observe"), "expected_implementation": None},
                {"op": "put_export", "interface": local("observer"),
                 "declaration": {"abi": "linux-x86_64-sysv", "symbol": f"llmlang_c_{package}_observe"}}]
    wrapper = PRICE["change"](client, choice, f"wrapper-{variant}", boundary)
    verification = client.call("verify_workspace", PRICE["scope"](wrapper))["report"]["report"]
    if pins:
        assert verification["status"] == "UNSUPPORTED"
        refused = client.call("commit_workspace", PRICE["scope"](wrapper), succeeds=False)
        assert refused["code"] == "VerificationFailed"
        return {"choice_ids": choice["identities"], "wrapper_ids": wrapper["identities"],
                "verification": verification["status"], "unsupported": verification["unsupported"],
                "publication": refused["code"]}
    published = client.call("commit_workspace", PRICE["scope"](wrapper))
    return package, published, choice["identities"], wrapper["identities"], verification["status"]


def projected_rules():
    """Encode complete decision-table guards and the packed relation without division."""
    bases = [("not member and gross < 1000", 0), ("not member and gross >= 1000", 100),
             ("member and gross < 1000", None), ("member and 1000 <= gross < 1212", 100),
             ("member and 1212 <= gross < 3000", None), ("member and gross >= 3000", 250)]
    rules = []
    for active, fixed_base in bases:
        for bonus, top_up in (("bonus and gross >= 600", 75), ("not bonus or gross < 600", 0)):
            preferences = []
            if fixed_base is None:
                bound = 12 * (180 - top_up + 1)
                preferences = [(f"exclusive and gross >= 1200 and gross < {bound}", True),
                               (f"not exclusive or gross < 1200 or gross >= {bound}", False)]
            elif fixed_base + top_up <= 180:
                preferences = [("exclusive and gross >= 1200", True), ("not exclusive or gross < 1200", False)]
            else:
                preferences = [("gross >= 0", False)]
            for preferred, exclusive_wins in preferences:
                if exclusive_wins:
                    relation = "result == 180"
                else:
                    offset = 512 + 75 if top_up else 1024
                    relation = f"result == {fixed_base + offset}" if fixed_base is not None else (
                        f"12 * (result - {offset}) <= gross and gross < 12 * (result - {offset} + 1)")
                rules.append((f"({active}) and ({bonus}) and ({preferred})", relation))
    return tuple(rules)


def check_projected_rules(cases):
    """Check the generated rule partition over every public input and its exclusion of nearby wrong results."""
    rows = [(compile(guard, "<guard>", "eval"), compile(relation, "<relation>", "eval"))
            for guard, relation in projected_rules()]
    safe = {"__builtins__": {}}
    for args in cases:
        values = dict(zip(("gross", "member", "bonus", "exclusive"), args, strict=True))
        valid, = [relation for guard, relation in rows if eval(guard, safe, values)]
        tag, amount = oracle(*args)
        packed = 512 * tag + amount
        for step in (0, -1, 1, -512, 512):
            assert eval(valid, safe, values | {"result": packed + step}) == (step == 0)
    return {"partition_inputs": len(cases), "neighbor_controls": 4 * len(cases), "rules": len(rows)}


def typed_boundary(client):
    """Attempt to publish a complete scalar contract on the actual enum projection."""
    package = "t15_contracted"
    local = PRICE["local"]
    work = client.call("create_package", {"name": package, "language_version": PRICE["VERSION"]})
    operations = [PRICE["edition"]("1"),
                  {"op": "put_enum", "id": "decision", "name": f"{package}.Decision", "copy_policy": "copyable",
                   "variants": [{"name": tag, "payload": ["I64"]} for tag in TAG]},
                  {"op": "put_contract", "id": "plain", "rules": []},
                  {"op": "put_function", "id": "choose", "signature": f"{PARAMETERS} -> Enum<{package}.Decision>",
                   "provided_contract": local("plain"), "canonical_body": body(package, None, "reference")}]
    choice = PRICE["change"](client, work, "typed-chooser", operations)
    source = projection(package, choice["identities"])
    rules = tuple(f"not ({guard}) or ({relation})" for guard, relation in projected_rules())
    rejected = PRICE["change"](client, choice, "contracted-projection", PRICE["declaration"](
        package, "observe", f"{PARAMETERS} -> I64", source, PRICE["REBATE_DOMAIN"], rules), succeeds=False)
    assert rejected["code"] == "ValidationFailed" and "expected a floating-point operand" in rejected["message"]
    return {"rules": rules, "choice_ids": choice["identities"], "authoring": rejected}


def native(client, package, publication, optimize):
    """Load the scalar projection while retaining the enum inside its native package."""
    built = client.call("build_package", {"snapshot_id": publication["snapshot_id"], "target": "linux-x86_64",
                                          "artifact_kind": "c_shared", "optimize": optimize})
    entry = getattr(ctypes.CDLL(built["artifact"]), f"llmlang_c_{package}_observe")
    entry.restype = ctypes.c_int64
    entry.argtypes = (ctypes.c_int64, ctypes.c_bool, ctypes.c_bool, ctypes.c_bool)
    return entry


def compare(entry, cases):
    """Record tag-only, amount-only and joint discrepancies across the entire input domain."""
    rows = bytearray()
    mismatches = Counter()
    witnesses = {}
    for args in cases:
        packed = entry(*args)
        tag, amount = divmod(packed, 512)
        assert tag in range(len(TAG)) and amount <= 430
        rows.extend(PACKED.pack(tag, amount))
        expected_tag, expected_amount = oracle(*args)
        if (tag, amount) != (expected_tag, expected_amount):
            kind = "both" if tag != expected_tag and amount != expected_amount else "tag" if tag != expected_tag else "amount"
            mismatches[kind] += 1
            witnesses.setdefault(kind, {"args": args, "expected": (expected_tag, expected_amount), "observed": (tag, amount)})
    stream = bytes(rows)
    return stream, {"mismatches": mismatches, "first_by_kind": witnesses, "sha256": digest(stream)}


def basket_controls(entry):
    """Join actual tagged pricing with measured T10 stock transitions and T09 retry decisions."""
    reference = T10 / "generated/reference.csv.gz"
    raw = gzip.decompress(reference.read_bytes())
    baseline = json.loads((T10 / "evidence.json").read_bytes())
    assert digest(raw) == baseline["outcomes"]["reference"]["sha256"]
    cases, inputs = BASKET["grid"]()
    assert digest(inputs) == baseline["input_sha256"]
    selected = {
        ((4, 2), 1, ((1, 1), (1, 1))): "repeated_success",
        ((1, 2), 1, ((1, 1), (1, 1))): "repeated_shortage",
        ((4, 2), 1, ((1, 1), (2, 2))): "mixed_success",
        ((4, 2), 0, ((1, 1),)): "inert_exclusive",
    }
    results = {}
    for (initial, member, lines), line in zip(cases, raw.splitlines(), strict=True):
        name = selected.get((initial, member, lines))
        if name is None:
            continue
        original = tuple(map(int, line.split(b",")))
        assert original == BASKET["expected"](initial, member, lines)
        gross = sum(BASKET["PRICES"][item - 1] * quantity for item, quantity in lines)
        session = BASKET["JOURNAL"]["Session"]()
        sess_orders = {}
        outcomes = {}
        for key, flags in enumerate(product((False, True), repeat=2), 1):
            bonus, exclusive = flags
            tag, discount = divmod(entry(gross, member, bonus, exclusive), 512)
            assert (tag, discount) == oracle(gross, member, *flags)
            reply = (1, gross - discount) if original[0] == 1 else (3, 0)
            payload = (member, int(bonus), int(exclusive), *(word for pair in lines for word in pair))
            session.journal[key] = (payload, reply)
            if reply[0] == 1:
                sess_orders[key] = (tag, discount)
            outcomes[str(key)] = {"flags": flags, "reply": reply, "stored_decision": sess_orders.get(key)}
            if key == 1:
                # Omitted flags normalize to the measured false/false case.
                assert session.prepare(key, (member, 0, 0, *payload[3:]), "reference") == (reply, None)
            assert session.prepare(key, payload, "reference") == (reply, None)
            for flag_idx in (1, 2):
                changed = tuple(1 - value if index == flag_idx else value for index, value in enumerate(payload))
                assert session.prepare(key, changed, "reference") == ((8, 0), None)
            assert session.journal[key] == (payload, reply)
        assert len(sess_orders) == (4 if original[0] == 1 else 0)
        results[name] = {"initial": initial, "member": member, "lines": lines, "gross": gross,
                         "stock_from_t10": original[2:8], "decisions": outcomes}
    assert len(results) == len(selected)
    assert results["inert_exclusive"]["decisions"]["1"]["reply"] == results["inert_exclusive"]["decisions"]["2"]["reply"]
    return results


def main():
    """Enumerate native choices at both optimization settings and retain exact data."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda name: Path(name).resolve(strict=True))
    parser.add_argument("--generated", type=Path)
    args = parser.parse_args()
    cases = list(product(range(40001), (False, True), (False, True), (False, True)))
    assert len(cases) == 320008
    contract_checks = check_projected_rules(cases)
    results, streams = {}, {}
    with TemporaryDirectory(prefix="llmlang-t15-") as folder:
        try:
            with PRICE["server"](args.server, Path(folder)) as client:
                _, provider = PRICE["provider"](client, "base")
                pinned = author(client, provider, "reference")
                contracted = typed_boundary(client)
                for variant in VARIANTS:
                    package, publication, choice, wrapper, status = author(client, None, variant)
                    debug_entry = native(client, package, publication, False)
                    optimized_entry = native(client, package, publication, True)
                    debug, result = compare(debug_entry, cases)
                    optimized, confirmation = compare(optimized_entry, cases)
                    assert debug == optimized and result == confirmation
                    assert result["mismatches"] == MISMATCHES[variant]
                    streams[variant] = debug
                    results[variant] = result | {"choice_ids": choice, "wrapper_ids": wrapper, "verification": status}
                    if variant == "reference":
                        baskets = basket_controls(debug_entry)
                        assert baskets == basket_controls(optimized_entry)
        finally:
            PRICE["shutdown_suite_daemons"]()
    if args.generated:
        args.generated.mkdir()
        for variant, data in streams.items():
            (args.generated / f"{variant}.words.gz").write_bytes(gzip.compress(data, mtime=0))
    print(json.dumps({"server_revision": BASKET["STOCK"]["PIN"], "server_sha256": digest(args.server.read_bytes()),
                      "python": platform.python_version(), "cases_per_variant_and_build": len(cases),
                      "provider": provider, "outcomes": results, "pinned": pinned, "contracted": contracted,
                      "contract_oracle": contract_checks, "baskets": baskets,
                      "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes()) for path in (
                          Path(__file__), T05, T10 / "run.py", T10 / "evidence.json", T10 / "generated/reference.csv.gz",
                          BASKET["T09"], ROOT / "agent-test-tasks/examples/T15-promotion-combinations.md")},
                      },
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
