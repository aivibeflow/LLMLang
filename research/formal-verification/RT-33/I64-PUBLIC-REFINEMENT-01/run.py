"""Check exact production Boogie refinement clauses against independent I64 relations."""

import argparse
from dataclasses import dataclass
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import re
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
WRAPPER = HERE.parent / "SCALAR-BACKEND-CORRESPONDENCE-01/capture-boogie.sh"
PIN = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from mcp_e2e import apply_request, local, read_object, scope, server, shutdown_suite_daemons

N, VALUE, ERROR = "arg_0", "result_value", "result_error"
I64_MIN, I64_MAX = -(2**63), 2**63 - 1
EXACT = "result == n + 1"
WIDER_OUTPUT = "n <= result <= n + 1"
PARTITIONED = "(n < 0 and result == n + 1) or (n >= 0 and result == n + 1)"
STEP = "{ return n + 1; }"
TOKEN = re.compile(r"\s+|[A-Za-z_][A-Za-z_0-9]*|[0-9]+|>=|<=|==|!=|&&|\|\||\S")
OPERATORS = {
    "||": (1, "or"), "&&": (2, "and"), "==": (3, "="), "!=": (3, "distinct"),
    "<=": (4, "<="), ">=": (4, ">="), "<": (4, "<"), ">": (4, ">"),
    "+": (5, "+"), "-": (5, "-"),
}


@dataclass(frozen=True)
class Case:
    """A scoped provider implementation, precondition and postcondition."""

    bounds: tuple[int, int]
    guarantee: str
    body: str
    verdicts: tuple[str, str]
    failure: str | None = None


CASES = {
    "wider_input": Case((-3, 3), EXACT, STEP, ("verified", "verified")),
    "partitioned_guarantee": Case((-3, 3), PARTITIONED, STEP, ("verified", "verified")),
    "narrow_input": Case((-1, 1), EXACT, STEP, ("verified", "error"), "domain"),
    "weaker_guarantee": Case((-3, 3), WIDER_OUTPUT, STEP, ("verified", "error"), "outcome"),
    "wrong_body": Case((-3, 3), EXACT, "{ return n; }", ("error", "verified")),
}


def digest(raw):
    """Bind an exact byte sequence."""
    return sha256(raw).hexdigest()


def integer(number):
    """Use SMT-LIB integer syntax for both signs."""
    return f"(- {-number})" if number < 0 else str(number)


def between(name, lo, hi):
    """Construct a separately specified mathematical interval predicate."""
    return f"(and (<= {integer(lo)} {name}) (<= {name} {integer(hi)}))"


def conjunction(parts):
    """Combine an explicit nonempty list of predicates."""
    assert parts
    return parts[0] if len(parts) == 1 else f"(and {' '.join(parts)})"


class Expressions:
    """Translate only the captured linear Boogie expression grammar to SMT-LIB."""

    def __init__(self, text):
        """Tokenize the complete printed formula, retaining unsupported tokens for rejection."""
        self.tokens = [match[0] for match in TOKEN.finditer(text) if not match[0].isspace()]
        self.position = 0

    def take(self):
        """Consume one token from a complete expression."""
        assert self.position < len(self.tokens)
        token = self.tokens[self.position]
        self.position += 1
        return token

    def expression(self, minimum):
        """Read a prefix operand followed by precedence-ordered binary operations."""
        token = self.take()
        if token == "(":
            left = self.expression(0)
            assert self.take() == ")"
        elif token in ("-", "!"):
            symbol = "-" if token == "-" else "not"
            left = f"({symbol} {self.expression(6)})"
        else:
            assert token.isdecimal() or token in (N, VALUE, ERROR, "true", "false"), token
            left = token
        while self.position < len(self.tokens):
            op = OPERATORS.get(self.tokens[self.position])
            if op is None or op[0] < minimum:
                break
            self.take()
            right = self.expression(op[0] + 1)
            left = f"({op[1]} {left} {right})"
        return left

    def complete(self):
        """Reject any remainder instead of accepting a partial formula."""
        translated = self.expression(0)
        assert self.position == len(self.tokens), self.tokens[self.position:]
        return translated


def clauses(lines, kind):
    """Collect one exact precondition or postcondition family."""
    return [Expressions(line.removeprefix(kind).removesuffix(";").strip()).complete()
            for line in lines if line.startswith(kind)]


