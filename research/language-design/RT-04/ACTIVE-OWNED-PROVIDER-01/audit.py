"""Independent archive oracle. No collector or server imports."""

from collections import Counter
from copy import deepcopy
import gzip
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
BASE = "create-vault layout initial p1graph p1verify p1commit create-desk require link d1graph d1verify d1commit"
NEXT = "reopen rebind p2graph p2verify p2commit old stale repin d2graph d2verify d2commit"
COLD = "importvault importdesk restored coldgraph coldverify build0 valid0 moved0 alias0 build3 valid3 moved3 alias3"
MODES = [("consume", "send"), ("sample", "peek")]


def read(name):
    return json.loads(gzip.decompress((HERE / (name + ".gz")).read_bytes()))


def index(events, labels):
    assert [e["label"] for e in events] == labels.split()
    return {e["label"]: e.get("reply", e) for e in events}


def rules(t, ids, shape):
    decl = t["structures"][ids["ticket"]]["canonicalDeclaration"]
    assert decl["copyPolicy"] == ("copyable" if shape == "copyable" else "forbidden")
    assert decl["contractHash"] == ids["state"] and decl["name"] == "vault.Ticket"
    assert [x["name"] for x in decl["fields"]] == (["stamp"] if shape == "tagged" else []) + [
        "phase",
        "credit",
        "ready",
    ]

    def field(name, state="current"):
        return dict(field=dict(path=[name], state=state, role="self"))

    def binary(op, left, right):
        return dict(binary=dict(operator=op, left=left, right=right))

    lo = binary("ge", field("phase"), dict(integer="0"))
    hi = binary("le", field("phase"), dict(integer="1"))
    expected = {
        ("write", "invariant"): field("ready"),
        ("operation_exit", "invariant"): binary("and", lo, hi),
        ("operation_exit", "transition"): binary(
            "eq", field("credit", "before"), field("credit", "after")
        ),
    }
    result = {}
    for row in t["contract_rules"].values():
        k = (row["checkBoundary"], row["kind"])
        assert row["contractHash"] == ids["state"] and row["predicate"] == dict(state=expected[k])
        assert k not in result
        result[k] = row["ruleHash"]
    assert set(result) == set(expected)
    return result


def effects(rows, impl, ids, rule, v, callee=None):
    selected = [x for x in rows if x["implementation_hash"] == impl]
    d, s = ("p0_", "p1_") if callee else ("p1_", "p0_")
    writes = (
        [(d + "phase", [s + "phase"])]
        if v == "1"
        else [(d + "credit", [d + "credit"]), (d + "phase", [])]
    )
    exit_reads = [d + "phase"] + sum([r for _, r in writes], [])
    expected = [("write", "invariant", r, [w]) for w, r in writes]
    expected += [
        ("operation_exit", kind, exit_reads, [w for w, _ in writes])
        for kind in ("transition", "invariant")
    ]
    assert len(expected) == len(selected)
    for x in selected:
        item = (
            x["check_boundary"],
            x["rule_kind"],
            [r[0] for r in x["reads"]],
            [w[0] for w in x["writes"]],
        )
        assert item in expected and all(len(p) == 1 for p in x["reads"] + x["writes"])
        expected.remove(item)
        assert x["rule_hash"] == rule[item[:2]] and x["status"] == "VERIFIED"
        assert x["parameter_index"] == (0 if callee else 1)
        assert (x["layout_hash"], x["struct_impl_hash"], x["type_hash"], x["contract_hash"]) == tuple(
            ids[k] for k in ("layout", "ticket", "type", "state")
        )
        if callee:
            assert x["argument_slots"] == [1, 0] and x["callee_impl_hash"] == callee
            assert x["required_contract_hash"] == ids["plain"]


def result_lines(v, tag):
    for op in ("send", "peek"):
        for phase in (0, 1):
            dest = 1 - phase
            new = phase if v == "1" else 1
            fields = [op, ("blank", "active")[phase], new, -17, "true"] + tag + [phase, 29, "true"] + tag
            if op == "peek":
                fields.append(dest)
            yield " ".join(map(str, fields)) + "\n"


