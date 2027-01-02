"""Measure package assembly and verified codec replay through a public snapshot API."""

import argparse
from hashlib import sha256, shake_256
from io import BytesIO
import json
import os
from pathlib import Path
import platform
import random
import resource
import runpy
import shutil
import sqlite3
from statistics import median
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter_ns
from zipfile import ZipFile, ZipInfo, ZIP_DEFLATED
import zlib

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PRIOR = HERE.parent / "PUBLIC-SNAPSHOT-REPLAY-01/run.py"
API = runpy.run_path(str(PRIOR))
SIZES = (16, 128, 1024)
BUDGETS = (32, 4096)
PROVIDERS = ("memory", "sqlite")
SEED = 333
BYTES_PER_OBJECT = 1024
CHUNK = 128 * 1024


class MemorySnapshot:
    """Expose only the same public reads as the persistent provider."""

    snapshot_id = "independent-memory-fixture"

    def __init__(self, payloads, metadata, root, edges):
        self.payloads = payloads
        self.metadata = metadata
        self.root = root
        self.edges = edges

    def get_object(self, exact_hash):
        return self.metadata[exact_hash]

    def get_dependencies(self, exact_hash):
        return iter(self.edges if exact_hash == self.root else ())

    def open_object(self, exact_hash):
        return BytesIO(self.payloads[exact_hash])


def measured(function, *args):
    """Record wall time around a specific bounded stage."""
    start = perf_counter_ns()
    value = function(*args)
    return value, perf_counter_ns() - start


def fixture(count):
    """Construct a rooted star with exact distinct payloads and a mixed byte distribution."""
    payloads = {}
    for index in range(count):
        key = f"scale/{SEED}/{index}".encode()
        payload = shake_256(key).digest(BYTES_PER_OBJECT if index % 2 else 64)
        payload = payload.ljust(BYTES_PER_OBJECT, b"\x00")
        payloads[API["content_hash"](payload)] = payload
    assert len(payloads) == count
    root, *children = payloads
    metadata = {key: {"hash": key, "kind": "function", "size": len(payload)}
                for key, payload in payloads.items()}
    edges = tuple({"edge_id": f"requires-{index:05}", "kind": "required", "target_hash": target}
                  for index, target in enumerate(children))
    manifest = API["make_manifest"](root, list(metadata.values()), [(root, edge) for edge in edges])
    return payloads, metadata, root, edges, manifest


def repack(source, destination):
    """Repack unchanged logical members using the pinned zlib default level."""
    with ZipFile(source) as original, ZipFile(destination, "w", compression=ZIP_DEFLATED) as candidate:
        for entry in original.infolist():
            with original.open(entry.filename) as reader:
                info = ZipInfo(entry.filename, entry.date_time)
                info.compress_type = ZIP_DEFLATED
                info.external_attr = entry.external_attr
                info.create_system = entry.create_system
                entry_size = entry.file_size
                info.file_size = entry_size
                with candidate.open(info, "w", force_zip64=True) as writer:
                    shutil.copyfileobj(reader, writer, CHUNK)


def verify(path, manifest, payloads, budget):
    """Check independently exact package membership and byte digests before trusting timings."""
    assert API["verify_archive"](path, max_records_in_memory=budget)
    with ZipFile(path) as archive:
        assert archive.read("manifest.toml") == manifest
        observed = {name for name in archive.namelist() if name.startswith("objects/")}
        expected = {f"objects/{key.removeprefix('sha256:')}" for key in payloads}
        assert observed == expected, (observed - expected, expected - observed)
        for name in observed:
            with archive.open(name) as stream:
                assert sha256(stream.read()).hexdigest() == name.removeprefix("objects/")


