"""Replay one closed Alethe scope and qualify its independently proved Boolean query."""

from argparse import ArgumentParser
from hashlib import file_digest, sha256
import json
from pathlib import Path
import platform
import re
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
SHA256 = {
    "carcara": "37fa4204911ea77c9a450fd4585cf9c434fc479b4b7cb572fae496102e6c9773",
    "z3": "3b5dbf33ebb007cf538e813e0503197412c3977ff7cf3d6bebb88362e69c2dbc",
    "lean": "db7f559d05795e7af52e42bc966c90240a39dcb9712161c54c97afa546e20c00",
    "leanexport": "8298d4412a1f8986b5dbfd1d9925211778d8d320fc47b72040c8fdfdd5b603d5",
    "nanoda_bin": "8241c5e6baa29490aa118d382f97961b208ae730fdb96545c2abed74c9ece5a8",
}
CONFIG = {
    "use_stdin": True,
    "unpermitted_axiom_hard_error": True,
    "permitted_axioms": ["Classical.choice", "Quot.sound", "propext"],
    "nat_extension": True,
    "string_extension": True,
    "print_success_message": True,
}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def digest(data):
    return sha256(data).hexdigest()


def output(result):
    return {"exit": result.returncode, "stdout": result.stdout.decode(),
            "stderr": result.stderr.decode()}


