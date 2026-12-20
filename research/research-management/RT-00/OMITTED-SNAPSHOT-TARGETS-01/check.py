"""Verify omitted snapshot destinations and exact upstream anchor identities."""

import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path, PurePosixPath
import platform
import posixpath
import re
import subprocess
from tempfile import TemporaryDirectory
from urllib.parse import unquote, urlsplit

HERE = Path(__file__).resolve().parent
PIN = "43719a62c5b5cff242d2fcdf4b929611cf0b4f87"
MANIFEST = "research/references/SNAPSHOT-MANIFEST.json"
SNAPSHOTS = "research/references/snapshots"
HISTORY = "research/research-management/RT-00/BRANCH-INVENTORY-01/continuation-e80332e5.json"
TOOL_STUDY = "research/compiler-and-translation/RT-13/LLVM-VALIDATORS-01"
LINK = re.compile(r"\]\(([^\s()]+)\)")
HEADING = re.compile(r"^ {0,3}#{1,6}\s+(.*?)(?:\s+#+)?$")
EXPLICIT = re.compile(r'<a\s+(?:name|id)=["\']([^"\']+)["\']', re.IGNORECASE)
FENCE = re.compile(r"^ {0,3}(?:`{3,}|~{3,})")


def pinned(path):
    """Read one tracked input from the immutable task tree."""
    return subprocess.check_output(["git", "show", f"{PIN}:{path}"])


def sha(content):
    """Summarize exact input bytes."""
    return sha256(content).hexdigest()


def blob(content):
    """Independently recover Git's blob identity through the Git CLI."""
    return subprocess.check_output(["git", "hash-object", "--stdin"], input=content).decode().strip()


def tree_entries(projection):
    """Validate the chosen subtree projection before comparing paths."""
    commit = projection["commit"]
    tree = projection["tree"]
    assert not tree["truncated"] and commit["tree"] == tree["sha"]
    entries = {record["path"]: record for record in tree["entries"]}
    assert len(entries) == len(tree["entries"])
    return entries


def markdown_lines(text):
    """Keep line coordinates while ignoring the fenced code in these snapshots."""
    fenced = False
    for line_number, line in enumerate(text.splitlines(), 1):
        if FENCE.match(line):
            fenced = not fenced
        elif not fenced:
            yield line_number, line


def match_anchors(text):
    """Read explicit anchors and simple GitHub-style heading IDs at named source lines."""
    anchors = {}
    counts = Counter()
    for number, line in markdown_lines(text):
        for identifier in EXPLICIT.findall(line):
            assert identifier not in anchors
            anchors[identifier] = {"line": number, "source": line, "kind": "explicit-anchor"}
        heading = HEADING.match(line)
        if heading:
            title = re.sub(r"\[([^\]]+)\]\([^)]+\)", r"\1", heading[1])
            title = re.sub(r"_([^_]+)_", r"\1", title)
            slug = re.sub(r"[^\w -]", "", title.casefold()).replace(" ", "-")
            suffix = counts[slug]
            counts[slug] += 1
            key = f"{slug}-{suffix}" if suffix else slug
            anchors[key] = {"line": number, "source": line, "kind": "heading"}
    return anchors


def missing_links(path, text, local_files):
    """Identify relative-file targets and retain the occurrence spelling and source line."""
    for number, line in markdown_lines(text):
        for target in LINK.findall(line):
            dest = urlsplit(target)
            if dest.scheme or dest.netloc or not dest.path or dest.path.startswith("/"):
                continue
            relative = posixpath.normpath(posixpath.join(posixpath.dirname(path), unquote(dest.path)))
            if relative not in local_files:
                yield (number, target, relative, unquote(dest.fragment))


def current_snapshot(manifest, upstream, sources):
    """Bind copied bytes and each omitted destination to the exact upstream pins."""
    evidence = []
    anchors = {}
    matched = []
    prior = json.loads(pinned(HISTORY))
    path_set = subprocess.check_output(["git", "ls-tree", "-r", "--name-only", "-z", PIN, SNAPSHOTS])
    local = set(path_set.decode().split("\0"))
    history = Counter((row["source"], row["target"])
                      for row in prior["navigation"]["unresolved_local_path_occurrences"]
                      if any(row["source"].startswith(f"{SNAPSHOTS}/{name}/") for name in ("OCI", "Alive2")))
    for family, key in (("OCI", "oci"), ("Alive2", "alive")):
        projection = upstream[key]
        repo = projection["repository"]
        published, = [record for record in manifest["sources"] if record["repository"] == repo]
        assert published["commit"] == projection["commit"]["sha"]
        assert published["tree_sha"] == projection["commit"]["tree"]
        entries = tree_entries(projection)
        for source in published["files"]:
            path = source["local"]
            original = source["source"]
            content = pinned(path)
            document_blob = blob(content)
            assert document_blob == source["upstream_blob_sha"] == entries[original]["sha"]
            matched.append({"path": path, "blob": document_blob, "upstream_path": original})
            if not path.endswith(".md"):
                continue
            for number, raw, missing_path, fragment in missing_links(path, content.decode(), local):
                dest = str(PurePosixPath(missing_path).relative_to(f"{SNAPSHOTS}/{family}"))
                assert dest in entries, (path, number, raw, dest)
                target = entries[dest]
                evidence.append({"family": family, "source": path, "source_blob": document_blob, "line": number,
                                 "raw": raw, "local_path": missing_path, "upstream_revision": published["commit"],
                                 "upstream_target": target, "fragment": fragment})
                if fragment:
                    raw_text = sources[target["sha"]]
                    assert blob(raw_text.encode()) == target["sha"]
                    entry = match_anchors(raw_text).get(fragment)
                    assert entry, (path, number, raw, dest, fragment)
                    anchors[dest, fragment] = {**entry, "target_blob": target["sha"]}
    assert Counter((row["source"], row["raw"]) for row in evidence) == history
    assert len(matched) == 6 and len(evidence) == 38
    return matched, evidence, anchors


