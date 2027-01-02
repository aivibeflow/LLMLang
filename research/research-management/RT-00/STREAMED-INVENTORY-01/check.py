#!/usr/bin/env python3
"""Stream exact Git research objects and rebuild the navigation checkpoint."""

import argparse
from collections import Counter, defaultdict, deque
from hashlib import new as new_hash
import json
from pathlib import PurePosixPath
import platform
import posixpath
import subprocess
from urllib.parse import unquote, urlsplit

PRIOR = "e80332e5c07acb492cf51fe142cb7d6bda26ba95"
PIN = "e74323c3d7ea385937b599436bc3249ab0d704d5"
ROOTS = ("research/README.md", "PLAN.md")
SNAPSHOTS = "research/references/SNAPSHOT-MANIFEST.json"
COVERAGE = ".github/scripts/audit_research_index_coverage.py"
REFERENCE = "research/research-management/RT-00/BRANCH-INVENTORY-01/continuation-e80332e5.json"
MANIFEST = "research/research-management/RESEARCH-CORPUS-INVENTORY-2026-11-20.json"
NEGATIVE_TARGET = "research/research-management/RT-00/RT-00-VERIFICATION-ARCHIVE-ROUTES.md"


def require(condition, detail):
    """Fail closed on a mismatching or unsupported object or receipt."""
    if not condition:
        raise SystemExit(f"Inventory evidence mismatch: {detail}")


def git(*args):
    """Read Git metadata from the existing repository history."""
    return subprocess.check_output(["git", *args])


def tree(commit):
    """Read tracked path, mode, object type, ID and size without extraction."""
    records = {}
    for record in git("ls-tree", "-r", "-l", "-t", "-z", commit).split(b"\0"):
        if record:
            metadata, path = record.decode("utf-8").split("\t", 1)
            mode, kind, oid, size = metadata.split()
            records[path] = (mode, kind, oid, None if size == "-" else int(size))
    return records


def is_doc(path):
    """Recognize the Markdown and MDX scope of the earlier inventory."""
    return PurePosixPath(path).suffix.lower() in {".md", ".mdx"}


def artifacts(entries):
    """Index only the research files supported by the historical inventory."""
    rows = {}
    for path, (mode, kind, oid, size) in entries.items():
        if path.startswith("research/") and kind != "tree":
            require(kind == "blob" and mode in {"100644", "100755"}, (path, mode, kind))
            rows[path] = (mode, oid, size)
    return rows


def read_blob(proc, oid, size, algorithm):
    """Read and independently check exact object framing and size."""
    proc.stdin.write(f"{oid}\n".encode())
    proc.stdin.flush()
    header = proc.stdout.readline().decode().split()
    require(header == [oid, "blob", str(size)], (oid, header))
    data = proc.stdout.read(size)
    require(len(data) == size and proc.stdout.read(1) == b"\n", (oid, "batch framing"))
    checker = new_hash(algorithm)
    checker.update(f"blob {size}\0".encode())
    checker.update(data)
    require(checker.hexdigest() == oid, (oid, "blob digest"))
    return data


