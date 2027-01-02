"""Check the pinned l4v X64 Kernel_Config.thy generator without running Isabelle."""

import argparse
from hashlib import sha1, sha256
import json
from pathlib import Path
import platform
import re
import runpy
import shutil
import subprocess
from tempfile import TemporaryDirectory
from urllib.request import urlopen

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "aba9ab759c89e485de7346b2b26695afed7fac99"
BUILD = HERE.parent / "SEL4-X64-BUILD-SCOPE-01"
CSPEC = HERE.parent / "SEL4-X64-CSPEC-INPUT-01/check.py"
CONFIG_RECIPES = {
    "gen-config-thy.py": "45b358d6a1f8ab97663b293dfd314729b82423a2",
    "no-compiler.cmake": "a06fceea2f2fdb5a514aff7ad65e46c018fd6f15",
}
PROFILES = {
    "default": [],
    "one-domain": ["INPUT_NUM_DOMAINS=1"],
    "fastpath-disabled": ["KERNEL_CMAKE_EXTRA_OPTIONS=-DKernelFastpath=OFF"],
}


def exact(path):
    """Require the local prior input to match its immutable published copy."""
    data = path.read_bytes()
    assert data == subprocess.check_output(["git", "show", f"{PIN}:{path.relative_to(ROOT)}"], cwd=ROOT)
    return data


def generate(recipe, source, environment, options):
    """Invoke the exact X64 configuration target in the given recipe directory."""
    return subprocess.run(["/usr/bin/make", "-f", "Makefile", "L4V_ARCH=X64",
                           f"SOURCE_ROOT={source}", *options, "config"],
                          cwd=recipe, env=environment, text=True, capture_output=True, check=True, timeout=45)


def forms(recipe, theory):
    """Read definitions independently and normalize only generator comment metadata."""
    content = theory.read_text()
    lead, body = content.split("\n*)\n\ndefinition ", 1)
    lead, removed = re.subn(r"(?m)^ \* Copyright \d{4}, Proofcraft Pty Ltd$", " * Copyright <YEAR>, Proofcraft Pty Ltd", lead)
    assert removed == 1 and lead.count(f"{recipe}/") == 4 and str(recipe) not in body
    normalized = lead.replace(f"{recipe}/", "<RECIPE>/") + "\n*)\n\ndefinition " + body
    parsed = {}
    pattern = r'(?m)^definition (\w+)(?: :: (\w+))? where[^\n]*\n  "\1 \\<equiv> ([^"]+)"'
    for match in re.finditer(pattern, content):
        name, kind, value = match.groups()
        assert name not in parsed
        parsed[name] = {"type": kind, "value": value}
    assert parsed and len(parsed) == sum(line.startswith("definition ") for line in content.splitlines())
    assert "imports Word_Lib.WordSetup\n" in content
    return parsed, sha256(normalized.encode()).hexdigest()


def profile(root, fetched, source, environment, options):
    """Build a fresh configuration theory and cross-check generated terms against header and JSON."""
    recipe = root / "l4v/spec/cspec/c"
    theory = root / "l4v/spec/machine/X64/Kernel_Config.thy"
    theory.parent.mkdir(parents=True)
    shutil.copytree(fetched, recipe)
    result = generate(recipe, source, environment, options)
    assert "./gen-config-thy.py" in result.stdout and "no-compiler.cmake" in result.stdout
    directory = recipe / "config-build/X64/gen_config/kernel"
    config = (directory / "gen_config.json").read_bytes()
    header = (directory / "gen_config.h").read_bytes()
    settings = json.loads(config)
    constants, digest = forms(recipe, theory)
    for key, name in (("WORD_SIZE", "CONFIG_WORD_SIZE"), ("NUM_DOMAINS", "numDomains"),
                      ("NUM_PRIORITIES", "numPriorities")):
        assert constants[name] == {"type": "nat", "value": settings[key]}
        assert re.search(rb"(?m)^#define CONFIG_" + key.encode() + rb"\s+" + settings[key].encode() + rb"\b", header)
    assert constants["config_ARCH_X86_64"]["value"] == "True"
    assert not settings["VTX"] and constants["config_VTX"]["value"] == "False"
    assert ("CONFIG_FASTPATH" in constants) == settings["FASTPATH"]
    assert (b"#define CONFIG_FASTPATH  1\n" in header) == settings["FASTPATH"]
    if settings["FASTPATH"]:
        assert constants["CONFIG_FASTPATH"] == {"type": "bool", "value": "True"}
    record = {"flags": options, "configuration_sha256": sha256(config).hexdigest(),
              "header_sha256": sha256(header).hexdigest(), "theory_sha256": digest, "constants": constants}
    return record, recipe, theory


