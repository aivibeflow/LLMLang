"""Recompute exact finite observations without the prior fixture implementations."""

from collections import Counter
from fractions import Fraction
from hashlib import sha256
from itertools import combinations, product
import json
from math import comb

MODES = ("signature", "direct-public-body", "separate-body-and-refinement")


def compact(value, sort_keys=False):
    return json.dumps(value, ensure_ascii=False, separators=(",", ":"), sort_keys=sort_keys).encode()


def body_check(allowed, chosen):
    if not allowed or any(not values for values in allowed.values()):
        return "reject"
    known = {key for key in allowed if chosen.get(key) is not None}
    if any(chosen[key] not in allowed[key] for key in known):
        return "reject"
    return "admit" if known == allowed.keys() else "unknown"


def obligations(public, provider, body):
    inclusion = public and provider and not any(not value for value in provider.values()) and all(
        key in provider and provider[key] <= allowed for key, allowed in public.items())
    return {"signature": "admit", "direct-public-body": body_check(public, body),
            "separate-body-and-refinement": body_check(provider, body) if inclusion else "reject"}


def finite(data, archived):
    atoms = {key: compact(record, True) for key, record in data["observations"].items()}
    assert len(set(atoms.values())) == len(atoms)
    contracts = {name: {point: {atoms[outcome] for outcome in outcomes} for point, outcomes in rows.items()}
                 for name, rows in data["contracts"].items()}
    counts = {mode: Counter() for mode in MODES}
    stronger_refusals = []
    for case, found in zip(data["cases"], archived["decisions"], strict=True):
        body = {point: atoms.get(outcome) for point, outcome in data["bodies"][case["body"]].items()}
        verdicts = obligations(contracts[case["public"]], contracts[case["provided"]], body) if case["signature"] else {
            mode: "reject" for mode in MODES}
        assert found == {"case": case["name"], **verdicts}
        assert list(verdicts.values()) == case["expected"]
        for mode, verdict in verdicts.items():
            counts[mode][verdict] += 1
        if verdicts[MODES[1]] == "admit" and verdicts[MODES[2]] == "reject":
            stronger_refusals.append(case["name"])
    assert all(counts[mode] == {key: value for key, value in archived["outcome_counts"][mode].items() if value}
               for mode in MODES)
    assert len(stronger_refusals) == 5
    return {"verdicts": len(data["cases"]) * len(MODES), "counts": counts, "stronger_refusals": stronger_refusals}


def spg(data):
    primary = lambda n: (n + 1, ("first", "last"))
    alternate = lambda n: (n + 2, ("first", "last"))
    behavior = {"primary": primary, "alternate": alternate, "reordered": lambda n: (n + 1, ("last", "first")),
                "omitted": lambda n: (n + 1, ("first",))}
    rows = {row["case"]: row for row in data["cases"]}
    counts = Counter()
    for row in rows.values():
        choice = row["operation_binding_provider"] if row["call_mode"] == "op" else "primary"
        assert row["called_provider"] == choice
        observed = {str(n): behavior[choice](n) if row["fuel"] > 1 else None for n in range(3)}
        assert row["observations"] == json.loads(compact(observed))
        public = {str(n): {primary(n), alternate(n)} for n in range(3)}
        provided = {str(n): {primary(n)} for n in range(3)} if row["provided_contract"] == "primary" else public
        assert row["verdicts"] == obligations(public, provided, observed)
        assert row["source_surfaces_matched"]
        for result in observed.values():
            counts["completed" if result is not None else "unobserved"] += 2
    original, rebound, stale, direct = (rows[name] for name in ("base-operation", "rebound-operation",
                                                               "rebound-operation-stale-provider-contract",
                                                               "rebound-direct"))
    assert original["entry"] == rebound["entry"] == stale["entry"]
    assert original["binding"] != rebound["binding"] == stale["binding"] == direct["binding"]
    assert original["called_implementation"] == direct["called_implementation"] != rebound["called_implementation"]
    assert rebound["observations"] == stale["observations"] and rebound["verdicts"] != stale["verdicts"]
    return {"source_surfaces": 2, "observations": counts, "verdicts": len(rows) * len(MODES),
            "stable_caller": original["entry"], "bindings": [original["binding"], rebound["binding"]]}