def stream_objects(trees):
    """Verify every unique research blob and retain only needed text projections."""
    tool_bytes = [git("show", f"{rev}:{COVERAGE}") for rev in (PRIOR, PIN)]
    require(tool_bytes[0] == tool_bytes[1], "link extraction method changed between pins")
    parser = {}
    exec(compile(tool_bytes[0], COVERAGE, "exec"), parser)
    objects = {}
    doc_hashes = set()
    json_hashes = set()
    for entries in trees:
        selected = artifacts(entries)
        selected["PLAN.md"] = (entries["PLAN.md"][0], entries["PLAN.md"][2], entries["PLAN.md"][3])
        for path, (_, oid, size) in selected.items():
            require(oid not in objects or objects[oid] == size, (oid, "tree size"))
            objects[oid] = size
            if is_doc(path):
                doc_hashes.add(oid)
            elif path in {SNAPSHOTS, MANIFEST, REFERENCE}:
                json_hashes.add(oid)
    targets = {}
    inline_only = {}
    json_inputs = {}
    algorithm = git("rev-parse", "--show-object-format").decode().strip()
    with subprocess.Popen(["git", "cat-file", "--batch"], stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE) as batch:
        for oid, size in sorted(objects.items()):
            body = read_blob(batch, oid, size, algorithm)
            if oid in doc_hashes:
                text = body.decode("utf-8")
                targets[oid] = parser["extract_targets"](text)
                inline_only[oid] = parser["extract_targets"](parser["REFERENCE_DEF"].sub("", text))
            if oid in json_hashes:
                json_inputs[oid] = json.loads(body)
        batch.stdin.close()
        require(batch.wait() == 0, "cat-file exit")
    return targets, inline_only, json_inputs, {
        "unique_objects_including_plan": len(objects),
        "unique_object_body_bytes": sum(objects.values()),
        "object_format": algorithm,
        "parser_blob": git("rev-parse", f"{PIN}:{COVERAGE}").decode().strip(),
    }, parser["is_index_document"]


def resolve(entries, path, href):
    """Resolve relative links against the tracked tree, preserving the raw directory target."""
    parsed = urlsplit(href.strip())
    if parsed.scheme or parsed.netloc or href.startswith(("/", "#")):
        return None, None
    decoded = unquote(parsed.path)
    if not decoded:
        return None, None
    linked = posixpath.normpath(posixpath.join(posixpath.dirname(path), decoded))
    if linked == ".." or linked.startswith("../"):
        return None, None
    if linked not in entries or entries[linked][1] != "tree":
        return linked, None
    readme = posixpath.join(linked, "README.md")
    return readme if readme in entries else linked, linked


def reachable(edges):
    """Traverse only edges rooted at the research index or project plan."""
    visited = set(ROOTS)
    pending = deque(ROOTS)
    while pending:
        added = edges.get(pending.popleft(), set()) - visited
        visited.update(added)
        pending.extend(added)
    return visited


def navigation(entries, research, targets, inline_only, is_index):
    """Compute link and directory reachability and retain unresolved raw path occurrences."""
    docs = {path for path in research if is_doc(path)}
    by_directory = defaultdict(set)
    for path in research:
        for parent in PurePosixPath(path).parents:
            if parent.as_posix().startswith("research"):
                by_directory[parent.as_posix()].add(path)

    direct, directories, literal = defaultdict(set), defaultdict(set), defaultdict(set)
    concrete = defaultdict(set)
    inbound, index_inbound, unresolved = set(), set(), []
    for path in sorted(docs | set(ROOTS)):
        oid = entries[path][2]
        concrete_targets = set(inline_only[oid])
        for href in targets[oid]:
            target, directory = resolve(entries, path, href)
            if target is None:
                continue
            if target in research:
                direct[path].add(target)
                if directory is None:
                    literal[path].add(target)
                    if href in concrete_targets:
                        concrete[path].add(target)
            if directory is not None:
                directories[path].update(by_directory[directory])
            if target in docs and path != target:
                inbound.add(target)
                if is_index(path):
                    index_inbound.add(target)
            if target not in entries:
                unresolved.append({"source": path, "target": href})
    visible = {path: direct[path] | directories[path] for path in docs | set(ROOTS)}
    direct_seen = reachable(direct) & research.keys()
    visible_seen = reachable(visible) & research.keys()
    literal_seen = reachable(literal) & research.keys()
    concrete_seen = reachable(concrete) & research.keys()
    return {
        "summary": {
            "artifacts": len(research), "markdown_mdx_documents": len(docs),
            "artifacts_reachable_by_document_links": len(direct_seen),
            "documents_reachable_by_document_links": len(docs & direct_seen),
            "artifacts_reachable_with_directory_links": len(visible_seen),
            "documents_reachable_with_directory_links": len(docs & visible_seen),
            "documents_without_a_direct_index_link": len(docs - index_inbound),
            "documents_without_an_incoming_document_link": len(docs - inbound),
        },
        "artifacts_unreachable_with_directory_links": sorted(research.keys() - visible_seen),
        "documents_unreachable_by_document_links": sorted(docs - direct_seen),
        "documents_without_incoming_document_link": sorted(docs - inbound),
        "documents_unreachable_without_readme_redirects": sorted(docs - literal_seen),
        "documents_unreachable_without_declared_references_or_readme_redirects": sorted(docs - concrete_seen),
        "unresolved_local_path_occurrences": sorted(unresolved, key=lambda row: (row["source"], row["target"])),
    }, direct, directories


