#!/usr/bin/env python3
"""Independently replay bounded archive, parser and query observations."""

import argparse
from base64 import b64encode
from fractions import Fraction
from hashlib import file_digest, sha1, sha256, sha512
import json
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory
from xml.etree import ElementTree
from zipfile import ZipFile

PIN = "f7848a551848d90c0a0545075fd34c8a88347fbc"
BASE = "research/formal-verification/RT-33"
BOOGIE = "BOOGIE-NUGET-355-01"
PAIRED = "NATIVE-VCG-PAIRED-01"
WHY3 = "VCG-WHY3-DIFFERENTIAL-01"
VERIT = "VERIT-ARTIFACT-AVAILABILITY-01"
SUDOKU = "SMT-LIB-SUBMISSIONS-SUDOKU-01"


def require(condition, reason):
    """Reject an unsupported fixture, missing pin or inconsistent observation."""
    if not condition:
        raise SystemExit(f"Verification evidence mismatch: {reason}")


def identity(data):
    """Identify input or output bytes with SHA-256."""
    return sha256(data).hexdigest()


def git(*arguments):
    """Read immutable repository objects."""
    return subprocess.check_output(["git", *arguments])


def read(relative, pinned_blobs, revision=PIN):
    """Read and retain the exact blob ID and byte digest at its revision."""
    path = f"{BASE}/{relative}"
    addressed = f"{revision}:{path}"
    data = git("show", addressed)
    pinned_blobs[addressed] = {"blob": git("rev-parse", addressed).decode().strip(),
                              "sha256": identity(data), "bytes": len(data)}
    return data


def tool(path, expected):
    """Accept a tool for replay only when its exact byte pin matches."""
    with path.open("rb") as source:
        require(file_digest(source, "sha256").hexdigest() == expected, f"tool identity: {path.name}")
    return path.resolve()


def run(binary, arguments, directory, wire=None):
    """Run a pinned bounded check with deterministic locale and a timeout."""
    result = subprocess.run([binary, *arguments], cwd=directory, input=wire,
                            capture_output=True, text=True, timeout=25, check=False,
                            env={"LC_ALL": "C", "PATH": "/usr/bin:/bin"})
    return {"exit": result.returncode, "stdout": result.stdout, "stderr": result.stderr}


def package_check(package, installed_shim, archived):
    """Verify official ZIP contents and the matching local store independently of NuGet APIs."""
    data = package.read_bytes()
    expected = archived["package"]
    raw_sha512 = b64encode(sha512(data).digest()).decode()
    require((len(data), identity(data), raw_sha512) ==
            (expected["size_bytes"], expected["sha256"], expected["nuget_http_x_ms_meta_sha512"]),
            "archive byte identity")
    shim = tool(installed_shim, archived["tools_sha256"]["boogie"])
    store = shim.parent / ".store/boogie/3.5.5/boogie/3.5.5"
    require(all((store / name).read_bytes() == data for name in ("Boogie.nupkg", "boogie.3.5.5.nupkg")),
            "local store archive equivalence")
    with ZipFile(package) as archive:
        names = archive.namelist()
        require(len(names) == len(set(names)) == 54 and archive.testzip() is None, "complete ZIP")
        contents = {name: archive.read(name) for name in names if name.startswith("tools/")}
        actual_payload = {name: {"bytes": len(value), "sha256": identity(value)} for name, value in contents.items()}
        require(len(actual_payload) == 48 and actual_payload == expected["matching_local_tool_members"],
                "complete archived payload roster")
        local_names = {path.relative_to(store).as_posix() for path in (store / "tools").rglob("*") if path.is_file()}
        require(local_names == contents.keys() and
                all(value == (store / name).read_bytes() for name, value in contents.items()),
                "byte identity of actual installed members")
        nuspec = archive.read("Boogie.nuspec")
        require((store / "Boogie.nuspec").read_bytes() == nuspec and
                identity(nuspec) == expected["nuspec_sha256"], "package manifest")
        meta = ElementTree.fromstring(nuspec).find("{*}metadata")
        require((meta.findtext("{*}id"), meta.findtext("{*}version"), meta.find("{*}repository").attrib)
                == ("Boogie", "3.5.5", expected["nuspec_repository"]), "version and repository declaration")
        setting = ElementTree.fromstring(contents["tools/net8.0/any/DotnetToolSettings.xml"])
        command = setting.find("./Commands/Command").attrib
        require(command == expected["declared_tool_command"], "managed entrypoint")
        signature = identity(archive.read(".signature.p7s"))
        require(signature == expected["embedded_signature_sha256"], "embedded signature attachment")

    hashes = archived["nuget_content_hash"]
    values = {raw_sha512, hashes["sdk_content_hash_base64"], hashes["local_sha512_sidecar_base64"]}
    require(len(values) == 3, "raw archive, SDK content and sidecar identifiers have different bytes")
    warnings = archived["signature_verification"]["warnings"]
    require(archived["signature_verification"]["revocation_disposition"] == "unconfirmed" and
            all(any(code in warning for warning in warnings) for code in ("NU3018", "NU3028")),
            "historical signature observation retains unresolved revocation")
    return {"bytes": len(data), "sha256": identity(data), "sha512_base64": raw_sha512,
            "members": len(names), "verified_payload_members": len(contents), "entrypoint": command["EntryPoint"],
            "declared_source": expected["nuspec_repository"], "embedded_signature_sha256": signature,
            "historical_revocation_warnings": warnings, "distinct_recorded_hash_values": len(values)}


