"""Replay the PC99 VT-x and VT-d configuration and provider projections."""

import argparse
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import platform
import re
import runpy
import shutil
import subprocess
from tempfile import TemporaryDirectory
from xml.etree import ElementTree

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
BASE = "e0e1dfb32d147ccb9d9ada361a08d8c8d3f6783c"
BUILD = HERE.parent / "SEL4-X64-BUILD-SCOPE-01"
PROVIDERS = {
    "VTX": {
        "src/arch/x86/object/vcpu.c": ("vcpu_init", "invept", "invalidateVPID"),
        "src/arch/x86/kernel/ept.c": ("decodeX86EPTInvocation", "decodeX86EPTPTInvocation"),
    },
    "IOMMU": {
        "src/arch/x86/object/iospace.c": ("decodeX86IOPTInvocation", "decodeX86IOSpaceInvocation"),
        "src/plat/pc99/machine/intel-vtd.c": ("vtd_init", "invalidate_context_cache", "invalidate_iotlb"),
    },
}
LABELS = {"VTX": ("X86PageMapEPT", "TCBSetEPTRoot", "X86VCPUSetTCB", "X86VCPUReadVMCS", "X86EPTPTMap"),
          "IOMMU": ("X86IOPageTableMap", "X86IOPageTableUnmap", "X86PageMapIO")}
GUEST_LABELS = ("X86VCPUReadMSR", "X86VCPUWriteMSR")
GUEST_XML = "libsel4/sel4_arch_include/x86_64/interfaces/object-api-sel4-arch.xml"
CACHE = {"KernelVTX": "VTX", "KernelIOMMU": "IOMMU", "KernelX86_64VTX64BitGuests": "X86_64_VTX_64BIT_GUESTS",
         "KernelVerificationBuild": "VERIFICATION_BUILD", "KernelMaxVPIDs": "MAX_VPIDS",
         "KernelMaxRMRREntries": "MAX_RMRR_ENTRIES"}


def sha(body):
    """Identify exact input and normalized output bytes."""
    return sha256(body).hexdigest()


def exact(path):
    """Verify pre-existing LLMLang dependencies against the immutable base."""
    blob = subprocess.check_output(["git", "show", f"{BASE}:{path.relative_to(ROOT)}"], cwd=ROOT)
    assert blob == path.read_bytes()
    return blob


def run(command, root, env, *, stdin=None):
    """Run one configure, preprocess or assembly-emission step deterministically."""
    result = subprocess.run(command, cwd=root, env=env, text=True, input=stdin, capture_output=True,
                            timeout=70, check=True)
    assert not result.stderr, result.stderr
    return result.stdout


def lines_by_file(raw, wanted):
    """Collect only lines with physical source identities selected from GCC line markers."""
    current = None
    parts = {path: [] for path in wanted}
    for line in raw.splitlines():
        marker = re.match(r'^# \d+ "([^"]+)"', line)
        if marker:
            current = marker[1]
        elif current in parts:
            parts[current].append(line)
    return {path: "\n".join(lines) for path, lines in parts.items()}


def definitions(text, names):
    """Select anchored C definitions and exclude prototypes, calls and dispatch references."""
    result = []
    for name in names:
        pattern = rf"(?m)^[a-zA-Z_][^\n;{{}}]*\b{re.escape(name)}\([^;{{}}]*\)\s*\{{"
        found = re.findall(pattern, text)
        assert len(found) <= 1, name
        if found:
            result.append(name)
    return result


