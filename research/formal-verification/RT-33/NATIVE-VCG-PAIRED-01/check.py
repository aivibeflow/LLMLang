"""Pair exact legacy generation with direct typed checks on matched stored scalar bodies."""

import argparse
from dataclasses import asdict
import json
from pathlib import Path
import platform
import runpy
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
BASE = HERE.parent / "SCALAR-BACKEND-CORRESPONDENCE-01"
VIR = HERE.parent / "NATIVE-VIR-SPG-01"
DIRECT = HERE.parent / "NATIVE-VCG-DIRECT-SMT-01"
PIN = "060a792523884d262d6986473393b161627405d9"
FAULTS = {
    "saturating": ("{ return n + 1; }", (1 << 63) - 1),
    "increment": ("{ return n + 2; }", None),
    "guarded": ("{ if n < 1 { return n; } return n + 1; }", 0),
}


def capture(client, fixture, vir, tools, scratch, label, body, domain, ensures, expected):
    """Read typed binding, exact emitted legacy input, and the current source disposition."""
    work, content_hash = fixture["apply"](client, f"native_vcg_pair_{label}", body, domain, ensures)
    canonical, signature, stored_hash = vir["extract"](client, fixture, work)
    assert canonical == body and content_hash == stored_hash
    scope = fixture["scope"](work)
    identities = work["identities"]
    report = client.call("verify_workspace", scope)["report"]["report"]
    assert report["status"] == expected
    roles = {"implementation_hash": identities["f"], "required_or_public_contract_hash": identities["goal"],
             "provided_contract_hash": identities["goal"]}
    alias, = [key for key, value in report["identities"].items() if value == roles]
    checked, = [row for row in report["checks"] if row["function"] == alias]
    assert checked["refinement"] == "verified"
    assert checked["body"] == ("verified" if expected == "VERIFIED" else "error")
    witness = checked.get("body_counterexamples", [])
    if expected == "VERIFIED":
        assert not witness
        published = client.call("commit_workspace", scope)["package_path"]
        bindings = json.loads((Path(published) / "bindings.json").read_bytes())
        assert any(row["interfaceHash"] == identities["api"] and row["implHash"] == identities["f"]
                   for row in bindings)
    else:
        assert witness and all(row["status"] == "confirmed-source" for row in witness)
        refusal = client.call("commit_workspace", scope, succeeds=False)
        assert refusal["code"] == "VerificationFailed"
    digest = report["boogie_source_sha256"]
    captured = (scratch / f"{digest}.bpl").read_bytes()
    assert vir["sha"](captured) == digest
    generated = tools.generated / f"{label}.bpl"
    generated.write_bytes(captured)
    return {
        "exact_source": canonical, "signature": signature, "row_content_hash": content_hash,
        "identities": identities, "contract_ir_sha256": vir["sha"](vir["canonical"](report["contract_ir"])),
        "provided_domain": domain, "result_postcondition": ensures, "status": expected,
        "conformance": checked["body"], "public_refinement": checked["refinement"],
        "confirmed_source_witnesses": witness, "published": expected == "VERIFIED", "boogie_sha256": digest,
    }


def paired(case, label, tools, vir, direct, legacy, expected_unique):
    """Compare an independent typed outcome query and the source-confirmed legacy disposition."""
    ast = vir["lower"](legacy["exact_source"], legacy["signature"])
    envelope = {"candidate": "research-vir/1", "legacy_subject": legacy["identities"],
                "source_identity": legacy["row_content_hash"], "contract_digest": legacy["contract_ir_sha256"],
                "provided_domain": legacy["provided_domain"], "program": ast, "target": "linux-x86_64-sysv"}
    binding = vir["sha"](vir["canonical"](envelope))
    conditions = direct["paths"](ast)
    domain = legacy["provided_domain"]
    search = "unsat" if legacy["status"] == "VERIFIED" else "sat"
    constructed = {
        "coverage": direct["Query"](f"{label}.coverage", binding, *domain, "negated coverage",
                                   direct["coverage"](conditions), "unsat"),
        "conformance": direct["Query"](f"{label}.conformance", binding, *domain, "source outcome disagreement",
                                      direct["counterexample"](case, conditions), search, expected_unique),
    }
    cases = {}
    for name, query in constructed.items():
        wire = direct["compile_query"](query)
        part = direct["exact_sign_partition"](query)
        answers = {backend: direct["backend_query"](tools, backend, query, wire) for backend in ("z3", "cvc5")}
        if search == "sat" and name == "conformance":
            for selected in answers.values():
                value = selected["n"]
                assert vir["run_ir"](ast, value) != vir["sample_oracle"](case, value)
        cases[name] = {"typed_query": asdict(query), "wire": wire, "wire_sha256": vir["sha"](wire.encode()),
                       "integer_sign_partition": part, "searches": answers}
    for witness in legacy["confirmed_source_witnesses"]:
        value = witness["arguments"]["n"]
        assert domain[0] <= value <= domain[1]
        assert direct["evaluate"](constructed["conformance"].formula, value)
        assert vir["run_ir"](ast, value) != vir["sample_oracle"](case, value)
    return {"subject_envelope": envelope, "envelope_sha256": binding, "direct_checks": cases}