def native(c, shape, v, ids, provider, desk, pin, version):
    for level in ("0", "3"):
        row = c["build" + level]
        meta = row["build_inputs"]
        assert row["verification_status"] == "unchecked" and meta["optimize"] == (level == "3")
        assert row["target"] == meta["target"] == "linux-x86_64"
        assert row["version_hash"] == meta["version_hash"] == version
        assert row["imports"] == meta["imports"] == {"vault:native_package": pin}
        assert (
            row["resolved_dependencies"]
            == meta["resolved_dependencies"]
            == [dict(importer="desk", imports={}, library="vault", version_hash=pin)]
        )
        bindings = {(x["package_name"], x["impl_hash"], x["interface_hash"]) for x in meta["bindings"]}
        expected = {
            (name, p[k], p[k + "api"])
            for name, p, keys in [
                ("vault", provider, ["consume", "sample"]),
                ("desk", desk, ["send", "peek"]),
            ]
            for k in keys
        }
        assert bindings == expected and len(meta["bindings"]) == 4
        valid = c["valid" + level]
        for label in ("valid", "alias", "moved"):
            item = c[label + level]
            cc = item["cc"]
            assert (
                item["artifact"] == valid["artifact"]
                and "llmlang_native=" + row["artifact"] in cc["argv"]
            )
            assert "opt-level=" + level in cc["argv"]
            for k in ("send", "peek"):
                assert row["exports"]["desk." + k] == "llmlang_source_" + desk[k]
                assert row["exports"]["desk." + k] + " as " + k in item["source"]
            assert "Record_" + ids["ticket"] in item["source"]
            if label == "alias":
                assert "peek(&mut l,&l)" in item["source"] and cc["rc"] and "E0502" in cc["stderr"]
            if label == "moved":
                assert "send(&mut l,t)" in item["source"] and "t.credit" in item["source"]
                if shape == "copyable":
                    assert cc["rc"] == 0
                else:
                    assert cc["rc"] and "E0382" in cc["stderr"]
        assert valid["source"].count("stamp:73,") == (2 if shape == "tagged" else 0)
        assert all(f"phase:{n},credit:x,ready:true" in valid["source"] for n in (0, 1))
        assert valid["source"].count("(-17);") == valid["source"].count("(29);") == 4
        assert valid["cc"]["rc"] == valid["run"]["rc"] == 0
        assert valid["source"].count("send(&mut ledger, ticket)") == 2
        assert valid["source"].count("peek(&mut ledger, &ticket)") == 2
        assert valid["run"]["stdout"] == "".join(result_lines(v, [73] if shape == "tagged" else []))


def verify_response(r):
    assert r["report"]["ok"] and r["report"]["report"]["status"] == "VERIFIED" and not r["failures"]
    return r["report"]["report"]["state_mutation_checks"]