def named_replay(archived, z3, pinned, directory):
    """Cross-link six exact Boogie source files, then replay their archived first SMT queries."""
    source = archived["source_revision"]
    data = {label: read(f"{name}/evidence.json", pinned, source)
            for label, name in (("paired", PAIRED), ("why3_differential", WHY3))}
    require({key: identity(value) for key, value in data.items()} == archived["archived_receipts_sha256"],
            "historical paired and differential receipt pins")
    paired, why3 = (json.loads(data[label]) for label in ("paired", "why3_differential"))
    names = set(why3["cases"]) - {"division_reference"}
    require(len(names) == 6 and names == set(archived["named_obligations"]) and
            "routes" not in why3["cases"]["division_reference"], "matched cohort")
    rows = {}
    for label in sorted(names):
        file = read(f"{PAIRED}/generated/{label}.bpl", pinned, source)
        legacy = paired["subjects"][label]["legacy"]
        differential = why3["cases"][label]
        newest = archived["named_obligations"][label]
        goal, = re.findall(rb"(?m)^procedure (body_function_[a-f0-9]+)\(", file)
        query = newest["first_query"]
        require(identity(file) == legacy["boogie_sha256"] == differential["exact_boogie_sha256"]
                == newest["input_sha256"], (label, "source pin"))
        require(goal.decode() == differential["body_goal"] == newest["goal"] and
                f"(set-info :boogie-vc-id {goal.decode()})" in query, (label, "named input identity"))
        require(identity(query.encode()) == newest["first_query_sha256"] and query.count("(check-sat)") == 1,
                (label, "exact first query"))
        verdict = "unsat" if legacy["published"] else "sat"
        run_result = run(z3, ["-in", "-smt2"], directory, query)
        require(run_result == {"exit": 0, "stdout": verdict + "\n", "stderr": ""} and
                newest["query_replay"]["status"] == verdict and
                newest["both_routes"]["counts"] == ([1, 0] if verdict == "unsat" else [0, 1]),
                (label, "query result and named coverage"))
        rows[label] = {"new_z3_replay": run_result, "query_sha256": newest["first_query_sha256"],
                       "goal": goal.decode(), "boogie_input_sha256": identity(file)}
    missing = archived["absent_name_control"]
    require(missing["exit"] == 0 and missing["counts"] == [0, 0], "zero exit is insufficient named coverage")
    return {"cases": rows, "archived_missing_name": missing}


