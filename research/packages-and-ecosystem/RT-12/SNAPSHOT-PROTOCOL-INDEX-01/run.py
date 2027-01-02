"""Measure matched immutable snapshot delivery through real loopback HTTP."""

import argparse
import ast
from contextlib import closing, contextmanager
from hashlib import sha256
from http.client import HTTPConnection
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import itertools
import json
import os
from pathlib import Path
import platform
import random
import runpy
import socket
import sqlite3
import struct
import subprocess
from tempfile import TemporaryDirectory
from threading import Thread
from time import perf_counter_ns
import tracemalloc

BASELINE = "6855a0a2b6f65a743541d377dd8e5e19d8ca4232"
SCALE = "research/packages-and-ecosystem/RT-12/PUBLIC-SNAPSHOT-SCALE-01"
SIZES = (16, 128, 1024)
PROTOCOLS = ("objects", "range", "bulk")
INDEXES = ("fixed", "sqlite")
BLOCK = 1024
ENTRY = struct.Struct("<32sQ")
TRIALS = 5
SEED = 333


class Provider(BaseHTTPRequestHandler):
    """Serve the immutable test bundle and independently selectable payloads."""

    protocol_version = "HTTP/1.1"

    def setup(self):
        super().setup()
        self.connection.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)

    def log_message(self, *_):
        pass

    def do_GET(self):
        provider = self.server
        if self.headers.get("If-Match") != provider.snapshot:
            self.reply(412, b"")
            return
        if self.path.startswith("/object/"):
            key = self.path.removeprefix("/object/")
            value = provider.payloads.get(key)
            if value is None:
                self.reply(404, b"")
            else:
                self.reply(200, value)
        elif self.path == "/bundle":
            requested = self.headers.get("Range")
            if requested is None:
                self.reply(200, provider.bundle)
            else:
                low, high = map(int, requested.removeprefix("bytes=").split("-"))
                if 0 <= low <= high < len(provider.bundle):
                    self.reply(206, provider.bundle[low:high + 1], f"bytes {low}-{high}/{len(provider.bundle)}")
                else:
                    self.reply(416, b"")
        else:
            self.reply(404, b"")

    def reply(self, status, payload, content_range=None):
        if status == 200 and self.headers.get("Fixture-Control") == "corrupt":
            payload = bytes([payload[0] ^ 1]) + payload[1:]
        self.send_response(status)
        self.send_header("ETag", self.server.snapshot)
        self.send_header("Content-Length", str(len(payload)))
        if content_range:
            self.send_header("Content-Range", content_range)
        self.end_headers()
        self.wfile.write(payload)


@contextmanager
def serve(snapshot, payloads, bundle):
    """Start and close a task-local HTTP listener with one fixed generation."""
    with ThreadingHTTPServer(("127.0.0.1", 0), Provider) as server:
        server.snapshot, server.payloads, server.bundle = snapshot, payloads, bundle
        thread = Thread(target=server.serve_forever, kwargs={"poll_interval": 0.01}, daemon=True)
        thread.start()
        try:
            yield server.server_port
        finally:
            server.shutdown()
            thread.join()


def fixed_lookup(handle, key, count):
    """Binary-search a checked fixed-width key-to-address index."""
    low, high = 0, count
    raw = bytes.fromhex(key)
    while low < high:
        middle = (low + high) // 2
        stored, offset = ENTRY.unpack(os.pread(handle, ENTRY.size, middle * ENTRY.size))
        if stored == raw:
            return offset
        if stored < raw:
            low = middle + 1
        else:
            high = middle
    raise KeyError(key)


def create_indexes(root, offsets):
    """Create two cache encodings with one verified offset for each exact key."""
    raw, sql = root / "fixed.bin", root / "cache.sqlite"
    raw.write_bytes(b"".join(ENTRY.pack(bytes.fromhex(key), off) for key, off in offsets.items()))
    with closing(sqlite3.connect(sql)) as db:
        db.execute("CREATE TABLE positions (key TEXT PRIMARY KEY, offset INTEGER NOT NULL) WITHOUT ROWID")
        db.executemany("INSERT INTO positions VALUES (?, ?)", offsets.items())
        db.commit()
    for kind, path in (("fixed", raw), ("sqlite", sql)):
        with index_reader(kind, path, len(offsets)) as lookup:
            assert {key: lookup(key) for key in offsets} == offsets
    return {"fixed": raw, "sqlite": sql}


