"""Check a guarded four-bit division profile against Lean and external SMT transports."""

from argparse import ArgumentParser
from hashlib import file_digest, sha1, sha256
from itertools import product
import json
from pathlib import Path
import platform
import re
import subprocess
from tempfile import TemporaryDirectory
from urllib.request import urlopen

HERE = Path(__file__).resolve().parent
SMT_LIB_COMMIT = "800f6432de3a1ffe50c6f970d858bba4ae4dddaa"
SPECS = {
    "Theories/Ints.smt2": "1de7e4ea393928acaff824da265b7326cfe7d952",
    "Theories/FixedSizeBitVectors.smt2": "9b1b3587bcba32e27a690e32123e804325aba0d7",
    "logics-all.shtml": "0a842afd92bafe7c207322fc7713a9654e85c8dc",
}
TOOLS = {
    "lean": "db7f559d05795e7af52e42bc966c90240a39dcb9712161c54c97afa546e20c00",
    "z3": "3b5dbf33ebb007cf538e813e0503197412c3977ff7cf3d6bebb88362e69c2dbc",
    "cvc5": "6aecddf466552b83bb5883756c7955e0c9d5ddcc6d7f45b48c2f6e06a741b102",
}


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def digest(data):
    return sha256(data).hexdigest()


def inspect_specs():
    base = f"https://raw.githubusercontent.com/SMT-LIB/SMT-LIB.github.io/{SMT_LIB_COMMIT}/"
    receipt = {}
    for path, expected in SPECS.items():
        with urlopen(base + path, timeout=15) as source:
            data = source.read(65537)
        require(len(data) <= 65536, f"oversized specification {path}")
        blob = sha256(data).hexdigest()
        require(sha1(f"blob {len(data)}\0".encode() + data).hexdigest() == expected,
                f"unexpected public source for {path}")
        receipt[path] = {"git_blob": expected, "sha256": blob, "bytes": len(data)}
    return receipt


def integer_term(value):
    return str(value) if value >= 0 else f"(- {-value})"


def row(left, right):
    """Derive source and wire outcomes from signed values with integer arithmetic."""
    if right == 0:
        return {"left": left, "right": right, "smt_word": 1 if left < 0 else 15,
                "source": "divisionByZero", "euclidean": None}
    magnitude = abs(left) // abs(right)
    truncation = -magnitude if (left < 0) != (right < 0) else magnitude
    euclidean = left // right if right > 0 else -(left // -right)
    require(0 <= left - euclidean * right < abs(right), "invalid Euclidean witness")
    return {"left": left, "right": right, "smt_word": truncation % 16, "euclidean": euclidean,
            "source": truncation if -8 <= truncation <= 7 else "overflow"}


def wire(kind, cases):
    """Render the two separate SMT-LIB profiles with typed ground terms."""
    if kind == "bv":
        sort, logic = "(_ BitVec 4)", "QF_BV"
        expressions = [f"(bvsdiv #x{case['left'] % 16:x} #x{case['right'] % 16:x})" for case in cases]
    else:
        sort, logic = "Int", "QF_NIA"
        expressions = [f"(div {integer_term(case['left'])} {integer_term(case['right'])})"
                       for case in cases]
    names = [f"r{index:03}" for index in range(len(cases))]
    definitions = [f"(define-fun {name} () {sort} {term})"
                   for name, term in zip(names, expressions, strict=True)]
    return "\n".join(["(set-option :produce-models true)", f"(set-logic {logic})",
                      *definitions, "(check-sat)", f"(get-value ({' '.join(names)}))", "(exit)", ""])


