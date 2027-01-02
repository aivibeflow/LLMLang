"""Rebuild three maintained SPG archive profiles across local replica failures."""

from contextlib import closing
from dataclasses import asdict, dataclass
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import runpy
import shutil
import sqlite3
import subprocess
import sys
from tempfile import TemporaryDirectory


HERE = Path(__file__).resolve().parent
RESEARCH = HERE.parents[2]
GRANULARITY = RESEARCH / "semantic-representation/RT-05/SPG-GRANULARITY-01"
REPLICA = RESEARCH / "packages-and-ecosystem/RT-12/GRAPH-REPLICA-RECOVERY-01/run.py"
sys.path.insert(0, str(GRANULARITY))
from archive import Archive, PROFILES, encode_graph, restore
from verify import fixture as compile_fixture
from src.persistence import dumps_graph, loads_graph
from src.semantic_graph import RelationStore
from src.spg_representation import Graph, compile_program, observe

FIXTURE = json.loads((HERE / "fixture.json").read_text())
RT12 = runpy.run_path(str(REPLICA))
Revision = RT12["Revision"]
database = RT12["database"]
get_selected = RT12["selected"]
select = RT12["select"]
stage = RT12["stage"]

PARTIAL_WRITE_EXIT = 71
UNCOMMITTED_SELECTION_EXIT = 72


class Refusal(ValueError):
    """An exact required source, object, or reference is invalid or missing."""


@dataclass(frozen=True)
class Projection:
    commit: str
    raw_graph: bytes
    archive: Archive
    revision: object


def git_environment():
    env = {
        "PATH": os.environ["PATH"],
        "LC_ALL": "C",
        "TZ": "UTC",
        "GIT_CONFIG_GLOBAL": os.devnull,
        "GIT_CONFIG_NOSYSTEM": "1",
        "GIT_ATTR_NOSYSTEM": "1",
        "GIT_ALLOW_PROTOCOL": "file",
        "GIT_TEMPLATE_DIR": "",
    }
    for role in ("AUTHOR", "COMMITTER"):
        for field, value in FIXTURE["git_metadata"].items():
            env[f"GIT_{role}_{field.upper()}"] = value
    return env


def git(repo, *args, status=0):
    argv = ["git", "-C", str(repo), *args]
    result = subprocess.run(argv, env=git_environment(), capture_output=True, check=False)
    assert result.returncode == status, (argv, result.returncode, result.stderr)
    return result


def oid(repo, ref):
    return git(repo, "rev-parse", "--verify", ref).stdout.decode("ascii").strip()


def setup_git(scratch):
    upstream, source, replica = (scratch / name for name in ("upstream.git", "author", "replica"))
    git(scratch, "init", "--bare", "-qb", "main", "--object-format=sha1", str(upstream))
    git(scratch, "init", "-qb", "main", "--object-format=sha1", str(source))

    for label in ("baseline", "rebind"):
        graph = compile_program(compile_fixture(FIXTURE["entries"], label))
        wire = dumps_graph(graph.store, RelationStore(), [graph.snapshot])
        pin = FIXTURE["graph_pins"][label]
        assert sha256(wire).hexdigest() == pin["graph_sha256"]
        (source / "graph.json").write_bytes(wire)
        git(source, "add", "graph.json")
        git(source, "commit", "-qm", label)
        assert oid(source, "HEAD") == pin["commit"]
        assert oid(source, "HEAD:graph.json") == pin["git_blob"]
        if label == "baseline":
            git(source, "push", "-q", upstream.as_uri(), "main")
            git(scratch, "clone", "--no-local", "-q", upstream.as_uri(), str(replica))
    assert oid(source, "HEAD^") == FIXTURE["graph_pins"]["baseline"]["commit"]
    git(source, "push", "-q", upstream.as_uri(), "main")
    return upstream, replica


def source_projection(repo, label, profile, previous=None):
    pin = FIXTURE["graph_pins"][label]
    commit = pin["commit"]
    wire = git(repo, "show", f"{commit}:graph.json").stdout
    assert oid(repo, f"{commit}:graph.json") == pin["git_blob"]
    assert git(repo, "ls-tree", "-r", "--name-only", commit).stdout == b"graph.json\n"
    assert sha256(wire).hexdigest() == pin["graph_sha256"]
    store, _, snapshots = loads_graph(wire)
    graph, = snapshots
    archive = encode_graph(Graph(store, graph), profile)
    assert archive.root == pin["archive_roots"][profile]
    inventory = RT12["digest"](RT12["encode"](sorted(archive.blobs)))
    revision = Revision(1 if previous is None else 2,
                        None if previous is None else previous.revision.identity(),
                        archive.root, inventory)
    return Projection(commit, wire, archive, revision)


