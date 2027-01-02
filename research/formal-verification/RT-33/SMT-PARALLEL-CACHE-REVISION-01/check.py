"""Compare revalidated SMT cache hits and fresh solvers across a live revision cut."""

import argparse
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import platform
import runpy
import sqlite3
import subprocess
from tempfile import TemporaryDirectory
from threading import Barrier
from time import perf_counter_ns

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
PRIOR = Path("research/formal-verification/RT-33/SMT-PARALLEL-TYPED-PROJECTION-01")
DOMAIN = tuple(product((False, True), repeat=2))


def encode(value):
    """Encode exact receipt and context identities consistently."""
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode()


def digest(raw):
    """Name exact query, executable, receipt or payload bytes."""
    return sha256(raw).hexdigest()


def cache_key(request):
    """Restrict reuse to raw wire and evidence role under one exact solver."""
    bind = request["binding"]
    assert bind["wire_sha256"] == digest(request["wire"].encode())
    return digest(encode({key: bind[key] for key in (
        "profile", "wire_sha256", "producer", "producer_sha256", "polarity")}))


def claim_context(request):
    """Bind the full current typed subject including the job and projection."""
    return digest(encode(request["binding"]))


def oracle(request):
    """Check the implication in named source space, independently of decoding."""
    scope = request["source"]
    keys = sorted(scope["input_sorts"])
    witnesses = []
    for values in DOMAIN:
        assignment = dict(zip(keys, values, strict=True))
        if (assignment[scope["antecedent"]], assignment[scope["consequent"]]) == (True, False):
            witnesses.append(assignment)
    assert len(witnesses) == 1
    return witnesses[0]


def model_receipt(prior, request, stdout):
    """Issue a new typed receipt after independently validating raw model bytes."""
    witness = prior["decode"](request, stdout)
    assert witness == oracle(request), "false source model"
    receipt = {"binding": request["binding"], "stdout": stdout,
               "payload_sha256": digest(stdout.encode()), "source_witness": witness}
    assert prior["accept"](request, receipt) == "checked"
    return receipt


def prepare(path, requests):
    """Create disposable revision and raw-result stores in WAL mode."""
    with sqlite3.connect(path) as db:
        assert db.execute("PRAGMA journal_mode=wal").fetchone() == ("wal",)
        db.executescript("""
            CREATE TABLE head (job TEXT PRIMARY KEY, epoch INTEGER, context TEXT);
            CREATE TABLE raw_model (key TEXT PRIMARY KEY, payload TEXT, sha TEXT);
            CREATE TABLE publication (job TEXT, epoch INTEGER, context TEXT, receipt BLOB,
                                      PRIMARY KEY(job, epoch));
        """)
        db.executemany("INSERT INTO head VALUES (?, ?, ?)",
                       [(job, 1, claim_context(request)) for job, request in requests.items()])


def snapshot(path):
    """Observe exact live revisions and the complete checked-publication ledger."""
    with sqlite3.connect(path) as db:
        read = db.execute("SELECT job, epoch, context FROM head ORDER BY job").fetchall()
        receipts = db.execute("SELECT job, epoch, context, receipt FROM publication ORDER BY job, epoch").fetchall()
        raw = db.execute("SELECT key, sha FROM raw_model ORDER BY key").fetchall()
    return {"head": read, "raw": raw,
            "publications": [[job, epoch, context, json.loads(receipt)] for job, epoch, context, receipt in receipts]}


def replace(path, job, previous, request):
    """Advance a previously observed head using another ordinary SQLite connection."""
    with sqlite3.connect(path) as db:
        db.execute("BEGIN IMMEDIATE")
        cur = db.execute("UPDATE head SET epoch = ?, context = ? WHERE job = ? AND epoch = ? AND context = ?",
                         (2, claim_context(request), job, 1, claim_context(previous)))
        assert cur.rowcount == 1


def store_model(path, request, receipt):
    """Write a checked raw model for transport identity and evidence class."""
    assert receipt["source_witness"] == oracle(request)
    with sqlite3.connect(path) as db:
        db.execute("INSERT INTO raw_model VALUES (?, ?, ?)",
                   (cache_key(request), receipt["stdout"], receipt["payload_sha256"]))


def lookup(path, request):
    """Return only raw matching bytes and verify their recorded digest."""
    with sqlite3.connect(path) as db:
        row = db.execute("SELECT payload, sha FROM raw_model WHERE key = ?", (cache_key(request),)).fetchone()
    if row is None:
        return None
    stdout, expected = row
    assert digest(stdout.encode()) == expected
    return stdout


