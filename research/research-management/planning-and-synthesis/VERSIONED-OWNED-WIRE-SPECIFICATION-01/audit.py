"""Derive the bounded wire and ownership specification independently of either consumer."""

import argparse
from collections import Counter
import gzip
from hashlib import sha256
from itertools import product
import json
from pathlib import Path


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
DEMANDS = PROTOCOL["projection_demands"]
AXES = ("provider", "request", "token", "transport", "policy")
RELEASE = bytes(PROTOCOL["wire"]["released"])
DENIAL = bytes(PROTOCOL["wire"]["denied"])
KNOWN = {RELEASE: "released", DENIAL: "denied"}


def source_roles():
    """Retain separate exact historical Rust source compatibility evidence."""
    path = ROOT / PROTOCOL["previous_source_evidence"]
    content = path.read_bytes()
    prior = json.loads(content)
    expected = {"closed-v1": "admitted", "closed-v2": "E0004", "open-v1": "E0004", "open-v2": "E0004"}
    observed = {}
    for mode, verdict in expected.items():
        column = [prior["profiles"][f"{mode}-O{level}"]["exhaustive-old"]["compile"] for level in (0, 3)]
        assert column == [verdict, verdict]
        observed[mode] = column
    assert (prior["compile_cases"], prior["native_links"], prior["native_observations"]) == (40, 24, 6144)
    return {"bytes": len(content), "sha256": sha256(content).hexdigest()}, observed


def model(key):
    """Construct the expected observation from packet and owner-state constraints."""
    provider, request, token, transport, policy = key
    deferred = (provider, request) == (2, "defer")
    if deferred:
        original = bytes([3, 1, 9]) + token.to_bytes(2, "little")
    else:
        original = RELEASE if request == "released" else DENIAL
    offered = {
        "identity": original,
        "truncated": original[:4],
        "replace_denied": DENIAL,
        "flip_token": original[:-1] + bytes([original[-1] ^ 1]),
        "next_tag": bytes([4]) + original[1:],
        "reserved_flag": original[:1] + bytes([128]) + original[2:],
    }[transport]

    result = None
    forwarded = "-"
    call, actual_token, held = -1, 0, deferred
    if len(offered) != 5:
        result = "invalid_width"
    elif offered[1] not in PROTOCOL["wire"]["local_flags"]:
        result = "invalid_flags"
    elif offered in KNOWN:
        result = KNOWN[offered]
    elif offered[0] in (1, 2):
        result = "invalid_known_shape"
    else:
        if policy in ("handoff", "relay"):
            forwarded = offered.hex()
        if policy in ("current", "handoff") and offered[:3] == bytes([3, 1, 9]):
            actual_token = int.from_bytes(offered[3:5], "little")
            assert actual_token > 0 and deferred
            held = actual_token != token
            call = 6 if held else 0
            result = "wrong_token" if held else "settled_deferred"
        elif policy == "relay":
            result = "opaque_relay"
        elif policy == "collapse":
            result = "fallback_denied"
        else:
            result = "unsupported_tag"
    return {
        **dict(zip(AXES, key, strict=True)),
        "original": original.hex(), "received": offered.hex(), "forwarded": forwarded,
        "result": result, "settlement": call, "settled_token": actual_token,
        "owner_before": int(deferred), "owner_after": int(held),
        "cleanup": 0 if held else -1, "owner_after_recovery": 0,
    }


def violations(row):
    """Separate complete discharge from exact relay before independent fixture cleanup."""
    raw, actual = row["original"], row["received"]
    deferred = row["owner_before"] == 1
    exact_result = "settled_deferred" if deferred else KNOWN[bytes.fromhex(raw)]
    return {
        DEMANDS[0]: [reason for test, reason in (
            (raw == actual, "changed_packet"),
            (row["result"] == exact_result, "different_disposition"),
            (row["owner_after"] == 0, "retained_owner"),
            (not deferred or (row["settlement"] == 0 and row["settled_token"] == row["token"]),
             "exact_settlement_absent"),
        ) if not test],
        DEMANDS[1]: [reason for test, reason in (
            (deferred, "no_original_owner"),
            (row["result"] == "opaque_relay" and row["forwarded"] == raw, "exact_relay_absent"),
            (row["owner_after"] == 1, "no_retained_owner"),
        ) if not test],
    }