def generated(data):
    good = {"state": "committed", "effect": ["reserve", "publish"], "authority": "scoped",
            "ownership": "returned", "progress": 1, "resource": 2}
    fail = {"state": "open", "effect": ["publish", "reserve"], "authority": "foreign",
            "ownership": "lost", "progress": 3, "resource": 5}
    domain = ["first", "retry"]
    profiles = {"exact": (good, good, domain, domain), "coverage-gap": (good, good, domain, domain),
                "domain-gap": (good, good, ["first"], domain), "public-empty": (good, good, domain, []),
                "unsupported": (None, None, domain, domain)}
    identity = lambda label, rows: sha256(compact([label, rows], True)).hexdigest()
    seen, admitted, dispositions = set(), 0, Counter()
    for row in data["obligations"]:
        prop, profile = row["property"], row["profile"]
        assert (prop, profile) not in seen
        seen.add((prop, profile))
        wrong = good | {prop: fail[prop]}
        alternatives = profiles | {"body-fault": (good, wrong, domain, domain),
                                   "refinement-fault": (wrong, wrong, domain, domain)}
        provided, retry, provider_set, public_set = alternatives[profile]
        body = {"first": provided} if profile == "coverage-gap" else {"first": provided, "retry": retry}
        body_id = identity("body", body)
        provider_id, public_id = identity("provider", [provided, provider_set]), identity("public", [good, public_set])
        assert [row[k] for k in ("body_subject", "provider_subject", "public_subject")] == [body_id, provider_id, public_id]
        assert row["body_key"] == identity("body-correctness", [body_id, provider_id, prop, "finite-model/1"])
        assert row["refinement_key"] == identity("refinement", [provider_id, public_id, prop, "finite-model/1"])
        def within(a, b):
            return a[prop] <= b[prop] if isinstance(b[prop], int) else a[prop] == b[prop]
        if provided is None:
            result = ["unknown", "unknown"]
        else:
            body_result = ("refuted-coverage" if set(provider_set) - body.keys() else
                           "verified" if all(within(body[k], provided) for k in provider_set) else "refuted")
            refinement = ("infeasible-scope" if not public_set else
                          "refuted-coverage" if set(public_set) - set(provider_set) else
                          "verified" if within(provided, good) else "refuted")
            result = [body_result, refinement]
        assert row["verdicts"] == result
        assert row["admitted"] == (result == ["verified", "verified"])
        admitted += row["admitted"]
        dispositions.update(result)
    assert seen == set(product(good, (*profiles, "body-fault", "refinement-fault")))
    assert data["checks"] == sum(dispositions.values()) and data["admitted_property_pairs"] == admitted
    return {"admitted_property_pairs": admitted, "obligation_pairs": len(seen), "dispositions": dispositions}


def i64(data, kernel, digest):
    lower, upper = -(1 << 63), (1 << 63) - 1
    assert digest == kernel["native_archive_sha256"]
    expected_counts = Counter()
    metrics = {}
    domains = set()
    for route in data["metrics"]:
        rows = [row for row in data["observations"] if row["policy"] == route]
        groups = Counter()
        output = Counter()
        domain = {int(row["input"]) for row in rows}
        assert len(rows) == len(domain) == data["distinct_values"]
        domains.add(frozenset(domain))
        for row in rows:
            source = int(row["input"])
            node = row["node"]
            wire = row["wire"].encode()
            field = {"text": str(source), "hex": (source % (1 << 64)).to_bytes(8, "big").hex()}
            expected_wire = compact({"codec": {"text": "decimal", "hex": "hex"}.get(route, "number"), "value": field.get(route, source)})
            assert wire == expected_wire and sha256(wire).hexdigest() == row["wire_sha256"]
            assert row["expected_identity"] == sha256(b"rt05-i64/1\0" + source.to_bytes(8, "big", signed=True)).hexdigest()
            # Decimal-to-binary64 rounding here uses the host's IEEE arithmetic as a separate evaluator.
            expected = int(float(source)) if route == "number" else source
            if route == "safe_number":
                admitted = abs(source) <= (1 << 53) - 1
            else:
                admitted = lower <= expected <= upper
            assert (node["status"] == "accepted") == admitted
            output["wire_bytes"] += len(wire)
            if admitted:
                want = expected.to_bytes(8, "big", signed=True)
                assert int.from_bytes(want, "big", signed=True) == expected
                assert node["decimal"] == str(expected) and node["semantic"] == sha256(b"rt05-i64/1\0" + want).hexdigest()
                groups[expected] += 1
                output["accepted"] += 1
                output["wrong_values"] += source != expected
        output["accepted_controls"] = sum(row["policy"] == route and row["node"]["status"] == "accepted"
                                          for row in data["controls"])
        output["merged_distinct_pairs"] = sum(comb(n, 2) for n in groups.values())
        metrics[route] = {k: output[k] for k in data["metrics"][route]}
        expected_counts[route] = len(rows)
    assert len(domains) == 1
    assert set(kernel["archive_equalities"]) == {str(n) for n in range(len(next(iter(domains))))}
    assert metrics == data["metrics"]
    assert {key for key, root in data["adapter_snapshots"].items() if root == data["baseline_snapshot"]} == {
        "lexeme", "text", "hex"}
    return {"metrics": metrics, "input_counts": expected_counts, "matching_snapshot": data["baseline_snapshot"],
            "kernel_archive_equalities": len(kernel["archive_equalities"])}


