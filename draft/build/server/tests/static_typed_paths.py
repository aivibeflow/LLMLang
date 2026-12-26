"""Check signed and qualified static result proofs through ordinary MCP and cold Git recovery."""

import base64
import json
import subprocess
import sys
from hashlib import sha256
from pathlib import Path
from tempfile import TemporaryDirectory

from static_certificate_scope import check_wire, digest, git_recovery, tables
from static_initializer import constructor, slot
from static_state_models import cache_controls, check_models
from unified_cycle_e2e import apply, entry, publish, scope
from unified_duplicates_e2e import create, session
from unified_typed_paths import defs

OWNER = "statics"


def prepare(c, embedded=True, left=-2, right=7, lower=-20):
    promise = f"record_result(left.x = {left}, right.x = {right})"
    ops = list(defs(OWNER, promise=promise, embedded=embedded))
    contracts = {op["id"]: op for op in ops if op["op"] == "put_state_contract"}
    contracts["cellrules"]["rules"][0]["predicate"]["right"]["value"] = lower
    contracts["finishrules"]["rules"][0]["predicate"] = {
        "op": "binary",
        "operator": "eq",
        "left": {"op": "field", "role": "self", "state": "current", "path": ["right", "x"]},
        "right": {"op": "int", "value": 7},
    }
    w = apply(c, create(c, OWNER), "defs", {"op": "put_contract", "id": "empty", "rules": []}, *ops)
    ids = w["identities"]
    ids.update(state=ids["finish"], claim=ids["mapping"])
    main = entry(OWNER, "main", "() -> ExitStatus", "{ return 9i32; }", ids["empty"])
    for i in (0, 2):
        main[i].update(arch="x86_64", os="linux")
    return apply(c, w, "entry", *main), ids


def make(ids, left="-2i32", right="7i32"):
    prefix = "Record_" + ids["cell"] + " { x: "
    src = "{ Record_" + ids["state"] + " { left: " + prefix + left + " }, right: " + prefix + right + " } } }"
    return constructor(ids, "", canonical_body=src)


def equation(manifest, ids, n, body):
    name = digest(
        [
            "guarded-component/v1",
            ids["init"],
            ids["finishtype"],
            ids["finishlayout"],
            ids["finish"],
            ids["finishtype"],
            ids["finishlayout"],
            ids["finishrules"],
            [],
        ]
    )
    values = (f"(- {-n})", "7")
    script = "".join(f"(define-fun component_{name}_{i} () Int {v})\n" for i, v in enumerate(values))
    goal = []
    for i, v in enumerate(values):
        script += (
            f"(define-fun result_{i} () Int component_{name}_{i})\n(define-fun expected_{i} () Int {v})\n"
        )
        goal.append(f"(and (<= (- 2147483648) result_{i} 2147483647) (= result_{i} expected_{i}))")
    guarantee = "(and " + " ".join(goal) + ")"
    job = {
        k: body[k]
        for k in (
            "implementation_hash",
            "struct_impl_hash",
            "contract_hash",
            "rule_hash",
            "kind",
            "signature",
            "typed_paths",
        )
    }
    job["record_result"] = {
        "inputs": {},
        "result": {"left.x": "result_0", "right.x": "result_1"},
        "expected": {"left.x": "expected_0", "right.x": "expected_1"},
        "script": script,
        "guarantee": guarantee,
    }
    job["context_hash"] = digest(["llmlang-record-result-paths/v1", job])
    assert job["context_hash"] == body["context_hash"], job
    wire = script + f"(assert (not {guarantee}))\n"
    fmt = "llmlang-sequence-valuation/v1"
    key = digest(
        [
            "closed-record-valuation/v1",
            fmt,
            manifest["language_version"],
            manifest["language_component_registry_digest"],
            job,
            wire,
        ]
    )
    assert key == body["record_equation_key"] == body["certificate_evidence"]["query_digest"]
    assert body["checked_certificate"]["format"] == fmt
    payload = base64.b64decode(body["checked_certificate"]["payload"], validate=True)
    assert payload == key.encode() + bytes(3)
    if body["solver_check"]:
        for q, expected in [
            (wire, "unsat"),
            (wire.replace("= result_0 expected_0", "= result_0 expected_1"), "sat"),
        ]:
            assert (
                subprocess.check_output(
                    ["z3", "-in"], input=q + "(check-sat)\n", text=True, timeout=5
                ).strip()
                == expected
            )
    return {
        "query": key,
        "wire_sha256": sha256(wire.encode()).hexdigest(),
        "wire_bytes": len(wire),
        "payload_bytes": len(payload),
        "payload_sha256": sha256(payload).hexdigest(),
    }


