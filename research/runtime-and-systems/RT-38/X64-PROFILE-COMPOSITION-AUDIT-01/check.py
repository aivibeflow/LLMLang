"""Check exact X64 evidence boundaries and a configure-only combined topology."""

import argparse
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import platform
import re
import runpy
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
RT = HERE.parent.relative_to(ROOT)
PIN = "6d6e606ba6760c435a40229f0ab42b470db39d92"
EVIDENCE = {
    name: RT / f"{fixture}-01/evidence.json" for name, fixture in {
        "upstream": "SEL4-X64-UPSTREAM-BASELINE", "ci": "SEL4-X64-UPSTREAM-CI",
        "proof_inputs": "SEL4-X64-PROOF-INPUT-READY", "cspec": "SEL4-X64-CSPEC-INPUT",
        "config_theory": "SEL4-X64-KERNEL-CONFIG", "build": "SEL4-X64-BUILD-SCOPE",
        "qemu": "SEL4-X64-BOOT-QUALIFICATION", "bochs": "SEL4-X64-BOCHS-BOOT",
        "loader": "SEL4-X64-LOADER-MATERIAL", "load_proof": "PC99-LOAD-COMPOSITION",
        "invpcid": "SEL4-X64-PC99-INVPCID", "page_walk": "SEL4-X64-PC99-PAGE-WALK",
        "yield": "SEL4-X64-BOCHS-YIELD", "dispatch": "SEL4-X64-YIELD-DISPATCH",
        "isa_sources": "X64-MODEL-SOURCE-SCOPE", "two_core": "X64-TWO-CORE-ACK",
        "virtualization": "X64-VIRTUALIZATION-PROJECTION",
    }.items()
}
ROUTES = {"bochs": "inputs", "loader": "inputs", "load_proof": "inputs", "invpcid": "predecessors",
          "page_walk": "pinned_inputs", "yield": "input_hashes", "dispatch": "inputs",
          "two_core": "prior_inputs", "virtualization": "replay_inputs"}
CONFIG_KEYS = ("ARCH_X86_64", "PLAT_PC99", "VERIFICATION_BUILD", "DEBUG_BUILD", "FASTPATH", "KERNEL_MCS",
               "VTX", "IOMMU", "X86_64_VTX_64BIT_GUESTS", "MAX_NUM_NODES", "ENABLE_SMP_SUPPORT",
               "NUM_DOMAINS", "NUM_DOMAIN_SCHEDULES")
CANDIDATE_FIXED = {"KernelDebugBuild": "OFF", "KernelFastpath": "OFF", "KernelVTX": "ON", "KernelIOMMU": "ON",
                   "KernelX86_64VTX64BitGuests": "ON"}


def sha(body):
    """Identify exact bytes of one pinned source or receipt."""
    return sha256(body).hexdigest()


def read_pinned(relative):
    """Refuse local files inconsistent with the audited repository checkpoint."""
    exact = subprocess.check_output(["git", "show", f"{PIN}:{relative}"], cwd=ROOT)
    assert exact == (ROOT / relative).read_bytes(), relative
    return exact


def collection():
    """Load the archived inputs and independently resolve declared digest links."""
    paths = {path: sha(read_pinned(path)) for path in EVIDENCE.values()}
    data = {name: json.loads(read_pinned(path)) for name, path in EVIDENCE.items()}
    edges = {}
    for name, mapping in ROUTES.items():
        declared = data[name][mapping]
        edges[name] = len(declared)
        for relative, digest in declared.items():
            path = Path(relative)
            if path not in paths:
                paths[path] = sha(read_pinned(path))
            assert paths[path] == digest, (name, relative)
    prior = Path("research/research-management/RT-00/PC99-REPORT-RELATIONSHIPS-01/evidence.json")
    paths[prior] = sha(read_pinned(prior))
    return data, {str(path): digest for path, digest in sorted(paths.items())}, edges


