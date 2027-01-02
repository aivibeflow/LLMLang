"""Derive a small typed VIR from exact stored SPG bodies and compare its admitted observations."""

import argparse
import ctypes as c
from hashlib import sha256
import json
from os import environ
from pathlib import Path
import platform
import re
import runpy
import shutil
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
BASE = HERE.parent / "SCALAR-BACKEND-CORRESPONDENCE-01"
MODEL = HERE.parent / "NATIVE-VCG-PATHS-01/Paths.lean"
PIN = "31a373fbef295421980d19d8aeef02a22ad869ed"
LOW, HIGH = -(1 << 63), (1 << 63) - 1
SIGNATURE = "(n: I64) -> I64"
VALUE = r"-?(?:0|[1-9][0-9]*)"
RETURN = r"return (?P<{name}>n(?: \+ " + VALUE + r")?);"
BRANCH = re.compile(
    r"\{ if n (?P<compare>==|<) (?P<limit>" + VALUE + r") \{ "
    + RETURN.format(name="yes") + r" \} " + RETURN.format(name="no") + r" \}"
)
DIRECT = re.compile(r"\{ " + RETURN.format(name="value") + r" \}")
PROBES = (LOW, LOW + 1, -17, -1, 0, 1, 17, HIGH - 2, HIGH - 1, HIGH)


def sha(raw):
    """Identify exact source bytes or a canonical research envelope."""
    return sha256(raw).hexdigest()


def canonical(value):
    """Encode the typed research structure independently of field insertion order."""
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode()


def integer(value):
    """Admit only representable I64 literals."""
    literal = int(value)
    if not LOW <= literal <= HIGH:
        raise ValueError("I64 literal outside the profile")
    return literal


def terminal(value, origin):
    """Select the typed return or checked arithmetic form at one UTF-8 source span."""
    if value == "n":
        return {"kind": "return", "slot": "input", "type": "I64", "range": origin}
    operand = integer(value.removeprefix("n + "))
    return {"kind": "checked-add-return", "slot": "input", "rhs_i64": operand,
            "overflow": "ArithmeticOverflow", "type": "I64", "range": origin}


def lower(body, signature):
    """Accept only the named scalar subset; a partial pattern produces no VIR."""
    if signature != SIGNATURE:
        raise ValueError("unsupported function signature")
    if branch := BRANCH.fullmatch(body):
        predicate = {"comparison": branch["compare"], "slot": "input", "limit_i64": integer(branch["limit"]),
                     "type": "Bool", "operand_type": "I64", "range": (branch.start("compare"), branch.end("limit"))}
        return {"kind": "branch", "predicate": predicate,
                "yes": terminal(branch["yes"], branch.span("yes")), "no": terminal(branch["no"], branch.span("no"))}
    if direct := DIRECT.fullmatch(body):
        return terminal(direct["value"], direct.span("value"))
    raise ValueError("unsupported canonical body")


def run_ir(node, value):
    """Interpret the executable observation of the derived tree with early checked errors."""
    kind = node["kind"]
    if kind == "branch":
        test = node["predicate"]
        branch = value == test["limit_i64"] if test["comparison"] == "==" else value < test["limit_i64"]
        return run_ir(node["yes"] if branch else node["no"], value)
    if kind == "return":
        return "Ok", value
    assert kind == "checked-add-return"
    total = value + node["rhs_i64"]
    return ("Ok", total) if LOW <= total <= HIGH else ("ArithmeticOverflow", None)


def to_lean(node):
    """Render only the admitted constructors of the independent checked path model."""
    kind = node["kind"]
    if kind == "return":
        return "(.finish .input)"
    if kind == "checked-add-return":
        return f"(.assign (.add (.slot .input) (.literal ({node['rhs_i64']}))) (.finish .cell))"
    assert kind == "branch"
    test = node["predicate"]
    comparator = {"==": "equal", "<": "less"}[test["comparison"]]
    return f"(.branch (.{comparator} (.slot .input) (.literal ({test['limit_i64']}))) {to_lean(node['yes'])} {to_lean(node['no'])})"


