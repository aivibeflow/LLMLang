"""Compare exact record queries and state checks through HTTP MCP."""
import argparse
from collections import Counter
import json
import os
from pathlib import Path
import shutil
from unittest.mock import patch

from unified_invariant_constructor import ABI, TARGET, apply, create, public_function, field, local
from verification_same_store import lines, scope, session


STEPS = ("request record result", "derive record result",
         "request state conditions", "derive state conditions")
SECTIONS = ("record_result_checks", "state_compatibility_checks", "state_construction_checks")


def pair(client, name, actual="x", expected="x", typ="U64", op="eq"):
    """The invariant/result combination used by unified_invariant_constructor."""
    fields = ["low", "high"]
    shape = {"fields": [{"path": [k], "type": typ} for k in fields]}
    layout = apply(client, create(client, name), "layout", [
        dict(op="put_state_contract", id="state", kind="structure",
             state_signature={"roles": [{"name": "self", "shape": shape}]},
             rules=[dict(kind="invariant", check_boundary="operation_exit",
                         predicate=dict(op="binary", operator=op, left=field("low"), right=field("high")))]),
        dict(op="put_structure", id="pair", name=f"{name}.Pair", parents=[],
             fields=[{"name": k, "type": typ} for k in fields], copy_policy="copyable",
             contract_hash=local("state")),
        dict(op="put_structure_layout", id="layout", structure=local("pair"),
             target_abi_profile=ABI, fields=[]),
        dict(op="put_structure_type", id="type", layout=local("layout")),
    ])
    pin = layout["identities"]["pair"]
    sig = f'(x: {typ}, y: {typ}) -> {{"struct_impl_hash":"{pin}"}}'
    ops = public_function(name, "make", sig, f"{{ Record_{pin} {{ low: x, high: {actual} }} }}")
    ops[0].update(TARGET)
    ops[2].update(TARGET)
    return apply(client, layout, "make", [dict(op="put_contract", id="plain", rules=[
        dict(kind="ensures", predicate=f"record_result(low = x, high = {expected})")]), *ops])


def exercise(binary, root, store, baseline):
    root.mkdir(parents=True)
    state, timing, journal = root / "state", root / "time", root / "ci"
    evidence = {}
    work = {}

    def verify(w, label, failure=None):
        timing.write_text("")
        reply = client.call("verify_workspace", scope(w))
        report = reply["report"]["report"]
        checks = {k: report[k] for k in SECTIONS}
        assert [len(checks[k]) for k in SECTIONS] == [2, 1, 1]
        assert reply["report"]["ok"] == (failure is None)
        for section, rows in checks.items():
            assert all(x["status"] == ("REJECTED" if section == failure else "VERIFIED") for x in rows)
        events = lines(timing)
        counts = Counter(e["step"] for e in events)
        work[label] = tuple(counts[k] for k in STEPS)
        entry = lines(journal)[-1]
        stats = entry["cache_stats"]
        assert stats == reply["cache_stats"] and not entry["trace"]["dropped"]
        queries = [(e["obligation"], e["context"], e["outcome"])
                   for e in entry["trace"]["events"] if e["route"] == "z3"]
        assert len(queries) == stats["direct_z3_checks_started"]
        print(store, label, work[label], len(queries), flush=True)
        evidence[label] = (checks, queries, {k: v for k, v in stats.items()
                                            if k not in ("generation", "generation_disk")})
        return queries

    with patch.dict(os.environ, LLMLANG_TIMING_JOURNAL=str(timing),
                    LLMLANG_CI_CACHE_JOURNAL=str(journal), LLMLANG_CI_CACHE_TRACE="1"):
        with session(binary, state, store) as (client, _):
            w = pair(client, "both")
            cold = verify(w, "cold")
            assert len(cold) == 4 and cold[-1] == cold[-2]
            assert not verify(w, "warm")
            snap = client.call("commit_workspace", scope(w))
            assert snap["cache_stats"]["direct_z3_checks_started"] == 0
        for phase in ("restart", "proof loss", "damage", "generation loss", "recover"):
            if phase != "restart":
                # Force current solver work even on a generation hit.
                (state / "proof-cache").rename(root / phase)
            if phase == "damage":
                for path in (state / "generation-cache").iterdir():
                    path.write_bytes(b"bad")
            if phase == "generation loss":
                (state / "generation-cache").rename(root / "removed")
            with session(binary, state, store) as (client, _):
                opened = client.call("open_workspace", {"package_name": "both"})
                queries = verify(opened, phase)
                assert queries == ([] if phase == "restart" else cold)
                assert evidence[phase][0] == evidence["cold"][0]
        with session(binary, state, store) as (client, _):
            for name, kwargs, failure in [
                ("nominal", {}, None),
                ("wrong", dict(expected="y"), "record_result_checks"),
                ("failed", dict(actual="y", expected="y"), "state_construction_checks"),
                ("narrow", dict(typ="U32"), None),
            ]:
                draft = pair(client, name, **kwargs)
                queries = verify(draft, name, failure)
                if name == "nominal":
                    assert queries == cold[1:]
                if failure:
                    assert client.call("commit_workspace", scope(draft), succeeds=False)["code"] == "VerificationFailed"
        with patch.dict(os.environ, LLMLANG_TEST_PROVER_ENVIRONMENT="changed"):
            with session(binary, state, store) as (client, _):
                assert verify(opened, "environment") == cold
        changed = root / "changed-server"
        shutil.copy2(binary, changed)
        with changed.open("ab") as stream:
            stream.write(b"changed renderer")
        with session(changed, state, store) as (client, _):
            assert verify(opened, "renderer") == cold
    (root / "evidence.json").write_text(json.dumps(evidence, sort_keys=True))
    if not baseline:
        assert work["warm"] == (0, 0, 0, 0)
        assert work["restart"] == (2, 0, 0, 0)
        for phase in ("cold", "damage", "generation loss", "renderer", "narrow"):
            assert work[phase] == (2, 1, 2, 2), (phase, work)
        for phase in ("proof loss", "recover", "environment"):
            assert work[phase] == (2, 0, 2, 0)
        for phase in ("nominal", "wrong", "failed"):
            assert work[phase] == (2, 1, 1, 1)
    return evidence


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("root", type=Path)
    parser.add_argument("store", choices=("file", "sqlite"))
    args = parser.parse_args()
    if not __debug__:
        parser.error("requires assertions")
    directory = args.root.resolve() / args.store
    before = exercise(args.baseline.resolve(), directory / "baseline", args.store, True)
    after = exercise(args.candidate.resolve(), directory / "candidate", args.store, False)
    assert before == after
