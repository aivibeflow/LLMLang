"""Compare exact QF_AX frame questions with independent Lean update theorems."""

import argparse
from hashlib import sha256
import json
from os import environ
from pathlib import Path
import platform
import subprocess

HERE = Path(__file__).resolve().parent
PIN = "f3bd0d08a700075c93dd0c383cb1ebeed2d7e5d9"
PREFIX = """(set-logic QF_AX)
(declare-sort Addr 0)
(declare-sort Value 0)
(declare-const m (Array Addr Value))
(declare-const i Addr)
(declare-const j Addr)
(declare-const v Value)
(declare-const w Value)
"""
EXPECTED = {
    "read_after_write": ("unsat", ("(not (= (select (store m i v) i) v))",)),
    "frame": ("unsat", ("(not (= i j))", "(not (= (select (store m i v) j) (select m j)))")),
    "same_value": ("unsat", ("(not (= (store m i (select m i)) m))",)),
    "commute": ("unsat", ("(not (= i j))", "(not (= (store (store m i v) j w) (store (store m j w) i v)))")),
    "restored": ("unsat", ("(not (= (store (store m i v) i (select m i)) m))",)),
    "alias_frame_witness": ("sat", ("(= i j)", "(not (= (select m i) v))",
                                    "(not (= (select (store m i v) j) (select m j)))")),
    "alias_order_witness": ("sat", ("(= i j)", "(not (= v w))",
                                    "(not (= (store (store m i v) j w) (store (store m j w) i v)))")),
    "restored_trace_witness": ("sat", ("(= (store (store m i v) i (select m i)) m)",
                                       "(not (= (select (store m i v) i) (select m i)))")),
}
TYPE_CONTROLS = {
    "index_sort": "(= (select m v) w)",
    "value_sort": "(= (store m i j) m)",
}
ENV = environ | {"LC_ALL": "C"}


def digest(raw):
    """Identify exact source, executable and solver input bytes."""
    return sha256(raw).hexdigest()


def solve(tool, engine, assertions):
    """Preserve raw status and diagnostics for the frozen SMT-LIB scope."""
    query = PREFIX + "".join(f"(assert {term})\n" for term in assertions) + "(check-sat)\n(exit)\n"
    command = [tool, *(["-smt2", "-in"] if engine == "z3" else ["--lang=smt2"])]
    status = subprocess.run(command, input=query, env=ENV, text=True, capture_output=True, timeout=15)
    return query, {"stdout": status.stdout, "stderr": status.stderr, "exit": status.returncode}


def main():
    """Check the independent proofs, exact query results and two sort refusals per solver."""
    cli = argparse.ArgumentParser(description=__doc__)
    for name in ("lean", "z3", "cvc5"):
        cli.add_argument(name, type=lambda raw: Path(raw).resolve(strict=True))
    args = cli.parse_args()
    theorem = subprocess.run([args.lean, "-DwarningAsError=true", HERE / "Frames.lean"], env=ENV,
                             capture_output=True, text=True, check=True, timeout=45)
    axioms = theorem.stdout.splitlines()
    assert not theorem.stderr
    assert [row.split("'")[1] for row in axioms] == [f"ArrayFrame.{name}" for name in EXPECTED]
    for row in axioms:
        if "[" in row:
            assert set(row.partition("[")[2].rstrip("]").split(", ")) <= {"propext", "Classical.choice", "Quot.sound"}
        else:
            assert row.endswith("does not depend on any axioms"), row
    observed, refusals = {}, {}
    for engine in ("z3", "cvc5"):
        tool = getattr(args, engine)
        for name, (verdict, terms) in EXPECTED.items():
            query, result = solve(tool, engine, terms)
            assert result == {"stdout": verdict + "\n", "stderr": "", "exit": 0}
            row = observed.setdefault(name, {"wire": query, "sha256": digest(query.encode()), "engines": {}})
            assert row["wire"] == query
            row["engines"][engine] = result
        for name, term in TYPE_CONTROLS.items():
            query, result = solve(tool, engine, (term,))
            assert result["exit"] != 0 and ("sort" in (result["stdout"] + result["stderr"]).lower()
                                            or "type" in (result["stdout"] + result["stderr"]).lower())
            row = refusals.setdefault(name, {"wire": query, "sha256": digest(query.encode()), "engines": {}})
            row["engines"][engine] = result
    print(json.dumps({
        "base_revision": PIN, "python": platform.python_version(), "logic": "QF_AX",
        "tools": {name: {"version": subprocess.check_output([tool, "--version"], env=ENV, text=True).splitlines()[0],
                         "sha256": digest(tool.read_bytes())} for name, tool in vars(args).items()},
        "theory_sha256": digest((HERE / "Frames.lean").read_bytes()), "axioms": axioms,
        "solver_results": observed, "sort_controls": refusals,
    }, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
