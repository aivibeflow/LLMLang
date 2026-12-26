"""Compare real structured and braced scalar authoring paths against shared finite semantics."""

import argparse
import ctypes
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
TESTS = ROOT / "draft/build/server/tests"
sys.path.insert(0, str(TESTS))
from mcp_e2e import apply_request, local, read_object, scope, server, shutdown_suite_daemons

WRAPPER = ROOT / "research/formal-verification/RT-33/SCALAR-BACKEND-CORRESPONDENCE-01/capture-boogie.sh"
VERSION = "2.5.8.1.1"
INPUTS = tuple(range(-10, 11))
VAR = ["var", "n"]
TMP = ["var", "temp"]


def integer(value):
    """Return the native structured representation of a signed scalar literal."""
    return ["i64", value]


def binary(operator, left, right):
    """Return the native structured representation of one binary expression."""
    return ["bin", operator, left, right]


PROGRAMS = {
    "branch": ([["if", binary("<", VAR, integer(0)), [["return", binary("-", integer(1), VAR)]], []],
                ["return", binary("+", VAR, integer(2))]],
               "{ if n < 0 { return 1-n; } return n+2; }",
               "{ if n <= 0 { return 1-n; } return n+2; }"),
    "quotient": ([["let", "temp", binary("+", VAR, integer(3))], ["return", binary("/", TMP, integer(5))]],
                 "{let temp=n+3; return temp/5;}",
                 "{let temp=n+4; return temp/5;}"),
    "precedence": ([["let", "temp", binary("+", integer(7), binary("*", VAR, integer(3)))], ["return", TMP]],
                   "{let temp=7+n*3;return temp;}",
                   "{let temp=(7+n)*3;return temp;}"),
}


def value(program, n):
    """Evaluate the intended finite relation independently of source parsing."""
    if program == "branch":
        return 1 - n if n < 0 else n + 2
    if program == "quotient":
        dividend = n + 3
        return (1 if dividend >= 0 else -1) * (abs(dividend) // 5)
    return 7 + 3 * n


def author(client, body, program):
    """Write one typed body through the ordinary server with a fixed public oracle."""
    work = client.call("create_package", {"name": "profile_pair", "language_version": VERSION})
    edited = client.call("apply_change_set", apply_request(work["workspace_id"], work["revision"], "scalar-body", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "goal", "rules": [
            {"kind": "requires", "predicate": "-10 <= n <= 10"},
            *({"kind": "ensures", "predicate": f"n != {i} or result == {value(program, i)}"} for i in INPUTS),
        ]},
        {"op": "put_function", "id": "f", "signature": "(n: I64) -> I64", "canonical_body": body,
         "provided_contract": local("goal")},
        {"op": "put_interface", "id": "api", "name": "profile_pair.f", "public_contract": local("goal")},
        {"op": "bind", "interface": local("api"), "implementation": local("f"), "expected_implementation": None},
        {"op": "put_export", "interface": local("api"),
         "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_profile_pair"}},
    ]))
    impl = edited["identities"]["f"]
    record = read_object(client, f"llmlang://workspace/{edited['workspace_id']}/object/functions/{impl}")
    assert record["row"]["impl_hash"] == impl
    return edited, record


def native(client, work, program):
    """Run the verified package on each admitted input at both optimization levels."""
    registered = client.call("commit_workspace", scope(work))
    results = {}
    for level in (0, 3):
        built = client.call("build_package", {"snapshot_id": registered["snapshot_id"], "target": "linux-x86_64",
                                             "artifact_kind": "c_shared", "optimize": level != 0})
        fn = ctypes.CDLL(built["artifact"]).llmlang_c_profile_pair
        fn.argtypes, fn.restype = [ctypes.c_int64], ctypes.c_int64
        rows = [[i, fn(i)] for i in INPUTS]
        assert rows == [[i, value(program, i)] for i in INPUTS]
        results[level] = rows
    assert results[0] == results[3]
    return results


