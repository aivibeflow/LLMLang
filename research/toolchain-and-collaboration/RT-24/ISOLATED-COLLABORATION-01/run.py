"""Exercise local author, reviewer and publisher clients against an exact Git head."""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
REF = "refs/heads/main"
ACTORS = ("author_a", "author_b", "reviewer", "publisher")
STAMP = "2026-11-25T00:00:00Z"


def git(where, *args, actor="fixture", check=True):
    """Run an isolated, pinned-identity Git command."""
    env = {
        **os.environ, "GIT_CONFIG_NOSYSTEM": "1", "GIT_CONFIG_GLOBAL": "/dev/null",
        "GIT_AUTHOR_NAME": actor, "GIT_AUTHOR_EMAIL": f"{actor}@example.invalid",
        "GIT_COMMITTER_NAME": actor, "GIT_COMMITTER_EMAIL": f"{actor}@example.invalid",
        "GIT_AUTHOR_DATE": STAMP, "GIT_COMMITTER_DATE": STAMP, "LC_ALL": "C",
    }
    result = subprocess.run(["git", *args], cwd=where, env=env, text=True,
                            capture_output=True, timeout=30, check=check)
    return result.stdout.strip() if check else result


def commit(work, actor, label, changes):
    """Author one independent edit to declared paths."""
    for path, text in changes.items():
        work.joinpath(path).write_text(text, encoding="utf-8")
    git(work, "add", "--", *changes)
    git(work, "commit", "-m", label, actor=actor)
    return git(work, "rev-parse", "HEAD")


def start(root):
    """Create a bare upstream and separate cloned client stores."""
    upstream = root / "upstream.git"
    seed = root / "seed"
    git(root, "init", "--bare", "--initial-branch=main", upstream)
    git(root, "init", "--initial-branch=main", seed)
    base = commit(seed, "fixture", "base", {"a": "0\n", "b": "0\n", "capacity": "4\n", "notes": "base\n"})
    git(seed, "push", upstream, f"{base}:{REF}")
    for actor in ACTORS:
        git(root, "clone", "--no-local", upstream, root / actor)
    return upstream, base


def review(root, parent, proposal):
    """Review exactly one Git merge candidate and its whole capacity relation."""
    reviewer = root / "reviewer"
    head = git(reviewer, "rev-parse", "FETCH_HEAD")
    assert head == proposal
    result = git(reviewer, "merge-tree", "--write-tree", parent, proposal, check=False)
    if result.returncode:
        assert result.returncode == 1 and "CONFLICT" in result.stdout, result
        return {"status": "text-conflict", "base": parent, "proposal": proposal}
    tree = result.stdout.strip()
    current = {key: int(git(reviewer, "show", f"{tree}:{key}")) for key in ("a", "b", "capacity")}
    changed = sorted(git(reviewer, "diff", "--name-only", parent, tree).splitlines())
    valid = current["a"] + current["b"] <= current["capacity"]
    return {"status": "approved" if valid else "capacity-rejected", "base": parent,
            "proposal": proposal, "tree": tree, "values": current, "changed": changed,
            "reviewer": "reviewer"}


def propose(root, upstream, parent, author, proposal):
    """Transfer an exact proposal object and fetch both subjects into the reviewer."""
    git(root / author, "push", upstream, f"{proposal}:refs/heads/proposal/{author}")
    reviewer = root / "reviewer"
    git(reviewer, "fetch", upstream, REF)
    assert git(reviewer, "rev-parse", "FETCH_HEAD") == parent
    git(reviewer, "fetch", upstream, f"refs/heads/proposal/{author}")
    return review(root, parent, proposal)


def durable_intent(path, record):
    """Persist the observed intent before attempting a native ref update."""
    with path.open("x", encoding="utf-8") as stream:
        stream.write(json.dumps(record, sort_keys=True) + "\n")
        stream.flush()
        os.fsync(stream.fileno())


def publisher(root, case, interrupt=False):
    """Publish an approved tree through a publisher clone or recover an exact receipt."""
    path = root / f"intent-{case}.json"
    intent = json.loads(path.read_text())
    upstream = root / "upstream.git"
    where = root / "publisher"
    parent, target = intent["base"], intent["target"]
    current = git(upstream, "rev-parse", REF)
    if current == target:
        return {"status": "recovered-exact", "head": current}
    if current != parent:
        return {"status": "stale-review", "head": current}
    git(where, "push", upstream, f"{target}:{REF}", actor="publisher")
    if interrupt:
        sys.exit(86)
    return {"status": "published", "head": git(upstream, "rev-parse", REF)}


def plan_publish(root, decision, case):
    """Materialize an exact approved tree; refused proposals create no intent."""
    assert decision["status"] == "approved" and decision["reviewer"] == "reviewer", decision
    where = root / "publisher"
    git(where, "fetch", root / "reviewer", decision["tree"])
    target = git(where, "commit-tree", decision["tree"], "-p", decision["base"],
                 "-m", f"publish {case}", actor="publisher")
    assert git(where, "rev-parse", target + "^{tree}") == decision["tree"]
    durable_intent(root / f"intent-{case}.json", decision | {"target": target})
    return target


