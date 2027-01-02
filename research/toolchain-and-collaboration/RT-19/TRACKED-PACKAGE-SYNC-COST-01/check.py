"""Compare two local Git ref publication strategies for an ordinary Toolchain export."""

import argparse
from hashlib import sha256
import importlib.util
import json
import os
import platform
from pathlib import Path
from shutil import rmtree
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter_ns

BASELINE = "fc6035976d5ed00f8f2381864bd3c953780fc447"
RT24 = Path("research/toolchain-and-collaboration/RT-24/GIT-TRACKED-PACKAGE-RECOVERY-01")
BRANCH = "refs/heads/main"
RECEIPT = "refs/llmlang/receipts/provider43"
STRATEGIES = ("branch", "branch_and_receipt")
CASES = ("ordinary", "interrupted", "stale", "interrupted_then_advanced")
INTERRUPTED = ("interrupted", "interrupted_then_advanced")
CUT = 74


def head(repo, ref):
    """Return the current exact ref or no value when missing."""
    command = ["git", "-C", repo, "rev-parse", "--verify", "--quiet", ref]
    result = subprocess.run(command, capture_output=True, check=False)
    assert result.returncode in (0, 1), result.stderr
    return result.stdout.decode().strip() or None


def request(repo, strategy, mode, parent, target):
    """Publish with an exact predecessor or recover a previously published operation."""
    if mode == "recover":
        evidence = BRANCH if strategy == "branch" else RECEIPT
        recovered = head(repo, evidence) == target
        print(json.dumps({"disposition": "recovered" if recovered else "unresolved",
                          "commit": target if recovered else None}))
        return
    command = ["git", "-C", repo, "update-ref"]
    transaction = None
    if strategy == "branch":
        command += [BRANCH, target, parent]
    else:
        command += ["--stdin"]
        transaction = (f"start\nupdate {BRANCH} {target} {parent}\n"
                       f"create {RECEIPT} {target}\nprepare\ncommit\n")
    completed = subprocess.run(command, text=True, input=transaction, capture_output=True, check=False)
    if mode == "cut":
        assert completed.returncode == 0, completed.stderr
        os._exit(CUT)
    print(json.dumps({"disposition": "published" if completed.returncode == 0 else "refused",
                      "commit": target if completed.returncode == 0 else None,
                      "git_exit": completed.returncode}))


def run_case(fixture, repo, predecessor, target, case, strategy, index, warmup, advance):
    """Prepare a clean clone, run the indicated request, and inspect refs independently."""
    git = fixture.git
    git(repo.parent, "clone", "--quiet", "--no-local", str(repo.parent / "fixture"), str(repo))
    git(repo, "switch", "--quiet", "--detach", predecessor)
    start = advance if case == "stale" else predecessor
    git(repo, "update-ref", BRANCH, start)
    assert head(repo, BRANCH) == start and head(repo, RECEIPT) is None
    command = [sys.executable, "-B", __file__, "request", str(repo), strategy]
    cut_result = None
    mode = "publish"
    last_head = target if case == "ordinary" else start
    if case in INTERRUPTED:
        stopped = subprocess.run([*command, "cut", predecessor, target], capture_output=True, env=fixture.GIT_ENV)
        assert (stopped.returncode, stopped.stdout, stopped.stderr) == (CUT, b"", b"")
        assert head(repo, BRANCH) == target
        cut_result = {"process_exit": stopped.returncode, "reply_bytes": len(stopped.stdout), "head": target,
                      "receipt": head(repo, RECEIPT)}
        if case == "interrupted_then_advanced":
            git(repo, "update-ref", BRANCH, advance, target)
        mode = "recover"
        last_head = advance if case == "interrupted_then_advanced" else target
    before = {"head": head(repo, BRANCH), "receipt": head(repo, RECEIPT)}
    started = perf_counter_ns()
    completed = subprocess.run([*command, mode, predecessor, target], capture_output=True, check=True,
                               env=fixture.GIT_ENV)
    elapsed = perf_counter_ns() - started
    reply = json.loads(completed.stdout)
    after = {"head": head(repo, BRANCH), "receipt": head(repo, RECEIPT)}
    expected_receipt = target if strategy == "branch_and_receipt" and case != "stale" else None
    assert after == {"head": last_head, "receipt": expected_receipt}
    if cut_result:
        assert cut_result["receipt"] == expected_receipt
    expected = {"ordinary": "published", "interrupted": "recovered", "stale": "refused",
                "interrupted_then_advanced": "unresolved" if strategy == "branch" else "recovered"}[case]
    assert reply["disposition"] == expected
    assert reply["commit"] == (target if expected in ("published", "recovered") else None)
    if case == "stale":
        assert after == before and reply["git_exit"] == 128
    if mode == "recover":
        assert after == before
    return {"case": case, "strategy": strategy, "pair": index, "warmup": warmup,
            "request": mode, "elapsed_ns": elapsed, "before": before, "cut": cut_result,
            "reply": reply, "after": after}