def snapshot_details(entries, research, json_inputs):
    """Check manifest-declared reference identities and same-stem translation candidates."""
    manifest = json_inputs[entries[SNAPSHOTS][2]]
    snapshots = []
    for source in manifest["sources"]:
        for row in source["files"]:
            local = research.get(row["local"])
            snapshots.append({
                **row, "repository": source["repository"], "commit": source["commit"],
                "local_matches_manifest": bool(local and local[1] == row["upstream_blob_sha"]),
            })
    companions = []
    for path in sorted(research):
        if path.endswith(".ru.md"):
            companion = path.removesuffix(".ru.md") + ".md"
            companions.append({"russian": path, "english_same_stem": companion if companion in research else None})
    return snapshots, companions


def duplicates(research):
    """Collect exact duplicate bytes by their Git blob identities."""
    paths = defaultdict(list)
    for path, (_, oid, _) in sorted(research.items()):
        paths[oid].append(path)
    return {oid: members for oid, members in paths.items() if len(members) > 1}


def state(research):
    """Return deterministic path metadata suitable for a reconstructible delta."""
    return {path: {"mode": mode, "blob": oid, "bytes": size}
            for path, (mode, oid, size) in sorted(research.items())}


def compare(base, result):
    """Produce a compact delta and demonstrate that it reconstructs the new inventory."""
    change = {"added": {}, "changed": {}, "removed": {}}
    for path in sorted(base.keys() | result.keys()):
        if path not in base:
            change["added"][path] = result[path]
        elif path not in result:
            change["removed"][path] = base[path]
        elif base[path] != result[path]:
            change["changed"][path] = {"before": base[path], "after": result[path]}
    reconstructed = {path: item for path, item in base.items() if path not in change["removed"]}
    reconstructed.update(change["added"])
    reconstructed.update({path: item["after"] for path, item in change["changed"].items()})
    require(reconstructed == result, "reconstructed inventory")
    return change


def manifest_gap(entries, research, json_inputs):
    """Compare historical recorded identities with exact checkpoint metadata."""
    manifest = json_inputs[entries[MANIFEST][2]]
    declared = {row["path"]: (row["git_blob_sha"], row["size_bytes"]) for row in manifest["artifacts"]}
    current = {path: row[1:] for path, row in research.items() if path != MANIFEST}
    return {
        "blob": entries[MANIFEST][2],
        "source_label": manifest["revision"],
        "records": len(declared),
        "unlisted_paths": len(current.keys() - declared.keys()),
        "records_for_paths_absent_from_tree": len(declared.keys() - current.keys()),
        "stale_shared_records": sum(current[path] != declared[path] for path in current.keys() & declared.keys()),
    }


