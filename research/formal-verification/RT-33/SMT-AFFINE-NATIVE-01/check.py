"""Check one unchanged Lean certificate implementation through kernel and native artifacts."""

import argparse
import gzip
from hashlib import file_digest, sha256
import json
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_bytes())
LEAN_SHA = "db7f559d05795e7af52e42bc966c90240a39dcb9712161c54c97afa546e20c00"
CHECKER_SHA = "fffe22058cb00d213f117442e53f506c27cb6f1089215e29078a4a448d7d391a"
PERMITTED = {"propext", "Classical.choice", "Quot.sound"}


def require(condition, diagnostic):
    if not condition:
        raise AssertionError(diagnostic)


def digest(path):
    with path.open("rb") as source:
        return file_digest(source, "sha256").hexdigest()


def inspect_case(name, record):
    query = json.loads(record["expected_query"])
    wire = json.loads(record["certificate_wire"])
    subject = wire["subject"]
    weights = wire["weights"]
    require(wire["rule"] == "nonnegative-combination/v1", f"{name}: unknown evidence rule")
    totals = [sum(weight * row[column] for weight, row in zip(weights, query["rows"]))
              for column in range(3)]
    checks = {"exact_subject": query == subject, "satisfiability": query["polarity"] == "satisfiability",
              "one_nonnegative_weight_per_row": len(weights) == len(query["rows"]) and min(weights, default=0) >= 0,
              "zero_variable_columns": totals[:2] == [0, 0], "strictly_negative_upper": totals[2] < 0}
    admit = all(checks.values())
    require(admit == (name in PLAN["expected_acceptances"]) == (record["disposition"] == "checked_unsat"),
            f"{name}: independent and historical decisions differ")
    return {"name": name, "query": query, "certificate": wire,
            "independent_checks": checks, "column_sums_pairing_available_rows": totals, "expected": admit}


def lean_query(record):
    require(record["profile"] == "non-strict-two-real-variables/v1", "unexpected archived profile")
    require(re.fullmatch(r"[-a-z]+", record["context"]), "unexpected archived context syntax")
    require(record["polarity"] in {"satisfiability", "other"}, "unexpected archived polarity")
    rows = ", ".join("⟨" + ", ".join(map(str, row)) + "⟩" for row in record["rows"])
    return f'⟨"{record["context"]}", .{record["polarity"]}, [{rows}]⟩'


def exercise(cases):
    records = []
    for case in cases:
        wire = case["certificate"]
        certificate = f'⟨{lean_query(wire["subject"])}, {wire["weights"]}⟩'
        records.append(f'  ⟨{lean_query(case["query"])}, {certificate}⟩')
    fixture = ",\n".join(records)
    decisions = ", ".join(str(case["expected"]).lower() for case in cases)
    return f"""import LinearCertificate

open LinearCertificate

def fixture : List (Query × Certificate) := [
{fixture}
]

def observations : List Bool := fixture.map (fun entry => check entry.1 entry.2)

theorem fixture_agreement : observations = [{decisions}] := by decide

#print axioms fixture_agreement
#print axioms LinearCertificate.sound
#print axioms LinearCertificate.exact_binding

def main : IO Unit :=
  fixture.forM (fun entry => IO.println (check entry.1 entry.2))
"""


def acquire(root):
    pins = (PLAN["source"], PLAN["fixture"], PLAN["prior_qualification"])
    hashes = {}
    for relative in pins:
        archive = subprocess.check_output(["git", "-C", root, "show", f'{PLAN["baseline"]}:{relative}'])
        current = (root / relative).read_bytes()
        require(archive == current, f"current input differs from baseline: {relative}")
        hashes[relative] = sha256(archive).hexdigest()
    require(hashes[PLAN["source"]] == CHECKER_SHA, "historically qualified source changed")
    qualification = json.loads((root / PLAN["prior_qualification"]).read_bytes())
    return hashes, qualification