def inspect(c, w, selected, phase, package=None):
    response = c.call("verify_workspace", scope(w))
    report = response["report"]["report"]
    assert response["report"]["ok"], report
    stats = response["cache_stats"]
    assert stats["verdicts"]["hits"] == (0 if phase in ("first", "cold", "damaged") else 5)
    check_models(report, stats["verdicts"]["hits"])
    cert = stats["certificates"]
    counts = {
        "first": (9, 4, 0),
        "edit": (4, 4, 4),
        "warm": (0, 0, 4 * len(selected)),
        "cold": (5, 0, 8),
        "restart": (0, 0, 8),
        "damaged": (13, 8, 0),
    }
    assert (stats["direct_z3_checks_started"], cert["generated"], cert["replayed"]) == counts[phase], stats
    assert not stats["boogie_batches_started"]
    assert len(report["state_construction_checks"]) == 3 * len(selected)
    assert len(report["record_result_checks"]) == len(selected)
    out = []
    for ids, n in selected:
        init = ids["init"]
        (body,) = [v for v in report["record_result_checks"] if v["implementation_hash"] == init]
        assert body["kind"] == "body_conformance" and body["status"] == "VERIFIED"
        assert body["contract_hash"] == ids["claim"]
        paths = body["typed_paths"]
        assert paths["inputs"] == {} and paths["premises"]["input"] == []
        assert paths["result"] == {"left.x": "I32", "right.x": "I32"}
        rows = {
            tuple(v["component_path"]): v
            for v in report["state_construction_checks"]
            if v["implementation_hash"] == init
        }
        assert set(rows) == {(), ("left",), ("right",)}
        for path, row in rows.items():
            part = "cell" if path else "finish"
            assert row["status"] == "VERIFIED" and "static_revision" not in row
            assert row["check_boundary"] == ("write" if path else "operation_exit")
            assert row["struct_impl_hash"] == ids[part]
            for key in ("type", "layout"):
                assert (
                    row[key + "_hash"] == ids[part + key]
                    and row["root_" + key + "_hash"] == ids["finish" + key]
                )
            assert row["contract_hash"] == ids[part + "rules"]
            assert row["root_struct_impl_hash"] == ids["finish"]
        row = rows[()]
        assert row["state"] == {"left.x": n, "right.x": 7}
        assert len({v["certificate_query_digest"] for v in rows.values()}) == 3
        assert row["solver_check"] == (phase in ("first", "damaged") or (phase == "edit" and n == -3))
        children = {}
        for side, v in [("left", f"(- {-n})"), ("right", "7")]:
            child = rows[(side,)]
            subject = digest(
                [
                    "closed-component-construction/v1",
                    init,
                    ids["cell"],
                    ids["cellrules"],
                    ids["celltype"],
                    ids["celllayout"],
                    ids["finish"],
                    ids["finishtype"],
                    ids["finishlayout"],
                    [side],
                ]
            )
            x = f"slot_{subject}_0"
            wire = f"(set-logic QF_LIA)\n(declare-const {x} Int)\n(assert (= {x} {v}))\n(assert (not (>= {x} (- 20))))\n(check-sat)\n(exit)\n"
            children[side], _, _ = check_wire(w["manifest"], child, child["solver_check"], wire)
        typed = equation(w["manifest"], ids, n, body)
        for check in [body, *rows.values()]:
            assert check["solver_check"] == row["solver_check"]
            if package:
                hit = check["verification_run_reuse"]
                assert hit["source"] == "package" and hit["certificate_rechecked"]
                run = package["verification_runs"][hit["run_id"]]
                assert run["certificate"] == check["checked_certificate"]
                assert package["verification_obligations"][run["obligationHash"]]["callerImplHash"] == init
        premise = digest(
            [
                "closed-component-construction/v1",
                init,
                ids["finish"],
                ids["finishrules"],
                ids["finishtype"],
                ids["finishlayout"],
                ids["finish"],
                ids["finishtype"],
                ids["finishlayout"],
                [],
            ]
        )
        wire = "(set-logic QF_LIA)\n"
        for i, v in enumerate((f"(- {-n})", "7")):
            wire += f"(declare-const slot_{premise}_{i} Int)\n(assert (= slot_{premise}_{i} {v}))\n"
        wire += f"(assert (not (= slot_{premise}_1 7)))\n(check-sat)\n(exit)\n"
        proof, _, _ = check_wire(w["manifest"], row, row["solver_check"], wire)
        out.append(
            dict(
                proof,
                children=children,
                equation=typed,
                slot=ids["counter"],
                claim=ids["claim"],
                result=body["context_hash"],
            )
        )
    return out


