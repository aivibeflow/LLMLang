"""Rebuild exact stored scalar subjects and qualify versioned VIR admission."""

import argparse
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import platform
import runpy
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "beaa70a72a7b8875b91b0564d5f8104fea2878c0"
VIR = HERE.parent / "NATIVE-VIR-SPG-01"
SCALAR = HERE.parent / "SCALAR-BACKEND-CORRESPONDENCE-01/run.py"
CHECKED_DECODER = HERE.parent / "NATIVE-VIR-LEAN-DECODER-01/evidence.json"
RELATIONAL = ROOT / "research/formal-verification/RT-07/RESEARCH-SCENARIO-32-CANONICAL-TYPED-RELATIONAL-QUERY-IR.md"
PROFILE = {
    "language_version": "2.5.8.1.1",
    "numeric_profile": "checked-i64-scalar",
    "target": "linux-x86_64-sysv",
}


class Refused(ValueError):
    """Report that a requested binding yields no admitted VIR."""


def exact(path):
    """Require the exact earlier source, comparison and stored evidence inputs."""
    raw = path.read_bytes()
    assert raw == subprocess.check_output(["git", "show", f"{PIN}:{path.relative_to(ROOT)}"], cwd=ROOT)
    return raw


def canonical(value):
    """Compare typed content independently of key insertion order."""
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode()


def sha(raw):
    """Identify evidence bytes using the repository's selected digest algorithm."""
    return sha256(raw).hexdigest()


def unique(pairs):
    """Preserve unambiguous boundary fields by refusing duplicate JSON keys."""
    result = {}
    for key, value in pairs:
        if key in result:
            raise Refused("duplicate-field")
        result[key] = value
    return result


def admit(lower, authority, wire, issued_identity):
    """Admit only the exact typed projection of an independently supplied stored subject."""
    try:
        candidate = json.loads(wire, object_pairs_hook=unique)
    except (UnicodeError, json.JSONDecodeError) as failure:
        raise Refused("malformed") from failure
    if not isinstance(candidate, dict) or candidate.keys() != {"version", "binding", "program"}:
        raise Refused("envelope-shape")
    if candidate["version"] != "research-vir/1":
        raise Refused("version")
    binding = candidate["binding"]
    if not isinstance(binding, dict) or any(binding.get(key) != value for key, value in PROFILE.items()):
        raise Refused("profile")
    if canonical(binding) != canonical(authority):
        raise Refused("stored-subject")
    if sha(binding["source"].encode()) != binding["source_sha256"]:
        raise Refused("source-digest")
    try:
        revised = lower(binding["source"], binding["signature"])
    except ValueError as failure:
        raise Refused("unsupported-source") from failure
    if canonical(revised) != canonical(candidate["program"]):
        raise Refused("typed-projection")
    if sha(canonical(candidate)) != issued_identity:
        raise Refused("identity")
    return revised


