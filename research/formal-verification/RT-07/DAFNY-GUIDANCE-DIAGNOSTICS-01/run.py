"""Ablate one Dafny proof hint at a time with the shared P01–P05 contract fixed."""

import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
from pathlib import Path
import platform
import re
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
CORPUS = HERE.parent / "DAFNY-ACCEPTANCE-01"
SOLVERS = ("4.12.1", "4.14.1")
METHOD = re.compile(r"^method\s+(?:\{:[^}]+\}\s+)?(\w+)\b")
HINT = re.compile(r"^\s*(invariant|decreases|assert)\s+")
DIAG = re.compile(r"^Cases\.dfy\((\d+),(\d+)\): Error: (.+)$")
INCOMPLETE = re.compile(r"timed out|out of resource|resource limit|inconclusive", re.I)
OPTIONS = ("--cores", "1", "--verification-time-limit", "20")
TOTAL = re.compile(r"finished with (\d+) verified, (\d+) errors?")


def digest(raw):
    """Identify exact input bytes or executable bytes."""
    return sha256(raw).hexdigest()


def locate_hints(source, symbols):
    """Locate self-contained, erasable assertions, invariants and decreases clauses."""
    lines = source.splitlines(keepends=True)
    active = None
    index = 0
    while index < len(lines):
        line = lines[index]
        if header := METHOD.match(line):
            active = symbols.get(header[1])
        elif line.startswith("}"):
            active = None
        hint = HINT.match(line)
        if active and hint:
            start = index
            if hint[1] == "assert":
                while ";" not in lines[index]:
                    index += 1
                assert lines[index].split(";", 1)[1].strip().startswith(("//", "")) and (
                    not lines[index].split(";", 1)[1].strip() or lines[index].split(";", 1)[1].lstrip().startswith("//"))
            end = index + 1
            removed = lines[start:end]
            assert all(row.endswith("\n") for row in removed)
            mutated = "".join([*lines[:start], *("\n" for _ in removed), *lines[end:]])
            yield {"case": active, "kind": hint[1], "line": start + 1, "end_line": end,
                   "text": "".join(removed).strip(), "generated": mutated}
        index += 1


def verifier(dafny, z3, scratch, symbol, source):
    """Preserve raw verifier diagnostics separately from normalized verdict classes."""
    file = scratch / "Cases.dfy"
    file.write_text(source)
    args = [dafny, "verify", *OPTIONS, "--solver-path", z3, "--filter-symbol", f"{symbol}.", file.name]
    try:
        process = subprocess.run(args, cwd=scratch, text=True, capture_output=True, timeout=75)
    except subprocess.TimeoutExpired as failure:
        logged = ((failure.stdout or b"") + (failure.stderr or b"")).decode()
        return {"exit": None, "verified": None, "errors": None, "verdict": "incomplete-process-deadline",
                "diagnostics": logged.strip().splitlines(), "source_sha256": digest(file.read_bytes())}
    log = process.stdout + process.stderr
    totals = TOTAL.search(log)
    assert totals and process.returncode in (0, 4), log
    units, errors = map(int, totals.groups())
    if INCOMPLETE.search(log):
        verdict = "incomplete-verifier"
    elif process.returncode == 0 and errors == 0 and units > 0:
        verdict = "verified"
    else:
        assert process.returncode == 4 and errors > 0, log
        verdict = "unproved-obligation"
    diagnostics = log.strip().splitlines()
    return {"exit": process.returncode, "verified": units, "errors": errors, "verdict": verdict,
            "source_sha256": digest(file.read_bytes()), "diagnostics": diagnostics}


def issues(row):
    """Summarize stable error locations while retaining full diagnostic wording."""
    return [{"line": int(found[1]), "column": int(found[2]), "message": found[3]}
            for line in row["diagnostics"] if (found := DIAG.match(line))]


def profile(dafny, z3, version, source, fixtures, hints, expected):
    """Check the unchanged and faulty profiles and every single-hint deletion."""
    results = []
    with TemporaryDirectory(prefix="llmlang-dafny-guidance-") as folder:
        scratch = Path(folder)
        for case, (symbol, old, new) in fixtures.items():
            assert source.count(old) == 1
            for label, body in (("reference", source), ("fault", source.replace(old, new))):
                result = verifier(dafny, z3, scratch, symbol, body)
                baseline = expected[version, case, label]
                assert {key: result[key] for key in baseline if key in result} == {
                    key: baseline[key] for key in result if key in baseline
                }, (version, case, label, result["diagnostics"])
                result["issues"] = issues(result)
                results.append({"case": case, "variant": label, **result})
        for entry in hints:
            case = entry["case"]
            result = verifier(dafny, z3, scratch, fixtures[case][0], entry["generated"])
            result["issues"] = issues(result)
            hint = {key: value for key, value in entry.items() if key != "generated"}
            results.append(hint | {"variant": "single-hint-deletion", **result})
    return version, results


def main():
    """Verify exact tools and replay a deterministic source edit grid."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("dafny", type=lambda value: Path(value).resolve(strict=True))
    args = parser.parse_args()
    ledger = CORPUS / "evidence.json"
    archive = json.loads(ledger.read_bytes())
    da = args.dafny
    assert digest(da.read_bytes()) == archive["dafny"]["sha256"]
    for assembly, expected in archive["dafny"]["assemblies"].items():
        assert digest((da.parent / assembly).read_bytes()) == expected
    solvers = {version: da.parent / "z3" / "bin" / f"z3-{version}" for version in SOLVERS}
    assert [digest(path.read_bytes()) for path in solvers.values()] == [record["sha256"] for record in archive["solvers"]]
    source_path = CORPUS / "Cases.dfy"
    assert digest(source_path.read_bytes()) == archive["sources"]["Cases.dfy"]
    source = source_path.read_text()
    symbols = {data[0]: case for case, data in archive["fault_definitions"].items()}
    hints = list(locate_hints(source, symbols))
    assert Counter(row["case"] for row in hints) == {"P01": 4, "P02": 6, "P03": 13, "P05": 1}
    expected = {(row["solver"], row["case"], row["variant"]): row for row in archive["observations"]}
    with ThreadPoolExecutor(max_workers=len(SOLVERS)) as executor:
        jobs = [executor.submit(profile, da, path, version, source, archive["fault_definitions"], hints, expected)
                for version, path in solvers.items()]
        results = dict(job.result() for job in jobs)
    print(json.dumps({
        "python": platform.python_version(), "options": OPTIONS, "process_deadline_seconds": 75,
        "dafny": archive["dafny"], "solvers": archive["solvers"], "outcomes": results,
        "sources_sha256": {name: digest(path.read_bytes()) for name, path in
                            (("run.py", Path(__file__)), ("Cases.dfy", source_path), ("acceptance.json", ledger))},
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
