"""Replay an ordinary LLMLang step in a staged SQLite durable retry fixture."""
import ctypes
from contextlib import closing
from hashlib import file_digest
from itertools import product
import json
import os
from pathlib import Path
import runpy
import sqlite3
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PLAN = json.loads((HERE / "protocol.json").read_text())
SOURCE = HERE.parent / "cases/POB-017.json"
CAPTURE = "research/formal-verification/RT-33/SCALAR-BACKEND-CORRESPONDENCE-01/capture-boogie.sh"
SUITE = "draft/build/server/tests"
INTERPRETER = HERE.parent / "POB015-DEFINED-DIVISION-01/check.py"
BODIES = json.loads((HERE / "bodies.json").read_text())
KEYS = PLAN["histories"]["keys"]
HISTORIES = tuple(ids for length in range(PLAN["histories"]["depth"] + 1) for ids in product(KEYS, repeat=length))
SIGNATURE = "(a: I64, b: I64, key: I64, credit: I64, prior: I64) -> I64"
sys.path.insert(0, str(ROOT / SUITE))
from mcp_e2e import apply_request, local, scope, server, shutdown_suite_daemons

wire_rules = runpy.run_path(str(INTERPRETER))


def digest(path):
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def contract():
    conditions = ["0 <= a <= 1", "0 <= b <= 1", "0 <= key <= 1", "credit == a + b",
                  "0 <= prior <= credit",
                  "((key == 0 and ((a == 0 and prior == 0) or (a == 1 and prior > 0))) or "
                  "(key == 1 and ((b == 0 and prior == 0) or (b == 1 and prior > 0))))"]
    return [{"kind": "requires", "predicate": term} for term in conditions] + [
        {"kind": "ensures", "predicate": "((prior == 0 and result == 9 * (credit + 1)) or "
                                          "(prior != 0 and result == 8 * credit + prior))"},
    ]


def author(client, label, arms, strong):
    work = client.call("create_package", {"name": "pob017_" + label, "language_version": "2.5.8.1.1"})
    rules = contract() if strong else []
    ops = [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "step_contract", "rules": rules},
    ]
    for arm in arms:
        api = local(arm + "_api")
        ops.extend([
            {"op": "put_function", "id": arm, "signature": SIGNATURE,
             "canonical_body": BODIES[arm], "provided_contract": local("step_contract")},
            {"op": "put_interface", "id": arm + "_api", "name": arm, "public_contract": local("step_contract")},
            {"op": "bind", "interface": api, "implementation": local(arm), "expected_implementation": None},
            {"op": "put_export", "interface": api,
             "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_pob017_" + arm}},
        ])
    return client.call("apply_change_set", apply_request(work["workspace_id"], 0, "step-candidates", ops))


def inspect(client, address, ids, arms, strong):
    tables = client.call("inspect_spg", address)["tables"]
    claim = ids["step_contract"]
    rules = {(row["kind"], row["predicate"]["expression"]) for row in tables["contract_rules"].values()
             if row["contractHash"] == claim}
    assert rules == {(row["kind"], row["predicate"]) for row in (contract() if strong else [])}
    subjects = {}
    for arm in arms:
        row = tables["functions"][ids[arm]]
        interface = tables["interfaces"][ids[arm + "_api"]]
        bind, = [row for row in tables["bindings"].values() if row["interfaceHash"] == ids[arm + "_api"]]
        assert row["canonicalBody"] == BODIES[arm] and row["providedContractHash"] == claim
        assert bind["implHash"] == ids[arm] and interface["publicContractHash"] == claim
        subjects[arm] = {"implementation": ids[arm], "public_contract": claim, "signature": row["functionSignatureHash"]}
    return subjects


def finite_points():
    """Enumerate all small candidate state inputs before filtering the independent admissibility rules."""
    for a, b, key, credit, prior in product((0, 1), (0, 1), KEYS, range(4), range(4)):
        selected = a if key == 0 else b
        valid = credit == a + b and ((prior == 0 and selected == 0) or (1 <= prior <= credit and selected == 1))
        yield (a, b, key, credit, prior), valid


