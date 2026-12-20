"""Bind the second cold ExecSpec execution to its reviewed document-only retry."""

import argparse
import json
from pathlib import Path
import re
import runpy

HERE = Path(__file__).resolve().parent
STUDY = HERE.parent
RETRY = STUDY / "HOSTED-DOCUMENT-RETRY-01"
FIRST = STUDY / "HOSTED-RECEIPT-01"
POLICY = json.loads((HERE / "protocol.json").read_bytes())
BASE = runpy.run_path(str(FIRST / "verify.py"))
require = BASE["require"]
field = BASE["field"]
json_data = BASE["json_data"]
DIGEST_INPUT = "isabelle-root-sources.sha256"
CORE = (
    "src/Pure/ROOT", "src/FOL/ROOT", "src/HOL/ROOT", "src/Tools/ROOT",
)


def source_subjects():
    paths = BASE["git_subjects"](POLICY, [
        f"HOSTED-DOCUMENT-RETRY-01/{DIGEST_INPUT}", "HOSTED-DOCUMENT-RETRY-01/local-qualification.json",
    ])
    root = STUDY.relative_to(BASE["ROOT"])
    path = root / "pr-1090.request"
    marker = BASE["git"]("show", f"{POLICY['head']}:{path}")
    tree_entry = BASE["git"]("ls-tree", "--full-tree", POLICY["head"], "--", str(path)).decode()
    require(tree_entry == f"100644 blob {paths[str(path)]['git_blob']}\t{path}\n",
            "the exact request is not a regular non-executable Git blob")
    require(marker == f"X64-EXECSPEC-HOSTED-01 REQUEST {POLICY['request']}\n".encode(),
            "request differs from this retry")
    script = BASE["git"]("show", f"{POLICY['head']}:{root / 'session.sh'}").decode()
    require("presentation_option='document_variants='" in script
            and 'options -b -g document_variants "$presentation_option"' in script
            and '-o "$presentation_option"' in script
            and "sha256sum --check --strict /isabelle-root-sources.sha256" in script,
            "pinned command does not enforce the preregistered document-only repair")
    return paths


def expected_roots():
    path = (RETRY / DIGEST_INPUT).relative_to(BASE["ROOT"])
    data = BASE["git"]("show", f"{POLICY['head']}:{path}").decode()
    roots = {}
    for line in data.splitlines():
        digest, path = line.split("  ", 1)
        require(re.fullmatch(r"[a-f0-9]{64}", digest) and path not in roots, "invalid external ROOT manifest")
        roots[path] = digest
    require(tuple(roots) == CORE, "unexpected external ROOT coverage")
    return roots


def root_and_proof_public(phases, outcome):
    successful = outcome == "success"
    names = tuple(phases)
    prep = names.index("Prepare and verify exact upstream X64 inputs")
    build = names.index("Build the cold upstream ExecSpec session offline")
    if phases[names[prep]]["conclusion"] != "success":
        return "input_preparation_unqualified"
    if phases[names[build]]["conclusion"] != "success":
        return "cold_session_unqualified"
    return "completed_expected_phases" if successful else "other_actions_failure"