def compare(checkout, server, scratch):
    """Pin the producer, run balanced pairs, and verify both strategies with an ordinary import."""
    sources = {}
    for name in ("check.py", "protocol.json"):
        relative = RT24 / name
        contents = subprocess.check_output(["git", "-C", checkout, "show", f"{BASELINE}:{relative}"])
        assert (checkout / relative).read_bytes() == contents
        sources[str(relative)] = sha256(contents).hexdigest()
    spec = importlib.util.spec_from_file_location("tracked_package_fixture", checkout / RT24 / "check.py")
    fixture = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(fixture)
    prior, previous_inputs = fixture.pinned_inputs(checkout, server)
    repo = scratch / "fixture"
    repo.mkdir()
    histories, producer, interface, refusal = fixture.record_histories(prior, server, scratch, repo)
    predecessor, target = histories[1:3]
    before = predecessor["commit"]
    intended = target["commit"]
    assert fixture.git_text(repo, "rev-parse", f"{intended}^") == before
    advance = fixture.git_text(repo, "commit-tree", predecessor["tree"], "-p", before,
                               "-m", "Independent test ref advance")
    # Keep the competitor object in each clone even when it is initially unreachable from main.
    fixture.git(repo, "update-ref", "refs/heads/competitor", advance)
    rows = []
    imports = {}
    for position, case in enumerate(CASES):
        for pair in range(4):
            order = STRATEGIES if (pair + position) % 2 == 0 else STRATEGIES[::-1]
            for strategy in order:
                clone = scratch / "clone"
                try:
                    rows.append(run_case(fixture, clone, before, intended, case, strategy, pair, pair == 0, advance))
                    if case == "ordinary" and pair == 0:
                        exported = producer["provider43"]
                        tracked = fixture.verify_tree(clone, target)
                        assert tracked == exported["files"]
                        catalog = scratch / ("catalog-" + strategy)
                        try:
                            imports[strategy] = fixture.restore(prior, server, catalog, clone, target,
                                                                exported["artifact"], interface)
                        finally:
                            prior.mcp.stop_suite_daemon(catalog)
                            if catalog.exists():
                                rmtree(catalog)
                finally:
                    if clone.exists():
                        rmtree(clone)
    assert imports["branch"] == imports["branch_and_receipt"]
    solver_tools = {}
    for setting, version_arg in (("BOOGIE", "/version"), ("Z3", "--version")):
        executable = Path(os.environ[setting])
        version = subprocess.check_output([executable, version_arg], text=True).splitlines()[0]
        solver_tools[setting] = {"version": version, **fixture.fingerprint(executable)}
    return {"experiment": "TRACKED-PACKAGE-SYNC-COST-01", "baseline": BASELINE,
            "source_sha256": sources | previous_inputs, "server": fixture.fingerprint(server),
            "git": fixture.git_text(repo, "--version"), "python": sys.version.split()[0],
            "host": {field: getattr(platform, field)() for field in ("system", "release", "machine")},
            "python_hash_seed": os.environ.get("PYTHONHASHSEED"), "solver_tools": solver_tools,
            "producer_inputs": {"predecessor": predecessor, "target": target, "competitor": advance,
                                "competitor_parent": before, "competitor_tree": predecessor["tree"],
                                "packages": producer, "incompatible_retarget": refusal},
            "imports": imports, "rows": rows}


def main():
    """Run a benchmark with the pinned server or one fresh publication worker."""
    if sys.argv[1:2] == ["request"]:
        request(*sys.argv[2:])
        return
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, required=True)
    parser.add_argument("--server", type=Path, required=True)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-tracked-sync-") as directory:
        data = compare(args.checkout.resolve(), args.server.resolve(), Path(directory))
    print(json.dumps(data, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
