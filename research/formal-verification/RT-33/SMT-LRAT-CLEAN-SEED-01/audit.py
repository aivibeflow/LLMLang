"""Check the archived source graph, dependency roles and local rollback identities."""

import argparse
from hashlib import sha256
import json
from pathlib import Path


HERE = Path(__file__).resolve().parent


def identity(value):
    return sha256(json.dumps(value, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def applicable(expected, candidate):
    return candidate.get("package_id") == expected and identity(candidate["contents"]) == expected


def check(record):
    graph = record["source_import_graph"]
    visited = set()
    pending = ["Seed"]
    while pending:
        name = pending.pop()
        if name in visited:
            continue
        visited.add(name)
        pending.extend(graph[name])
    assert visited == set(graph)

    package = record["package"]
    closure = visited - set(package["first"])
    archives = record["archive"]["archive_members"]
    for name in closure:
        stem = name.replace(".", "/")
        for member in (f"src/lean/{stem}.lean", f"lib/lean/{stem}.olean"):
            assert archives[member]["bytes"] > 0

    runtime = record["runtime"]["tools"]
    release_libraries = set()
    host_libraries = set()
    for tool in runtime.values():
        for path, fingerprint in tool["loaded"].items():
            archive = path.removeprefix("release/")
            if archive != path:
                assert archives[archive]["sha256"] == fingerprint
                release_libraries.add(archive)
            else:
                assert path.startswith("host/")
                host_libraries.add(path)

    certificates = record["external_kernel"]
    profiles = {}
    for label, manifest in package.items():
        root = certificates["first" if label == "second" else label]
        contents = {
            "baseline": record["baseline"],
            "certificate": record["exact_certificate"],
            "archive_sha256": record["archive"]["archive_sha256"],
            "tool_sha256": {name: info["binary_sha256"] for name, info in runtime.items()},
            "scope": "finite_unit_cnf_subject",
            "kernel_root": root["root"],
            "kernel_export_sha256": root["export_sha256"],
            "source_and_module_artifacts": {
                name: [row["source_sha256"], row["artifacts"]] for name, row in manifest.items()
            },
        }
        profiles[label] = {"package_id": identity(contents), "contents": contents}

    retained = profiles["first"]["package_id"]
    alternate = profiles["alternate"]
    relabeled = {**alternate, "package_id": retained}
    tests = {
        "clean_retained_repeat": applicable(retained, profiles["second"]),
        "clean_rollback": applicable(retained, profiles["rollback"]),
        "same_named_alternate_root": applicable(retained, alternate),
        "alternate_relabelled_as_retained": applicable(retained, relabeled),
    }
    assert tests == {"clean_retained_repeat": True, "clean_rollback": True,
                     "same_named_alternate_root": False, "alternate_relabelled_as_retained": False}
    assert record["stale_attempt"]["exit"] != 0
    return {
        "seed_manifests": {name: entry["package_id"] for name, entry in profiles.items()},
        "observations": tests,
        "counts": {"project_modules": len(visited - closure), "release_modules": len(closure),
                   "import_edges": sum(len(deps) for deps in graph.values()), "archive_members": len(archives),
                   "release_libraries": len(release_libraries), "host_libraries": len(host_libraries)},
        "archive_member_bytes": sum(member["bytes"] for member in archives.values()),
        "rechecked_export_bytes": {label: root["export_bytes"] for label, root in certificates.items()},
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("capture", type=Path)
    args = parser.parse_args()
    raw = args.capture.read_bytes()
    audit = check(json.loads(raw))
    audit["capture_sha256"] = sha256(raw).hexdigest()
    audit["audit_sha256"] = sha256(Path(__file__).read_bytes()).hexdigest()
    print(json.dumps(audit, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
