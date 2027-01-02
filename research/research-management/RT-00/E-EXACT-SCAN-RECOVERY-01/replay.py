"""Verify the recovered GitHub link-audit evidence and replay on exact Git blobs."""

import argparse
from collections import Counter, defaultdict
import gzip
import hashlib
import json
from pathlib import Path, PurePosixPath
import re
import subprocess
from tempfile import TemporaryDirectory
from urllib.parse import unquote, urlsplit
from zipfile import ZipFile

HERE = Path(__file__).resolve().parent
RECOVERED = "8235f135739b65f1c5be7c5e43ed0c1adf857a46"
SUMMARY = re.compile(r"(\d+) Total \(in [^)]+\) .*?(\d+) Unique .*?(\d+) OK .*?(\d+) Errors .*?(\d+) Excluded")
EXPECTED_MEMBERS = {"lychee-image-digest.txt", "lychee-report.log", "environment.txt", "lychee-version.txt", "result.txt"}


def object_id(kind, contents):
    return hashlib.sha1(f"{kind} {len(contents)}\0".encode() + contents).hexdigest()


def sha(contents):
    return hashlib.sha256(contents).hexdigest()


def document(row):
    return row["type"] == "blob" and row["path"].startswith("research/") and Path(row["path"]).suffix in {".md", ".mdx"}


def verified_tree(tree):
    children = defaultdict(list)
    for row in tree["tree"]:
        path = PurePosixPath(row["path"])
        assert not path.is_absolute() and ".." not in path.parts and str(path) == row["path"]
        assert (row["mode"], row["type"]) in {("040000", "tree"), ("100644", "blob"), ("100755", "blob")}
        children[str(path.parent)].append(row)
    def tree_digest(directory):
        payload = []
        def order(row):
            return (PurePosixPath(row["path"]).name + ("/" if row["type"] == "tree" else "")).encode()
        for row in sorted(children[directory], key=order):
            if row["type"] == "tree":
                assert tree_digest(row["path"]) == row["sha"]
            mode = row["mode"].lstrip("0")
            name = PurePosixPath(row["path"]).name
            payload.append(f"{mode} {name}\0".encode() + bytes.fromhex(row["sha"]))
        return object_id("tree", b"".join(payload))
    assert tree_digest(".") == tree["sha"]


def populate(tree, target):
    """Use Git objects plus the one authenticated recovered file; never execute source."""
    data_recovered = gzip.decompress((HERE / "recovered-blob.gz").read_bytes())
    assert object_id("blob", data_recovered) == RECOVERED
    target.mkdir()
    for row in tree["tree"]:
        if row["type"] != "blob":
            continue
        if row["sha"] == RECOVERED:
            data = data_recovered
        else:
            data = subprocess.check_output(["git", "cat-file", "blob", row["sha"]])
        assert len(data) == row["size"] and object_id("blob", data) == row["sha"]
        path = target / row["path"]
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
        path.chmod(int(row["mode"], 8) & 0o777)


def scan_log(text):
    clean = re.sub(r"\x1b\[[0-9;]*m", "", text)
    [summary] = SUMMARY.findall(clean)
    counts = dict(zip(("occurrences", "unique", "accepted", "errors", "excluded"), map(int, summary), strict=True))
    records = {kind: Counter(line for line in clean.splitlines() if line.startswith(f"[{kind}]"))
               for kind in ("ERROR", "EXCLUDED")}
    return counts, records


def issue_coordinates(text, tree):
    blobs = {row["path"]: row["sha"] for row in tree["tree"] if row["type"] == "blob"}
    source = None
    rows = []
    for line in text.splitlines():
        heading = re.fullmatch(r"\[([^]]+)\]:", line)
        if heading:
            source = heading[1]
        error = re.fullmatch(r"\[ERROR\] (.*?) \(at (\d+):(\d+)\) \| (.*)", line)
        if error and source is not None:
            uri = urlsplit(error[1])
            assert uri.scheme == "file" and uri.path.startswith("/input/")
            target = unquote(uri.path.removeprefix("/input/"))
            rows.append({
                "source": source, "source_blob": blobs[source], "line": int(error[2]), "column": int(error[3]),
                "target": target, "fragment": uri.fragment, "target_present": target in blobs,
                "diagnostic": error[4],
            })
    return sorted(rows, key=lambda row: (row["source"], row["line"], row["column"], row["target"]))


