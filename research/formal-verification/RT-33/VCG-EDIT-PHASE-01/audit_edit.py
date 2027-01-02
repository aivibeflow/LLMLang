"""Archive semantic checks. Run with assertions enabled."""

from collections import Counter
import csv
from copy import deepcopy
import gzip
from hashlib import sha256
import json
from pathlib import Path
import sys

from reflect import check, project, matrix
from verify import decision

HERE = Path(__file__).resolve().parent
SHAPES = ("parent", "embedded")
LOOPS = ("down", "still")
VALUES = {"1": 7, "2": 7, "3": 7, "4": 7, "5": 8, "6": -1, "7": -1}
MIN = {"1": 0, "2": 0, "3": -1, "4": 1, "5": 0, "6": -1, "7": 0}


def load(name):
    return json.loads(gzip.decompress((HERE / (name + ".gz")).read_bytes()))


def oracle():
    # Source-level expectations independent of the projected interval encoder.
    valid = {}
    for v, actual in VALUES.items():
        valid["body" + v] = actual == (5 + 2 if v == "2" else actual)
        valid["refine" + v] = actual >= MIN[v]
        if v != "7":
            valid["consumer" + v] = MIN[v] >= 0
    for k in SHAPES:
        valid[k + "good"], valid[k + "bad"] = True, False
    for k in LOOPS:
        d = int(k == "down")
        valid[k + "rank"] = all(0 <= i - d < i for i in range(1, 4))
        valid[k + "post"] = 3 - 3 * d == 0
    goals = list(project())
    assert len(goals) == len(valid) == 28 and set(valid) == {g[0] for g in goals}
    rows = load("detached")["rows"]
    certs = json.loads((HERE / "reflect.json").read_text())
    assert len(rows) == 112 and len(certs) == 56
    for i, g in enumerate(goals):
        key, lo, hi, predicate = g
        for j, phase in enumerate(("construct", "reuse")):
            item = certs[2 * i + j]
            assert (
                item["phase"] == phase and item["check_ns"] > 0 and item["wire"] == certs[2 * i]["wire"]
            )
            assert check(g, json.loads(item["wire"])) == valid[key]
        for j, route in enumerate(("why3", "z3")):
            for h, phase in enumerate(("first", "repeat")):
                row = rows[4 * i + 2 * j + h]
                assert (row["key"], row["phase"], row["route"]) == (key, phase, route)
                assert row["wire"] == matrix.encode(
                    matrix.generate(dict(lo=lo, hi=hi, predicate=predicate)), route
                )
                expected = "valid" if valid[key] else ("unknown-sat" if route == "why3" else "invalid")
                assert decision(row) == expected and row["peak_kib"] > 0
    return Counter(map(decision, rows))


def ids(row):
    return row["applied"]["identities"]


def report(u):
    return u["reply"]["report"]["report"]


def same(u):
    r = deepcopy(report(u))
    for x in r["checks"]:
        x.pop("reused_procedures", None)
    return {
        k: r.get(k)
        for k in (
            "status",
            "checks",
            "identities",
            "calls",
            "boogie_source_sha256",
            "state_composition_checks",
            "state_compatibility_checks",
        )
    }


def check_state(r, start, added):
    original = start["identities"]
    boxes = {original["box"]: original["outer"]}
    if added:
        boxes[added["box"]] = added["outer"]
    checks = r["state_composition_checks"]
    assert len(checks) == len(boxes) and {x["struct_impl_hash"] for x in checks} == set(boxes)
    single = r["state_compatibility_checks"]
    assert len(single) == 1 + len(boxes) and all(x["status"] == "VERIFIED" for x in single)
    hashes = {x["contract_hash"]: x["rule_hashes"][0] for x in single}
    for x in checks:
        root = x["struct_impl_hash"]
        for rule, path, shape, contract in zip(
            x["rules"],
            [[], ["part"]],
            [root, original["base"]],
            [boxes[root], original["inner"]],
            strict=True,
        ):
            assert rule == dict(
                component_path=path,
                struct_impl_hash=shape,
                contract_hash=contract,
                rule_hash=hashes[contract],
            )
        if root == original["box"]:
            assert x["status"] == "VERIFIED" and x["witness"] == {"part": {"amount": 0}}
        else:
            assert x["status"] == "REJECTED" and x["conflicts"] == x["rules"]