def proof(files, inputs, successful):
    host = files["proof/host.log"].decode()
    raw = files["proof/execspec.log"].decode()
    lines = raw.splitlines()
    require(host.count(raw) == 1, "inner and host proof transcripts differ")
    outside = host.replace(raw, "")
    host_checks = BASE["matched_inputs"](outside, inputs)
    external = expected_roots()
    actual = re.findall(r"(?m)^([A-Za-z0-9./_-]+): OK$", raw)
    values = {}
    indexes = []
    pre_build = (
        "isabelle_version", "architecture", "isabelle_user", "isabelle_user_heaps", "isabelle_system_heaps",
        "effective_skip_proofs", "effective_quick_and_dirty", "effective_document_variants",
    )
    for name in pre_build:
        index, values[name] = field(lines, name)
        if index >= 0:
            indexes.append(index)
    require(indexes == sorted(indexes), "out-of-sequence effective settings")
    strict_observed = (values["effective_skip_proofs"], values["effective_quick_and_dirty"]) == ("false", "false")
    variant_empty_observed = values["effective_document_variants"] == "<>"
    plan = re.findall(r"(?m)^Session [^/\n]+/([^\s]+)", raw)
    starts = re.findall(r"(?m)^(?:Building|Running) ([^\s]+) \.\.\.", raw)
    finishes = re.findall(r"(?m)^Finished (\S+) \(([^\n]+)$", raw)
    finish_names = [name for name, _ in finishes]
    printed_theories = re.findall(r"(?m)^(\S+): theory (\S+) 100% ", raw)
    milestones = {f"{job}:{theory}" for job, theory in printed_theories}
    pdf = [line for line in lines if re.search(
        r"^Preparing [^/]+/[^\s]+ \.\.\.$|Running lualatex|Failed to build document", line)]
    failed = re.findall(r"(?m)^(\S+) FAILED\b", raw)
    cancelled = re.findall(r"(?m)^(\S+) CANCELLED\b", raw)
    observed_admissions = BASE["admission_lines"](raw)
    external_ok = [name for name in actual if name in external]
    inputs_ok = [name for name in actual if name in inputs]
    require(not set(actual) - external.keys() - inputs.keys(), "unrecognized runtime sha256sum result path")

    final_marker = field(lines, "selected_execspec_exit")[1]
    container_exit = field(host.splitlines(), "selected_container_exit")[1]
    receipt = {
        "effective_settings": values, "strict_settings_observed": strict_observed,
        "empty_document_variants_observed": variant_empty_observed,
        "document_phase_diagnostics": pdf,
        "generated_and_bound_input_checks": {"host": host_checks, "proof_container": len(inputs_ok)},
        "isabelle_release_root_checks": external_ok,
        "listed_import_closure": plan,
        "heap_start_order": starts,
        "heap_finish_order": finish_names,
        "failed_sessions": failed, "cancelled_sessions": cancelled,
        "reported_theory_completion_counts_by_heap_session": {
            key: len({theory for name, theory in printed_theories if name == key})
            for key in sorted({name for name, _ in printed_theories})
        },
        "reported_completion_milestones": {
            name: any(item.endswith("." + name) for item in milestones)
            for name in ("WordSetup", "API_H", "ArchIntermediate_H", "Kernel_Config")
        },
        "explicit_admission_diagnostic_lines": observed_admissions,
        "theorem_object_dependency_audits": 0,
        "container_exit": container_exit,
        "heap_sha256_stdout": None,
    }
    if starts:
        require(strict_observed and variant_empty_observed and len(external_ok) == len(set(external_ok)) == len(external)
                and len(inputs_ok) == len(set(inputs_ok)) == len(inputs),
                "session began without all prerequisites or effective options")
    if not successful:
        require(final_marker != "0" or container_exit != "0", "successful session flag contradicts failed proof phase")
        if pdf:
            receipt["failure_class"] = "optional_document_stage_invoked"
        elif failed:
            receipt["failure_class"] = "isabelle_session_failure"
        elif not variant_empty_observed:
            receipt["failure_class"] = "presentation_option_not_qualified"
        elif len(external_ok) != len(external):
            receipt["failure_class"] = "external_root_verification_incomplete"
        elif len(inputs_ok) != len(inputs):
            receipt["failure_class"] = "prepared_input_verification_incomplete"
        else:
            receipt["failure_class"] = "proof_run_incomplete"
        receipt["last_diagnostic_lines"] = lines[-35:]
        return receipt

    require(len(indexes) == len(pre_build) and strict_observed and variant_empty_observed,
            "missing or nonstrict runtime settings")
    require(values["isabelle_version"] == "Isabelle2025-2" and values["architecture"] == "X64"
            and 'ISABELLE_BUILD_OPTIONS=""' in raw, "unqualified prover version, target or build settings")
    require(not pdf and not failed and not cancelled and not observed_admissions,
            "successful retry reports PDF activity, session failure, cancellation or explicit admission")
    require(final_marker == container_exit == "0", "successful retry is missing its exact exit status")
    model_path = (RETRY / "local-qualification.json").relative_to(BASE["ROOT"])
    qualification = json_data(BASE["git"]("show", f"{POLICY['head']}:{model_path}"))
    require(set(plan) == qualification["first_run_listed_sessions"].keys() and len(plan) == len(set(plan)),
            "retry planned import closure differs from the checked presentation model")
    expected_heaps = POLICY["expected_new_heap_sessions"]
    require(starts == finish_names == expected_heaps,
            "the portable session build did not complete the pinned parent-chain heap targets")
    for name in ("WordSetup", "API_H", "ArchIntermediate_H", "Kernel_Config"):
        require(receipt["reported_completion_milestones"][name], f"missing generated or X64 completion milestone: {name}")
    user = values["isabelle_user"]
    heaps = values["isabelle_user_heaps"]
    require(re.fullmatch(r"/tmp/llmlang-execspec\.[a-zA-Z0-9]{8}/\.isabelle", user)
            and heaps == user + "/heaps" and values["isabelle_system_heaps"] == "/home/isabelle/Isabelle/heaps",
            "unexpected cold user heap directory or preinstalled system heap")
    digests = re.findall(rf"(?m)^([a-f0-9]{{64}})  ({re.escape(heaps)}/[^/\s]+/ExecSpec)$", raw)
    sizes = re.findall(rf"(?m)^(\d+)\t{re.escape(heaps)}$", raw)
    require(len(digests) == len(sizes) == 1 and int(sizes[0]) > 0,
            "missing unique reported fresh ExecSpec heap hash or size")
    receipt.update(heap_sha256_stdout=digests[0][0], heap_path=digests[0][1],
                   total_user_heap_tree_bytes=int(sizes[0]), heap_finish_timings=dict(finishes))
    return receipt