def runtime_scope(data, profile):
    """Bind execution receipts to exact kernel bytes while keeping distinct media and phases."""
    built = data["build"]["profiles"][profile]
    boot = data["bochs"]["results"][profile]
    loaded = data["loader"]["profiles"][profile]
    invpcid = data["invpcid"]["profiles"][profile]
    walk = data["page_walk"]["profiles"][profile]
    call = data["yield"]["results"][profile]
    dispatch = data["dispatch"]["profiles"][profile]
    qemu = data["qemu"]["exact_pc99"][profile]
    images = [boot["media"]["kernel_sha256"], loaded["media"]["kernel_sha256"], invpcid["media"]["kernel_sha256"],
              walk["kernel_elf_sha256"], call["yield"]["media"]["kernel_sha256"], call["no-syscall"]["media"]["kernel_sha256"],
              dispatch["yield"]["media"]["kernel_sha256"], dispatch["no-syscall"]["media"]["kernel_sha256"],
              qemu["grub_media"]["kernel_sha256"]]
    assert set(images) == {built["elf_sha256"]}
    assert boot["media"] == loaded["media"] == invpcid["media"]
    inert = boot["media"]
    assert walk["cr3"] == boot["registers"]["cr3"]
    assert walk["walk_states"]["actual-probe"]["pcid"] == boot["registers"]["cr3"] & 4095
    assert not loaded["registers"]["cr0"] & (1 << 31) and boot["registers"]["cr0"] & (1 << 31)
    assert loaded["registers"]["rip"] == built["entry"]
    assert data["bochs"]["vcpu"] == int(built["configuration"]["MAX_NUM_NODES"]) == 1
    for case in ("yield", "no-syscall"):
        assert call[case]["media"] == dispatch[case]["media"]
    for original, followup in zip(("1", "2", "3", "4"),
                                  ("user_before", "handler", "user_after", "user_resumed"), strict=True):
        expected = call["yield"]["breakpoints"][original]
        measured = dispatch["yield"]["states"][followup]
        assert expected == {key: measured[key] for key in expected}, (profile, followup)
    assert dispatch["yield"]["states"]["handler"]["rip"] == call["yield"]["handler_address"]
    assert call["abi"]["generated_number"] == -7 and call["abi"]["mechanism"] == "syscall"
    assert not call["abi"]["mcs"] and dispatch["yield"]["states"]["dispatcher"]["rdi"] == 2**64 - 7
    assert set(dispatch["no-syscall"]["states"]) == {"user_before", "user_after", "user_resumed"}
    probes = {"inert": inert["probe_sha256"], "yield": call["yield"]["media"]["padded_probe_sha256"],
              "no-syscall": call["no-syscall"]["media"]["padded_probe_sha256"],
              "qemu-exact": qemu["grub_media"]["probe_sha256"]}
    assert len(set(probes.values())) == len(probes)
    assert qemu["grub_media"]["loader_script_sha256"] == inert["loader_script_sha256"]
    assert data["qemu"]["diagnostic_boot"]["padded_media"]["probe_sha256"] == probes["inert"]
    assert "PCIDs not supported by the processor" in qemu["cpu_controls"]["requested-pcid"]["serial"][-1]
    theory = data["config_theory"]["profiles"]["default" if profile == "upstream-default" else profile]
    assert theory["configuration_sha256"] == built["generated_configuration_sha256"]
    return {"elf_sha256": built["elf_sha256"], "config_sha256": built["generated_configuration_sha256"],
            "normalized_c_sha256": built["normalized_preprocessed_sha256"], "configuration": built["configuration"],
            "kernel_config_theory": theory["theory_sha256"], "module_hashes": probes, "loader_rip": built["entry"],
            "loader_paging": bool(loaded["registers"]["cr0"] & (1 << 31)),
            "user_rip": boot["registers"]["rip"], "user_paging": bool(boot["registers"]["cr0"] & (1 << 31)),
            "bochs_cpu": data["bochs"]["cpu"], "kernel_matches": len(images),
            "yield_projection_fields_equal": sum(len(snapshot) for snapshot in call["yield"]["breakpoints"].values()),
            "fastpath_behavior_exercised": False}


def source_scope(data):
    """Separate proof preparation, official CI status and independent execution."""
    projects = data["upstream"]["release_manifest_projects"]
    assert data["proof_inputs"]["l4v"] == data["ci"]["l4v_revision"] == projects["l4v"]
    assert data["proof_inputs"]["isabelle_sessions_executed"] == data["ci"]["local_sessions_replayed"] == 0
    assert data["build"]["upstream_kernel_revision"] == projects["seL4"]
    assert data["cspec"]["kernel_revision"] == data["virtualization"]["upstream"] == projects["seL4"]
    assert data["two_core"]["upstream_source"]["revision"] == projects["seL4"]
    assert data["isa_sources"]["replayed_simulation_or_theorems"] == 0
    assert data["virtualization"]["kernel_images_linked_or_executed"] == 0
    return {"l4v_revision": projects["l4v"], "kernel_revision": projects["seL4"],
            "isabelle_commit": data["upstream"]["resolved_isabelle_commit"],
            "official_ci_job_count": data["ci"]["official_x64_success_jobs"],
            "locally_checked_isabelle_sessions": 0, "reported_scope": data["upstream"]["scoped_verified_properties"],
            "combined_refinement_evidence": "unresolved", "combined_kernel_artifact": "unobserved",
            "combined_hardware_policy": "unresolved"}