def replay_inputs(t, r):
    """Interpret the exact nullary scalar fragment with public-only call ranges."""

    def predicate(ir):
        assert ir["parameters"] == ir["requires"] == [] and ir["returns"] == "I32" and ir["errors"] == {}
        (clause,) = ir["ensures"]
        left, right = clause["args"]
        assert left == dict(op="variable", name="result", type="Int") and clause["op"] in ("==", ">=")

        def literal(node):
            if node["op"] == "negate":
                (arg,) = node["args"]
                return -literal(arg)
            assert node["op"] == "literal"
            return int(node["value"])

        value = literal(right)
        return value, value if clause["op"] == "==" else 2**31 - 1

    def within(inner, outer):
        return outer[0] <= inner[0] <= inner[1] <= outer[1]

    def calc(node):
        if node[0] == "call":
            _, name, args, pin = node
            assert args == [] and pin == {x["function"]: x["impl_hash"] for x in r["checks"]}[name]
            return predicate(inputs[name][5]["public"]["ir"])
        if node[0] == "i32":
            return node[1], node[1]
        op, symbol, lhs, rhs = node
        assert op == "bin" and symbol in ("+", "-")
        x, y = calc(lhs), calc(rhs)
        assert x[0] == x[1] and y[0] == y[1]
        n = x[0] + y[0] if symbol == "+" else x[0] - y[0]
        assert -(2**31) <= n < 2**31
        return n, n

    inputs = t["proof_inputs"]
    for x in r["checks"]:
        row = inputs[x["function"]]
        assert row[1:3] == [[], "i32"] and row[4] is None
        (stmt,), pair = row[3], row[5]
        assert stmt[0] == "return"
        assert all(pair[k]["hash"] == x[k + "_contract_hash"] for k in ("provided", "public"))
        body = calc(stmt[1])
        provided, public = [predicate(pair[k]["ir"]) for k in ("provided", "public")]
        assert (x["body"] == "verified") == within(body, provided)
        assert (x["refinement"] == "verified") == within(provided, public)


def trace(u, probe, version, p, first, from_cache):
    r = report(u)
    sources = [t for t in u["trace"] if "source" in t]
    scripts = [t["script"] for t in u["trace"] if "script" in t]
    if not probe:
        assert not u["trace"]
        return
    assert len(sources) == int(bool(r["checks"]) and first and not from_cache)
    assert len(scripts) == u["reply"]["cache_stats"]["direct_z3_checks_started"]
    for t in sources:
        replay_inputs(t, r)
        src = t["source"]
        assert sha256(src.encode()).hexdigest() == r["boogie_source_sha256"]
        assert set(t["proof_inputs"]) == set(r["identities"])
        for x in r["checks"]:
            for part in ("body", "refinement"):
                assert src.count("procedure " + x[part + "_procedure"] + "(") == 1
        if version:
            (caller,) = [
                name
                for name, identity in r["identities"].items()
                if identity["implementation_hash"] == r["calls"][0]["caller_impl_hash"]
            ]
            (alias,) = [
                name
                for name, identity in r["identities"].items()
                if identity["required_or_public_contract_hash"] == p["goal"]
                and identity["implementation_hash"] == p["fn1"]
            ]
            (decl,) = t["proof_inputs"][caller][-1]
            lo = "(-1)" if MIN[version] < 0 else str(MIN[version])
            assert decl in src and decl.startswith("procedure required_body_" + alias + "(")
            assert "call tmp_0, tmp_1 := required_body_" + alias + "();" in src
            assert "result_value >= " + lo + "))" in decl and "result_error == 0" in decl
    for i, t in enumerate(u["trace"]):
        if "composition_encode_ns" in t:
            (x,) = [x for x in r["state_composition_checks"] if x["rules"] == t["rules"]]
            op = ">=" if x["status"] == "VERIFIED" else "<"
            script = u["trace"][i + 1]["script"]
            assert script.count(":named") == 2 and "(declare-const field_0 Int)" in script
            assert f"(assert (! ({op} field_0 0) :named rule_0))" in script
            assert "(assert (! (>= field_0 0) :named rule_1))" in script
            assert "(- 9223372036854775808)" in script and "field_0 9223372036854775807" in script
    assert sum("composition_encode_ns" in t for t in u["trace"]) == sum(
        ":named rule_1" in s for s in scripts
    )