def collect(work, count, provider, budget):
    """Measure one process-local prepare, archive, verify and repack route."""
    payloads, metadata, root, edges, manifest = fixture(count)

    def prepare():
        if provider == "memory":
            return MemorySnapshot(payloads, metadata, root, edges)
        store = API["SQLiteContentStore"](work / "store.sqlite")
        for key, payload in payloads.items():
            assert store.put_object(payload, "function", edges if key == root else ()) == key
        return store

    delegate, prepare_ns = measured(prepare)
    if provider == "memory":
        snapshot = API["PublicSnapshot"](delegate)
    else:
        stable = delegate.open_snapshot()
        snapshot = API["PublicSnapshot"](stable)
    source, packed = work / "source.llpkg", work / "deflate.llpkg"

    def assemble():
        return API["build_archive_from_snapshot"](
            [root], snapshot, manifest, str(source), policy="closure",
            max_records_in_memory=budget, sqlite_cache_kib=64,
        )

    try:
        _, assemble_ns = measured(assemble)
    finally:
        if provider == "sqlite":
            stable.close()
    _, verify_ns = measured(verify, source, manifest, payloads, budget)
    _, repack_ns = measured(repack, source, packed)
    _, verify_deflate_ns = measured(verify, packed, manifest, payloads, budget)
    audit = dict(snapshot.audit)
    assert audit["bytes_read"] == count * BYTES_PER_OBJECT
    assert (audit["edges_streamed"], audit["streams_opened"], audit["streams_closed"]) == (count - 1, count, count)
    return {
        "count": count, "provider": provider, "index_record_budget": budget,
        "prepare_ns": prepare_ns, "assemble_ns": assemble_ns, "verify_stored_ns": verify_ns,
        "repack_ns": repack_ns, "verify_deflate_ns": verify_deflate_ns, "public_operation_counts": audit,
        "manifest_sha256": sha256(manifest).hexdigest(),
        "stored_bytes": source.stat().st_size, "deflate_bytes": packed.stat().st_size,
        "stored_sha256": sha256(source.read_bytes()).hexdigest(), "deflate_sha256": sha256(packed.read_bytes()).hexdigest(),
        "whole_worker_peak_rss_kib": resource.getrusage(resource.RUSAGE_SELF).ru_maxrss,
    }


def audit_suite(repetitions):
    """Run fresh workers in fixed randomized order and check archival equivalence."""
    trials = []
    configurations = [(count, provider, budget) for count in SIZES for provider in PROVIDERS for budget in BUDGETS]
    generator = random.Random(SEED)
    for trial in range(repetitions):
        generator.shuffle(configurations)
        for count, provider, budget in configurations:
            text = subprocess.check_output(
                [sys.executable, "-B", str(Path(__file__).resolve()), "--worker", str(count), provider, str(budget)],
                text=True, timeout=150,
            )
            trials.append({"trial": trial, **json.loads(text)})
    for count in SIZES:
        same = [trial for trial in trials if trial["count"] == count]
        for field in ("stored_sha256", "deflate_sha256", "manifest_sha256", "stored_bytes", "deflate_bytes"):
            assert len({row[field] for row in same}) == 1
    numeric = ("prepare_ns", "assemble_ns", "verify_stored_ns", "repack_ns",
               "verify_deflate_ns", "whole_worker_peak_rss_kib")
    medians = {}
    for count, provider, budget in configurations:
        subset = [row for row in trials if (row["count"], row["provider"], row["index_record_budget"])
                  == (count, provider, budget)]
        medians[f"{count}/{provider}/{budget}"] = {key: median(row[key] for row in subset) for key in numeric}
    return {"trials": trials, "medians": medians}


def main():
    """Write scaled timing and memory measurements and their exact resource identities."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--worker", nargs=3)
    parser.add_argument("--repetitions", type=int, default=5)
    args = parser.parse_args()
    if args.worker:
        size, provider, budget = args.worker
        with TemporaryDirectory(prefix="llmlang-snapshot-worker-") as work:
            print(json.dumps(collect(Path(work), int(size), provider, int(budget))))
        return
    inputs = (Path(__file__), PRIOR, *(API["PROTOTYPE"] / name for name in (
        "content_store.py", "package_provider.py", "package_index.py", "package_archive.py", "test_content_store.py"
    )), API["IDENTITY"] / "package_identity.py")
    print(json.dumps({
        "python": platform.python_version(), "sqlite": sqlite3.sqlite_version, "zlib": zlib.ZLIB_RUNTIME_VERSION,
        "kernel": platform.release(), "cpus": sorted(os.sched_getaffinity(0)), "seed": SEED,
        "bytes_per_object": BYTES_PER_OBJECT, "repetitions": args.repetitions,
        "input_sha256": {path.relative_to(ROOT).as_posix(): sha256(path.read_bytes()).hexdigest() for path in inputs},
        **audit_suite(args.repetitions),
    }, indent=2))


if __name__ == "__main__":
    main()