def selected(directory):
    with closing(database(directory / "selected.sqlite")) as db:
        return get_selected(db)


def read_archive(directory, profile, projection):
    blobs = {}
    for address in projection.archive.blobs:
        try:
            blobs[address] = (directory / "cas" / address).read_bytes()
        except FileNotFoundError as error:
            raise Refusal("missing-archive-object") from error
    inventory = RT12["digest"](RT12["encode"](sorted(blobs)))
    if inventory != projection.revision.inventory:
        raise Refusal("archive-inventory-mismatch")
    try:
        graph, exact = restore(Archive(projection.archive.root, blobs), profile)
    except ValueError as error:
        raise Refusal("invalid-archive-object") from error
    if exact != projection.raw_graph:
        raise Refusal("source-bytes-mismatch")
    return graph


def publish(directory, profile, target, old, *, point=None):
    directory.mkdir(exist_ok=True)
    cas = directory / "cas"
    cas.mkdir(exist_ok=True)
    with closing(database(directory / "selected.sqlite")) as db:
        db.execute("BEGIN IMMEDIATE")
        current = get_selected(db)
        if current not in (None, target.revision, old.revision):
            raise Refusal("different-selected-revision")
        if point == "partial":
            raw = target.archive.blobs[target.archive.root]
            with (cas / ".partial-root").open("wb") as partial:
                partial.write(raw[:len(raw) // 2])
                partial.flush()
                os.fsync(partial.fileno())
                os._exit(PARTIAL_WRITE_EXIT)
        for raw in target.archive.blobs.values():
            stage(cas, raw)
        read_archive(directory, profile, target)
        select(db, target.revision)
        if point == "selection":
            os._exit(UNCOMMITTED_SELECTION_EXIT)
        db.commit()
    return "already-selected" if current == target.revision else "published"


def published_graph(directory, profile, projection):
    if selected(directory) != projection.revision:
        raise Refusal("different-selected-revision")
    return read_archive(directory, profile, projection)


def call_observations(graph, label):
    mapping = graph.snapshot.mapping
    providers = {name: mapping[f"implementation:{name}"] for name in ("left", "right")}
    operation = mapping["operation:provider"]
    provider_binding = graph.store.get(mapping["binding:provider"])
    binding = {edge.relation: edge.target_hash for edge in provider_binding.dependencies}
    assert binding == {
        "operation": operation, "implementation": providers[FIXTURE["expected_calls"][label][2]],
    }
    rows = []
    for index, provider in enumerate(FIXTURE["expected_calls"][label]):
        slot = f"entry_{index}"
        implementation = graph.store.get(mapping[f"implementation:{slot}"])
        references = implementation.payload[3:]
        assert references == ([{"exact_call": providers[provider]}]
                              if index < 2 else [{"external": operation}])
        returns = []
        for value in FIXTURE["inputs"]:
            answer, trace = observe(graph, slot, (value,))
            assert answer == value + FIXTURE["expected_offsets"][provider]
            assert list(trace) == FIXTURE["expected_events"]
            returns.append({"input": value, "return": answer, "events": list(trace)})
        rows.append({
            "entry": slot,
            "implementation": mapping[f"implementation:{slot}"],
            "references": references,
            "resolved_provider": providers[provider],
            "observations": returns,
        })
    return {
        "spg_root": graph.snapshot.root_hash,
        "graph_objects": sorted(graph.store.hashes()),
        "slots": mapping,
        "binding_dependencies": binding,
        "entries": rows,
    }


def strict_requested_ref(repo, label):
    commit = oid(repo, "refs/remotes/origin/main")
    if commit != FIXTURE["graph_pins"][label]["commit"]:
        raise Refusal("observed-ref-differs-from-requested-pin")
    return commit


def refused(action, expected):
    try:
        action()
    except Refusal as error:
        assert str(error) == expected, (error, expected)
        return str(error)
    raise AssertionError(f"Expected refusal {expected}")


def transport_experiment(scratch, upstream, repo, profile, old):
    directory = scratch / "partition-store"
    assert publish(directory, profile, old, old) == "published"
    old_id = old.commit
    target_id = FIXTURE["graph_pins"]["rebind"]["commit"]
    hidden = upstream.with_name("unavailable.git")
    refspec = "+refs/heads/main:refs/remotes/origin/main"
    upstream.rename(hidden)
    try:
        failure = git(repo, "fetch", "-q", "origin", refspec, status=128)
        assert b"does not appear to be a git repository" in failure.stderr
        assert oid(repo, "refs/remotes/origin/main") == old_id
        assert selected(directory) == old.revision
        git(repo, "cat-file", "-e", f"{target_id}^{{commit}}", status=128)
        outage = {
            "fetch_status": failure.returncode,
            "retained_tracking_ref": old_id,
            "target_commit_absent": True,
            "retained_selection": old.revision.identity(),
        }
    finally:
        hidden.rename(upstream)

    git(upstream, "update-ref", "refs/heads/main", old_id, target_id)
    git(repo, "fetch", "-q", "origin", refspec)
    stale = {
        "fetch_status": 0,
        "observed_tracking_ref": oid(repo, "refs/remotes/origin/main"),
        "selection_refusal": refused(lambda: strict_requested_ref(repo, "rebind"),
                                     "observed-ref-differs-from-requested-pin"),
    }
    assert selected(directory) == old.revision
    stale["retained_selection"] = old.revision.identity()
    git(upstream, "update-ref", "refs/heads/main", target_id, old_id)
    git(repo, "fetch", "-q", "origin", refspec)
    assert strict_requested_ref(repo, "rebind") == target_id
    target = source_projection(repo, "rebind", profile, old)
    assert publish(directory, profile, target, old) == "published"
    call_observations(published_graph(directory, profile, target), "rebind")

    shutil.rmtree(directory)
    upstream.rename(hidden)
    try:
        assert oid(repo, "refs/remotes/origin/main") == target_id
        assert not directory.exists()
        git(repo, "fetch", "-q", "origin", refspec, status=128)
        command = [sys.executable, "-B", str(HERE / "run.py"), "--cold",
                   profile, str(repo), str(directory)]
        fresh = subprocess.run(command, capture_output=True, check=True, text=True)
        cold_observed = json.loads(fresh.stdout)
        assert cold_observed["selection"] == target.revision.identity()
        assert cold_observed["graph"] == call_observations(
            published_graph(directory, profile, target), "rebind",
        )
        assert set(path.name for path in (directory / "cas").iterdir()) == set(target.archive.blobs)
    finally:
        hidden.rename(upstream)

    return target, {
        "transport_failure": outage,
        "available_but_stale": stale,
        "catch_up_tracking_ref": target_id,
        "catch_up_selection": target.revision.identity(),
        "offline_cold_rebuild_selection": cold_observed["selection"],
        "offline_cold_rebuild_fresh_process": True,
        "offline_cold_rebuild_exact_inventory": True,
    }


def worker(profile, repo, directory, point):
    old = source_projection(repo, "baseline", profile)
    target = source_projection(repo, "rebind", profile, old)
    publish(directory, profile, target, old, point=point)
    raise AssertionError("The worker should have exited")


def interruption(scratch, repo, profile, old, target, point, exit_code):
    directory = scratch / point
    assert publish(directory, profile, old, old) == "published"
    argv = [sys.executable, "-B", str(HERE / "run.py"), "--worker",
            profile, str(repo), str(directory), point]
    proc = subprocess.run(argv, check=False, capture_output=True)
    assert proc.returncode == exit_code, (point, proc.returncode, proc.stderr)
    history = published_graph(directory, profile, old)
    call_observations(history, "baseline")
    cas = directory / "cas"
    staged = set(path.name for path in cas.iterdir() if not path.name.startswith("."))
    pending_bytes = 0
    if point == "partial":
        staged_file = cas / ".partial-root"
        raw = target.archive.blobs[target.archive.root]
        assert staged_file.read_bytes() == raw[:len(raw) // 2]
        pending_bytes = staged_file.stat().st_size
        assert staged == set(old.archive.blobs)
    else:
        assert staged == set(old.archive.blobs) | set(target.archive.blobs)
    retry = publish(directory, profile, target, old)
    call_observations(published_graph(directory, profile, target), "rebind")
    repeated = publish(directory, profile, target, old)
    assert retry == "published" and repeated == "already-selected"
    return {
        "child_exit_status": proc.returncode,
        "verified_old_selection": old.revision.identity(),
        "private_partial_bytes": pending_bytes,
        "addressed_object_files_before_retry": len(staged),
        "recovered_selection": target.revision.identity(),
        "retry": retry,
        "repeated": repeated,
    }


def damaged_objects(scratch, profile, old, target):
    directory = scratch / "damaged"
    assert publish(directory, profile, target, old) == "published"
    # Use a real inner expression or value in split layouts, and the only blob in snapshot.
    manifest = json.loads(target.archive.blobs[target.archive.root])
    address = target.archive.root
    if profile != "snapshot":
        address = manifest["value_rows"][0]
    if profile == "expression":
        definitions = [json.loads(target.archive.blobs[row]) for row in manifest["value_rows"]]
        definition = next(item for item in definitions if item["kind"] == "rt05-definition-v1")
        address = definition["payload"][2]["expression_root"]
    path = directory / "cas" / address
    path.unlink()
    missing = refused(lambda: published_graph(directory, profile, target), "missing-archive-object")
    path.write_bytes(b"{}")
    corrupt = refused(lambda: published_graph(directory, profile, target), "invalid-archive-object")
    assert selected(directory) == target.revision
    assert publish(directory, profile, target, old) == "already-selected"
    call_observations(published_graph(directory, profile, target), "rebind")
    return {
        "object": address,
        "missing_refusal": missing,
        "corruption_refusal": corrupt,
        "repaired_same_selected_revision": target.revision.identity(),
    }


def run_profile(scratch, profile):
    upstream, repo = setup_git(scratch)
    old = source_projection(repo, "baseline", profile)
    target, transport = transport_experiment(scratch, upstream, repo, profile, old)
    stored = scratch / "partition-store"
    old_archive, old_bytes = restore(old.archive, profile)
    assert old_bytes == old.raw_graph
    old_checked = call_observations(old_archive, "baseline")
    new_checked = call_observations(published_graph(stored, profile, target), "rebind")
    differences = sorted(key for key in old_checked["slots"]
                         if old_checked["slots"][key] != new_checked["slots"][key])
    assert old_checked["slots"].keys() == new_checked["slots"].keys()
    assert differences == ["binding:provider"]
    return {
        "baseline": {"archive_object_inventory": sorted(old.archive.blobs),
                     "revision": asdict(old.revision), "graph": old_checked},
        "target": {"archive_object_inventory": sorted(target.archive.blobs),
                   "revision": asdict(target.revision), "graph": new_checked},
        "changed_spg_slots": differences,
        "transport": transport,
        "partial_staging_write": interruption(scratch, repo, profile, old, target,
                                              "partial", PARTIAL_WRITE_EXIT),
        "uncommitted_selection": interruption(scratch, repo, profile, old, target,
                                               "selection", UNCOMMITTED_SELECTION_EXIT),
        "invalid_archive": damaged_objects(scratch, profile, old, target),
    }


def main():
    assert sys.flags.optimize == 0, "Enable assertions for the research checks."
    repo_root = RESEARCH.parent
    for source, expected in FIXTURE["maintained_source_git_blobs"].items():
        assert git(repo_root, "hash-object", source).stdout.decode("ascii").strip() == expected

    if len(sys.argv) > 1:
        _, mode, profile, repo_path, directory_path, *fault = sys.argv
        repo = Path(repo_path)
        directory = Path(directory_path)
        if mode == "--worker":
            point, = fault
            worker(profile, repo, directory, point)
        else:
            assert mode == "--cold" and not fault and not directory.exists()
            old = source_projection(repo, "baseline", profile)
            target = source_projection(repo, "rebind", profile, old)
            assert publish(directory, profile, target, old) == "published"
            checks = call_observations(published_graph(directory, profile, target), "rebind")
            print(json.dumps({"selection": target.revision.identity(), "graph": checks}))
        return

    results = {}
    for profile in PROFILES:
        with TemporaryDirectory(prefix="llmlang-replica-envelope-") as temp:
            results[profile] = run_profile(Path(temp), profile)
    assert tuple(results) == ("snapshot", "value", "expression")
    assert all(results[profile][label]["graph"] == results["snapshot"][label]["graph"]
               for profile in PROFILES for label in ("baseline", "target"))
    print(json.dumps({
        "fixture": FIXTURE,
        "git": git(HERE, "--version").stdout.decode("ascii").strip(),
        "python": platform.python_version(),
        "sqlite": sqlite3.sqlite_version,
        "host": f"{platform.system()} {platform.machine()}",
        "envelopes": results,
    }, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