def measure(u):
    events = u["events"]
    stats = u["reply"]["cache_stats"]
    assert u["kib"] > 0 and u["ns"] > 0 and u["samples"] > 0
    assert stats["certificates"] == dict(generated=0, replayed=0)
    assert stats["verification_runs"]["certificates_rechecked"] == 0

    def total(kind):
        return sum(t["elapsed_ns"] for t in events if t["category"] == kind) or None

    spans = sorted(
        (t["start_ns"], t["start_ns"] + t["elapsed_ns"]) for t in events if t["category"] == "generator"
    )
    end = duration = 0
    for lo, hi in spans:
        duration += max(0, hi - max(end, lo))
        end = max(end, hi)
    tr = u["trace"]
    return dict(
        status=report(u)["status"],
        wall=u["ns"],
        rss_kib=u["kib"],
        processes=u.get("peak_process_count"),
        samples=u["samples"],
        generator=duration or None,
        body_encoding=total("encoder"),
        composition_encoding=sum(t.get("composition_encode_ns", 0) for t in tr) or None,
        solver=total("solver"),
        certificate=None,
        boogie=sum(x["step"] == "Boogie and Z3" for x in events),
        direct=stats["direct_z3_checks_started"],
        bpl=sum(len(t.get("source", "").encode()) for t in tr),
        smt=sum(len(t.get("script", "").encode()) for t in tr),
        **{k + "_" + x: stats[k][x] for k in ("generation", "verdicts") for x in ("hits", "misses")},
    )


