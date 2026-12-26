"""Observe named sections, loaded file bytes and normal ABI results for POB-025."""

import argparse
import ctypes
from hashlib import sha256
import importlib.util
from itertools import product
import json
import os
from pathlib import Path
import platform
import re
import struct
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
SERVER_SHA = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"


def digest(data):
    """Identify bytes without changing the observed input."""
    return sha256(data).hexdigest()


def elf(path, source_name, readelf):
    """Read ELF64 little-endian headers, named sections and ordered loadable file intervals."""
    data = path.read_bytes()
    assert data[:7] == b"\x7fELF\x02\x01\x01"
    _, kind, machine, _, entry, phoff, shoff, _, _, phsize, phnum, shsize, shnum, names = struct.unpack_from(
        "<16sHHIQQQIHHHHHH", data
    )
    assert kind == 3 and machine == 62 and phsize == 56 and shsize == 64 and entry == 0
    headers = [struct.unpack_from("<IIQQQQIIQQ", data, shoff + index * shsize) for index in range(shnum)]
    strings = headers[names]
    name_table = data[strings[4]:strings[4] + strings[5]]
    sections = {}
    for header in headers:
        name_start, section_type, flags, address, offset, size, *_ = header
        name = name_table[name_start:name_table.index(b"\0", name_start)].decode("ascii")
        assert name not in sections
        content = data[offset:offset + size] if section_type != 8 else b""
        assert section_type == 8 or len(content) == size
        occurrences = content.count(source_name)
        sections[name] = {"type": section_type, "flags": flags, "address": address, "offset": offset,
                          "bytes": size, "sha256": digest(content), "source_path_occurrences": occurrences}
        if occurrences:
            sections[name]["source_path_normalized_sha256"] = digest(content.replace(source_name, b"<source>"))
    segments = []
    for index in range(phnum):
        row = struct.unpack_from("<IIQQQQQQ", data, phoff + index * phsize)
        p_type, flags, offset, address, physical, files, memory, alignment = row
        if p_type == 1:
            assert files <= memory and offset + files <= len(data)
            segments.append({"flags": flags, "offset": offset, "address": address, "physical": physical,
                             "file_bytes": files, "memory_bytes": memory, "alignment": alignment,
                             "file_sha256": digest(data[offset:offset + files])})
    output = subprocess.check_output([readelf, "-W", "-l", path], text=True)
    independent = [[int(field, 16) for field in line.split()[1:6]] for line in output.splitlines()
                   if re.match(r"^\s*LOAD\s", line)]
    assert independent == [[row[key] for key in ("offset", "address", "physical", "file_bytes", "memory_bytes")]
                           for row in segments]
    return {"sha256": digest(data), "bytes": len(data), "sections": sections, "load_segments": segments}


def source_oracle(library, module):
    """Check all twenty fixture inputs per exported route through the ordinary ABI."""
    handle = ctypes.CDLL(str(library))
    samples = {}
    for variant in module.VARIANTS:
        operation = getattr(handle, "llmlang_c_pob025_slice_" + variant)
        operation.argtypes = ctypes.c_int64, ctypes.c_int64
        operation.restype = ctypes.c_int64
        samples[variant] = []
        for length, index in product(range(4), range(-1, 4)):
            expected = module.oracle(length, index, variant)[1]
            actual = operation(length, index)
            assert actual == expected, (variant, length, index, actual, expected)
            samples[variant].append([length, index, actual])
    return samples


def normal_builds(server_path, rustc, readelf, module, root):
    """Observe four ordinary builds while selecting the same published snapshot."""
    from mcp_e2e import scope, server

    subjects = tuple("slice_" + variant for variant in module.VARIANTS)
    bodies = {key: row["canonicalBody"] for key, row in json.loads(module.BODY_RECORD.read_text()).items()}
    builds = {}
    capture = root / "captured"
    first_invocation = None
    input_bytes = None
    with patch.dict(os.environ, {"RUSTC": str(HERE / "capture-rustc.py"), "POB025_REAL_RUSTC": str(rustc),
                                 "POB025_COMPILER_RECORD": str(capture), "TMPDIR": str(root)}):
        with server(server_path, root / "catalog") as client:
            workspace = module.author(client, "pob025_native_observation", subjects, bodies, False)
            assert module.HELPERS.report(client, workspace)["status"] == "NO_OBLIGATIONS"
            snapshot = client.call("commit_workspace", scope(workspace))
            selected = module.resolve(client, {"snapshot_id": snapshot["snapshot_id"]}, workspace, subjects, bodies)
            for mode, optimize in (("O0", False), ("O3", True)):
                for copy_id in (1, 2):
                    build = client.call("build_package", {"snapshot_id": snapshot["snapshot_id"],
                                         "target": "linux-x86_64", "artifact_kind": "c_shared", "optimize": optimize})
                    path = Path(build["artifact"])
                    observed_path = path.rename(root / f"{mode}-{copy_id}.so")
                    try:
                        assert build["verification_status"] == "unchecked"
                        invocation = json.loads((capture / "invocation.json").read_text())
                        content = (capture / "generated.rs").read_bytes()
                        if first_invocation is None:
                            first_invocation, input_bytes = invocation, content
                        assert content == input_bytes
                        normalized = invocation["args"].copy()
                        normalized[normalized.index(invocation["source"])] = "<source>"
                        normalized[normalized.index("-o") + 1] = "<output>"
                        if copy_id == 2:
                            assert normalized == builds[f"{mode}-1"]["compiler_args"]
                        builds[f"{mode}-{copy_id}"] = {
                            "compiler_args": normalized, "invocation": invocation, "source_sha256": digest(content),
                            "elf": elf(observed_path, invocation["source"].encode(), readelf),
                            "observations": source_oracle(observed_path, module), "verification": build["verification_status"],
                        }
                    finally:
                        observed_path.unlink()
                        (capture / "invocation.json").unlink()
                        (capture / "generated.rs").unlink()
                        capture.rmdir()
    return selected, builds, first_invocation, input_bytes


