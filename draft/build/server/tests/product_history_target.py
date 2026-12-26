"""Measure checked product history through HTTP MCP after a fresh Git export."""
import argparse
import base64
import json
import os
from pathlib import Path

from verification_maintained_cache import scope, session

APPEND = "f71cb1d2be7133ad34b428fe03e615cdbc212a5baac7fe4909fedfbd9d8684cf"
COMPILER = "bootstrap_rust_compiller"
FRAMING = "bootstrap_spg_framing"


def exercise(binary, work, root, store, mode, damaged=None):
    work.mkdir()
    journal = work / "journal"
    os.environ["LLMLANG_CI_CACHE_JOURNAL"] = str(journal)
    label = mode == "label"
    packages = ["builtin", "syscalls", *(["darwin_io"] if label else []), "stdlib"]
    if mode in ("compiler", "framing"):
        packages.extend(["bootstrap_scalar_stdio", COMPILER if mode == "compiler" else FRAMING])

    def call(name, method, args, ok=True):
        journal.write_text("")
        result = client.call(method, args, succeeds=ok)
        (work / name).write_text(json.dumps(result, sort_keys=True))
        (work / (name + ".events")).write_bytes(journal.read_bytes())
        return result

    name = packages[-1]
    with session(binary, work / "state", store) as (client, _):
        for package in packages:
            folder = root if label or package.startswith("bootstrap") else root / "profiles/linux-framing"
            path = damaged if package == "stdlib" and damaged else folder / package
            imported = call(package, "import_package", {"path": str(path)})
        pin = {"snapshot_id": imported["snapshot_id"]} if label else {"package_name": name}
        call(name + "-before", "inspect_spg", dict(pin, mode="raw"))
        args = scope(client.call("open_workspace", pin))
        for phase in ("cold", "warm"):
            call(name + "-" + phase, "verify_workspace", args)
        call(name + "-commit", "commit_workspace", args, not label)
        call(name + "-after", "inspect_spg", dict(pin, mode="raw"))
    with session(binary, work / "state", store) as (client, _):
        if not label:
            args = scope(client.call("open_workspace", pin))
        call(name + "-restart", "verify_workspace", args)


def check_publication(work, name):
    """Require a checked replay for every distinct certified root obligation."""
    tables = json.loads((work / (name + "-before")).read_bytes())["tables"]
    cold = json.loads((work / (name + "-cold")).read_bytes())
    stats = cold["cache_stats"]
    assert stats["direct_z3_checks_started"] == stats["boogie_batches_started"] == 0
    assert cold["report"]["ok"] and stats["certificates"]["generated"] == 0
    archive = tables["verification_runs"]
    expected = {r["obligationHash"] for r in archive.values() if "certificate" in r}
    report = cold["report"]["report"]
    seen, queries, providers = set(), set(), set()
    for check in report["sequence_checks"] + report.get("record_result_checks", []):
        if "checked_certificate" not in check:
            continue
        hit = check["verification_run_reuse"]
        assert hit["source"] == "package" and hit["certificate_rechecked"]
        query = check["certificate_evidence"]["query_digest"]
        assert hit["solver_check_avoided"] == (query not in queries)
        queries.add(query)
        if "provider" in hit:
            assert hit["provider"] == "stdlib"
            providers.add(hit["obligation_hash"])
            continue
        row = archive[hit["run_id"]]
        assert row["certificate"] == check["checked_certificate"]
        assert row["obligationHash"] == hit["obligation_hash"]
        seen.add(hit["obligation_hash"])
    assert seen == expected
    counts = len(seen), len(providers), len(queries)
    assert counts == {"stdlib": (14, 0, 13), FRAMING: (53, 3, 55), COMPILER: (1, 1, 2)}[name]
    history = stats["verification_runs"]
    assert history["package_rows"] == history["certificates_rechecked"] == len(seen) + len(providers)
    assert history["package_solver_checks_avoided"] == len(queries)
    return counts


