"""Generate the pinned X64 bitfield definitions and locate the UMM build boundary."""

import argparse
from hashlib import sha1, sha256
import json
from pathlib import Path
import platform
import re
import runpy
import subprocess
from tempfile import TemporaryDirectory
from urllib.request import urlopen

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "8de816e696d90974c3171791de2bd67137618f07"
BUILD = HERE.parent / "SEL4-X64-BUILD-SCOPE-01/check.py"
CSPEC = HERE.parent / "SEL4-X64-CSPEC-INPUT-01"
UMM = "eab0eede2a914f0d04f4a198c8b155c3359031c0"
DEFINITIONS = (
    "generated/arch/object/structures_defs.thy",
    "generated/plat_mode/machine/hardware_defs.thy",
    "generated/sel4/shared_types_defs.thy",
)
PROFILES = {
    "default": [],
    "one-domain": ["INPUT_NUM_DOMAINS=1"],
    "fastpath-disabled": ["KERNEL_CMAKE_EXTRA_OPTIONS=-DKernelFastpath=OFF"],
}


def exact(path):
    """Check a previous local runner or result at its immutable evidence location."""
    material = path.read_bytes()
    assert material == subprocess.check_output(["git", "show", f"{PIN}:{path.relative_to(ROOT)}"], cwd=ROOT)
    return material


def build(case, recipe, source, tools, env, flags):
    """Generate all registered definition theories and record the proof target's missing dependency."""
    directory = case / "build"
    prefix = ["/usr/bin/make", "-f", "Makefile", "L4V_ARCH=X64", f"L4V_REPO_PATH={recipe.parents[2]}",
              f"SOURCE_ROOT={source}", f"KERNEL_BUILD_ROOT={directory}", *flags]
    subprocess.run([*prefix, str(directory / "kernel_all.c_pp")],
                   cwd=recipe, env=env, check=True, capture_output=True, timeout=90)
    command = [tools["ninja"], "-C", directory]
    subprocess.run([*command, "-j2", *DEFINITIONS], env=env, check=True, capture_output=True, timeout=60)
    umm_dependencies = {}
    outputs = {}
    for target in DEFINITIONS:
        proof = target.replace("_defs.thy", "_proofs.thy")
        query = subprocess.check_output([*command, "-t", "query", proof], env=env, text=True, timeout=10)
        dep = [line.strip() for line in query.splitlines() if Path(line.strip()).name == "umm_types.txt"]
        assert len(dep) == 1 and (directory / dep[0]).resolve() == directory / "umm_types.txt"
        umm_dependencies[proof] = "umm_types.txt"
        assert not (directory / proof).exists()
        output = directory / target
        material = output.read_bytes()
        name, imported = material.decode().splitlines()[:2]
        assert name == f"theory {output.stem}"
        assert (output.parent / re.fullmatch(r'imports "(.*)"', imported)[1]).resolve() == (
            recipe.parent / "KernelState_C"
        )
        assert not re.search(rb"\b(?:sorry|oops|axiomatization)\b", material)
        outputs[target] = {"bytes": len(material), "sha256": sha256(material).hexdigest(),
                           "record_commands": len(re.findall(rb"(?m)^record ", material)),
                           "lemma_commands": len(re.findall(rb"(?m)^lemma ", material)),
                           "definition_commands": len(re.findall(rb"(?m)^definition ", material))}
    whole = subprocess.run([*command, "-j2", "kernel_theories"], env=env,
                           text=True, capture_output=True, timeout=20)
    diagnostic = re.search(r"(?m)^ninja: error: '(?:[^'\n]*/)?umm_types\.txt', needed by "
                           r"'([^'\n]+)', missing and no known rule to make it$", whole.stderr)
    assert whole.returncode == 1 and diagnostic
    assert not (directory / "umm_types.txt").exists()
    settings = json.loads((directory / "gen_config/kernel/gen_config.json").read_bytes())
    return directory, {"domains": settings["NUM_DOMAINS"], "fastpath": settings["FASTPATH"],
                       "definitions": outputs, "proof_dependencies": umm_dependencies,
                       "kernel_theories": {"exit": whole.returncode, "missing": "umm_types.txt",
                                           "needed_by": diagnostic[1]}}


def main():
    """Bind the generation to exact upstream and earlier CSpec inputs."""
    parser = argparse.ArgumentParser(description=__doc__)
    for field in ("source_archive", "tree_metadata", "tool_root"):
        parser.add_argument(field, type=lambda raw: Path(raw).resolve(strict=True))
    args = parser.parse_args()
    exact(BUILD)
    exact(CSPEC / "check.py")
    previously = json.loads(exact(CSPEC / "evidence.json"))
    helper = runpy.run_path(str(BUILD))
    cspec = runpy.run_path(str(CSPEC / "check.py"))
    toolset, env, versions = helper["tools"](args.tool_root)
    versions["xmllint"]["version"] = versions["xmllint"]["version"].removeprefix(f"{args.tool_root}/usr/bin/")
    with urlopen(f"https://raw.githubusercontent.com/seL4/l4v/{cspec['L4V']}/spec/cspec/mk_umm_types.py",
                 timeout=25) as response:
        umm = response.read(65537)
    assert sha1(f"blob {len(umm)}\0".encode() + umm).hexdigest() == UMM
    assert b'os.environ["ISABELLE_TOOL"], "build", "-c"' in umm
    with TemporaryDirectory(prefix="llmlang-x64-bitfield-defs-") as path:
        root = Path(path)
        source, count = helper["checked_source"](args.source_archive, args.tree_metadata, root)
        rows = {}
        default_definitions = None
        for name, flags in PROFILES.items():
            case = root / f"case-{name}"
            recipe = case / "l4v/spec/cspec/c"
            cspec["fetch_makefiles"](recipe)
            built, rows[name] = build(case, recipe, source, toolset, env, flags)
            raw = (built / "kernel_all.c_pp").read_bytes()
            digest = sha256(cspec["normalized"](source, built, raw)).hexdigest()
            rows[name]["c_input_sha256"] = digest
            known = {"default": "default", "one-domain": "1"}.get(name)
            if known:
                assert digest == previously["artifacts"][known]["normalized_cspec_sha256"]
            generated = [(built / target).read_bytes() for target in DEFINITIONS]
            if name == "default":
                default_definitions = generated
            else:
                assert generated == default_definitions
    assert [(row["domains"], row["fastpath"]) for row in rows.values()] == [("16", True), ("1", True), ("16", False)]
    assert len({row["c_input_sha256"] for row in rows.values()}) == len(PROFILES)
    print(json.dumps({"base_revision": PIN, "l4v_revision": cspec["L4V"], "kernel_revision": helper["UPSTREAM"],
                      "l4v_recipe_git_blobs": cspec["MAKEFILES"] | {"mk_umm_types.py": UMM},
                      "verified_kernel_sources": count,
                      "python": platform.python_version(), "tools": versions, "profiles": rows,
                      "definitions_byte_equal_across_profiles": True,
                      "isabelle_sessions_replayed": 0, "generated_proof_theories": 0},
                     sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