def verit_replay(archived, pins, carcara, pinned, directory):
    """Reconstruct query identities and rerun only the pinned checker on archived proof bytes."""
    fixture = read(f"{VERIT}/named-affine.smt2", pinned)
    lower = b"(>= amount 2.0)"
    require(fixture.count(lower) == 1 and fixture.count(b"(<= amount 1.0)") == 1, "exact LRA bounds")
    require(Fraction(2) > Fraction(1) and Fraction(0) <= Fraction(1, 2) <= Fraction(1),
            "independent LRA bounds and rational witness")
    lowers = fixture.replace(lower, b"(>= amount 0.0)")
    lines = fixture.splitlines(keepends=True)
    require(lines[0] == b"(set-option :produce-proofs true)\n" and lines[1] == b"(set-logic QF_LRA)\n",
            "producer control command order")
    late = b"".join([lines[1], lines[0], *lines[2:]])
    cases = archived["smoke"]["cases"]
    require(set(cases) == {"unsat-0", "unsat-1", "unsat-2", "sat-2", "late-option-2"}, "archived solver cases")
    require(identity(lowers) == cases["sat-2"]["query_sha256"] and
            identity(late) == cases["late-option-2"]["query_sha256"], "control query identities")
    require(cases["sat-2"]["solver"] == {"exit": 0, "stdout": "sat\n", "stderr": ""} and
            cases["sat-2"]["output"]["text"] == "Formula is Satisfiable\n", "clean SAT witness case")
    require(cases["late-option-2"]["solver"] ==
            {"exit": 255, "stdout": "", "stderr": '(error "set-logic already issued")\n'} and
            cases["late-option-2"]["output"] is None, "producer failure with absent proof")
    require(cases["unsat-1"]["output"] == cases["unsat-2"]["output"] != cases["unsat-0"]["output"],
            "mode equivalence only within one exact query")
    checked = {}
    (directory / "named-affine.smt2").write_bytes(fixture)
    for mode in range(3):
        name = f"unsat-{mode}"
        case = cases[name]
        require(case["query_sha256"] == identity(fixture) and
                case["solver"] == {"exit": 0, "stdout": "unsat\n", "stderr": ""}, name)
        proof = case["output"]["text"].encode()
        require(case["output"]["sha256"] == identity(proof), (name, "proof byte identity"))
        filename = f"{name}.proof"
        (directory / filename).write_bytes(proof)
        result = run(carcara, ["check", filename, "named-affine.smt2"], directory)
        require(result == case["carcara"] and result["exit"] == 1 and
                result["stdout"] == "invalid\n" and "unexpected token" in result["stderr"], name)
        checked[name] = {"proof_sha256": identity(proof), "new_carcara_replay": result}
    return {"retained_cases": len(cases), "rational_control_witness": "1/2",
            "producer_release": archived["smoke"]["verit_version"]["stdout"].strip(),
            "archived_component_manifest_sha256": pins["artifact"]["manifest_sha256"],
            "archived_component_executable_sha256": pins["artifact"]["executable"]["sha256"],
            "checked_archived_proofs": checked}


def sexpressions(data):
    """Parse the narrow S-expression syntax present in these complete published fixtures."""
    atoms = re.findall(r'\|[^|]*\||"[^"]*"|[()]|[^()\s]+', data.decode("ascii"))
    outer = []
    stack = [outer]
    for atom in atoms:
        if atom == "(":
            subtree = []
            stack[-1].append(subtree)
            stack.append(subtree)
        elif atom == ")":
            require(len(stack) > 1, "excess closing parenthesis")
            stack.pop()
        else:
            stack[-1].append(atom)
    require(len(stack) == 1 and all(isinstance(term, list) for term in outer), "complete expressions")
    return outer


