"""Exercise checked first-byte induction on the selected Linux stdlib via HTTP MCP."""
import argparse
from base64 import b64decode
from collections import Counter
from hashlib import sha256
import json
import os
from pathlib import Path

from framing_certificates_target import FRAGMENTS, SEARCH, inspect
from package_certificates_target import queries_sent, traced_z3
from stdlib_certificates_target import ROOT, HISTORY, files
from verification_maintained_cache import session, scope, digest

KEY = SEARCH


def current_witness(rows, selector):
    # The same CString wire was published against successive trap assumptions.
    if selector == 9 and len(rows) in (6, 7):
        prior = "2bb7afbaa41d165258ddcec41985b7aa72380b5a3d63340091fb6db450d5e5d2"
        previous = "73269a7aed6c84b6213c937137c136178afd0c3824504baa64908efcfc0868b7"
        wave16 = "b153dcac3dc1a6c78524474f0c4bc6d48f6d47a90e445898685a1708957cfae6"
        wave17 = "f44c0373e79080a9f2571baeca6f4b7daab7b826d2b4fc0c1b0985370830fa44"
        wave18 = "3c62006c689c767e0b9feb9c4bc033a67fc3357d4d4654b1a270756407253dfa"
        active = "cc1bac2ad92a53bc313b3803fecc06cadfcfff788ac6ac64c5f84003c34c0bd2"
        expected = {prior, previous, wave16, wave17, wave18, active}
        if len(rows) == 7:
            active = "0af75fb35de38cbb0a8b4a27e12f42a67a0bc7a4d460d5bcdd1ff664925fcc73"
            expected.add(active)
        assert {r["obligationHash"] for r in rows} == expected
        return next(r for r in rows if r["obligationHash"] == active)
    only, = rows
    return only


def run(binary, root, store, source, mode, *, key=KEY, selector=6, size=1162):
    root.mkdir(parents=True)
    journal = root / "journal"
    os.environ["LLMLANG_TIMING_JOURNAL"] = str(journal)
    wrapper, logs = traced_z3(root)
    os.environ["Z3"] = str(wrapper)
    evidence = dict(mode=mode, store=store, server=sha256(binary.read_bytes()).hexdigest(),
                    archive=digest(files(source)), phases=[])
    state = root / "state"

    def call(phase, op, args):
        journal.write_text("")
        reply = client.call(op, args)
        counts = Counter()
        for event in map(json.loads, journal.read_text().splitlines()):
            if event["category"] == "solver":
                counts[event["step"]] += event.get("count", 1)
        row = dict(phase=phase, starts=counts["Z3"], batches=counts["Boogie and Z3"])
        if "cache_stats" in reply:
            stats = reply["cache_stats"]
            assert stats["direct_z3_checks_started"] == row["starts"]
            row.update(history=stats["verification_runs"], certificates=stats["certificates"])
        if op == "verify_workspace":
            report = reply["report"]["report"]
            assert reply["report"]["ok"]
            row.update(status=report["status"], projection=digest(reply["publication_projection"]))
            checks = report["sequence_checks"]
            row["checks"] = digest([{k: c.get(k) for k in (
                "implementation_hash", "kind", "rule_hash", "history_query_digest", "status")} for c in checks])
            selected, = (c for c in checks if c.get("history_query_digest") == key)
            if selector == 9:
                row["providers"] = selected["c_string_providers"]
                row["assumptions"] = selected["primitive_assumptions"]
                assert len(row["providers"]) == 2 and len(row["assumptions"]) == 1
                for provider in row["providers"]:
                    assert any(c["kind"] == "body_conformance" and c["status"] == "VERIFIED"
                               and all(c[k] == v for k, v in provider.items()) for c in checks)
            row["target"] = {k: selected.get(k) for k in (
                "implementation_hash", "rule_hash", "predicate", "status", "solver_check",
                "verification_run_reuse")}
        evidence["phases"].append(row)
        print(phase, row, flush=True)
        return reply

    with session(binary, state, store) as (client, _):
        for name in ("builtin", "syscalls"):
            call(name, "import_package", {"path": str(ROOT / name)})
        imported = call("import", "import_package", {"path": str(source)})
        evidence["version"] = imported["version_hash"]
        old = inspect(client, "stdlib")
        if selector == 9:
            prior = client.call("inspect_spg", {"package_name": "stdlib", "include_record_graph": True})["tables"]["verification_obligations"]
        evidence["rows"] = len(old)
        if selector in (7, 9) and mode != "publish":
            published = current_witness([r for r in old.values() if "certificate" in r
                          and b64decode(r["certificate"]["payload"], validate=True).startswith(key.encode())], selector)
            body = b64decode(published["certificate"]["payload"], validate=True)
            assert len(body) == size and body[64] == selector
            evidence["witness"] = dict(issuer=published["toolchainDigest"], run=published["runId"],
                                        digest=sha256(body).hexdigest(), obligation=published["obligationHash"])
        manifest = client.call("inspect_spg", {"package_name": "stdlib"})["manifest"]
        evidence["import_wires"] = sorted(queries_sent(logs, manifest))
        args = scope(client.call("open_workspace", {"package_name": "stdlib"}))
        if mode != "publish":
            call("cold", "verify_workspace", args)
            call("warm", "verify_workspace", args)
        pub = call("commit", "commit_workspace", args)
        new = inspect(client, "stdlib")
        if selector == 9:
            current = client.call("inspect_spg", {"package_name": "stdlib", "include_record_graph": True})["tables"]["verification_obligations"]
            assert prior.items() <= current.items()
            evidence.update(obligations=len(prior), added=sorted(current.keys() - prior.keys()))
        assert pub["version_hash"] == imported["version_hash"] and old.items() <= new.items()
        if mode == "publish":
            dst = Path(pub["package_path"])
            before, after = files(source), files(dst)
            assert before.keys() == after.keys()
            expected = HISTORY | ({"verification_obligations.dump", "verification_obligations.index.pb"} if selector == 9 else set())
            assert {k for k in before if before[k] != after[k]} == expected
            issued = {}
            for k, r in new.items():
                if k in old or "certificate" not in r:
                    continue
                cert = r["certificate"]
                payload = b64decode(cert["payload"], validate=True)
                assert cert["format"] == FRAGMENTS and r["status"] == "VERIFIED"
                issued[k] = dict(query=payload[:64].decode(), selector=payload[64],
                                 size=len(payload), digest=sha256(payload).hexdigest(),
                                 obligation=r["obligationHash"])
            print(len(new), issued, flush=True)
            target, = (r for r in issued.values() if r["selector"] == selector)
            assert target["query"] == key and target["size"] == size
            evidence.update(issued=issued, publication=digest(after), after=len(new))
            (root / "source").write_text(str(dst))
    if mode != "publish":
        with session(binary, state, store) as (client, _):
            args = scope(client.call("open_workspace", {"package_name": "stdlib"}))
            call("restart", "verify_workspace", args)
            inspect(client, "stdlib")
    evidence["wires"] = sorted(queries_sent(logs, manifest))
    (root / "data.json").write_text(json.dumps(evidence, indent=2, sort_keys=True) + "\n")