def configured(input_profile, directory, env, gcc):
    """Cross-check realized options through cache, JSON and C-language macros."""
    verification, vtx, iommu, guest = input_profile
    expected = {"VTX": vtx and not verification, "IOMMU": iommu and not verification,
                "X86_64_VTX_64BIT_GUESTS": guest and vtx and not verification,
                "VERIFICATION_BUILD": verification, "MAX_VPIDS": "1024" if vtx and not verification else "0",
                "MAX_RMRR_ENTRIES": "32" if iommu and not verification else "1"}
    config_path = directory / "gen_config/kernel/gen_config.json"
    config = config_path.read_bytes()
    properties = json.loads(config)
    assert (properties["ARCH_X86_64"], properties["PLAT_PC99"], properties["MAX_NUM_NODES"],
            properties["KERNEL_MCS"], properties["FASTPATH"], properties["DEBUG_BUILD"]) == (
                True, True, "1", False, False, False)
    observed = {key: properties[key] for key in expected}
    assert observed == expected, (input_profile, observed, expected)
    cache = (directory / "CMakeCache.txt").read_text()
    entries = {}
    for name, key in CACHE.items():
        match = re.search(rf"(?m)^{name}:(\w+)=(.*)$", cache)
        assert match and match[2] == ({True: "ON", False: "OFF"}.get(expected[key], expected[key])), (name, match)
        entries[name] = {"type": match[1], "value": match[2]}
    for name in ("KernelVTX", "KernelIOMMU"):
        assert entries[name]["type"] == ("INTERNAL" if verification else "BOOL"), name
    header = directory / "gen_config/kernel/gen_config.h"
    view = run([gcc, "-dM", "-E", "-x", "c", "-include", header, "-"], directory, env, stdin="")
    macros = dict(re.findall(r"(?m)^#define CONFIG_(\w+) (.*)$", view))
    selected = {key: macros.get(key) for key in expected}
    assert selected == {key: (("1" if value else None) if type(value) is bool else value)
                        for key, value in expected.items()}, selected
    return {"json_sha256": sha(config), "header_sha256": sha(header.read_bytes()),
            "realized": observed, "cache": entries, "preprocessor_macros": selected}


def enum_projection(raw, directory, env, gcc, features):
    """Require the active invocation-label membership and independently emit its numeric constants."""
    header = directory / "gen_headers/arch/api/invocation.h"
    guest_header = directory / "gen_headers/arch/api/sel4_invocation.h"
    fragments = lines_by_file(raw, {str(header), str(guest_header)})

    def enum_members(fragment, name):
        """Read members from the selected preprocessed header enum in declaration order."""
        value_body = re.search(rf"enum {name}\s*\{{([^}}]+)\}};", fragment)[1]
        return re.findall(r"(?m)^\s*(\w+)\s*(?:=[^,]+)?\s*,", value_body)

    members = enum_members(fragments[str(header)], "arch_invocation_label")
    guest_members = enum_members(fragments[str(guest_header)], "sel4_arch_invocation_label")
    expected = {label for feature, labels in LABELS.items() if features[feature] for label in labels}
    all_labels = {label for labels in LABELS.values() for label in labels}
    assert set(members) & all_labels == expected, (set(members) & all_labels, expected)
    guests = set(GUEST_LABELS) if features["X86_64_VTX_64BIT_GUESTS"] else set()
    assert set(guest_members) & set(GUEST_LABELS) == guests
    expected |= guests
    order = {"arch": members, "sel4_arch": guest_members}
    if not expected:
        return {}, order
    probe = '#include <arch/api/invocation.h>\n' + "".join(
        f"const int observation_{label} = {label};\n" for label in sorted(expected))
    assembly = run([gcc, "-S", "-O0", "-x", "c", "-I", directory / "gen_headers",
                    "-include", directory / "gen_config/kernel/gen_config.h", "-o", "-", "-"],
                   directory, env, stdin=probe)
    ordinals = dict((name, int(number)) for name, number in
                    re.findall(r"(?m)^observation_(\w+):\s*\n\s*\.long\s+(\d+)$", assembly))
    assert ordinals.keys() == expected, ordinals
    return ordinals, order


def projection(root, source, directory, requested, commands, env, helper):
    """Observe exact preprocessed providers for a pinned configure-only kernel profile."""
    verification, vtx, iommu, guest = requested
    options = {"KernelVerificationBuild": verification, "KernelVTX": vtx, "KernelIOMMU": iommu,
               "KernelX86_64VTX64BitGuests": guest, "KernelFastpath": False, "KernelDebugBuild": False}
    flags = [f"-D{name}={'ON' if enabled else 'OFF'}" for name, enabled in options.items()]
    run([commands["cmake"], "-S", source, "-B", directory, "-G", "Ninja", "-C",
         source / "configs/X64_verified.cmake", *flags], root, env)
    config = configured(requested, directory, env, commands["gcc"])
    run([commands["ninja"], "-C", directory, "-j1", "kernel_all_pp_wrapper"], root, env)
    assert not (directory / "kernel.elf").exists()
    provider_sources = {path: (feature, names) for feature, group in PROVIDERS.items() for path, names in group.items()}
    combined = (directory / "kernel_all.c").read_text()
    for path in provider_sources:
        assert f'#line 1 "{source / path}"' in combined, path
    raw_path = directory / "kernel_all_pp.c"
    raw = raw_path.read_bytes()
    normalized = helper["normalize_preprocessed"](raw, root)
    active = lines_by_file(raw.decode(), {str(source / path) for path in provider_sources})
    found = {}
    for path, (feature, candidates) in provider_sources.items():
        present = definitions(active[str(source / path)], candidates)
        assert present == (list(candidates) if config["realized"][feature] else []), (path, present)
        found[path] = present
    ordinals, members = enum_projection(raw.decode(), directory, env, commands["gcc"], config["realized"])
    return {"requested": options, "configuration": config, "providers_in_source_roster": sorted(provider_sources),
            "provider_definitions": found, "invocation_ordinals": ordinals, "invocation_label_order": members,
            "normalized_c_sha256": sha(normalized),
            "normalized_c_bytes": len(normalized), "kernel_elf_built": False}


