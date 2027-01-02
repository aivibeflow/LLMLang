"""Measure exact fixed-order observations through the existing Git and SQLite gate."""

import argparse
from contextlib import closing, contextmanager
from dataclasses import asdict
from hashlib import sha1, sha256
import importlib.util
import json
import os
from pathlib import Path
import platform
import sqlite3
import subprocess
import sys
from tempfile import TemporaryDirectory
import time


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
WORK = PROTOCOL["workload"]
MEASUREMENT = PROTOCOL["measurement"]
ROUTES = WORK["routes"]
ORDER = WORK["fixed_order"]


def module(name, path):
    """Load the pinned original runner under a separate module name."""
    spec = importlib.util.spec_from_file_location(name, path)
    loaded = importlib.util.module_from_spec(spec)
    sys.modules[name] = loaded
    spec.loader.exec_module(loaded)
    return loaded


def pins():
    """Demand precise Git blobs for the runner, fixtures and earlier controls."""
    verified = {}
    for name in PROTOCOL["pins"]:
        body = subprocess.check_output(
            ["git", "show", f'{PROTOCOL["baseline"]}:{name}'], cwd=ROOT)
        assert body == (ROOT / name).read_bytes(), name
        verified[name] = sha256(body).hexdigest()
    return verified


def canonical(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":"),
                      ensure_ascii=False).encode()


def object_id(kind, body):
    """Compute the published fixture's Git object format from exact content."""
    return sha1(f"{kind} {len(body)}\0".encode() + body).hexdigest()


def packet_ids(packet):
    """Reconstruct both Git identities independently of the publication commands."""
    wire = canonical(packet)
    blob = object_id("blob", wire)
    tree = object_id("tree", b"100644 evidence.json\0" + bytes.fromhex(blob))
    return tree, blob, len(wire)


def observed(resource, program, item, route):
    """Produce a full view during the publication interval."""
    _, case, depth, _ = item
    value, journal, _, settlement = resource.enact(program, case, tuple(ORDER), depth, ROUTES[route])
    return json.loads(canonical([*resource.REF["encode_result"](value), journal,
                                 [asdict(row) for row in settlement]]))


def expected_envelope(route, case, schedule_views, source, provider):
    """Build the comparison packet independently with the documented field layout."""
    action = sha256(canonical([route, case, source, provider, sorted(schedule_views)])).hexdigest()
    return dict(profile=route, input=case, source=source, provider=provider,
                projection="ordered-effects-and-settlement", schedules=schedule_views, action=action)


def prepare(common, two_order, resource, gate):
    """Precheck every shared observation and prepare the locked catalog cohort."""
    program, static, items, _, source, corpus, _ = common.prepare(resource, gate)
    orders = tuple("".join(order) for order in corpus["orders"])
    assert orders == tuple(WORK["actor_control_orders"])
    archive = {(item[0], order): digest
               for item, row in zip(items, corpus["records"], strict=True)
               for order, digest in zip(orders, row["ordered_trace_digests"], strict=True)}
    exact = {}
    for item in items:
        key = item[0]
        views = {route: two_order.checked_view(resource, program, static, item, ORDER, mode, archive)
                 for route, mode in ROUTES.items()}
        assert all(view == views["C2"] for view in views.values()), key
        exact[key] = json.loads(canonical(views["C2"]))
    assert len(exact) == WORK["semantic_cases"]
    chosen = [item for _, item in two_order.select_stratified(items)]
    assert len(chosen) == WORK["catalog_cases"]
    expected = {route: {i[0]: expected_envelope(route, i[0], {ORDER: exact[i[0]]}, source, gate.PROVIDER)
                        for i in chosen} for route in ROUTES}
    full = {}
    for item in chosen:
        views = {order: two_order.checked_view(resource, program, static, item, order, "actor", archive)
                 for order in orders}
        full[item[0]] = expected_envelope("C3", item[0], json.loads(canonical(views)), source, gate.PROVIDER)
    return program, source, chosen, expected, full, sha256(canonical(exact)).hexdigest()


