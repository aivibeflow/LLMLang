"""Exercise local query generation separately from proof history and verdicts."""
import argparse
from collections import Counter
from hashlib import sha256
import json
import os
import shutil
from pathlib import Path
from unittest.mock import patch

from framing_contract_pins import PINS
from framing_refusals import RULES
from mcp_e2e import local
from unified_duplicates_e2e import create
from unified_lifecycle_repin_e2e import pin
from unified_selected_repin_e2e import LINUX, leaf, stage_caller, update
from unified_cycle_e2e import apply, publish
from unified_size_spelling_e2e import public_function
from verification_live_decode import sources
from verification_same_store import FRAMING, ROOTS, evidence, lines, replay, scope, session

REQUEST = "request sequence conditions"
GENERATE = "derive sequence conditions"
SELECTED = "request provider conditions"
RENDER = "derive provider conditions"


def compare(root):
    old, new = (root / name for name in ("before", "after"))
    assert sources(old / "state") == sources(new / "state")
    before, after = lines(old / "ci"), lines(new / "ci")
    assert len(before) == len(after) == 17
    for a, b in zip(before, after, strict=True):
        for key in ("operation", "history_misses"):
            assert a[key] == b[key]
        for key in set(a["cache_stats"]) | set(b["cache_stats"]):
            if key not in ("generation", "generation_disk"):
                assert a["cache_stats"][key] == b["cache_stats"][key], key
        assert sorted(x[:2] for x in evidence(a)) == sorted(x[:2] for x in evidence(b))
    requests = [json.loads((p / "requests.json").read_bytes()) for p in (old, new)]
    for a, b in zip(*requests, strict=True):
        for key in ("op", "succeeds", "version", "identities"):
            assert a[key] == b[key]
        for step in ("scan dump", "validate function", "stored graph", "workspace obligations",
                     "resolved call obligations", "workspace validation obligations"):
            assert a["counts"].get(step, 0) == b["counts"].get(step, 0)
    counted = [Counter(r["counts"]) for r in requests[1]]
    for i, (row, counts) in enumerate(zip(requests[1], counted, strict=True)):
        if counts[REQUEST]:
            print(i, row["op"], counts[REQUEST], counts[GENERATE])
    assert [(x[REQUEST], x[GENERATE]) for x in counted if x[REQUEST]] == [(236, 51), (236, 0)]
    # Preserve the exact counts of each generation family already
    # present in the documented baseline being compared.
    previous = [Counter(r["counts"]) for r in requests[0]]
    closed = [(x[REQUEST], x[GENERATE]) for x in previous if x[REQUEST]]
    assert not closed or closed == [(236, 51), (236, 0)]
    prior_selected = [(x[SELECTED], x[RENDER]) for x in previous if x[SELECTED]]
    selected = [(x[SELECTED], x[RENDER]) for x in counted if x[SELECTED]]
    print("provider conditions", selected)
    assert selected == [(9, 4), (10, 0), (10, 0), (7, 2), (19, 0), (8, 0)]
    assert not prior_selected or (closed and prior_selected == selected)
    assert not any(x["request record result"] for x in previous)
    assert [(x["request record result"], x["derive record result"])
            for x in counted if x["request record result"]] == [(3, 1), (3, 0)]
    hits = 5 + (0 if prior_selected else 57) + (0 if closed else 421)
    misses = 1 + (0 if prior_selected else 6) + (0 if closed else 51)
    # All distinct condition strings in this fixture fit in the existing
    # disk slots. Import and restart rebuild selected plans independently,
    # causing four extra disk hits on the same stdlib material.
    disk_hits = misses + (0 if prior_selected else 4)
    for group, expected in (("generation", (hits, misses)), ("generation_disk", (disk_hits, misses))):
        delta = [sum(b["cache_stats"][group][key] - a["cache_stats"][group][key]
                     for a, b in zip(before, after, strict=True)) for key in ("hits", "misses")]
        assert tuple(delta) == expected, (group, delta)
    # Last verification is framing after process restart. A fresh plan is
    # required, but its closed query material must be restored locally.
    last = [x for x, r in zip(counted, requests[1], strict=True) if r["op"] == "verify_workspace"][-1]
    assert last[REQUEST] > 0 and last[GENERATE] == 0