def main():
    """Compare the isolated feature matrix with the earlier verified configuration."""
    cli = argparse.ArgumentParser(description=__doc__)
    for name in ("archive", "tree", "tools", "scratch"):
        cli.add_argument(name, type=lambda path: Path(path).resolve(strict=True))
    args = cli.parse_args()
    replay_inputs = {str(path.relative_to(ROOT)): sha(exact(path)) for path in
                     (BUILD / "check.py", BUILD / "evidence.json")}
    helper = runpy.run_path(str(BUILD / "check.py"))
    old = json.loads(exact(BUILD / "evidence.json"))
    commands, env, tools = helper["tools"](args.tools)
    assert tools == old["tools"]
    matrix = {f"{'verified' if ver else 'outside-verified'}-{int(vtx)}{int(iommu)}": (ver, vtx, iommu, True)
              for ver, vtx, iommu in product((True, False), repeat=3)}
    matrix["vtx-without-64bit-guest"] = (False, True, False, False)
    matrix["combined-without-64bit-guest"] = (False, True, True, False)
    with TemporaryDirectory(prefix="llmlang-x64-virtualization-", dir=args.scratch) as stage:
        root = Path(stage)
        source, count = helper["checked_source"](args.archive, args.tree, root)
        source_paths = {"configs/X64_verified.cmake", "src/arch/x86/config.cmake", "src/plat/pc99/config.cmake",
                        "tools/helpers.cmake", "tools/invocation_header_gen.py", GUEST_XML,
                        *(path for group in PROVIDERS.values() for path in group)}
        source_hashes = {path: sha((source / path).read_bytes()) for path in sorted(source_paths)}
        methods = ElementTree.parse(source / GUEST_XML)
        for label in GUEST_LABELS:
            guards = methods.findall(f".//method[@id='{label}']/condition/config")
            assert [item.attrib["var"] for item in guards] == ["CONFIG_X86_64_VTX_64BIT_GUESTS"]
        rows = {}
        for name, row in matrix.items():
            build = root / "build-fastpath-disabled"
            assert not build.exists()
            rows[name] = projection(root, source, build, row, commands, env, helper)
            shutil.rmtree(build)
    baseline = old["profiles"]["fastpath-disabled"]
    for name in ("verified-00", "verified-01", "verified-10", "verified-11"):
        assert rows[name]["configuration"]["json_sha256"] == baseline["generated_configuration_sha256"]
        assert rows[name]["normalized_c_sha256"] == baseline["normalized_preprocessed_sha256"]
    solo = rows["outside-verified-10"]["invocation_ordinals"]
    combined = rows["outside-verified-11"]["invocation_ordinals"]
    shift = {label: combined[label] - solo[label] for label in LABELS["VTX"]}
    assert set(shift.values()) == {3}
    no_guest = rows["vtx-without-64bit-guest"]["invocation_ordinals"]
    guest_shift = {label: solo[label] - no_guest[label] for label in LABELS["VTX"]}
    assert set(guest_shift.values()) == {2}
    io_only = rows["outside-verified-01"]["invocation_ordinals"]
    combined_no_guest = rows["combined-without-64bit-guest"]["invocation_ordinals"]
    assert {label: combined_no_guest[label] for label in LABELS["IOMMU"]} == io_only
    io_shift = {label: combined[label] - io_only[label] for label in LABELS["IOMMU"]}
    assert set(io_shift.values()) == {2}
    result = {"llmlang_base": BASE, "upstream": helper["UPSTREAM"], "replay_inputs": replay_inputs,
              "checked_upstream_files": count, "selected_source_identities": source_hashes, "python": platform.python_version(),
              "tools": tools, "profiles": rows, "vtx_ordinal_shift_when_adding_vtd": shift,
              "vtx_ordinal_shift_when_enabling_64bit_guest": guest_shift,
              "vtd_ordinal_shift_when_combining_with_64bit_guest": io_shift,
              "kernel_images_linked_or_executed": 0}
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