def validate(work, mode):
    name = {"compiler": COMPILER, "framing": FRAMING}.get(mode, "stdlib")

    def read(phase):
        return json.loads((work / (name + "-" + phase)).read_text())

    if mode in ("clean", "compiler", "framing"):
        check_publication(work, name)
    before, after = read("before"), read("after")
    old, new = (s["tables"]["verification_runs"] for s in (before, after))
    assert old.items() <= new.items()
    for table, rows in before["tables"].items():
        if table != "verification_runs":
            assert rows == after["tables"][table]
    if mode == "label":
        assert before == after and read("commit")["code"] == "Conflict"
    else:
        assert read("commit")["version_hash"] == before["version_hash"] == after["version_hash"]
    issued = {i for i in new.keys() - old.keys() if "certificate" in new[i]}
    assert len(issued) == int(mode == "bad"), issued
    stages = []
    for event in (work / (name + ".events")).read_text().splitlines():
        stats = json.loads(event)["cache_stats"]
        stages.append(stats["direct_z3_checks_started"])
    if mode in ("clean", "bad"):
        assert stages == [int(mode == "bad"), 0]
        if mode == "bad":
            assert sum(len(base64.b64decode(r["certificate"]["payload"])) == 12288
                       for r in old.values() if "certificate" in r) == 2
    summary = {"import_starts": stages, "new_inline": len(issued)}
    for phase in ("cold", "warm", "commit", "restart"):
        if mode == "label" and phase == "commit":
            continue
        response = read(phase)
        stats = response["cache_stats"]
        runs = stats["verification_runs"]
        summary[phase] = [stats["direct_z3_checks_started"], stats["boogie_batches_started"],
                          stats["certificates"]["generated"], runs["certificates_rechecked"],
                          runs["solver_checks_avoided"]]
        cold = phase == "cold"
        if mode == "label":
            assert summary[phase] == ([21, 1, 21, 2, 2] if cold else [0, 0, 0, 23, 23])
        else:
            assert summary[phase][:2] == [0, 0]
        if phase == "commit":
            continue
        assert response["report"]["ok"]
        report = response["report"]["report"]
        if mode == "label":
            assert report["boogie_source_sha256"] == "f57b39b0ad9e028dfb0d8cb2f77c3c9d04584dc0a10d13c2a5d41d22383f4548"
            continue
        if mode not in ("clean", "bad"):
            continue
        repaired = cold and mode == "bad"
        assert summary[phase][2:] == [int(repaired), 14 - int(repaired), 13]
        pair = [r for r in report["sequence_checks"] if r.get("history_query_digest") == APPEND]
        assert len(pair) == len({r["implementation_hash"] for r in pair}) == 2
        assert pair[0]["checked_certificate"] == pair[1]["checked_certificate"]
        for index, check in enumerate(pair):
            if repaired and index:
                assert "verification_run_reuse" not in check
                assert check["certificate_evidence"]["source"] == "generated"
                continue
            reuse = check["verification_run_reuse"]
            assert reuse["certificate_rechecked"] and reuse["solver_check_avoided"] == (index == 0)
            run_id = reuse["run_id"]
            assert (run_id in issued) == (mode == "bad" and index == 1)
            assert new[run_id]["certificate"] == check["checked_certificate"]
            obligation = new[run_id]["obligationHash"]
            assert obligation == reuse["obligation_hash"]
            assert before["tables"]["verification_obligations"][obligation]["callerImplHash"] == check["implementation_hash"]
    return summary


def compare_label(work, regenerated):
    """Check the actual publisher output against the immutable labeled selection."""
    before = json.loads((work / "stdlib-before").read_bytes())["tables"]
    after = regenerated["tables"]
    assert before["versions"].keys() == after["versions"].keys()
    version, = after["versions"]
    assert before["bindings"].keys() == after["bindings"].keys()
    changes = {}
    for k, row in after["bindings"].items():
        old = before["bindings"][k]
        if old["implHash"] != row["implHash"]:
            name = after["interfaces"][row["interfaceHash"]]["name"]
            assert row["os"] == "linux" and row["arch"] == "x86_64"
            changes[name] = [old["implHash"], row["implHash"]]
    assert set(changes) == {"stdlib.io." + n for n in ("read", "write", "read_exact", "write_all")}
    assert len(before["functions"].keys() & after["functions"].keys()) == 49
    fresh = {base64.b64decode(r["certificate"]["payload"])[:64].decode(): r["obligationHash"]
             for r in after["verification_runs"].values() if "certificate" in r}
    report = json.loads((work / "stdlib-warm").read_bytes())["report"]["report"]
    scoped = {}
    for check in report["sequence_checks"] + report["record_result_checks"]:
        if "checked_certificate" in check:
            reuse = check["verification_run_reuse"]
            key = check["certificate_evidence"]["query_digest"]
            assert fresh[key] != reuse["obligation_hash"]
            scoped[key] = dict(archived_selection=reuse["obligation_hash"], rebuilt_selection=fresh[key],
                               carried=reuse["source"] == "package")
    assert len(fresh) == len(scoped) == 23 and sum(r["carried"] for r in scoped.values()) == 2
    return dict(version=version, bindings=[t["versions"][version]["bindingHash"] for t in (before, after)],
                changes=changes, queries=scoped)


def audit_source(binary, root, work):
    from stdlib_io_packages import operations, publish_declarations, UNIFIED_VERSION
    with session(binary, work / "rebuild", "sqlite") as (client, _):
        dependencies = {name: client.call("import_package", {"path": str(root / name)})["version"]
                        for name in ("builtin", "syscalls", "darwin_io")}
        result = publish_declarations(client.call, "stdlib", UNIFIED_VERSION,
                                      operations(version=UNIFIED_VERSION, dependencies=dependencies))
        return compare_label(work, client.call("inspect_spg", {"snapshot_id": result["snapshot_id"], "mode": "raw"}))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("packages", type=Path, help="draft/packages from a fresh Git archive")
    parser.add_argument("output", type=Path)
    parser.add_argument("store", choices=("file", "sqlite"))
    parser.add_argument("mode", choices=("label", "clean", "bad", "compiler", "framing"))
    parser.add_argument("--damaged", type=Path)
    args = parser.parse_args()
    assert bool(args.damaged) == (args.mode == "bad")
    exercise(args.server.resolve(), args.output.resolve(), args.packages.resolve(), args.store, args.mode,
             args.damaged.resolve() if args.damaged else None)
    print(json.dumps(validate(args.output, args.mode), sort_keys=True))
    if args.mode == "label" and args.store == "sqlite":
        comparison = audit_source(args.server.resolve(), args.packages.resolve(), args.output.resolve())
        (args.output / "comparison.json").write_text(json.dumps(comparison, indent=2, sort_keys=True) + "\n")