def sample_oracle(name, value):
    """Use direct range arithmetic independent of the source decoder and candidate tree."""
    if name == "saturating":
        return "Ok", min(value + 1, HIGH)
    if name == "guarded" and value < 0:
        return "Ok", value
    return ("ArithmeticOverflow", None) if value == HIGH else ("Ok", value + 1)


def extract(client, fixture, work):
    """Read exact source, signature and provided contract from the stored typed object."""
    uri = f"llmlang://workspace/{work['workspace_id']}/object"
    impl = work["identities"]["f"]
    record = fixture["read_object"](client, f"{uri}/functions/{impl}")
    source = record["row"]
    signature = fixture["read_object"](client, f"{uri}/function_signatures/{source['function_signature_hash']}")["row"]
    assert source["provided_contract_hash"] == work["identities"]["goal"]
    return source["canonical_body"], signature["function_signature_content"], record["content_hash"]


def corpus(fixture):
    """Reuse the archived saturation and division subjects with explicit public domains."""
    _domain, saturation_contract, saturation, increment = fixture["CASES"]["saturating"]
    _domain, division_contract, division, _mutant = fixture["CASES"]["quotient"]
    return {
        "saturating": (saturation, (LOW, HIGH), saturation_contract),
        "increment": (increment, (LOW, HIGH - 1), "result == n + 1"),
        "guarded": ("{ if n < 0 { return n; } return n + 1; }", (LOW, HIGH - 1),
                    "(n < 0 and result == n) or (n >= 0 and result == n + 1)"),
        "division": (division, (LOW, HIGH), division_contract),
    }


def native_result(client, fixture, work, values):
    """Publish the exact workspace and observe both normal native build entry points."""
    published = client.call("commit_workspace", fixture["scope"](work))
    outcomes = {}
    for level in ("O0", "O3"):
        built = client.call("build_package", {"snapshot_id": published["snapshot_id"], "target": "linux-x86_64",
                                             "artifact_kind": "c_shared", "optimize": level == "O3"})
        library = c.CDLL(built["artifact"])
        function = library.llmlang_c_backend_subject
        function.argtypes = [c.c_int64]
        function.restype = c.c_int64
        outcomes[level] = [function(value) for value in values]
    assert outcomes["O0"] == outcomes["O3"]
    return outcomes


def source_checks(client, fixture):
    """Check exact SPG roles, candidate rejection, and normal observable ABI behavior."""
    result, definitions = {}, {}
    for name, (body, domain, ensures) in corpus(fixture).items():
        work, content = fixture["apply"](client, "native_vir_" + name, body, domain, ensures)
        stored_body, signature, stored_content = extract(client, fixture, work)
        assert (stored_body, signature, stored_content) == (body, SIGNATURE, content)
        report = client.call("verify_workspace", fixture["scope"](work))["report"]["report"]
        assert report["status"] == "VERIFIED"
        binding = {"source": stored_body, "source_sha256": sha(stored_body.encode()),
                   "signature": signature, "row_content": stored_content, "identities": work["identities"],
                   "language_version": "2.5.8.1.1", "numeric_profile": "checked-i64-scalar",
                   "contract_ir_sha256": sha(canonical(report["contract_ir"])), "public_domain": domain,
                   "public_result_clause": ensures, "target": "linux-x86_64-sysv"}
        if name == "division":
            try:
                lower(stored_body, signature)
            except ValueError as error:
                assert str(error) == "unsupported canonical body"
                result[name] = {"source_legacy_status": report["status"], "binding": binding,
                                "candidate_status": "UNSUPPORTED", "reason": str(error)}
            else:
                raise AssertionError("the restricted candidate approximated a division")
            continue
        node = lower(stored_body, signature)
        envelope = {"version": "research-vir/1", "binding": binding, "program": node}
        checks = {value: run_ir(node, value) for value in PROBES}
        assert checks == {value: sample_oracle(name, value) for value in PROBES}
        admitted = [value for value in PROBES if domain[0] <= value <= domain[1]]
        native = native_result(client, fixture, work, admitted)
        assert native["O0"] == [checks[value][1] for value in admitted]
        result[name] = {"binding": envelope, "identity": sha(canonical(envelope)),
                        "all_model_probes": list(checks.items()), "native_admitted_inputs": admitted,
                        "native_results": native, "source_legacy_status": report["status"]}
        definitions[name] = to_lean(node)
    return result, definitions