def controls(lower, live):
    """Compare exact authority, typed structure, schema, profile and identity refusal controls."""
    selected = live["guarded"]["binding"]
    issued = live["guarded"]["identity"]
    authority = selected["binding"]
    cases = {}
    changes = {
        "version": (("version",), "research-vir/2", "version"),
        "target": (("binding", "target"), "other-target", "profile"),
        "arithmetic": (("binding", "numeric_profile"), "wrapping-i64-scalar", "profile"),
        "edition": (("binding", "language_version"), "2.5.8.1.2", "profile"),
        "source": (("binding", "source"), "{ return n; }", "stored-subject"),
        "signature": (("binding", "signature"), "(n: U64) -> U64", "stored-subject"),
        "implementation": (("binding", "identities", "f"), live["increment"]["binding"]["binding"]["identities"]["f"],
                           "stored-subject"),
        "public-interface": (("binding", "identities", "api"), live["increment"]["binding"]["binding"]["identities"]["api"],
                             "stored-subject"),
        "provided-contract": (("binding", "identities", "goal"), live["increment"]["binding"]["binding"]["identities"]["goal"],
                              "stored-subject"),
        "contract-ir": (("binding", "contract_ir_sha256"),
                        live["increment"]["binding"]["binding"]["contract_ir_sha256"], "stored-subject"),
        "domain": (("binding", "public_domain"), [-(1 << 63), (1 << 63) - 1], "stored-subject"),
        "range": (("program", "predicate", "range"), [0, 2], "typed-projection"),
        "wrong-branch": (("program", "no"), selected["program"]["yes"], "typed-projection"),
    }
    for name, (path, value, expected) in changes.items():
        mutated = deepcopy(selected)
        node = mutated
        for field in path[:-1]:
            node = node[field]
        assert canonical(node[path[-1]]) != canonical(value)
        node[path[-1]] = value
        raw = canonical(mutated)
        cases[name] = (raw, sha(raw), expected, authority)
    rejected = live["division"]["binding"]
    division = canonical({"version": selected["version"], "binding": rejected, "program": selected["program"]})
    bad_digest_authority = {**authority, "source_sha256": "0" * 64}
    bad_digest = canonical({**selected, "binding": bad_digest_authority})
    cases.update({
        "duplicate-field": (b'{"version":"research-vir/1",' + canonical(selected)[1:], issued, "duplicate-field", authority),
        "malformed": (canonical(selected)[:-1], issued, "malformed", authority),
        "missing-program": (canonical({"binding": authority, "version": selected["version"]}), issued, "envelope-shape", authority),
        "stale-identity": (canonical(selected), live["increment"]["identity"], "identity", authority),
        "unsupported-source": (division, sha(division), "unsupported-source", rejected),
        "inconsistent-source-digest": (bad_digest, sha(bad_digest), "source-digest", bad_digest_authority),
    })
    findings = {}
    for name, (wire, token, expected, subject) in cases.items():
        try:
            admit(lower, subject, wire, token)
        except Refused as refusal:
            assert str(refusal) == expected, (name, refusal, expected)
        else:
            raise AssertionError(name)
        findings[name] = {"refusal": expected, "input_sha256": sha(wire), "submitted_identity": token}
    return findings


def main():
    """Replay live source capture and cross-check independent prior proof evidence."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda raw: Path(raw).resolve(strict=True))
    args = parser.parse_args()
    paths = (VIR / "check.py", VIR / "evidence.json", SCALAR, CHECKED_DECODER, RELATIONAL)
    locked = {str(path.relative_to(ROOT)): sha(exact(path)) for path in paths}
    expected = json.loads((VIR / "evidence.json").read_bytes())
    assert sha(args.server.read_bytes()) == expected["tools_sha256"]["server"]
    producer, fixture = runpy.run_path(str(VIR / "check.py")), runpy.run_path(str(SCALAR))
    with TemporaryDirectory(prefix="llmlang-vir-binding-") as scratch:
        try:
            with fixture["server"](args.server, Path(scratch) / "server") as client:
                observed, _ = producer["source_checks"](client, fixture)
        finally:
            fixture["shutdown_suite_daemons"]()
    live = json.loads(canonical(observed))
    assert live == expected["subjects"]
    reference = json.loads(CHECKED_DECODER.read_bytes())
    for name, row in live.items():
        envelope = row["binding"]
        stored = envelope["binding"] if "identity" in row else envelope
        checked = reference["cases"][f"stored_{name}"]
        assert (stored["source"], stored["signature"]) == (checked["body"], checked["signature"])
        if "identity" in row:
            validated = admit(producer["lower"], stored, canonical(envelope), row["identity"])
            assert canonical(validated) == canonical(envelope["program"])
        else:
            assert checked["expected"] == "none" and row["source_legacy_status"] == "VERIFIED"
    print(json.dumps({
        "pin": PIN, "python": platform.python_version(), "profile": PROFILE, "input_sha256": locked,
        "server_sha256": expected["tools_sha256"]["server"],
        "verified_subjects": {name: row.get("identity") for name, row in live.items()},
        "native_observations": sum(sum(map(len, row.get("native_results", {}).values())) for row in live.values()),
        "refusals": controls(producer["lower"], live),
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