def verify(run, job, artifact, archive):
    marker = source_subjects()
    github = BASE["run_and_job"](run, job, POLICY)
    require(job["status"] == run["status"] == "completed", "run or job has not completed")
    require(job["conclusion"] == run["conclusion"], "job and workflow dispositions disagree")
    files, provenance = BASE["unpack"](run, artifact, archive)
    phase = root_and_proof_public(github["steps"], run["conclusion"])
    result = {"artifact": provenance, "github": github, "request_source": marker, "phase": phase,
              "scope": "upstream X64 ExecSpec retry; no theorem-object dependency inspection"}
    if phase == "input_preparation_unqualified":
        result["verdict"] = "cold_execspec_not_qualified"
        return result

    inputs, result["preparation"] = BASE["verified_preparation"](files)
    have_proof = {"proof/host.log", "proof/execspec.log", "proof/image-inspect.json"} <= files.keys()
    if not have_proof:
        require(phase != "completed_expected_phases", "successful run lacks required proof receipt")
        result["phase"] = "provision_or_container_launch_unqualified"
        result["verdict"] = "cold_execspec_not_qualified"
        return result
    image_policy = {"expected_config": POLICY["image_config"], "expected_manifest": POLICY["image_manifest"]}
    result["image"] = BASE["COMMON"]["read_image"](
        image_policy, files["proof/image-inspect.json"], files["proof/host.log"].decode())
    require(result["image"]["status"] == "checked", "pinned workbench manifest was unobserved")
    success = phase == "completed_expected_phases"
    if success:
        require(all(status["conclusion"] == "success" for status in github["steps"].values()),
                "successful retry has an incomplete required hosted step")
    result["proof"] = proof(files, inputs, success)
    if "proof/proof-disk-samples.tsv" in files:
        result["resources"] = BASE["resource_metrics"](
            files["proof/host.log"].decode(), files["proof/proof-disk-samples.tsv"], files["proof/execspec.log"].decode())
    elif success:
        raise ValueError("successful run lacks required proof resource observations")
    result["verdict"] = "cold_execspec_qualified" if success else "cold_execspec_not_qualified"
    return result


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("metadata", type=Path)
    args = cli.parse_args()
    run, jobs, artifact = (json_data((args.metadata / f"{name}.json").read_bytes())
                           for name in ("run", "jobs", "artifact"))
    job, = jobs["jobs"]
    result = verify(run, job, artifact, args.metadata / "hosted-artifact.zip")
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