def matrix(lanes, shape, versions="12"):
    labels = BASE + f" {shape}1-vault {shape}1-desk"
    if versions == "12":
        labels += " " + NEXT + f" {shape}2-vault {shape}2-desk"
    a = index(lanes[shape], labels)
    ids = a["layout"]["identities"]
    desk = a["link"]["identities"]
    contexts = set()
    output = []
    for v in versions:
        p, d = "p" + v, "d" + v
        w = a["initial" if v == "1" else "rebind"]
        provider = w["identities"]
        table = a[p + "graph"]["tables"]
        rule = rules(table, ids, shape)
        pub = a[p + "commit"]["version_hash"]
        local = a[d + "commit"]["version_hash"]
        assert local == a["d1commit"]["version_hash"]
        assert a[d + "commit"]["imports"] == {"vault:native_package": pub}
        c = index(lanes[shape + v], COLD)
        for role in ("vault", "desk"):
            path = shape + v + "-" + role
            assert len(a[path]["files"]) == 36 and "package.pb" in a[path]["files"]
            assert next(e for e in lanes[shape + v] if e["label"] == "import" + role)["args"][
                "path"
            ].endswith("/" + path)
        assert c["importvault"]["version_hash"] == pub and c["importdesk"]["version_hash"] == local
        assert c["importdesk"]["imports"] == a[d + "commit"]["imports"]
        for prefix, edit in [(p, w), (d, a["link" if v == "1" else "repin"])]:
            for suffix in ("graph", "verify", "commit"):
                assert a[prefix + suffix]["revision"] == edit["revision"] == (2 if v == "1" else 1)
                event = next(x for x in lanes[shape] if x["label"] == prefix + suffix)
                assert event["args"]["workspace_id"] == edit["workspace_id"]
                if suffix != "graph":
                    assert event["args"]["expected_revision"] == edit["revision"]
        assert c["coldverify"]["revision"] == c["restored"]["revision"] == 0
        direct = verify_response(a[p + "verify"])
        rows = verify_response(a[d + "verify"])
        assert rows == verify_response(c["coldverify"]) and len(rows) == (12 if v == "1" else 16)
        assert len(direct) == (6 if v == "1" else 14)
        if v == "2":
            first = a["p1commit"]["version_hash"]
            assert first != pub and a["stale"]["code"] == "MissingDependency"
            assert first in a["stale"]["message"] and pub in a["stale"]["message"]
        for target, wrapper in MODES:
            owned = target == "consume"
            callid = desk[wrapper]
            impl = provider[target]
            if v == "2":
                assert a["repin"]["identities"][wrapper] == callid
                assert a["initial"]["identities"][target] != impl
                effects(direct, a["initial"]["identities"][target], ids, rule, "1")
            effects(direct, impl, ids, rule, v)
            effects(rows, impl, ids, rule, v)
            effects(rows, callid, ids, rule, v, impl)
            rec = dict(struct_impl_hash=ids["ticket"])
            params = [
                rec if owned else dict(borrow="shared", type=rec),
                dict(borrow="exclusive", type=rec),
            ]
            f = table["functions"][impl]
            body = f["semanticBody"]["body"]
            result = rec if owned else "I64"
            assert body["parameters"] == params and body["result"] == result

            def field(slot, key):
                return dict(field=dict(slot=slot, field=key))

            steps = [dict(bind=field(1, "phase"))]
            if v == "2":
                steps.append(dict(write=dict(field="credit", slot=1, value=field(1, "credit"))))
            steps.append(
                dict(
                    write=dict(
                        field="phase", slot=1, value=field(0, "phase") if v == "1" else dict(i64=1)
                    )
                )
            )
            assert body["steps"] == steps
            assert body["returned"] == dict(slot=0 if owned else 2)
            expr = (
                "dest.phase = source.phase;"
                if v == "1"
                else "dest.credit = dest.credit; dest.phase = 1i64;"
            )
            assert (
                " ".join(f["canonicalBody"].split())
                == "{ let old = dest.phase; "
                + expr
                + " return "
                + ("source" if owned else "old")
                + "; }"
            )
            context = set()
            for entry, graph in [(a[d + "verify"], a[d + "graph"]), (c["coldverify"], c["coldgraph"])]:
                caller = graph["tables"]["functions"][callid]
                arg = "ticket" if owned else "&*ticket"
                assert (
                    " ".join(caller["canonicalBody"].split())
                    == "{ vault::" + target + "(" + arg + ", &mut *ledger) }"
                )
                node = caller["semanticBody"]["body"]
                assert node["parameters"] == params[::-1] and node["result"] == result
                assert node["kind"] == "record_forward" and node["call"]["arguments"] == [1, 0]
                ref = node["call"]["reference"]
                assert (
                    ref["required_contract_hash"] == ids["plain"]
                    and ref["qualified_interface"] == "vault." + target
                )
                assert ref["required_interface_hash"] == provider[target + "api"]
                assert ref["function_signature_hash"] == f["functionSignatureHash"]
                upgrade = entry["dependency_upgrade"]
                assert upgrade["ok"] and len(upgrade["checks"]) == 2
                (x,) = [z for z in upgrade["checks"] if z["caller_impl_hash"] == callid]
                assert (
                    x["status"] == "VERIFIED"
                    and x["candidate_version"] == pub
                    and x["impl_hash"] == impl
                )
                assert x["candidate_interface_hash"] == ref["required_interface_hash"]
                assert (
                    x["required_contract_hash"]
                    == x["candidate_contract_hash"]
                    == x["provided_contract_hash"]
                    == ids["plain"]
                )
                assert x["refinement_proof"] == "identical_empty_contract"
                context.add(x["verification_context_hash"])
            assert len(context) == 1
            (key,) = context
            assert key not in contexts
            contexts.add(key)
            assert a[d + "commit"]["dependency_upgrade"] == a[d + "verify"]["dependency_upgrade"]
            output.append([shape, v, target, pub, local, impl, callid, key])
        native(c, shape, v, ids, provider, desk, pub, local)
    return output