def lychee_result(executable, output_dir, input_name):
    """Extract stable counters only from the independent local renderer."""
    proc = subprocess.run([str(executable), "--offline", "--no-progress", "--include-fragments=anchor-only",
                           "--format", "json", input_name], cwd=output_dir, capture_output=True, text=True)
    parsed = json.loads(proc.stdout)
    return {"exit": proc.returncode, "total": parsed["total"], "successes": parsed["successful"],
            "errors": parsed["errors"], "excluded": parsed["excludes"]}


def renderer_check(executable, anchors, sources):
    """Check the 12 anchor locations independently with Lychee and one miss control."""
    with TemporaryDirectory(prefix="omitted-snapshot-fragments-") as scratch:
        folder = Path(scratch)
        probe = []
        for (path, fragment), record in sorted(anchors.items()):
            (folder / path).write_bytes(sources[record["target_blob"]].encode())
            probe.append(f"- [Heading]({path}#{fragment})")
        (folder / "positive.md").write_text("\n".join(probe) + "\n")
        path, _ = next(iter(sorted(anchors)))
        (folder / "negative.md").write_text(f"[Intentional missing heading]({path}#llmlang-audit-absent-fragment)\n")
        found = lychee_result(executable, folder, "positive.md")
        refused = lychee_result(executable, folder, "negative.md")
        assert found == {"exit": 0, "total": len(anchors), "successes": len(anchors), "errors": 0, "excluded": 0}
        assert refused == {"exit": 2, "total": 1, "successes": 0, "errors": 1, "excluded": 0}
    return {"driver": subprocess.check_output([str(executable), "--version"], text=True).strip(),
            "driver_sha256": sha(executable.read_bytes()), "positive": found, "missing_anchor": refused}


def build_boundary(upstream, local):
    """Contrast the documentation snapshot with the independent pinned build evidence."""
    receipt = json.loads(pinned(f"{TOOL_STUDY}/evidence.json"))
    build_doc = pinned(f"{TOOL_STUDY}/BUILD.md")
    ref = upstream["alive"]
    build = upstream["build"]
    assert ref["repository"] == build["repository"]
    assert receipt["alive2_revision"] == build["commit"]["sha"] != ref["commit"]["sha"]
    assert receipt["alive2_revision"].encode() in build_doc
    reference_tree, build_tree = tree_entries(ref), tree_entries(build)
    subject_paths = ("README.md", "CMakeLists.txt", "tools/alive-tv.cpp")
    boundaries = {path: {"local_snapshot_contains": path in local,
                         "reference_revision_blob": reference_tree[path]["sha"],
                         "actual_build_revision_blob": build_tree[path]["sha"]} for path in subject_paths}
    assert boundaries["README.md"]["local_snapshot_contains"]
    assert not any(boundaries[path]["local_snapshot_contains"] for path in subject_paths[1:])
    assert all(row["reference_revision_blob"] != row["actual_build_revision_blob"] for row in boundaries.values())
    return {"reference_revision": ref["commit"]["sha"], "prior_build_revision": receipt["alive2_revision"],
            "prior_build_instructions_sha256": sha(build_doc), "source_comparison": boundaries,
            "prior_build_reexecuted_here": False}


def main():
    """Reproduce the frozen missing-link and claim-boundary ledger."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lychee", type=Path, required=True)
    args = parser.parse_args()
    upstream_source = (HERE / "upstream.json").read_bytes()
    sources = json.loads((HERE / "oci-fragment-sources.json").read_bytes())
    upstream = json.loads(upstream_source)["projections"]
    manifest = json.loads(pinned(MANIFEST))
    matched, occurrences, anchors = current_snapshot(manifest, upstream, sources)
    paths = {row["family"]: set() for row in occurrences}
    for row in occurrences:
        paths[row["family"]].add(row["upstream_target"]["path"])
    assert {key: len(val) for key, val in paths.items()} == {"OCI": 7, "Alive2": 6}
    assert len(anchors) == 12 and sum(bool(row["fragment"]) for row in occurrences) == 18
    executable = args.lychee.resolve()
    renderer = renderer_check(executable, anchors, sources)
    boundary = build_boundary(upstream, {item["upstream_path"] for item in matched if "/Alive2/" in item["path"]})
    print(json.dumps({"baseline": PIN, "python": platform.python_version(), "upstream_record_sha256": sha(upstream_source),
                      "manifest_sha256": sha(pinned(MANIFEST)), "history_sha256": sha(pinned(HISTORY)),
                      "matched_copies": matched, "occurrences": occurrences,
                      "anchors": {f"{p}#{a}": row for (p, a), row in sorted(anchors.items())},
                      "renderer": renderer, "build_boundary": boundary}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