@contextmanager
def store(gate, root):
    """Create an independent disposable archive and WAL selection state for each sweep."""
    root.mkdir()
    repo = root / "objects.git"
    repo.mkdir()
    gate.git(repo, "init", "-q", "--bare", "--object-format=sha1")
    path = root / "selection.sqlite"
    with closing(sqlite3.connect(path)) as database:
        assert database.execute("PRAGMA journal_mode=WAL").fetchone() == ("wal",)
        database.execute("PRAGMA synchronous=FULL")
        assert database.execute("PRAGMA synchronous").fetchone() == (2,)
        database.executescript(gate.SCHEMA)
        yield repo, path, database


def check_inventory(gate, repo, path, packets, histories):
    """Reopen state and read exact selected Git bytes outside the clock boundary."""
    with closing(sqlite3.connect(path)) as database:
        selected = database.execute("SELECT subject,tree,generation FROM selections").fetchall()
        assert sorted(selected) == sorted(histories)
        recorded = database.execute(
            "SELECT subject,previous,tree,generation FROM history ORDER BY ordinal").fetchall()
        assert recorded == [(key, None, tree, generation) for key, tree, generation in histories]
        assert database.execute("PRAGMA integrity_check").fetchone() == ("ok",)
    objects = {}
    rows = []
    for (key, tree, _), packet in zip(histories, packets, strict=True):
        expected_tree, blob, length = packet_ids(packet)
        assert tree == expected_tree
        assert gate.git(repo, "cat-file", "blob", blob) == canonical(packet)
        assert gate.load(repo, tree) == packet
        for oid in (tree, blob):
            size = (repo / "objects" / oid[:2] / oid[2:]).stat().st_size
            assert size > 0
            objects[oid] = size
        rows.append(dict(subject=key, tree=tree, blob=blob, packet_bytes=length))
    return rows, objects


def run_sweep(gate, resource, root, prepared, route):
    """Run one measured route using a fresh store and the independent packet oracle."""
    program, source, chosen, expected, _, _ = prepared
    with store(gate, root) as (repo, path, db):
        histories = []
        start = time.perf_counter_ns()
        for item in chosen:
            key = item[0]
            view = observed(resource, program, item, route)
            packet = gate.envelope(route, key, {ORDER: view}, source, gate.PROVIDER)
            tree = gate.archive(repo, packet)
            status = gate.publish(db, repo, key, expected[route][key], tree, 1, None)
            assert status == "published"
            histories.append((key, tree, 1))
        elapsed = time.perf_counter_ns() - start
        sqlite_bytes = {name: Path(str(path) + suffix).stat().st_size
                        for name, suffix in (("main", ""), ("wal", "-wal"))}
        rows, objects = check_inventory(gate, repo, path, expected[route].values(), histories)
        assert len(objects) == 2 * len(chosen)
        stored_oids = {folder.name + f.name for folder in (repo / "objects").iterdir()
                       if len(folder.name) == 2 for f in folder.iterdir()}
        assert stored_oids == set(objects)
    return elapsed, dict(packets=rows, objects=objects, sqlite_bytes=sqlite_bytes)