@contextmanager
def index_reader(kind, path, count):
    """Open one fresh index handle with the same strict lookup interface."""
    if kind == "fixed":
        with path.open("rb") as source:
            yield lambda key: fixed_lookup(source.fileno(), key, count)
    else:
        with closing(sqlite3.connect(f"{path.as_uri()}?mode=ro", uri=True)) as db:
            yield lambda key: db.execute("SELECT offset FROM positions WHERE key = ?", (key,)).fetchone()[0]


def request(connection, path, snapshot, expected, headers=None):
    """Fetch one exact HTTP representation from the selected fixture generation."""
    connection.request("GET", path, headers={"If-Match": snapshot} | (headers or {}))
    with connection.getresponse() as response:
        data = response.read()
        if response.status != expected or response.getheader("ETag") != snapshot:
            raise ValueError(f"HTTP {response.status} or mismatched snapshot")
        return data, response.getheader("Content-Range")


def verify(key, actual, expected):
    """Check payload size, hash and exact independently generated fixture bytes."""
    if len(actual) != BLOCK or sha256(actual).hexdigest() != key or actual != expected:
        raise ValueError("payload identity mismatch")


def ranges(selected):
    """Coalesce adjacent requested positions without downloading intervening payloads."""
    for _, group in itertools.groupby(enumerate(sorted(selected)), lambda item: item[1] // BLOCK - item[0]):
        members = [offset for _, offset in group]
        yield members[0], members[-1] + BLOCK, members


def retrieve(port, snapshot, protocol, kind, index, payloads, wanted):
    """Fetch and verify a common query batch through the chosen protocol and cache."""
    start = perf_counter_ns()
    calls = payload_bytes = 0
    with closing(HTTPConnection("127.0.0.1", port, timeout=10)) as connection:
        with index_reader(kind, index, len(payloads)) as lookup:
            keys_by_offset = {lookup(key): key for key in wanted}
        assert len(keys_by_offset) == len(wanted)
        if protocol == "objects":
            for key in wanted:
                data, _ = request(connection, f"/object/{key}", snapshot, 200)
                calls += 1
                payload_bytes += len(data)
                verify(key, data, payloads[key])
        elif protocol == "range":
            for low, end, members in ranges(keys_by_offset):
                data, descriptor = request(connection, "/bundle", snapshot, 206,
                                           {"Range": f"bytes={low}-{end - 1}"})
                assert descriptor == f"bytes {low}-{end - 1}/{len(payloads) * BLOCK}"
                assert len(data) == end - low
                calls += 1
                payload_bytes += len(data)
                for offset in members:
                    key = keys_by_offset[offset]
                    verify(key, data[offset - low:offset - low + BLOCK], payloads[key])
        else:
            data, _ = request(connection, "/bundle", snapshot, 200)
            calls, payload_bytes = 1, len(data)
            assert len(data) == len(payloads) * BLOCK
            for offset, key in keys_by_offset.items():
                verify(key, data[offset:offset + BLOCK], payloads[key])
    return {"wall_ns": perf_counter_ns() - start, "calls": calls, "payload_bytes": payload_bytes}


def controls(port, snapshot, payloads):
    """Check that a stale provider view and an altered response both refuse."""
    key = next(iter(payloads))
    path = f"/object/{key}"
    with closing(HTTPConnection("127.0.0.1", port, timeout=10)) as connection:
        try:
            request(connection, path, '"stale"', 200)
        except ValueError as error:
            assert str(error) == "HTTP 412 or mismatched snapshot"
        else:
            raise AssertionError("accepted a stale generation")
        data, _ = request(connection, path, snapshot, 200, {"Fixture-Control": "corrupt"})
        try:
            verify(key, data, payloads[key])
        except ValueError as error:
            assert str(error) == "payload identity mismatch"
        else:
            raise AssertionError("accepted altered bytes")


def run_case(directory, fixture, manifest_hash, count):
    """Construct a historical payload cohort and measure all paired protocol cells."""
    values, _, _, _, manifest = fixture(count)
    assert sha256(manifest).hexdigest() == manifest_hash
    payloads = {key.removeprefix("sha256:"): values[key] for key in sorted(values)}
    assert all(sha256(chunk).hexdigest() == key for key, chunk in payloads.items())
    offsets = {key: i * BLOCK for i, key in enumerate(payloads)}
    bundle = b"".join(payloads.values())
    index_paths = create_indexes(directory, offsets)
    order = list(payloads)
    random.Random(SEED + count).shuffle(order)
    workloads = {label: order[:limit] for label, limit in (("one", 1), ("quarter", count // 4), ("full", count))}
    cells = list(itertools.product(workloads, PROTOCOLS, INDEXES))
    rng = random.Random(SEED)
    snapshot = '"' + manifest_hash + '"'
    measurements, allocations = [], []
    with serve(snapshot, payloads, bundle) as port:
        controls(port, snapshot, payloads)
        for trial in range(TRIALS):
            rng.shuffle(cells)
            for workload, protocol, kind in cells:
                args = (port, snapshot, protocol, kind, index_paths[kind], payloads, workloads[workload])
                measured = retrieve(*args)
                measurements.append({"trial": trial, "workload": workload, "protocol": protocol,
                                     "index": kind, "requested": len(workloads[workload])} | measured)
        for workload, protocol, kind in cells:
            args = (port, snapshot, protocol, kind, index_paths[kind], payloads, workloads[workload])
            tracemalloc.start()
            try:
                retrieve(*args)
                _, peak = tracemalloc.get_traced_memory()
            finally:
                tracemalloc.stop()
            allocations.append({"workload": workload, "protocol": protocol, "index": kind,
                                "python_peak_bytes": peak})
    return {"objects": count, "manifest_sha256": manifest_hash, "bundle_sha256": sha256(bundle).hexdigest(),
            "indexes": {kind: path.stat().st_size for kind, path in index_paths.items()},
            "queries": workloads, "samples": measurements, "allocations": allocations,
            "controls": ["stale snapshot HTTP 412", "wrong payload identity"]}


def fixture_definition(text):
    """Compare the generator and parameters while allowing revised report metadata."""
    nodes = ast.parse(text).body
    generator, = (node for node in nodes if isinstance(node, ast.FunctionDef) and node.name == "fixture")
    constants = [node for node in nodes if isinstance(node, ast.Assign)
                 and any(isinstance(target, ast.Name) and target.id in {"SEED", "BYTES_PER_OBJECT"}
                         for target in node.targets)]
    return ast.dump(generator), [ast.dump(node) for node in constants]


def main():
    """Run the fixed public cohorts without external network requests."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("checkout", type=lambda raw: Path(raw).resolve(strict=True))
    args = parser.parse_args()
    scale = args.checkout / SCALE
    old = json.loads((scale / "evidence.json").read_bytes())
    source = scale / "run.py"
    current = source.read_bytes()
    historical = subprocess.check_output(["git", "-C", args.checkout, "show",
                                          f"39706dd20ace54c2873c46531eb28201589e5705:{SCALE}/run.py"])
    pinned = subprocess.check_output(["git", "-C", args.checkout, "show", f"{BASELINE}:{SCALE}/run.py"])
    assert current == pinned
    assert fixture_definition(historical) == fixture_definition(current)
    fixture = runpy.run_path(source)["fixture"]
    results = []
    for count in SIZES:
        hashes = {row["manifest_sha256"] for row in old["trials"] if row["count"] == count}
        manifest_hash, = hashes
        with TemporaryDirectory(prefix="llmlang-snapshot-http-") as destination:
            results.append(run_case(Path(destination), fixture, manifest_hash, count))
    print(json.dumps({"pin": BASELINE, "runner_sha256": sha256(current).hexdigest(),
                      "historical_git_runner_sha256": sha256(historical).hexdigest(),
                      "historical_reported_runner_sha256": old["input_sha256"]["run.py"],
                      "historical_receipt_sha256": sha256((scale / "evidence.json").read_bytes()).hexdigest(),
                      "runtime": {"python": platform.python_version(), "sqlite": sqlite3.sqlite_version,
                                  "kernel": platform.release(), "affinity": sorted(os.sched_getaffinity(0)),
                                  "machine": platform.machine()},
                      "trial_seed": SEED, "cohorts": results}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
