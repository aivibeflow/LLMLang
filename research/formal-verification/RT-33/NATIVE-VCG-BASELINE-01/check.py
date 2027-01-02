"""Freeze and replay a baseline corpus for qualifying native obligation generation."""

import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import platform
import re
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "ecc29f95d1e2f01d26dbdc6d0af3b700bf82efcc"
RT = Path("research/formal-verification/RT-33")
CATALOG = {
    "SCALAR-WIDE-CORRESPONDENCE-01": "cases",
    "I64-TWO-ERROR-ORDER-01": "results",
    "I64-PUBLIC-REFINEMENT-01": "observations",
    "I64-ERROR-REFINEMENT-01": "observations",
    "I64-CALL-ERROR-01": "observations",
}
CALL_EXPECTED = {
    "abstract_extra_overflow": ("error", "UNKNOWN", []),
    "call_outside_required_domain": ("error", "REJECTED", ["callee-precondition"]),
    "forward_overflow": ("verified", "VERIFIED", []),
    "omit_caller_overflow": ("error", "REJECTED", ["body-postcondition"]),
}


def archived(path):
    """Read one exact named blob from the frozen plan tree."""
    return subprocess.check_output(["git", "show", f"{PIN}:{path.as_posix()}"], cwd=ROOT)


def identify(raw):
    """Identify bytes without assigning proof or policy meaning to the digest."""
    return sha256(raw).hexdigest()


def run_boogie(path, tools):
    """Record per-procedure verifier outcomes and distinguish false-assertion witnesses."""
    command = [str(tools.boogie), "/trace", "/timeLimit:30", "/proverOpt:SOLVER=z3",
               f"/proverOpt:PROVER_PATH={tools.z3}", path.name]
    run = subprocess.run(command, cwd=path.parent, text=True, capture_output=True, timeout=100, check=False)
    assert not run.stderr, run.stderr
    summary = re.search(r"Boogie program verifier finished with (\d+) verified, (\d+) errors?\s*$", run.stdout, re.M)
    assert summary, run.stdout
    pieces = re.split(r"^Verifying (\w+) \.\.\.$", run.stdout, flags=re.M)
    evidence = {}
    for name, trace in zip(pieces[1::2], pieces[2::2], strict=True):
        line = re.search(r", (\d+) proof obligations?\]\s+(verified|error)\b", trace)
        assert line and name not in evidence, (name, trace)
        outcome = line[2]
        failure = None
        if outcome == "error":
            if "input-domain witness requested" in trace:
                failure = "input-domain-witness"
            elif ("a precondition for this call could not be proved" in trace
                  or "callee public precondition:" in trace):
                failure = "call-precondition"
            elif "a postcondition could not be proved on this return path" in trace:
                failure = "postcondition"
            else:
                errors = re.findall(r"\bError(?: BP\d+)?: (.+)", trace)
                if not errors:
                    diagnostic, marker, _ = trace[line.end():].partition("Execution trace:")
                    errors = diagnostic.strip().splitlines()
                    assert marker and errors, trace
                failure = {"verifier_diagnostics": errors}
        evidence[name] = {"outcome": outcome, "reported_assertion_count": int(line[1]), "failure": failure}
    counts = Counter(item["outcome"] for item in evidence.values())
    assert (counts["verified"], counts["error"]) == tuple(map(int, summary.groups()))
    assert evidence
    return {"exit": run.returncode, "procedures": evidence}


def scoped_checks(directory, case, record, observed, replay=False):
    """Apply the frozen expectation appropriate to a direct capture or a derived oracle run."""
    procedures = observed["procedures"]
    if replay:
        expected = {name: "error" if result == "counterexample" else result
                    for name, result in record["procedures"].items()}
        actual = {name: item["outcome"] for name, item in procedures.items()}
        assert actual == expected and observed["exit"] == record["exit_code"]
        assert all(outcome["failure"] == "postcondition" for outcome in procedures.values() if outcome["outcome"] == "error")
        return {"producer_derived_reference": record["procedures"]}

    if directory == "I64-CALL-ERROR-01":
        caller = "body_" + record["caller_alias"]
        expected, status, kinds = CALL_EXPECTED[case]
        assert procedures[caller]["outcome"] == expected
        assert record["status"] == status and record["projected_failure_kinds"] == kinds
        assert record["published"] == (status == "VERIFIED")
        witnesses = [value for name, value in procedures.items() if name.startswith("domain_")]
        assert len(witnesses) == 6 and all(value["failure"] == "input-domain-witness" for value in witnesses)
        if kinds == ["callee-precondition"]:
            assert procedures[caller]["failure"] == "call-precondition"
        return {"caller_procedure": caller, "production_status": status,
                "source_confirmed_failure_kinds": kinds, "published": record["published"]}

    alias = record.get("binding_alias")
    if directory == "I64-TWO-ERROR-ORDER-01" and case == "weakened_provider":
        # The second declaration pairs the broadened provider with the narrower public
        # contract. The first declaration uses the broadened relation on both sides.
        alias = "function_fe0b9cbbbea89a24625eb4039c853ec7e9de2af0670fcc5261a34a6cbcafc5d8"
    if alias:
        body, refinement = "body_" + alias, "refinement_" + alias
    else:
        body, = [name for name in procedures if name.startswith("body_")]
        refinement, = [name for name in procedures if name.startswith("refinement_")]
    assert procedures[body]["outcome"] == record["body"]
    assert procedures[refinement]["outcome"] == record["refinement"]
    report = {key: record[key] for key in ("report_status", "publication", "published") if key in record}
    return report | {"conformance_procedure": body, "refinement_procedure": refinement}


