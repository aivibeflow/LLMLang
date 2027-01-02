"""Compare published JSON identity bytes with independent deterministic CBOR encoders."""

import hashlib
from importlib.metadata import version
from itertools import permutations, product
import json
from pathlib import Path
import platform
import subprocess
import sys

import cbor2

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PRIOR = HERE.parents[1] / "PROTOTYPES/IDENTITY-BYTES-01"
BASELINE = "9176a0144c43833b77511af6c1c71bdcea6d6797"
HEADER = "llmlang.identity-cbor/1"
LEGACY = "llmlang.identity-fixture/1"
sys.path.insert(0, str(PRIOR))
from compare import DOMAINS, node_results, normalize, python_result


def vectors():
    """Generate width boundaries and a retained Unicode and ordering corpus."""
    widths = (24, 256, 65536, 2**32, 2**53, 2**63, 2**64, 2**128)
    integers = {0, 1, -1}
    for boundary in widths:
        integers.update(range(boundary - 1, boundary + 2))
        integers.update(range(-boundary - 2, -boundary + 1))
    atoms = [["int", str(value)] for value in sorted(integers)]
    atoms += [["text", value] for value in ("", "é", "e\u0301", "\u2028", "\x00\n\b", "\uffff", "\U00010000", '"\\')]
    atoms += [["bool", True], ["bool", False]]
    rows = [["\U00010000", ["int", "1"]], ["\uffff", ["text", "2"]],
            ["e\u0301", ["list", [["bool", False], ["int", str(2**128)]]]]]
    return (
        list(product(sorted(DOMAINS), atoms))
        + [("class", ["map", list(order)]) for order in permutations(rows)]
        + [("class", ["list", atoms[:3]]), ("class", ["list", list(reversed(atoms[:3]))])]
    )


def transcode(term, parse_integer):
    """Preserve normalized structure and change only the integer carrier."""
    kind, value = term
    if kind == "int":
        if parse_integer and type(value) is str:
            return [kind, int(value)]
        if not parse_integer and type(value) is int:
            return [kind, str(value)]
        raise ValueError("wrong integer carrier")
    if kind == "list":
        return [kind, [transcode(child, parse_integer) for child in value]]
    if kind == "map":
        return [kind, [[key, transcode(child, parse_integer)] for key, child in value]]
    return [kind, value]


def admit_cbor(wire, expected_domain):
    """Check typed content and require canonical bytes and the named domain."""
    envelope = cbor2.loads(wire)
    if not isinstance(envelope, list) or len(envelope) != 3 or envelope[:2] != [HEADER, expected_domain]:
        raise ValueError("wrong envelope or domain")
    normalized = normalize(transcode(envelope[2], False))
    if cbor2.dumps([HEADER, expected_domain, transcode(normalized, True)], canonical=True) != wire:
        raise ValueError("noncanonical CBOR representation")
    return normalized


def admit_legacy(wire, expected_domain):
    """Require the preserved legacy preimage before migration."""
    envelope = json.loads(wire)
    if not isinstance(envelope, list) or len(envelope) != 3 or envelope[:2] != [LEGACY, expected_domain]:
        raise ValueError("wrong legacy domain")
    record = (expected_domain, envelope[2])
    expected = python_result(record)
    if expected is None or expected[0].encode("utf-8") != wire:
        raise ValueError("noncanonical legacy representation")
    return normalize(envelope[2])


def digests(wire):
    """Record complete test vectors for two separate locator algorithms."""
    return {"hex": wire.hex(), "sha256": hashlib.sha256(wire).hexdigest(), "sha512": hashlib.sha512(wire).hexdigest()}