def negative_control(direct, directories, target):
    """Delete all concrete inward links to a real report while retaining its tracked path."""
    before = reachable(direct)
    require(target in before and target not in ROOTS, target)
    sources = sorted(path for path in before if target in direct[path] and path != target)
    require(bool(sources), "control lacks live incoming links")
    detached = {path: destinations - {target} for path, destinations in direct.items()}
    after = reachable(detached)
    with_directory = reachable({path: detached.get(path, set()) | directories.get(path, set())
                                for path in direct.keys() | directories.keys()})
    require(target not in after, "detached document counted as directly reachable")
    require(target in with_directory, "detached control absent from directory-enhanced navigation")
    return {
        "path": target, "removed_incoming_sources_from_rooted_graph": sources,
        "lost_reachable_nodes": sorted(before - after),
        "directory_enhanced_reachability_after_control": target in with_directory,
    }


def check():
    """Reproduce the older baseline, then verify and record the newer snapshot."""
    earlier, latest = tree(PRIOR), tree(PIN)
    before, after = artifacts(earlier), artifacts(latest)
    targets, inline_only, json_inputs, stream, is_index = stream_objects((earlier, latest))
    prior_nav, _, _ = navigation(earlier, before, targets, inline_only, is_index)
    new_nav, direct, directories = navigation(latest, after, targets, inline_only, is_index)
    receipt = json_inputs[latest[REFERENCE][2]]
    require(receipt["branch"] == PRIOR, "archived baseline")
    require(prior_nav["summary"] == receipt["navigation"]["summary"], "archived navigation totals")
    recorded_unresolved = sorted(receipt["navigation"]["unresolved_local_path_occurrences"],
                                 key=lambda row: (row["source"], row["target"]))
    require(prior_nav["unresolved_local_path_occurrences"] == recorded_unresolved,
            "archived unresolved occurrence roster")
    require(duplicates(before) == receipt["duplicates"], "archived duplicate groups")
    b_snap, b_trans = snapshot_details(earlier, before, json_inputs)
    a_snap, a_trans = snapshot_details(latest, after, json_inputs)
    require(b_snap == receipt["snapshot_files"] and b_trans == receipt["translation_candidates"],
            "prior snapshots or translations")
    change = compare(state(before), state(after))
    previous_dups = duplicates(before)
    current_dups = duplicates(after)
    return {
        "schema": "llmlang.rt00.streamed-inventory.v1",
        "prior": PRIOR,
        "checkpoint": PIN,
        "python": platform.python_version(),
        "git": git("--version").decode().strip(),
        "stream": stream,
        "prior_archive_receipt_blob": latest[REFERENCE][2],
        "prior_navigation": prior_nav,
        "checkpoint_navigation": new_nav,
        "prior_historical_manifest": manifest_gap(earlier, before, json_inputs),
        "checkpoint_historical_manifest": manifest_gap(latest, after, json_inputs),
        "added_counts_by_direction": Counter(path.split("/")[1] for path in change["added"]),
        "inventory_delta": change,
        "new_duplicate_groups": {oid: paths for oid, paths in current_dups.items() if oid not in previous_dups},
        "removed_duplicate_groups": {oid: paths for oid, paths in previous_dups.items() if oid not in current_dups},
        "changed_duplicate_groups": {
            oid: {"before": previous_dups[oid], "after": paths}
            for oid, paths in current_dups.items() if oid in previous_dups and paths != previous_dups[oid]
        },
        "previous_duplicate_group_count": len(previous_dups),
        "current_duplicate_group_count": len(current_dups),
        "snapshot_manifest_blob": latest[SNAPSHOTS][2],
        "snapshot_entries": a_snap,
        "snapshot_entries_changed_since_prior": b_snap != a_snap,
        "translation_candidates": a_trans,
        "control": negative_control(direct, directories, NEGATIVE_TARGET),
    }


def main():
    """Emit the exact machine-readable receipt or compare it offline."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--verify", help="existing receipt path")
    args = parser.parse_args()
    rendered = json.dumps(check(), ensure_ascii=False, indent=2, sort_keys=True) + "\n"
    if args.verify:
        with open(args.verify, encoding="utf-8") as recorded:
            require(recorded.read() == rendered, "archived receipt contents")
    else:
        print(rendered, end="")


if __name__ == "__main__":
    main()
