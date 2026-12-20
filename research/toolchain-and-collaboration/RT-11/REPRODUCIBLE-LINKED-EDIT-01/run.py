"""Compare original linked outputs across exact warm and empty-cache dependency edits."""

import argparse
from collections import Counter
from contextlib import ExitStack
from hashlib import sha256
import importlib.util
import json
import os
from pathlib import Path
import re
from shutil import rmtree
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter_ns

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_text())
RT = Path("research/toolchain-and-collaboration/RT-11")
PREVIOUS = RT / "CROSS-CRATE-CONSUMED-EDIT-01"


def import_source(path, name):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def bindings(args):
    """Load only pinned prior code and exact archived receipts."""
    roster = [PREVIOUS / name for name in ("check.py", "replay-37.json", "replay-113.json", "scope.md")]
    result = {}
    for part in roster:
        expected = subprocess.check_output(["git", "-C", args.research_root, "show", f"{PLAN['baseline']}:{part}"])
        assert expected == (args.research_root / part).read_bytes()
        result[str(part)] = sha256(expected).hexdigest()
    prior = import_source(args.research_root / PREVIOUS / "check.py", "earlier_cross_crate")
    result.update(prior.pins(args.research_root))
    base = subprocess.check_output(["git", "-C", args.checkout, "rev-parse", "HEAD"], text=True).strip()
    assert base == PLAN["producer_baseline"]
    baseline = json.loads((args.research_root / PREVIOUS / "replay-37.json").read_text())
    return prior, result, baseline


def section_inventory(path):
    """Read original file-backed ELF sections without creating altered copies."""
    source = path.read_bytes()
    output = subprocess.check_output(["/usr/bin/readelf", "-SW", path.name], text=True,
                                     env={"LC_ALL": "C"}, cwd=path.parent, timeout=30)
    sections = {}
    pattern = r"^\s*\[\s*\d+\]\s+(\.\S+)\s+(\S+)\s+[0-9a-f]+\s+([0-9a-f]+)\s+([0-9a-f]+)"
    for match in re.finditer(pattern, output, re.MULTILINE):
        name, kind, offset, size = match.groups()
        if kind == "NOBITS":
            continue
        start, count = int(offset, 16), int(size, 16)
        section = source[start:start + count]
        assert len(section) == count and name not in sections
        sections[name] = {"bytes": count, "sha256": sha256(section).hexdigest()}
    assert sections
    return sections


def debug_probe(path, is_companion):
    """Measure bounded skeleton or packed-unit decoding independently of Rust generation."""
    options = ["--debug-dump=info", "--debug-dump=no-follow-links"]
    if is_companion:
        options.append("--debug-dump=cu_index")
    command = ["/usr/bin/readelf", *options, path.name]
    result = subprocess.run(command, cwd=path.parent, env={"LC_ALL": "C"},
                            capture_output=True, text=True, timeout=30)
    unit_pattern = r"(?:DW_AT_GNU_dwo_id\s*:|DWO ID:)\s+0x([0-9a-f]+)"
    unit_dwo = re.findall(unit_pattern, result.stdout)
    index_pattern = r"^\s*\[\s*\d+\]\s+0x([0-9a-f]+)\s+([\d\s]+)$"
    offset_start = result.stdout.split("Offset table", 1)[-1].split("Size table", 1)[0]
    sizes_start = result.stdout.split("Size table", 1)[-1]
    index = {}
    if is_companion:
        assert "Offset table" in result.stdout and "Size table" in result.stdout
        for label, text in (("offsets", offset_start), ("sizes", sizes_start)):
            index[label] = {key: list(map(int, values.split()))
                            for key, values in re.findall(index_pattern, text, re.MULTILINE)
                            if values.strip()}
    return {"exit": result.returncode, "stdout_bytes": len(result.stdout.encode()),
            "stdout_sha256": sha256(result.stdout.encode()).hexdigest(),
            "diagnostics": Counter(result.stderr.splitlines()), "command": command,
            "unit_dwo_ids": sorted(unit_dwo), "compilation_units": result.stdout.count("Compilation Unit @ offset"),
            "cu_index": index}


