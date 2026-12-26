"""Replay actual portable interface consumers across independent HTTP sessions."""
import argparse
from collections import Counter
from pathlib import Path
import os
import shutil
from unittest.mock import patch

from mcp_e2e import apply_request, scope
from join_bytes_target import BUILTIN
from stdlib_io_packages import (
    FIRST_BYTE, JOIN_BYTES_BODY, c_string_declarations, copy_bytes_declarations,
    first_byte_declarations, join_bytes_declarations, text_declarations,
)
from verification_same_store import lines, session

REQUEST = "request provider conditions"
DERIVE = "derive provider conditions"


def author(client, builtin, version, *, scan=FIRST_BYTE, join=JOIN_BYTES_BODY,
           target=None, remove_contract=False, rename=False, wrong_abi=False):
    workspace = client.call("create_package", {"name": "stdlib", "language_version": "2.5.8.1.1"})
    first = first_byte_declarations("stdlib", scan)
    if remove_contract:
        first[0]["rules"] = []
    if wrong_abi:
        first[1]["signature"] = first[1]["signature"].replace("needle: U8", "needle: U16")
    if rename:
        for row in (first[0]["rules"][0], first[1]):
            for field in ("signature", "canonical_body", "predicate"):
                if field in row:
                    row[field] = row[field].replace("needle", "search")
    if target:
        for op in first:
            if op["op"] in ("bind", "put_function"):
                op.update(target)
    operations = [
        dict(op="set_version", version=version, expected_version=None),
        dict(op="pin_dependency", name="builtin", version=builtin["version"], expected_version=None),
        *first, *copy_bytes_declarations(), *join_bytes_declarations(join),
        *text_declarations(), *c_string_declarations(),
    ]
    return client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, version, operations))