def execution_cohort(tools, work):
    """Replay exact captured inputs and supplemental observations without regeneration."""
    records, evidence_digests = {}, {}
    digests = {name: identify(getattr(tools, name).read_bytes()) for name in ("boogie", "z3")}
    for directory, group in CATALOG.items():
        base = RT / directory
        evidence_path = base / "evidence.json"
        raw = archived(evidence_path)
        primary = json.loads(raw)
        evidence_digests[str(evidence_path)] = identify(raw)
        assert all(primary["tools_sha256"][name] == value for name, value in digests.items())
        for case, record in primary[group].items():
            if group == "cases":
                variants = [(case, record["source_sha256"], record)]
            else:
                variants = [(case, record["boogie_sha256"], None)]
                if "replay" in record:
                    variants.append((case + ".replay", record["replay"]["source_sha256"], record["replay"]))
            for name, expected, derived in variants:
                source = base / "generated" / f"{name}.bpl"
                raw = archived(source)
                actual = identify(raw)
                assert actual == expected
                target = work / directory / source.name
                target.parent.mkdir(exist_ok=True)
                target.write_bytes(raw)
                observed = run_boogie(target, tools)
                checks = scoped_checks(directory, case, derived or record, observed, replay=derived is not None)
                records[str(source)] = observed | {"sha256": actual, "reference": checks}
    return records, evidence_digests, digests


def separate_archive_scopes():
    """Preserve the prior conditional, stateful and temporal dispositions with exact receipt identities."""
    base = Path("research/formal-verification/RT-36/TOOLCHAIN-VERDICTS-01/evidence.json")
    verdict = json.loads(archived(base))
    states = verdict["states"]
    dispositions = {
        "false_body": states["source_confirmed"]["status"],
        "native_boundary": states["native_assumptions"]["status"],
        "unavailable_boundary": states["unsupported"]["status"],
        "launch_failure": states["missing_executable"]["code"],
        "solver_timeout_and_retry": states["deadline_and_retry"],
    }
    assert [dispositions[key] for key in ("false_body", "native_boundary", "unavailable_boundary", "launch_failure")] == [
        "REJECTED", "ASSUMPTIONS_RECORDED", "UNSUPPORTED", "ToolError",
    ]
    files = {
        "sequential_scalar_and_conditional_admission": base,
        "durable_state_and_tlc": Path("research/language-design/RT-01/T51-JOINT-LEDGER-01/evidence.json"),
        "native_abi_and_checked_local_model": Path("research/language-design/RT-01/T50-STEP-CORRESPONDENCE-01/evidence.json"),
        "native_guards_and_temporal_refinement": Path("research/language-design/RT-01/T55-SCHEDULER-REFINEMENT-01/evidence.json"),
    }
    return {scope: {"path": str(path), "sha256": identify(archived(path))} for scope, path in files.items()}, dispositions


def main():
    """Replay the legacy benchmark and keep previously published comparison boundaries explicit."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("boogie", "z3"):
        parser.add_argument(name, type=lambda value: Path(value).resolve(strict=True))
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-vcg-baseline-") as temporary:
        inputs, archived_ledgers, tools = execution_cohort(args, Path(temporary))
    scoped, statuses = separate_archive_scopes()
    proofs = [item for file in inputs.values() for item in file["procedures"].values()]
    output = {
        "pin": PIN, "files": len(inputs), "procedures": len(proofs),
        "outcomes": Counter(item["outcome"] for item in proofs),
        "input_domain_witnesses": sum(item["failure"] == "input-domain-witness" for item in proofs),
        "reported_backend_assertion_count": sum(item["reported_assertion_count"] for item in proofs),
        "tools": tools, "python": platform.python_version(), "executed_inputs": inputs,
        "previously_published_evidence": archived_ledgers | scoped, "archived_only_verdict_controls": statuses,
    }
    print(json.dumps(output, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
