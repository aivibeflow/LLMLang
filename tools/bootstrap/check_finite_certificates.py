"""Distinguish exact local receipt hits from portable certificate replay."""
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import sys

from check_bounded_c_str import BODY, NAME, RANGE, group, history, io, ops, publish, verify

PRIOR = json.loads((group.DRAFT / "reports/implementation-074-finite-c-str.json").read_bytes())


def counters(result, direct):
    stats = result["cache_stats"]
    runs = stats["verification_runs"]
    assert stats["direct_z3_checks_started"] == direct, stats
    assert stats["certificates"] == dict(generated=0, replayed=0)
    assert runs["certificates_rechecked"] == runs["package_solver_checks_avoided"] == 0
    return dict(z3=direct, verdict_hits=stats["verdicts"]["hits"], runs=runs)


def check(c, ws, prior, direct):
    result = verify(c, ws)
    report = result["report"]["report"]
    assert report["status"] == "VERIFIED"
    checks = [q for q in report["sequence_checks"] if q["implementation_hash"] == prior["row"]["implHash"]]
    assert len(checks) == 2 and sum(q["solver_check"] for q in checks) == direct
    assert {q["kind"] for q in checks} == {"body_conformance", "public_refinement"}
    for q in checks:
        assert q["status"] == "VERIFIED" and q["predicate"] == prior["rule"]
        assert q["contract_hash"] == prior["row"]["providedContractHash"]
        assert q["implementation_hash"] == prior["row"]["implHash"]
        assert "checked_certificate" not in q and "certificate_evidence" not in q
    body, = (q for q in checks if q["kind"] == "body_conformance")
    assert body["history_query_digest"] == prior["cold"]["query"]
    solver = body["solver"]["fingerprint"]
    return counters(result, direct), (solver["version"], solver["executable_digest"])


def run(server, base, store, width):
    prior = PRIOR[width]
    work, restored = base / store, base / (store + "-clean")
    with group.session(server, work, store) as c:
        ws = io.apply(c, io.create(c, NAME), "valid",
                      ops(text=BODY.replace("64", width), predicate=prior["rule"]))
        ids = ws["identities"]
        pin = ids["test"]
        cold, solver = check(c, ws, prior, 1)
        warm, same = check(c, ws, prior, 0)
        assert same == solver
        pub = publish(c, ws)
        commit = counters(pub, 0)
        assert warm["runs"]["solver_checks_avoided"] == commit["runs"]["solver_checks_avoided"] == 1
        assert pub["version_hash"] == prior["version"]
        tables = group.package_tables(c, NAME)
        assert tables["functions"][pin] == prior["row"]
        assert history(tables, pin, ids["plain"]) == prior["receipts"]
        runs = tables["verification_runs"]
        assert len(runs) == 7 and all("certificate" not in r and r["toolchainDigest"] for r in runs.values())
        clean = io.clean_git_package(work / "clean", pub)

    def reopen(c):
        return c.call("open_workspace", {"package_name": NAME})

    with group.session(server, restored, store) as c:
        imported = c.call("import_package", {"path": str(clean)})
        assert imported["version_hash"] == prior["version"]
        recovered = group.package_tables(c, NAME)
        for name in ("functions", "bindings", "verification_obligations", "verification_runs"):
            assert recovered[name] == tables[name]
        fresh, same = check(c, reopen(c), prior, 1)
        assert same == solver
    with group.session(server, restored, store) as c:
        opened = reopen(c)
        restart, same = check(c, opened, prior, 0)
        assert same == solver and restart["verdict_hits"] == 1
        if width == "1":
            # Change only the guard under the same public range contract.
            _, fn, _, bind = ops(text=BODY.replace("64", "8"), predicate=RANGE)
            fn["provided_contract"] = ids["plain"]
            bind.update(interface=ids["test_api"], expected_implementation=pin)
            edit = io.apply(c, opened, "changed", [fn, bind])
            assert edit["identities"]["test"] == PRIOR["8"]["row"]["implHash"] != pin
            changed, same = check(c, edit, PRIOR["8"], 1)
            assert same == solver
    with group.session(server, restored, store, env=dict(os.environ, FINITE_CONTROL="changed")) as c:
        context, same = check(c, reopen(c), prior, 1)
        assert same == solver
    print(store, width, prior["cold"]["query"], solver)
    return dict(cold=cold, warm=warm, commit=commit, after_import=fresh, restart=restart,
                changed_environment=context, changed_guard=changed if width == "1" else None,
                import_status=imported["verification_status"], solver=solver, certificates=0)


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("requires assertions")
    server, base = Path(sys.argv[1]).resolve(strict=True), Path(sys.argv[2]).resolve()
    base.mkdir(parents=True)
    results = {}
    with ThreadPoolExecutor(2) as pool:
        for width in ("1", "8", "16", "64"):
            file, sqlite = pool.map(lambda s: run(server, base / width, s, width), ("file", "sqlite"))
            assert file == sqlite
            results[width] = file
    assert len({PRIOR[w]["cold"]["query"] for w in results}) == 4
    assert all(results[w] == results["8"] for w in ("16", "64"))
    (base / "certificates.json").write_text(json.dumps(
        {"1": results["1"], "8,16,64": results["8"]}, indent=2, sort_keys=True) + "\n")
