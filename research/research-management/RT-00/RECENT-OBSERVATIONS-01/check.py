"""Independently reconstruct exact cleanup, sequence and rollback observations."""

import argparse
from collections import Counter
from hashlib import file_digest, sha256
from itertools import product
import json
from pathlib import Path
import platform
import re
import subprocess

HERE = Path(__file__).resolve().parent
PIN = "4f0908b796ada99484305135f31e53498825a714"
FORMAL = "research/formal-verification/RT-33"
CLEANUP = "research/language-design/RT-03/PARSED-CLEANUP-PANIC-01"
SEQUENCE = f"{FORMAL}/SEQUENCE-PIN-REUSE-01"
ROLLBACK = f"{FORMAL}/SMT-AFFINE-ROLLBACK-01"
INPUTS = {}


def read(path, revision=PIN):
    """Read one immutable Git object and register its evidence identity."""
    content = subprocess.check_output(["git", "show", f"{revision}:{path}"])
    INPUTS[f"{revision}:{path}"] = sha256(content).hexdigest()
    return content


def data(path, revision=PIN):
    """Load hash-bound JSON."""
    return json.loads(read(path, revision))


def exact_inputs(root, entries):
    """Bind each archived fixture digest to its original bytes."""
    for path, expected in entries.items():
        assert sha256(read(f"{root}/{path}")).hexdigest() == expected, path


def cleanup_oracle(mode, guard):
    """Model the priority of pending return, unwind and panic in the disposer."""
    tag = 1 + (mode % 2)
    primary_failed = mode // 2 == 1
    destructor_failed = tag == guard
    double = primary_failed and destructor_failed
    caller_resumes = not (primary_failed or destructor_failed)
    trace = [10, 20, 60 if primary_failed else 31, 100 + tag]
    trace += [120] if destructor_failed else [200 + tag]
    if caller_resumes:
        trace.append(40)
    if not double:
        trace.extend((109, 209))
    return {"trace": trace, "returncode": -6 if double else (17 if caller_resumes else 101),
            "diagnostics": {"double_panic": int(double), "aborting": int(double),
                            "overflow": int(primary_failed) + int(destructor_failed)}}


def cleanup_observations():
    """Check actual native prefixes against derived policy and exact selected sources."""
    bodies = data(f"{CLEANUP}/bodies.json")
    observer = read(f"{CLEANUP}/observer.c")
    assert b"return INT32_MAX;" in observer and b"fflush(stdout);" in observer
    artifacts = set()
    outcomes = Counter()
    matrix = {}
    for seed in (37, 91):
        report = data(f"{CLEANUP}/evidence-{seed}.json")
        exact_inputs(CLEANUP, report["experiment_inputs"])
        for path, expected in report["inputs"].items():
            assert sha256(read(path, report["baseline"])).hexdigest() == expected
        old, revised = (report["revisions"][v] for v in ("baseline", "revised"))
        assert old["subjects"]["owner"] == revised["subjects"]["owner"]
        binding = [r["subjects"]["selected_cleanup"] for r in (old, revised)]
        assert binding[0]["interfaceHash"] == binding[1]["interfaceHash"]
        assert binding[0]["versionHash"] != binding[1]["versionHash"] and binding[0]["implHash"] != binding[1]["implHash"]
        for name in ("inner", "main", "event"):
            assert old["subjects"]["sources"][name] == revised["subjects"]["sources"][name]
        for row, body, bound in zip((old, revised), ("dispose", "dispose_revised"), binding, strict=True):
            subject = row["subjects"]["sources"][body]
            expected = bodies[body]["canonicalBody"]
            assert subject["canonicalBody"] == expected and subject["implementation"] == bound["implHash"]
            match = re.search(r"if self.tag == (\d+)i32", expected)
            assert match
            guard = int(match[1])
            assert row["verification_report"] == "ASSUMPTIONS_RECORDED"
            assert row["build_verification"] == row["reimport_verification"] == "unchecked"
            attempt, = row["verification_attempts"]
            assert attempt["status"] == "ASSUMED" and attempt["obligation"]["kind"] == "body_conformance"
            assert row["artifact"]["bytes"] == 355112
            artifacts.add(row["artifact"]["sha256"])
            for scenario in range(4):
                observed = row["observations"][str(scenario)]
                assert observed == cleanup_oracle(scenario, guard)
                outcomes[str(observed["returncode"])] += 1
            matrix[guard] = row["observations"]
    assert len(artifacts) == 4 and sum(outcomes.values()) == 16
    return {"returncodes": dict(outcomes), "unique_artifacts": len(artifacts), "observations_by_guard": matrix}