def main():
    """Bind exact upstream recipes and record three clean profiles and one stale-target control."""
    parser = argparse.ArgumentParser(description=__doc__)
    for field in ("source_archive", "tree_metadata", "tool_root"):
        parser.add_argument(field, type=lambda raw: Path(raw).resolve(strict=True))
    args = parser.parse_args()
    exact(BUILD / "check.py")
    exact(CSPEC)
    prior = json.loads(exact(BUILD / "evidence.json"))
    helper = runpy.run_path(str(BUILD / "check.py"))
    cspec = runpy.run_path(str(CSPEC))
    _, environment, versions = helper["tools"](args.tool_root)
    versions["xmllint"]["version"] = versions["xmllint"]["version"].removeprefix(f"{args.tool_root}/usr/bin/")
    with TemporaryDirectory(prefix="llmlang-x64-config-") as path:
        root = Path(path)
        source, count = helper["checked_source"](args.source_archive, args.tree_metadata, root)
        fetched = root / "recipes"
        cspec["fetch_makefiles"](fetched)
        for name, blob in CONFIG_RECIPES.items():
            url = f"https://raw.githubusercontent.com/seL4/l4v/{cspec['L4V']}/spec/cspec/c/{name}"
            with urlopen(url, timeout=25) as response:
                raw = response.read(65537)
            assert sha1(f"blob {len(raw)}\0".encode() + raw).hexdigest() == blob
            (fetched / name).write_bytes(raw)
        (fetched / "gen-config-thy.py").chmod(0o755)
        records = {}
        for name, options in PROFILES.items():
            records[name], recipe, theory = profile(root / name, fetched, source, environment, options)
            if name == "default":
                original = theory.read_bytes()
                stale = generate(recipe, source, environment, PROFILES["one-domain"])
                assert "Nothing to be done for 'config'" in stale.stdout and theory.read_bytes() == original
        stock = records["default"]
        one = records["one-domain"]
        off = records["fastpath-disabled"]
        assert stock["configuration_sha256"] == prior["profiles"]["upstream-default"]["generated_configuration_sha256"]
        assert off["configuration_sha256"] == prior["profiles"]["fastpath-disabled"]["generated_configuration_sha256"]
        assert stock["constants"]["numDomains"]["value"] == "16" and one["constants"]["numDomains"]["value"] == "1"
        assert stock["constants"] | {"numDomains": one["constants"]["numDomains"]} == one["constants"]
        assert {key: val for key, val in stock["constants"].items() if key != "CONFIG_FASTPATH"} == off["constants"]
    print(json.dumps({
        "base_revision": PIN, "l4v_revision": cspec["L4V"], "kernel_revision": helper["UPSTREAM"],
        "recipe_git_blobs": cspec["MAKEFILES"] | CONFIG_RECIPES, "source_files_verified": count,
        "python": platform.python_version(), "tools": versions, "profiles": records,
        "make_version": subprocess.check_output(
            ["/usr/bin/make", "--version"], env=environment, text=True, timeout=10
        ).splitlines()[0],
        "isabelle_sessions_replayed": 0,
        "stale_default_to_one_domain": {"stdout": stale.stdout.strip(), "unchanged": True, "numDomains": 16},
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
