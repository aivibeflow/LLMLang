"""Check a finite set of combined-array queries with separately verified index obligations."""

import argparse
from hashlib import sha256
import json
from os import environ
from pathlib import Path
import platform
import runpy
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "ce97441868c10ffaa639018d1989b58b0cd1d96c"
PARSER = HERE.parent / "NATIVE-VCG-INDEPENDENT-01/check.py"
MODEL = HERE.parent / "SMT-ARRAY-FRAME-01/Frames.lean"
SYMBOLS = ("src", "dst", "n", "readOffset", "writeOffset", "r", "w")
HEADER = "(set-option :produce-models true)\n(set-logic QF_AUFLIA)\n"
HEADER += "".join(f"(declare-const {symbol} Int)\n" for symbol in SYMBOLS)
HEADER += "(declare-const m (Array Int Int))\n"
RANGES = ["(<= (+ src n) dst)", "(<= 0 readOffset)", "(< readOffset n)",
          "(<= 0 writeOffset)", "(< writeOffset n)"]
BINDINGS = ["(= r (+ src readOffset))", "(= w (+ dst writeOffset))"]
WRITE = "(not (= (select (store m w 1) r) (select m r)))"
ZERO_MEMORY = "(= m ((as const (Array Int Int)) 0))"
QUERIES = {
    "arithmetic_only": ["(= (+ src n) dst)", *RANGES[1:], *BINDINGS],
    "array_only": [ZERO_MEMORY, WRITE],
    "joined": [*RANGES, *BINDINGS, WRITE],
    "missing_write_binding": [*RANGES, BINDINGS[0], ZERO_MEMORY, WRITE],
    "inclusive_boundary": ["(= (+ src n) dst)", *RANGES[1:2], "(<= readOffset n)", *RANGES[3:],
                           *BINDINGS, ZERO_MEMORY, WRITE],
}
ENV = environ | {"LC_ALL": "C"}


def pinned(path):
    """Read the checked proof and parser at an immutable repository revision."""
    raw = path.read_bytes()
    assert raw == subprocess.check_output(["git", "show", f"{PIN}:{path.relative_to(ROOT)}"], cwd=ROOT)
    return raw


def sha(raw):
    """Identify exact proof, solver input and binary bytes."""
    return sha256(raw).hexdigest()


def integer(value):
    """Parse the two exact SMT-LIB integer literal spellings."""
    if isinstance(value, str):
        assert value.isdecimal()
        return int(value)
    marker, magnitude = value
    assert marker == "-" and magnitude.isdecimal()
    return -int(magnitude)


def run(tool, engine, assertions, model):
    """Request a solver result and the exact scalar model projection for SAT controls."""
    query = HEADER + "".join(f"(assert {term})\n" for term in assertions)
    query += "(check-sat)\n"
    if model:
        query += "(get-value (" + " ".join(SYMBOLS) + "))\n"
    query += "(exit)\n"
    options = ["-in", "-smt2"] if engine == "z3" else ["--lang=smt2", "--arrays-exp"]
    output = subprocess.run([tool, *options], input=query, text=True, env=ENV, capture_output=True, timeout=20)
    assert output.returncode == 0 and not output.stderr, (engine, output.stdout, output.stderr)
    return query, output.stdout


def replay(name, values):
    """Check the relevant arithmetic and exact array witness independently of each solver."""
    src, dst, n, read, write, r, w = (values[symbol] for symbol in SYMBOLS)
    if name != "array_only":
        assert src + n <= dst and 0 <= write < n and 0 <= read and r == src + read
    if name in ("arithmetic_only", "inclusive_boundary"):
        assert src + n == dst and w == dst + write
    if name in ("arithmetic_only", "missing_write_binding"):
        assert read < n
    if name == "inclusive_boundary":
        assert read <= n
    if name != "arithmetic_only":
        # A known constant-zero array is a complete memory interpretation for each SAT array case.
        assert r == w
    if name == "missing_write_binding":
        assert w != dst + write
    if name == "inclusive_boundary":
        assert read == n and write == 0


def lean_result(lean):
    """Replay the independent index proof, array frame composition and typed counterexamples."""
    previous = pinned(MODEL)
    current = (HERE / "Combined.lean").read_bytes()
    with TemporaryDirectory(prefix="llmlang-array-intervals-") as temporary:
        root = Path(temporary)
        (root / "Frames.lean").write_bytes(previous)
        (root / "Combined.lean").write_bytes(current)
        command = [lean, "-DwarningAsError=true"]
        environment = ENV | {"LEAN_PATH": temporary}
        subprocess.run([*command, "-o", "Frames.olean", "Frames.lean"], env=environment, cwd=root,
                       check=True, capture_output=True, timeout=45)
        process = subprocess.run([*command, "Combined.lean"], env=environment, cwd=root,
                                 capture_output=True, text=True, check=True, timeout=45)
        assert not process.stderr
    axioms = process.stdout.splitlines()
    assert len(axioms) == 4
    for row in axioms:
        if "[" in row:
            assert set(row.partition("[")[2].rstrip("]").split(", ")) <= {"propext", "Quot.sound", "Classical.choice"}
        else:
            assert row.endswith("does not depend on any axioms"), row
    return {"axioms": axioms, "array_model_sha256": sha(previous), "combined_model_sha256": sha(current)}


def main():
    """Compare the split theory scopes and the exact composed queries against local proofs."""
    parser = argparse.ArgumentParser(description=__doc__)
    for label in ("lean", "z3", "cvc5"):
        parser.add_argument(label, type=lambda raw: Path(raw).resolve(strict=True))
    args = parser.parse_args()
    pinned(PARSER)
    read_forms = runpy.run_path(str(PARSER))["sexps"]
    cases = {}
    for label, terms in QUERIES.items():
        opened = label != "joined"
        cases[label] = {}
        for engine in ("z3", "cvc5"):
            wire, answer = run(getattr(args, engine), engine, terms, opened)
            first, _, remainder = answer.partition("\n")
            assert first == ("sat" if opened else "unsat")
            record = {"wire_sha256": sha(wire.encode()), "status": first}
            if opened:
                model, = read_forms(remainder)
                values = {symbol: integer(value) for symbol, value in model}
                assert values.keys() == set(SYMBOLS)
                replay(label, values)
                record["finite_witness"] = values
            else:
                assert not remainder.strip()
            cases[label][engine] = record
        cases[label]["wire"] = wire
    default = subprocess.run([args.cvc5, "--lang=smt2"], input=cases["array_only"]["wire"], env=ENV,
                             text=True, capture_output=True, timeout=20)
    assert default.returncode != 0 and "STORE_ALL" in default.stdout and not default.stderr
    print(json.dumps({
        "base_revision": PIN, "python": platform.python_version(), "scope": "known constant memory for SAT replay",
        "tools": {name: {"version": subprocess.check_output([binary, "--version"], env=ENV, text=True).splitlines()[0],
                         "sha256": sha(binary.read_bytes())} for name, binary in vars(args).items()},
        "lean": lean_result(args.lean), "cases": cases, "cvc5_options": ["--lang=smt2", "--arrays-exp"],
        "cvc5_default_profile_refusal": {"exit": default.returncode, "stdout": default.stdout},
    }, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