def controls(primary, paired):
    assert set(primary) == {
        "compact",
        "tagged",
        "compact1",
        "compact2",
        "tagged1",
        "tagged2",
        "phase",
        "write",
        "credit",
        "copyable",
        "copyable1",
        "boundary",
    }
    assert set(paired) == {"copyable", "copyable1", "copyable2", "cross1", "cross2"}
    for k in ("phase", "credit", "write"):
        t = index(primary[k], f"create-vault layout {k} {k}graph {k}verify {k}commit")
        r = t[k + "verify"]["report"]["report"]
        assert r["status"] == "REJECTED" and t[k + "commit"]["code"] == "VerificationFailed"
        (x,) = [x for x in r["state_mutation_checks"] if x["status"] == "REJECTED"]
        assert x["implementation_hash"] == t[k]["identities"]["consume"] and x["parameter_index"] == 1
        before, after = x["before"], x["after"]
        assert all(before[f"p{i}_phase"] in (0, 1) and before[f"p{i}_ready"] for i in (0, 1))
        if k == "phase":
            assert x["check_boundary"] == "operation_exit" and after["p1_phase"] == 2
        if k == "credit":
            assert (
                x["rule_kind"] == "transition"
                and before["p1_credit"] != after["p1_credit"] == before["p0_credit"]
            )
        if k == "write":
            assert x["check_boundary"] == "write" and after["p1_ready"] is False
    b = index(
        primary["boundary"],
        BASE.split(" create-desk")[0]
        + " managedopen managed managedownedopen managedowned foreignopen foreign foreigngraph foreignverify explicitopen explicit"
        + " create-missing missingtype create-wrong mode create-desk promise create-cross nominals crossed"
        + " create-desklater laterbase later create-deskalias aliasbase alias create-desklocalmove localmovebase localmove",
    )
    for k, why in dict(
        managed="one exact region",
        managedowned="one exact region",
        explicit="empty or record_result",
        missingtype="missing exact record type",
        mode="selected prototype differs",
        crossed="incompatible record prototype",
        later="later use",
        localmove="one qualified tail call",
        alias="overlapping record loans",
    ).items():
        assert why in b[k]["message"] and b[k]["code"] == (
            "InvalidArguments" if k.startswith("managed") else "ValidationFailed"
        )
    assert b["foreignverify"]["report"]["report"]["status"] == "UNSUPPORTED"
    assert b["nominals"]["identities"]["ticket"] != b["nominals"]["identities"]["otherticket"]
    for v in "12":
        x = index(paired["cross" + v], "vault desk")
        assert x["desk"]["code"] == "MissingDependency"
        assert x["vault"]["version_hash"] in x["desk"]["message"]
        for i in "12":
            assert paired["copyable" + i][0]["reply"]["version_hash"] in x["desk"]["message"]


def additional(lanes):
    for mode in ("ordinary", "stronger"):
        a = index(lanes[mode], BASE.split(" require")[0] + " strong use unusedgraph unusedverify")
        assert a["strong"]["identities"]["sampleapi"] != a["initial"]["identities"]["sampleapi"]
        assert a["use"]["code"] == "ValidationFailed"
        assert (
            "incompatible record prototype"
            if mode == "ordinary"
            else "changed record provider interface"
        ) in a["use"]["message"]
        assert (
            a["unusedverify"]["report"]["ok"] and not a["unusedverify"]["dependency_upgrade"]["checks"]
        )
    c = index(lanes["cleanup"], "create-vault layout cleanup consume alonegraph aloneverify alonecommit")
    assert (
        "without cleanup" in c["consume"]["message"]
        and c["aloneverify"]["report"]["ok"]
        and c["alonecommit"]["version_hash"]
    )
    f = index(
        lanes["foreign"],
        BASE.split(" create-desk")[0] + " open declare foreigngraph foreignverify foreigncommit",
    )
    assert f["foreignverify"]["report"]["report"]["status"] == "UNSUPPORTED"
    assert f["foreigncommit"]["code"] == "VerificationFailed"
    assert any(
        x["evidence"]["implementation_hash"] == f["declare"]["identities"]["external"]
        and "no model" in x["evidence"]["reason"]
        for x in f["foreignverify"]["failures"]
    )


