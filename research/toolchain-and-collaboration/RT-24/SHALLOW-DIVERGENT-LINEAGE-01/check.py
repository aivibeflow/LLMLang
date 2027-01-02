"""Distinguish unavailable Git ancestry from visible ordinary divergent packages."""

import argparse
from contextlib import ExitStack
from hashlib import sha256
import importlib.util
import json
from pathlib import Path
import secrets
import subprocess
from tempfile import TemporaryDirectory

BASE = "8b162e7541b5c85ab3c05909d80cb536e8c660c5"
RT24 = Path("research/toolchain-and-collaboration/RT-24")
PREPARE = RT24 / "ORDINARY-STRUCTURAL-PREPARE-01"
DIVERGENCE = RT24 / "DIVERGENT-ORDINARY-PACKAGE-01"


def load(checkout):
    """Pin exact prior producer, ordinary Toolchain route and candidate evidence."""
    paths = [PREPARE / name for name in ("check.py", "protocol.json", "summary.json")]
    paths.extend(DIVERGENCE / name for name in ("check.py", "replay-37.json", "replay-91.json"))
    pins = {}
    for path in paths:
        raw = subprocess.check_output(["git", "-C", checkout, "show", f"{BASE}:{path}"])
        assert raw == (checkout / path).read_bytes()
        pins[str(path)] = sha256(raw).hexdigest()
    spec = importlib.util.spec_from_file_location("prepare", checkout / PREPARE / "check.py")
    parent = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(parent)
    return parent, pins


def command(fixture, repo, *args):
    """Capture ordinary Git lookup and conflict outcomes without publication."""
    return subprocess.run(["git", "-C", repo, *args], capture_output=True,
                          text=True, timeout=25, env=fixture.GIT_ENV)


def observe(fixture, parent, ordinary, clients, clone, histories, interface):
    """Read both tips through distinct ordinary warm catalog scopes."""
    rows = {}
    for ours, theirs in (("left", "right"), ("right", "left")):
        fixture.git(clone, "checkout", "--detach", "-q", histories[ours]["generation"]["commit"])
        selected = parent.divergence_import(fixture, ordinary, clients[ours], clone, histories[ours], interface)
        fixture.git(clone, "checkout", "--detach", "-q", histories[theirs]["generation"]["commit"])
        rejected = parent.divergence_import(fixture, ordinary, clients[ours], clone, histories[theirs],
                                             interface, accept=False)
        rows[ours] = {"selected": selected, "other": rejected}
    fixture.git(clone, "checkout", "--detach", "-q", histories["left"]["generation"]["commit"])
    return rows


def run(args, root):
    parent, pins = load(args.checkout)
    pins |= parent.pin(args.checkout)
    divergent = parent.module(args.checkout / DIVERGENCE / "check.py", "fork_source")
    structural = parent.module(args.checkout / parent.STRUCTURE / "check.py", "ordinary_source")
    persistence = parent.module(args.checkout / parent.PERSISTENCE, "sqlite_fixture")
    fixture, ordinary, inherited, _ = structural.pinned_inputs(args.checkout, args.server,
                                                              args.checkout / parent.CANDIDATE / "evidence.json")
    pins |= inherited
    source = root / "source"
    source.mkdir()
    histories, refusals, verified, interface = divergent.make_histories(ordinary, fixture, args.server, root, source)
    recorded = json.loads((args.checkout / DIVERGENCE / "replay-37.json").read_bytes())
    assert refusals == recorded["incompatible_retargets"] and verified == recorded["gate_status"]
    for label, row in histories.items():
        keys = ("version", "selected", "selected_body", "caller_body", "edge")
        assert {key: row["artifact"][key] for key in keys} == {
            key: recorded["histories"][label]["artifact"][key] for key in keys}
    tips = {key: row["generation"]["commit"] for key, row in histories.items()}
    clone = root / "shallow"
    fixture.git(root, "clone", "--quiet", "--depth=1", "--branch", "left", source.as_uri(), str(clone))
    fixture.git(clone, "fetch", "--quiet", "--depth=1", "origin", "right:refs/remotes/origin/right")
    assert fixture.git_text(clone, "rev-parse", "--is-shallow-repository") == "true"
    assert fixture.git_text(clone, "rev-parse", "origin/left") == tips["left"]
    assert fixture.git_text(clone, "rev-parse", "origin/right") == tips["right"]
    assert command(fixture, clone, "cat-file", "-e", tips["ancestor"]).returncode != 0

    failed = []
    for left, right in (("left", "right"), ("right", "left")):
        base = command(fixture, clone, "merge-base", tips[left], tips[right])
        assert (base.returncode, base.stdout, base.stderr) == (1, "", "")
        merge = command(fixture, clone, "merge-tree", "--write-tree", tips[left], tips[right])
        assert merge.returncode != 0 and not merge.stdout and "unrelated histories" in merge.stderr, merge
        failed.append({"order": [left, right], "merge_base_exit": base.returncode,
                       "merge_tree_exit": merge.returncode, "diagnostic": merge.stderr.strip()})

    with ExitStack() as daemons:
        clients = {}
        for name in ("left", "right"):
            token = secrets.token_urlsafe(32)
            _, address = daemons.enter_context(persistence.daemon(args.server, root / (name + "-state"), "sqlite", token))
            clients[name] = daemons.enter_context(persistence.client("independent", address, token))
        shallow = observe(fixture, parent, ordinary, clients, clone, histories, interface)
        refs = fixture.git_text(clone, "show-ref")
        index = fixture.git_text(clone, "write-tree")
        head = fixture.git_text(clone, "rev-parse", "HEAD")
        files = fixture.verify_tree(clone, histories["left"]["generation"])
        fixture.git(clone, "fetch", "--quiet", "--unshallow", "origin",
                    "left:refs/remotes/origin/left", "right:refs/remotes/origin/right")
        assert fixture.git_text(clone, "rev-parse", "--is-shallow-repository") == "false"
        assert fixture.git_text(clone, "show-ref") == refs
        assert fixture.git_text(clone, "write-tree") == index
        assert fixture.git_text(clone, "rev-parse", "HEAD") == head
        assert fixture.verify_tree(clone, histories["left"]["generation"]) == files
        assert fixture.git_text(clone, "cat-file", "-t", tips["ancestor"]) == "commit"
        conflict = divergent.inspect_conflict(fixture, clone, histories)
        assert observe(fixture, parent, ordinary, clients, clone, histories, interface) == shallow

    return {"baseline": BASE, "pins": pins, "server": fixture.fingerprint(args.server), "tips": tips,
            "shallow_attempts": failed, "same_spg_after_hydration": shallow,
            "same_refs_index_worktree": True, "ancestor_absent_then_available": True,
            "hydrated_exact_conflict": conflict, "original_caller_refusals": refusals}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, default=Path.cwd())
    parser.add_argument("--server", type=Path, required=True)
    args = parser.parse_args()
    args.checkout, args.server = args.checkout.resolve(), args.server.resolve()
    with TemporaryDirectory(prefix="rt24-shallow-divergence-") as directory:
        result = run(args, Path(directory))
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
