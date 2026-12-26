"""Drive a single full libm revision through the ordinary MCP verifier."""
import argparse
from collections import Counter
import json
import os
from pathlib import Path
from time import monotonic

from check_selected_float_proofs import DEFERRED, lib, read_workspace, scope, session
from compare_selected_float_groups import REPORTS, read


def save(path, value):
    path.write_text(json.dumps(value, sort_keys=True))


def attempt(c, ws, out, phase, original):
    start = monotonic()
    reply = c.call("verify_workspace", scope(ws))
    wall = round(monotonic() - start, 3)
    report = reply["report"]["report"]
    tables = read_workspace(c, ws)
    runs = [tables["verification_runs"][k] for k in reply["run_ids"]]
    rows = report["floating_checks"]
    cache = reply["cache_stats"]
    result = dict(wall=wall, status=report["status"], rows=rows, runs=runs, cache=cache)
    save(out / (phase + ".json"), result)
    states = Counter(r["status"] for r in runs)
    print(phase, wall, report["status"], states, cache["verdicts"], cache["direct_z3_checks_started"], flush=True)
    assert tables["verification_obligations"] == original["verification_obligations"]
    assert len(runs) == 388 and len(rows) == 362
    assert {r["obligationHash"] for r in runs} == original["verification_obligations"].keys()
    assert not any(r.get("diagnostic") == DEFERRED for r in rows)
    assert reply["report"]["ok"] == (report["status"] == "VERIFIED")
    return result


def launch_environment():
    # Exclude this launcher's per-command correlation marker before the
    # server starts. Never change a receipt key or filter a running solver.
    return {k: v for k, v in os.environ.items() if k != "CODEX_TOOL_CALL_ID"}


def exercise(binary, out, store):
    if "LLMLANG_FLOAT_PROOF_FOCUS" in os.environ:
        raise ValueError("full verification requires an unscoped launch")
    out.mkdir(parents=True)
    previous = read(REPORTS / "implementation-080-selected-float.json")
    with session(binary, out / "state", store, env=launch_environment()) as (c, _):
        lib.check_publication(c.call("import_package", dict(path=str(lib.CORE / "libm"))))
        original = lib.package_tables(c, "libm")
        assert set(previous["verified"]) | set(previous["unproved"]) == original["verification_obligations"].keys()
        ws = c.call("open_workspace", dict(package_name="libm"))
        save(out / "ws.json", ws)
        save(out / "obligations.json", original["verification_obligations"])
        best = (-1, -1)
        for i in range(8):
            result = attempt(c, ws, out, "verify" + str(i), original)
            if result["status"] == "VERIFIED":
                assert all(r["status"] == "VERIFIED" for r in result["runs"])
                start = monotonic()
                commit = c.call("commit_workspace", scope(ws))
                save(out / "commit.json", dict(wall=round(monotonic() - start, 3), reply=commit))
                lib.check_publication(commit)
                return
            if result["status"] != "UNKNOWN":
                break
            pending = [r for r in result["rows"] if r["status"] != "VERIFIED"]
            if not pending or not all(r["status"] == "UNKNOWN" and any(
                    term in r.get("diagnostic", "") for term in ("deadline", "time limit"))
                    for r in pending):
                break
            cache = result["cache"]
            progress = (sum(r["status"] == "VERIFIED" for r in result["runs"]),
                        len(list((out / "state/proof-cache").iterdir())))
            if progress <= best or not cache["direct_z3_checks_started"] or (i and not cache["verdicts"]["hits"]):
                break
            best = progress


def reopen(binary, out, store):
    if "LLMLANG_FLOAT_PROOF_FOCUS" in os.environ:
        raise ValueError("full verification requires an unscoped launch")
    lib.check_publication(read(out / "commit.json")["reply"])
    with session(binary, out / "state", store, env=launch_environment()) as (c, _):
        tables = lib.package_tables(c, "libm")
        assert tables["verification_obligations"] == read(out / "obligations.json")
        assert set(tables["versions"]) == {lib.VERSION}
        last = read(sorted(out.glob("verify*.json"))[-1])
        assert last["status"] == "VERIFIED"
        assert all(tables["verification_runs"][r["runId"]] == r for r in last["runs"])
        ws = c.call("open_workspace", dict(package_name="libm"))
        check = attempt(c, ws, out, "restart", tables)
        assert check["status"] == "VERIFIED"
        assert check["cache"]["direct_z3_checks_started"] == 0


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("store", choices=("file", "sqlite"))
    parser.add_argument("--reopen", action="store_true")
    args = parser.parse_args()
    if not __debug__:
        parser.error("assertions required")
    run = reopen if args.reopen else exercise
    run(args.binary.resolve(), args.out.resolve() / args.store, args.store)