def run_matrix(client, fixture, vir, direct, tools, scratch):
    """Evaluate three matching body/contract pairs, three seeded defects and one unsupported route."""
    records = {}
    for name, (body, domain, ensures) in vir["corpus"](fixture).items():
        reference = f"{name}_reference"
        checked = capture(client, fixture, vir, tools, scratch, reference, body, domain, ensures, "VERIFIED")
        records[reference] = {"legacy": checked}
        if name == "division":
            try:
                vir["lower"](checked["exact_source"], checked["signature"])
            except ValueError as error:
                records[reference]["candidate"] = {"status": "UNSUPPORTED", "reason": str(error)}
            else:
                raise AssertionError("the candidate accepted a division outside its declared profile")
            continue
        records[reference]["candidate"] = paired(name, reference, tools, vir, direct, checked, None)
        fault, unique = FAULTS[name]
        label = f"{name}_fault"
        rejected = capture(client, fixture, vir, tools, scratch, label, fault, domain, ensures, "REJECTED")
        assert rejected["identities"]["goal"] == checked["identities"]["goal"]
        assert rejected["identities"]["f"] != checked["identities"]["f"]
        records[label] = {"legacy": rejected, "candidate": paired(name, label, tools, vir, direct, rejected, unique)}
    return records


def main():
    """Freeze both backend artifacts, source bindings and the independent arithmetic comparisons."""
    cli = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "boogie", "z3", "cvc5"):
        cli.add_argument(name, type=lambda value: Path(value).resolve(strict=True))
    cli.add_argument("--generated", type=Path, required=True)
    tools = cli.parse_args()
    tools.generated.mkdir()
    fixture = runpy.run_path(str(BASE / "run.py"))
    vir = runpy.run_path(str(VIR / "check.py"))
    direct = runpy.run_path(str(DIRECT / "check.py"))
    raw_base = (BASE / "evidence.json").read_bytes()
    raw_direct = (DIRECT / "evidence.json").read_bytes()
    identity = {name: vir["sha"](getattr(tools, name).read_bytes()) for name in ("server", "boogie", "z3", "cvc5")}
    legacy_expected = json.loads(raw_base)["tools_sha256"]
    assert all(identity[name] == legacy_expected[name] for name in ("server", "boogie", "z3"))
    assert json.loads(raw_direct)["tools"]["cvc5"]["sha256"] == identity["cvc5"]
    with TemporaryDirectory(prefix="llmlang-native-vcg-paired-") as temporary:
        scratch = Path(temporary)
        environment = {"BOOGIE": str(BASE / "capture-boogie.sh"), "LLMLANG_REAL_BOOGIE": str(tools.boogie),
                       "Z3": str(tools.z3), "LLMLANG_BPL_CAPTURE": temporary}
        try:
            with patch.dict("os.environ", environment):
                with fixture["server"](tools.server, scratch / "catalog") as client:
                    records = run_matrix(client, fixture, vir, direct, tools, scratch)
        finally:
            fixture["shutdown_suite_daemons"]()
    print(json.dumps({
        "source_revision": PIN, "tools_sha256": identity, "python": platform.python_version(),
        "legacy_fixture_sha256": vir["sha"](raw_base), "direct_fixture_sha256": vir["sha"](raw_direct),
        "scope": "paired verification on exact scalar SPG body and contract identities", "subjects": records,
    }, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
