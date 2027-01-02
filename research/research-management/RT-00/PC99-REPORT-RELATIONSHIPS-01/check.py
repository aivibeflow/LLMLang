#!/usr/bin/env python3
"""Recheck exact documentary relationships in the pinned PC99 study chain."""

import argparse
from hashlib import sha256
import json
import subprocess

PIN = "e74323c3d7ea385937b599436bc3249ab0d704d5"
COMPANION = "313ef05789dc3d98fbfc567f73fe8e853586118f"
RT = "research/runtime-and-systems/RT-38"
COMPANION_RECEIPT = "research/research-management/RT-00/COMPANION-ARCHITECTURE-01/evidence.json"
ADR = "draft/adr/084-sel4-x64-end-to-end-verification.md"


def require(condition, detail):
    """Reject missing or inconsistent evidence."""
    if not condition:
        raise SystemExit(f"Relationship evidence mismatch: {detail}")


def git(*args):
    """Read bytes directly from the pinned repository objects."""
    return subprocess.check_output(["git", *args])


def blob(revision, path):
    """Return the exact object ID at a path."""
    return git("rev-parse", f"{revision}:{path}").decode().strip()


def read(path, identities):
    """Keep the source identity alongside each checked text or receipt."""
    identities[path] = blob(PIN, path)
    return git("show", f"{PIN}:{path}").decode()


def anchored(source, excerpt):
    """Identify a unique source line for a quoted claim or source assertion."""
    require(source.count(excerpt) == 1, excerpt)
    return {"excerpt": excerpt, "line": source[:source.index(excerpt)].count("\n") + 1}


def source_checks(identities):
    """Bind the documented relationships to exact report and implementation statements."""
    excerpts = {
        "RT-38-SEL4-X64-BOCHS-BOOT.md": "the same exact upstream ELF files, GRUB handoff and module bytes",
        "RT-38-SEL4-X64-BOOT-QUALIFICATION.md": "Physical PC99 correspondence, PCID-enabled execution",
        "RT-38-SEL4-X64-BOCHS-YIELD.md": "One booted user thread runs in the emulator",
        "RT-38-SEL4-X64-PC99-PAGE-WALK.md": "Physical reads and the breakpoint both come from Bochs",
        "SEL4-X64-BOOT-QUALIFICATION-01/check.py": "assert probe.startswith(compact) and not any(probe[len(compact):])",
        "SEL4-X64-PC99-PAGE-WALK-01/check.py": 'assert media == prior["media"]',
    }
    checks = {f"{RT}/{relative}": anchored(read(f"{RT}/{relative}", identities), excerpt)
              for relative, excerpt in excerpts.items()}
    plan = read("PLAN.md", identities)
    checks["PLAN.md"] = anchored(plan, "- [ ] X64-M1:")
    checks[ADR] = anchored(read(ADR, identities), "**Status** — Proposed")
    return checks