def evaluate(expr, model):
    """Evaluate only the affine and propositional operators used in the Sudoku cohort."""
    if isinstance(expr, str):
        return int(expr) if re.fullmatch(r"[0-9]+", expr) else model[expr]
    op, *args = expr
    values = [evaluate(arg, model) for arg in args]
    if op == "and":
        return all(values)
    if op == "not":
        value, = values
        return not value
    if op == "+":
        return sum(values)
    left, right = values
    if op == "<=":
        return left <= right
    if op == ">=":
        return left >= right
    if op == "=":
        return left == right
    require(False, ("unsupported affine operator", op))


def independent_models(data):
    """Derive and enumerate the complete domain induced by the fixed affine base."""
    declarations = set()
    terms = []
    for command in sexpressions(data):
        op, *args = command
        if op == "declare-const":
            name, sort = args
            require(sort == "Int" and name not in declarations, ("declaration", args))
            declarations.add(name)
        elif op == "assert":
            term, = args
            terms.append(term)
        else:
            require(op in {"set-logic", "set-info", "check-sat", "exit"}, ("unsupported command", op))
    cells, columns, rows, board, total = ("Cells_0_0", "Columns_0_0", "Rows_0_0", "Board_0_0_0", "a1")
    require(declarations == {cells, columns, rows, board, total}, "complete variable set")
    constraints = [["=", total, "1"], ["=", total, ["+", board, cells]],
                   [">=", board, "0"], [">=", cells, "0"], ["=", columns, cells], ["=", rows, cells]]
    require(all(term in terms for term in constraints), "premises for completeness of the two candidates")
    # Nonnegative board and cells sum to one over Int, so they are (1,0) or (0,1).
    candidates = [{cells: value, columns: value, rows: value, board: 1 - value, total: 1} for value in (0, 1)]
    return [candidate for candidate in candidates if all(evaluate(term, candidate) for term in terms)]


def sudoku_replay(archived, z3, cvc5, lean, pinned, directory):
    """Freshly replay the frozen benchmark scripts and test the metadata-only distinction."""
    query = {name: read(f"{SUDOKU}/{name}.smt2", pinned) for name in ("RC-02", "RC-04", "RF-03")}
    guard = b"(not (<= 2 Cells_0_0))"
    require(query["RC-02"].count(guard) == 1, "known operand-swap site")
    query["SWAPPED-RC-02"] = query["RC-02"].replace(guard, b"(not (<= Cells_0_0 2))")
    oracle = read(f"{SUDOKU}/Oracle.lean", pinned)
    require(identity(oracle) == archived["oracle"]["sha256"], "exact Lean oracle source")
    (directory / "Oracle.lean").write_bytes(oracle)
    lean_run = run(lean, ["Oracle.lean"], directory)
    require(lean_run | {"args": ["Oracle.lean"]} == archived["oracle"]["lean"], "archived four Lean observations")
    rows = {}
    for case, data in query.items():
        row = archived["cases"][case]
        require(identity(data) == row["sha256"], (case, "exact source sha256"))
        if case != "SWAPPED-RC-02":
            require(row["git_blob"] == sha1(f"blob {len(data)}\0".encode() + data).hexdigest(),
                    (case, "upstream submission Git blob"))
        declared, = re.findall(rb"\(set-info :status (sat|unsat)\)", data)
        require(declared.decode() == row["declared_status"], (case, "original status metadata"))
        models = independent_models(data)
        label = "sat" if models else "unsat"
        require(label == row["oracle_status"], (case, "independent finite domain label"))
        filename = f"{case}.smt2"
        (directory / filename).write_bytes(data)
        for name, binary in (("z3", z3), ("cvc5", cvc5)):
            call = dict(row[name])
            args = call.pop("args")
            require(run(binary, args, directory) == call and call["exit"] == int(case == "SWAPPED-RC-02"),
                    (case, name, "replayed exact process result"))
        rows[case] = {"label": label, "models": models, "declared_status": row["declared_status"],
                      "process_exits": {name: row[name]["exit"] for name in ("z3", "cvc5")}}
    original = query["SWAPPED-RC-02"]
    require(original.count(b"(set-info :status sat)") == 1, "metadata control site")
    corrected = original.replace(b"(set-info :status sat)", b"(set-info :status unsat)")
    require(identity(corrected) != identity(original) and independent_models(corrected) == [],
            "metadata edit changes exact bytes without changing models")
    (directory / "corrected.smt2").write_bytes(corrected)
    clean = {
        "z3": run(z3, ["-smt2", "corrected.smt2"], directory),
        "cvc5": run(cvc5, ["--lang", "smt2", "corrected.smt2"], directory),
    }
    require(all(call == {"exit": 0, "stdout": "unsat\n", "stderr": ""} for call in clean.values()),
            "corrected metadata process accepts")
    return {"cases": rows, "lean": lean_run, "metadata_only_control_sha256": identity(corrected),
            "metadata_only_control_replays": clean}


