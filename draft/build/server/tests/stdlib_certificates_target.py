"""Issue and measure the exact Linux stdlib proofs via isolated MCP stores."""
import argparse
from base64 import b64decode
from collections import Counter
from hashlib import sha256
import json
import os
from pathlib import Path

from framing_certificates_target import CSTRING, FRAGMENTS, PACKAGES, SEARCH, TRIM, TOTAL, inspect
from package_certificates_target import queries_sent, traced_z3
from verification_maintained_cache import CATALOG, digest, scope, session

ROOT = PACKAGES / "profiles/linux-framing"
HISTORY = {"verification_runs.dump", "verification_runs.index.pb"}


def files(root):
    return {p.name: sha256(p.read_bytes()).hexdigest()
            for p in root.iterdir() if p.suffix in (".dump", ".pb")}


def witnesses(runs):
    proofs = {}
    records = set()
    for key, row in runs.items():
        if "certificate" not in row:
            continue
        cert = row["certificate"]
        if cert["format"] == "llmlang-u64-decimal/v1":
            payload = b64decode(cert["payload"], validate=True)
            assert row["status"] == "VERIFIED" and len(payload) == 224
            records.add(payload[:64])
            continue
        assert row["status"] == "VERIFIED" and cert["format"] == FRAGMENTS
        payload = b64decode(cert["payload"], validate=True)
        assert len(payload) < 10_000
        proofs[key] = dict(query=payload[:64].decode(), size=len(payload),
                           obligation=row["obligationHash"], digest=sha256(payload).hexdigest())
    extra = int(any(p["query"] == TRIM for p in proofs.values()))
    owned = int(any(p["query"] == CSTRING for p in proofs.values()))
    assert len(records) in (0, 3)
    sizes = [169] * int(bool(records)) + [77, 169] * owned + [82, 93, 159, 169, 169, 169, 169, 169, 377, 507, 1162] + [169, 195] * extra
    assert sorted(p["size"] for p in proofs.values()) == sorted(sizes)
    assert sorted(Counter(p["query"] for p in proofs.values()).values()) == [1] * (7 + extra + owned) + [4 + extra + owned + int(bool(records))]
    return proofs


def run(binary, source, work, mode, store):
    work.mkdir(parents=True)
    stats = work / "stats"
    os.environ["LLMLANG_CI_CACHE_JOURNAL"] = str(stats)
    if mode != "publish":
        wrapper, logs = traced_z3(work)
        os.environ["Z3"] = str(wrapper)
    with session(binary, work / "state", store) as (client, _):
        for name in ["builtin", "syscalls"]:
            client.call("import_package", {"path": str(ROOT / name)})
        stats.write_text("")
        client.call("import_package", {"path": str(source)})
        archived = inspect(client, "stdlib")
        before = files(source)
        result = dict(source=digest(before), old=len(archived))
        if mode != "publish":
            manifest = client.call("inspect_spg", {"package_name": "stdlib"})["manifest"]
            actual = queries_sent(logs, manifest)
            result["queries"] = sorted(actual)
            calls = [json.loads(line) for line in stats.read_text().splitlines()]
            assert all(c["operation"] == "build_verification" for c in calls)
            result["builds"] = [c["cache_stats"] for c in calls]
            assert sum(c["direct_z3_checks_started"] for c in result["builds"]) == len(actual)
        args = scope(client.call("open_workspace", {"package_name": "stdlib"}))
        if mode == "publish":
            response = client.call("commit_workspace", args)
            records = inspect(client, "stdlib")
            assert archived.items() <= records.items()
            issued = {k: p for k, p in witnesses(records).items() if k not in archived}
            assert len(issued) == 2
            dest = Path(response["package_path"])
            after = files(dest)
            assert before.keys() == after.keys()
            assert {k for k in before if before[k] != after[k]} == HISTORY
            result.update(new=digest(after), after=len(records), issued=issued)
            (work / "source").write_text(str(dest))
        else:
            response = client.call("verify_workspace", args)
            assert response["report"]["ok"]
            result["projection"] = digest(response["publication_projection"])
            result["status"] = response["report"]["report"]["status"]
            result["proofs"] = witnesses(archived)
        result["cache"] = response["cache_stats"]
        (work / "observations.json").write_text(json.dumps(result, sort_keys=True, indent=2) + "\n")


