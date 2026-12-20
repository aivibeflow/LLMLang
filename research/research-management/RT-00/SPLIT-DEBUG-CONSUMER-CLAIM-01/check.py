"""Inspect downstream source-location lookup on exact ordinary split-debug artifacts."""

import argparse
from hashlib import sha256
import importlib.util
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch
from zlib import crc32

BASE = "f26265f06552d5b84cd64d3db69ffda442ce066d"
RT11 = Path("research/toolchain-and-collaboration/RT-11")
FIXTURE = RT11 / "SPLIT-DEBUG-ACTION-IDENTITY-01"


def pin(checkout):
    """Bind the review to exact archive files, library interfaces and decisions."""
    paths = [FIXTURE / name for name in ("check.py", "observe_objcopy.py", "protocol.json",
                                        "replay-37.json", "replay-91.json", "summary.json")]
    paths.extend((RT11 / "RT-11-SPLIT-DEBUG-ACTION-IDENTITY.md", Path("draft/src/server/native.rs"),
                  Path("research/research-management/registry/stage-3.json")))
    sources = {}
    for path in paths:
        blob = subprocess.check_output(["git", "-C", checkout, "rev-parse", f"{BASE}:{path}"], text=True).strip()
        raw = subprocess.check_output(["git", "-C", checkout, "cat-file", "blob", blob])
        assert raw == (checkout / path).read_bytes()
        sources[str(path)] = {"git_blob": blob, "sha256": sha256(raw).hexdigest()}
    spec = importlib.util.spec_from_file_location("split_debug_subject", checkout / FIXTURE / "check.py")
    pinned = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(pinned)
    archives = [json.loads((checkout / FIXTURE / f"replay-{seed}.json").read_text()) for seed in (37, 91)]
    return pinned, sources, archives


def locations(tool, kind, binary, addresses, clean_path):
    """Ask a real local debugger consumer to resolve the prescribed virtual addresses."""
    if kind == "gnu":
        argv = [tool, "-C", "-f", "-s", "-e", binary]
    else:
        argv = [tool, "--no-debuginfod", f"--debug-file-directory={clean_path}",
                "--no-inlines", "--output-style=JSON", f"--obj={binary}"]
    env = os.environ | {"DEBUGINFOD_URLS": ""}
    result = subprocess.run([*argv, *(hex(address) for address in addresses)],
                            text=True, capture_output=True, check=True, timeout=30, env=env)
    lines = result.stdout.splitlines()
    rows = []
    if kind == "gnu":
        assert len(lines) == 2 * len(addresses)
        for index in range(0, len(lines), 2):
            file, _, line = lines[index + 1].partition(":")
            number = re.match(r"\d+", line)
            rows.append({"file": file, "line": int(number.group(0)) if number else 0,
                         "function": lines[index]})
    else:
        response = json.loads(result.stdout)
        assert len(response) == len(addresses)
        for address, detail in zip(addresses, response, strict=True):
            assert int(detail["Address"], 16) == address
            frame, = detail["Symbol"]
            rows.append({"file": Path(frame["FileName"]).name, "line": frame["Line"],
                         "function": frame["FunctionName"]})
    diagnostic = result.stderr.replace(str(binary.parent), "$ARTIFACT_DIRECTORY")
    return {"locations": rows, "stderr": diagnostic}