def controls(rustc, readelf, root, invocation, source):
    """Vary source path and cwd separately under the captured O0 invocation."""
    variants = {}
    for name in ("left", "side", "right"):
        directory = root / name
        directory.mkdir()
        (directory / "package.rs").write_bytes(source)
    plan = (("fixed", "left", "left", False), ("repeat", "left", "left", False),
            ("source", "side", "left", False), ("source_longer", "right", "left", False),
            ("cwd", "left", "side", False), ("output", "left", "left", False),
            ("both", "side", "side", False), ("remap_left", "left", "left", True),
            ("remap_right", "side", "side", True))
    for label, source_dir, cwd_dir, remap in plan:
        output = root / ("alternate.so" if label == "output" else "control.so")
        source_path = root / source_dir / "package.rs"
        args = invocation["args"].copy()
        args[args.index(invocation["source"])] = str(source_path)
        args[args.index("-o") + 1] = str(output)
        if remap:
            args.extend(("--remap-path-prefix", f"{root / source_dir}=/llmlang/research"))
        subprocess.run([rustc, *args], cwd=root / cwd_dir, check=True, capture_output=True)
        try:
            variants[label] = elf(output, str(source_path).encode(), readelf)
        finally:
            output.unlink()
    return variants


def compare(first, second):
    """Compare exact loadable bytes and each named ELF section."""
    def section_bytes(view):
        return {name: row["sha256"] for name, row in view["sections"].items()}

    first_sections, second_sections = section_bytes(first), section_bytes(second)
    return {"whole_elf_equal": first["sha256"] == second["sha256"],
            "load_bytes_and_layout_equal": first["load_segments"] == second["load_segments"],
            "different_section_bytes": sorted(name for name in first_sections.keys() | second_sections.keys()
                                              if first_sections.get(name) != second_sections.get(name))}


def main():
    """Run from exact pinned source and retain full digests plus independently checked observations."""
    parser = argparse.ArgumentParser(description=__doc__)
    for argument in ("checkout", "server", "rustc", "readelf"):
        parser.add_argument(argument, type=Path)
    args = parser.parse_args()
    root = args.checkout.resolve()
    fixture = PROTOCOL["fixture"]
    sources = {}
    for relative in (fixture + "/check.py", fixture + "/bodies.json", "draft/src/server/native.rs",
                     "draft/build/server/tests/mcp_e2e.py",
                     "research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB014-OPTION-ROUTING-01/check.py"):
        exact = subprocess.check_output(["git", "-C", root, "show", PROTOCOL["baseline"] + ":" + relative])
        assert exact == (root / relative).read_bytes()
        sources[relative] = digest(exact)
    assert digest(args.server.read_bytes()) == SERVER_SHA
    spec = importlib.util.spec_from_file_location("guarded_index", root / fixture / "check.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    sys.path.insert(0, str(root / "draft/build/server/tests"))
    from mcp_e2e import shutdown_suite_daemons

    rustc = args.rustc.resolve()
    readelf = args.readelf.resolve()
    try:
        with TemporaryDirectory(prefix="llmlang-index-elf-") as directory:
            work = Path(directory)
            selected, builds, invocation, source = normal_builds(args.server.resolve(), rustc, readelf, module, work)
            direct = controls(rustc, readelf, work, invocation, source)
    finally:
        shutdown_suite_daemons()
    comparisons = {mode: compare(builds[mode + "-1"]["elf"], builds[mode + "-2"]["elf"])
                   for mode in ("O0", "O3")}
    for name in ("repeat", "source", "source_longer", "cwd", "output", "both"):
        comparisons[name] = compare(direct["fixed"], direct[name])
    comparisons["remapped"] = compare(direct["remap_left"], direct["remap_right"])
    print(json.dumps({"baseline": PROTOCOL["baseline"], "source_pins": sources, "python": platform.python_version(),
                      "rustc": subprocess.check_output([rustc, "--version"], text=True).strip(),
                      "rustc_sha256": digest(rustc.read_bytes()), "readelf_sha256": digest(readelf.read_bytes()),
                      "server_sha256": SERVER_SHA, "checker": digest(Path(__file__).read_bytes()),
                      "capture": digest((HERE / "capture-rustc.py").read_bytes()), "selected": selected,
                      "comparisons": comparisons, "ordinary": builds, "controls": direct},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
