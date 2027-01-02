#!/usr/bin/env python3
"""Verify and replay three exact SMT-LIB submissions and an operand-swap control."""

import argparse
import hashlib
import json
from pathlib import Path
import platform
import re
import subprocess
import tempfile
from urllib.request import urlopen

ROOT = Path(__file__).resolve().parent
REPOSITORY = "SMT-LIB/benchmark-submission-2022"
COMMIT = "81a39628827f61fbd74c6f3e67feb5c1b740d2f0"
SOURCE_DIRECTORY = "non-incremental/QF_LIA/20220307-SMPT/Sudoku-PT-AN01"
PINS = {
    "RC-02": ("17cd8dda0f11a15674cea170f3bed595793482b4",
              "a02f4f2d53b69dd644658a0c542849985ec536b7a039cc849eea11027df24217", "sat"),
    "RC-04": ("0763ec959252d3945a83ef0a40a48e03f677081e",
              "26497be57f9fa820ac937bea62120001bc05c13c88a196390e3f2003bfdc2057", "unsat"),
    "RF-03": ("451d9fe8bab1c92c8246b1fa579b6b4d6fee4085",
              "797e7f40652ccaab6fb93e7d45088fabaeeac707494d5b955211aad9c445cc2d", "sat"),
}
TOOL_HASHES = {
    "z3": "3b5dbf33ebb007cf538e813e0503197412c3977ff7cf3d6bebb88362e69c2dbc",
    "cvc5": "6aecddf466552b83bb5883756c7955e0c9d5ddcc6d7f45b48c2f6e06a741b102",
    "lean": "db7f559d05795e7af52e42bc966c90240a39dcb9712161c54c97afa546e20c00",
}
DECLARATIONS = ["Cells_0_0", "Columns_0_0", "Rows_0_0", "Board_0_0_0", "a1"]
COMMON = [f"(assert (>= {name} 0))" for name in DECLARATIONS] + [
    "(assert (= Columns_0_0 Cells_0_0))",
    "(assert (= Rows_0_0 Cells_0_0))",
    "(assert (= a1 (+ Board_0_0_0 Cells_0_0)))",
    "(assert (= a1 1))",
]
GUARDS = {
    "RC-02": "(assert (not (<= 2 Cells_0_0)))",
    "RC-04": "(assert (<= 3 Board_0_0_0))",
    "RF-03": "(assert (and (>= Cells_0_0 1)(>= Columns_0_0 1)(>= Rows_0_0 1)))",
    "SWAPPED-RC-02": "(assert (not (<= Cells_0_0 2)))",
}
THEOREMS = {
    "RC-02": "rc02_witness",
    "RC-04": "rc04_refuted",
    "RF-03": "rf03_witness",
    "SWAPPED-RC-02": "swapped_rc02_refuted",
}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def original(case, fetch):
    blob, digest, _ = PINS[case]
    filename = f"{case}.smt2"
    path = f"{SOURCE_DIRECTORY}/{filename}"
    data = (ROOT / filename).read_bytes()
    require(sha256(data) == digest, f"source digest differs in {case}")
    actual_blob = hashlib.sha1(f"blob {len(data)}\0".encode() + data).hexdigest()
    require(blob == actual_blob, f"Git object identity differs in {case}")
    if fetch:
        url = f"https://raw.githubusercontent.com/{REPOSITORY}/{COMMIT}/{path}"
        with urlopen(url, timeout=15) as upstream:
            fetched = upstream.read(1301)
        require(data == fetched, f"published bytes differ in {case}")
    return data, {"path": path, "git_blob": blob, "bytes": len(data)}