def choose_addresses(nm, gnu, source, clean_path):
    """Nominate code addresses exclusively from the exact unstripped input."""
    raw = subprocess.check_output([nm, "-n", "-S", "--defined-only", source], text=True)
    symbols = []
    for line in raw.splitlines():
        match = re.fullmatch(r"([0-9a-f]+)\s+([0-9a-f]+)\s+([Tt])\s+(\S+)", line)
        if match and int(match[2], 16):
            symbols.append({"address": int(match[1], 16), "size": int(match[2], 16), "symbol": match[4]})
    candidates = locations(gnu, "gnu", source, [symbol["address"] for symbol in symbols], clean_path)
    selected = [symbol for symbol, location in zip(symbols, candidates["locations"], strict=True)
                if location["file"] == "package.rs" and location["line"] > 0]
    assert selected
    addresses = sorted({address for row in selected
                        for address in (row["address"], row["address"] + row["size"] // 2)})
    return selected, addresses


def symbolize(path, addresses, args, clean_path):
    """Collect both ordinary consumer results on the given exact executable or sidecar."""
    return {name: locations(tool, name, path, addresses, clean_path)
            for name, tool in (("gnu", args.addr2line), ("llvm", args.symbolizer))}


def run_controls(paired, args, pinned, directory, clean_path):
    """Use real archived-tool outputs for wrong companion and absent companion controls."""
    rows = {}
    for owner, other in (("gnu", "llvm"), ("llvm", "gnu")):
        reference, primary, sidecar_name, sidecar = paired[owner]
        crossed = paired[other][3]
        assert sidecar != crossed
        record = {}
        for kind, data in (("missing", None), ("crossed", crossed)):
            test_root = directory / f"{owner}-{kind}"
            test_root.mkdir()
            binary = test_root / reference["binary_name"]
            binary.write_bytes(primary)
            binary.chmod(0o700)
            if data is not None:
                (test_root / sidecar_name).write_bytes(data)
            linked = pinned.sections(binary)[".gnu_debuglink"]
            assert f"{int.from_bytes(linked[-4:], 'little'):08x}" == reference["delivery"]["debuglink"]["crc32"]
            checksum = None if data is None else f"{crc32(data):08x}"
            assert checksum != reference["delivery"]["debuglink"]["crc32"]
            existing = None if data is None else sha256(data).hexdigest()
            assert existing != reference["delivery"]["debug"]["sha256"]
            runtime = subprocess.run([binary], capture_output=True, text=True, check=True, timeout=10)
            observed = [runtime.returncode, runtime.stdout, runtime.stderr]
            assert observed == reference["delivery"]["outcome"]
            record[kind] = {"embedded_crc": reference["delivery"]["debuglink"]["crc32"],
                            "present_crc": checksum, "present_sha256": existing, "companion_name": sidecar_name,
                            "companion_identity_matched": False, "runtime": observed,
                            "observed": symbolize(binary, reference["addresses"], args, clean_path)}
            shutil.rmtree(test_root)
        rows[owner] = record
    return rows


def main():
    """Run the archived comparisons with a second consumer-level observer."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, default=Path.cwd())
    for key in ("server", "rustc", "gnu", "llvm", "nm", "addr2line", "symbolizer"):
        parser.add_argument(f"--{key}", type=Path, required=True)
    args = parser.parse_args()
    for key in vars(args):
        setattr(args, key, getattr(args, key).resolve(strict=True))
    pinned, sources, archives = pin(args.checkout)
    inputs = pinned.check_inputs(args.checkout, args.server)
    sys.path.insert(0, str(args.checkout / pinned.TESTS))
    import mcp_e2e as mcp
    tools = {name: getattr(args, name) for name in ("gnu", "llvm")}
    objcopy = {name: pinned.tool_identity(path) for name, path in tools.items()}
    compiler = pinned.tool_identity(args.rustc)
    assert all(dict(archive["pin_sha256"]) == inputs and archive["objcopy"] == objcopy and
               archive["rustc"] == compiler for archive in archives)
    initial_delivery = pinned.delivery
    samples, paired = [], {}
    with TemporaryDirectory(prefix="split-debug-consumer-") as folder:
        scratch = Path(folder)
        clean_path = scratch / "empty-debug-directory"
        clean_path.mkdir()

        def review(binary, debug):
            """Check exact original delivery then invoke ordinary lookup before retirement."""
            delivery = initial_delivery(binary, debug)
            direct = binary.parent == scratch
            original = scratch / ("matched-unstripped" if direct else "unstripped")
            symbols, addresses = choose_addresses(args.nm, args.addr2line, original, clean_path)
            observed = {"binary_name": binary.name, "delivery": delivery, "symbols": symbols,
                        "addresses": addresses, "unstripped": pinned.identity(original),
                        "reference": symbolize(original, addresses, args, clean_path),
                        "matched": symbolize(binary, addresses, args, clean_path),
                        "sidecar_explicit": symbolize(debug, addresses, args, clean_path)}
            samples.append(observed)
            if direct:
                index = len(samples) - 6
                family = "gnu" if index < 2 else "llvm"
                paired[family] = (observed, binary.read_bytes(), debug.name, debug.read_bytes())
            return delivery

        try:
            with patch.object(pinned, "delivery", review):
                request, ordinary = pinned.ordinary(mcp, args, scratch, tools)
                direct = pinned.direct(scratch, tools, f"{request['snapshot_id']}-{request['target']}")
        finally:
            mcp.shutdown_suite_daemons()
        assert all(archive["request"] == request for archive in archives)
        assert len(samples) == 9 and set(paired) == set(tools)
        assert paired["gnu"][0]["unstripped"] == paired["llvm"][0]["unstripped"]
        assert paired["gnu"][0]["addresses"] == paired["llvm"][0]["addresses"]
        controls = run_controls(paired, args, pinned, scratch, clean_path)
    keys = [*ordinary, "direct_gnu_1", "direct_gnu_2", "direct_llvm_1", "direct_llvm_2"]
    for report, sample in zip([*ordinary.values(), *direct], samples, strict=True):
        assert report["unstripped"] == sample["unstripped"]
        assert report["primary"] == sample["delivery"]["primary"]
    print(json.dumps({"baseline": BASE, "sources": sources, "inputs": inputs, "request": request,
                      "ordinary_pins": ordinary, "direct_pins": direct,
                      "server": pinned.identity(args.server), "rustc": compiler, "objcopy": objcopy,
                      "consumers": {name: pinned.tool_identity(getattr(args, name))
                                    for name in ("nm", "addr2line", "symbolizer")},
                      "seed": os.environ.get("PYTHONHASHSEED"), "ordinary_and_direct": dict(zip(keys, samples, strict=True)),
                      "negative_controls": controls}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