def compiler_case(args, root, plan, version, prior, product_inventory, identity):
    cache = root / "cache"
    binary = root / "consumer"
    binary.unlink(missing_ok=True)
    companion = root / "consumer.dwp"
    companion.unlink(missing_ok=True)
    fixed = ["--edition=2021", "--crate-name", "consumer", "-C", "incremental=cache",
             "-C", "codegen-units=4", "--remap-path-prefix", f"{root}=/consumer",
             "--extern", "bridge=libbridge.rlib", "-L", "dependency=.", "consumer.rs", "-o", binary.name]
    with ExitStack() as held:
        before = product_inventory(cache, held)
        started = perf_counter_ns()
        outcome = subprocess.run([args.rustc, *plan, *fixed], cwd=root, capture_output=True, text=True, timeout=80)
        cost = perf_counter_ns() - started
        after = product_inventory(cache, held)
    row = {"exit": outcome.returncode, "compiler_stderr": outcome.stderr.replace(str(root), "$WORKSPACE"),
           "compiler_stdout": outcome.stdout.replace(str(root), "$WORKSPACE"),
           "compiler_ns": cost, "after": after, "before": before,
           "command": plan + [argument.replace(str(root), "$WORKSPACE") for argument in fixed],
           "inputs": {name: identity(root / name)
                      for name in ("consumer.rs", "libbridge.rlib", "libllmlang_native.rlib")}}
    if outcome.returncode:
        row["emitted_before_failure"] = sorted(path.name for path in (binary, companion) if path.exists())
        return row
    output = subprocess.check_output([binary], text=True, timeout=20).strip()
    assert output == f"{version} {prior.ORACLE}", output
    row.update({"whole": identity(binary), "sections": section_inventory(binary), "exec": output})
    if companion.is_file():
        row["companion"] = {"whole": identity(companion), "sections": section_inventory(companion)}
        if version == 2:
            row["companion"]["readelf"] = debug_probe(companion, True)
            row["skeleton_readelf"] = debug_probe(binary, False)
    return row


def profile(args, root, plan, prior, bridge, identity, work_products):
    """Hold paths and flags fixed across five phases for one ordinary output profile."""
    root.mkdir()
    source = root / "consumer.rs"
    source.write_text(prior.DRIVER)
    outcomes, refusals = {}, {}
    for name, version, transition in (("base", 1, "stage"), ("base_repeat", 1, "keep"),
                                      ("edited", 2, "stage"), ("edited_repeat", 2, "keep"),
                                      ("edited_empty", 2, "empty")):
        if transition == "stage":
            prior.stage(root, bridge[version], identity)
        if transition == "empty":
            rmtree(root / "cache")
        row = compiler_case(args, root, plan, version, prior, work_products, identity)
        outcomes[name] = row
        if row["exit"]:
            break
        if name in {"base", "edited", "edited_empty"}:
            refusals[name] = prior.optional(args, root, name == "base")
    return {"cases": outcomes, "optional_api": refusals}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--research-root", type=Path, default=Path.cwd())
    parser.add_argument("--checkout", type=Path, required=True)
    for name in ("server", "rustc"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    parser.add_argument("--ar", type=Path, default=Path("/usr/bin/ar"))
    parser.add_argument("--nm", type=Path, default=Path("/usr/bin/nm"))
    args = parser.parse_args()
    for name, value in vars(args).items():
        setattr(args, name, value.resolve(strict=True))
    prior, pins, archived = bindings(args)
    sys.path.insert(0, str(args.research_root / prior.PREVIOUS))
    earlier = prior.module(args.research_root / prior.PREVIOUS / "check.py", "pinned_metadata_consumer")
    files = prior.module(args.research_root / prior.INCREMENTAL / "compile.py", "pinned_product_reader")
    old, archive = earlier.load()
    outputs = {}
    with TemporaryDirectory(prefix="llmlang-rt11-linked-") as temporary:
        root = Path(temporary)
        source = root / "ordinary"
        source.mkdir()
        packages, exports, identity, snapshots = earlier.capture(args, old, archive, source)
        bridge = prior.make_bridges(args, root / "bridge", packages, exports, identity, earlier)
        for version, row in bridge.items():
            assert row["inputs"] == archived["bridge"][str(version)]["inputs"]
            assert row["bridge_source"] == archived["bridge"][str(version)]["bridge_source"]
        rmtree(source)
        for name, flags in PLAN["profiles"].items():
            app = root / "application"
            outputs[name] = profile(args, app, flags, prior, bridge, identity, files.work_products)
            rmtree(app)
        tools = {name: identity(path) for name, path in (("rustc", args.rustc), ("server", args.server),
                                                       ("readelf", Path("/usr/bin/readelf")),
                                                       ("ld", Path("/usr/bin/ld")))}
    bridge = {str(version): {key: value for key, value in row.items() if key != "files"}
              for version, row in bridge.items()}
    versions = {"rustc": subprocess.check_output([args.rustc, "-vV"], text=True).strip(),
                "readelf": subprocess.check_output(["/usr/bin/readelf", "--version"], text=True).splitlines()[0],
                "ld": subprocess.check_output(["/usr/bin/ld", "--version"], text=True).splitlines()[0],
                "python": sys.version.split()[0], "host": os.uname().sysname + " " + os.uname().machine}
    print(json.dumps({"baseline": PLAN["baseline"], "seed": os.environ.get("PYTHONHASHSEED"), "pins": pins,
                      "snapshots": snapshots, "tools": tools, "tool_versions": versions, "bridge": bridge,
                      "consumer_source": prior.DRIVER, "optional_source": prior.OPTIONAL, "profiles": outputs},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
