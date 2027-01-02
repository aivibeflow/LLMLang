"""Reproduce the exact l4v X64 CSpec preprocessor target without starting Isabelle."""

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
PREVIOUS = HERE.parent / "SEL4-X64-BUILD-SCOPE-01/check.py"
L4V = "12c300e75bb0ca0c82f76496fafacd7e614c0aba"
BASE = "6260e108be37ff6206b82ba42c2e56d5e34fef1f"
MAKEFILES = {
    "Makefile": "ceaf73a3b87f4f0aa8175c871c80d68a7cf7b855",
    "kernel.mk": "a2bd6b43ee7aed4c8f444c46cb4af9ad03bc8b77",
}


def fetch_makefiles(scope):
    """Retrieve and check the two upstream recipe blobs used for preprocessing."""
    scope.mkdir(parents=True)
    for label, expected in MAKEFILES.items():
        address = f"https://raw.githubusercontent.com/seL4/l4v/{L4V}/spec/cspec/c/{label}"
        with urlopen(address, timeout=25) as response:
            source = response.read(65537)
        assert len(source) <= 65536 and sha1(f"blob {len(source)}\0".encode() + source).hexdigest() == expected
        (scope / label).write_bytes(source)


def normalized(source, build, material):
    """Replace only exact absolute source and build paths in preprocessor line markers."""
    prefixes = {str(source).encode() + b"/": b"<SOURCE>/", str(build).encode() + b"/": b"<BUILD>/"}
    result = []
    for line in material.splitlines(keepends=True):
        for path, label in prefixes.items():
            if path in line:
                assert re.match(rb'^# [0-9]+ "', line), line
                line = line.replace(path, label)
        result.append(line)
    return b"".join(result)


def preprocess(root, recipe, source, toolset, env, domains):
    """Build the exact l4v preprocessing target and independently compare the named CMake output."""
    directory = root / f"cspec-{domains}"
    target = directory / "kernel_all.c_pp"
    overrides = ["INPUT_NUM_DOMAINS=1"] if domains == "1" else []
    command = ["/usr/bin/make", "-f", "Makefile", f"KERNEL_BUILD_ROOT={directory}", "L4V_ARCH=X64",
               f"L4V_REPO_PATH={recipe.parents[2]}", f"SOURCE_ROOT={source}", *overrides, str(target)]
    result = subprocess.run(command, cwd=recipe, env=env, check=True, text=True, capture_output=True, timeout=90)
    assert "ninja kernel_all_pp_wrapper" in result.stdout and "cp -a" in result.stdout
    raw = target.read_bytes()
    assert raw == (directory / "kernel_all_pp.c").read_bytes()
    config = json.loads((directory / "gen_config/kernel/gen_config.json").read_text())
    assert config["NUM_DOMAINS"] == ("1" if domains == "1" else "16")
    assert config["ARCH_X86_64"] and config["PLAT_PC99"] and config["FASTPATH"] and not config["VTX"]
    body = normalized(source, directory, raw)

    direct = root / f"direct-{domains}"
    preset = source / "configs/X64_verified.cmake"
    options = ["-DKernelNumDomains=1"] if domains == "1" else []
    subprocess.run([toolset["cmake"], "-S", source, "-B", direct, "-G", "Ninja", "-C", preset, *options],
                   env=env, check=True, capture_output=True, timeout=30)
    subprocess.run([toolset["ninja"], "-C", direct, "-j2", "kernel_all_pp_wrapper"],
                   env=env, check=True, capture_output=True, timeout=60)
    direct_config = json.loads((direct / "gen_config/kernel/gen_config.json").read_text())
    assert config == direct_config
    comparison = normalized(source, direct, (direct / "kernel_all_pp.c").read_bytes())
    assert comparison == body
    return {"domain_override": overrides, "generated_kernel_domains": config["NUM_DOMAINS"],
            "fastpath": config["FASTPATH"], "normalized_bytes": len(body),
            "normalized_cspec_sha256": sha256(body).hexdigest(), "direct_cmake_matches": comparison == body,
            "kernel_all_c_pp_matches_raw_preprocessed": raw == (directory / "kernel_all_pp.c").read_bytes()}


def main():
    """Use an exact upstream preprocessing recipe and compare artifacts in two domain profiles."""
    cli = argparse.ArgumentParser(description=__doc__)
    for name in ("source_archive", "tree_metadata", "tool_root"):
        cli.add_argument(name, type=lambda raw: Path(raw).resolve(strict=True))
    args = cli.parse_args()
    helper_source = PREVIOUS.read_bytes()
    assert helper_source == subprocess.check_output(["git", "show", f"{BASE}:{PREVIOUS.relative_to(ROOT)}"], cwd=ROOT)
    helper = runpy.run_path(str(PREVIOUS))
    toolset, env, versions = helper["tools"](args.tool_root)
    versions["xmllint"]["version"] = versions["xmllint"]["version"].removeprefix(
        f"{args.tool_root}/usr/bin/"
    )
    with TemporaryDirectory(prefix="llmlang-x64-cspec-input-") as scratch:
        root = Path(scratch)
        source, count = helper["checked_source"](args.source_archive, args.tree_metadata, root)
        recipe = root / "l4v/spec/cspec/c"
        fetch_makefiles(recipe)
        rows = {scope: preprocess(root, recipe, source, toolset, env, scope) for scope in ("default", "1")}
    assert rows["default"]["normalized_cspec_sha256"] != rows["1"]["normalized_cspec_sha256"]
    print(json.dumps({
        "base_revision": BASE, "python": platform.python_version(), "l4v_revision": L4V,
        "kernel_revision": helper["UPSTREAM"], "verified_kernel_sources": count, "makefile_blobs": MAKEFILES,
        "artifacts": rows, "tools": versions,
        "make_version": subprocess.check_output(["/usr/bin/make", "--version"], env=env, text=True).splitlines()[0],
        "isabelle_sessions_replayed": 0,
    }, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