def archive_data(provenance, policy, p=HERE / "hosted-artifact.zip"):
    public = provenance["artifact"]
    original = policy["artifact"]
    assert public["id"] == original["id"] and public["name"] == original["name"]
    assert public["digest"] == original["digest"] == "sha256:" + sha(p.read_bytes())
    assert public["size_in_bytes"] == original["size_in_bytes"] == p.stat().st_size
    assert provenance["run"]["id"] == provenance["job"]["run_id"] == public["workflow_run"]["id"] == policy["run"]
    assert provenance["run"]["head_sha"] == provenance["job"]["head_sha"] == public["workflow_run"]["head_sha"]
    assert [provenance[x]["conclusion"] for x in ("run", "job")] == ["success", "success"]
    assert provenance["run"]["head_sha"] in policy["merge"]["parents"]
    with ZipFile(p) as z:
        assert len(z.namelist()) == len(EXPECTED_MEMBERS) and set(z.namelist()) == EXPECTED_MEMBERS
        assert sum(entry.file_size for entry in z.infolist()) < 256 * 1024
        return {name: z.read(name).decode() for name in EXPECTED_MEMBERS}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("scanner", type=Path)
    args = parser.parse_args()
    p = json.loads((HERE / "protocol.json").read_bytes())
    provenance = json.loads((HERE / "provenance.json").read_bytes())
    tree = json.loads(gzip.decompress((HERE / "tree.json.gz").read_bytes()))
    assert tree["sha"] == p["merge"]["tree"]
    verified_tree(tree)
    members = archive_data(provenance, p)
    logged = json.loads((HERE / "job-scan-lines.json").read_bytes())
    lines = logged["selected"]
    assert logged["job"] == provenance["job"]["id"]
    assert lines["checkout"].endswith(p["merge"]["sha"])
    assert lines["image"].endswith(members["lychee-image-digest.txt"].strip())
    assert lines["version"].endswith(members["lychee-version.txt"].strip())
    assert lines["status"].endswith(members["result.txt"].strip())
    assert "--offline --include-fragments --root-dir /input --no-progress --verbose" in lines["command"]
    env = dict(line.split("=", 1) for line in members["environment.txt"].splitlines())
    assert env["repository_commit"] == p["merge"]["sha"] and env["network_mode"] == "offline"
    counts, old_records = scan_log(members["lychee-report.log"])
    issues = issue_coordinates(members["lychee-report.log"], tree)
    assert scan_log(lines["summary"])[0] == counts
    docs = Counter(Path(row["path"]).suffix for row in tree["tree"] if document(row))
    assert docs == {".md": int(env["markdown_files"]), ".mdx": int(env["mdx_files"])}
    assert p["expected"] == {k: counts[k] for k in ("occurrences", "accepted", "errors", "excluded")} | {"documents": sum(docs.values())}
    assert set(old_records["ERROR"].values()) == {2}
    assert len(old_records["ERROR"]) == counts["errors"]
    assert len(issues) == counts["errors"]
    assert sum(old_records["EXCLUDED"].values()) == counts["excluded"]
    assert sha(args.scanner.read_bytes()) == provenance["standalone"]["sha256"]
    assert subprocess.check_output([args.scanner, "--version"], text=True).strip() == provenance["standalone"]["version"]
    with TemporaryDirectory(prefix="llmlang-early-scan-") as directory:
        root = Path(directory) / "input"
        populate(tree, root)
        replay = subprocess.run([args.scanner, "--offline", "--include-fragments", "--root-dir", root,
                                 "--no-progress", "--verbose", "research/**/*.md", "research/**/*.mdx"],
                                cwd=root, text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                                timeout=120)
        replay_text = replay.stdout.replace(str(root), "/input")
        new_counts, new_records = scan_log(replay_text)
        assert issue_coordinates(replay_text, tree) == issues
    assert new_counts == counts and new_records == old_records
    assert replay.returncode == 2 and members["result.txt"].strip() == "lychee_exit_code=2"
    comparison = {kind.lower(): {"archived_lines": sum(old_records[kind].values()),
                                 "local_lines": sum(new_records[kind].values()),
                                 "archive_only_lines": sum((old_records[kind] - new_records[kind]).values()),
                                 "local_only_lines": sum((new_records[kind] - old_records[kind]).values())}
                  for kind in old_records}
    return {"merge": p["merge"]["sha"], "tree": tree["sha"], "documents": docs,
            "materialized_blobs": sum(row["type"] == "blob" for row in tree["tree"]),
            "published_archive": provenance["artifact"], "original_job": logged["job"],
            "original_container": members["lychee-image-digest.txt"].strip(),
            "standalone": provenance["standalone"], "recorded_counts": counts,
            "local_counts": new_counts, "multiset_comparison": comparison, "error_coordinates": issues}


if __name__ == "__main__":
    print(json.dumps(main(), indent=2, sort_keys=True))
