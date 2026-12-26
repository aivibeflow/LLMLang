"""Compare live authentication, admission work and proof evidence on Linux."""
import argparse
from collections import Counter
from hashlib import sha256
import json
import os
from pathlib import Path

from verification_same_store import FRAMING, compare_journals, replay, scope, session


def sources(state):
    # The proof runs contain timestamps and build-specific toolchain digests.
    # Compare all other publication bytes, including obligations and indexes.
    packages = state / "packages"
    files = {str(p.relative_to(packages)): sha256(p.read_bytes()).hexdigest()
             for p in sorted(packages.glob("*/@unified/*"))
             if p.name not in ("verification_runs.dump", "verification_runs.index.pb")}
    assert len(files) == 4 * 35, len(files)
    return files


def compare(root):
    compare_journals(root)
    for file in ("sources", "requests", "phases"):
        before, after = (json.loads((root / v / (file + ".json")).read_bytes())
                         for v in ("before", "after"))
        if file == "sources":
            assert before == after
            print("source map", sha256(json.dumps(before, sort_keys=True).encode()).hexdigest())
            continue
        for old, new in zip(before, after, strict=True):
            if file == "phases":
                for key in ("name", "phase", "version", "stats"):
                    assert old[key] == new[key], key
                assert [k[:2] for k in old["evidence"]] == [k[:2] for k in new["evidence"]]
                continue
            for key in ("op", "succeeds", "version", "identities"):
                assert old[key] == new[key], key
            a, b = Counter(old["counts"]), Counter(new["counts"])
            for step in ("resolved call obligations", "workspace obligations", "workspace validation obligations"):
                assert a[step] == b[step], (old["op"], step)
            # Every successful comparison replaces one 17-table load.
            hits = b["reuse live decode"]
            assert a["scan dump"] == b["scan dump"] + hits * 17, (old["op"], a, b)
            assert a["stored graph"] == b["stored graph"] + hits
            assert a["validate function"] >= b["validate function"]
        if file == "requests":
            for group in (before, after):
                counts = sum((Counter(x["counts"]) for x in group), Counter())
                print("wall_ms cpu_ms scans validates hits", *(round(sum(x[k] for x in group) / 1e6)
                      for k in ("wall_ns", "cpu_ns")), counts["scan dump"], counts["validate function"],
                      counts["reuse live decode"])
            for step in ("scan dump", "validate function"):
                assert sum(r["counts"].get(step, 0) for r in after) < sum(r["counts"].get(step, 0) for r in before)


def damage(binary, state, store):
    original = sources(state)
    directory = state / "packages/stdlib/@unified"
    with session(binary, state, store) as (client, _):
        query = {"package_name": "stdlib"}
        pending = scope(client.call("open_workspace", {"package_name": FRAMING}))
        client.call("open_workspace", query)
        client.call("open_workspace", query)
        for name in ("package.pb", "manifest.pb", "functions.index.pb", "functions.dump",
                     "bindings.dump", "verification_runs.dump", "function_features.pb"):
            path = directory / name
            raw = path.read_bytes()
            meta = path.stat()
            try:
                path.write_bytes(raw[:-1] + bytes([raw[-1] ^ 1]))
                os.utime(path, ns=(meta.st_atime_ns, meta.st_mtime_ns))
                error = client.call("open_workspace", query, succeeds=False)
                assert error["code"] == "ValidationFailed" and "live publication stdlib" in error["message"], error
                if name == "functions.dump":
                    error = client.call("commit_workspace", pending, succeeds=False)
                    assert error["code"] == "ValidationFailed" and "live publication stdlib" in error["message"], error
            finally:
                path.write_bytes(raw)
            client.call("open_workspace", query)
        path = directory / "bindings.dump"
        saved = path.with_suffix(".saved")
        path.rename(saved)
        try:
            assert client.call("open_workspace", query, succeeds=False)["code"] == "ValidationFailed"
        finally:
            saved.rename(path)
        client.call("open_workspace", query)
        assert sources(state) == original
    print(store, "eight damaged opens and one damaged commit refused")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("base", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("root", type=Path)
    parser.add_argument("store", choices=("file", "sqlite"))
    args = parser.parse_args()
    if not __debug__:
        parser.error("requires assertions")
    builds = (("before", args.base.resolve()), ("after", args.candidate.resolve()))
    output = args.root.resolve() / args.store
    for i, order in enumerate((builds, builds[::-1])):
        root = output / str(i)
        for label, binary in order:
            folder = root / label
            print(label, sha256(binary.read_bytes()).hexdigest())
            replay(binary, folder, args.store, True, profile=True)
            (folder / "sources.json").write_text(json.dumps(sources(folder / "state"), sort_keys=True))
        compare(root)
    damage(args.candidate.resolve(), output / "1/after/state", args.store)
