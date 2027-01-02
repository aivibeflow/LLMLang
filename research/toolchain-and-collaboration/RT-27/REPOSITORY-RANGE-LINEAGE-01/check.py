"""Replay selected package versions and check their independent Git ancestry."""

import argparse
import json
import os
from pathlib import Path
import runpy
import shutil
import subprocess
from tempfile import TemporaryDirectory
from unittest.mock import patch

BASELINE = "e21fd5b8690515908a767a659b11231f942bf879"
RANGE = "research/toolchain-and-collaboration/RT-27/REPOSITORY-RANGE-01"
PACKAGE = "range_version_lineage"
VALUES = {"1": 41, "2": 42, "3": 42}
GIT_IDENTITY = {
    "GIT_AUTHOR_NAME": "LLMLang fixture", "GIT_AUTHOR_EMAIL": "fixture@example.invalid",
    "GIT_COMMITTER_NAME": "LLMLang fixture", "GIT_COMMITTER_EMAIL": "fixture@example.invalid",
    "GIT_AUTHOR_DATE": "2026-12-19T00:00:00Z", "GIT_COMMITTER_DATE": "2026-12-19T00:00:00Z",
}


def git(root, *args):
    """Operate on the named checkout or the local fixture repository."""
    return subprocess.check_output(["git", "-C", root, *args], timeout=20).decode().strip()


def body(value):
    """Write the exact scalar source independently of the stored rows."""
    return f"{{ return {value}; }}"


def publish(server_bin, work):
    """Publish actual Toolchain snapshots through a rebind and a version-only edit."""
    from mcp_e2e import apply_request, local, scope, server, shutdown_suite_daemons

    def implementation(name, value, requirement):
        return {"op": "put_function", "id": name, "signature": "() -> I64",
                "canonical_body": body(value), "provided_contract": requirement}

    snapshots, providers = {}, {}
    try:
        with server(server_bin, work / "author") as client:
            space = client.call("create_package", {"name": PACKAGE, "language_version": "2.5.8.1.1"})
            first = client.call("apply_change_set", apply_request(space["workspace_id"], 0, "first", [
                {"op": "set_version", "version": "1", "expected_version": None},
                {"op": "put_contract", "id": "plain", "rules": []},
                implementation("provider", 41, local("plain")),
                {"op": "put_interface", "id": "api", "name": "provider", "public_contract": local("plain")},
                {"op": "bind", "interface": local("api"), "implementation": local("provider"),
                 "expected_implementation": None},
            ]))
            snapshots["1"] = client.call("commit_workspace", scope(first))
            ids = first["identities"]
            providers["1"] = ids["provider"]
            for version, previous in (("2", "1"), ("3", "2")):
                parent = client.call("open_workspace", {"snapshot_id": snapshots[previous]["snapshot_id"]})
                changes = [{"op": "set_version", "version": version, "expected_version": previous}]
                if version == "2":
                    changes += [implementation("revision", 42, ids["plain"]),
                                {"op": "bind", "interface": ids["api"], "implementation": local("revision"),
                                 "expected_implementation": providers["1"]}]
                edited = client.call("apply_change_set", apply_request(parent["workspace_id"], parent["revision"],
                                                                     f"version-{version}", changes))
                snapshots[version] = client.call("commit_workspace", scope(edited))
                providers[version] = edited["identities"]["revision"] if version == "2" else providers["2"]
    finally:
        shutdown_suite_daemons()
    assert providers["1"] != providers["2"]
    assert len({row["snapshot_id"] for row in snapshots.values()}) == 3
    return snapshots, providers, ids["api"]


def histories(root, snapshots):
    """Store exports in Git and produce a same-tree ancestry control."""
    root.mkdir()
    commits, trees = {}, {}
    git(root, "init", "-q", "-b", "observed")
    with patch.dict(os.environ, GIT_IDENTITY):
        for version, snapshot in snapshots.items():
            package = root / PACKAGE
            if package.exists():
                shutil.rmtree(package)
            shutil.copytree(snapshot["package_path"], package)
            git(root, "add", "--", PACKAGE)
            git(root, "commit", "-qm", f"Publish selected version {version}")
            commits[version] = git(root, "rev-parse", "HEAD")
            trees[version] = git(root, "rev-parse", "HEAD^{tree}")
        alternate_parent = git(root, "commit-tree", trees["1"], "-m", "Alternative predecessor")
        alternate = git(root, "commit-tree", trees["2"], "-p", alternate_parent, "-m", "Same contents, alternate parent")
    git(root, "update-ref", "refs/heads/alternative", alternate)
    return commits, trees, alternate_parent, alternate


