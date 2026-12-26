"""Independent table oracle. Uses no producer modules."""

from collections import Counter
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import sys

if not __debug__:
    raise RuntimeError("enable assertions")

RT = Path(__file__).resolve().parents[2] / "RT-32"
pin = json.loads((RT / "EXACT-CALL-REFERENCE-01/attempts.json").read_text())
prior = json.loads((RT / "STORED-CALLEE-ISSUER-01/evidence.json").read_text())["ordinary_spg"]


def encode(x):
    return json.dumps(x, separators=(",", ":"), sort_keys=True)


def digest(x):
    return sha256(encode(x).encode()).hexdigest()


def ordinary(d):
    r = {k: v["result"] for k, v in d.items() if "result" in v}
    assert set(r) == set(
        "alt_create alt_apply alt_preview alt_publish create apply preview publish original conflict open edit stale missing restore current history".split()
    )
    for prefix, value in [("", 42), ("alt_", 43)]:
        ops = d[prefix + "apply"]["args"]["operations"]
        assert ops[1]["rules"] == [dict(kind="ensures", predicate=f"result == {value}")]
        assert ops[2]["canonical_body"] == [["return", ["i64", value]]]
        assert d[prefix + "preview"]["args"] == d[prefix + "publish"]["args"]
        assert r[prefix + "publish"]["version"] == "1.0.0"
    for key in ("publish", "alt_publish", "missing", "stale", "restore"):
        assert d[key]["tool"] == "commit_workspace"
    assert d["conflict"]["tool"] == "import_package"
    assert d["original"] == d["history"]
    assert d["open"]["args"] == d["original"]["args"]
    assert d["conflict"]["args"] == {"path": r["alt_publish"]["package_path"]}
    assert r["alt_publish"]["snapshot_id"] != r["publish"]["snapshot_id"]
    assert r["alt_preview"]["report"]["report"]["status"] == "VERIFIED"
    assert r["conflict"]["code"] == "Conflict" and r["stale"]["code"] == "StaleRevision"
    assert r["missing"]["code"] == "VerificationFailed"
    assert all("snapshot_id" not in r[k] for k in ("missing", "stale", "conflict"))
    assert d["missing"]["args"] == d["restore"]["args"]
    assert d["stale"]["args"] == dict(d["missing"]["args"], expected_revision=0)
    assert r["edit"]["revision"] == d["restore"]["args"]["expected_revision"] == 1
    q = pin["scope"]["query"]
    assert sha256(d["queries"][q].encode()).hexdigest() == q
    bad = r["missing"]["verification"]["report"]["report"]
    assert bad["status"] == "ERROR" and "Z3 was not found" in bad["diagnostic"]
    preview = r["preview"]["report"]["report"]
    assert preview["boogie_source_sha256"] == bad["boogie_source_sha256"] == q
    assert preview["status"] == "VERIFIED"
    assert sorted(c["function"] for c in preview["checks"]) == sorted(pin["scope"]["symbols"])
    assert all(c["body"] == c["refinement"] == "verified" for c in preview["checks"])
    surface = {t["name"]: t["inputSchema"] for t in d["surface"]["tools"]}
    assert sorted(surface) == sorted(prior["tools"])
    for tool in ("verify_workspace", "commit_workspace"):
        assert set(surface[tool]["properties"]) == {
            "expected_revision",
            "run_process_cases",
            "workspace_id",
        }
        assert surface[tool]["additionalProperties"] is False
    for n, (key, action) in enumerate([("original", "publish"), ("current", "restore")]):
        state = r[key]
        assert d[key]["args"] == dict(snapshot_id=r[action]["snapshot_id"])
        assert state["version"] == r[action]["version"] == "1.0." + str(n)
        t = state["tables"]
        assert list(t["bindings"].values()) == [pin["bindings"][n]]
        (edge,) = state["call_graph"]["edges"]
        assert edge == pin["scope"]["edge"]
        for role in ("caller", "callee"):
            f = t["functions"][edge[role]]
            assert f["canonicalBody"] == prior[role + "_body"]
            assert f["providedContractHash"] == edge["required_contract_hash"]
        assert list(t["contract_rules"].values()) == [prior["rule"]]
        assert [s["functionSignatureContent"] for s in t["function_signatures"].values()] == [
            "() -> I64"
        ]
        context = prior["scope_context"]
        assert all(context[k] == v for k, v in state["manifest"].items())
        obligations = t["verification_obligations"]
        assert obligations[pin["scope"]["obligation"]] == prior["obligation"]
        assert prior["obligation"]["verificationContextHash"] == digest(
            ["llmlang-verification-context/v1", context]
        )
        assert sorted((o["kind"], o["callerImplHash"]) for o in obligations.values()) == sorted(
            [
                ("body_conformance", edge["caller"]),
                ("body_conformance", edge["callee"]),
                ("call_compatibility", edge["caller"]),
                ("public_refinement", edge["caller"]),
            ]
        )
        counts = Counter()
        for oid, o in obligations.items():
            fields = {
                "callerImplHash": "caller_impl_hash",
                "calleeImplHash": "callee_impl_hash",
                "callerRequiredContractHash": "caller_required_contract_hash",
                "publicContractHash": "public_contract_hash",
                "kind": "kind",
                "verificationContextHash": "verification_context_hash",
            }
            body = {fields[k]: v for k, v in o.items() if k != "obligationHash"}
            assert oid == o["obligationHash"] == digest(["llmlang-verification-obligation/v1", body])
        for rid, run in t["verification_runs"].items():
            assert (
                rid
                == run["runId"]
                == digest(
                    [
                        "llmlang-verification-run/v2",
                        run["obligationHash"],
                        run["status"],
                        run["toolchainDigest"],
                        run["checkedAt"],
                    ]
                )
            )
            assert "certificate" not in run
            counts[run["obligationHash"], run["status"]] += 1
        expected = ("VERIFIED", "ERROR") if n else ("VERIFIED", "VERIFIED")
        assert counts == Counter((oid, s) for oid in obligations for s in expected)