def wire_model(program, values):
    """Execute the restricted emitted step over five integer parameters."""
    env = {f"arg_{i}": value for i, value in enumerate(values)}
    active = [True]
    for operation, value in program:
        if operation == "if":
            active.append(active[-1] and eval(value, {"__builtins__": {}}, env))
        elif operation == "else":
            active[-1] = active[-2] and not active[-1]
        elif operation == "end":
            active.pop()
        elif active[-1]:
            if operation == "set":
                name, expr = value
                env[name] = eval(expr, {"__builtins__": {}}, env)
            elif operation == "overflow-if":
                assert not eval(value, {"__builtins__": {}}, env)
            elif operation == "return;":
                return env["result_value"], env["result_error"]
            else:
                raise AssertionError(("point fell through", values))
    raise AssertionError(("missing return", values))


def captured(client, change, subjects, scratch, output, label):
    verification = client.call("verify_workspace", scope(change))["report"]
    report = verification["report"]
    assert report["boogie_source_sha256"]
    actual = scratch / (report["boogie_source_sha256"] + ".bpl")
    assert digest(actual) == report["boogie_source_sha256"]
    wire = actual.read_text()
    (output / (label + ".bpl")).write_bytes(actual.read_bytes())
    observations = {}
    for arm, subject in subjects.items():
        check, = [item for item in report["checks"] if
                   report["identities"][item["function"]]["implementation_hash"] == subject["implementation"]]
        procedure = wire.split("procedure " + check["body_procedure"] + "(", 1)[1]
        header, body = procedure.split("\n{\n", 1)
        program = wire_rules["statements"](body.split("\n}\n", 1)[0])
        pre = [wire_rules["formula"](line.strip()[9:-1]) for line in header.splitlines()
               if line.strip().startswith("requires ")]
        ensures = [wire_rules["formula"](line.strip()[8:-1]) for line in header.splitlines()
                   if line.strip().startswith("ensures ")]
        assert len(pre) == len(ensures) == 2 and check["refinement"] == "verified"
        count = 0
        mismatches = []
        for values, admitted in finite_points():
            args = {f"arg_{i}": value for i, value in enumerate(values)}
            assert all(eval(rule, {"__builtins__": {}}, args) for rule in pre) == admitted
            if not admitted:
                continue
            count += 1
            _, _, _, credit, prior = values
            expected = (credit + (prior == 0), prior or credit + 1)
            codes = [value for value in range(29)
                     if all(eval(rule, {"__builtins__": {}}, dict(args, result_value=value, result_error=0))
                            for rule in ensures)]
            assert codes == [8 * expected[0] + expected[1]]
            raw, error = wire_model(program, values)
            assert error == 0
            observed = divmod(raw, 8)
            alters = arm == "increment_every" and prior != 0
            assert (observed != expected) == alters
            if alters:
                assert observed == (expected[0] + 1, expected[1])
                mismatches.append([values, expected, observed])
        evidence = {"body": check["body"], "refinement": check["refinement"], "procedure": check["body_procedure"],
                    "admitted_points": count, "mismatches": mismatches}
        if arm == "increment_every":
            counter, = check["body_counterexamples"]
            assert counter["status"] == "confirmed-source" and counter["kind"] == "body-postcondition"
            args = counter["arguments"]
            assert args["prior"] > 0 and counter["observed_outcome"] == {
                "value": 8 * (args["credit"] + 1) + args["prior"], "error": None}
            evidence["witness"] = counter
        else:
            assert check["body"] == "verified"
        observations[arm] = evidence
    return {"status": report["status"], "ok": verification["ok"], "wire_sha256": digest(actual), "checks": observations}


def read_state(conn):
    credit, = conn.execute("SELECT total FROM balance WHERE id = 0").fetchone()
    receipts = dict(conn.execute("SELECT key, original_result FROM receipts ORDER BY key"))
    return credit, receipts


def observe_file(path):
    """Use a new read handle so observations cannot be the writer's pending state."""
    with closing(sqlite3.connect(path, isolation_level=None)) as conn:
        return read_state(conn)