def check(options):
    """Bind package and replay tools and emit the combined evidence."""
    pinned = {}
    source = {study: json.loads(read(f"{study}/evidence.json", pinned)) for study in (BOOGIE, VERIT, SUDOKU)}
    pins = json.loads(read(f"{VERIT}/pins.json", pinned))
    legacy_z3_pin = source[BOOGIE]["tools_sha256"]["z3"]
    sudoku_tool_pins = {label: row["sha256"] for label, row in source[SUDOKU]["tools"].items()}
    checked_tools = {
        "legacy_z3": tool(options.boogie_z3, legacy_z3_pin),
        "sudoku_z3": tool(options.sudoku_z3, sudoku_tool_pins["z3"]),
        "cvc5": tool(options.cvc5, sudoku_tool_pins["cvc5"]),
        "lean": tool(options.lean, sudoku_tool_pins["lean"]),
        "carcara": tool(options.carcara, pins["carcara_sha256"]),
    }
    require(legacy_z3_pin != sudoku_tool_pins["z3"], "same nominal Z3 version is not the same exact pin")
    pin_mutations = 0
    for wrong, expected in ((checked_tools["legacy_z3"], sudoku_tool_pins["z3"]),
                            (checked_tools["sudoku_z3"], legacy_z3_pin)):
        try:
            tool(wrong, expected)
        except SystemExit:
            pin_mutations += 1
    require(pin_mutations == 2, "solver binary swaps must be refused")
    package = package_check(options.package, options.boogie, source[BOOGIE])
    with TemporaryDirectory(prefix="llmlang-external-claim-check-") as work:
        directory = Path(work)
        named = named_replay(source[BOOGIE], checked_tools["legacy_z3"], pinned, directory)
        verit = verit_replay(source[VERIT], pins, checked_tools["carcara"], pinned, directory)
        sudoku = sudoku_replay(source[SUDOKU], checked_tools["sudoku_z3"], checked_tools["cvc5"],
                               checked_tools["lean"], pinned, directory)
    return {"schema": "llmlang.rt00.latest-external-verification.v1", "checkpoint": PIN,
            "git_inputs": pinned, "boogie_archive": package, "named_boogie_queries": named,
            "historical_verit": verit, "sudoku": sudoku, "refused_z3_pin_swaps": pin_mutations}


def main():
    """Run the scoped checks and verify or emit the deterministic receipt."""
    parser = argparse.ArgumentParser(description=__doc__)
    for option in ("package", "boogie", "boogie-z3", "sudoku-z3", "cvc5", "lean", "carcara"):
        parser.add_argument(f"--{option}", required=True, type=Path)
    parser.add_argument("--verify", type=Path)
    options = parser.parse_args()
    rendered = json.dumps(check(options), indent=2, ensure_ascii=False, sort_keys=True) + "\n"
    if options.verify:
        require(options.verify.read_text(encoding="utf-8") == rendered, "reproduced receipt bytes")
    else:
        print(rendered, end="")


if __name__ == "__main__":
    main()
