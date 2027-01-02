"""Replay one local upstream migration and two controls over frozen Git inputs."""

import argparse
import json
import os
import platform
import subprocess
import sys
import tempfile
from pathlib import Path


HERE = Path(__file__).resolve().parent


def git(repo, env, *args, status=0):
    argv = ["git", "-C", str(repo), *args]
    result = subprocess.run(argv, env=env, capture_output=True, text=True, check=False)
    assert result.returncode == status, (argv, result.returncode, result.stderr)
    return result.stdout


def fixture_environment(fixture):
    metadata = fixture["commit_metadata"]
    return {
        "PATH": os.environ["PATH"],
        "LC_ALL": "C",
        "TZ": "UTC",
        "GIT_CONFIG_NOSYSTEM": "1",
        "GIT_CONFIG_GLOBAL": os.devnull,
        "GIT_ATTR_NOSYSTEM": "1",
        "GIT_TEMPLATE_DIR": "",
        "GIT_ALLOW_PROTOCOL": "file",
        "GIT_EDITOR": "true",
        "GIT_COMMITTER_NAME": metadata["name"],
        "GIT_COMMITTER_EMAIL": metadata["email"],
        "GIT_COMMITTER_DATE": metadata["timestamp"],
        "GIT_AUTHOR_NAME": metadata["name"],
        "GIT_AUTHOR_EMAIL": metadata["email"],
        "GIT_AUTHOR_DATE": metadata["timestamp"],
    }


def write_changes(repo, changes):
    for name, contents in changes.items():
        (repo / name).write_bytes(contents.encode("ascii"))


def commit(repo, env, entry):
    write_changes(repo, entry["changes"])
    git(repo, env, "add", "--", *entry["changes"])
    git(repo, env, "commit", "-qm", entry["message"])
    return git(repo, env, "rev-parse", "HEAD").strip()


def tree_at(repo, env, oid):
    entries = git(repo, env, "ls-tree", "-r", oid).splitlines()
    tree = {}
    for entry in entries:
        identity, name = entry.split("\t", 1)
        mode, kind, blob_oid = identity.split()
        assert (mode, kind) == ("100644", "blob"), entry
        tree[name] = git(repo, env, "cat-file", "blob", blob_oid)
    return tree


def history(repo, env, ref):
    observed = []
    for oid in git(repo, env, "rev-list", "--reverse", ref).splitlines():
        message = git(repo, env, "show", "-s", "--format=%B", oid).removesuffix("\n\n")
        parents = git(repo, env, "show", "-s", "--format=%P", oid).split()
        assert parents == ([observed[-1]["oid"]] if observed else []), (oid, parents)
        observed.append({
            "oid": oid,
            "parents": parents,
            "tree_oid": git(repo, env, "rev-parse", f"{oid}^{{tree}}").strip(),
            "message": message,
            "tree": tree_at(repo, env, oid),
        })
    return observed


def history_differences(observed, expected):
    differences = []
    if len(observed) != len(expected):
        differences.append({"expected_length": len(expected), "actual_length": len(observed)})
    for index, (actual, oracle) in enumerate(zip(observed, expected), 1):
        if actual["message"] != oracle["message"]:
            differences.append({"step": index, "message": actual["message"]})
        for path in sorted(actual["tree"].keys() | oracle["tree"].keys()):
            actual_blob = actual["tree"].get(path)
            expected_blob = oracle["tree"].get(path)
            if actual_blob != expected_blob:
                differences.append({
                    "step": index, "path": path, "actual": actual_blob, "expected": expected_blob,
                })
    return differences


def lost_edits(tree, intended_edits):
    lost = []
    for edit_id, intent in intended_edits.items():
        contents = tree.get(intent["path"])
        if "seconds" in intent:
            name, sep, value = (contents or "").strip().partition("=")
            units = {"window_minutes": 60, "window_seconds": 1}
            retained = (
                bool(sep)
                and name in units
                and value.isascii()
                and value.isdecimal()
                and int(value) * units[name] == intent["seconds"]
            )
        else:
            retained = contents == intent["text"]
        if not retained:
            lost.append(edit_id)
    return sorted(lost)