def negative_cases():
    """Refuse exact bytes that are invalid or semantically outside the fixture."""
    term_prefix = cbor2.dumps([HEADER, "operation"], canonical=True)
    prefix = b"\x83" + term_prefix[1:] + b"\x82\x63int"
    root = prefix + b"\x01"
    bad = {
        "overwide-integer": prefix + b"\x18\x01",
        "redundant-bignum": prefix + b"\xc2\x41\x01",
        "integer-as-boolean": prefix + b"\xf5",
        "indefinite-envelope": b"\x9f" + root[1:] + b"\xff",
        "trailing-item": root + b"\x00",
        "wrong-domain": cbor2.dumps([HEADER, "proof", ["int", 1]], canonical=True),
        "wrong-version": cbor2.dumps([LEGACY, "operation", ["int", 1]], canonical=True),
        "duplicate-pair": cbor2.dumps([HEADER, "operation", ["map", [["x", ["int", 1]], ["x", ["int", 2]]]]]),
        "unsorted-pairs": cbor2.dumps([HEADER, "operation", ["map", [["z", ["int", 1]], ["a", ["int", 2]]]]]),
    }
    if admit_cbor(root, "operation") != ["int", "1"]:
        raise ValueError("canonical control did not round-trip")
    results = {}
    for name, wire in bad.items():
        try:
            admit_cbor(wire, "operation")
        except (ValueError, TypeError) as exc:
            results[name] = {"wire_hex": wire.hex(), "outcome": str(exc)}
        else:
            raise ValueError(f"admitted invalid control: {name}")
    legacy = python_result(("operation", ["int", "1"]))[0].encode()
    try:
        admit_legacy(legacy + b"\n", "operation")
    except ValueError as exc:
        results["legacy-newline"] = {"wire_hex": (legacy + b"\n").hex(), "outcome": str(exc)}
    else:
        raise ValueError("admitted noncanonical legacy control")
    return results


def run():
    """Build and independently compare exact bytes and typed migration vectors."""
    for name in ("compare.py", "encode.mjs"):
        path = PRIOR / name
        pinned = subprocess.check_output(["git", "show", f"{BASELINE}:{path.relative_to(ROOT)}"], cwd=ROOT, timeout=30)
        if pinned != path.read_bytes():
            raise ValueError(f"prior fixture changed: {name}")
    cases = vectors()
    normalized = [(domain, normalize(term)) for domain, term in cases]
    node_cbor = subprocess.run(
        ["node", HERE / "encode.mjs"], input="\n".join(map(json.dumps, normalized)) + "\n",
        text=True, encoding="utf-8", capture_output=True, check=True, timeout=30,
    )
    node_records = list(map(json.loads, node_cbor.stdout.splitlines()))
    legacy_records = node_results(cases)
    rows = []
    for record, legacy_node, binary_node in zip(cases, legacy_records, node_records, strict=True):
        domain, _ = record
        legacy_python = python_result(record)
        if legacy_python != legacy_node:
            raise ValueError(f"legacy encoding disagrees: {record}")
        old = legacy_python[0].encode()
        typed = admit_legacy(old, domain)
        new = cbor2.dumps([HEADER, domain, transcode(typed, True)], canonical=True)
        binary = digests(new)
        if binary != binary_node or admit_cbor(new, domain) != typed:
            raise ValueError(f"CBOR encoding disagrees: {record}")
        if python_result((domain, admit_cbor(new, domain)))[0].encode() != old:
            raise ValueError(f"migrated value changed: {record}")
        rows.append({"input": record, "legacy": digests(old), "cbor": binary})
    return {
        "source": BASELINE, "python": platform.python_version(), "cbor2": version("cbor2"),
        "node": subprocess.check_output(["node", "--version"], text=True, timeout=15).strip(),
        "fixture_sha256": {path.relative_to(ROOT).as_posix(): hashlib.sha256(path.read_bytes()).hexdigest() for path in (
            HERE / "encode.mjs", Path(__file__), PRIOR / "compare.py", PRIOR / "encode.mjs",
        )},
        "vectors": rows, "rejected": negative_cases(),
    }


if __name__ == "__main__":
    print(json.dumps(run(), indent=2, sort_keys=True, ensure_ascii=True))
