"""Bind a fresh build to the release, tools, generated inputs and strict settings."""
import hashlib
import json
from pathlib import Path
import subprocess

study = Path(__file__).resolve().parent
pins = json.loads((study.parent / 'split-01/launch-pins.json').read_text())


def output(*args):
    return subprocess.check_output(args, text=True).strip()


def require(actual, expected, label):
    if actual != expected:
        raise SystemExit(f"{label}: {actual!r} != {expected!r}")
    print(label, repr(actual))


def digest(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, 'sha256').hexdigest()


for repo in ("l4v", "seL4"):
    for field, ref in (("commit", "HEAD"), ("tree", "HEAD^{tree}")):
        require(output("git", "-C", repo, "rev-parse", ref), pins["pins"][repo][field], repo + "." + field)
    subprocess.run(["git", "-C", repo, "diff", "--quiet", "HEAD"], check=True)
bench = Path("isabelle").resolve().parent
for path, sha in pins["workbench_files"].items():
    require(digest(bench / path), sha, path)
for row in pins["system_heaps"]:
    require(digest(bench / row["path"]), row["sha256"], row["path"])
for name, expected in pins["strict_options"].items():
    require(output("isabelle/bin/isabelle", "options", "-b", "-g", name), expected, name)
for key, value in {
    "L4V_ARCH": "X64", "ML_OPTIONS": "--minheap 500 --maxheap 12200",
    "ISABELLE_TOOL_JAVA_OPTIONS": "-Djava.awt.headless=true -Xms256m -Xmx2g -Xss16m",
    "RT38_C_INPUT_DIR": str(Path("l4v/spec/cspec/c/build/X64").resolve()),
    "RT38_PARSER_INPUT_DIR": str(Path("l4v/tools/c-parser/umm_heap/X64").resolve()),
}.items():
    require(output("isabelle/bin/isabelle", "getenv", "-b", key), value, key)
flags = ("QUICK_AND_DIRTY AINVS_QUICK_AND_DIRTY CREFINE_QUICK_AND_DIRTY "
         "REFINE_QUICK_AND_DIRTY SKIP_AINVS_PROOFS SKIP_DUPLICATED_PROOFS "
         "SKIP_REFINE_PROOFS SORRY_BITFIELD_PROOFS SORRY_MODIFIES_PROOFS "
         "L4V_ARCH_IS_ARM MOO L4V_FEATURES L4V_PLAT INPUT_NUM_DOMAINS CONFIG "
         "TOOLPREFIX CROSS_COMPILER_PREFIX ISABELLE_BUILD_OPTIONS")
require(output("isabelle/bin/isabelle", "getenv", "-b", *flags.split()), "", "overrides")
require(json.loads(output("python3", study.parent / "audit-c-inputs.py", "l4v", "seL4")),
        json.loads((study.parent / "c-input-coverage.json").read_text()), "PC99")