def create_sessions(scratch, env, fixture):
    upstream = scratch / "upstream.git"
    maintainer = scratch / "maintainer"
    author = scratch / "author"
    git(scratch, env, "init", "--bare", "--object-format=sha1", "-qb", "main", str(upstream))
    git(scratch, env, "init", "--object-format=sha1", "-qb", "main", str(maintainer))
    old_entry, handoff, duration, dirty = fixture["old_changes"]
    pins = fixture["upstream_pins"]

    assert commit(maintainer, env, old_entry) == pins["old-upstream"]
    git(maintainer, env, "push", "-q", str(upstream), "main")
    git(scratch, env, "clone", "--no-local", "-q", str(upstream), str(author))
    assert git(author, env, "rev-parse", "HEAD").strip() == pins["old-upstream"]
    git(author, env, "switch", "-qc", "session")
    commit(author, env, handoff)
    duration_oid = commit(author, env, duration)
    git(author, env, "branch", "original-commits", duration_oid)

    write_changes(author, dirty["changes"])
    status = git(author, env, "status", "--porcelain=v1").splitlines()
    unstaged = git(author, env, "diff", "--name-only").splitlines()
    assert status == [" M notes.txt"] and unstaged == ["notes.txt"]
    assert git(author, env, "diff", "--cached", "--name-only") == ""
    dirty_before_checkpoint = {
        "status": status,
        "files": {path: (author / path).read_text() for path in unstaged},
    }
    session_oid = commit(author, env, dirty)
    old_history = history(author, env, "session")
    assert not history_differences(old_history, fixture["expected_old_history"])
    assert lost_edits(old_history[-1]["tree"], fixture["intended_edits"]) == []

    assert commit(maintainer, env, fixture["upstream_update"]) == pins["target-upstream"]
    git(maintainer, env, "push", "-q", str(upstream), "main")
    return upstream, author, duration_oid, session_oid, old_history, dirty_before_checkpoint


def inspect_conflict(repo, env, expected_stage_bytes, duration_oid):
    replayed_commit = git(repo, env, "rev-parse", "REBASE_HEAD").strip()
    assert replayed_commit == duration_oid
    stages = []
    for line in git(repo, env, "ls-files", "-u").splitlines():
        identity, path = line.split("\t", 1)
        mode, oid, index_stage = identity.split()
        assert mode == "100644" and path == "routing.conf"
        stages.append({
            "stage": int(index_stage),
            "path": path,
            "blob_oid": oid,
            "bytes": git(repo, env, "cat-file", "blob", oid),
        })
    assert [(stage["stage"], stage["bytes"]) for stage in stages] == expected_stage_bytes
    return {
        "replayed_original_commit": replayed_commit,
        "unmerged_paths": sorted({stage["path"] for stage in stages}),
        "stages": stages,
    }


