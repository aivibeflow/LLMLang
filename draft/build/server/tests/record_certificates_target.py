"""Publish and recheck exact DecimalDigits equation certificates through HTTP MCP."""
import argparse
from base64 import b64decode
from collections import Counter
from hashlib import sha256
import json
import os
from pathlib import Path

from cstring_certificates_target import linked
from framing_certificates_target import inspect, validate
from package_certificates_target import queries_sent, traced_z3
from stdlib_certificates_target import ROOT, HISTORY, files
from verification_maintained_cache import session, scope, digest

FORMAT = "llmlang-u64-decimal/v1"
WIRE = "ac60a171102d1fa8bbaa58ce1b72af0772d47b8de055fd9bb76ddd7e7cc6fd11"
ROLES = ["body_conformance", "public_refinement", "call_refinement"]


def owner(binary, work, store, source, mode):
    work.mkdir(parents=True)
    wrapper, logs = traced_z3(work)
    journal = work / "events"
    os.environ.update(Z3=str(wrapper), LLMLANG_TIMING_JOURNAL=str(journal))
    state = work / "state"
    result = dict(store=store, mode=mode, binary=sha256(binary.read_bytes()).hexdigest(),
                  archive=digest(files(source)), phases=[])

    def call(phase, method, args):
        journal.write_text("")
        reply = client.call(method, args)
        counts = Counter()
        for event in map(json.loads, journal.read_text().splitlines()):
            if event["category"] == "solver":
                counts[event["step"]] += event.get("count", 1)
            if event["category"] == "certificate" and event["step"] == FORMAT:
                counts[event["status"]] += event.get("count", 1)
        row = dict(phase=phase, starts=counts["Z3"], passed=counts["passed"], refused=counts["failed"])
        assert not counts["Boogie and Z3"]
        if "cache_stats" in reply:
            stats = reply["cache_stats"]
            assert stats["direct_z3_checks_started"] == row["starts"]
            row.update(history=stats["verification_runs"], certificates=stats["certificates"])
        if method == "verify_workspace":
            report = reply["report"]["report"]
            assert reply["report"]["ok"] and report["status"] == "PARTIALLY_VERIFIED"
            row.update(status=report["status"], projection=digest(reply["publication_projection"]))
            checks = report["record_result_checks"]
            assert [c["kind"] for c in checks] == ROLES
            identical = [{k: v for k, v in c.items() if k not in (
                "record_equation_key", "solver_check", "checked_certificate", "certificate_evidence",
                "verification_run_reuse")} for c in checks]
            assert all(c["status"] == "VERIFIED" for c in identical)
            assert result.setdefault("roles", identical) == identical
            row["hits"] = {}
            for c in checks:
                if mode == "previous":
                    assert "record_equation_key" not in c
                    continue
                cert = c["checked_certificate"]
                body = b64decode(cert["payload"], validate=True)
                key = c["record_equation_key"]
                assert cert["format"] == FORMAT and len(body) == 224 and body[:64].decode() == key
                assert c["certificate_evidence"]["wire_digest"] == WIRE
                assert c["certificate_evidence"]["query_digest"] == key
                row["hits"][c["kind"]] = dict(key=key, solver=c["solver_check"],
                    digest=sha256(body).hexdigest(), reuse=c.get("verification_run_reuse"))
            assert len({hit["key"] for hit in row["hits"].values()}) == len(row["hits"])
        result["phases"].append(row)
        print(phase, row["starts"], row.get("history"), flush=True)
        return reply

    def inventory():
        runs = inspect(client, "stdlib")
        tables = client.call("inspect_spg", {"package_name": "stdlib", "include_record_graph": True})["tables"]
        return runs, tables["verification_obligations"]

    with session(binary, state, store) as (client, _):
        for name in ("builtin", "syscalls"):
            call(name, "import_package", {"path": str(ROOT / name)})
        imported = call("import", "import_package", {"path": str(source)})
        result["version"] = imported["version_hash"]
        old, prior = inventory()
        result.update(rows=len(old), obligations=len(prior))
        manifest = client.call("inspect_spg", {"package_name": "stdlib"})["manifest"]
        args = scope(client.call("open_workspace", {"package_name": "stdlib"}))
        if mode != "publish":
            call("cold", "verify_workspace", args)
            call("warm", "verify_workspace", args)
        pub = call("commit", "commit_workspace", args)
        assert pub["version_hash"] == result["version"]
        current, obligations = inventory()
        assert old.items() <= current.items() and prior.items() <= obligations.items()
        if mode == "publish":
            dst = Path(pub["package_path"])
            before, after = files(source), files(dst)
            assert before.keys() == after.keys()
            assert {k for k in before if before[k] != after[k]} == HISTORY | {
                "verification_obligations.dump", "verification_obligations.index.pb"}
            issued = {}
            for k, r in current.items():
                cert = r.get("certificate", {})
                if k in old or cert.get("format") != FORMAT:
                    continue
                payload = b64decode(cert["payload"], validate=True)
                assert len(payload) == 224 and r["status"] == "VERIFIED"
                issued[k] = dict(key=payload[:64].decode(), digest=sha256(payload).hexdigest(),
                                 obligation=r["obligationHash"], issuer=r["toolchainDigest"])
            assert len(issued) == 3 and len({x["key"] for x in issued.values()}) == 3
            assert {x["obligation"] for x in issued.values()} == obligations.keys() - prior.keys()
            result.update(after=len(current), issued=issued, publication=digest(after))
            (work / "source").write_text(str(dst))
    if mode != "publish":
        with session(binary, state, store) as (client, _):
            args = scope(client.call("open_workspace", {"package_name": "stdlib"}))
            call("restart", "verify_workspace", args)
            inspect(client, "stdlib")
    result["wires"] = sorted(queries_sent(logs, manifest))
    (work / "data.json").write_text(json.dumps(result, indent=2, sort_keys=True) + "\n")