def audit(case, data):
    source = data.decode("ascii")
    commands = re.sub(r"\(set-info :source \|[^|]*\|\)\n", "", source, count=1)
    lines = [line for line in commands.splitlines() if line.strip()]
    statuses = [line for line in lines if line.startswith("(set-info :status ")]
    require(len(statuses) == 1 and re.fullmatch(r"\(set-info :status (un)?sat\)", statuses[0]),
            f"unsupported status metadata for {case}")
    declared_status = statuses[0].split()[-1][:-1]
    metadata = [
        "(set-info :smt-lib-version 2.6)",
        "(set-logic QF_LIA)",
        '(set-info :license "https://creativecommons.org/licenses/by/4.0/")',
        '(set-info :category "industrial")',
        statuses[0],
    ]
    expected = metadata.copy()
    for declaration, assertion in zip(DECLARATIONS, COMMON[:len(DECLARATIONS)], strict=True):
        expected += [f"(declare-const {declaration} Int)", assertion]
    expected += [*COMMON[len(DECLARATIONS):], GUARDS[case], "(check-sat)", "(exit)"]
    require(lines == expected, f"unsupported commands, operands or profile for {case}")
    return {"declared_status": declared_status, "logic": "QF_LIA",
            "oracle_theorem": THEOREMS[case], "sha256": sha256(data)}


def run(binary, arguments, work):
    result = subprocess.run([binary, *arguments], cwd=work,
                            env={"LC_ALL": "C", "PATH": "/usr/bin:/bin"},
                            capture_output=True, text=True, timeout=30, check=False)
    return {"args": arguments, "exit": result.returncode,
            "stdout": result.stdout, "stderr": result.stderr}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for tool in TOOL_HASHES:
        parser.add_argument(tool, type=Path)
    parser.add_argument("--fetch", action="store_true", help="verify the pinned public raw files")
    args = parser.parse_args()
    binaries = {tool: getattr(args, tool).resolve() for tool in TOOL_HASHES}
    for tool, binary in binaries.items():
        with binary.open("rb") as source:
            digest = hashlib.file_digest(source, "sha256").hexdigest()
        require(digest == TOOL_HASHES[tool], f"unexpected {tool} binary")
    originals = {case: original(case, args.fetch) for case in PINS}
    control = originals["RC-02"][0].replace(GUARDS["RC-02"].encode(),
                                             GUARDS["SWAPPED-RC-02"].encode(), 1)
    queries = {**originals, "SWAPPED-RC-02": (control, {"derivation": "swap RC-02 guard operands"})}
    with tempfile.TemporaryDirectory(prefix="llmlang-sudoku-smt-") as directory:
        work = Path(directory)
        versions = {tool: run(binary, ["--version"], work)["stdout"].splitlines()[0]
                    for tool, binary in binaries.items()}
        oracle = (ROOT / "Oracle.lean").read_bytes()
        (work / "Oracle.lean").write_bytes(oracle)
        lean = run(binaries["lean"], ["Oracle.lean"], work)
        require(lean["exit"] == 0 and not lean["stderr"], "Lean kernel replay failed")
        for theorem in THEOREMS.values():
            require(f"'{theorem}'" in lean["stdout"], f"missing Lean audit for {theorem}")
        results = {}
        for case, (query, provenance) in queries.items():
            record = audit(case, query)
            label = PINS[case][2] if case in PINS else "unsat"
            filename = f"{case}.smt2"
            (work / filename).write_bytes(query)
            z3 = run(binaries["z3"], ["-smt2", filename], work)
            cvc5 = run(binaries["cvc5"], ["--lang", "smt2", filename], work)
            if case in PINS:
                require(record["declared_status"] == label, f"source status differs for {case}")
                for tool_result in (z3, cvc5):
                    require(tool_result["exit"] == 0 and tool_result["stdout"] == label + "\n"
                            and not tool_result["stderr"], f"solver replay differs for {case}")
            else:
                require(record["declared_status"] == "sat"
                        and z3["exit"] == 1 and z3["stdout"].startswith("unsat\n")
                        and "check annotation that says sat" in z3["stdout"]
                        and cvc5["exit"] == 1
                        and "Expected result sat but got unsat" in cvc5["stdout"],
                        "status-disagreement control differs")
            results[case] = {**record, **provenance, "oracle_status": label,
                             "z3": z3, "cvc5": cvc5}
    print(json.dumps({
        "python": platform.python_version(),
        "repository": f"https://github.com/{REPOSITORY}",
        "commit": COMMIT,
        "tools": {tool: {"version": versions[tool], "sha256": digest}
                  for tool, digest in TOOL_HASHES.items()},
        "oracle": {"sha256": sha256(oracle), "lean": lean},
        "cases": results,
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