def independent_admissions():
    """Compute allowed cells directly from the candidate constraints, without raw rows."""
    release = {(provider, "released") for provider in (1, 2)}
    deny = {(1, "defer"), (1, "denied"), (2, "denied")}
    tokens = PROTOCOL["wire"]["tokens"]
    policies = PROTOCOL["policies"]
    discharge = {(provider, request, token, "identity", policy)
                 for (provider, request), token, policy in product(release | deny, tokens, policies)}
    discharge |= {(provider, request, token, "replace_denied", policy)
                  for (provider, request), token, policy in product(deny, tokens, policies)}
    discharge |= {(2, "defer", token, "identity", policy)
                  for token, policy in product(tokens, ("current", "handoff"))}
    relay = {(2, "defer", token, "identity", "relay") for token in tokens}
    return dict(zip(DEMANDS, (discharge, relay), strict=True))


def audit(raw):
    """Match every real trace and validate explicit admissions by an independent construction."""
    prior, source = source_roles()
    assert raw["prior_source_evidence"] == prior
    assert raw["baseline"] == PROTOCOL["baseline"]
    assert raw["protocol_sha256"] == sha256((HERE / "protocol.json").read_bytes()).hexdigest()
    assert raw["missing_library"] == {"exit": 127, "soname": "libowned_wire_fixture.so", "stdout_bytes": 0}
    assert raw["artifacts"]["providers"]["1"] != raw["artifacts"]["providers"]["2"]
    assert raw["artifacts"]["exports"]["1"] == raw["artifacts"]["exports"]["2"]
    candidates = list(product(PROTOCOL["providers"], PROTOCOL["requests"], PROTOCOL["wire"]["tokens"],
                              PROTOCOL["transports"], PROTOCOL["policies"]))
    subgroups, reasons, hits = {}, {demand: Counter() for demand in DEMANDS}, {demand: set() for demand in DEMANDS}
    classifications, statuses, ownership = [], Counter(), Counter()
    for expected, row in zip(candidates, raw["rows"], strict=True):
        assert row == model(expected), (expected, row, model(expected))
        flags = violations(row)
        classifications.append({"cell": expected, "without_support": flags})
        for demand, failures in flags.items():
            if not failures:
                hits[demand].add(expected)
            reasons[demand].update(failures)
        provider, request, _, transport, policy = expected
        group = subgroups.setdefault(f"v{provider}/{request}/{transport}/{policy}", {})
        assert row["result"] == group.setdefault("result", row["result"])
        group["owner_state"] = [row["owner_before"], row["owner_after"], row["owner_after_recovery"]]
        group["cells"] = group.get("cells", 0) + 1
        statuses[row["result"]] += 1
        if row["owner_before"]:
            ownership["owner_present_before_consumer"] += 1
            if row["owner_after"]:
                ownership["retained_after_consumer"] += 1
                if row["result"] in ("denied", "fallback_denied"):
                    ownership["denial_like_with_retained_owner"] += 1
            else:
                ownership["closed_by_consumer"] += 1
            if row["settlement"] == 6:
                ownership["wrong_token_refused"] += 1
            if row["cleanup"] == 0:
                ownership["separate_exact_recovery"] += 1
    assert hits == independent_admissions()
    return {
        "rows": len(candidates),
        "demand_checks": len(candidates) * len(DEMANDS),
        "admitted": {demand: len(hits[demand]) for demand in DEMANDS},
        "excluded": {demand: len(candidates) - len(hits[demand]) for demand in DEMANDS},
        "exclusion_reasons_overlap": {demand: dict(reasons[demand]) for demand in DEMANDS},
        "outcomes": dict(statuses),
        "physical_ownership": dict(ownership),
        "previous_rust_exhaustive_old_compile": source,
        "grouped_outcomes": subgroups,
        "classes": classifications,
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("receipt", type=Path)
    args = parser.parse_args()
    body = args.receipt.read_bytes()
    if args.receipt.suffix == ".gz":
        body = gzip.decompress(body)
    print(json.dumps(audit(json.loads(body)), indent=2, sort_keys=True))