def scope_controls(gate, root, expected, full):
    """Use genuine same-case artifacts to test exact schedule and profile selection."""
    result = []
    with store(gate, root) as (repo, path, db):
        histories = []
        packets = []
        for key, all_orders in full.items():
            single, owner = expected["C3"][key], expected["C2"][key]
            slim_tree, full_tree, owner_tree = [gate.archive(repo, packet)
                                                for packet in (single, all_orders, owner)]
            assert gate.load(repo, owner_tree) == owner
            assert single["schedules"][ORDER] == all_orders["schedules"][ORDER]
            assert single["schedules"] == owner["schedules"]
            narrow_id, full_id = f"single/{key}", f"full/{key}"
            outcomes = {
                "publish_single": gate.publish(db, repo, narrow_id, single, slim_tree, 1, None),
                "publish_full": gate.publish(db, repo, full_id, all_orders, full_tree, 1, None),
                "single_for_full": gate.publish(db, repo, full_id, all_orders, slim_tree, 1, full_tree),
                "full_for_single": gate.publish(db, repo, narrow_id, single, full_tree, 1, slim_tree),
                "owner_for_single": gate.publish(db, repo, narrow_id, single, owner_tree, 1, slim_tree),
            }
            assert outcomes == dict(publish_single="published", publish_full="published",
                                    single_for_full="schedule-coverage", full_for_single="schedule-coverage",
                                    owner_for_single="profile")
            histories.extend([(narrow_id, slim_tree, 1), (full_id, full_tree, 1)])
            packets.extend((single, all_orders))
            result.append(dict(subject=key, trees=[slim_tree, full_tree, owner_tree], outcomes=outcomes))
        check_inventory(gate, repo, path, packets, histories)
    return result


def run(seed, scratch):
    """Collect balanced publication samples on a local tmpfs."""
    input_pins = pins()
    assert subprocess.check_output(["findmnt", "-n", "-o", "FSTYPE", "-T", scratch]).strip() == b"tmpfs"
    assert os.environ["PYTHONHASHSEED"] == str(seed)
    common = module("fixed_owner_common", HERE.parent / "FIXED-ORDER-PARSED-COST-01/measure.py")
    two_order = module("fixed_actor_scope", HERE.parent / "TWO-ORDER-ACTOR-PUBLICATION-01/check.py")
    sys.path.insert(0, str(common.PARSED))
    resource = module("fixed_publication_resource", common.PARSED / "run.py")
    gate = module("fixed_publication_gate", common.GATE)
    prepared = prepare(common, two_order, resource, gate)
    _, source, _, expected, full, semantic_digest = prepared
    with TemporaryDirectory(prefix="llmlang-fixed-publication-", dir=scratch) as stage:
        temp = Path(stage)
        controls = scope_controls(gate, temp / "controls", expected, full)
        receipts = {}
        for route in ROUTES:
            _, receipts[route] = run_sweep(gate, resource, temp / f"warm-{route}", prepared, route)
        blocks = []
        orders = MEASUREMENT["block_orders"] if seed == 37 else MEASUREMENT["block_orders"][::-1]
        for block, order in enumerate(orders * MEASUREMENT["cycles_per_seed"]):
            samples = {}
            for route in order:
                wall_ns, after = run_sweep(gate, resource, temp / f"{block}-{route}", prepared, route)
                assert after == receipts[route], (seed, block, route)
                samples[route] = {
                    "wall_ns": wall_ns,
                    "git_loose_bytes": sum(after["objects"].values()),
                    "packet_bytes": sum(row["packet_bytes"] for row in after["packets"]),
                    "sqlite_bytes": after["sqlite_bytes"],
                }
            blocks.append(dict(order=order, samples=samples))
    return {
        "baseline": PROTOCOL["baseline"],
        "protocol_sha256": sha256((HERE / "protocol.json").read_bytes()).hexdigest(),
        "pins": input_pins,
        "seed": seed,
        "host": dict(python=platform.python_version(), platform=platform.platform(),
                     sqlite=sqlite3.sqlite_version, git=gate.resource.git("--version"), fs="tmpfs",
                     clock=time.get_clock_info("perf_counter").implementation),
        "semantic_cases": WORK["semantic_cases"],
        "semantic_route_views": WORK["semantic_cases"] * len(ROUTES),
        "joined_full_actor_views": WORK["catalog_cases"] * len(WORK["actor_control_orders"]),
        "semantic_sha256": semantic_digest,
        "source": source,
        "controls": controls,
        "receipts": receipts,
        "blocks": blocks,
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--seed", type=int, choices=MEASUREMENT["hash_seeds"], required=True)
    parser.add_argument("--scratch", type=Path, default=Path("/dev/shm"))
    args = parser.parse_args()
    print(json.dumps(run(args.seed, args.scratch.resolve()), indent=2, sort_keys=True))
