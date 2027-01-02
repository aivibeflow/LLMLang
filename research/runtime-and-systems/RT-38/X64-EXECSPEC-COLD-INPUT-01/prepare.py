"""Run the stock X64 design-spec target and bind the resulting ExecSpec inputs."""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import resource
import runpy
import shutil
import subprocess
import time

HERE = Path(__file__).resolve().parent
RT = HERE.parent
PINS = {
    "l4v": "12c300e75bb0ca0c82f76496fafacd7e614c0aba",
    "seL4": "62e345c240a15671484530b4e6e069ce266c28d7",
}
DESIGN = RT / "SEL4-X64-PROOF-INPUT-READY-01/evidence.json"
CONFIG = RT / "SEL4-X64-KERNEL-CONFIG-01/evidence.json"
MACHINE = "spec/machine/X64/Kernel_Config.thy"
HEADER = "spec/cspec/c/config-build/X64/gen_config/kernel/gen_config.h"
SETTINGS = "spec/cspec/c/config-build/X64/gen_config/kernel/gen_config.json"
LAYOUT = {"common": "spec/design", "arch": "spec/design/X64", "machine": "spec/machine/X64"}
COMMAND = ["make", "-C", "spec", "L4V_ARCH=X64", "design-spec"]


def git(path, *args):
    return subprocess.check_output(["git", "-C", path, *args], text=True).strip()


def generated_entries():
    prior = json.loads(DESIGN.read_bytes())["generated_theories"]
    projections = {"common": prior["common"], **prior["specific"]["X64"]}
    return {f"{LAYOUT[category]}/{name}": row for category, files in projections.items()
            for name, row in files.items()}


def sha(path):
    return sha256(path.read_bytes()).hexdigest()


def no_stale_output(checkout):
    paths = (*generated_entries(), MACHINE, "spec/design/version", "spec/cspec/c/config-build/X64")
    for name in paths:
        path = checkout / name
        if path.exists() or path.is_symlink():
            raise ValueError(f"generated input already exists: {name}")


def require_pinned(root):
    for name, version in PINS.items():
        path = root / name
        if git(path, "rev-parse", "HEAD") != version:
            raise ValueError(f"wrong {name} revision")
        if git(path, "status", "--porcelain=v1", "--untracked-files=all"):
            raise ValueError(f"{name} checkout must start clean")
    no_stale_output(root / "l4v")


def tools(environment):
    pins = {}
    for name in ("make", "cmake", "ninja", "gcc", "cpp", "rsync", "git", "python3"):
        resolved = shutil.which(name, path=environment["PATH"])
        if resolved is None:
            raise ValueError(f"required preparation executable not found: {name}")
        path = Path(resolved)
        process = subprocess.run([path, "--version"], env=environment, check=True, capture_output=True, text=True)
        pins[name] = {"version": process.stdout.splitlines()[0], "sha256": sha(path)}
    return pins


def compare_inputs(checkout):
    files = generated_entries()
    assert len(files) == 72
    for name, expected in files.items():
        path = checkout / name
        if expected != {"bytes": path.stat().st_size, "sha256": sha(path)}:
            raise ValueError(f"prior generated input differs: {name}")
    configuration = json.loads(CONFIG.read_bytes())["profiles"]["default"]
    helper = runpy.run_path(str(CONFIG.with_name("check.py")))
    constants, normalized = helper["forms"](checkout / "spec/cspec/c", checkout / MACHINE)
    if constants != configuration["constants"] or normalized != configuration["theory_sha256"]:
        raise ValueError("default generated Kernel_Config theory differs")
    if sha(checkout / SETTINGS) != configuration["configuration_sha256"]:
        raise ValueError("default generated machine JSON differs")
    if sha(checkout / HEADER) != configuration["header_sha256"]:
        raise ValueError("default generated machine header differs")
    return files, {
        "normalized_theory_sha256": normalized, "definitions": constants,
        "exact_machine_theory_sha256": sha(checkout / MACHINE),
        "machine_configuration_json_sha256": sha(checkout / SETTINGS),
        "machine_configuration_header_sha256": sha(checkout / HEADER),
        "theory_bytes": (checkout / MACHINE).stat().st_size,
    }


def source_bytes(root):
    total = 0
    for project in PINS:
        for path in (root / project).rglob("*"):
            if path.is_symlink() or path.is_file():
                total += path.lstat().st_size
    return total


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("source_root", type=lambda raw: Path(raw).resolve(strict=True))
    cli.add_argument("output", type=Path)
    args = cli.parse_args()
    root, output = args.source_root, args.output.resolve()
    assert output != root and not output.is_relative_to(root)
    output.mkdir(parents=True, exist_ok=True)
    require_pinned(root)
    inherited = ("PATH", "LD_LIBRARY_PATH", "PYTHONPATH")
    env = {key: os.environ[key] for key in inherited if key in os.environ}
    env.update(LC_ALL="C", TZ="UTC", USER="llmlang-probe", PYTHONDONTWRITEBYTECODE="1")
    tool_pins = tools(env)
    before = source_bytes(root)
    before_usage = resource.getrusage(resource.RUSAGE_CHILDREN)
    started = time.monotonic_ns()
    with (output / "generate.log").open("w") as log:
        subprocess.run(COMMAND, cwd=root / "l4v", env=env, stdout=log, stderr=subprocess.STDOUT,
                       timeout=240, check=True)
    duration_ms = (time.monotonic_ns() - started) // 1_000_000
    usage = resource.getrusage(resource.RUSAGE_CHILDREN)
    cpu_ms = int((usage.ru_utime + usage.ru_stime - before_usage.ru_utime - before_usage.ru_stime) * 1000)
    after = source_bytes(root)
    for name in PINS:
        subprocess.run(["git", "-C", root / name, "diff", "--quiet", "HEAD"], check=True)
    checkout = root / "l4v"
    files, config = compare_inputs(checkout)
    word = "lib/Word_Lib/X64/WordSetup.thy"
    manifest_paths = [*files, MACHINE, HEADER, SETTINGS, word]
    manifest = "".join(f"{sha(checkout / path)}  {path}\n" for path in sorted(manifest_paths))
    (output / "proof-inputs.sha256").write_text(manifest)
    record = {
        "source_commits": PINS, "command": COMMAND,
        "git_tree_roots": {name: git(root / name, "rev-parse", "HEAD^{tree}") for name in PINS},
        "tools": tool_pins, "generation_wall_milliseconds": duration_ms, "generation_cpu_milliseconds": cpu_ms,
        "generation_max_child_rss_kib": usage.ru_maxrss,
        "source_and_generated_file_lengths_bytes": {"before": before, "after": after},
        "design_files": files, "design_bytes": sum(row["bytes"] for row in files.values()),
        "config": config, "word_setup": {"path": word, "git_blob": git(checkout, "hash-object", word),
                                        "sha256": sha(checkout / word)},
        "local_isabelle_sessions_executed": 0, "proof_input_manifest_sha256": sha(output / "proof-inputs.sha256"),
    }
    (output / "preparation.json").write_text(json.dumps(record, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
