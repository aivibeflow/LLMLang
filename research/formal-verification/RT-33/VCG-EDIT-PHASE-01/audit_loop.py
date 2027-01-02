"""Independent bounded reevaluation of each split query and Boolean payload."""

import base64
from collections import Counter
import csv
import importlib.util
import sys

from audit_edit import HERE, ids, json, load, report, sha256

prior = HERE.parent / "VCG-SPLIT-LOOP-RANK-01"
spec = importlib.util.spec_from_file_location("split_audit", prior / "audit.py")
oracle = importlib.util.module_from_spec(spec)
spec.loader.exec_module(oracle)
bodies = json.loads((prior / "bodies.json").read_text())
predicate = "splits_slice(value, predicate)"


def payload(wire, manifest, row):
    fmt = "llmlang-bool-enumeration/v1"
    key = sha256(
        json.dumps(
            [fmt, manifest["language_version"], manifest["language_component_registry_digest"], wire],
            separators=(",", ":"),
        ).encode()
    ).hexdigest()
    assert row["history_query_digest"] == key and row["checked_certificate"]["format"] == fmt
    data = base64.b64decode(row["checked_certificate"]["payload"], validate=True)
    assert data[:64] == key.encode() and data[64:] == bytes([0, 0])
    decl, clause = oracle.parse(wire)
    assert decl == ["declare-const", "yielded", "Bool"] and clause[0] == "assert"
    for value in [True, False]:
        assert not oracle.evaluate(clause[1], {"yielded": value})


def audit(data, mode):
    ref = data["reference"]["cold"]
    original = ids(ref)["split"]
    stats = {}
    assert set(data) == set(bodies) | {"cpu", "server"}
    if mode != "stock":
        wires = [
            x["script"].split("\n", 4)[4].removesuffix("\n(check-sat)") for x in ref["runs"][0]["trace"]
        ]
        (boolean,) = [w for w in wires if "yielded Bool" in w]
        (normal,) = [w for w in wires if "matched Bool" in w]

    def inspect(name, row, key, fresh):
        impl = ids(row)["split"]
        assert row["source"]["canonicalBody"] == bodies[key]["canonicalBody"]
        assert row["source"]["providedContractHash"] == ids(ref)["split_contract"]
        assert row["applied"]["revision"] == (1 if key == "reference" else 2)
        assert any(x["impl_hash"] == impl for x in row["applied"]["exports"])
        expectation = {"reference": "VERIFIED", "unsupported": "UNSUPPORTED"}.get(key, "UNKNOWN")
        if key != "reference":
            assert row["commit"]["code"] == "VerificationFailed"
        else:
            assert impl == original
        assert len(row["runs"]) == 2
        for i, u in enumerate(row["runs"]):
            actual = report(u)
            assert actual["status"] == expectation and u["reply"]["report"]["ok"] == (key == "reference")
            sequence = actual["sequence_checks"]
            split = [x for x in sequence if x["predicate"] == predicate]
            assert all("checked_certificate" not in x for x in split)
            selected = [x for x in split if x["implementation_hash"] == impl]
            assert len(selected) == (0 if key == "unsupported" else 2)
            if selected:
                assert {x["kind"] for x in selected} == {"body_conformance", "public_refinement"}
                assert all(x["status"] == expectation for x in selected)
            if key != "reference":
                (old,) = [x for x in split if x["implementation_hash"] != impl]
                assert old["implementation_hash"] == original and old["status"] == "VERIFIED"
            (cert,) = [x for x in sequence if "checked_certificate" in x]
            assert (
                cert["predicate"] == "first_iterator_event(value)" and cert["kind"] == "body_conformance"
            )
            new = fresh and i == 0
            assert cert["certificate_evidence"]["source"] == ("generated" if new else "replayed")
            cache = u["reply"]["cache_stats"]
            assert cache["certificates"] == dict(generated=int(new), replayed=int(not new))
            changed = key not in ("reference", "unsupported")
            assert cache["direct_z3_checks_started"] == 2 * new + changed
            if mode != "stock":
                payload(boolean, row["applied"]["manifest"], cert)
                scripts = [
                    x["script"].split("\n", 4)[4].removesuffix("\n(check-sat)") for x in u["trace"]
                ]
                assert len(scripts) == 2 * new + changed and scripts.count(boolean) == scripts.count(
                    normal
                ) == int(new)
                for w in scripts:
                    if w == boolean:
                        continue
                    case = "reference" if w == normal else key
                    result = oracle.bounded(case, w)
                    assert result["head_rows"] == 118
                    assert (
                        sum(result["violations"].values())
                        == dict(reference=0, skip=37, stutter=37, repeat_tail=44)[case]
                    )
                    assert result["skipping_with_in_bounds_decrease"] == (21 if case == "skip" else 0)

            def span(category):
                return sum(x["elapsed_ns"] for x in u["events"] if x["category"] == category) or None

            assert sum(x["category"] == "certificate" for x in u["events"]) == int(mode == "spans")
            stats[name + ("/repeat" if i else "/first")] = dict(
                status=expectation,
                impl=impl,
                generated=int(new),
                checks=cache["direct_z3_checks_started"],
                hits=cache["verdicts"]["hits"],
                misses=cache["verdicts"]["misses"],
                generation_hits=cache["generation"]["hits"],
                generation_misses=cache["generation"]["misses"],
                generator=span("generator"),
                lower=span("lower"),
                encoding=span("encoder"),
                solver=span("solver"),
                certificate=span("certificate"),
                wall=u["ns"],
                rss=u["kib"],
                processes=u["peak_process_count"],
                bytes=sum(len(x["script"]) for x in u["trace"]) if mode != "stock" else None,
            )

    inspect("reference", ref, "reference", True)
    assert ref["commit"]["snapshot_id"]
    for key in set(bodies) - {"reference"}:
        for tag in ["edit", "fresh"]:
            pair = data[key][tag]
            assert pair["target"]["ops"][-1]["expected_implementation"] == original
            assert pair["base"]["applied"]["workspace_id"] == pair["target"]["applied"]["workspace_id"]
            if tag == "edit":
                inspect(key + "/base", pair["base"], "reference", True)
            inspect(key + "/" + tag, pair["target"], key, tag == "fresh")
        assert ids(data[key]["edit"]["target"]) == ids(data[key]["fresh"]["target"])
    assert len(stats) == 26
    return stats


if __name__ == "__main__":
    baseline = None
    for mode in ("stock", "observer", "spans"):
        results = audit(load("split-" + mode), mode)
        if baseline is None:
            baseline = results
            writer = csv.DictWriter(
                sys.stdout,
                fieldnames=["mode", "label", *next(iter(results.values()))],
                lineterminator="\n",
            )
            writer.writeheader()
        for name, row in sorted(results.items()):
            for field in (
                "impl",
                "status",
                "generated",
                "checks",
                "hits",
                "misses",
                "generation_hits",
                "generation_misses",
            ):
                assert baseline[name][field] == row[field]
            writer.writerow(dict(mode=mode, label=name, **row))
        print(
            mode,
            Counter(t["status"] for t in results.values()),
            {
                k: sum(t[k] or 0 for t in results.values())
                for k in (
                    "generated",
                    "checks",
                    "solver",
                    "certificate",
                    "wall",
                    "encoding",
                    "lower",
                    "bytes",
                )
            },
            max(t["rss"] for t in results.values()),
            file=sys.stderr,
        )