def exact_wire(row):
    """Validate and decode both exact and timeout-normalized solver transport."""
    reference, = row["wires"]
    body = read(f"{SEQUENCE}/queries/{reference['exact_sha256']}.smt2")
    assert sha256(body).hexdigest() == reference["exact_sha256"]
    stable = re.sub(rb"(?m)^\(set-option :timeout \d+\)$", b"(set-option :timeout OBSERVED)", body)
    assert sha256(stable).hexdigest() == reference["normalized_sha256"]
    assert body.count(b"(check-sat)") == 1 and body.endswith(b"(check-sat)\n")
    return body


def sequence_observations(z3):
    """Ground the original solver formulas under independently constructed cases."""
    one, two = (data(f"{SEQUENCE}/evidence-{seed}.json") for seed in (37, 91))
    assert one == two
    exact_inputs(SEQUENCE, one["experiment_inputs_sha256"])
    for path, expected in one["source_sha256"].items():
        assert sha256(read(path, one["baseline"])).hexdigest() == expected
    with z3.open("rb") as handle:
        assert file_digest(handle, "sha256").hexdigest() == one["tools"]["z3"]
    rows = one["experiment"]["rows"]
    archived = data(f"{SEQUENCE}/grounded.json")
    calls = {}
    scopes = {}
    for label in ("A_cold", "A_exact_repeat", "B_rebound", "B_exact_repeat", "B_unselected_edit", "B_fresh"):
        row = rows[label]
        run, = row["runs"]
        assert row["ok"] and row["status"] == run["status"] == "VERIFIED"
        actual = run["subject"]
        assert actual["kind"] == "call_compatibility"
        provider = label[0]
        scopes.setdefault(provider, actual)
        assert scopes[provider] == actual == archived["scope_evidence"]["caller_scopes"][provider]
        assert actual["callee_impl_hash"] == one["experiment"]["provider"][provider]["body"]
        by_kind = {check["kind"]: check for check in row["checks"]}
        assert set(by_kind) == {"body_conformance", "call_refinement"}
        assert all(check["implementation_hash"] == actual["callee_impl_hash"] for check in by_kind.values())
        assert by_kind["call_refinement"]["caller_impl_hash"] == actual["caller_impl_hash"]
        assert by_kind["call_refinement"]["contract_hash"] == actual["caller_required_contract_hash"]
        expected = int(label == "B_fresh")
        calls[label] = row["direct_z3_checks"]
        assert calls[label] == expected == sum(check["solver_check"] for check in by_kind.values()) == len(row["wires"])
    shared = {name for name in scopes["A"] if scopes["A"][name] == scopes["B"][name]}
    assert shared == {"kind", "caller_impl_hash", "caller_required_contract_hash"}
    assert exact_wire(rows["B_fresh"]) == exact_wire(rows["provider_B"])
    bad = rows["provider_bad"]
    assert not bad["ok"] and bad["status"] == "UNKNOWN" and bad["publication"] == "VerificationFailed"
    assert any("countermodel" in check.get("reason", "") for check in bad["checks"])
    grid = [(n, i, v) for n in range(1, 5) for i, v in product(range(n + 1), (0, 7, 17))]
    results = {}
    for provider in ("A", "B", "bad"):
        wire = exact_wire(rows[f"provider_{provider}"])
        script = [wire.decode().removesuffix("(check-sat)\n")]
        expected_results = []
        recorded = {(r["capacity"], r["prefix"], r["byte"]): r
                    for r in archived["outcomes"][provider]["finite_groundings"]}
        assert len(recorded) == len(grid)
        for capacity, prefix, value in grid:
            original = tuple(range(20, 20 + capacity))
            correct = tuple(value if index == prefix else old for index, old in enumerate(original))
            wrong = tuple(7 if index == prefix else old for index, old in enumerate(original))
            datum = recorded[capacity, prefix, value]
            assert datum["before"] == list(original) and datum["expected_after"] == list(correct)
            assert datum["wrong_byte_after"] == list(wrong)
            assert datum["expected_result"] == (prefix + 1 if prefix < capacity else capacity)
            expected = "sat" if provider == "bad" and correct != wrong else "unsat"
            assert datum["actual_query_result"] == expected == datum["expected_query_result"]
            expected_results.append(expected)
            initial = "((as const (Array Int Int)) 0)"
            for index in reversed(range(capacity)):
                initial = f"(store {initial} {index} {original[index]})"
            script.extend(("(push)", f"(assert (= len {capacity}))", f"(assert (= cursor {prefix}))",
                           f"(assert (= byte {value}))", f"(assert (= storage {initial}))", "(check-sat)", "(pop)"))
        observation = subprocess.run([str(z3), "-in", "-smt2"], input="\n".join(script)+"\n",
                                     text=True, capture_output=True, check=True, timeout=15)
        assert not observation.stderr and observation.stdout.splitlines() == expected_results
        results[provider] = dict(Counter(expected_results))
    return {"grounded": results, "ordinary_call_counts": calls, "scopes": scopes, "byte_equal_B_replay": True,
            "mutation_status": bad["status"], "mutation_publication": bad["publication"],
            "z3": subprocess.check_output([str(z3), "--version"], text=True).strip()}