def audit(data, extra, probe):
    p = data["providers"]
    assert set(p) == set(VALUES) and set(data["cases"]) == set("23456") | set(SHAPES + LOOPS)
    assert extra["server"] == next(iter(data["tools"].values()))
    assert extra["stale"][1]["code"] == "Conflict" and ids(p["1"])["fn1"] in extra["stale"][1]["message"]
    rows = {}

    def inspect(label, row, expected, count, version=None, state=None, from_cache=False):
        assert ("commit" in row) == (not label.endswith("/base"))
        assert row["applied"]["manifest"]["language_version"] == "2.5.8.1.1"
        first, repeat = row["runs"]
        assert same(first) == same(repeat), label
        r = report(first)
        assert r["status"] == expected and all(
            u["reply"]["report"]["ok"] == (expected == "VERIFIED") for u in row["runs"]
        )
        assert len(r["checks"]) == count and {x["function"] for x in r["checks"]} == set(
            r.get("identities", {})
        )
        for x in r["checks"]:
            assert set(x["domains"]) == {"provided", "public"} and all(
                d["status"] == "inhabited" for d in x["domains"].values()
            )
            assert all(x[part] in ("verified", "error") for part in ("body", "refinement"))
        errors = [
            (part, x[part + "_counterexamples"][0])
            for x in r["checks"]
            for part in ("body", "refinement")
            if x[part] == "error"
        ]
        if expected != "VERIFIED" and not state:
            ((part, ce),) = errors
            assert part == ("refinement" if label == "p7" else "body")
            assert ce["status"] == ("unconfirmed" if version == "3" else "confirmed-source")
            assert ce["observed_outcome"] == dict(
                error=None, value=7 if version == "3" else 3 if "still" in label else -1
            )
        else:
            assert not errors
        dep = ids(p[version]) if version else None
        if version:
            a = row["applied"]
            assert a["manifest"]["dependencies"] == {"supply": version}
            caller = a["exports"][0]["impl_hash"]
            assert r["calls"] == [
                dict(
                    caller_impl_hash=caller,
                    callee_impl_hash=dep["fn1"],
                    required_contract_hash=dep["goal"],
                )
            ]
        else:
            assert not r.get("calls")
        if state:
            check_state(r, *state)
        if "commit" in row:
            if expected == "VERIFIED":
                assert row["commit"]["snapshot_id"] and row["published"]
                receipts = row["published"]
                assert len({r["runId"] for r, _ in receipts}) == len(receipts)
                assert len(receipts) == (
                    9 if version or label.startswith("main/down") or label == "rebind5" else 6
                )
                assert set(Counter(r["obligationHash"] for r, _ in receipts).values()) == {3}
                kinds = set()
                for receipt, o in row["published"]:
                    assert (
                        receipt["status"] == "VERIFIED"
                        and receipt["obligationHash"] == o["obligationHash"]
                    )
                    kinds.add(o["kind"])
                    if o["kind"] == "call_compatibility":
                        assert (
                            version
                            and o["calleeImplHash"] == dep["fn1"]
                            and o["callerImplHash"] == caller
                        )
                        assert o["callerRequiredContractHash"] == dep["goal"]
                assert kinds == {"body_conformance", "public_refinement"} | (
                    {"call_compatibility"} if version else set()
                )
            else:
                assert row["commit"]["code"] == (
                    "ValidationFailed" if state and not count else "VerificationFailed"
                )
        for i, u in enumerate(row["runs"]):
            trace(u, probe, version, dep, i == 0, from_cache)
            rows[label + ("/repeat" if i else "/first")] = (same(u), measure(u))

    for v, t in p.items():
        x = t["ops"]
        assert x[0]["version"] == v and x[1]["rules"][0]["predicate"] == f"result >= {MIN[v]}"
        assert x[2]["rules"][0]["predicate"] == f"result == {VALUES[v]}"
        body = "5i32 + 2" if v == "2" else str(VALUES[v])
        assert x[3]["canonical_body"] == "{ return " + body + "i32; }"
        assert t["applied"]["exports"][0]["impl_hash"] == ids(t)["fn1"]
        inspect("p" + v, t, "VERIFIED" if VALUES[v] >= MIN[v] else "REJECTED", 2)
    assert len({ids(p[v])["fn1"] for v in "134"}) == 1 and len({ids(p[v])["goal"] for v in "134"}) == 3
    assert len({ids(p[v])["fn1"] for v in "125"}) == 3 and len({ids(p[v])["api"] for v in "125"}) == 1
    for v in "15":
        assert extra[v]["applied"]["exports"] == p[v]["applied"]["exports"]
        inspect("rebind" + v, extra[v], "VERIFIED", 2 if v == "1" else 3)
    assert extra["5"]["ops"][-1]["expected_implementation"] == ids(p["1"])["fn1"]
    for group, subjects in [
        ("main", data["cases"]),
        ("supp", {**{k: extra[k] for k in SHAPES}, "5": extra}),
    ]:
        for k, pair in subjects.items():
            prefix = group + "/" + k + "/"
            if k in SHAPES and group == "supp":
                pos = pair["positive"]
                inspect(prefix + "positive", pos, "VERIFIED", 1, state=(pos["applied"], None))
            for tag in ["edit", "fresh"]:
                arm = pair[tag]
                target = arm["target"]
                start = arm["start"]
                assert ("base" in arm) == (tag == "edit")
                assert start["workspace_id"] == target["applied"]["workspace_id"]
                assert start["revision"] == 1
                assert target["applied"]["revision"] == (1 if k.isdigit() and tag == "fresh" else 2)
                if k.isdigit():
                    for receipt, v in zip(arm["imports"], ["1", k], strict=True):
                        assert (
                            receipt["snapshot_id"]
                            == (p if group == "main" else extra)[v]["commit"]["snapshot_id"]
                        )
                        assert receipt["verification_status"] == "unchecked"
                    author = arm.get("base", target)
                    assert author["ops"][3]["canonical_body"] == "{ supply::read() }"
                    assert author["ops"][2]["rules"][0]["predicate"] == "result >= 0"
                    if tag == "edit":
                        assert target["ops"] == [
                            dict(op="pin_dependency", name="supply", version=k, expected_version="1")
                        ]
                        assert target["applied"]["exports"] == start["exports"]
                        inspect(prefix + "base", arm["base"], "VERIFIED", 3, "1")
                    inspect(
                        prefix + tag, target, {"3": "UNKNOWN", "6": "REJECTED"}.get(k, "VERIFIED"), 3, k
                    )
                elif k in SHAPES:
                    n = int(group == "supp")
                    assert target["ops"][0]["rules"][0]["predicate"]["operator"] == "lt"
                    if tag == "edit":
                        assert [
                            op["rules"][0]["predicate"]["operator"]
                            for op in arm["base"]["ops"]
                            if op["op"] == "put_state_contract"
                        ] == ["ge", "ge"]
                    if tag == "edit":
                        inspect(prefix + "base", arm["base"], "VERIFIED", n, state=(start, None))
                    assert bool(target["ops"][1]["parents"]) == (k == "parent")
                    inspect(
                        prefix + tag,
                        target,
                        "REJECTED",
                        n,
                        state=(start, ids(target)),
                        from_cache=tag == "edit",
                    )
                else:
                    d = int(k == "down")
                    assert (
                        arm["loop"][0]["canonical_body"]
                        == "{ let mut i = 3i32; while i > 0i32 { i = i - %di32; } return i; }" % d
                    )
                    assert len(arm["refusals"]) == 2 and all(
                        x["reply"]["code"] == "ValidationFailed"
                        and "immutable local" in x["reply"]["message"]
                        for x in arm["refusals"]
                    )
                    assert (
                        target["ops"][0]["canonical_body"]
                        == "{ return 3i32" + (" - %di32" % d) * 3 + "; }"
                    )
                    if tag == "edit":
                        inspect(prefix + "base", arm["base"], "VERIFIED", 1)
                    inspect(prefix + tag, target, "VERIFIED" if d else "REJECTED", 2)
            assert rows[prefix + "edit/first"][0] == rows[prefix + "fresh/first"][0], prefix
    assert len(rows) == 94
    return rows