def replay(scratch, env, fixture, sessions, case):
    upstream, author, duration_oid, session_oid, old_history, _ = sessions
    pins = fixture["upstream_pins"]
    repo = scratch / case
    git(scratch, env, "clone", "--no-local", "-qb", "session", str(author), str(repo))
    git(repo, env, "switch", "-qc", "guarded-migration")
    git(repo, env, "fetch", "-q", str(upstream), "main:refs/remotes/upstream/main")
    target = git(repo, env, "rev-parse", "refs/remotes/upstream/main").strip()
    assert target == pins["target-upstream"]
    assert git(repo, env, "rev-parse", "HEAD").strip() == session_oid
    assert git(repo, env, "merge-base", "HEAD", target).strip() == pins["old-upstream"]

    git(repo, env, "rebase", "--merge", "--onto", target,
        pins["old-upstream"], "guarded-migration", status=1)
    old_start = fixture["expected_old_history"][0]["tree"]["routing.conf"]
    target_start = fixture["expected_migrated_history"][1]["tree"]["routing.conf"]
    session_change = fixture["expected_old_history"][2]["tree"]["routing.conf"]
    expected_stages = [(1, old_start), (2, target_start), (3, session_change)]
    conflict = inspect_conflict(repo, env, expected_stages, duration_oid)
    actions = ["inspect-index"]
    assert git(repo, env, "rev-parse", "guarded-migration").strip() == session_oid

    if case == "abort":
        git(repo, env, "rebase", "--abort")
        actions.append("abort")
    else:
        key = "resolution_bytes" if case == "resolve" else "wrong_resolution_bytes"
        write_changes(repo, {"routing.conf": fixture[key]})
        actions.append("write-resolution")
        git(repo, env, "add", "--", "routing.conf")
        actions.append("stage-path")
        git(repo, env, "rebase", "--continue")
        actions.append("continue")

    assert git(repo, env, "status", "--porcelain=v1") == ""
    assert history(repo, env, "session") == old_history
    assert history(author, env, "session") == old_history
    assert git(author, env, "rev-parse", "original-commits").strip() == duration_oid
    assert git(upstream, env, "for-each-ref", "--format=%(refname) %(objectname)").splitlines() == [
        f"refs/heads/main {target}",
    ]
    candidate = history(repo, env, "guarded-migration")
    differences = history_differences(candidate, fixture["expected_migrated_history"])
    lost = lost_edits(candidate[-1]["tree"], fixture["intended_edits"])
    completed = not differences and candidate[1]["oid"] == target

    clone_verified = False
    if case == "resolve":
        assert completed and not lost
        verifier = scratch / "verification-clone"
        git(scratch, env, "clone", "--no-local", "-qb", "guarded-migration", str(repo), str(verifier))
        assert history(verifier, env, "HEAD") == candidate
        assert git(verifier, env, "status", "--porcelain=v1") == ""
        assert {path: (verifier / path).read_text() for path in candidate[-1]["tree"]} == candidate[-1]["tree"]
        clone_verified = True
    elif case == "wrong-resolution":
        assert not completed and lost == ["thirty-minute-window"]
        actual_messages = [entry["message"] for entry in candidate]
        expected_messages = [entry["message"] for entry in fixture["expected_migrated_history"]]
        assert actual_messages == expected_messages[:3] + expected_messages[4:]
        assert candidate[-1]["tree"]["routing.conf"] == target_start
    else:
        assert not completed and candidate == old_history and not lost
        assert git(repo, env, "rev-parse", "HEAD").strip() == session_oid

    return {
        "case": case,
        "history_matches_declared_migration": completed,
        "observed_history": candidate,
        "verified_in_fresh_clone": clone_verified,
        "history_differences": differences,
        "conflict": conflict,
        "conflict_count": len(conflict["unmerged_paths"]),
        "lost_edit_ids": lost,
        "lost_edit_count": len(lost),
        "recovery_actions": actions,
        "recovery_step_count": len(actions),
        "preserved_original_checkpoint": session_oid,
        "observed_upstream_main": target,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    assert sys.flags.optimize == 0, "This experiment requires enabled assertions."
    fixture = json.loads((HERE / "fixture.json").read_text())
    env = fixture_environment(fixture)
    with tempfile.TemporaryDirectory(prefix="llmlang-pin-migration-") as temp:
        scratch = Path(temp)
        sessions = create_sessions(scratch, env, fixture)
        results = [replay(scratch, env, fixture, sessions, case)
                   for case in ("resolve", "wrong-resolution", "abort")]
        payload = {
            "baseline": "24ba4ca6322aafd5c279ce49121eb0be12edcd33",
            "git": git(scratch, env, "--version").strip(),
            "python": platform.python_version(),
            "host": f"{platform.system()} {platform.machine()}",
            "pins": fixture["upstream_pins"],
            "original_session": sessions[4],
            "dirty_session_before_checkpoint": sessions[5],
            "intended_edit_count": len(fixture["intended_edits"]),
            "cases": results,
        }
    rendered = json.dumps(payload, sort_keys=True, indent=2) + "\n"
    if args.output:
        args.output.write_text(rendered)
    else:
        sys.stdout.write(rendered)


if __name__ == "__main__":
    main()