def extract(source, check):
    """Bind exact declaration and refinement procedures and refuse unrecognized commands."""
    body_name, refinement_name = (check[role + "_procedure"] for role in ("body", "refinement"))
    required = "required_" + body_name
    headers = re.split(r"^procedure (\w+)\(", source, flags=re.MULTILINE)
    procedures = dict(zip(headers[1::2], headers[2::2], strict=True))
    assert len(procedures) == len(headers[1::2])
    body_signature, *body = procedures[body_name].split("\n{\n", 1)[0].splitlines()
    public_signature, *public = procedures[required].strip().splitlines()
    signature = "arg_0: int) returns (result_value: int, result_error: int)"
    assert body_signature == signature and public_signature == signature + ";"
    header, commands = procedures[refinement_name].strip().split("\n{\n")
    assert header.splitlines()[0] == "arg_0: int)"
    assert commands.splitlines()[-1] == "}"
    lines = commands.splitlines()[:-1]
    assert len(lines) == 8 and lines[:2] == ["  var result_value: int;", "  var result_error: int;"], lines
    assert lines[3] == "  havoc result_value, result_error;"
    assert lines[6] == '  assume {:captureState "refinement_outcome"} true;'
    assert all(line.startswith(("  requires ", "  ensures ")) for line in [*body, *public])
    assert all(line.startswith("  requires ") for line in header.splitlines()[1:])
    prefixes = {
        2: '  assert {:msg "provider strengthens public preconditions"} ',
        4: "  assume ", 5: "  assume ",
        7: '  assert {:msg "provider weakens public guarantees"} ',
    }
    translated = {}
    for index, prefix in prefixes.items():
        assert lines[index].startswith(prefix) and lines[index].endswith(";"), lines[index]
        translated[index] = Expressions(lines[index][len(prefix):-1]).complete()
    return {
        "body_pre": conjunction(clauses(body, "  requires ")),
        "body_post": conjunction(clauses(body, "  ensures ")),
        "required_pre": conjunction(clauses(public, "  requires ")),
        "required_post": conjunction(clauses(public, "  ensures ")),
        "refinement_pre": conjunction(clauses(header.splitlines()[1:], "  requires ")),
        "assert_provider_pre": translated[2], "assume_range": translated[4],
        "assume_provider_post": translated[5], "assert_public_post": translated[7],
    }


def expected(case):
    """Specify the independent public and provided relations in mathematical integer syntax."""
    inputs = between(N, I64_MIN, I64_MAX)
    outputs = between(VALUE, I64_MIN, I64_MAX)
    public = between(N, -2, 2)
    provider = between(N, *case.bounds)
    exact = f"(and (= {ERROR} 0) (= {VALUE} (+ {N} 1)))"
    provided = (f"(and (= {ERROR} 0) (<= {N} {VALUE}) (<= {VALUE} (+ {N} 1)))"
                if case.guarantee == WIDER_OUTPUT else exact)
    return {
        "body_pre": conjunction([inputs, provider]),
        "body_post": conjunction([outputs, provided]),
        "required_pre": conjunction([inputs, public]),
        "required_post": conjunction([outputs, exact]),
        "refinement_pre": conjunction([inputs, public]),
        "assert_provider_pre": provider,
        "assume_range": outputs, "assume_provider_post": provided, "assert_public_post": exact,
    }


def queries(actual, intended, case):
    """Refute mismatches or witness the exact strengthening and weakening classifiers."""
    probes = {f"clause:{role}": (f"(not (= {formula} {intended[role]}))", "unsat")
              for role, formula in actual.items()}
    pre = actual["refinement_pre"]
    provider = actual["assert_provider_pre"]
    observations = [actual["assume_range"], actual["assume_provider_post"]]
    success = conjunction([pre, provider, *observations])
    probes.update({
        "nonvacuous-outcome": (success, "sat"),
        "domain-disagreement": (conjunction([pre, f"(not {provider})"]),
                                "sat" if case.failure == "domain" else "unsat"),
        "outcome-disagreement": (conjunction([success, f"(not {actual['assert_public_post']})"]),
                                  "sat" if case.failure == "outcome" else "unsat"),
        "missing-provided-guarantee": (
            conjunction([pre, provider, actual["assume_range"], f"(not {actual['assume_provider_post']})"]), "sat"),
    })
    if case.failure == "domain":
        probes["concrete-domain-witness"] = (conjunction([pre, f"(not {provider})", f"(= {N} (- 2))"]), "sat")
    if case.failure == "outcome":
        probes["concrete-outcome-witness"] = (
            conjunction([success, f"(not {actual['assert_public_post']})", f"(= {N} 0)", f"(= {VALUE} 0)",
                         f"(= {ERROR} 0)"]), "sat")
    return probes


def solve(z3, probes, target):
    """Run exact equality-of-predicates and outcome controls in independent Z3 queries."""
    lines = ["(set-logic QF_LIA)", *(f"(declare-const {name} Int)" for name in (N, VALUE, ERROR))]
    for label, (claim, _) in probes.items():
        lines.extend((f'(echo "{label}")', "(push)", f"(assert {claim})", "(check-sat)", "(pop)"))
    target.write_text("\n".join(lines) + "\n")
    log = subprocess.run([z3, "-smt2", target], check=True, text=True, capture_output=True, timeout=35)
    assert not log.stderr, log.stderr
    expected_output = [line for label, (_, result) in probes.items() for line in (label, result)]
    assert log.stdout.splitlines() == expected_output, (log.stdout, expected_output)
    return {label: result for label, (_, result) in probes.items()}


