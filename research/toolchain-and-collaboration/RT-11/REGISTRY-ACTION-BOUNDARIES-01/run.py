"""Compare exact registry, edition and proof action inputs through the real Toolchain."""

import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import platform
import runpy
import shutil
import sys
from tempfile import TemporaryDirectory
import tomllib

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
FIXTURE = ROOT / "research/semantic-representation/RT-06/SERVER-CALL-REPLAY-01/run.py"
REGISTRY = ROOT / "language-components.toml"
REGISTRY_IMPL = ROOT / "draft/src/library/language_version.rs"
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from mcp_e2e import server, shutdown_suite_daemons
from verification_reuse_target import check_public_contract_rebind, check_scalar_verification_reuse


def digest(blob):
    """Return the exact SHA-256 of the candidate bytes."""
    return sha256(blob).hexdigest()


def encode_registry(values):
    """Reproduce the registry hash domain and length-prefixed coordinate names."""
    out = bytearray(b"LLMLANG\0language-component-registry\0")
    for value in values:
        raw = value.encode("utf-8")
        out.extend(len(raw).to_bytes(4, "big"))
        out.extend(raw)
    return digest(out)


def append_only(original, candidate):
    """Require the exact established order and no duplicate coordinates."""
    return candidate[:len(original)] == original and len(candidate) == len(set(candidate))


def manifest_checks(binary, root, components):
    """Use one exact published package to test production registry and edition admission."""
    api = runpy.run_path(str(FIXTURE))
    with server(binary, root / "produce") as client:
        baseline, keys = api["apply_first"](client)
        committed, _ = api["snapshot"](client, baseline, keys, "registry-fixture")
    shutdown_suite_daemons()
    package = Path(committed["package_path"])
    original = json.loads((package / "manifest.json").read_text())
    registry = encode_registry(components)
    assert original["language_component_registry_digest"] == registry
    extended = (*components, "experimental_layout")
    reordered = (components[1], components[0], *components[2:])
    assert append_only(components, extended) and not append_only(components, reordered)
    assert not append_only(components, (*components, components[0]))

    variations = {
        "current_manifest": ({}, True),
        "different_registry_same_edition": ({"language_component_registry_digest": encode_registry(extended)}, False),
        "reordered_registry_same_edition": ({"language_component_registry_digest": encode_registry(reordered)}, False),
        "same_registry_but_unrecognized_edition": ({"language_version": "9.9.9.9.9"}, False),
    }
    results = {}
    for name, (changes, admitted) in variations.items():
        copy = root / f"archive-{name}"
        shutil.copytree(package, copy)
        (copy / "manifest.json").write_text(json.dumps(original | changes))
        with server(binary, root / f"consume-{name}") as client:
            receipt = client.call("import_package", {"path": str(copy)}, succeeds=admitted)
            if admitted:
                assert receipt["snapshot_id"] == committed["snapshot_id"], receipt
                results[name] = {"admitted": True}
            else:
                assert receipt["code"] == "ValidationFailed", receipt
                message = receipt["message"]
                if "language_component_registry_digest" in changes:
                    assert "unknown language component registry digest" in message, receipt
                else:
                    assert "language_version" in message, receipt
                results[name] = {"admitted": False, "error": message}
        shutdown_suite_daemons()
    return {"coordinates": components, "registry_digest": registry, "results": results,
            "append_candidate_digest": encode_registry(extended), "reordered_digest": encode_registry(reordered)}


def action_keys(registry, binary):
    """Check candidate cache keys under typed input changes one coordinate at a time."""
    baseline = {"action": "verify", "registry": registry["registry_digest"], "edition": "2.5.8.1.1",
                "toolchain_subject": digest(binary.read_bytes()), "exact_closure": "fixture-complete",
                "proof_premises": "fixture-v1"}

    def key(action):
        return digest(json.dumps(action, sort_keys=True, separators=(",", ":")).encode())

    expected = key(baseline)
    trials = {
        "identical": baseline,
        "registry_append": baseline | {"registry": registry["append_candidate_digest"]},
        "different_edition": baseline | {"edition": "2.5.9.1.1"},
        "different_tool_subject": baseline | {"toolchain_subject": digest(b"test tool replacement")},
        "different_closure": baseline | {"exact_closure": "fixture-changed"},
        "different_premises": baseline | {"proof_premises": "fixture-v2"},
    }
    changed = {name: {"key": key(action), "matches_baseline": key(action) == expected}
               for name, action in trials.items()}
    assert {name for name, result in changed.items() if result["matches_baseline"]} == {"identical"}
    # A version string alone aliases every changed argument except the edition.
    aliased = sum(action["edition"] == baseline["edition"] for action in trials.values()) - 1
    assert aliased == 4
    return {"candidate_actions": changed, "version_only_unsafe_aliases": aliased}


def test_journal(binary, root):
    """Replay exact maintained checks and reduce timing journals to causal event counts."""
    root.mkdir()
    try:
        check_scalar_verification_reuse(binary, root)
        check_public_contract_rebind(binary, root / "floating")
    finally:
        shutdown_suite_daemons()
    journals = ("verification-events.jsonl", "floating.jsonl")
    counts = {}
    for name in journals:
        rows = [json.loads(line) for line in (root / name).read_text().splitlines()]
        groups = Counter((row["category"], row["step"], row["status"]) for row in rows)
        counts[name] = [{"category": category, "step": step, "status": status, "count": count}
                        for (category, step, status), count in sorted(groups.items())]
    return counts


def main():
    """Verify pinned inputs and record categorical binding and reuse results."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda arg: Path(arg).resolve(strict=True))
    args = parser.parse_args()
    coordinates = tuple(tomllib.loads(REGISTRY.read_text())["components"])
    with TemporaryDirectory(prefix="llmlang-registry-replay-") as scratch:
        root = Path(scratch)
        try:
            registry = manifest_checks(args.server, root, coordinates)
            journal = test_journal(args.server, root / "proof-replay")
        finally:
            shutdown_suite_daemons()
    inputs = (Path(__file__), REGISTRY, REGISTRY_IMPL, FIXTURE,
              ROOT / "draft/build/server/tests/verification_reuse_target.py")
    print(json.dumps({
        "python": platform.python_version(), "server_sha256": digest(args.server.read_bytes()),
        "source_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes()) for path in inputs},
        "manifest_checks": registry, "action_key_checks": action_keys(registry, args.server),
        "maintained_test_journal_counts": journal,
    }, indent=2))


if __name__ == "__main__":
    main()
