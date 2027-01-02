"""Cold recovery from ordinary package snapshots on both sides of a real Git conflict."""

import argparse
from hashlib import sha256
import importlib.util
import json
import os
from pathlib import Path
from shutil import copytree, rmtree
import subprocess
import sys
from tempfile import TemporaryDirectory

BASE = "49759f5d61aa5b67f3c2facf296bab3777e38148"
RT24 = Path("research/toolchain-and-collaboration/RT-24")
TRACKED = RT24 / "GIT-TRACKED-PACKAGE-RECOVERY-01"
MODELS = ("stable_entity", "explicit_lineage", "scoped_slot")


def load_inputs(checkout):
    """Pin both archive rows and the ordinary producer/checkout fixture."""
    sources = {}
    archived = {}
    for folder, field in (("COMMON-IDENTITY-HISTORIES-01", "histories"),
                          ("SNAPSHOT-MAPPING-RECOVERY-01", "archived_history_outcomes")):
        path = RT24 / folder / "evidence.json"
        content = subprocess.check_output(["git", "-C", checkout, "show", f"{BASE}:{path}"])
        assert (checkout / path).read_bytes() == content
        sources[str(path)] = sha256(content).hexdigest()
        archived[folder] = json.loads(content)[field]["divergent_edits"]
    first, second = archived.values()
    assert first == second and all(first[model] == "conflict" for model in MODELS)
    assert first["native_git"] == "catalog-conflict"
    for name in ("check.py", "protocol.json"):
        path = TRACKED / name
        content = subprocess.check_output(["git", "-C", checkout, "show", f"{BASE}:{path}"])
        assert (checkout / path).read_bytes() == content
        sources[str(path)] = sha256(content).hexdigest()
    spec = importlib.util.spec_from_file_location("divergent_fixture", checkout / TRACKED / "check.py")
    fixture = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(fixture)
    return fixture, sources, first


def right_branch(ordinary, server, catalog, package, base, provider):
    """Independently start from the ordinary base export and rebind its provider to 44."""
    mcp = ordinary.mcp
    with mcp.server(server, catalog) as client:
        loaded = client.call("import_package", {"path": package["package_path"]})
        assert loaded["snapshot_id"] == base["snapshot"] and loaded["verification_status"] == "unchecked"
        initial = client.call("open_workspace", {"snapshot_id": loaded["snapshot_id"]})
        edge = base["edge"]
        right = ordinary.apply(client, initial, "right-select-44", [
            {"op": "set_version", "version": "2.0.0", "expected_version": base["version"]},
            mcp.contract("right_contract", 44),
            mcp.implementation("right_provider", mcp.constant(44), mcp.local("right_contract")),
            {"op": "bind", "interface": provider, "implementation": mcp.local("right_provider"),
             "expected_implementation": base["selected"]},
        ])
        emitted, verification = ordinary.publish(client, right)
        artifact = ordinary.observe_package(client, emitted, edge["caller"], provider)
        assert artifact["edge"] == edge
        assert artifact["selected"] == right["identities"]["right_provider"]
        bindings = json.loads((Path(emitted["package_path"]) / "bindings.json").read_text())
        public, = [row["interfaceHash"] for row in bindings if row["implHash"] == edge["caller"]]
        required = edge["required_contract_hash"]
        opened = client.call("open_workspace", {"snapshot_id": emitted["snapshot_id"]})
        attempt = ordinary.apply(client, opened, "right-explicit-retarget", [
            {"op": "set_version", "version": "3.0.0", "expected_version": artifact["version"]},
            mcp.implementation("retarget_right", mcp.call_expression(artifact["selected"], required), required),
            {"op": "bind", "interface": public, "implementation": mcp.local("retarget_right"),
             "expected_implementation": edge["caller"]},
            {"op": "set_entry_point", "implementation": mcp.local("retarget_right"),
             "expected_implementation": edge["caller"]},
        ])
        rejection = client.call("commit_workspace", mcp.scope(attempt), succeeds=False)
        assert rejection["code"] == "VerificationFailed"
        kinds = sorted({failure["kind"] for failure in rejection["verification"]["failures"]})
        assert "provider-guarantee" in kinds
        assert ordinary.observe_package(client, emitted, edge["caller"], provider) == artifact
    return emitted, artifact, verification, {
        "attempted_caller": attempt["identities"]["retarget_right"],
        "attempted_callee": artifact["selected"], "required_contract": required,
        "code": rejection["code"], "failure_kinds": kinds,
    }


def make_histories(ordinary, fixture, server, scratch, repo):
    """Carry three exact ordinary exports into one Git fork, then retire both catalogs."""
    with TemporaryDirectory(prefix="producer-", dir=scratch) as directory:
        author = Path(directory)
        try:
            (base, left), observations, interface = ordinary.write_packages(server, author)
            common, lhs = observations["versions"]
            right, rhs, verified, rejected = right_branch(ordinary, server, author / "right", base, common, interface)
            fixture.git(repo, "init", "--quiet", "-b", "ancestor", "--object-format=sha1")
            outputs = {}
            for label, published, artifact in (("ancestor", base, common), ("left", left, lhs), ("right", right, rhs)):
                if label != "ancestor":
                    fixture.git(repo, "switch", "--quiet", "-c", label, "ancestor")
                    rmtree(repo / fixture.PAYLOAD)
                path = Path(published["package_path"])
                copytree(path, repo / fixture.PAYLOAD)
                alias = {"alias": "provider", **{key: artifact[key] for key in ("snapshot", "version", "selected", "edge")}}
                (repo / fixture.MAPPING).write_text(json.dumps(alias, indent=2, sort_keys=True) + "\n")
                generation = fixture.commit(repo, label) | {"ordinary_import": True}
                outputs[label] = {"generation": generation, "artifact": artifact, "files": fixture.inventory(path)}
            refusal = {"left": observations["incompatible_retarget"], "right": rejected}
            statuses = dict(zip(outputs, [*observations["verify_workspace_status"], verified], strict=True))
        finally:
            ordinary.mcp.stop_suite_daemon(author / "author")
            ordinary.mcp.stop_suite_daemon(author / "right")
    assert not author.exists()
    fixture.git(repo, "switch", "--quiet", "ancestor")
    return outputs, refusal, statuses, interface