def compare(root):
    def read(mode, file="data.json"):
        return json.loads((root / f"{mode}-{store}" / file).read_bytes())

    assert (Path(__file__).parent / "fixtures/decimal_record.smt2").stat().st_size == 29058
    result = dict(wire=WIRE, format=FORMAT, witness_bytes=224, stores={},
                  owner_phases=["builtin", "syscalls", "stdlib", "cold", "warm", "commit", "restart"],
                  publish_phases=["builtin", "syscalls", "stdlib", "commit"],
                  linked_phases=["builtin", "syscalls", "stdlib", "framing", "cold", "warm", "commit", "restart"])
    published = json.loads((root / "publish-sqlite/data.json").read_bytes())
    issued = published["issued"]
    keys = {v["key"]: k for k, v in issued.items()}
    assert len(keys) == 3
    linked_pair = []
    manifest = json.loads(Path(__file__).with_name("fixtures").joinpath("ground_cases.json").read_bytes())["manifest"]
    for store in ("file", "sqlite"):
        evidence = result["stores"][store] = {}
        for mode, misses in (("publish", 3), ("previous", 3), ("owner", 0), ("damaged", 1), ("swap", 2)):
            r = read(mode)
            assert r["store"] == store and r["version"] == published["version"]
            assert (r["binary"] == published["binary"]) == (mode != "previous")
            rows = r["phases"]
            phases = result["publish_phases" if mode == "publish" else "owner_phases"]
            assert [row["phase"] for row in rows] == ["import" if name == "stdlib" else name for name in phases]
            starts = [row["starts"] for row in rows]
            assert starts == [0, 0, 0, misses] + ([] if mode == "publish" else [0, 0, 0])
            logs = root / f"{mode}-{store}" / "solver-input"
            assert sum(p.read_bytes().count(b"(check-sat)\n") for p in logs.iterdir()) == misses
            assert r["wires"] == ([WIRE] if misses else [])
            evidence[mode] = dict(starts=starts, archive=r["archive"], runs=r["rows"], obligations=r["obligations"],
                                  checked=[row["passed"] for row in rows],
                                  refused=[row["refused"] for row in rows])
            if mode == "publish":
                assert r["archive"] == published["archive"]
                assert (r["rows"], r["after"], r["obligations"]) == (290, 329, 59)
                # Per-workspace Z3 tracing wrappers enter the issuer fingerprint.
                # Retain both issuers and compare the exact obligation and proof bytes.
                assert len({proof["issuer"] for proof in r["issued"].values()}) == 1
                for proof in r["issued"].values():
                    assert len(proof["issuer"]) == 64
                    assert dict(proof, issuer=None) == dict(issued[keys[proof["key"]]], issuer=None)
                evidence[mode].update(issued=r["issued"], publication=r["publication"])
                continue
            assert (r["rows"], r["obligations"]) == (329, 62)
            assert (r["archive"] == published["publication"]) == (mode in ("owner", "previous"))
            assert result.setdefault("roles", r["roles"]) == r["roles"]
            for row in (rows[3], rows[4], rows[6]):
                assert result.setdefault("projection", row["projection"]) == row["projection"]
                assert row["status"] == "PARTIALLY_VERIFIED"
            if mode == "previous":
                result["previous"] = r["binary"]
                continue
            bad = set((root / (mode + "-ids")).read_text().split()) if misses else set()
            assert len(bad) == misses
            local = {}
            for row in rows[3:]:
                cold = row["phase"] == "cold"
                assert row["passed"] == 3 - misses * cold
                assert misses * cold <= row["refused"] <= misses
                assert row["history"]["package_rows"] == 13 - misses
                assert row["history"]["local_rows"] == misses * (not cold)
                if row["phase"] == "commit":
                    continue
                assert {h["key"] for h in row["hits"].values()} == keys.keys()
                for role, hit in row["hits"].items():
                    run = keys[hit["key"]]
                    proof = issued[run]
                    assert hit["digest"] == proof["digest"]
                    assert result.setdefault("keys", {}).setdefault(role, hit["key"]) == hit["key"]
                    receipt = hit["reuse"]
                    assert hit["solver"] == (cold and run in bad)
                    if hit["solver"]:
                        assert receipt is None
                        continue
                    assert receipt["certificate_rechecked"] and receipt["solver_check_avoided"]
                    assert receipt["obligation_hash"] == proof["obligation"]
                    if run in bad:
                        assert receipt["source"] == "local" and receipt["run_id"] not in issued
                        assert local.setdefault(role, receipt["run_id"]) == receipt["run_id"]
                    else:
                        assert receipt["source"] == "package" and receipt["run_id"] == run
            assert len(local) == misses
            evidence[mode]["regenerated"] = local
        rows = read("linked", "workspace/observations.json")
        validate(rows, "consume")
        logs = root / f"linked-{store}/solver-input"
        assert not queries_sent(logs, manifest)
        assert not any(b"(check-sat" in p.read_bytes() for p in logs.iterdir())
        assert all(row["direct"] == 0 for row in rows)
        assert rows[2]["version"] == published["version"] and rows[2]["runs"] == 329
        assert rows[0]["server"] == published["binary"]
        linked_pair.append([dict(row, store=None) for row in rows])
        evidence["linked"] = dict(starts=[row["direct"] for row in rows], version=rows[3]["version"],
                                   projection=rows[4]["projection"], status=rows[4]["status"])
    assert linked_pair[0] == linked_pair[1]
    result.update(version=published["version"], server=published["binary"])
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=["publish", "previous", "owner", "damaged", "swap", "linked", "compare"])
    parser.add_argument("root", type=Path)
    parser.add_argument("--server", type=Path)
    parser.add_argument("--source", type=Path, default=ROOT / "stdlib")
    parser.add_argument("--store", choices=["file", "sqlite"], default="sqlite")
    args = parser.parse_args()
    if not __debug__:
        parser.error("assertions required")
    directory = args.root.resolve()
    if args.mode == "compare":
        compare(directory)
    else:
        work = directory / f"{args.mode}-{args.store}"
        binary = args.server.resolve()
        source = args.source.resolve()
        if args.mode == "linked":
            linked(binary, work, args.store, source, "consume")
        else:
            owner(binary, work, args.store, source, args.mode)