def attacks():
    data, extra = load("observer"), load("supplement-observer")

    def target(a, key="3"):
        return a["cases"][key]["edit"]["target"]

    def bad(a, kind):
        t = target(a)
        runs = t["runs"]
        if kind == "duplicate-body":
            for u in runs:
                report(u)["checks"][0] = report(u)["checks"][1]
        if kind == "changed-verdict":
            for u in runs:
                report(u)["status"] = "VERIFIED"
                u["reply"]["report"]["ok"] = True
        if kind == "omit-body":
            for u in runs:
                report(u)["checks"].pop()
        if kind == "wrong-callee":
            for u in runs:
                report(u)["calls"][0]["callee_impl_hash"] = ids(a["providers"]["2"])["fn1"]
        if kind == "stale-verdict":
            t["runs"] = a["cases"]["3"]["edit"]["base"]["runs"]
        if kind == "stronger-assumption":
            for q in runs[0]["trace"][0]["proof_inputs"].values():
                if q[-1]:
                    q[-1][0] = q[-1][0].replace("(-1)", "0")
        if kind == "changed-body":
            for q in runs[0]["trace"][0]["proof_inputs"].values():
                if q[3] == [["return", ["i32", 7]]]:
                    q[3][0][1][1] = 8
        if kind == "missing-component":
            for u in target(a, "parent")["runs"]:
                report(u)["state_composition_checks"].pop()
        if kind == "stale-publication":
            for _, o in target(a, "4")["published"]:
                if o["kind"] == "call_compatibility":
                    o["callerRequiredContractHash"] = ids(a["providers"]["1"])["goal"]
        if kind == "invented-replay":
            runs[0]["reply"]["cache_stats"]["certificates"]["replayed"] = 1
        if kind == "tampered-witness":
            for u in target(a, "6")["runs"]:
                for x in report(u)["checks"]:
                    if x.get("body_counterexamples"):
                        x["body_counterexamples"][0]["observed_outcome"]["value"] = 7

    rejected = []
    for kind in (
        "omit-body",
        "duplicate-body",
        "changed-verdict",
        "wrong-callee",
        "stale-verdict",
        "stronger-assumption",
        "changed-body",
        "missing-component",
        "stale-publication",
        "invented-replay",
        "tampered-witness",
    ):
        a = deepcopy(data)
        bad(a, kind)
        try:
            audit(a, extra, True)
        except AssertionError:
            rejected.append(kind)
        else:
            raise AssertionError(kind)
    goals = list(project())
    proofs = json.loads((HERE / "reflect.json").read_text())
    for i, goal in enumerate(goals):
        for field in ("points", "input", "valid"):
            proof = json.loads(proofs[2 * i]["wire"])
            if field == "points":
                proof[field].pop()
            elif field == "input":
                proof[field][0] = goals[i - 1][0]
            else:
                proof[field] = not proof[field]
            try:
                check(goal, proof)
            except AssertionError:
                rejected.append(str(i) + "/" + field)
            else:
                raise AssertionError((i, field))
    return len(rejected)


def main():
    assert __debug__
    print(oracle(), attacks(), "mutations refused", file=sys.stderr)
    baseline = None
    for prefix in ("", "pp-"):
        for kind in ("observer", "stock"):
            data = load(prefix + ("run-" if prefix else "") + kind)
            extra = load(prefix + ("extra-" if prefix else "supplement-") + kind)
            result = audit(data, extra, kind == "observer")
            if baseline is None:
                baseline = result
                writer = csv.DictWriter(
                    sys.stdout,
                    fieldnames=["capture", "label", *next(iter(result.values()))[1]],
                    lineterminator="\n",
                )
                writer.writeheader()
            assert set(result) == set(baseline)
            for k, (r, t) in result.items():
                ref, metrics = baseline[k]
                assert r == ref, k
                for name in (
                    "generation_hits",
                    "generation_misses",
                    "verdicts_hits",
                    "verdicts_misses",
                    "boogie",
                    "direct",
                ):
                    assert t[name] == metrics[name], (k, name)
                writer.writerow(dict(capture=prefix + kind, label=k, **t))
            assert sum(t["boogie"] for _, t in result.values()) == 46
            assert sum(t["direct"] for _, t in result.values()) == 54
            if prefix:
                assert max(t["processes"] for _, t in result.values()) >= 3
            print(
                prefix + kind,
                Counter(t["status"] for _, t in result.values()),
                max(t["rss_kib"] for _, t in result.values()),
                file=sys.stderr,
            )


if __name__ == "__main__":
    main()