def values(stdout, count, kind):
    """Decode only the exact expected ground-value list and its declared order."""
    pattern = r"\((r\d{3})\s+(#x[\da-fA-F]|#b[01]{4}|\(- \d+\)|\d+)\)"
    status, _, body = stdout.partition("\n")
    require(status == "sat", "ground-value query was not SAT")
    matches = re.findall(pattern, body)
    remainder = re.sub(pattern, "", body).strip()
    require(re.fullmatch(r"\(\s*\)", remainder) is not None
            and [name for name, _ in matches] == [f"r{i:03}" for i in range(count)],
            "unrecognized ground-value reply")
    decoded = []
    for _, value in matches:
        require(value.startswith(("#x", "#b")) == (kind == "bv"), "unexpected result sort")
        if value.startswith(("#x", "#b")):
            decoded.append(int(value[2:], 16 if value[1] == "x" else 2))
        else:
            decoded.append(-int(value[3:-1]) if value.startswith("(- ") else int(value))
    return decoded


def main():
    parser = ArgumentParser(description=__doc__)
    for name in TOOLS:
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    binary = {name: getattr(args, name).resolve() for name in TOOLS}
    for name, expected in TOOLS.items():
        with binary[name].open("rb") as tool:
            require(file_digest(tool, "sha256").hexdigest() == expected, f"unexpected {name}")
    specs = inspect_specs()
    all_rows = [row(left, right) for left, right in product(range(-8, 8), repeat=2)]
    nonzero = [case for case in all_rows if case["right"] != 0]
    queries = {
        "bv": wire("bv", all_rows),
        "int": wire("int", nonzero),
        "int_zero_choice_0": "(set-logic QF_NIA)\n(assert (= (div 3 0) 0))\n(check-sat)\n(exit)\n",
        "int_zero_choice_1": "(set-logic QF_NIA)\n(assert (= (div 3 0) 1))\n(check-sat)\n(exit)\n",
        "mixed_sort": "(set-logic QF_BV)\n(assert (= (bvsdiv 3 #x2) #x1))\n(check-sat)\n(exit)\n",
    }
    receipt = {}
    with TemporaryDirectory(prefix="llmlang-signed-division-") as directory:
        work = Path(directory)
        env = {"PATH": "/usr/bin:/bin", "LC_ALL": "C"}

        def run(name, arguments, data=None):
            complete = subprocess.run([binary[name], *arguments], input=data, cwd=work, env=env,
                                      text=True, capture_output=True, timeout=30, check=False)
            return {"exit": complete.returncode, "stdout": complete.stdout, "stderr": complete.stderr}

        for tool, options in (("z3", ["-in", "-smt2"]), ("cvc5", ["--lang=smt2"])):
            results = {}
            for name, query in queries.items():
                result = run(tool, options, query)
                if name == "mixed_sort":
                    require(result["exit"] == 1
                            and "error" in (result["stdout"] + result["stderr"]).lower(),
                            f"{tool} did not reject mixed sorts")
                else:
                    require(result["exit"] == 0 and not result["stderr"], f"{tool} failed: {result}")
                    if name in ("bv", "int"):
                        cases = all_rows if name == "bv" else nonzero
                        field = "smt_word" if name == "bv" else "euclidean"
                        require(values(result["stdout"], len(cases), name) == [case[field] for case in cases],
                                f"{tool} value mismatch in {name}")
                    else:
                        require(result["stdout"] == "sat\n", f"{tool} zero choice was not SAT")
                results[name] = result
            receipt[tool] = {"version": run(tool, ["--version"])["stdout"].splitlines()[0],
                             "arguments": options, "queries": results}

        proof = (HERE / "Division.lean").read_bytes()
        (work / "Division.lean").write_bytes(proof)
        checked = run("lean", ["-DwarningAsError=true", "Division.lean"])
        require(checked["exit"] == 0 and not checked["stderr"]
                and "'CheckedDivision.exhaustive' depends on axioms: [propext]" in checked["stdout"],
                f"Lean replay failed: {checked}")
    print(json.dumps({
        "python": platform.python_version(), "tools": TOOLS, "reference_commit": SMT_LIB_COMMIT,
        "reference_files": specs, "queries": queries, "solver_replays": receipt, "oracle_rows": all_rows,
        "lean": {"source_sha256": digest(proof), "result": checked},
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