def controls(binary, root, store):
    with session(binary, root / "good", store) as c:
        w, ids = prepare(c, False)
        for i, expr in enumerate(
            ["(2147483647i32 + 1i32) - 1i32", "-2i16", "(-2147483648i32 * -1i32) + -1i32", "-2i32 / 1i32"]
        ):
            msg = c.call(
                "apply_change_set",
                {**scope(w), "idempotency_key": f"bad{i}", "operations": [make(ids, expr)]},
                succeeds=False,
            )
            assert ["overflowing signed", "nested static", "overflowing signed", "expected a guarded"][
                i
            ] in msg["message"], msg
        w = apply(c, w, "arith", make(ids, "(-4i32 * 2i32) + 6i32", "10i32 - 3i32"))
        ids.update(w["identities"])
        for i, s in enumerate(
            [
                slot(ids, "0" * 64),
                slot(dict(ids, claim=ids["empty"]), ids["init"]),
                slot(dict(ids, state=ids["start"]), ids["init"]),
            ]
        ):
            msg = c.call(
                "apply_change_set",
                {**scope(w), "idempotency_key": f"stale{i}", "operations": [s]},
                succeeds=False,
            )
            assert "unsupported static initializer" in msg["message"], msg
        w = apply(c, w, "ok", slot(ids, ids["init"]))
        rr = c.call("verify_workspace", scope(w))
        assert rr["report"]["ok"], rr
        publish(c, w)
        assert (
            subprocess.run(
                [c.call("build_package", {"package_name": OWNER, "target": "linux-x86_64"})["artifact"]],
                check=False,
            ).returncode
            == 9
        )
    for index, (claim, actual) in enumerate([((7, -2), (-2, 7)), ((-21, 7), (-21, 7)), ((-2, 8), (-2, 8))]):
        with session(binary, root / f"invalid{index}", store) as c:
            w, ids = prepare(c, True, *claim)
            w = apply(c, w, "body", make(ids, *(f"{n}i32" for n in actual)))
            ids.update(w["identities"])
            rr = c.call("verify_workspace", scope(w))
            assert not rr["report"]["ok"]
            r = rr["report"]["report"]
            bad = [x["component_path"] for x in r["state_construction_checks"] if x["status"] == "REJECTED"]
            assert bad == [[], [["left"]], [[]]][index]
            (body,) = r["record_result_checks"]
            assert body["status"] == ("VERIFIED" if index else "REJECTED")
            msg = c.call(
                "apply_change_set",
                {**scope(w), "idempotency_key": "select", "operations": [slot(ids, ids["init"])]},
                succeeds=False,
            )
            assert ("violates invariant" if index else "integer record_result") in msg["message"], msg
            c.call("commit_workspace", scope(w), succeeds=False)


