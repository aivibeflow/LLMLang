"""Inventory an evidence-only runtime reissue against its retained Git parent.

This compares identities, subjects and run outcomes. It cannot validate a
proof or substitute for cold verification with the selected MCP server.
"""
import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import subprocess

from current_named_selection_audit import DRAFT, single
from bootstrap_spg_framing_e2e import MAGIC, frames, independent_decoder

ROOT = DRAFT.parent
TABLES = ("verification_obligations", "verification_runs")
FILES = {table + suffix for table in TABLES for suffix in (".dump", ".index.pb")}
SOURCES = ("native native_runtime native_runtime_std native_small_float native_f80 native_simd "
           "builtin native_atomic_runtime native_host_thread native_pthread native_local_tasks "
           "c_abi native_errno native_errno_provider native_errno_start native_start").split()


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT)


def runtime(read):
    text = [read(Path("draft/src/server") / (name + ".rs")).decode() for name in SOURCES]
    payload = json.dumps(["llmlang-primitive-runtime/v3", *text], ensure_ascii=False, separators=(",", ":"))
    return "sha256:" + sha256(payload.encode()).hexdigest()


def rows(data, decode):
    assert data.startswith(MAGIC)
    result = {}
    for block in frames(data):
        row = single(decode(MAGIC + block))
        key = row[2].decode()
        assert key not in result
        result[key] = row
    return result


def subject(row):
    # Only the identity and context may move. Include every other wire field.
    return tuple(sorted((k, value) for k, value in row.items() if k not in (2, 9)))


def inventory(before, after):
    old, prior = before
    new, issued = after
    for a, b in ((old, new), (prior, issued)):
        assert all(a[k] == b[k] for k in a.keys() & b.keys())
    for obligations, runs in (before, after):
        assert all(r[3].decode() in obligations for r in runs.values())
    for k, r in prior.items():
        if r[3].decode() in new:
            assert issued[k] == r, k
    added = new.keys() - old.keys()
    removed = old.keys() - new.keys()
    assert added
    if removed:
        assert Counter(map(subject, old.values())) == Counter(map(subject, new.values()))

        def outcomes(obs, runs):
            return Counter((subject(obs[r[3].decode()]), r[4]) for r in runs.values())

        assert outcomes(*before) == outcomes(*after)
    else:
        assert all(issued[k] == v for k, v in prior.items())
        assert set(map(subject, new.values())) == set(map(subject, old.values()))
        assert Counter(issued[k][3].decode() for k in issued.keys() - prior.keys()) == Counter(added)
        assert all(issued[k][4] == b"VERIFIED" for k in issued.keys() - prior.keys())
    result = {}
    for label, keys, obs, runs in (("previous", removed, old, prior), ("current", added, new, issued)):
        result[label] = {
            k: dict(kind=obs[k][3].decode(), caller=obs[k][4].decode(), context=obs[k][9].decode(),
                    subject={str(i): v.decode() for i, v in subject(obs[k])},
                    runs={key: dict(status=r[4].decode(), toolchain=r[5].decode())
                          for key, r in runs.items() if r[3].decode() == k})
            for k in sorted(keys)
        }
    result["preserved_runs"] = len(prior.keys() & issued.keys())
    return result


def changes(old, new, path=()):
    if isinstance(old, dict) and isinstance(new, dict) and old.keys() == new.keys():
        for key in sorted(old):
            yield from changes(old[key], new[key], (*path, key))
    elif old != new:
        yield dict(path=path, previous=old, current=new)


def audit(revision):
    base = git("rev-parse", "--verify", revision + "^{commit}").decode().strip()

    def previous(path):
        return git("show", f"{base}:{path}")

    def current(path):
        return (ROOT / path).read_bytes()

    decode = independent_decoder()
    roots = ("draft/packages", "draft/examples", "draft/build/server/tests/fixtures/hosted_typed")
    changed = [Path(p) for p in git("diff", "--name-only", base, "--", *roots).decode().splitlines()]
    assert changed and all(p.name in FILES for p in changed), changed
    packages = {}
    for root in sorted({p.parent for p in changed}):
        values = [[rows(read(root / (table + ".dump")), decode) for table in TABLES]
                  for read in (previous, current)]
        packages[str(root)] = inventory(*values)
    result = dict(base=base, previous_runtime=runtime(previous), runtime=runtime(current), packages=packages)
    assert result["runtime"] != result["previous_runtime"]
    descriptor = Path("draft/reports/implementation-080-linux-descriptors.json")
    for read, key in ((previous, "previous_runtime"), (current, "runtime")):
        receipt = json.loads(read(descriptor))
        boundaries = receipt["builtin"]["proof"]["boundaries"]
        assert {b["primitive_runtime_digest"] for b in boundaries} == {result[key]}
    premises = json.loads(current(Path("draft/reports/implementation-133-runtime-checker.json")))
    checks = json.dumps(premises["sequence_checks"], sort_keys=True, separators=(",", ":")).encode()
    assert sha256(checks).hexdigest() == receipt["libc"]["proof"]["diagnostic"]
    result["receipts"] = {}
    patterns = ("draft/reports/*.json", "draft/build/server/tests/fixtures/*.json")
    for name in git("diff", "--name-only", "--diff-filter=M", base, "--", *patterns).decode().splitlines():
        path = Path(name)
        result["receipts"][name] = list(changes(json.loads(previous(path)), json.loads(current(path))))
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("base")
    parser.add_argument("--expect-sha256", help="require an exact independently recorded inventory")
    if not __debug__:
        parser.error("requires assertions")
    args = parser.parse_args()
    ledger = json.dumps(audit(args.base), indent=2, sort_keys=True) + "\n"
    if args.expect_sha256 and sha256(ledger.encode()).hexdigest() != args.expect_sha256:
        parser.error("runtime evidence inventory differs from expected receipt")
    print(ledger, end="")