def publish(path, prior, request, receipt, epoch):
    """Atomically admit a checked receipt for the still-selected exact request."""
    status = prior["accept"](request, receipt)
    if status != "checked":
        return status
    job = request["binding"]["job"]
    context = claim_context(request)
    with sqlite3.connect(path) as db:
        db.execute("BEGIN IMMEDIATE")
        actual = db.execute("SELECT epoch, context FROM head WHERE job = ?", (job,)).fetchone()
        if actual != (epoch, context):
            return "stale_revision"
        db.execute("INSERT INTO publication VALUES (?, ?, ?, ?)", (job, epoch, context, encode(receipt)))
    return "published"


def run_solver(binary, flags, prior, request, barrier=None):
    """Run one real solver, with both workers alive before any admitted query bytes."""
    with subprocess.Popen([binary, *flags], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          stderr=subprocess.PIPE, env=prior["ENV"]) as proc:
        try:
            if barrier is not None:
                assert proc.poll() is None
                barrier.wait(timeout=8)
            output, errors = proc.communicate(request["wire"].encode(), timeout=10)
        finally:
            if proc.poll() is None:
                proc.kill()
                proc.communicate()
    assert proc.returncode == 0 and not errors, errors.decode(errors="replace")
    return model_receipt(prior, request, output.decode("ascii"))


def timed(fn):
    """Measure one declared phase in elapsed nanoseconds with its return value."""
    start = perf_counter_ns()
    value = fn()
    elapsed = perf_counter_ns() - start
    return value, elapsed