def fixed_annotation(proof):
    """Check one explicitly declared local grant in the fixture's sole anchor."""
    local_pattern = re.compile(r"\(assume ([A-Za-z]+) granted\)")
    close_pattern = re.compile(
        r"\(step withGrant \(cl \(not granted\) audited\) :rule subproof :discharge \(([A-Za-z]+)\)\)"
    )
    _, anchor, inside = proof.partition("(anchor :step withGrant)\n")
    body = inside.splitlines()
    if not anchor or len(body) != 5:
        return False
    local = local_pattern.fullmatch(body[0])
    close = close_pattern.fullmatch(body[2])
    return local is not None and close is not None and local[1] == close[1]


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("carcara", type=Path)
    parser.add_argument("z3", type=Path)
    parser.add_argument("lean_bin", type=Path)
    args = parser.parse_args()
    binary = {"carcara": args.carcara.resolve(), "z3": args.z3.resolve()}
    for tool in ("lean", "leanexport", "nanoda_bin"):
        binary[tool] = args.lean_bin.resolve() / tool
    for tool, path in binary.items():
        with path.open("rb") as source:
            require(file_digest(source, "sha256").hexdigest() == SHA256[tool],
                    f"unexpected {tool} executable")

    query = (HERE / "contract.smt2").read_bytes().decode("ascii")
    trace = (HERE / "contract.alethe").read_bytes().decode("ascii")
    statement = (HERE / "Scope.lean").read_bytes()
    require(digest(query.encode()) == "b7dc4fbd3cbf28b9a6384a8de3d75d3bf7a7d9270ff6fc4c325581bcb6d77fda"
            and digest(trace.encode()) ==
            "5b2b48d1aff02892921afe6be13060c01382484c3af4f57df616b93a35f78b32",
            "unexpected fixed input bytes")
    controls = {
        "original": (query, trace, "checked_with_named_discharge"),
        "renamed_local": (query, trace.replace("localGrant", "grantedHere"),
                          "checked_with_named_discharge"),
        "wrong_named_discharge": (query, trace.replace(":discharge (localGrant)",
                                                       ":discharge (grant)"),
                                  "named_discharge_mismatch"),
        "omitted_annotation": (query, trace.replace(" :discharge (localGrant)", ""),
                               "named_discharge_mismatch"),
        "escaped_inner_step": (query, trace.replace("(audit noAudit)", "(localAudit noAudit)"),
                               "checker_refusal"),
        "omitted_guard_literal": (query, trace.replace("(step withGrant (cl (not granted) audited)",
                                                       "(step withGrant (cl audited)"),
                                  "checker_refusal"),
        "missing_global_premise": (query.replace("(assert granted)\n", ""), trace, "checker_refusal"),
    }
    diagnostics = {
        "escaped_inner_step": "step id 'localAudit' is not defined",
        "omitted_guard_literal": "expected 2 terms in clause, got 1",
        "missing_global_premise": "could not match term to any of the original problem premises",
    }
    cases = {}
    roots = {
        "AletheScope.exact_query": "depends on axioms: [propext]",
        "AletheScope.dropped_global_grant": "does not depend on any axioms",
    }

    with TemporaryDirectory(prefix="llmlang-alethe-anchor-") as directory:
        work = Path(directory)
        env = {"PATH": f"{args.lean_bin.resolve()}:/usr/bin:/bin", "LEAN_PATH": directory,
               "LC_ALL": "C"}

        def run(tool, arguments, data=None):
            return subprocess.run([binary[tool], *arguments], cwd=work, env=env, input=data,
                                  capture_output=True, timeout=30, check=False)

        for name, (problem, proof, expected) in controls.items():
            (work / "contract.smt2").write_bytes(problem.encode("ascii"))
            (work / "contract.alethe").write_bytes(proof.encode("ascii"))
            checked = output(run("carcara", ["check", "contract.alethe", "contract.smt2"]))
            if checked["exit"] == 0 and checked["stdout"] == "valid\n" and not checked["stderr"]:
                admitted = ("checked_with_named_discharge" if fixed_annotation(proof)
                            else "named_discharge_mismatch")
            else:
                require(checked["exit"] == 1 and checked["stdout"] == "invalid\n"
                        and name in diagnostics and diagnostics[name] in checked["stderr"],
                        f"unexpected checker response for {name}")
                admitted = "checker_refusal"
            require(admitted == expected, f"unexpected disposition for {name}")
            cases[name] = {"query": problem, "query_sha256": digest(problem.encode()),
                           "proof": proof, "proof_sha256": digest(proof.encode()),
                           "checker": checked, "fixed_profile": admitted}
        for name, expected in (("original", "unsat"), ("missing_global_premise", "sat")):
            z3 = output(run("z3", ["-in", "-smt2"], cases[name]["query"].encode()))
            require(z3 == {"exit": 0, "stdout": expected + "\n", "stderr": ""},
                    f"unexpected solver result for {name}")
            cases[name]["z3"] = z3

        (work / "Scope.lean").write_bytes(statement)
        built = output(run("lean", ["-DwarningAsError=true", "-o", "Scope.olean", "Scope.lean"]))
        require(built["exit"] == 0 and not built["stderr"], f"Lean build failed: {built}")
        (work / "strict.json").write_text(json.dumps(CONFIG))
        exported = {}
        for root, axioms in roots.items():
            require(f"'{root}' {axioms}" in built["stdout"], f"unexpected axiom inventory for {root}")
            artifact = run("leanexport", ["Scope", "--", root])
            require(artifact.returncode == 0 and not artifact.stderr
                    and len(artifact.stdout) <= 2097152, f"bad export for {root}")
            checked = output(run("nanoda_bin", ["strict.json"], artifact.stdout))
            require(checked["exit"] == 0 and not checked["stderr"]
                    and "with no typechecker errors" in checked["stdout"], "Nanoda refused artifact")
            exported[root] = {"bytes": len(artifact.stdout), "sha256": digest(artifact.stdout),
                              "metadata": json.loads(artifact.stdout.splitlines()[0])["meta"],
                              "nanoda": checked}
        oracle = {"source_sha256": digest(statement), "olean_sha256":
                  digest((work / "Scope.olean").read_bytes()), "build": built, "exports": exported}
        versions = {tool: output(run(tool, [option]))["stdout"].splitlines()[0]
                    for tool, option in (("carcara", "--version"), ("z3", "--version"),
                                         ("lean", "--version"), ("nanoda_bin", "--help"))}
    print(json.dumps({"python": platform.python_version(), "cases": cases, "lean": oracle,
                      "binary_sha256": SHA256, "versions": versions,
                      "nanoda_config": CONFIG}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