def new_file(path):
    with closing(sqlite3.connect(path, isolation_level=None)) as conn:
        assert conn.execute("PRAGMA journal_mode = DELETE").fetchone() == ("delete",)
        conn.execute("PRAGMA synchronous = FULL")
        conn.executescript("""
            CREATE TABLE balance(id INTEGER PRIMARY KEY CHECK(id = 0), total INTEGER NOT NULL);
            INSERT INTO balance VALUES (0, 0);
            CREATE TABLE receipts(key INTEGER PRIMARY KEY CHECK(key IN (0,1)), original_result INTEGER NOT NULL);
        """)


def deliver(native, path, key):
    """Submit one ordinary compiled transition and commit its balance and receipt together."""
    with closing(sqlite3.connect(path, isolation_level=None)) as write:
        write.execute("PRAGMA synchronous = FULL")
        assert write.execute("PRAGMA synchronous").fetchone() == (2,)
        write.execute("BEGIN IMMEDIATE")
        credit, receipts = read_state(write)
        after, reply = divmod(native(int(0 in receipts), int(1 in receipts), key, credit, receipts.get(key, 0)), 8)
        write.execute("UPDATE balance SET total = ? WHERE id = 0", (after,))
        if key not in receipts:
            write.execute("INSERT INTO receipts(key, original_result) VALUES (?, ?)", (key, reply))
        write.execute("COMMIT")
    durable = observe_file(path)
    assert durable[0] == after and durable[1][key] == reply
    return reply, durable


def expected_trace(history, mutant=False):
    """Derive first rank, unique-key count and lost reply from request order alone."""
    expected = []
    for i, key in enumerate(history):
        prefix = history[:i + 1]
        ordered = sorted(set(prefix), key=prefix.index)
        receipts = {item: prefix.index(item) + 1 if mutant else position
                    for position, item in enumerate(ordered, start=1)}
        suppressed = prefix.count(key) == 1 and key in history[i + 1:]
        expected.append(
            {"key": key, "durable_credit": i + 1 if mutant else len(ordered),
             "receipts": sorted(receipts.items()), "returned_result": receipts[key],
             "delivered_ack": None if suppressed else receipts[key]}
        )
    return expected


def exercise(artifact, arm, scratch, optimize, archive):
    library = ctypes.CDLL(str(artifact))
    native = getattr(library, "llmlang_c_pob017_" + arm)
    native.argtypes, native.restype = (ctypes.c_int64,) * 5, ctypes.c_int64
    counts = {"histories": 0, "deliveries": 0, "differing_histories": 0, "withheld": 0,
              "recovered_replies": 0, "differing_credit_prefixes": 0}
    for index, history in enumerate(HISTORIES):
        is_mutant = arm == "increment_every"
        wanted = expected_trace(history)
        path = scratch / f"case-{index}.sqlite"
        new_file(path)
        try:
            assert observe_file(path) == (0, {})
            rows = []
            seen = set()
            missed = set()
            for step, key in enumerate(history):
                reply, (credit, receipts) = deliver(native, path, key)
                suppress = key not in seen and key in history[step + 1:]
                if suppress:
                    missed.add(key)
                elif key in missed:
                    counts["recovered_replies"] += 1
                    missed.remove(key)
                seen.add(key)
                rows.append({"key": key, "durable_credit": credit,
                             "receipts": sorted(receipts.items()), "returned_result": reply,
                             "delivered_ack": None if suppress else reply})
                counts["withheld"] += suppress
            assert not missed
            assert rows == expected_trace(history, mutant=is_mutant)
            count_differences = sum(row["durable_credit"] != reference["durable_credit"]
                                    for row, reference in zip(rows, wanted, strict=True))
            assert bool(count_differences) == (is_mutant and len(set(history)) != len(history))
            final, receipts = observe_file(path)
            assert final == (len(history) if is_mutant else len(set(history)))
            assert set(receipts) == set(history)
            evidence = {"arm": arm, "optimize": optimize, "input": history, "reopened": rows,
                        "final_credit": final, "credit_disagreement": bool(count_differences)}
            print(json.dumps(evidence, sort_keys=True, separators=(",", ":")), file=archive)
            counts["histories"] += 1
            counts["deliveries"] += len(history)
            counts["differing_histories"] += bool(count_differences)
            counts["differing_credit_prefixes"] += count_differences
        finally:
            path.unlink()
    assert counts["histories"] == PLAN["histories"]["expected_count"] and counts["deliveries"] == PLAN["histories"]["native_steps_per_arm_and_mode"]
    assert counts["differing_histories"] == (26 if arm == "increment_every" else 0)
    return counts