def inspect_conflict(fixture, clone, histories):
    """Match all three mapping conflict stages to exact Git objects."""
    generations = {key: row["generation"] for key, row in histories.items()}
    tips = {key: generation["commit"] for key, generation in generations.items()}
    git = fixture.git_text
    mapping = {key: git(clone, "rev-parse", f"{commit}:{fixture.MAPPING}") for key, commit in tips.items()}
    assert all(git(clone, "rev-parse", f"{tips[side]}^") == tips["ancestor"] for side in ("left", "right"))
    assert git(clone, "merge-base", tips["left"], tips["right"]) == tips["ancestor"]
    refs = git(clone, "show-ref")
    files = fixture.inventory(clone / fixture.PAYLOAD)
    alias = fixture.fingerprint(clone / fixture.MAPPING)
    attempts = []
    for ours, theirs in (("left", "right"), ("right", "left"), ("left", "left")):
        result = subprocess.run(["git", "-C", clone, "merge-tree", "--write-tree", tips[ours], tips[theirs]],
                                capture_output=True, text=True, env=fixture.GIT_ENV, check=False)
        assert not result.stderr, result.stderr
        tree, *lines = result.stdout.splitlines()
        assert git(clone, "cat-file", "-t", tree) == "tree"
        stages = {}
        for line in lines:
            if "\t" in line:
                header, path = line.split("\t", 1)
                if path == fixture.MAPPING:
                    mode, oid, stage = header.split()
                    assert mode == "100644"
                    stages[stage] = oid
        if ours == theirs:
            assert result.returncode == 0 and tree == generations[ours]["tree"] and stages == {}
        else:
            assert result.returncode == 1
            assert any("CONFLICT" in line and fixture.MAPPING in line for line in lines)
            assert stages == {"1": mapping["ancestor"], "2": mapping[ours], "3": mapping[theirs]}
        attempts.append({"ours": ours, "theirs": theirs, "exit": result.returncode, "tree": tree,
                         "mapping_stages": stages, "stdout": result.stdout})
    assert git(clone, "show-ref") == refs and not git(clone, "status", "--porcelain=v1")
    assert fixture.inventory(clone / fixture.PAYLOAD) == files
    assert fixture.fingerprint(clone / fixture.MAPPING) == alias
    return {"mapping_blobs": mapping, "refs_preserved": True, "worktree_preserved": True, "attempts": attempts}


def run(checkout, server, scratch):
    """Validate historical pins, materialize the divergence, and reopen each exact state."""
    fixture, inputs, archive = load_inputs(checkout)
    ordinary, upstream = fixture.pinned_inputs(checkout, server)
    repo = scratch / "repo"
    repo.mkdir()
    try:
        histories, refusal, verified, interface = make_histories(ordinary, fixture, server, scratch, repo)
        observations = {}
        with TemporaryDirectory(prefix="clones-", dir=scratch) as directory:
            root = Path(directory)
            clone = root / "conflict"
            fixture.git(root, "clone", "--quiet", "--no-local", str(repo), str(clone))
            conflict = inspect_conflict(fixture, clone, histories)
            for label, expected in histories.items():
                clone = root / f"clone-{label}"
                fixture.git(root, "clone", "--quiet", "--no-local", str(repo), str(clone))
                generation = expected["generation"]
                catalog = root / ("catalog-" + label)
                try:
                    checked = fixture.verify_tree(clone, generation)
                    assert checked == expected["files"]
                    recovered = fixture.restore(ordinary, server, catalog, clone, generation, expected["artifact"], interface)
                finally:
                    ordinary.mcp.stop_suite_daemon(catalog)
                observations[label] = recovered
            joins = {}
            for alias_label, alias_observation in observations.items():
                alias = alias_observation["alias"]
                joins[alias_label] = [label for label, item in observations.items()
                                     if all(alias[key] == item["observed"][key]
                                            for key in ("snapshot", "version", "selected", "edge"))]
                assert joins[alias_label] == [alias_label]
    finally:
        ordinary.mcp.shutdown_suite_daemons()
    return {"baseline": BASE, "experiment": "DIVERGENT-ORDINARY-PACKAGE-01",
            "sources_sha256": inputs | upstream, "archive": archive, "server": fixture.fingerprint(server),
            "git": fixture.git_text(repo, "--version"), "python": sys.version.split()[0],
            "python_seed": os.environ.get("PYTHONHASHSEED"), "producer_removed": True,
            "histories": histories, "gate_status": verified, "incompatible_retargets": refusal,
            "conflict": conflict, "cold_imports": observations, "mapping_joins": joins}


def main():
    """Execute the preregistered ordinary Toolchain and Git replay."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--server", type=Path, required=True)
    parser.add_argument("--checkout", type=Path, default=Path.cwd())
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-divergent-package-") as directory:
        evidence = run(args.checkout.resolve(), args.server.resolve(), Path(directory))
    print(json.dumps(evidence, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
