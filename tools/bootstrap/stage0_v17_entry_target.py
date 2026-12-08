"""Specialize the existing exact-entry projector and link the v17 target."""

import hashlib
import json
import os
from unittest.mock import patch

from bootstrap.stage0_v14_artifacts import CONTRACT, FRAME, elf_receipt
from bootstrap.stage0_v17_launcher import link
from bootstrap_conformance import TARGET, digest, require


RECURSIVE = "fe2a7daecd7ba79306a0fb88618eb6af842626cee64f7cc6073a44eff548936e"
EMITTER = "1a0cf2b1c8502cdf60260dae3121405499afd915979fb0c01e46c5bb5115050e"
# This library is the exact fresh v17 Stage 0 translation with ABI exports
# for the source functions called by the projected entry.
EXPORTS = {
    "run_frame": (FRAME, (), "u8"),
    "project_row": ("3f6971a5ebc9e96b7cc94b585a44592ab9b6feea39e5c503915f3ecedaae50d5",
                    ("&[u8]", "&[u8]", "&[u8]", "&[u8]", "u8", "&[u8]"), "Vec<u8>"),
    "project_call": ("64e3911b7d6c8311a51622eae824ff5afd55ba5dd795e55428dd510db9013bd0",
                     ("&[u8]",), "Vec<u8>"),
    "link_helper": ("71620684a07e5aabc463499b09c4048c1665ab6b8ad08e82ab0d4312a60bf2e0",
                    ("&[u8]", "&[u8]", "&[u8]"), "Vec<u8>"),
    "name_source": ("747fc02618aa2c07932188f96f05a74bb17533af69db641c7905717361ace868",
                    ("&[u8]", "&[u8]", "&[u8]"), "Vec<u8>"),
    "project_recursive": (RECURSIVE, ("&[u8]", "&[u8]", "&[u8]", "&[u8]", "&[u8]", "bool"), "Vec<u8>"),
    "project_emitter_projector": (EMITTER, ("&[u8]", "&[u8]", "&[u8]", "&[u8]", "&[u8]"), "Vec<u8>"),
}
LINK_ADAPTER = b"""
use v17_backend::{link_helper, name_source, project_call, project_emitter_projector, project_row};

mod normal_launch {
    pub(super) fn execute() -> u8 { v17_backend::run_frame() }
}

fn project_recursive_target(input: &[u8], implementation: &[u8], contract: &[u8],
                            signature: &[u8], links: &[u8], full: bool) -> Vec<u8> {
    if full {
        project_command_entry(input, implementation, contract, signature, links)
    } else {
        v17_backend::project_recursive(input, implementation, contract, signature, links, false)
    }
}
"""


def literal(data):
    require(data.isascii(), "entry template requires ASCII bytes")
    return b"b" + json.dumps(data.decode("ascii")).encode("ascii")


def replace_once(source, old, new):
    require(source.count(old) == 1, "published entry projector template differs")
    return source.replace(old, new, 1)


def specialize(fragments, old, current, fields):
    from bootstrap_scalar_call_projection_e2e import field_spans

    parent, own = (fields[name].read_bytes() for name in ("v16-control", "v17"))
    parent_body = parent[field_spans(parent)[1]]
    own_body = own[field_spans(own)[1]]
    guard = replace_once(fragments["project_command_entry"], literal(old.encode()), literal(current.encode()))
    lower = replace_once(fragments["lower_command_entry"], literal(parent_body), literal(own_body))
    # The parent's pinned byte ranges deliberately drop its recursive entry
    # dispatch. The exact v17 body keeps those branches and binds their callees.
    lower = replace_once(lower, b"    let is_main = true;", b"    let is_main = false;")
    pairs = (
        (f'call("{RECURSIVE}", "{CONTRACT}", ', "crate::project_recursive_target("),
        (f'call("{EMITTER}", "{CONTRACT}", ', "crate::project_emitter_projector("),
    )
    for section, index in ((b"operands", 0), (b"lowered", 1)):
        opening = b"    let " + section + b" = [\n"
        rows = b"".join(b"        &" + literal(pair[index].encode()) + b"[..],\n" for pair in pairs)
        lower = replace_once(lower, opening, opening + rows)
    return guard, lower, fragments["field_end"]