def run(binary, root, store, baseline, *, integrated=False):
    state, timing = root / "state", root / "events"
    root.mkdir(parents=True)
    results = {}

    def verify(label, workspace, starts, fresh, *, ok=True, expected_reason=None):
        timing.write_text("")
        reply = client.call("verify_workspace", scope(workspace))
        stats = reply["cache_stats"]
        report = reply["report"]
        counts = Counter(event["step"] for event in lines(timing))
        checks = report["report"]["sequence_checks"]
        print(store, label, counts[REQUEST], counts[DERIVE], stats, flush=True)
        assert report["ok"] is ok
        assert stats["direct_z3_checks_started"] == starts and stats["boogie_batches_started"] == 0
        if integrated:
            # Compare the wave 12 reader with the selected-provider reader.
            # The extra first-byte proof needs both the guarantee and the ABI.
            ineligible = label in ("failed provider", "missing guarantee", "wrong provider type")
            count = 4 if baseline or ineligible else 5
            reused = label in ("warm", "restart", "wrong slot", "damage", "loss", "recover", "environment", "renderer")
            assert stats["certificates"] == {
                "generated": 0 if reused else count, "replayed": count if reused else 0,
            }
        else:
            assert stats["certificates"] == {"generated": 0, "replayed": 0}
        if not baseline:
            expected = 7 if label in ("missing guarantee", "wrong provider type") else 9
            assert counts[REQUEST] == (0 if label == "warm" else expected)
            assert counts[DERIVE] == fresh, (label, counts)
        if label in ("replacement", "failed provider"):
            wrappers = [x for x in checks if x["predicate"] == "owns_c_string(input)"]
            assert wrappers and all(
                x["c_string_providers"][0]["implementation_hash"] == workspace["identities"]["first_byte"]
                for x in wrappers
            )
        if expected_reason:
            failures = [item for item in checks if item.get("reason") == expected_reason]
            assert {"body_conformance", "public_refinement"} <= {item["kind"] for item in failures}
        results[label] = [(x["implementation_hash"], x["kind"], x["predicate"], x["status"],
                           x.get("reason"), x.get("c_string_providers")) for x in checks]
        return counts

    with patch.dict(os.environ, LLMLANG_TIMING_JOURNAL=str(timing)):
        with session(binary, state, store) as (client, _):
            builtin = client.call("import_package", {"path": str(BUILTIN)})
            original = author(client, builtin, "1")
            ids = original["identities"]
            cold = verify("cold", original, 7, 4)
            assert verify("warm", original, 0, 0)[REQUEST] == 0
            published = client.call("commit_workspace", scope(original))
            assert published["cache_stats"]["direct_z3_checks_started"] == 0
        with session(binary, state, store) as (client, _):
            opened = client.call("open_workspace", {"snapshot_id": published["snapshot_id"]})
            assert verify("restart", opened, 0, 0)[REQUEST] == cold[REQUEST]
            assert results["restart"] == results["warm"] == results["cold"]
            good = author(client, builtin, "2", scan=FIRST_BYTE.replace("index", "offset"))
            assert good["identities"]["first_byte"] != ids["first_byte"]
            assert good["identities"]["cstring_from_bytes"] == ids["cstring_from_bytes"]
            verify("replacement", good, 2, 0)
            bad = author(client, builtin, "3", scan="{ None }")
            assert bad["identities"]["cstring_from_bytes"] == ids["cstring_from_bytes"]
            verify("failed provider", bad, 1, 0, ok=False,
                   expected_reason="a required C-string provider lacks an exact body proof")
            assert client.call("commit_workspace", scope(bad), succeeds=False)["code"] == "VerificationFailed"
            changed = author(client, builtin, "4", join=JOIN_BYTES_BODY.replace(
                "&mut output, separator", "&mut output, 0u8"))
            assert changed["identities"]["join_bytes"] != ids["join_bytes"]
            verify("changed source", changed, 1, 1, ok=False,
                   expected_reason="a verification condition has a countermodel")
            missing = author(client, builtin, "5", remove_contract=True)
            verify("missing guarantee", missing, 0, 0, ok=False)
            scoped = author(client, builtin, "6", target={"arch": "x86_64", "os": "linux"})
            verify("changed scope", scoped, 2, 1)
            wrong = author(client, builtin, "7", wrong_abi=True)
            verify("wrong provider type", wrong, 0, 0, ok=False)
            renamed = author(client, builtin, "8", rename=True)
            assert renamed["identities"]["first_byte_contract"] != ids["first_byte_contract"]
            assert renamed["identities"]["cstring_from_bytes"] == ids["cstring_from_bytes"]
            verify("changed requirement", renamed, 2, 1)
        if baseline:
            return results
        directory = state / "generation-cache"
        for mode, misses in (("wrong slot", 4), ("damage", 4), ("loss", 4), ("recover", 0)):
            if mode == "wrong slot":
                files = sorted(directory.iterdir())
                assert len(files) > 1
                payloads = [p.read_bytes() for p in files]
                for path, data in zip(files, payloads[1:] + payloads[:1], strict=True):
                    path.write_bytes(data)
            elif mode == "damage":
                for path in directory.iterdir():
                    path.write_bytes(b"damaged")
            elif mode == "loss":
                directory.rename(root / "removed")
            with session(binary, state, store) as (client, _):
                verify(mode, opened, 0, misses)
                assert results.pop(mode) == results["cold"]
        # Sequence verdicts also bind the solver process environment.
        # Vary only that input, leaving the renderer and local store intact.
        with patch.dict(os.environ, LLMLANG_TEST_PROVER_ENVIRONMENT="changed"):
            with session(binary, state, store) as (client, _):
                verify("environment", opened, 2 if integrated else 7, 0)
                assert results.pop("environment") == results["cold"]
        changed = root / "changed-renderer"
        shutil.copy2(binary, changed)
        with changed.open("ab") as stream:
            stream.write(b"new image")
        with session(changed, state, store) as (client, _):
            verify("renderer", opened, 2 if integrated else 7, 4)
            assert results.pop("renderer") == results["cold"]
    return results


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("root", type=Path)
    parser.add_argument("store", choices=("file", "sqlite"))
    parser.add_argument("--integrated", action="store_true", help="compare wave 12 with the linked certificate reader")
    args = parser.parse_args()
    if not __debug__:
        parser.error("requires assertions")
    directory = args.root.resolve() / args.store
    before = run(args.baseline.resolve(), directory / "baseline", args.store, True, integrated=args.integrated)
    after = run(args.candidate.resolve(), directory / "candidate", args.store, False, integrated=args.integrated)
    assert before == after
