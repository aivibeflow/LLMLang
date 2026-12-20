"""Recover exact ordinary Toolchain package snapshots from tracked Git payloads."""

import argparse
from hashlib import file_digest, sha256
import importlib.util
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
PAYLOAD = "payload"
MAPPING = "mapping.json"
GIT_ENV = {**os.environ, "GIT_CONFIG_NOSYSTEM": "1", "GIT_CONFIG_GLOBAL": os.devnull,
           "GIT_AUTHOR_NAME": "RT-24 tracked package fixture", "GIT_AUTHOR_EMAIL": "fixture@example.invalid",
           "GIT_COMMITTER_NAME": "RT-24 tracked package fixture", "GIT_COMMITTER_EMAIL": "fixture@example.invalid",
           "GIT_AUTHOR_DATE": "2000-01-01T00:00:00Z", "GIT_COMMITTER_DATE": "2000-01-01T00:00:00Z"}


def fingerprint(path):
    """Record exact file size and digest."""
    with path.open("rb") as stream:
        return {"bytes": path.stat().st_size, "sha256": file_digest(stream, "sha256").hexdigest()}


def pinned_inputs(checkout, server):
    """Check exact source identities and load the prior ordinary author/inspection fixture."""
    server_fingerprint = fingerprint(server)
    assert server_fingerprint["sha256"] == PROTOCOL["server_sha256"]
    base = PROTOCOL["baseline"]
    paths = ("draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock")
    assert not subprocess.check_output(["git", "-C", checkout, "diff", "--name-only",
                                        PROTOCOL["server_source"], base, "--", *paths])
    previous = Path(PROTOCOL["previous"])
    source_paths = (previous / "check.py", previous / "protocol.json",
                    Path("research/toolchain-and-collaboration/RT-24/SNAPSHOT-MAPPING-RECOVERY-01/evidence.json"),
                    Path("draft/build/server/tests/mcp_e2e.py"),
                    Path("draft/build/server/tests/mcp_test_daemon.py"),
                    Path("draft/build/server/mcp_client.py"))
    inputs = {}
    for relative in source_paths:
        output = subprocess.check_output(["git", "-C", checkout, "show", f"{base}:{relative}"])
        assert output == (checkout / relative).read_bytes()
        inputs[str(relative)] = sha256(output).hexdigest()
    spec = importlib.util.spec_from_file_location("ordinary_mapping_fixture", checkout / previous / "check.py")
    prior = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(prior)
    return prior, inputs


def git(repo, *args):
    """Use ordinary Git without project-external configuration."""
    return subprocess.check_output(["git", "-C", repo, *args], env=GIT_ENV)


def git_text(repo, *args):
    """Decode an ordinary Git identifier or a human-readable observation."""
    return git(repo, *args).decode().strip()


def inventory(path):
    """Find all real regular files in one ordinary export."""
    result = {}
    for item in sorted(path.rglob("*")):
        assert not item.is_symlink()
        if item.is_file():
            result[str(item.relative_to(path))] = fingerprint(item)
    return result


def commit(repo, label):
    """Track the complete local fixture state as its exact nominated generation."""
    git(repo, "add", "-A")
    git(repo, "-c", "commit.gpgsign=false", "commit", "--quiet", "-m", label)
    identity = git_text(repo, "rev-parse", "HEAD")
    return {"name": label, "commit": identity, "tree": git_text(repo, "rev-parse", "HEAD^{tree}")}


def record_histories(prior, server, root, repository):
    """Commit exact producer package bytes and then retire the producer catalog."""
    git(repository, "init", "--quiet", "-b", "main", "--object-format=sha1")
    payload = repository / PAYLOAD
    mapping = repository / MAPPING
    with TemporaryDirectory(prefix="producer-", dir=root) as temporary:
        producer = Path(temporary)
        try:
            packages, ordinary, interface = prior.write_packages(server, producer)
            exports = {}
            observations = {}
            for label, artifact, version in zip(("provider42", "provider43"), packages, ordinary["versions"], strict=True):
                exports[label] = Path(artifact["package_path"])
                observations[label] = {"artifact": version, "files": inventory(exports[label])}
            histories = []
            for index, entry in enumerate(PROTOCOL["histories"]):
                label = entry["name"]
                choice = entry["export"]
                if index in (2, 3):
                    shutil.rmtree(payload)
                if index in (0, 2, 4):
                    shutil.copytree(exports[choice], payload)
                if choice is not None:
                    observed = observations[choice]["artifact"]
                    mapping.write_text(json.dumps({
                        "alias": "entry_a" if index == 0 else "entry_b",
                        "snapshot": observed["snapshot"], "version": observed["version"],
                        "selected": observed["selected"], "edge": observed["edge"],
                    }, indent=2, sort_keys=True) + "\n")
                histories.append(commit(repository, label) | entry)
        finally:
            prior.mcp.stop_suite_daemon(producer / "author")
    assert not producer.exists()
    return histories, observations, interface, ordinary["incompatible_retarget"]