def controls(binary, root, store):
    state = root / "state"
    journal, timing = root / "ci", root / "timing"
    original = evidence(lines(journal)[-1])
    (root / "paired-ci").write_bytes(journal.read_bytes())
    directory = state / "generation-cache"

    def check(client, workspace, phase):
        timing.write_text("")
        result = client.call("verify_workspace", scope(workspace))
        assert result["report"]["ok"]
        stats = result["cache_stats"]
        counts = Counter(r["step"] for r in lines(timing))
        print(phase, counts[REQUEST], counts[GENERATE], counts[SELECTED], counts[RENDER], stats, flush=True)
        assert counts[REQUEST] > 0
        sample = evidence(lines(journal)[-1])
        assert sample == original
        assert stats["verification_runs"]["local_rows"] == 52
        assert stats["direct_z3_checks_started"] == stats["boogie_batches_started"] == 0
        return counts

    with patch.dict(os.environ, LLMLANG_TIMING_JOURNAL=str(timing), LLMLANG_CI_CACHE_JOURNAL=str(journal),
                    LLMLANG_CI_CACHE_TRACE="1"):
        for mode in ("damage", "loss", "recover"):
            assert any(directory.iterdir())
            if mode == "damage":
                for path in directory.iterdir():
                    path.write_bytes(b"damaged")
            elif mode == "loss":
                directory.rename(root / "removed-generation")
            with session(binary, state, store) as (client, _):
                workspace = client.call("open_workspace", {"package_name": FRAMING})
                counts = check(client, workspace, mode)
                assert counts[REQUEST] == 236 and counts[GENERATE] == (0 if mode == "recover" else 51)
                assert counts[SELECTED] > 0
                assert counts[RENDER] == (0 if mode == "recover" else 6)
                if mode != "recover":
                    continue
                # Change the selected provider's version by adding an unrelated
                # binding, preserving all existing consumed public requirements.
                stdlib = client.call("open_workspace", {"package_name": "stdlib"})
                changed = publish(client, apply(client, stdlib, "extra",
                    {"op": "put_contract", "id": "plain", "rules": []},
                    *public_function("stdlib", "generation_extra", "() -> I32", "{ return 17i32; }")))
                assert changed["version_hash"] != ROOTS["stdlib"]
                stale = client.call("verify_workspace", scope(workspace), succeeds=False)
                assert stale["code"] == "MissingDependency"
                # File buffer admission consumes the exact stdlib version and
                # inputs hash even for this additive change.
                refused = client.call("apply_change_set", {
                    **scope(workspace), "idempotency_key": "repin", "operations": [pin(changed)],
                }, succeeds=False)
                assert refused["code"] == "ValidationFailed" and "incorrect File buffer selection" in refused["message"]