def author(client, name, case):
    """Bind distinct public and provider contracts to an exact production I64 function."""
    work = client.call("create_package", {"name": "rt33_refinement_" + name, "language_version": "2.5.8.1.1"})
    low, high = case.bounds

    def contract(label, precondition, postcondition):
        """Author the declared typed scalar contract through the normal change path."""
        return {"op": "put_contract", "id": label, "rules": [
            {"kind": "requires", "predicate": precondition}, {"kind": "ensures", "predicate": postcondition},
        ]}

    return client.call("apply_change_set", apply_request(work["workspace_id"], 0, "bind", [
        {"op": "set_version", "version": "1", "expected_version": None},
        contract("required", "-2 <= n <= 2", EXACT),
        contract("offered", f"{low} <= n <= {high}", case.guarantee),
        {"op": "put_function", "id": "f", "signature": "(n: I64) -> I64", "canonical_body": case.body,
         "provided_contract": local("offered")},
        {"op": "put_interface", "id": "api", "name": "f", "public_contract": local("required")},
        {"op": "bind", "interface": local("api"), "implementation": local("f"), "expected_implementation": None},
        {"op": "put_export", "interface": local("api"),
         "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_checked_refinement"}},
    ]))


def observe(client, name, case, scratch, output, z3):
    """Verify, capture exact production obligations and check contract and binding identity."""
    edit = author(client, name, case)
    ids = edit["identities"]
    assert ids["required"] != ids["offered"]
    uri = f"llmlang://workspace/{edit['workspace_id']}/object/functions/{ids['f']}"
    source_row = read_object(client, uri)
    assert source_row["row"]["canonical_body"] == case.body
    verified = client.call("verify_workspace", scope(edit))
    report = verified["report"]["report"]
    binding = {"implementation_hash": ids["f"], "required_or_public_contract_hash": ids["required"],
               "provided_contract_hash": ids["offered"]}
    alias, = (alias for alias, identity in report["identities"].items() if identity == binding)
    check, = (entry for entry in report["checks"] if entry["function"] == alias)
    assert (check["body"], check["refinement"]) == case.verdicts, (name, report)
    ok = case.verdicts == ("verified", "verified")
    assert report["status"] == ("VERIFIED" if ok else "REJECTED"), (name, report)
    kinds = sorted({failure["kind"] for failure in verified["failures"]})
    expected_failures = {"domain": ["provider-precondition"], "outcome": ["provider-guarantee"]}
    assert kinds == expected_failures.get(case.failure, [] if ok else ["body-postcondition"]), (name, kinds)
    digest_reported = report["boogie_source_sha256"]
    program = (scratch / f"{digest_reported}.bpl").read_bytes()
    assert digest(program) == digest_reported
    (output / f"{name}.bpl").write_bytes(program)
    predicates = extract(program.decode(), check)
    query = output / f"{name}.smt2"
    verdicts = solve(z3, queries(predicates, expected(case), case), query)
    publication = client.call("commit_workspace", scope(edit), succeeds=ok)
    if ok:
        package = Path(publication["package_path"])
        bindings = json.loads((package / "bindings.json").read_text())
        binding, = (item for item in bindings if item["interfaceHash"] == ids["api"])
        assert binding["implHash"] == ids["f"]
    else:
        assert publication["code"] == "VerificationFailed"
    return {"identities": ids, "binding_alias": alias, "canonical_source_sha256": digest(case.body.encode()),
            "typed_source_sha256": source_row["content_hash"], "report_status": report["status"],
            "body": check["body"], "refinement": check["refinement"], "source_failure_kinds": kinds,
            "publication": "published" if ok else "refused",
            "boogie_sha256": digest_reported, "smt2_sha256": digest(query.read_bytes()),
            "captured_predicates": predicates, "z3_checks": verdicts}


def main():
    """Produce replayable exact generated procedures, solver queries and admission observations."""
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("server", "boogie", "z3"):
        parser.add_argument(key, type=lambda value: Path(value).resolve(strict=True))
    parser.add_argument("--artifacts", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-i64-refinement-") as folder:
        scratch = Path(folder)
        output = args.artifacts if args.artifacts is not None else scratch / "output"
        output.mkdir()
        env = {"BOOGIE": str(WRAPPER), "LLMLANG_REAL_BOOGIE": str(args.boogie), "Z3": str(args.z3),
               "LLMLANG_BPL_CAPTURE": folder}
        try:
            with patch.dict(os.environ, env), server(args.server, scratch / "server") as client:
                results = {name: observe(client, name, case, scratch, output, args.z3) for name, case in CASES.items()}
        finally:
            shutdown_suite_daemons()
    print(json.dumps({
        "server_revision": PIN, "language_version": "2.5.8.1.1", "python": platform.python_version(),
        "tools_sha256": {key: digest(getattr(args, key).read_bytes()) for key in ("server", "boogie", "z3")},
        "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes())
                           for path in (Path(__file__), WRAPPER)},
        "observations": results,
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