def publish_checked(root, upstream, received, label, interrupt=False):
    """Publish and capture the intended receipts through separate publisher processes."""
    before = git(upstream, "rev-parse", REF)
    if received["status"] != "approved":
        return {"status": "no-approval", "head": before}
    target = plan_publish(root, received, label)
    invoke = [sys.executable, "-B", str(Path(__file__).resolve()), "--publish", str(root), label]
    if interrupt:
        first = subprocess.run([*invoke, "--interrupt"], capture_output=True, timeout=30, check=False)
        assert first.returncode == 86 and not first.stdout, first
        assert git(upstream, "rev-parse", REF) == target
    reply = subprocess.check_output(invoke, text=True, timeout=30)
    return json.loads(reply)


def scenario(root, name):
    """Exercise concurrent clean edits, text conflicts and semantically invalid merges."""
    root.mkdir()
    upstream, base = start(root)
    left, right = root / "author_a", root / "author_b"
    change_a = {"a": "2\n" if name == "compatible" else "3\n"}
    change_b = ({"a": "2\n"} if name == "text_conflict" else
                {"b": "2\n" if name == "compatible" else "3\n"})
    a = commit(left, "author_a", "change a", change_a)
    b = commit(right, "author_b", "change b", change_b)
    prior_approval = propose(root, upstream, base, "author_b", b)
    prior_target = plan_publish(root, prior_approval, "previous-review")
    first_review = propose(root, upstream, base, "author_a", a)
    first = publish_checked(root, upstream, first_review, "first", interrupt=True)
    assert first["status"] == "recovered-exact"
    old_reply = json.loads(subprocess.check_output(
        [sys.executable, "-B", str(Path(__file__).resolve()), "--publish", str(root), "previous-review"],
        text=True, timeout=30,
    ))
    assert old_reply == {"status": "stale-review", "head": first["head"]}
    second_review = propose(root, upstream, first["head"], "author_b", b)
    expected = {"compatible": "approved", "capacity_conflict": "capacity-rejected",
                "text_conflict": "text-conflict"}[name]
    assert second_review["status"] == expected, second_review
    second = publish_checked(root, upstream, second_review, "second")
    recovery_steps = 0
    revised = None
    if expected != "approved":
        assert second == {"status": "no-approval", "head": first["head"]}
        # Leave both original author commits in their clones and retain B upstream.
        git(right, "branch", "original-proposal", b)
        git(right, "fetch", upstream, REF)
        git(right, "checkout", "-b", "recovery", "FETCH_HEAD")
        fixed = {"a": "2\n"} if name == "text_conflict" else {"b": "1\n"}
        b2 = commit(right, "author_b", "explicit amendment after review", fixed)
        # The amended proposal is delivered under a fresh reference.
        git(right, "push", upstream, f"{b2}:refs/heads/recovery/author_b")
        reviewer = root / "reviewer"
        git(reviewer, "fetch", upstream, "refs/heads/recovery/author_b")
        revised = review(root, first["head"], b2)
        assert revised["status"] == "approved"
        second = publish_checked(root, upstream, revised, "recovery")
        assert git(right, "rev-parse", "original-proposal") == b
        assert git(upstream, "rev-parse", "refs/heads/proposal/author_b") == b
        recovery_steps = 4
    assert second["status"] == "published"
    mirror = root / "reopened"
    git(root, "clone", "--no-local", upstream, mirror)
    reference = {"compatible": (2, 2), "capacity_conflict": (3, 1), "text_conflict": (2, 0)}[name]
    actual = tuple(int(mirror.joinpath(path).read_text()) for path in ("a", "b"))
    assert actual == reference and git(mirror, "rev-parse", "HEAD") == second["head"]
    runtime = git(upstream, "rev-list", "--count", REF)
    assert runtime == "3", runtime
    return {"baseline": base, "author_heads": [a, b], "first_review": first_review, "first": first,
            "prior_review": {"target": prior_target, "decision": prior_approval, "attempt": old_reply},
            "second_review": second_review, "amended_review": revised, "final": second,
            "fresh_clone_values": actual, "upstream_commit_count_including_baseline": int(runtime),
            "recovery_steps": recovery_steps, "original_author_proposals_retained": True}


def main():
    """Run scenarios or serve a fixture-only exact publication request."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--publish", nargs=2, metavar=("ROOT", "CASE"))
    parser.add_argument("--interrupt", action="store_true")
    args = parser.parse_args()
    if args.publish:
        print(json.dumps(publisher(Path(args.publish[0]), args.publish[1], args.interrupt)))
        return
    with TemporaryDirectory(prefix="llmlang-isolated-collaboration-") as scratch:
        root = Path(scratch)
        rows = {name: scenario(root / name, name) for name in ("compatible", "capacity_conflict", "text_conflict")}
    print(json.dumps({"python": platform.python_version(), "git": git(HERE, "version"),
                      "source_sha256": sha256(Path(__file__).read_bytes()).hexdigest(), "cases": rows}, indent=2))


if __name__ == "__main__":
    main()