def native(client, scratch, snapshot, arms, archive):
    results = []
    for optimize in PLAN["optimize"]:
        built = client.call("build_package", {"snapshot_id": snapshot["snapshot_id"], "target": PLAN["target"],
                                              "artifact_kind": "c_shared", "optimize": optimize})
        assert built["verification_status"] == "unchecked"
        artifact = Path(built["artifact"])
        try:
            results.append({"artifact_sha256": digest(artifact), "optimize": optimize,
                            "results": {arm: exercise(artifact, arm, scratch, optimize, archive) for arm in arms}})
        finally:
            artifact.unlink()
    return results


def study(client, scratch, output):
    correct, mutant = ("guarded", "cardinality"), ("increment_every",)
    status = {}
    for phase, arms, strong in (("admitted", correct, True), ("refused", mutant, True), ("plain_control", mutant, False)):
        change = author(client, phase, arms, strong)
        subjects = inspect(client, {"workspace_id": change["workspace_id"]}, change["identities"], arms, strong)
        if strong:
            report = captured(client, change, subjects, scratch, output, phase)
        else:
            report = {"status": client.call("verify_workspace", scope(change))["report"]["report"]["status"], "ok": True}
        assert report["status"] == {"admitted": "VERIFIED", "refused": "REJECTED", "plain_control": "NO_OBLIGATIONS"}[phase]
        receipt = client.call("commit_workspace", scope(change), succeeds=report["ok"])
        status[phase] = {"subjects": subjects, "proof": report,
                         "disposition": "published" if report["ok"] else receipt["code"]}
        if not report["ok"]:
            assert receipt["code"] == "VerificationFailed"
            continue
        loaded = client.call("import_package", {"path": receipt["package_path"]})
        assert loaded["snapshot_id"] == receipt["snapshot_id"]
        assert inspect(client, {"snapshot_id": receipt["snapshot_id"]}, change["identities"], arms, strong) == subjects
        with (output / "histories.jsonl").open("a") as archive:
            status[phase]["native"] = native(client, scratch, receipt, arms, archive)
    return status


def main():
    output = Path(sys.argv[1]).resolve()
    output.mkdir(exist_ok=True)
    (output / "histories.jsonl").write_text("")
    binary = Path(os.environ["LLMLANG_SERVER_RESEARCH"])
    assert digest(binary) == PLAN["server_sha256"]
    paths = (SOURCE.relative_to(ROOT).as_posix(), CAPTURE, f"{SUITE}/mcp_e2e.py",
             f"{SUITE}/mcp_test_daemon.py", "draft/build/server/mcp_client.py", str(INTERPRETER.relative_to(ROOT)))
    for path in paths:
        assert (ROOT / path).read_bytes() == subprocess.check_output(
            ["git", "-C", ROOT, "show", f"{PLAN['baseline']}:{path}"])
    assert not subprocess.check_output(["git", "-C", ROOT, "diff", "--name-only", PLAN["server_source"], PLAN["baseline"],
                                       "--", "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock"])
    tools = {name: digest(Path(os.environ[name])) for name in ("BOOGIE", "Z3")}
    with closing(sqlite3.connect(":memory:")) as conn:
        sqlite_source, = conn.execute("SELECT sqlite_source_id()").fetchone()
    with TemporaryDirectory(prefix="llmlang-pob017-") as folder:
        scratch = Path(folder)
        try:
            with patch.dict(os.environ, {"BOOGIE": str(ROOT / CAPTURE), "LLMLANG_REAL_BOOGIE": os.environ["BOOGIE"],
                                         "LLMLANG_BPL_CAPTURE": folder, "TMPDIR": folder}):
                with server(binary, scratch / "catalog") as client:
                    result = study(client, scratch, output)
        finally:
            shutdown_suite_daemons()
    evidence = {"case_sha256": digest(SOURCE), "server_sha256": digest(binary), "verifiers": tools,
                "python": sys.version.split()[0], "sqlite_version": sqlite3.sqlite_version, "sqlite_source": sqlite_source,
                "history_sha256": digest(output / "histories.jsonl"), "routes": result}
    print(json.dumps(evidence, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