def compare(root):
    producer = json.loads((root / "publish/data.json").read_bytes())
    changed, = (root / "changed").read_text().splitlines()
    issued = producer["issued"][changed]
    assert issued["query"] == KEY and issued["selector"] == 6
    assert producer["rows"] == 178 and producer["after"] == 216
    records = {}
    semantics = set()
    for mode in ("previous", "consume", "damaged"):
        hits = 8 if mode == "consume" else 7
        expected = None
        for store in ("file", "sqlite"):
            r = json.loads((root / f"{mode}-{store}/data.json").read_bytes())
            assert r.pop("store") == store and r["mode"] == mode
            assert (r["archive"] == producer["publication"]) == (mode != "damaged")
            assert r["version"] == producer["version"] and r["rows"] == producer["after"]
            assert (r["server"] == producer["server"]) == (mode != "previous")
            assert len(r["import_wires"]) == 10 - hits
            assert [v["phase"] for v in r["phases"]] == [
                "builtin", "syscalls", "import", "cold", "warm", "commit", "restart"]
            assert [v["starts"] for v in r["phases"]] == [0, 0, 10 - hits, 3, 0, 0, 0]
            assert not any(v["batches"] for v in r["phases"])
            for row in r["phases"][3:]:
                history = row["history"]
                local = int(mode == "damaged" and row["phase"] != "cold")
                assert history["local_rows"] == local
                assert history["package_rows"] == hits
                assert history["certificates_rechecked"] == hits + local
                assert history["package_solver_checks_avoided"] == hits
                assert row["certificates"]["replayed"] == hits + local
                if row["phase"] == "commit":
                    continue
                t = row["target"]
                assert row["status"] == "PARTIALLY_VERIFIED"
                assert t["status"] == "VERIFIED" and t["predicate"] == "first_byte(bytes, needle)"
                semantics.add((row["checks"], row["projection"], t["implementation_hash"], t["rule_hash"]))
                if mode == "consume":
                    assert t["verification_run_reuse"] == dict(
                        source="package", certificate_rechecked=True, solver_check_avoided=True,
                        obligation_hash=issued["obligation"], run_id=changed)
                    assert not t["solver_check"]
                elif local:
                    # Local run IDs include creation time. Require an actual
                    # new row, then compare its proof identity across stores.
                    reuse = t["verification_run_reuse"]
                    run_id = reuse.pop("run_id")
                    assert len(run_id) == 64 and run_id != changed
                    assert reuse == dict(source="local", certificate_rechecked=True,
                                         solver_check_avoided=True, obligation_hash=issued["obligation"])
                else:
                    assert t["verification_run_reuse"] is None
            if expected is not None:
                assert expected == r
            expected = r
        records[mode] = expected
    assert len(semantics) == 1
    for field in ("wires", "import_wires"):
        old = set(records["previous"][field])
        assert old == set(records["damaged"][field])
        assert KEY in old and old - {KEY} == set(records["consume"][field])
    (root / "paired.json").write_text(json.dumps(dict(publish=producer, paired=records),
                                                   sort_keys=True, indent=2) + "\n")


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("mode", choices=["publish", "previous", "consume", "damaged", "compare"])
    p.add_argument("binary", type=Path, nargs="?")
    p.add_argument("root", type=Path)
    p.add_argument("--store", choices=["file", "sqlite"], default="sqlite")
    p.add_argument("--source", type=Path, default=ROOT / "stdlib")
    a = p.parse_args()
    if not __debug__:
        p.error("assertions required")
    if a.mode == "compare":
        compare(a.root)
    else:
        run(a.binary.resolve(), a.root.resolve(), a.store, a.source.resolve(), a.mode)