def flat(binary, root, store):
    from static_initializer import layouts
    from unified_static_contract_e2e import declaration

    with session(binary, root / "flat", store) as c:
        ops = declaration(0)
        ops[0]["rules"][0]["predicate"]["right"]["value"] = -42
        claim = {
            "op": "put_contract",
            "id": "claim",
            "rules": [{"kind": "ensures", "predicate": "record_result(n = -42, other = -128)"}],
        }
        w = apply(c, create(c, OWNER), "defs", *ops, *layouts(), claim)
        ids = w["identities"]
        main = entry(OWNER, "main", "() -> ExitStatus", "{ return 9i32; }", ids["empty"])
        for i in (0, 2):
            main[i].update(arch="x86_64", os="linux")
        w = apply(c, w, "entry", *main)
        w = apply(c, w, "signed", constructor(ids, "n: (-6i8 * 8i8) + 6i8, other: -128i8"))
        ids.update(w["identities"])
        w = apply(c, w, "slot", slot(ids, ids["init"]))
        rr = c.call("verify_workspace", scope(w))
        assert rr["cache_stats"]["direct_z3_checks_started"] == 3
        report = rr["report"]["report"]
        assert report["state_construction_checks"][0]["state"] == {"n": -42, "other": -128}
        assert report["record_result_checks"][0]["typed_paths"]["result"] == {"n": "I8", "other": "I8"}
        assert rr["report"]["ok"], rr
        publish(c, w)
        assert (
            subprocess.run(
                [c.call("build_package", {"package_name": OWNER, "target": "linux-x86_64"})["artifact"]],
                check=False,
            ).returncode
            == 9
        )


def changed_child(binary, root, store):
    with session(binary, root / "premise", store) as c:
        previous = set()
        for bound, starts, issued in [(-20, 9, 4), (-19, 7, 4), (-1, 7, 2)]:
            w, ids = prepare(c, lower=bound)
            w = apply(c, w, "first", make(ids))
            ids.update(w["identities"])
            if bound != -1:
                w = apply(c, w, "select", slot(ids, ids["init"]))
            r = c.call("verify_workspace", scope(w))
            assert r["report"]["ok"] == (bound != -1)
            stats = r["cache_stats"]
            assert stats["direct_z3_checks_started"] == starts
            assert stats["verdicts"]["hits"] == (0 if bound == -20 else 2)
            assert stats["certificates"] == {"generated": issued, "replayed": 0}
            report = r["report"]["report"]
            rows = report["state_construction_checks"]
            assert [v["component_path"] for v in rows if v["status"] == "REJECTED"] == (
                [["left"]] if bound == -1 else []
            )
            checks = rows + report["record_result_checks"]
            queries = {
                v["certificate_evidence"]["query_digest"] for v in checks if "certificate_evidence" in v
            }
            assert len(queries) == issued and queries.isdisjoint(previous)
            previous.update(queries)