def profile_evidence(name, build, qualification, boot, syscall, page_walk, diagnostic_elfs):
    """Compare related media receipts without inferring cross-emulator execution equivalence."""
    kernel = build["profiles"][name]["elf_sha256"]
    qemu_exact = qualification["exact_pc99"][name]["grub_media"]
    qemu_diagnostic = qualification["diagnostic_boot"]["padded_media"]
    bochs = boot["results"][name]["media"]
    yield_cases = syscall["results"][name]
    page = page_walk["profiles"][name]
    require(kernel == qemu_exact["kernel_sha256"] == bochs["kernel_sha256"]
            == boot["results"][name]["kernel_elf"] == page["kernel_elf_sha256"], (name, "kernel route identities"))
    require(all(elf != kernel for elf in diagnostic_elfs.values()), (name, "separate diagnostic ELF"))
    require(qemu_exact["load_module"] is bochs["load_module"] is qemu_diagnostic["load_module"] is True,
            (name, "module expected in all three selected routes"))
    require(qemu_exact["probe_bytes"] == 4592 and bochs["probe_bytes"] == 12 * 1024 * 1024,
            (name, "compact and padded module sizes"))
    require(qemu_exact["probe_sha256"] != bochs["probe_sha256"], (name, "whole-module inequality control"))
    require(qemu_exact["probe_sha256"] == bochs["unchanged_compact_probe_sha256"]
            == qemu_diagnostic["unchanged_compact_probe_sha256"], (name, "common compact module"))
    require(bochs["probe_sha256"] == qemu_diagnostic["probe_sha256"] and
            bochs["probe_bytes"] == qemu_diagnostic["probe_bytes"], (name, "common padded module"))
    loader = qemu_exact["loader_script_sha256"]
    require(loader == bochs["loader_script_sha256"] == qemu_diagnostic["loader_script_sha256"],
            (name, "loader script identity"))
    variants = {}
    for case in ("yield", "no-syscall"):
        row = yield_cases[case]
        media = row["media"]
        require(media["kernel_sha256"] == kernel and media["loader_script_sha256"] == loader,
                (name, case, "kernel and loader continuity"))
        require(media["padded_probe_sha256"] != bochs["probe_sha256"], (name, case, "separate user fixture"))
        require(("2" in row["breakpoints"]) == (case == "yield"), (name, case, "handler observation"))
        variants[case] = media
    require(variants["yield"]["padded_probe_sha256"] != variants["no-syscall"]["padded_probe_sha256"],
            (name, "call and no-call media are distinct"))
    require(page["cr3"] == boot["results"][name]["registers"]["cr3"], (name, "page-walk root"))
    require(page["walk_states"]["actual-probe"]["physical"] == boot["results"][name]["probe_physical_address"],
            (name, "page-walk endpoint"))
    return {
        "qemu_exact_media": qemu_exact,
        "qemu_diagnostic_elf_sha256_by_seed": diagnostic_elfs,
        "qemu_diagnostic_media": qemu_diagnostic,
        "bochs_inert_media": bochs,
        "bochs_yield_and_control": variants,
        "page_walk": {key: page[key] for key in ("cr3", "executing_code_hex", "kernel_elf_sha256")},
    }


def check():
    """Reproduce the unchanged correspondence and the bounded documentary correction."""
    identities = {}
    companion = json.loads(read(COMPANION_RECEIPT, identities))["pairs"]
    companions = {}
    for pair in companion.values():
        for item in pair.values():
            path = item["path"]
            historical = blob(COMPANION, path)
            require(blob(PIN, path) == historical, (path, "changed since architecture parity review"))
            require(sha256(git("show", f"{PIN}:{path}")).hexdigest() == item["current_digest"],
                    (path, "prior architecture audit digest"))
            companions[path] = historical

    receipts = {}
    for family in ("BUILD-SCOPE", "BOOT-QUALIFICATION", "BOCHS-BOOT", "BOCHS-YIELD", "PC99-PAGE-WALK"):
        receipts[family] = json.loads(read(f"{RT}/SEL4-X64-{family}-01/evidence.json", identities))
    page_inputs = receipts["PC99-PAGE-WALK"]["pinned_inputs"]
    boot_material = {}
    for name in ("evidence.json", "raw-observation.json"):
        path = f"{RT}/SEL4-X64-BOCHS-BOOT-01/{name}"
        digest = sha256(git("show", f"{PIN}:{path}")).hexdigest()
        require(page_inputs[path] == digest, (path, "exact page-walk predecessor"))
        boot_material[path] = digest
    require(not any("BOCHS-YIELD" in path for path in page_inputs), "unexpected Yield page-walk dependence")
    raw = json.loads(read(f"{RT}/SEL4-X64-BOOT-QUALIFICATION-01/raw-observation.json", identities))
    diagnostic_elfs = {seed: row["diagnostic_elf_sha256"] for seed, row in raw.items()}
    require(diagnostic_elfs.keys() == {"seed_37", "seed_91"}, "QEMU diagnostic raw seeds")
    results = {
        name: profile_evidence(name, *receipts.values(), diagnostic_elfs)
        for name in ("fastpath-disabled", "upstream-default")
    }
    return {
        "schema": "llmlang.rt00.pc99-report-relationships.v1",
        "checkpoint": PIN,
        "unchanged_companion_publication": COMPANION,
        "unchanged_companion_blobs": companions,
        "checked_source_anchors": source_checks(identities),
        "checked_source_blobs": identities,
        "page_walk_exact_boot_inputs": boot_material,
        "media_comparison": results,
    }


def main():
    """Write deterministic evidence or compare with the archived JSON."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--verify", help="stored evidence receipt")
    args = parser.parse_args()
    rendered = json.dumps(check(), indent=2, ensure_ascii=False, sort_keys=True) + "\n"
    if args.verify:
        with open(args.verify, encoding="utf-8") as receipt:
            require(receipt.read() == rendered, "stored relationship receipt")
    else:
        print(rendered, end="")


if __name__ == "__main__":
    main()
