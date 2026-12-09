"""Validate the same-run v24 unified phase without issuing a cold success receipt."""

import argparse
import json
from pathlib import Path

from bootstrap_conformance import digest, native_artifact, require
from clean_live_gate import ENV, git
from package_suite_receipt import artifact, checked_cases, emission, read_contracts
from v24_clean_gate import FRONTEND, SUPPORT_ROLES, check_tree, package_inputs


ROUTES = {"hello": "0001-hello-world", "echo": "0002-echo", "calculator": "0003-calculator"}
SCOPE = "adr016-v24-data-abi-with-fresh-examples"
VERIFIER = "f50b7c63053a9ba3b4259ecd9b753db9e283c0c5"


def check_unified(checkout, root, path, *, replay=False):
    """Require one actual ELF per stage for own-source emission and all examples."""
    root = root.resolve(strict=True)
    receipt_file = artifact(root, path)
    receipt = json.loads(receipt_file.read_bytes())
    require(receipt["scope"] == SCOPE and "abi_oracle_sha256" not in receipt
            and receipt["baseline_receipt_sha256"] is None, "unexpected oracle or comparison input")
    prepared = json.loads(artifact(root, root / "v24-frontend-inputs/checked-frontend.json").read_bytes())
    frontend_file = artifact(root, root / "v24-frontend/v24-front-end-regeneration.json")
    live_file = artifact(root, root / "live-cycle.json")
    frontend = json.loads(frontend_file.read_bytes())
    publication = artifact(root, root / "package-publications/fresh-publications.json")
    manifest = json.loads(publication.read_bytes())
    require(prepared["capture_origin"]["kind"] == ("explicit-replay" if replay else "fresh-clean-run"),
            "unified cold evidence cannot use replayed captures")
    expected_origin = {"kind": "explicit-replay"} if replay else {
        "kind": "fresh-clean-run",
        "receipt_sha256": digest(artifact(root, root / "live-capture-provenance.json")),
    }
    require(receipt["native_abi"] == prepared["native_abi"] | {"capture_origin": expected_origin}
            and prepared["capture_origin"] == expected_origin, "wrong ABI or old capture origin")
    require(digest(frontend_file) == prepared["sha256"] == receipt["frontend"]["proof_sha256"]
            and receipt["frontend"]["revision"] == FRONTEND
            and digest(live_file) == frontend["live_receipt_sha256"] == manifest["cycle_receipt_sha256"]
            and receipt["example_inputs"] == {"publications_sha256": digest(publication),
                 "source_package_publications": "same-run-canonical-spg",
                 "program_comparison": "checked-in-contracts-and-measured-parity", "native_replayed": False}
            and manifest["publications"].keys() == ROUTES.keys(), "frontend or SPG publications are from another run")
    frozen = package_inputs(checkout, git, ENV)
    examples = root / "examples"
    check_tree(root / "v24-input", frozen["files"], "v24 package and dependency")
    check_tree(examples, frozen["example_files"], "shared example")
    contracts = read_contracts(examples)
    own = set(frozen["bound_implementations"])
    require(receipt["levels"].keys() == {"O0", "O3"} and set(receipt["measured_modules"]) == own,
            "incomplete v24 measured subject")
    require(receipt["source"] == frozen["source_commit"] and receipt["snapshot"] == frozen["snapshot"],
            "wrong own compiler package identity")
    live = json.loads(live_file.read_bytes())
    retired = {pin for item in live["levels"].values() for pin in item["retired_seed_elf_sha256"]}
    seen = set()
    host_commands = {item["name"]: item for item in receipt["host_invocations"]}
    require(len(host_commands) == len(receipt["host_invocations"]), "duplicate unified invocation")
    raw_by_route, observations = {}, {}
    package_root = root / "v24-input"
    package = package_root / "bootstrap_scalar"
    passes, shared = {}, None
    common_rebuild = None
    for level, step in receipt["levels"].items():
        require(len(step["passes"]) == 2 and set(step["emitted_omissions"]) == own | SUPPORT_ROLES
                | {f"example-{route}" for route in ROUTES}, f"{level}: missing measured pass or link omission")
        passes[level] = []
        previous, previous_rebuild = None, None
        for generation, stage in enumerate(step["passes"], 1):
            compiler = artifact(root, stage["compiler"]["path"])
            require(compiler.parent == receipt_file.parent
                    and compiler.name == f"measured-{generation}-{level}"
                    and native_artifact(compiler) == stage["compiler"] and stage["compiler"]["sha256"] not in retired,
                    f"{level}: stale, retired or replaced stage compiler")
            status = compiler.stat()
            inode = status.st_dev, status.st_ino
            require(inode not in seen, "reused measured stage executable")
            seen.add(inode)
            frontend_stage = frontend["stages"][level][generation - 1]
            require(stage["frontend_producer_elf_sha256"] == frontend_stage["producer_elf_sha256"]
                    and stage["frontend_gate"] == {"input": frontend_stage["input_gate_origin"],
                                                   "emitted_rust_sha256": frontend_stage["emitted_gate_rust_sha256"]},
                    f"{level}: wrong measured front-end or route-gate ancestry")
            origin = stage["input_support_origin"]
            if previous is None:
                require(origin["kind"] == "enclosing-run-authored-preparation"
                        and origin["live_receipt_sha256"] == digest(live_file),
                        f"{level}: initial support came from an older run")
            else:
                require(origin == {"kind": "measured-package-producer", "generation": 1,
                                   "producer_elf_sha256": previous["compiler"]["sha256"]},
                        f"{level}: carried prepared support after warmup")
            require(stage["input_example_modules"]["producer"] == origin and stage["examples"].keys() == ROUTES.keys(),
                    f"{level}: wrong example compiler ancestry or inventory")
            rebuild = stage["own_package_rebuild"]
            command = f"rebuild-v24-package-{level}-{generation}"
            require(rebuild == {"compiler": stage["compiler"], "command": command,
                                "rust_sha256": stage["linked_rust_sha256"], "dependency_root": str(package_root)},
                    f"{level}: package-directory proof used another stage or dependency root")
            raw_rebuild = emission(receipt_file.parent, host_commands[command], [str(compiler), str(package)])
            saved_rebuild = artifact(root, receipt_file.parent / f"v24-rebuilt-{level}-{generation}.rs")
            require(raw_rebuild and raw_rebuild == saved_rebuild.read_bytes() and digest(saved_rebuild) == rebuild["rust_sha256"],
                    f"{level}: emitted complete own-package Rust changed")
            common_rebuild = raw_rebuild if common_rebuild is None else common_rebuild
            require(common_rebuild == raw_rebuild, f"{level}: complete package-directory Rust differs")
            linked = artifact(root, compiler.with_suffix(".rs")).read_bytes()
            require(previous_rebuild is None or previous_rebuild == linked,
                    f"{level}: second compiler did not link first compiler's actual directory output")
            previous_rebuild = raw_rebuild
            expected_selectors = {f"{generation}-{impl[:8]}": impl for impl in own}
            requests = {item["name"]: item for item in stage["requests"]}
            require(len(requests) == len(stage["requests"]) and expected_selectors.keys() <= requests.keys()
                    and stage["emitted"].keys() == own and stage["emitted_support"].keys() == SUPPORT_ROLES,
                    f"{level}: incomplete or duplicate own-package output set")
            for label, impl in expected_selectors.items():
                item = requests[label]
                require(item["executable"] == stage["compiler"] and item["exit"] == 0
                        and item["argv"][:5] == [str(compiler), "project-v24-module", frozen["snapshot"],
                                                 "bootstrap_scalar", impl]
                        and item["stdout_sha256"] == stage["emitted"][impl],
                        f"{level}/{impl}: own-package definition used a different compiler")
            for role in SUPPORT_ROLES:
                item = requests[f"{generation}-support-{role}"]
                require(item["executable"] == stage["compiler"] and item["exit"] == 0
                        and item["argv"][:5] == [str(compiler), "project-v24-support", frozen["snapshot"],
                                                 "bootstrap_scalar", role]
                        and item["stdin_sha256"] == receipt["support_sources"][role]["sha256"]
                        and item["stdout_sha256"] == stage["emitted_support"][role],
                        f"{level}/{role}: support used another compiler or source")
            baseline = (stage["emitted"], stage["emitted_support"], stage["linked_rust_sha256"])
            shared = baseline if shared is None else shared
            require(baseline == shared, "complete v24 Rust differs across measured stages")
            current = {}
            for route, item in stage["examples"].items():
                name = f"emit-example-{route}-{level}-{generation}"
                raw = emission(receipt_file.parent, host_commands[name], [str(compiler), str(examples / ROUTES[route])])
                project = requests[f"{generation}-example-{route}"]
                publication_row = manifest["publications"][route]
                require(item["compiler"] == stage["compiler"] and item["rust_sha256"] == digest(
                            receipt_file.parent / f"{name}.stdout")
                        and list(item["module_request"]) == publication_row["pins"]
                        and project["argv"] == [str(compiler), *publication_row["pins"]]
                        and project["executable"] == stage["compiler"] and project["exit"] == 0
                        and project["stdout_sha256"] == item["emitted_module_sha256"]
                        and project["stdin_sha256"] == item["module_frame_sha256"] == publication_row["row_sha256"],
                        f"{level}/{route}: stale compiler, Rust or SPG row")
                checked = checked_cases(item["cases"], contracts[ROUTES[route]], f"{level}/{route}")
                require(raw and raw_by_route.setdefault(route, raw) == raw
                        and observations.setdefault(route, checked) == checked,
                        f"{level}/{route}: program Rust or raw process parity differs")
                current[route] = len(checked)
            require(sum(current.values()) == 41, "wrong common case count")
            passes[level].append({"generation": generation, "compiler": stage["compiler"], "cases": current,
                                  "own_package_rust_sha256": rebuild["rust_sha256"]})
            previous = stage
        witness = artifact(root, Path(step["linked_witness"]["path"]))
        require(native_artifact(witness) == step["linked_witness"]
                and artifact(root, witness.with_suffix(".rs")).read_bytes() == previous_rebuild,
                f"{level}: witness did not link second compiler's directory output")
    return {"scope": "adr016-v24-unified-phase-evidence", "verifier": VERIFIER,
            "receipt_sha256": digest(receipt_file), "capture_origin": expected_origin,
            "own_package_input": "authenticated-package-directory", "observations": 164, "passes": passes}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("checkout", "run-root", "receipt"):
        parser.add_argument(f"--{key}", required=True, type=Path)
    parser.add_argument("--replay", action="store_true")
    args = parser.parse_args()
    print(json.dumps(check_unified(args.checkout, args.run_root, args.receipt, replay=args.replay), indent=2))


if __name__ == "__main__":
    main()
