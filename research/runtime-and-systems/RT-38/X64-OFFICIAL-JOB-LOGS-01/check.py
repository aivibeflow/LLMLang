"""Recompute official-job coverage and reconstruct the compared Git trees."""
from argparse import ArgumentParser
from collections import defaultdict
from hashlib import sha1, sha256
import gzip
import json
from pathlib import Path
import re
import subprocess

HERE = Path(__file__).resolve().parent
BASE = json.loads((HERE / "protocol.json").read_bytes())["baseline"]
RT38 = Path("research/runtime-and-systems/RT-38")
L4V = "12c300e75bb0ca0c82f76496fafacd7e614c0aba"
JOBS = {"123874148090": "", "123874148167": "1"}
TARGET = re.compile(r"\S+ +Finished +([\w-]+) +(passed|failed|skipped) +\((\d+):(\d+):(\d+) real, (\d+):(\d+):(\d+) cpu, +(\d+\.\d+)GB\)")


def read(path):
    return json.loads(path.read_bytes())


def from_base(root, relative):
    checkout = (root / relative).read_bytes()
    raw = subprocess.check_output(["git", "-C", root, "show", f"{BASE}:{relative}"])
    assert checkout == raw, relative
    return json.loads(raw)


def tree_projection(raw, commit):
    assert raw["truncated"] is False and raw["root"] == commit["sha"]
    paths = {}
    children = defaultdict(list)
    for path, mode, kind, oid in raw["entries"]:
        assert path not in paths and re.fullmatch(r"[0-9a-f]{40}", oid)
        paths[path] = mode, kind, oid
        parent, _, name = path.rpartition("/")
        children[parent].append((name, mode, kind, oid))
    for path, rows in children.items():
        key = lambda row: row[0].encode() + (b"/" if row[2] == "tree" else b"")
        encoded = bytearray()
        for name, mode, kind, oid in sorted(rows, key=key):
            encoded.extend(f"{mode.lstrip('0')} {name}\0".encode())
            encoded.extend(bytes.fromhex(oid))
        calculated = sha1(f"tree {len(encoded)}\0".encode() + encoded).hexdigest()
        assert calculated == (paths[path][2] if path else commit["tree"]), (path, calculated)
    return paths, len(children)


def exact_diff():
    commits = read(HERE / "commits.json")
    comparisons = read(HERE / "compare.json")
    result = {}
    for repo in ("seL4", "isabelle"):
        inputs = [json.loads(gzip.decompress((HERE / f"{repo}-{arm}.json.gz").read_bytes()))
                  for arm in ("observed", "release")]
        (observed, ob_trees), (release, re_trees) = [
            tree_projection(raw, commits[repo][arm]) for raw, arm in zip(inputs, ("observed", "release"), strict=True)
        ]
        a, b = [{k: v for k, v in members.items() if v[1] != "tree"} for members in (observed, release)]
        changed = {path: {"observed": a.get(path), "release": b.get(path)}
                   for path in sorted(a.keys() | b.keys()) if a.get(path) != b.get(path)}
        comparison = comparisons[repo]
        assert sorted(changed) == sorted(comparison["files"])
        assert comparison["ahead_by"] == comparison["total_commits"] == len(comparison["commits"])
        assert comparison["behind_by"] == 0 and comparison["status"] == "ahead"
        assert comparison["merge_base"] == comparison["base"]
        ordered = ("observed", "release") if repo == "seL4" else ("release", "observed")
        assert comparison["base"] == commits[repo][ordered[0]]["sha"]
        assert comparison["commits"][-1] == commits[repo][ordered[1]]["sha"]
        result[repo] = {
            "commits": commits[repo], "leaf_changes": changed,
            "chronological_commits": comparison["ahead_by"],
            "directory_objects_verified": {"observed": ob_trees, "release": re_trees},
            "input_hashes": [i["response_sha256"] for i in inputs],
        }
    assert set(result["seL4"]["leaf_changes"]) == {"CHANGES.md", "VERSION"}
    assert any(path.startswith("src/Pure/") for path in result["isabelle"]["leaf_changes"])
    return result


def sessions(excerpt, domains):
    setup = [row["text"] for row in excerpt["setup"]]
    domains_text = f"Testing for L4V_ARCH='X64', L4V_FEATURES='', L4V_PLAT='', INPUT_NUM_DOMAINS='{domains}'"
    assert sum(text.endswith(domains_text) for text in setup) == 1
    action, = [m[1] for line in setup if (m := re.search(r"seL4/ci-actions@master' \(SHA:([a-f0-9]{40})\)", line))]
    manifest = {p["name"]: p["revision"] for p in excerpt["manifest_summary"]["projects"]}
    for name, revision in manifest.items():
        assert any(re.search(rf" +{name}: {revision[:8]} ", line) for line in setup)
    assert manifest["l4v"] == L4V
    statuses, real = {}, {}
    for row in excerpt["test_rows"]:
        match = TARGET.fullmatch(row["text"])
        assert match is not None, row
        name, value, h, m, s, *_ = match.groups()
        assert name not in statuses
        statuses[name] = value
        real[name] = 3600 * int(h) + 60 * int(m) + int(s)
    finished = len(statuses)
    assert all(value == "passed" for value in statuses.values())
    assert sum(row.endswith(f"{finished}/{finished} tests succeeded.") for row in setup) == 1
    cache = sorted(Path(r["text"].split()[-1]).name for r in excerpt["restored_heap_entries"])
    assert len(cache) == len(set(cache))
    assert excerpt["observed_proof_option_lines"] == []
    return {"domains": domains, "action": action, "manifest": manifest,
            "finished_tests": finished, "test_names": sorted(statuses), "restored_heap_names": cache,
            "visible_proof_options": [], "reported_seconds": real, "decoded_log": excerpt["decoded"],
            "preprocessed_c_sloc": int(next(text.split()[-1] for text in setup if "kernel_all.c_pp:" in text))}


def check(root):
    base = from_base(root, RT38 / "SEL4-X64-UPSTREAM-BASELINE-01/evidence.json")
    previous = from_base(root, RT38 / "X64-PROOF-RUNNER-PREFLIGHT-01/evidence.json")
    upstream = from_base(root, RT38 / "SEL4-X64-UPSTREAM-CI-01/metadata.json")
    pins = base["release_manifest_projects"] | {"isabelle": base["resolved_isabelle_commit"]}
    selected = previous["checks"]["explicit-x64-clean"]["launcher"]["selected_tests"]
    raw = read(HERE / "public-excerpts.json")
    results = {job: sessions(raw[job], domains) for job, domains in JOBS.items()}
    delta = exact_diff()
    for job, result in results.items():
        assert any(str(row["id"]) == job and row["conclusion"] == "success"
                   for row in upstream["runs"]["40997518952"]["x64_jobs"])
        result["release_target_matches"] = sorted(set(selected) & set(result["test_names"]))
        result["matched_release_pins"] = sorted(name for name, value in result["manifest"].items() if pins[name] == value)
        assert result["release_target_matches"] == sorted(selected)
        assert result["matched_release_pins"] == ["HOL", "l4v", "polyml"]
        for repo, record in delta.items():
            assert result["manifest"][repo] == record["commits"]["observed"]["sha"]
            assert pins[repo] == record["commits"]["release"]["sha"]
    return {"baseline": BASE, "jobs": results, "trees": delta, "independent_Isabelle_runs": 0}


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("checkout", type=Path)
    print(json.dumps(check(parser.parse_args().checkout), indent=2, sort_keys=True))