def typed(term, binary):
    kind, value = term
    if kind == "int":
        assert str(int(value)) == value
        value = int(value) if binary else value
    if kind == "map":
        assert len({key.encode() for key, _ in value}) == len(value)
        value = [[key, typed(item, binary)] for key, item in sorted(value, key=lambda kv: kv[0].encode())]
    if kind == "list":
        value = [typed(item, binary) for item in value]
    return [kind, value]


def cbor_head(major, size):
    if size < 24:
        return bytes([major * 32 + size])
    width = next(width for width in (1, 2, 4, 8) if size < 256 ** width)
    return bytes([major * 32 + 24 + (width.bit_length() - 1)]) + size.to_bytes(width, "big")


def cbor(value):
    if type(value) is bool:
        return b"\xf5" if value else b"\xf4"
    if type(value) is int:
        magnitude = value if value >= 0 else -value - 1
        if magnitude < 1 << 64:
            return cbor_head(int(value < 0), magnitude)
        payload = magnitude.to_bytes((magnitude.bit_length() + 7) // 8, "big")
        return cbor_head(6, 2 + int(value < 0)) + cbor_head(2, len(payload)) + payload
    if type(value) is str:
        payload = value.encode()
        return cbor_head(3, len(payload)) + payload
    assert type(value) is list
    return cbor_head(4, len(value)) + b"".join(map(cbor, value))


def parse_cbor(wire):
    """Decode the archived finite subset with full-consumption checking."""
    def at(offset):
        item = wire[offset]
        major, argument = divmod(item, 32)
        offset += 1
        if argument >= 24:
            if argument > 27:
                raise ValueError("unsupported additional information")
            width = 1 << (argument - 24)
            argument = int.from_bytes(wire[offset:offset + width], "big")
            offset += width
        if major in (0, 1):
            return (argument if major == 0 else -argument - 1), offset
        if major in (2, 3):
            payload = wire[offset:offset + argument]
            if len(payload) != argument:
                raise ValueError("short string")
            return (payload if major == 2 else payload.decode()), offset + argument
        if major == 4:
            result = []
            for _ in range(argument):
                child, offset = at(offset)
                result.append(child)
            return result, offset
        if major == 6 and argument in (2, 3):
            value, offset = at(offset)
            if type(value) is not bytes:
                raise ValueError("bignum representation")
            magnitude = int.from_bytes(value, "big")
            return (magnitude if argument == 2 else -magnitude - 1), offset
        if major == 7 and argument in (20, 21):
            return argument == 21, offset
        raise ValueError("out-of-scope field")
    value, end = at(0)
    if end != len(wire):
        raise ValueError("trailing or truncated content")
    return value


def decimal_term(term):
    """Recover the logical carrier using the declared tag and exact decoded type."""
    kind, value = term
    if kind == "int":
        if type(value) is not int:
            raise ValueError("non-integer field")
        return [kind, str(value)]
    if kind == "map":
        return [kind, [[key, decimal_term(child)] for key, child in value]]
    if kind == "list":
        return [kind, [decimal_term(child) for child in value]]
    return [kind, value]


def cbor_admit(wire, domain):
    decoded = parse_cbor(wire)
    if decoded[:2] != ["llmlang.identity-cbor/1", domain]:
        raise ValueError("wrong envelope")
    try:
        candidate = typed(decimal_term(decoded[2]), True)
    except AssertionError as error:
        raise ValueError("invalid typed value") from error
    if cbor([*decoded[:2], candidate]) != wire:
        raise ValueError("non-canonical exact bytes")
    return decimal_term(candidate)


def cbor_vectors(data):
    bytes_by_profile = Counter()
    map_encodings = set()
    list_encodings = set()
    for item in data["vectors"]:
        domain, source = item["input"]
        expected = {"legacy": compact(["llmlang.identity-fixture/1", domain, typed(source, False)]),
                    "cbor": cbor(["llmlang.identity-cbor/1", domain, typed(source, True)])}
        for profile, wire in expected.items():
            assert wire == bytes.fromhex(item[profile]["hex"])
            bytes_by_profile[profile] += len(wire)
        if source[0] == "map":
            map_encodings.add(tuple(expected.values()))
        if source[0] == "list":
            list_encodings.add(tuple(expected.values()))
        assert expected["legacy"] != expected["cbor"]
        assert json.loads(expected["legacy"])[2] == cbor_admit(expected["cbor"], domain) == typed(source, False)
    assert len(map_encodings) == 1 and len(list_encodings) == 2
    refusals = 0
    for name, row in data["rejected"].items():
        wire = bytes.fromhex(row["wire_hex"])
        if name == "legacy-newline":
            assert compact(json.loads(wire)) != wire
        else:
            try:
                cbor_admit(wire, "operation")
            except ValueError:
                pass
            else:
                raise AssertionError(name)
        refusals += 1
    return {"cases": len(data["vectors"]), "bytes_by_profile": bytes_by_profile, "refusals": refusals,
            "relative_cbor_bytes": str(Fraction(bytes_by_profile["cbor"], bytes_by_profile["legacy"])),
            "ordered_lists": len(list_encodings), "map_permutation_distinct_pairs": len(map_encodings)}


def edge_reuse(data):
    """Recompute all archived projection decisions from explicit identities and observations."""
    tally = {name: {scope: dict.fromkeys(counters, 0) for scope, counters in scopes.items()}
             for name, scopes in data["comparisons"].items()}
    pairs = 0
    for a, b in combinations(data["cases"], 2):
        pairs += 1
        for mode, keys in a["keys"].items():
            for action, key in keys.items():
                same_key = key == b["keys"][mode][action]
                same_output = a["expected"][action] == b["expected"][action]
                status = ("valid_reuse" if same_output else "invalid_reuse") if same_key else (
                    "missed_reuse" if same_output else None)
                if status is not None:
                    tally[mode][action][status] += 1
    assert data["case_count"] == len(data["cases"]) and data["pair_count"] == pairs
    assert tally == data["comparisons"]
    return {"pairs": pairs, "counts": tally}


def action_closures(data):
    """Derive independently the store's finite equality partitions from consumed coordinates."""
    actions = ("execution", "verification", "source_audit")
    profiles = tuple(product((0, 1), repeat=7))
    cases = []
    for helper, literal, note, text, bound, verifier, uses_note in profiles:
        runtime = (helper, literal, note if uses_note else None)
        typed = (runtime, (runtime, bound, verifier), (runtime, text, note))
        keys = {"typed": typed, "full_snapshot": (typed,) * 3, "runtime_only": (runtime,) * 3,
                "skip_consumed_note": ((helper, literal, uses_note),) * 3}
        cases.append((typed, keys))
    total, transcript = 0, sha256()
    counts = {k: {a: Counter() for a in actions} for k in cases[0][1]}
    for (i, (x, left)), (j, (y, right)) in combinations(enumerate(cases), 2):
        total += 1
        for mode, keys in left.items():
            for index, action in enumerate(actions):
                matches = x[index] == y[index]
                reused = keys[index] == right[mode][index]
                disposition = ("safe" if matches else "stale") if reused else ("missed_safe" if matches else "different")
                counts[mode][action][disposition] += 1
                transcript.update(f"{i},{j},{mode},{action},{disposition}\n".encode())
    assert counts == data["counts"] and transcript.hexdigest() == data["ordered_rows_sha256"]
    assert len(profiles) == data["profiles"] and total == data["pairs"]
    return {"profiles": len(profiles), "pairs": total, "counts": counts, "ordered_rows_sha256": transcript.hexdigest()}


def export_matrix(data):
    coordinates = ("exact", "absent", "other-operation", "other-scope", "other-abi")
    admitted = {"direct": {("caller-pinned", choice) for choice in coordinates},
                "operation": {(who, choice) for who in ("caller-pinned", "other") for choice in ("exact", "other-abi")},
                "foreign": {(who, "exact") for who in ("caller-pinned", "other")}}
    total = list(product(("caller-pinned", "other"), coordinates, (True, False)))
    counts = {}
    for mode, cases in admitted.items():
        bound = sum(scope and (who, choice) in cases for who, choice, scope in total)
        counts[mode] = {"bound": bound, "pending": len(total) - bound}
    assert counts == data["bindings"]
    assert data["scope"] == {"exact": 4, "absent": 16}
    return {"scoped_lookup": data["scope"], "calls": len(total) * len(counts), "bindings": counts,
            "operation_outcome_without_foreign_abi": "bound"}