def verify_tree(clone, generation):
    """Independently decode tracked Git blob objects and compare clean checkout bytes."""
    commit_id = generation["commit"]
    git(clone, "switch", "--quiet", "--detach", commit_id)
    entries = git(clone, "ls-tree", "-r", "-z", commit_id).split(b"\0")
    expected = {}
    for entry in filter(None, entries):
        metadata, file_bytes = entry.split(b"\t", 1)
        mode, kind, oid = metadata.decode().split()
        assert mode == "100644" and kind == "blob"
        relative = file_bytes.decode()
        assert relative == MAPPING or relative.startswith(PAYLOAD + "/")
        blob = git(clone, "cat-file", "blob", oid)
        check = clone / relative
        assert check.read_bytes() == blob
        ident = {"bytes": len(blob), "sha256": sha256(blob).hexdigest()}
        if relative.startswith(PAYLOAD + "/"):
            expected[relative.removeprefix(PAYLOAD + "/")] = ident
    assert inventory(clone / PAYLOAD) == expected
    assert not git(clone, "status", "--porcelain=v1")
    return expected


def restore(prior, server, catalog, checkout, generation, expected, interface):
    """Reimport from clone only, or observe missing tracked bytes fail closed."""
    alias = json.loads((checkout / MAPPING).read_text())
    request = {"path": str(checkout / PAYLOAD)}
    with prior.mcp.server(server, catalog) as client:
        response = client.call("import_package", request, succeeds=generation["ordinary_import"])
        if expected is None:
            assert response["code"] == "IoError"
            missing = client.call("inspect_spg", {"snapshot_id": alias["snapshot"], "table": "functions"},
                                  succeeds=False)
            assert missing["code"] == "MissingReference"
            return {"alias": alias, "import_code": response["code"], "snapshot_lookup": missing["code"]}
        assert response["verification_status"] == "unchecked"
        assert response["snapshot_id"] == alias["snapshot"]
        assert response["version"] == alias["version"]
        caller = alias["edge"]["caller"]
        assert caller == expected["edge"]["caller"]
        reflected = prior.observe_package(client, response | {"package_path": request["path"]}, caller, interface)
        assert reflected == expected
        assert reflected["edge"] == alias["edge"] and reflected["selected"] == alias["selected"]
        return {"alias": alias, "import_status": response["verification_status"], "observed": reflected}


def comparisons(prior, server, scratch):
    """Apply the frozen history roster to fresh ordinary catalogs."""
    repository = scratch / "repo"
    repository.mkdir()
    cases, producer, interface, refusal = record_histories(prior, server, scratch, repository)
    clone = scratch / "clone"
    git(scratch, "clone", "--quiet", "--no-local", str(repository), str(clone))
    outputs = []
    try:
        for generation in cases:
            path = scratch / ("catalog-" + generation["name"])
            export = producer.get(generation["export"])
            tracked = verify_tree(clone, generation)
            assert tracked == (export["files"] if export is not None else {})
            try:
                result = restore(prior, server, path, clone, generation,
                                 export["artifact"] if export is not None else None, interface)
            finally:
                prior.mcp.stop_suite_daemon(path)
            outputs.append(generation | {"tracked_payload": tracked, **result})
    finally:
        prior.mcp.shutdown_suite_daemons()
    initial, renamed, edited, missing, recreated = outputs
    assert initial["tree"] != renamed["tree"] and initial["observed"] == renamed["observed"]
    assert edited["alias"] == missing["alias"] == recreated["alias"]
    assert edited["tree"] == recreated["tree"] and edited["commit"] != recreated["commit"]
    assert edited["observed"] == recreated["observed"]
    assert edited["observed"]["selected"] != renamed["observed"]["selected"]
    assert edited["observed"]["edge"] == renamed["observed"]["edge"]
    allocated = sum(path.stat().st_blocks * 512 for path in scratch.rglob("*") if path.is_file())
    assert allocated <= PROTOCOL["scratch_budget_mib"] * 1024 * 1024
    archive = prior.compare_archive()
    return {"generations": outputs, "ordinary_incompatible_retarget": refusal,
            "compared_archived_histories": {name: len(cells) for name, cells in archive["projections"].items()},
            "compared_archived_cuts": sum(len(cell["recorded_exits"]) for cells in archive["projections"].values()
                                         for cell in cells.values()),
            "producer_catalog_absent_after_export": True, "final_allocated_scratch_bytes": allocated}


def main():
    """Pin the baseline, execute both interfaces and retain raw identity observations."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--server", type=Path, required=True)
    parser.add_argument("--checkout", type=Path, default=Path.cwd())
    args = parser.parse_args()
    prior, inputs = pinned_inputs(args.checkout.resolve(), args.server.resolve())
    with TemporaryDirectory(prefix="llmlang-tracked-package-") as directory:
        receipt = comparisons(prior, args.server.resolve(), Path(directory))
    print(json.dumps({"experiment": PROTOCOL["experiment"], "baseline": PROTOCOL["baseline"],
                      "server_source": PROTOCOL["server_source"], "server_sha256": PROTOCOL["server_sha256"],
                      "inputs_sha256": inputs, "python": sys.version.split()[0],
                      "git": git_text(args.checkout.resolve(), "--version"), **receipt}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