def lean_checks(lean, folder, generated):
    """Check that the three generated trees equal the selected independently named Lean programs."""
    model = folder / "Paths.lean"
    shutil.copyfile(MODEL, model)
    subprocess.run([str(lean), "-DwarningAsError=true", "-o", "Paths.olean", model.name],
                   cwd=folder, check=True, capture_output=True, text=True, timeout=35)
    statements = [
        "import Paths", "open NativeVCGPaths",
        "def expectedGuard : Program := .branch (.less (.slot .input) (.literal 0)) (.finish .input) increment",
    ]
    for name, expected in (("saturating", "boundedIncrement"), ("increment", "increment"), ("guarded", "expectedGuard")):
        statements += [f"theorem generated_{name} : {generated[name]} = {expected} := by rfl",
                       f"#print axioms generated_{name}"]
    proof = "\n".join(statements) + "\n"
    (folder / "Projection.lean").write_text(proof)
    replay = subprocess.run([str(lean), "-DwarningAsError=true", "Projection.lean"], cwd=folder,
                            env=environ | {"LEAN_PATH": str(folder)}, check=True, capture_output=True,
                            text=True, timeout=30)
    expected_axioms = [f"'generated_{name}' does not depend on any axioms"
                       for name in ("saturating", "increment", "guarded")]
    assert not replay.stderr and replay.stdout.splitlines() == expected_axioms
    return {"generated_lean": proof, "axiom_reports": expected_axioms}


def main():
    """Build the exact three subjects, bind their candidate IR, and replay proof term equality."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "lean"):
        parser.add_argument(name, type=lambda raw: Path(raw).resolve(strict=True))
    args = parser.parse_args()
    locks = json.loads((BASE / "evidence.json").read_bytes())["tools_sha256"]
    tools = {name: sha(getattr(args, name).read_bytes()) for name in ("server", "lean")}
    assert locks["server"] == tools["server"]
    assert json.loads((MODEL.parent / "evidence.json").read_bytes())["lean_sha256"] == tools["lean"]
    fixture = runpy.run_path(str(BASE / "run.py"))
    with TemporaryDirectory(prefix="llmlang-vir-spg-") as temporary:
        folder = Path(temporary)
        try:
            with fixture["server"](args.server, folder / "catalog") as client:
                subjects, expressions = source_checks(client, fixture)
        finally:
            fixture["shutdown_suite_daemons"]()
        proofs = lean_checks(args.lean, folder, expressions)
    rejected = {}
    for body, signature in (
        ("{ if n <= 0 { return n; } return n + 1; }", SIGNATURE),
        ("{ return n + 9223372036854775808; }", SIGNATURE),
        ("{ return n + (1 + 1); }", SIGNATURE),
        ("{ return n; }", "(n: U64) -> U64"),
    ):
        try:
            lower(body, signature)
        except ValueError as error:
            rejected[signature + " " + body] = str(error)
        else:
            raise AssertionError("the restricted decoder accepted an unsupported form")
    print(json.dumps({
        "baseline_revision": PIN, "scope": "exact typed SPG envelopes and limited research VIR",
        "tools_sha256": tools, "python": platform.python_version(), "model_sha256": sha(MODEL.read_bytes()),
        "subjects": subjects, "synthetic_rejections": rejected, "proofs": proofs,
    }, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