def trial(binary, path, fixture, capture, expected):
    """Run an isolated spelling or behavior perturbation with a fresh compiler catalog."""
    program, body = fixture
    try:
        with server(binary, path) as client:
            work, record = author(client, body, program)
            report = client.call("verify_workspace", scope(work))["report"]["report"]
            assert report["status"] == expected, report
            exact = report["boogie_source_sha256"]
            data = (capture / f"{exact}.bpl").read_bytes()
            assert sha256(data).hexdigest() == exact
            check, = report["checks"]
            procedure = check["body_procedure"]
            assert procedure.startswith("body_function_")
            name = procedure.removeprefix("body_").encode()
            assert name in data
            normalized = data.replace(name, b"function_research_subject")
            item = {"implementation": work["identities"]["f"], "provided_contract": work["identities"]["goal"],
                    "canonical_body": record["row"]["canonical_body"], "boogie_source_sha256": exact,
                    "procedure": procedure, "procedure_renamed_sha256": sha256(normalized).hexdigest(),
                    "status": expected}
            if expected == "REJECTED":
                confirmed = [c for c in check.get("body_counterexamples", []) if c["status"] == "confirmed-source"]
                assert confirmed and all(c["observed_outcome"]["value"] != value(program, c["arguments"]["n"])
                                         for c in confirmed)
                item["witnesses"] = confirmed
                refusal = client.call("commit_workspace", scope(work), succeeds=False)
                assert refusal["code"] == "VerificationFailed"
            else:
                item["native"] = native(client, work, program)
            return item
    finally:
        shutdown_suite_daemons()


def main():
    """Measure actual source, proof and native behavior across matched real authoring profiles."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "boogie", "z3"):
        parser.add_argument(name, type=lambda path: Path(path).resolve(strict=True))
    parser.add_argument("--captured", type=Path)
    args = parser.parse_args()
    if args.captured is not None:
        args.captured.mkdir()
    rows = {}
    with TemporaryDirectory(prefix="llmlang-scalar-profiles-") as work:
        tmp = Path(work)
        env = {"BOOGIE": str(WRAPPER), "LLMLANG_REAL_BOOGIE": str(args.boogie),
               "Z3": str(args.z3), "LLMLANG_BPL_CAPTURE": str(tmp)}
        with patch.dict(os.environ, env):
            for program, (structured, compact, fault) in PROGRAMS.items():
                state = {}
                state["structured"] = trial(args.server, tmp / f"{program}-structured",
                                            (program, structured), tmp, "VERIFIED")
                canonical = state["structured"]["canonical_body"]
                for label, body, expected in (
                    ("roundtrip", canonical, "VERIFIED"),
                    ("compact", compact, "VERIFIED"),
                    ("comment", compact.replace("{", "{/* spelling control */", 1), "VERIFIED"),
                    ("mutation", fault, "REJECTED"),
                ):
                    state[label] = trial(args.server, tmp / f"{program}-{label}", (program, body), tmp, expected)
                controls = [state[key] for key in ("structured", "roundtrip", "compact", "comment")]
                assert len({row["provided_contract"] for row in state.values()}) == 1
                assert state["structured"]["implementation"] == state["roundtrip"]["implementation"]
                assert len({row["implementation"] for row in controls}) == 3
                assert len({row["boogie_source_sha256"] for row in controls}) == 3
                assert len({row["procedure_renamed_sha256"] for row in controls}) == 1, [
                    row["procedure_renamed_sha256"] for row in controls]
                assert state["mutation"]["procedure_renamed_sha256"] != controls[0]["procedure_renamed_sha256"]
                rows[program] = state
            if args.captured is not None:
                for name in sorted({entry["boogie_source_sha256"] for family in rows.values()
                                    for entry in family.values()}):
                    filename = f"{name}.bpl"
                    (args.captured / filename).write_bytes((tmp / filename).read_bytes())

    sources = (Path(__file__), WRAPPER, TESTS / "mcp_e2e.py", ROOT / "draft/src/server/changes.rs",
               ROOT / "draft/src/server/scalar_source.rs")
    print(json.dumps({"python": platform.python_version(), "language_version": VERSION,
                      "tools_sha256": {key: sha256(getattr(args, key).read_bytes()).hexdigest()
                                       for key in ("server", "boogie", "z3")},
                      "source_sha256": {str(p.relative_to(ROOT)): sha256(p.read_bytes()).hexdigest() for p in sources},
                      "programs": rows}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