def exercise(binary, root, store, damage):
    changed_child(binary, root, store)
    flat(binary, root, store)
    controls(binary, root, store)
    with session(binary, root / "src", store) as c:
        w, ids = prepare(c)
        selected = []
        for index, n in enumerate([-2, -3]):
            if index:
                w = c.call("open_workspace", {"package_name": OWNER})
                claim = {
                    "op": "put_contract",
                    "id": "claim",
                    "rules": [{"kind": "ensures", "predicate": "record_result(left.x = -3, right.x = 7)"}],
                }
                w = apply(c, w, "repin", claim)
                ids = dict(ids, claim=w["identities"]["claim"])
            w = apply(c, w, "body" + str(index), make(ids, str(n) + "i32"))
            ids.update(w["identities"])
            w = apply(c, w, "slot" + str(index), slot(ids, ids["init"], previous=ids.get("counter")))
            ids.update(w["identities"])
            if not index:
                w = apply(c, w, "shared", slot(ids, ids["init"], "shared"))
            selected.append((ids, n))
            result = inspect(c, w, selected, "edit" if index else "first")
            assert inspect(c, w, selected, "warm") == result
            version = publish(c, w)
            stats = version["cache_stats"]
            assert stats["direct_z3_checks_started"] == stats["boogie_batches_started"] == 0
            assert stats["certificates"] == {"generated": 0, "replayed": 4 * (index + 1)}
            assert stats["verdicts"]["hits"] == 5
            data = tables(c)
            if not index:
                old = version
                before = data
                archive = git_recovery(root / "prior", version)
                old_result = result
        assert result[0]["result"] != result[1]["result"]
        assert result[0]["query"] != result[1]["query"]
        # Publication binds the entire selected input. Recheck an unchanged
        # wire under a fresh obligation while keeping the prior Git snapshot.
        assert old_result == result[:1]
        assert before["verification_obligations"].keys().isdisjoint(data["verification_obligations"])
        assert before["verification_runs"].keys().isdisjoint(data["verification_runs"])
        assert old["version_hash"] != version["version_hash"]
        assert before["functions"].items() <= data["functions"].items()
        assert len(data["versions"]) == 1 and selected[0][0]["counter"] not in data["static_variables"]
        assert len(data["static_variables"]) == 2
        assert sum("certificate" in r for r in data["verification_runs"].values()) == 8
        clean = git_recovery(root, version)
    with session(binary, root / "archive", store) as c:
        prior = c.call("import_package", {"path": str(archive / OWNER)})
        assert prior["version_hash"] == old["version_hash"] and tables(c) == before
    for restart in (False, True):
        with session(binary, root / "target", store) as c:
            if not restart:
                restored = c.call("import_package", {"path": str(clean / OWNER)})
                assert restored["version_hash"] == version["version_hash"]
            assert tables(c) == data
            w = c.call("open_workspace", {"package_name": OWNER})
            assert inspect(c, w, selected, "restart" if restart else "cold", data) == result
            if restart:
                built = c.call("build_package", {"package_name": OWNER, "target": "linux-x86_64"})
                assert subprocess.run([built["artifact"]], check=False).returncode == 9
    cache_controls(binary, root / "target", store, OWNER)
    for mode, missed in [("damaged", 8), ("roles", 2), ("stale", 2), ("large", 0)]:
        bad = root / mode
        subprocess.run([damage, clean / OWNER, bad, mode], check=True)
        with session(binary, root / ("repair" + mode), store) as c:
            assert c.call("import_package", {"path": str(bad)})["version_hash"] == version["version_hash"]
            w = c.call("open_workspace", {"package_name": OWNER})
            if mode == "damaged":
                assert inspect(c, w, selected, mode) == result
                continue
            rr = c.call("verify_workspace", scope(w))
            assert rr["report"]["ok"]
            stats = rr["cache_stats"]
            assert stats["verdicts"]["hits"] == stats["boogie_batches_started"] == 0
            assert stats["direct_z3_checks_started"] == 5 + missed and stats["certificates"] == {
                "generated": missed,
                "replayed": 8 - missed,
            }, stats
            assert stats["verification_runs"]["package_rows"] == 8 - missed
    return {"previous": old["version_hash"], "current": version["version_hash"], "proofs": result}


if __name__ == "__main__":
    with TemporaryDirectory() as tmp:
        results = [
            exercise(Path(sys.argv[1]).resolve(), Path(tmp) / store, store, sys.argv[2])
            for store in ("file", "sqlite")
        ]
        assert results[0] == results[1]
        baseline = json.loads(
            (Path(__file__).resolve().parents[3] / "reports/static-typed-paths.json").read_text()
        )
        projected = [
            {k: v for k, v in proof.items() if k not in ("children", "equation")}
            for proof in results[0]["proofs"]
        ]
        assert dict(results[0], proofs=projected) == baseline
        print(json.dumps(results[0], sort_keys=True, indent=2))
