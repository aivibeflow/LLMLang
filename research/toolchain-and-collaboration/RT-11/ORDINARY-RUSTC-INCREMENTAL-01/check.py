"""Compare ordinary primed and clean rustc work on an exact consumed-contract edit."""

import argparse
from hashlib import sha256
import importlib.util
import json
import os
from pathlib import Path
import shlex
from shutil import rmtree
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter_ns
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
BASE = "489f4f227125481d5ae194185a82c8ef04a6b109"
RT11 = Path("research/toolchain-and-collaboration/RT-11")
PRIOR = RT11 / "CONSUMED-STATE-BUILD-VERIFICATION-01"
ROUTES = ("warm_base", "warm_base_repeat", "warm_edited", "warm_edited_repeat", "fresh_edited")


def source_pins(checkout):
    """Read the historical plan and registry at BASE and verify all replay dependencies."""
    sources = {"r3": ("CONSUMED-CONTRACT-NATIVE-ACTION", "evidence.json"),
               "r4": ("CONSUMED-CONTRACT-SHARED-LIBRARY", "evidence.json"),
               "r5": ("VERIFIED-CONSUMED-ACTION-REUSE", "raw.json"),
               "r6": ("GENERATED-HEADER-INVALIDATION", "evidence.json"),
               "r7": ("CONSUMED-STATE-BUILD-VERIFICATION", "replay-37.json")}
    paths = [RT11 / f"RT-11-{study}.md" for study, _ in sources.values()]
    paths.extend(RT11 / f"{study}-01/{ledger}" for study, ledger in sources.values())
    paths.extend(PRIOR / name for name in ("replay-91.json", "check.py", "protocol.json"))
    paths.append(Path("draft/src/server/native.rs"))
    historical = (Path("PLAN.md"), Path("research/research-management/registry/stage-3.json"))
    pins = {}
    for relative in [*paths, *historical]:
        object_id = subprocess.check_output(["git", "-C", checkout, "rev-parse", f"{BASE}:{relative}"], text=True).strip()
        data = subprocess.check_output(["git", "-C", checkout, "cat-file", "blob", object_id])
        if relative not in historical and (checkout / relative).read_bytes() != data:
            raise ValueError(f"replay input differs from {BASE}: {relative}")
        pins[str(relative)] = {"git_blob": object_id, "sha256": sha256(data).hexdigest()}
    return pins


def load(checkout, server):
    """Load the ordinary authoring fixture only after validating its source and receipts."""
    pins = source_pins(checkout)
    spec = importlib.util.spec_from_file_location("consumed_state_fixture", checkout / PRIOR / "check.py")
    prior = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(prior)
    author, deps = prior.load_inputs(checkout, server)
    return prior, author, pins, deps


def read_records(path, label=None):
    """Read new actual compiler or ordinary build proof ledger entries."""
    if not path.exists():
        return []
    rows = [json.loads(line) for line in path.read_text().splitlines()]
    return rows if label is None else [item for item in rows if item.get("operation") == label]


def run_build(client, prior, rustc, ar, root, selected, compiler, verifier, nm, incumbent):
    """Measure ordinary build, then resolve exact product identity and native behavior."""
    prev_compiler = len(read_records(compiler))
    prev_proof = len(read_records(verifier, "build_verification"))
    request = {"snapshot_id": selected["consumer"]["snapshot_id"], "target": "linux-x86_64", "optimize": True}
    started = perf_counter_ns()
    built = client.call("build_package", request)
    elapsed = perf_counter_ns() - started
    assert built["snapshot_id"] == request["snapshot_id"] and built["verification_status"] == "unchecked"
    compile_log, = read_records(compiler)[prev_compiler:]
    proof, = read_records(verifier, "build_verification")[prev_proof:]
    archive = Path(built["artifact"])
    facts = prior.archive_members(archive, ar)
    if metadata_directory := os.environ.get("RT11_METADATA_DIRECTORY"):
        name = f"metadata-{prev_compiler}.rmeta"
        with (Path(metadata_directory) / name).open("wb") as sink:
            subprocess.run([ar, "p", archive, "lib.rmeta"], stdout=sink, check=True, timeout=20)
    for row in facts:
        if row["role"] != "native_code":
            continue
        object_file = root / "archive-member.o"
        with object_file.open("wb") as sink:
            subprocess.run([ar, "p", archive, row["archive_name"]], stdout=sink, check=True, timeout=20)
        listing = subprocess.check_output([nm, "--defined-only", "--format=posix", object_file], text=True)
        row["defined_symbols"] = [value.split()[0] for value in listing.splitlines() if value.strip()]
        object_file.unlink()
    input_record, output_record = prior.identity(archive), prior.probe(rustc, root, built["exports"], archive)
    assert elapsed >= compile_log["compiler_elapsed_ns"]
    return {"request": request, "whole_request_ns": elapsed, "compiler": compile_log,
            "proof": proof["cache_stats"], "archive": input_record, "archive_members": facts, "probe": output_record,
            "incumbent_archive_existed": incumbent is not None and archive == incumbent}, archive