def selection(tables, version, interface, expected):
    """Trace a selected version through exact binding and implementation records."""
    version_key, row = next((key, row) for key, row in tables["versions"].items() if row["version"] == version)
    assert row["version_hash"] == version_key
    binding_key, binding = next((key, row) for key, row in tables["bindings"].items()
                                if row["version_hash"] == version_key and row["interface_hash"] == interface)
    assert binding["impl_hash"] == expected
    provider = tables["functions"][expected]
    assert provider["canonical_body"] == body(VALUES[version])
    return {"version": version, "version_key": version_key, "binding_key": binding_key,
            "binding_hash": row["binding_hash"], "implementation": expected}


def require_parent(root, commit, parent):
    """Check direct Git ancestry outside the content indexes."""
    return git(root, "rev-list", "--parents", "-n", "1", commit).split() == [commit, parent]


def main():
    """Check addressed package rows, actual range routes and the ancestry control."""
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("checkout", "server", "native", "protoc"):
        parser.add_argument(key, type=lambda raw: Path(raw).resolve(strict=True))
    args = parser.parse_args()
    historical = json.loads((args.checkout / RANGE / "evidence.json").read_bytes())
    assert not git(args.checkout, "diff", "--name-only", BASELINE, "--",
                   RANGE, "draft/build/server/tests", "draft/build/library/proto/spg.proto")
    helpers = runpy.run_path(args.checkout / RANGE / "run.py")
    digest = helpers["digest"]
    fingerprints = {key: digest(getattr(args, key).read_bytes()) for key in ("server", "native", "protoc")}
    assert fingerprints["server"] == historical["server_sha256"]
    assert fingerprints["native"] == historical["native_probe_sha256"]
    assert subprocess.check_output([args.protoc, "--version"], text=True).strip() == historical["protoc"]
    with TemporaryDirectory(prefix="llmlang-range-lineage-") as temp:
        work = Path(temp)
        schema = helpers["load_proto"](args.protoc, work)
        snapshots, providers, interface = publish(args.server, work)
        origin = work / "repository"
        commits, trees, alternate_parent, alternate = histories(origin, snapshots)
        checkout = work / "checkout"
        git(work, "clone", "-q", "--no-hardlinks", origin, checkout)
        from mcp_e2e import server, shutdown_suite_daemons
        records = {}
        try:
            with server(args.server, work / "importer") as client:
                for label, commit in (*commits.items(), ("substitution", alternate)):
                    git(checkout, "checkout", "-q", "--detach", commit)
                    source = checkout / PACKAGE
                    export = work / f"export-{label}"
                    native = json.loads(subprocess.check_output([args.native, "replay", source, export], timeout=30))
                    profile = json.loads((source / "manifest.json").read_bytes())["profile"].rsplit(".", 1)[1]
                    assert (source / "manifest.json").read_bytes() == (export / "manifest.json").read_bytes()
                    version = "2" if label == "substitution" else label
                    imported = client.call("import_package", {"path": str(source)})
                    assert imported["snapshot_id"] == snapshots[version]["snapshot_id"]
                    assert imported["version"] == version
                    records[label] = {"profile": profile, "reimported_snapshot": imported["snapshot_id"], "rows": {
                        name: helpers["table_check"](schema, profile, source, export, name, rows, work)
                        for name, rows in native["tables"].items()
                    }, "selection": selection(native["tables"], version, interface, providers[version])}
        finally:
            shutdown_suite_daemons()
        assert records["2"] == records.pop("substitution")
        assert git(checkout, "rev-parse", f"{alternate}^{{tree}}") == trees["2"]
        assert require_parent(checkout, commits["2"], commits["1"])
        assert require_parent(checkout, commits["3"], commits["2"])
        assert require_parent(checkout, alternate, alternate_parent)
        assert not require_parent(checkout, alternate, commits["1"])
    receipt = {"baseline": BASELINE, "tools_sha256": fingerprints, "observations": records,
               "versions": {key: row["snapshot_id"] for key, row in snapshots.items()},
               "git": {"commits": commits, "trees": trees, "alternate_commit": alternate,
                       "alternate_parent": alternate_parent, "alternate_has_same_tree": True,
                       "both_range_routes_accept_equal_contents": True, "wrong_parent_is_refused": True}}
    print(json.dumps(receipt, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