def header(binary, root, store, *, integrated=False):
    """Use the actual published framing header as a small image and target control."""
    with session(binary, root / "before/state", store) as (client, _):
        tables = client.call("inspect_spg", {"package_name": FRAMING})["tables"]
        row = tables["functions"][PINS["29f9"]]
        signature = tables["function_signatures"][row["functionSignatureHash"]]["functionSignatureContent"]
    body, predicate = row["canonicalBody"], RULES["29f9"]
    timing, state = root / "header-timing", root / "header-state"
    timing.touch()

    def author(name, text=body, rule=predicate, arch="x86_64", os_name="linux", refusal=None, base=None):
        workspace = base or create(client, name)
        target = dict(arch=arch, os=os_name)
        operations = [
            dict(op="put_contract", id="requirement", rules=[dict(kind="ensures", predicate=rule)]),
            dict(op="put_function", id="entry", provided_contract=local("requirement"),
                 signature=signature, canonical_body=text, **target),
            dict(op="put_interface", id="api", name=name + ".entry", signature=signature,
                 public_contract=local("requirement")),
            dict(op="bind", implementation=local("entry"), interface=local("api"),
                 expected_implementation=None, **target),
        ]
        result = client.call("apply_change_set", dict(**scope(workspace), idempotency_key="install",
                             operations=operations), succeeds=refusal is None)
        if refusal:
            assert result["code"] == "ValidationFailed" and refusal in result["message"]
        return result

    def verify(workspace, fresh, *, changed_image=False):
        timing.write_text("")
        result = client.call("verify_workspace", scope(workspace))
        counts = Counter(row["step"] for row in lines(timing))
        assert result["report"]["ok"] and counts[REQUEST] == 2
        assert counts[GENERATE] == fresh
        stats = result["cache_stats"]
        if changed_image and integrated:
            # The generator must rederive the wire for this executable. The
            # portable header certificate still needs independent replay.
            assert stats["direct_z3_checks_started"] == 0
            assert stats["certificates"]["replayed"] == stats["verification_runs"]["certificates_rechecked"] == 1
        else:
            assert stats["direct_z3_checks_started"] == fresh

    with patch.dict(os.environ, LLMLANG_TIMING_JOURNAL=str(timing)):
        with session(binary, state, store) as (client, _):
            original = author("sample")
            assert original["identities"]["entry"] == PINS["29f9"]
            verify(original, 1)
            portable = author("portable", arch="", os_name="")
            assert portable["identities"]["entry"] != PINS["29f9"]
            verify(portable, 1)
            author("bad", text=body.replace("!= 40", "!= 7"), refusal="exact length guard")
            author("wrong", rule=RULES["a4a6"], refusal="contract or signature")
        with session(binary, state, store) as (client, _):
            verify(original, 0)
        # Linux ignores an ELF trailer. The generator digest must still differ.
        changed = root / "changed-server"
        shutil.copy2(binary, changed)
        with changed.open("ab") as stream:
            stream.write(b"new image")
        with session(changed, state, store) as (client, _):
            verify(original, 1, changed_image=True)
        # A separate caller combines the same header with an actual public
        # contract edge. Changing the implementation behind that edge must
        # recheck the provider without invalidating the closed header query.
        with session(binary, root / "mixed-state", store) as (client, _):
            provider, ids = leaf(client, "adapter", LINUX, 7)
            staged = stage_caller(client, "combined", [(provider, LINUX)])
            staged = author("combined", base=staged)
            verify(staged, 1)
            published = publish(client, staged)
            pending = client.call("open_workspace", {"package_name": "combined"})
            replacement, new_pin = update(client, "adapter", ids, LINUX, "{ return 8i32; }")
            assert replacement["version_hash"] != provider["version_hash"] and new_pin != ids["body"]
            assert client.call("verify_workspace", scope(pending), succeeds=False)["code"] == "MissingDependency"
            current = apply(client, pending, "repin", pin(replacement))
            verify(current, 0)
            committed = publish(client, current)
            assert committed["imports"] != published["imports"]
    print(store, "header identity, target, guard, contract, restart and changed renderer passed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("root", type=Path)
    parser.add_argument("store", choices=("file", "sqlite"))
    args = parser.parse_args()
    if not __debug__:
        parser.error("requires assertions")
    root = args.root.resolve() / args.store
    for label, binary in (("before", args.baseline), ("after", args.candidate)):
        print(label, sha256(binary.read_bytes()).hexdigest())
        replay(binary.resolve(), root / label, args.store, True, profile=True)
    compare(root)
    controls(args.candidate.resolve(), root / "after", args.store)
    header(args.candidate.resolve(), root, args.store)
