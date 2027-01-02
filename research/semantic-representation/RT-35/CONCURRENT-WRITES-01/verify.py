"""Reconstruct requests, policies, exhaustive draft resolution and checked publication."""

from collections import Counter
from copy import deepcopy
import gzip
from hashlib import sha256
import json
from pathlib import Path
import re
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "LOCAL-DISCOVERY-DEPENDENCY-01"))
from audit import contents, tool_surface, contract, blob

BASE = "24d7c4f40ab8f71474a4c612d620f93cd7967720"
HEAD = "9d25b9d99d748c675726d050d0186e185ae4d4f9"
FIRST = "60cb03a1df175c6715760a344c79125af5d1f085"
NAME = "provider_revision"
GET = NAME + ".get"
AXES = [("", ""), ("x86_64", ""), ("", "linux"), ("x86_64", "linux")]
DISC = "find_functions_by_parameter_types"
NAMES = {41: "fallback", 42: "arch", 43: "os", 44: "exact", 46: "new_fallback"}
EXPORT = {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_provider_revision_get"}


def local(name):
    return dict(local=name)


def version(n, prior="1"):
    return dict(op="set_version", version=str(n), expected_version=prior)


def predicate(label, text):
    return dict(op="put_contract", id=label + "_contract", rules=[dict(kind="ensures", predicate=text)])


def bind(api, pin, index, prior=None):
    arch, os = AXES[index]
    return dict(op="bind", interface=api, implementation=pin, expected_implementation=prior, arch=arch, os=os)


def proposal(tag, limit, pins, prior=()):
    return [
        predicate(tag, f"result >= {limit}"),
        dict(op="put_interface", id=tag, name=GET, public_contract=local(tag + "_contract")),
        dict(op="put_export", interface=local(tag), declaration=EXPORT),
    ] + [bind(local(tag), pin, i, prior[i] if i < len(prior) else None) for i, pin in enumerate(pins)]


def scope(w, rev):
    return dict(workspace_id=w, expected_revision=rev)


def enumerate_graph(g, v, rev, bound, expected, api, ids, published=False):
    assert g["name"] == NAME and g["version"] == str(v) and g.get("revision") == rev
    t = g["tables"]
    (vh,) = t["versions"]
    assert t["versions"][vh]["versionHash"] == vh and t["versions"][vh]["version"] == str(v)
    interface = t["interfaces"][api]
    assert interface["name"] == GET and interface["interfaceHash"] == api
    required = interface["publicContractHash"]
    assert contract(t, required) == f"result >= {bound}"
    assert t["exports"][vh + ":" + api]["declaration"] == EXPORT
    values = {}
    private = []
    for impl, fn in t["functions"].items():
        n = int(re.fullmatch(r"\{ return (\d+)i32; \}", fn["canonicalBody"])[1])
        assert impl == ids[NAMES[n]] == fn["implHash"]
        assert fn["providedContractHash"] == ids[NAMES[n] + "_contract"]
        assert contract(t, fn["providedContractHash"]) == f"result == {n}"
        sig = fn["functionSignatureHash"]
        assert t["function_signatures"][sig]["functionSignatureContent"] == "() -> I32"
        values[impl] = n
        private.append(
            dict(
                package_name=NAME,
                impl_hash=impl,
                function_signature_content="() -> I32",
                function_signature_hash=sig,
                contract_hash=fn["providedContractHash"],
            )
        )
    assert sorted(values.values()) == sorted(NAMES)
    rows = {}
    for key, row in t["bindings"].items():
        axes = row["arch"], row["os"]
        assert key == ":".join([vh, api, *axes]) and axes not in rows
        assert (row["versionHash"], row["interfaceHash"]) == (vh, api)
        pin = row["implHash"]
        rows[axes] = values[pin]
        if published:
            checks = {
                o["obligationHash"]
                for o in t["verification_obligations"].values()
                if o["kind"] == "public_refinement"
                and o["callerImplHash"] == pin
                and o["publicContractHash"] == required
            }
            assert values[pin] >= bound and any(
                run["obligationHash"] in checks and run["status"] == "VERIFIED"
                for run in t["verification_runs"].values()
            )
    assert rows == expected, (rows, expected)
    by_rank = [[], [], []]
    for (arch, os), value in rows.items():
        if arch in ("", "x86_64") and os in ("", "linux"):
            by_rank[bool(arch) + bool(os)].append(value)
    best = next(tier for tier in reversed(by_rank) if tier)
    matches = sorted(private, key=lambda e: e["impl_hash"])
    winner = best[0] if len(best) == 1 else None
    if winner:
        matches.append(
            dict(
                package_name=NAME,
                interface_name=GET,
                binding_version=str(v),
                impl_hash=ids[NAMES[winner]],
                contract_hash=required,
                function_signature_content="() -> I32",
                function_signature_hash=sig,
            )
        )
    return dict(matches=matches), winner, required


def audit(r):
    assert r["head"] == HEAD and r["baseline"] == BASE and "interruption" not in r
    calls = r["calls"]
    index = {row["label"]: row for row in calls}
    assert len(index) == len(calls) <= 800
    order = []
    stats = Counter(calls=len(calls))

    def take(label, tool, args, role="reader", error=None):
        order.append(label)
        row = index[label]
        assert (row["method"], row["role"], row["arguments"]) == (tool, role, args), label
        assert row["start"] < row["stop"]
        out = contents(row)
        assert json.loads(row["reply"]["content"][0]["text"]) == out
        assert row["reply"].get("isError", False) == bool(error) and out.get("code") == error, (
            label,
            error,
            out.get("code"),
        )
        if error:
            stats[error] += 1
            if error == "StaleRevision":
                assert (
                    out["message"] == f"current revision is {args.get('scope',args)['expected_revision']+1}"
                )
        return out

    def apply(k, w, rev, ops, actor="reader", error=None):
        res = take(
            k, "apply_change_set", dict(**scope(w, rev), operations=ops, idempotency_key=k), actor, error
        )
        if not error:
            assert res["revision"] == rev + 1 and res["workspace_id"] == w
        return res

    def query(k, subject, expected, error=None):
        result = take(k, DISC, dict(scope=subject, target="linux-x86_64", parameters=[]), error=error)
        if not error:
            assert result == expected, k

    def graph(k, w, rev, v, b, rows, api):
        g = take(k, "inspect_spg", dict(workspace_id=w))
        return g, enumerate_graph(g, v, rev, b, rows, api, ids)

    def save(label, w, rev, v, b, rows, api, expected):
        hits, winner, public = expected
        bad = min(rows.values()) < b
        saved = take(label, "commit_workspace", scope(w, rev), error="VerificationFailed" if bad else None)
        if bad:
            assert "REJECTED" in saved["message"]
            errors = saved["verification"]["failures"]
            assert errors
            for fail in errors:
                assert (
                    fail["function"]["impl_hash"] == ids["arch"]
                    and fail["contract"]["contract_hash"] == public
                )
                for key in ["model_outcome", "observed_outcome"]:
                    assert fail["evidence"][key]["value"] == 42
            assert graph(label + "_refused", w, rev, v, b, rows, api)[1] == expected
            return
        assert (saved["revision"], saved["version"]) == (rev, str(v))
        snap = dict(snapshot_id=saved["snapshot_id"])
        g = take(label + "_graph", "inspect_spg", snap)
        assert enumerate_graph(g, v, None, b, rows, api, ids, True) == expected
        query(label + "_lookup", snap, hits)
        if winner is None:
            err = take(
                label + "_build",
                "build_package",
                dict(**snap, target="linux-x86_64", artifact_kind="c_shared"),
                error="AmbiguousBinding",
            )
            assert all(x in err["message"] for x in ['("x86_64", "")', '("", "linux")'])
        stats["published"] += 1
        return snap

    w = take("create", "create_package", dict(name=NAME, language_version="2.5.8.1.1"), "writer")[
        "workspace_id"
    ]
    ops = [version(1, None)]
    for n, label in NAMES.items():
        ops.extend(
            [
                predicate(label, f"result == {n}"),
                dict(
                    op="put_function",
                    id=label,
                    signature="() -> I32",
                    canonical_body=f"{{ return {n}i32; }}",
                    provided_contract=local(label + "_contract"),
                ),
            ]
        )
    original = dict(zip(AXES, [41, 42]))
    ops.extend(proposal("base", 40, [local("fallback"), local("arch")]))
    ids = apply("initial", w, 0, ops, "writer")["identities"]

    def pin(n):
        return ids[NAMES[n]] if n else None

    base = contents(index["base_graph"])
    old = enumerate_graph(base, 1, None, 40, original, ids["base"], ids, True)
    snap = save("base", w, 1, 1, 40, original, ids["base"], old)
    assert len(r["decisions"]) == 27
    workspaces = {w}

    def branch(label):
        res = take(label, "open_workspace", snap)
        wid = res["workspace_id"]
        assert wid not in workspaces and res["revision"] == 0 and res["base_snapshot"] == snap["snapshot_id"]
        workspaces.add(wid)
        return wid

    for i, d in enumerate(r["decisions"]):
        k = f"c{i:02}_"
        table, bound, nums = [("shadow", 42, [42, 46]), ("tie", 42, [46, 42, 43]), ("weak", 43, [46, 42])][
            i // 9
        ]
        policy = ["fresh", "retained", "candidate"][i // 3 % 3]
        timing = ["bind", "edit", "parallel"][i % 3]
        detached = policy == "retained"
        query(k + "cache", snap, old[0])
        w = branch(k + "open")
        version_id = 10 + i
        prepared = apply(
            k + "prepare",
            w,
            0,
            [version(version_id), *proposal("active", bound, list(map(pin, nums)), [pin(41), pin(42)])],
            "writer",
        )
        api = prepared["identities"]["active"]
        rows = dict(zip(AXES, nums))
        before, (matches, winner, required) = graph(k + "before", w, 1, version_id, bound, rows, api)
        assert required == prepared["identities"]["active_contract"]
        query(k + "lookup", scope(w, 1), matches)
        choice = old[1]
        if policy == "fresh":
            choice = winner if winner and winner >= bound else None
        if policy == "candidate" and (choice not in rows.values() or choice < bound):
            choice = None
        forced = not choice and table == "weak"
        hold = not choice and not forced
        assert d == dict(
            cell=k,
            case=table,
            policy=policy,
            order=timing,
            selected=pin(choice),
            active=scope(w, 1),
            observed=pin(winner),
            cached=pin(42),
            forced=forced,
        )
        stats[
            "active_" + ("ambiguous" if not winner else ("incompatible" if winner < bound else "compatible"))
        ] += 1
        stats[policy + ("_selected" if choice else "_held")] += 1
        if choice and choice != winner:
            stats[policy + "_different_or_tied"] += 1
        apply(k + "stale", w, 0, [bind(ids["base"], pin(42), 3)], error="StaleRevision")
        e = apply(k + "conflict", w, 1, [bind(api, pin(42), 3, pin(42))], error="Conflict")
        assert pin(42) in e["message"] and "found None" in e["message"]
        assert take(k + "guarded", "inspect_spg", dict(workspace_id=w)) == before
        if detached:
            fork = branch(k + "fork")
        submit = k + ("hold" if hold else "bind")
        a, b = index[submit], index[k + "edit"]
        overlap = max(a["start"], b["start"]) < min(a["stop"], b["stop"])
        if timing == "parallel":
            stats["parallel"] += 1
            stats["overlap"] += int(overlap)
        else:
            assert not overlap and (a["stop"] <= b["start"]) == (timing == "bind")
        edit_wins = not b["reply"].get("isError", False)
        if not detached and not hold:
            stats["same_edit" if edit_wins else "same_bind"] += 1
        if detached or hold:
            assert edit_wins
        elif not overlap:
            assert edit_wins == (b["stop"] <= a["start"])
        if timing == "parallel" and not (detached or hold):
            stats["parallel_edit" if edit_wins else "parallel_bind"] += 1
        if hold:
            stale = a["reply"].get("isError", False)
            stats["hold_stale"] += int(stale)
            if not overlap:
                assert stale == (b["stop"] <= a["start"])
            query(submit, scope(w, 1), matches, "StaleRevision" if stale else None)
        elif detached:
            apply(submit, fork, 0, [version(100 + i), bind(ids["base"], pin(42), 3)])
        else:
            apply(
                submit, w, 1, [bind(api, pin(choice or 42), 3)], error="StaleRevision" if edit_wins else None
            )
            if not edit_wins:
                stats[table + "_" + policy + ("_forced" if forced else "_bound")] += 1
        later = [46, 46, 44][: len(nums)]
        edit = apply(
            k + "edit",
            w,
            1,
            proposal("later", 44, list(map(pin, later)), list(map(pin, nums))),
            "writer",
            None if edit_wins else "StaleRevision",
        )
        if b["stop"] < a["stop"]:
            order[-2:] = reversed(order[-2:])
        if edit_wins:
            api = edit["identities"]["later"]
            rows = dict(zip(AXES, later))
            bound = 44
        else:
            rows[AXES[3]] = choice or 42
        _, current = graph(k + "after", w, 2, version_id, bound, rows, api)
        query(k + "current", scope(w, 2), current[0])
        take(k + "late", "commit_workspace", scope(w, 1), error="StaleRevision")
        save(k + "save", w, 2, version_id, bound, rows, api, current)
        if detached:
            retained = {**original, AXES[3]: 42}
            ref = enumerate_graph(
                contents(index[k + "detached_graph"]), 100 + i, None, 40, retained, ids["base"], ids, True
            )
            save(k + "detached", fork, 1, 100 + i, 40, retained, ids["base"], ref)
        assert take(k + "retained", "inspect_spg", snap) == base
    assert order == list(index)
    assert all(
        a["stop"] <= b["start"]
        or (
            a["label"][:4] == b["label"][:4]
            and a["label"][4:] in ("bind", "edit", "hold")
            and b["label"][4:] in ("bind", "edit", "hold")
        )
        for a, b in zip(calls, calls[1:])
    )
    return stats


def controls(r):
    for mode in [
        "omit",
        "duplicate",
        "stale",
        "subject",
        "verdict",
        "wrong_pin",
        "wrong_contract",
        "missing_tie",
    ]:
        t = deepcopy(r)
        calls = t["calls"]
        ix = {x["label"]: x for x in calls}
        if mode == "omit":
            calls.pop()
        if mode == "duplicate":
            calls.append(calls[-1])
        if mode == "stale":
            ix["c00_bind"]["arguments"]["expected_revision"] = 0
        if mode == "subject":
            contents(ix["c00_lookup"])["matches"][-1]["interface_name"] = "other"
        if mode == "verdict":
            ix["c00_edit"]["reply"]["isError"] = False
        if mode == "wrong_pin":
            t["decisions"][0]["selected"] = t["decisions"][0]["cached"]
        if mode == "wrong_contract":
            contents(ix["c00_current"])["matches"][-1]["contract_hash"] = "0" * 64
        if mode == "missing_tie":
            contents(ix["c09_before"])["tables"]["bindings"].popitem()
        for entry in calls:
            if "structuredContent" in entry["reply"]:
                entry["reply"]["content"][0]["text"] = json.dumps(contents(entry))
        try:
            audit(t)
        except (AssertionError, KeyError):
            continue
        raise AssertionError(mode)
    print("mutations rejected: 8")


def main():
    if not __debug__:
        raise SystemExit("Verification requires assertions")
    total = Counter()
    hashes = set()
    for store in ("memory", "json", "sqlite"):
        for phase, head in [("initial", FIRST), ("raw", HEAD)]:
            r = json.loads(gzip.decompress((HERE / f"{phase}-{store}.json.gz").read_bytes()))
            assert (
                r["head"] == head
                and r["store"] == store
                and len(r["decisions"]) == 27
                and "interruption" not in r
            )
            assert set(r["inputs"]) == {"protocol.md", "check.py", "run.py"}
            assert r["server"] == "8d9fbe8a964f6f3f4907c5c78fa5e8f4d1492c6a8af062e4668ec1c7b92ff07a"
            hashes.add(r["server"])
            for name, digest in r["inputs"].items():
                d = HERE if name != "check.py" else HERE.parent / "PROVIDER-REVISION-BINDING-01"
                assert sha256(blob(head, (d / name).relative_to(HERE.parents[3]))).hexdigest() == digest
            surface = tool_surface(r)
            if phase == "initial":
                lookups = [contents(x)["matches"] for x in r["calls"] if x["label"].endswith("_cache")]
                assert len(lookups) == 27
                rows = contents(next(x for x in r["calls"] if x["label"] == "base_graph"))["tables"][
                    "functions"
                ]
                for d, hits in zip(r["decisions"], lookups):
                    assert rows[d["cached"]]["canonicalBody"] == "{ return 43i32; }"
                    (public,) = [h for h in hits if h.get("interface_name") == GET]
                    assert rows[public["impl_hash"]]["canonicalBody"] == "{ return 42i32; }"
                    assert (
                        d["cached"] == hits[0]["impl_hash"] != public["impl_hash"]
                        and "interface_name" not in hits[0]
                    )
                print("excluded", store, len(r["calls"]), "calls, 27 wrong subjects")
                continue
            result = audit(r)
            print(store, json.dumps(result, sort_keys=True))
            total.update(result)
            if store == "memory":
                controls(r)
    assert len(hashes) == 1
    print("server", hashes.pop(), "tools", len(surface["tools"]), "operations", len(surface["operations"]))
    print("combined", json.dumps(total, sort_keys=True))


if __name__ == "__main__":
    main()
