"""Prepare the exact X64 ASpec inputs and compare to the paired local qualification."""

import argparse
import json
import os
from pathlib import Path
import resource
import runpy
import subprocess
import time

HERE = Path(__file__).resolve().parent
RT = HERE.parent
INPUT_STUDY = RT / "X64-ASPEC-COLD-INPUT-01"
LOCAL = INPUT_STUDY / "first/receipt.json"
LOCAL_SHA256 = "44ec8c191d059733e69f9f6219ee98662bb47cb4b7b8154b285fd02f7dc07a1e"
EXEC = runpy.run_path(str(RT / "X64-EXECSPEC-COLD-INPUT-01/prepare.py"))
COMMAND = ["make", "-C", "spec", "L4V_ARCH=X64", "ASpec-files", "design-spec"]


def require(condition, explanation):
    if not condition:
        raise ValueError(explanation)


def expected_receipt():
    require(EXEC["sha"](LOCAL) == LOCAL_SHA256, "pinned local ASpec receipt changed")
    return json.loads(LOCAL.read_bytes())


def compare_documents(local, generated):
    for key in ("root_direct_documents", "root_direct_theories", "tracked",
                "release_git_file", "tex_indirect_checkout_revision"):
        require(generated[key] == local[key], f"ASpec source or ROOT metadata differs: {key}")
    require(generated["generated"].keys() == local["generated"].keys(), "ASpec generated document set differs")
    for name, entry in generated["generated"].items():
        if name != "spec/abstract/document/git-root.tex":
            require(entry == local["generated"][name], f"ASpec generated version or revision differs: {name}")


def compare_design(local, generated):
    require(generated["exact_baseline_matches"] == 75 and generated["design_count"] == 72,
            "required baseline design or config matches are absent")
    special = local["machine_file"]
    require(generated["machine_file"] == special == EXEC["MACHINE"], "unexpected machine file")
    require(generated["files"].keys() == local["files"].keys(), "underlying ExecSpec input inventory differs")
    for path, record in generated["files"].items():
        if path != special:
            require(record == local["files"][path], f"underlying ExecSpec bytes changed: {path}")
    comparison = generated["machine_metadata_normalized"]
    expected = local["machine_metadata_normalized"]
    require(comparison.keys() == expected.keys(), "incomplete machine metadata")
    require(generated["files"][special] == {"bytes": comparison["theory_bytes"],
                                            "sha256": comparison["exact_machine_theory_sha256"]},
            "machine metadata differs from exact file")
    require(all(comparison[key] == expected[key] for key in comparison.keys()
                - {"exact_machine_theory_sha256", "theory_bytes"}), "normalized Kernel_Config differs")


def prepare(root, output):
    local = expected_receipt()
    aspec = runpy.run_path(str(INPUT_STUDY / "run.py"))
    EXEC["require_pinned"](root)
    checkout, kernel = root / "l4v", root / "seL4"
    require(not any((checkout / name).exists() or (checkout / name).is_symlink()
                    for name in aspec["FRESH_DOCS"]), "stale ASpec document output")
    inherited = ("PATH", "LD_LIBRARY_PATH", "PYTHONPATH")
    environment = {key: os.environ[key] for key in inherited if key in os.environ}
    output.mkdir(parents=True, exist_ok=True)
    guard = output / "unexpected-isabelle"
    guard_log = output / "unexpected-isabelle-invocations.txt"
    require(not guard.exists() and not guard_log.exists(), "stale generator guard state")
    guard.write_text(aspec["GUARD"])
    guard.chmod(0o700)
    environment.update(LC_ALL="C", TZ="UTC", USER="llmlang-probe", PYTHONDONTWRITEBYTECODE="1",
                       GIT_CONFIG_NOSYSTEM="1", GIT_CONFIG_GLOBAL="/dev/null",
                       ISABELLE_HOME=str(output / "no-isabelle-home"),
                       ISABELLE_TOOL=str(guard), ISABELLE_PROCESS=str(guard), ASPEC_GUARD_LOG=str(guard_log),
                       ISABELLE_OUTPUT=str(output / "unused-heap-output"))
    tool_pins = EXEC["tools"](environment)
    before = resource.getrusage(resource.RUSAGE_CHILDREN)
    started = time.monotonic_ns()
    with (output / "generate.log").open("w") as log:
        subprocess.run(COMMAND, cwd=checkout, env=environment, stdout=log, stderr=subprocess.STDOUT,
                       timeout=240, check=True)
    elapsed_ms = (time.monotonic_ns() - started) // 1_000_000
    usage = resource.getrusage(resource.RUSAGE_CHILDREN)
    cpu = usage.ru_utime + usage.ru_stime - before.ru_utime - before.ru_stime
    require(not guard_log.exists(), "input preparation attempted to use Isabelle")
    guard.unlink()
    for source in (checkout, kernel):
        subprocess.run(["git", "-C", source, "diff", "--quiet", "HEAD"], check=True)
    docs, theories, dependencies = aspec["root_inventory"](checkout)
    receipt = aspec["new_document_receipt"](checkout, kernel, docs, theories)
    design = aspec["prior_receipt"](HERE.parents[3], checkout, EXEC)
    compare_documents(local, receipt)
    compare_design(local["execspec_projection"], design)
    require(dependencies == local["aspec_direct_session_dependencies"], "ASpec session imports differ")
    require({key: EXEC["git"](root / key, "rev-parse", "HEAD^{tree}") for key in EXEC["PINS"]}
            == local["source_trees"], "prepared source tree identities differ")
    manifest_names = set(design["files"]) | set(docs) | set(theories) | set(receipt["tracked"]) | set(receipt["generated"])
    manifest = "".join(f"{EXEC['sha'](checkout / name)}  {name}\n" for name in sorted(manifest_names))
    (output / "proof-inputs.sha256").write_text(manifest)
    receipt.update(selected_session="ASpec", source_commits=EXEC["PINS"], source_trees=local["source_trees"],
                   local_aspec_preparation_receipt_sha256=LOCAL_SHA256, prep_tools=tool_pins,
                   generation_wall_milliseconds=elapsed_ms, generation_cpu_milliseconds=int(cpu * 1000),
                   generation_max_child_rss_kib=usage.ru_maxrss, aspec_direct_session_dependencies=dependencies,
                   command=COMMAND, execspec_projection=design, fresh_manifest_entries=len(manifest_names),
                   exact_checkout_path=str(checkout), local_isabelle_sessions_executed=0,
                   proof_input_manifest_sha256=EXEC["sha"](output / "proof-inputs.sha256"))
    (output / "preparation.json").write_text(json.dumps(receipt, indent=2, sort_keys=True) + "\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source_root", type=lambda raw: Path(raw).resolve(strict=True))
    parser.add_argument("output", type=lambda raw: Path(raw).resolve())
    args = parser.parse_args()
    require(not args.output.is_relative_to(args.source_root), "receipt output must lie outside the source pair")
    prepare(args.source_root, args.output)


if __name__ == "__main__":
    main()