def reject(fn):
    try:
        fn()
    except AssertionError:
        return
    raise ValueError("mutation survived")


def attacks(data):
    def wrong(k):
        a = deepcopy(data)
        entries = a["compact"]

        def event(label, lane="compact"):
            return next(x for x in a[lane] if x["label"] == label)

        v = event("d2verify")["reply"]
        rows = v["report"]["report"]["state_mutation_checks"]
        edge = next(x for x in rows if "argument_slots" in x)
        if k == 0:
            entries.pop()
        if k == 1:
            entries.append(entries[-1])
        if k == 2:
            v["report"]["ok"] = False
        if k == 3:
            rows.remove(edge)
        if k == 4:
            edge["argument_slots"].reverse()
        if k == 5:
            edge["required_contract_hash"] = "f" * 64
        if k == 6:
            edge["reads"] = [["p1_stamp"]]
        if k == 7:
            event("importvault", "compact1")["reply"] = event("importvault", "compact2")["reply"]
        if k == 8:
            event("valid3", "compact1")["run"]["stdout"] = event("valid3", "compact2")["run"]["stdout"]
        if k == 9:
            event("moved0", "compact1")["cc"]["rc"] = 0
        if k == 10:
            event("build3", "compact1")["reply"]["build_inputs"]["bindings"].pop()
        if k == 11:
            event("d1verify")["args"]["expected_revision"] = 0
        if k == 12:
            event("coldverify", "compact2")["reply"]["dependency_upgrade"]["checks"][0][
                "verification_context_hash"
            ] = ""
        if k == 13:
            event("d2graph")["reply"]["tables"]["functions"][
                event("link")["reply"]["identities"]["send"]
            ]["semanticBody"]["body"]["parameters"].reverse()
        matrix(a, "compact")

    for k in range(14):
        reject(lambda: wrong(k))


def main():
    assert __debug__
    primary, paired = [read(k)["lanes"] for k in ("primary", "paired")]
    signatures = []
    for shape in ("compact", "tagged"):
        signatures += matrix(primary, shape)
    copy = matrix(paired, "copyable")
    assert copy[:2] == matrix(primary, "copyable", "1")
    signatures += copy
    controls(primary, paired)
    attacks(primary)
    for name in ("boundary", "repeated"):
        additional(read(name)["lanes"])
    print("layout version operation provider consumer implementation caller context")
    for row in signatures:
        print(*row)
    assert len({x[-1] for x in signatures}) == 12
    if len(sys.argv) == 1:
        stale = read("overwritten")["lanes"]
        for shape in ("compact", "tagged"):
            a = index(stale[shape], BASE + " " + NEXT)
            assert a["p1commit"]["package_path"] == a["p2commit"]["package_path"]
            assert (
                stale[shape + "1"][0]["reply"]["version_hash"]
                == a["p2commit"]["version_hash"]
                != a["p1commit"]["version_hash"]
            )
            assert stale[shape + "1"][1]["reply"]["imports"] == a["d2commit"]["imports"]
        g = read("gates")["lanes"]
        assert [g[k][0]["reply"]["code"] for k in ["baseline", "default"]] == [
            "InvalidArguments",
            "UnsupportedProfile",
        ]
        assert (
            "static structure invariants"
            in read("qualification")["lanes"]["qualification"][-1]["reply"]["message"]
        )
        assert (
            "one synchronous scalar write" in read("double")["lanes"]["cleanup"][-1]["reply"]["message"]
        )
        for name in [
            "qualification",
            "overwritten",
            "double",
            "gates",
            "primary",
            "paired",
            "boundary",
            "repeated",
        ]:
            raw = read(name)
            rows = [x for v in raw["lanes"].values() for x in v]
            print(
                name,
                "MCP calls, errors, ns, rustc calls, ns, observed native runs, ns",
                sum("tool" in x for x in rows),
                sum(x.get("error", False) for x in rows),
                sum(x.get("elapsed", 0) for x in rows),
                sum("cc" in x for x in rows),
                sum(x.get("cc", {}).get("ns", 0) for x in rows),
                sum("run" in x for x in rows),
                sum(x.get("run", {}).get("ns", 0) for x in rows),
                file=sys.stderr,
            )


if __name__ == "__main__":
    if len(sys.argv) > 1:
        HERE = Path(sys.argv[1])
    main()