def validated_executable(tool, root, runtime, optimize, cases, cc, readelf):
    executable = root / f"runtime-{optimize}"
    command = [cc, f"-{optimize}", f"-I{tool / 'include'}", "-o", executable,
               "LinearCertificate.c", "Exercise.c", f"-L{runtime}", "-lleanshared"]
    subprocess.run(command, cwd=root, check=True, timeout=30)
    symbols = subprocess.check_output([readelf, "-Ws", executable], text=True)
    elf = subprocess.check_output([readelf, "-h", executable], text=True)
    dynamic = subprocess.check_output([readelf, "-d", executable], text=True)
    selected = [line.split()[-1] for line in symbols.splitlines() if "LinearCertificate_check" in line]
    needed = re.findall(r"Shared library: \[([^]]+)\]", dynamic)
    require("l_LinearCertificate_check" in selected, "checker symbol absent")
    require("Advanced Micro Devices X86-64" in elf and "libleanshared.so" in needed, "artifact is outside native profile")
    env = dict(os.environ, LD_LIBRARY_PATH=str(runtime), LC_ALL="C")
    loader = Path("/lib64/ld-linux-x86-64.so.2")
    mappings = subprocess.check_output([loader, "--list", executable], env=env, text=True)
    libraries = {}
    for line in mappings.splitlines():
        if (match := re.search(r"([^\s]+) => (/[^(]+)\s+\(", line)):
            libraries[match[1]] = digest(Path(match[2].strip()))
    require(libraries["libleanshared.so"] == digest(runtime / "libleanshared.so"), "wrong Lean runtime resolved")
    stdout = subprocess.check_output([executable], env=env, cwd=root, text=True, timeout=10)
    actual = stdout.splitlines()
    expected = ["true" if case["expected"] else "false" for case in cases]
    require(actual == expected, f"{optimize}: native decisions differ")
    return {"compile_args": [cc.name, f"-{optimize}", "-I<Lean prefix>/include", "-o", executable.name,
                             "LinearCertificate.c", "Exercise.c", "-L<Lean prefix>/lib/lean", "-lleanshared"],
            "elf_sha256": digest(executable), "elf_bytes": executable.stat().st_size, "dynamic_needed": needed,
            "checker_symbol": "l_LinearCertificate_check", "resolved_library_digests": libraries,
            "observations": dict(zip((case["name"] for case in cases), actual, strict=True))}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("checkout", type=Path)
    parser.add_argument("lean_prefix", type=Path)
    parser.add_argument("--archive", type=Path)
    args = parser.parse_args()
    checkout = args.checkout.resolve()
    tool = args.lean_prefix.resolve()
    lean = tool / "bin/lean"
    cc, readelf = (Path(shutil.which(name)) for name in ("cc", "readelf"))
    require(digest(lean) == LEAN_SHA, "wrong Lean compiler release")
    hashes, qualification = acquire(checkout)
    raw = json.loads((checkout / PLAN["fixture"]).read_bytes())["case_results"]
    require(raw["direct"] == qualification["exact_prior_case"], "prior theorem qualification subject changed")
    typed_roster = [key for key, row in raw.items() if row["disposition"] in {"checked_unsat", "refused_checker"}]
    require(sorted(typed_roster) == PLAN["cases"], "typed roster differs from registration")
    cases = [inspect_case(name, raw[name]) for name in PLAN["cases"]]
    with TemporaryDirectory(prefix="llmlang-affine-artifact-") as tmp:
        root = Path(tmp)
        (root / "LinearCertificate.lean").write_bytes((checkout / PLAN["source"]).read_bytes())
        (root / "Exercise.lean").write_text(exercise(cases))
        env = dict(os.environ, LEAN_PATH=str(root), LC_ALL="C")
        builds = {}
        for module in ("LinearCertificate", "Exercise"):
            result = subprocess.run([lean, "-o", f"{module}.olean", "-c", f"{module}.c", f"{module}.lean"],
                                    cwd=root, env=env, capture_output=True, text=True, check=True, timeout=30)
            require(not result.stderr, f"{module}: production output included errors")
            axioms = set(re.findall(r"(?:depends on axioms: )\[([^]]*)\]", result.stdout))
            found = {item.strip() for group in axioms for item in group.split(",") if item.strip()}
            require(found <= PERMITTED and "sorryAx" not in result.stdout, f"{module}: axiom boundary")
            builds[module] = {"axiom_output": result.stdout,
                              "sha256": {suffix: digest(root / f"{module}.{suffix}")
                                         for suffix in ("lean", "olean", "c")}}
        require("fixture_agreement" in builds["Exercise"]["axiom_output"], "missing finite kernel check")
        prior_module = qualification["built_modules"]["LinearCertificate"]
        require(builds["LinearCertificate"]["sha256"]["olean"] == prior_module["olean_sha256"],
                "rebuilt checker module differs from the kernel export fixture")
        emitted = (root / "Exercise.c").read_text()
        require(re.search(r" = l_LinearCertificate_check\(", emitted) is not None,
                "generated executable path does not call the checked symbol")
        changed = exercise(cases).replace("theorem fixture_agreement : observations = [false",
                                          "theorem fixture_agreement : observations = [true", 1)
        require(changed != exercise(cases), "negative control replacement failed")
        (root / "Negative.lean").write_text(changed)
        negative = subprocess.run([lean, "Negative.lean"], cwd=root, env=env, capture_output=True, text=True,
                                  timeout=30)
        require(negative.returncode != 0 and "fixture_agreement" in negative.stdout, "false fixture proof accepted")
        runtime = tool / "lib/lean"
        native = {opt: validated_executable(tool, root, runtime, opt, cases, cc, readelf) for opt in ("O0", "O2")}
        if args.archive:
            args.archive.mkdir(exist_ok=True)
            shutil.copyfile(root / "Exercise.lean", args.archive / "Exercise.lean")
            for name in ("Exercise.c", "LinearCertificate.c"):
                raw = (root / name).read_bytes()
                (args.archive / (name + ".gz")).write_bytes(gzip.compress(raw, mtime=0))
        observed = {"baseline": PLAN["baseline"], "inputs": hashes, "cases": cases, "kernel_builds": builds,
                    "negative_kernel_exit": negative.returncode, "native": native, "python": platform.python_version(),
                    "tools_sha256": {name: digest(binary) for name, binary in
                                     (("lean", lean), ("cc", cc), ("readelf", readelf),
                                      ("loader", Path("/lib64/ld-linux-x86-64.so.2")))},
                    "runner_sha256": digest(Path(__file__)), "protocol_sha256": digest(HERE / "protocol.json")}
    print(json.dumps(observed, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