def compare(root):
    for mode in ("baseline", "consume", "damaged"):
        first, second = (json.loads((root / f"{store}-{mode}/observations.json").read_bytes())
                         for store in ("file", "sqlite"))
        assert first == second
        hits = {"consume": 10, "damaged": 5, "baseline": 2}[mode]
        builds = first["builds"]
        assert [c["direct_z3_checks_started"] for c in builds] == [10 - hits, 0]
        decimal = 3 if len(first["proofs"]) == 16 and mode != "baseline" else 0
        for c in [*builds, first["cache"]]:
            checked = hits + (decimal if c is first["cache"] else 0)
            history = c["verification_runs"]
            assert history["local_rows"] == 0
            assert history["package_rows"] == history["certificates_rechecked"] == checked + int(bool(decimal))
            assert history["package_solver_checks_avoided"] == checked
        assert len(first["queries"]) == 10 - hits
        assert first["cache"]["direct_z3_checks_started"] == 3 - decimal
        if mode == "baseline":
            original = first
        else:
            assert first["projection"] == original["projection"]
            assert first["status"] == original["status"] == "PARTIALLY_VERIFIED"
            if mode == "consume":
                assert first["source"] == original["source"]
                keys = {p["query"] for p in first["proofs"].values()}
                assert set(first["queries"]) == set(original["queries"]) - keys
            else:
                assert first["source"] != original["source"]
                # The selector-4 control leaves scan, trim and CString intact.
                assert set(first["queries"]) == set(original["queries"]) - {SEARCH, TRIM, CSTRING}


def compare_catalog(root):
    """Compare fresh arms on each current root, keeping actual starts separate from lookups."""
    names = set(json.loads(CATALOG.read_bytes())["packages"]) - {"libm"}
    expected, arms = None, {}
    for mode in ("baseline", "consume"):
        per_store = []
        for store in ("file", "sqlite"):
            work = root / f"{store}-{mode}"
            identities = json.loads((work / "identities.json").read_bytes())
            assert identities.keys() == names
            rows = list(map(json.loads, (work / "requests.jsonl").read_text().splitlines()))
            assert len(rows) == 7 * len(names)
            for name in names:
                assert [r["phase"] for r in rows if r["package"] == name] == [
                    "import", "open", "cold", "warm", "commit", "reopen", "restart"]
            semantic = [identities, [{k: r[k] for k in (
                "package", "phase", "version", "identity_digest", "archive_digest",
                "projection", "sequence_digest", "dependency_digest", "dependency_checks",
                "ok", "status") if k in r} for r in rows]]
            if expected is None:
                expected = semantic
            assert expected == semantic
            # Local run IDs bind the actual creation time. Compare their
            # obligations and sources while retaining exact imported IDs.
            for r in rows:
                for check in r.get("sequence_queries", []):
                    if (check["reuse"] or {}).get("source") == "local":
                        assert check["reuse"].pop("run_id")
            per_store.append([(r.get("cache"), r.get("sequence_queries"),
                               r["events"].get("solver/Z3", [0])[0],
                               r["events"].get("solver/Boogie and Z3", [0])[0]) for r in rows])
            for phase in ("import", "cold", "warm", "commit", "restart"):
                selected = [r for r in rows if r["phase"] == phase]
                direct = sum(r["events"].get("solver/Z3", [0])[0] for r in selected)
                total = sum(r["events"].get("solver/Boogie and Z3", [0])[0] for r in selected)
                assert total == {"import": 1, "cold": 3}.get(phase, 0)
                if phase == "import":
                    assert direct == (10 if mode == "baseline" else 1)
                    continue
                assert direct == ((11 if mode == "baseline" else 2 + 52 - TOTAL) if phase == "cold" else 0)
                histories = [r["cache"]["verification_runs"] for r in selected]
                for field in ("package_rows", "certificates_rechecked", "package_solver_checks_avoided"):
                    assert sum(h[field] for h in histories) == (48 if mode == "baseline" else 13 + TOTAL + 3 + 1)
                assert sum(h["local_rows"] for h in histories) == (0 if phase == "cold" else (6 if mode == "baseline" else 52 - TOTAL))
        first, second = per_store
        assert first == second
        arms[mode] = first
    changes = [(r["package"], r["phase"], a[2], b[2])
               for r, a, b in zip(expected[1], arms["baseline"], arms["consume"]) if a[2] != b[2]]
    assert sorted(changes) == sorted([("stdlib", "import", 8, 0),
                                      ("stdlib", "cold", 3, 0),
                                      ("bootstrap_rust_compiller", "import", 1, 0),
                                      ("bootstrap_spg_framing", "cold", 6, 52 - TOTAL)])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("publish", "baseline", "consume", "damaged", "compare", "catalog"))
    parser.add_argument("work", type=Path)
    parser.add_argument("--binary", type=Path)
    parser.add_argument("--source", type=Path, default=ROOT / "stdlib")
    parser.add_argument("--store", choices=("file", "sqlite"), default="sqlite")
    args = parser.parse_args()
    if not __debug__:
        parser.error("assertions required")
    if args.mode == "catalog":
        compare_catalog(args.work)
    elif args.mode == "compare":
        compare(args.work)
    else:
        run(args.binary.resolve(), args.source.resolve(), args.work.resolve(), args.mode, args.store)