def configure(kernel, directory, env, commands, domains, nodes, verification):
    """Observe the realized combined-profile options after a successful clean configure."""
    requested = CANDIDATE_FIXED | {"KernelNumDomains": str(domains), "KernelMaxNumNodes": str(nodes),
                                  "KernelVerificationBuild": "ON" if verification else "OFF"}
    config = kernel / "configs/X64_verified.cmake"
    result = subprocess.run([commands["cmake"], "-S", kernel, "-B", directory, "-G", "Ninja",
                             "-C", config, *(f"-D{key}={value}" for key, value in requested.items())],
                            cwd=directory.parent, env=env, check=True, capture_output=True, text=True, timeout=30)
    assert not result.stderr
    raw = (directory / "gen_config/kernel/gen_config.json").read_bytes()
    entries = json.loads(raw)
    header = (directory / "gen_config/kernel/gen_config.h").read_text()
    current = int(entries["MAX_NUM_NODES"])
    assert current == (nodes if domains == 1 else 1)
    assert entries["ENABLE_SMP_SUPPORT"] == (current > 1)
    assert entries["VTX"] == entries["IOMMU"] == entries["X86_64_VTX_64BIT_GUESTS"] == (not verification)
    assert entries["NUM_DOMAINS"] == str(domains) and entries["VERIFICATION_BUILD"] == verification
    assert not entries["KERNEL_MCS"] and not entries["FASTPATH"] and not (directory / "kernel.elf").exists()
    assert bool(re.search(r"(?m)^#define CONFIG_ENABLE_SMP_SUPPORT\s+1$", header)) == (current > 1)
    cache = (directory / "CMakeCache.txt").read_text()
    core = re.search(r"(?m)^KernelMaxNumNodes:(\w+)=(.*)$", cache)
    assert core and (core[1], core[2]) == (("STRING" if domains == 1 else "INTERNAL"), str(current))
    unavailable = re.search(r"(?m)^KernelMaxNumNodes_UNAVAILABLE:INTERNAL=ON$", cache)
    assert bool(unavailable) == (domains != 1)
    return ({"requested": requested, "realized": {key: entries[key] for key in CONFIG_KEYS}, "config_sha256": sha(raw),
             "max_nodes_cache": {"type": core[1], "value": core[2], "unavailable": bool(unavailable)}, "exit": 0}, entries)


def changed(left, right):
    """Record every observed generated option difference, with both values."""
    return {key: [left.get(key), right.get(key)] for key in sorted(left.keys() | right.keys())
            if left.get(key) != right.get(key)}


def combined_matrix(args, archive):
    """Cross topology and domains against the exact archived one-core virtualization row."""
    helper_path = RT / "SEL4-X64-BUILD-SCOPE-01/check.py"
    helper_hash = sha(read_pinned(helper_path))
    helper = runpy.run_path(str(ROOT / helper_path))
    tools, env, tool_manifest = helper["tools"](args.tools)
    assert tool_manifest == archive["build"]["tools"] == archive["virtualization"]["tools"]
    cases = {f"domains-{d}-nodes-{n}": (d, n, False) for d, n in product((16, 1), (1, 2))}
    cases["verification-flag-control"] = (1, 2, True)
    with TemporaryDirectory(prefix="x64-combined-config-", dir=args.scratch) as scratch:
        root = Path(scratch)
        src, checked = helper["checked_source"](args.archive, args.tree, root)
        guard = (src / "config.cmake").read_text()
        assert re.search(r"config_string\(KernelMaxNumNodes\s+MAX_NUM_NODES.*?"
                         r'DEPENDS "\$\{KernelNumDomains\} EQUAL 1"', guard, re.DOTALL)
        records = {}
        observed = {}
        for name, values in cases.items():
            with TemporaryDirectory(prefix="case-", dir=root) as build:
                records[name], observed[name] = configure(src, Path(build), env, tools, *values)
        source_guard_sha = sha((src / "config.cmake").read_bytes())
    m6 = archive["virtualization"]["profiles"]["outside-verified-11"]["configuration"]["json_sha256"]
    assert records["domains-16-nodes-1"]["config_sha256"] == records["domains-16-nodes-2"]["config_sha256"] == m6
    diffs = {"16-domain-request-two-cores": changed(observed["domains-16-nodes-1"], observed["domains-16-nodes-2"]),
             "change-domain-policy": changed(observed["domains-16-nodes-2"], observed["domains-1-nodes-2"]),
             "one-domain-request-two-cores": changed(observed["domains-1-nodes-1"], observed["domains-1-nodes-2"])}
    assert diffs["16-domain-request-two-cores"] == {}
    assert set(diffs["change-domain-policy"]) == {"ENABLE_SMP_SUPPORT", "MAX_NUM_NODES", "NUM_DOMAINS",
                                                   "NUM_DOMAIN_SCHEDULES"}
    assert set(diffs["one-domain-request-two-cores"]) == {"ENABLE_SMP_SUPPORT", "MAX_NUM_NODES"}
    return {"cases": records, "changes": diffs, "upstream_files_checked": checked, "source_guard_sha256": source_guard_sha,
            "tool_manifest": tool_manifest, "pinned_build_helper_sha256": helper_hash,
            "kernel_images_linked_or_executed": 0}