def one_seed(args, prior, author, mcp, root):
    """Reuse one increment root for the ordered edit and then empty it for a clean comparator."""
    versions = prior.author(mcp, args.server, author, root / "author")
    failed = prior.rejected_control(mcp, args.server, author, root / "refused-control")
    work = root / "compiler"
    work.mkdir()
    wrapper = root / "rustc"
    wrapper.write_text("#!/bin/sh\nexec " + shlex.join([sys.executable, "-B", str(HERE / "compile.py")]) + ' "$@"\n')
    wrapper.chmod(0o700)
    compiler, proof_log = root / "compiler.jsonl", root / "proof.jsonl"
    environment = {"RUSTC": str(wrapper), "RT11_REAL_RUSTC": str(args.rustc), "RT11_BUILD_SCOPE": str(work),
                   "RT11_INCREMENTAL_JOURNAL": str(compiler), "LLMLANG_CI_CACHE_JOURNAL": str(proof_log)}
    routes = {}
    with patch.dict(os.environ, environment):
        with mcp.server(args.server, root / "primed") as warm:
            old_path = None
            for version, word in (("1", "base"), ("2", "edited")):
                selected = versions[version]
                prior.copy_into(warm, selected)
                for repeat in (False, True):
                    label = "warm_" + word + ("_repeat" if repeat else "")
                    routes[label], path = run_build(warm, prior, args.rustc, args.ar, root, selected,
                                                    compiler, proof_log, args.nm, old_path if repeat else None)
                    old_path = path
                old_path.unlink()
        mcp.stop_suite_daemon(root / "primed")
        assert (work / "cache").is_dir()
        rmtree(work / "cache")
        with mcp.server(args.server, root / "fresh") as fresh:
            selected = versions["2"]
            prior.copy_into(fresh, selected)
            routes["fresh_edited"], artifact = run_build(fresh, prior, args.rustc, args.ar, root, selected,
                                                         compiler, proof_log, args.nm, None)
            artifact.unlink()
        mcp.stop_suite_daemon(root / "fresh")
    assert tuple(routes) == ROUTES
    result = {key: {name: value for name, value in row.items() if name not in ("provider", "consumer")}
              | {name + "_snapshot": row[name]["snapshot_id"] for name in ("provider", "consumer")}
              for key, row in versions.items()}
    return result, failed, routes


def main():
    """Read exact source and validate an independently reproducible ordered seed run."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, default=Path.cwd())
    parser.add_argument("--server", type=Path, required=True)
    parser.add_argument("--rustc", type=Path, required=True)
    parser.add_argument("--ar", type=Path, default=Path("/usr/bin/ar"))
    parser.add_argument("--nm", type=Path, default=Path("/usr/bin/nm"))
    args = parser.parse_args()
    for name in vars(args):
        setattr(args, name, getattr(args, name).resolve())
    prior, author, pins, dependencies = load(args.checkout, args.server)
    import mcp_e2e as mcp
    with TemporaryDirectory(prefix="rt11-incremental-") as scratch:
        try:
            versions, control, observations = one_seed(args, prior, author, mcp, Path(scratch))
        finally:
            mcp.shutdown_suite_daemons()
    tools = {key: prior.identity(getattr(args, key)) for key in ("server", "rustc", "ar", "nm")}
    for key in ("rustc", "ar", "nm"):
        tools[key]["version"] = subprocess.check_output([getattr(args, key), "--version"], text=True).splitlines()[0]
    print(json.dumps({"baseline": BASE, "experiment": "ORDINARY-RUSTC-INCREMENTAL-01",
                      "pins": pins, "maintained_inputs": dependencies, "tools": tools,
                      "seed": os.environ.get("PYTHONHASHSEED"), "python": sys.version.split()[0],
                      "versions": versions, "initial_rejected": control, "observations": observations},
                     sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