def experiment(scratch, binary, engine, prior, fixture):
    """Compare exact fresh, warm, parallel and revision-invalidated requests."""
    expected, flags = prior["TOOLS"][engine]
    assert digest(binary.read_bytes()) == expected
    requests = {row["id"]: prior["compile_request"](fixture["profile"], row, fixture["sources"][row["source"]],
                                                   engine, expected) for row in fixture["jobs"]}
    new_job = dict(fixture["jobs"][1]) | {"id": "grant"}
    new_request = prior["compile_request"](fixture["profile"], new_job,
                                           fixture["sources"][new_job["source"]], engine, expected)
    assert len({cache_key(r) for r in (*requests.values(), new_request)}) == 1

    def serial():
        return {key: run_solver(binary, flags, prior, request) for key, request in requests.items()}

    isolated, cold_ns = timed(serial)
    assert len({row["stdout"] for row in isolated.values()}) == 1
    assert isolated["grant"]["source_witness"] != isolated["audit"]["source_witness"]
    parallel_barrier = Barrier(2)
    picks = ("grant", "audit")

    def parallel():
        with ThreadPoolExecutor(max_workers=2) as pool:
            calls = {key: pool.submit(run_solver, binary, flags, prior, requests[key], parallel_barrier)
                     for key in picks}
            return {key: calls[key].result() for key in reversed(picks)}

    fresh, parallel_ns = timed(parallel)
    assert all(fresh[key] == isolated[key] for key in picks)
    warm_path = scratch / f"{engine}-warm.db"
    prepare(warm_path, requests)
    store_model(warm_path, requests["grant"], isolated["grant"])

    def warm_worker(key):
        request = requests[key]
        raw = lookup(warm_path, request)
        assert raw is not None
        receipt = model_receipt(prior, request, raw)
        return publish(warm_path, prior, request, receipt, 1), receipt

    def warm_revalidation():
        with ThreadPoolExecutor(max_workers=3) as pool:
            return dict(zip(requests, pool.map(warm_worker, requests), strict=True))

    warm, warm_ns = timed(warm_revalidation)
    assert all(warm[key] == ("published", receipt) for key, receipt in isolated.items())

    race_path = scratch / f"{engine}-race.db"
    prepare(race_path, requests)
    store_model(race_path, requests["grant"], isolated["grant"])
    started, returned, advanced = Barrier(2), Barrier(3), Barrier(3)

    def delayed(key):
        receipt = run_solver(binary, flags, prior, requests[key], started)
        returned.wait(timeout=15)
        advanced.wait(timeout=15)
        return publish(race_path, prior, requests[key], receipt, 1), receipt

    def race():
        with ThreadPoolExecutor(max_workers=2) as pool:
            calls = {key: pool.submit(delayed, key) for key in picks}
            returned.wait(timeout=15)
            pre = snapshot(race_path)
            assert not pre["publications"]
            replace(race_path, "grant", requests["grant"], new_request)
            advanced.wait(timeout=15)
            return {key: calls[key].result() for key in reversed(picks)}, pre

    (race_rows, pre), race_ns = timed(race)
    post = snapshot(race_path)
    assert race_rows["grant"] == ("stale_revision", isolated["grant"])
    assert race_rows["audit"] == ("published", isolated["audit"])
    assert [(row[0], row[1]) for row in post["publications"]] == [("audit", 1)]
    fresh_new, current_ns = timed(lambda: run_solver(binary, flags, prior, new_request))
    raw = lookup(race_path, new_request)
    current = model_receipt(prior, new_request, raw)
    assert fresh_new == current and current["source_witness"] != isolated["grant"]["source_witness"]
    assert publish(race_path, prior, new_request, current, 2) == "published"
    committed = snapshot(race_path)
    assert [(row[0], row[1]) for row in committed["publications"]] == [("audit", 1), ("grant", 2)]

    replaced_wire = requests["grant"]["wire"].replace("(assert p)", "(assert (not p))")
    assert replaced_wire != requests["grant"]["wire"]
    changed = requests["grant"] | {"wire": replaced_wire, "binding": requests["grant"]["binding"] |
                                   {"wire_sha256": digest(replaced_wire.encode())}}
    false_stdout = "sat\n((p true) (q true))\n"
    false_receipt = current | {"stdout": false_stdout, "payload_sha256": digest(false_stdout.encode()),
                               "source_witness": prior["decode"](new_request, false_stdout)}
    controls = {
        "changed_wire": "miss" if lookup(race_path, changed) is None else "hit",
        "ordinary_foreign_receipt": prior["accept"](new_request, isolated["audit"]),
        "same_job_stale_source_receipt": prior["accept"](new_request, isolated["grant"]),
        "changed_model_current_digest": prior["accept"](new_request, false_receipt),
    }
    assert controls == {"changed_wire": "miss", "ordinary_foreign_receipt": "receipt_binding_mismatch",
                        "same_job_stale_source_receipt": "receipt_binding_mismatch",
                        "changed_model_current_digest": "false_source_counterexample"}
    return {
        "serial": isolated, "parallel": fresh, "warm": warm,
        "race_receipts": race_rows, "race_snapshots": {"before": pre, "after": post, "current": committed},
        "current_isolated": fresh_new, "controls": controls,
        "cache_key": cache_key(new_request), "exact_wire": new_request["wire"],
        "oracle_domain_assignments": len(DOMAIN),
        "solver_calls": {"serial": 3, "parallel": 2, "warm": 0, "race": 2, "current_isolated": 1},
    }, {"serial_total_ns": cold_ns, "parallel_total_ns": parallel_ns, "warm_total_ns": warm_ns,
        "race_total_ns": race_ns, "current_isolated_ns": current_ns}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("repo", type=Path)
    parser.add_argument("z3", type=Path)
    parser.add_argument("cvc5", type=Path)
    parser.add_argument("--timing", type=Path, required=True)
    args = parser.parse_args()
    root = args.repo.resolve()
    source_names = ("check.py", "requests.json", "evidence.json")
    pins = {}
    for name in source_names:
        relative = PRIOR / name
        raw = subprocess.check_output(["git", "-C", root, "show", f"{PROTOCOL['baseline']}:{relative}"])
        assert raw == (root / relative).read_bytes()
        pins[name] = digest(raw)
    prior = runpy.run_path(str(root / PRIOR / "check.py"))
    fixture = json.loads((root / PRIOR / "requests.json").read_bytes())
    results, observations = {}, {}
    with TemporaryDirectory(prefix="smt-raw-cache-") as scratch:
        for engine in ("z3", "cvc5"):
            result, times = experiment(Path(scratch), getattr(args, engine).resolve(), engine, prior, fixture)
            results[engine], observations[engine] = result, times
    args.timing.write_bytes(encode({"clock": "perf_counter_ns", "phases": observations,
                                    "python": platform.python_version(), "sqlite": sqlite3.sqlite_version}) + b"\n")
    print(json.dumps({"baseline": PROTOCOL["baseline"], "pins": pins, "engines": results,
                      "protocol_sha256": digest((HERE / "protocol.json").read_bytes())},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