# Membership describes when a complete, undisputed pair should be admitted.
# Outcomes are indexed by preview, write, final check. A requires overlap.
cases = dict(
    exact="111",
    **{
        "omit-value": "000",
        "omit-error": "000",
        "stale-value": "000",
        "stale-error": "000",
        "dispute-value": "000",
        "dispute-error": "000",
        "missing-local": "000",
        "duplicate": "000",
        "query": "000",
        "subject": "000",
        "roster": "000",
        "corrupt": "000",
        "missing-list": "000",
        "expired": "111",
        "before": "111",
        "between": "111",
        "after": "111",
        "switch": "100",
    },
)
retirement = dict(expired="000", before="000", between="100", after="110")


def audit(x):
    assert x["scope"] == pin["scope"] and x["bindings"] == pin["bindings"]
    history, totals = [], {"B": Counter(), "AB": Counter()}
    required_paths, required_signatures = set(), set()
    assert len(x["rows"]) == 16 * len(cases)
    for i, row in enumerate(x["rows"]):
        block, index = divmod(i, len(cases))
        case = list(cases)[index]
        target, policy, pair = (
            block // 8,
            ("B", "AB")[block // 4 % 2],
            ("AA", "AB", "BA", "BB")[block % 4],
        )
        year = 2031 if case == "expired" else 2030
        absent = pair[0] if case == "missing-list" else None
        dispute = {"dispute-value": "value", "dispute-error": "error"}.get(case)
        roles = ["value", "error"]
        keys = [r + ("-new" if target else "") for r in roles]
        match = roles.copy()
        if case in ("query", "subject", "roster"):
            keys[0], match[0] = "value-" + case, "-"
        if case == "corrupt":
            keys[1] += "-bad"
            match[1] = "-"
        if case.startswith("stale"):
            j = roles.index(case.split("-")[1])
            keys[j], match[j] = roles[j] + ("" if target else "-new"), "-"
        offered = [list(t) for t in zip(pair, keys)]
        if case.startswith("omit"):
            j = roles.index(case.split("-")[1])
            del offered[j], match[j]
        if case == "duplicate":
            offered.append(offered[0])
            match.append("value")
        req = dict(
            target=target,
            policy=policy,
            pair=pair,
            case=case,
            offered=offered,
            dispute=dispute,
            local=case != "missing-local",
            year=year,
            absent=absent,
        )
        assert req == row["request"]
        verdict = (
            cases[case]
            if pair == "BB"
            else ("000" if policy == "B" else retirement.get(case, cases[case]))
        )
        for j, phase in enumerate(("preview", "commit", "final")):
            revoked = case in ("before", "between", "after")[: j + 1]
            switched = case == "switch" and j > 0
            paths = []
            for signer, key in offered:
                required_signatures.add(signer + "/" + key)
                known = signer in policy
                state = (
                    "missing"
                    if signer == absent
                    else "revoked"
                    if known and signer == "A" and revoked
                    else "clear"
                )
                root = signer if known else "B"
                route = f"{signer}/{root}/{state}/{year}"
                required_paths.add(route)
                reason = (
                    "issuer"
                    if not known
                    else "expiry"
                    if year == 2031 and signer == "A"
                    else "valid"
                    if state == "clear"
                    else state
                )
                paths.append(reason)
                observed, (code, log) = x["chains"][route]
                assert observed == reason and (code == 0) == (reason == "valid")
                assert {
                    "issuer": "error 20 ",
                    "expiry": "error 10 ",
                    "missing": "error 3 ",
                    "revoked": "error 23 ",
                    "valid": "leaf.pem: OK",
                }[reason] in log
            covered = (
                case
                in (
                    "exact",
                    "dispute-value",
                    "dispute-error",
                    "missing-list",
                    "expired",
                    "before",
                    "between",
                    "after",
                    "switch",
                )
                and not switched
            )
            assert row[phase] == dict(
                target=1 - target if switched else target,
                revoked=int(revoked),
                paths=paths,
                matches=["-", "-"] if switched else match,
                covered=covered,
                closed=verdict[j] == "1",
            )
        assert row["published"] == (verdict[1] == "1")
        assert row["applicable"] == (verdict[1:] == "11")
        if row["published"]:
            history.append(
                [i, encode(dict(request=req, binding=x["bindings"][target], scope=digest(x["scope"])))]
            )
        totals[policy].update(
            dict(
                rows=1,
                local=req["local"],
                covered=row["commit"]["covered"],
                preview=row["preview"]["closed"],
                writes=row["published"],
                active=row["applicable"],
            )
        )
    assert x["history"] == history and set(x["chains"]) == required_paths
    assert set(x["signatures"]) == required_signatures
    for key, (ok, (code, log)) in x["signatures"].items():
        assert ok == (code == 0) == (not key.endswith("-bad"))
    return totals


if __name__ == "__main__":
    ordinary(json.loads(Path(sys.argv[1]).read_text()))
    raw = json.loads(Path(sys.argv[2]).read_text())
    totals = audit(raw)
    for mutate in (
        lambda x: x["rows"].pop(),
        lambda x: x["rows"].__setitem__(1, x["rows"][0]),
        lambda x: x["scope"].update(obligation="0" * 64),
        lambda x: x["rows"][0]["request"].update(target=1),
        lambda x: x["rows"][0].update(published=True),
        lambda x: x["history"].pop(),
    ):
        broken = deepcopy(raw)
        mutate(broken)
        try:
            audit(broken)
        except AssertionError:
            continue
        raise ValueError("undetected mutation")
    print(json.dumps(totals, sort_keys=True))