def rollback_observations(releases):
    """Check both package coordinates, archived proof identity and local member digests."""
    plan = data(f"{ROLLBACK}/protocol.json")
    report = data(f"{ROLLBACK}/evidence.json")
    prior_path = f"{plan['source_directory']}/evidence.json"
    prior_bytes = read(prior_path, plan["baseline"])
    assert sha256(prior_bytes).hexdigest() == report["prior_receipt_sha256"]
    prior = json.loads(prior_bytes)
    checked = report["retained_qualification"]
    root = prior["root_exports"][checked["root"]]
    assert root["strict_nanoda"]["exit"] == 0 and root["restricted_nanoda"]["exit"] == 1
    assert root["strict_nanoda"]["stdout"] == checked["independent_checker_stdout"]
    assert root["bytes"] == checked["export_bytes"] and root["sha256"] == checked["export_sha256"]
    assert prior["tool_sha256"] == checked["exact_prior_tools"]
    assert sorted(root["axioms"]) == sorted(checked["strict_config"]["permitted_axioms"])
    assert checked["strict_config"] == prior["strict_config"]
    assert "Unable to print axioms" in checked["independent_checker_stdout"]
    assert prior["root_exports"]["Qualification.reported"]["strict_nanoda"]["exit"] == 1
    assert "Qualification.checkerReport" in prior["root_exports"]["Qualification.reported"]["axioms"]
    qualified = {}
    for name, path in (("LinearCertificate", plan["unchanged_checker"]),
                       ("Qualification", f"{plan['source_directory']}/Qualification.lean")):
        assert sha256(read(path, plan["baseline"])).hexdigest() == prior["built_modules"][name]["source_sha256"]
        qualified[name + ".olean"] = prior["built_modules"][name]["olean_sha256"]
    packages = {role: evidence["manifest"] for role, evidence in report["clean_builds"].items()}
    assert packages["retained"] == packages["rollback"] == qualified
    for role, record in report["clean_builds"].items():
        for name, module in record["modules"].items():
            assert module["source_sha256"] == prior["built_modules"][name]["source_sha256"]
            assert module["olean_sha256"] == packages[role][name + ".olean"]
    assert set(packages["alternate"]) == set(qualified)
    assert all(packages["alternate"][name] != value for name, value in qualified.items())
    for role, record in report["clean_builds"].items():
        dependencies = record["modules"]["Qualification"]["direct_dependencies"]
        assert dependencies["package/LinearCertificate.olean"] == packages[role]["LinearCertificate.olean"]
    mixed = report["mixed_profile"]
    assert mixed["manifest"] == {"Qualification.olean": qualified["Qualification.olean"],
                                 "LinearCertificate.olean": packages["alternate"]["LinearCertificate.olean"]}
    assert mixed["manifest"] not in packages.values() and not mixed["exact_package_match"]
    assert mixed["exit"] == 1 and "incompatible header" in mixed["stdout"]
    installed = {}
    for version, hashes in report["releases"].items():
        actual = {}
        for name in plan["archive_members"]:
            with (releases / f"lean-{version}-linux" / name).open("rb") as handle:
                actual[name] = file_digest(handle, "sha256").hexdigest()
        assert actual == hashes["selected_members_sha256"]
        installed[version] = actual
    return {"packages": packages, "installed_release_members_checked": installed, "mixed_exit": mixed["exit"],
            "strict_root": checked["root"], "export_sha256": checked["export_sha256"],
            "export_bytes": checked["export_bytes"], "strict_axioms": sorted(root["axioms"]),
            "control_rejections": ["missing-permitted-axiom", "unpermitted-checkerReport"]}


def main():
    """Emit a deterministic machine-readable independent scope receipt."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--z3", type=Path, required=True)
    parser.add_argument("--lean-releases", type=Path, required=True)
    args = parser.parse_args()
    result = {"cleanup": cleanup_observations(), "sequence": sequence_observations(args.z3),
              "rollback": rollback_observations(args.lean_releases)}
    print(json.dumps({"baseline": PIN, "python": platform.python_version(),
                      "observations": result, "inputs": INPUTS}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