def incompatible(required, available):
    """Identify mismatched or missing exact scope fields in one proposed evidence transfer."""
    return {key: ({"expected": value, "actual": available[key]} if key in available else
                  {"expected": value, "actual": "unresolved"})
            for key, value in required.items() if key not in available or available[key] != value}


def transfers(data, profiles, candidate):
    """Check positive identity comparisons and refusal controls without creating an admission gate."""
    strict = profiles["fastpath-disabled"]
    other = profiles["upstream-default"]
    virtual = data["virtualization"]["profiles"]
    x86_cpu_labels = data["virtualization"]["vtx_ordinal_shift_when_adding_vtd"]
    desired = candidate["cases"]["domains-1-nodes-2"]["realized"]
    proof_goal = {"binary_subject": "exact linked and loaded combined profile",
                  "source_refinement": "checked", "machine_model": "qualified",
                  "policy": "explicit combined policy", "physical_observation": "checked"}
    scenarios = {
        "same-loaded-kernel-and-module": (
            {"elf": strict["elf_sha256"], "probe": strict["module_hashes"]["inert"]},
            {"elf": data["loader"]["profiles"]["fastpath-disabled"]["media"]["kernel_sha256"],
             "probe": data["loader"]["profiles"]["fastpath-disabled"]["media"]["probe_sha256"]}),
        "different-fastpath-image": ({"elf": strict["elf_sha256"], "FASTPATH": False},
                                     {"elf": other["elf_sha256"], "FASTPATH": other["configuration"]["FASTPATH"]}),
        "yield-as-inert-boot-module": ({"module": strict["module_hashes"]["inert"]},
                                      {"module": strict["module_hashes"]["yield"]}),
        "qemu-compact-module-as-bochs-padded": ({"module": strict["module_hashes"]["inert"]},
                                              {"module": strict["module_hashes"]["qemu-exact"]}),
        "loader-state-as-user-mode": ({"paging": True, "rip": strict["user_rip"]},
                                     {"paging": strict["loader_paging"], "rip": strict["loader_rip"]}),
        "one-core-m6-as-two-core-combined": (
            {"MAX_NUM_NODES": desired["MAX_NUM_NODES"], "ENABLE_SMP_SUPPORT": desired["ENABLE_SMP_SUPPORT"],
             "NUM_DOMAINS": desired["NUM_DOMAINS"]}, candidate["cases"]["domains-16-nodes-1"]["realized"]),
        "standalone-vtx-invocation-as-combined": (
            {label: virtual["outside-verified-11"]["invocation_ordinals"][label] for label in x86_cpu_labels},
            {label: virtual["outside-verified-10"]["invocation_ordinals"][label] for label in x86_cpu_labels}),
        "configure-only-combination-as-binary-proof": (proof_goal, {"configuration": desired}),
        "one-domain-theory-as-reference-config": (
            {"config": strict["config_sha256"]},
            {"config": data["config_theory"]["profiles"]["one-domain"]["configuration_sha256"]}),
        "source-session-availability-as-proof": ({"isabelle_proofs_checked": True},
            {"isabelle_proofs_checked": bool(data["proof_inputs"]["isabelle_sessions_executed"])}),
    }
    actual = {name: incompatible(expected, observed) for name, (expected, observed) in scenarios.items()}
    assert {name for name, diff in actual.items() if not diff} == {"same-loaded-kernel-and-module"}
    assert len(actual["configure-only-combination-as-binary-proof"]) == len(proof_goal)
    assert len(actual["one-core-m6-as-two-core-combined"]) == 3
    return actual


def main():
    """Replay the bounded profile audit and retain all checked identities."""
    cli = argparse.ArgumentParser(description=__doc__)
    for name in ("archive", "tree", "tools", "scratch"):
        cli.add_argument(name, type=lambda path: Path(path).resolve(strict=True))
    args = cli.parse_args()
    data, hashes, dependencies = collection()
    source = source_scope(data)
    profiles = {name: runtime_scope(data, name) for name in ("upstream-default", "fastpath-disabled")}
    config = combined_matrix(args, data)
    result = {"checkpoint": PIN, "python": platform.python_version(), "pinned_inputs": hashes,
              "declared_dependency_links_checked": dependencies, "upstream_and_proof": source,
              "runtime_profiles": profiles, "configured_combination": config,
              "scope_comparisons": transfers(data, profiles, config)}
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