def backend_archive(run, rustc, source, level):
    wrappers = []
    for name, (implementation, types, result) in EXPORTS.items():
        symbol = f"llmlang_source_{implementation}"
        parameters = [f"value_{i}" for i in range(len(types))]
        typed = ", ".join(f"{param}: {kind}" for param, kind in zip(parameters, types, strict=True))
        wrappers.append(f"pub fn {name}({typed}) -> {result} {{ {symbol}({', '.join(parameters)}) }}")
    glue = run.root / f"v17-backend-exports-O{level}.rs"
    glue.write_text("\n".join(wrappers) + "\n", encoding="utf-8")
    linked_source = run.root / f"v17-backend-O{level}.rs"
    linked_source.write_bytes(source.read_bytes() + b"\n" + glue.read_bytes())
    archive = run.root / f"libv17_backend_O{level}.rlib"
    run.command(f"link-v17-backend-O{level}", rustc, "--edition=2021", "--target", TARGET, "--crate-type", "rlib",
                "--crate-name", "v17_backend", "-C", "overflow-checks=yes", "-C", f"opt-level={level}",
                linked_source, "-o", archive)
    return archive, {"stage0_source_sha256": digest(source), "abi_exports_sha256": digest(glue),
                     "assembled_rust_sha256": digest(linked_source), "archive_sha256": digest(archive)}


def verify_own_target(run, rustc, linker, readelf, level, fragments, old, current, entries,
                      signature, dependencies, transport, v17, native, stdio):
    from bootstrap_scalar_call_projection_e2e import field_spans
    from bootstrap_scalar_own_launch_e2e import compare_processes, compiler_inputs

    modules = specialize(fragments, old, current, entries)
    projector_source = run.root / f"own-entry-producer-O{level}.rs"
    projector_source.write_bytes(b"\n".join([*modules, transport]))
    projector = link(run, rustc, linker, projector_source, f"own-entry-producer-O{level}", level)
    args = ("project-launcher-projector", current, CONTRACT, signature, *dependencies)
    own = run.command(f"own-entry-O{level}", projector, *args, stdin_path=entries["v17"])
    require(own.stdout and not own.stderr, "exact v17 target extension emitted no Rust")
    backend, lineage = backend_archive(run, rustc, v17, level)
    target_source = run.root / f"own-launcher-O{level}.rs"
    target_source.write_bytes(b"\n".join([own.stdout, *modules, LINK_ADAPTER]))
    target = run.root / f"own-launcher-O{level}"
    run.command(f"link-own-launcher-O{level}", rustc, "--edition=2021", "--target", TARGET, "--crate-name",
                "bootstrap_v17_own", "-C", "overflow-checks=yes", "-C", f"opt-level={level}", "-C",
                f"linker={linker}", "--extern", f"llmlang_native={stdio}", "--extern", f"v17_backend={backend}",
                target_source, "-o", target)
    input_bytes = entries["v17"].read_bytes()
    body = field_spans(input_bytes)[1]
    changed_body = run.root / "v17-changed-body.fields"
    changed_body.write_bytes(input_bytes[:body.start] + b" " + input_bytes[body.start + 1:])
    for name, driver in (("producer", projector), ("launcher", target)):
        emitted = run.command(f"own-{name}-O{level}-canonical", driver, *args, stdin_path=entries["v17"])
        require(emitted.stdout == own.stdout and not emitted.stderr, f"{name}: own projection changed")
        checks = (
            ("wrong-binding", ("project-launcher-projector", old, *args[2:]), entries["v17"]),
            ("other-entry", ("project-launcher-projector", old, *args[2:]), entries["v16-control"]),
            ("wrong-dependency", (*args[:-2], *reversed(dependencies)), entries["v17"]),
            ("changed-body", args, changed_body),
        )
        for label, command, row in checks:
            refused = run.command(f"own-{name}-O{level}-{label}", driver, *command, stdin_path=row, exit_status=1)
            require(not (refused.stdout or refused.stderr), f"{name}: wrong entry pin emitted output")
    with patch.dict(os.environ, run.environment, clear=True):
        compare_processes(run.root, native, target)
    return {
        "producer": elf_receipt(run, readelf, f"own-entry-producer-O{level}", projector),
        "launcher": elf_receipt(run, readelf, f"own-launcher-O{level}", target),
        "source_sha256": digest(target_source),
        "specialized_projector_rust_sha256": digest(projector_source),
        "projected_entry_sha256": hashlib.sha256(own.stdout).hexdigest(),
        "seed_carried_backend": lineage,
        "host_adapter_sha256": hashlib.sha256(LINK_ADAPTER).hexdigest(),
        "matching_frames": len(compiler_inputs()), "matching_process_failures": 6,
    }
