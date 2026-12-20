"""Replay an exact origin edit through a live ORC GDB JIT registration."""

import argparse
from base64 import b64encode
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import runpy
import shlex
import struct
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
BASE = "3db116db5686e213c15240465a4b10269ee97a28"
RT = Path("research/compiler-and-translation/RT-13")
ORIGIN = RT / "MODE-ORIGIN-REFRESH-01"
CASES = RT / "JIT-SHARED-CONFORMANCE-01"
DWARF = RT / "DWARF-ORIGINS-01"
ORC = RT / "JIT-MATERIALIZATION-01"
REGISTRY = Path("research/research-management/registry/stage-6.json")


def run(*argv):
    """Run a read-only external checker or compile inside disposable output space."""
    result = subprocess.run(argv, text=True, capture_output=True, check=False, timeout=60,
                            env=os.environ | {"LC_ALL": "C"})
    assert result.returncode == 0, (result.returncode, result.stderr)
    return result.stdout


def fingerprint(data):
    """Retain exact file identity and size."""
    return {"bytes": len(data), "sha256": sha256(data).hexdigest()}


def pin_input(root, relative):
    """Read the historical blob and verify every file used from the checkout."""
    blob = run("git", "-C", root, "rev-parse", f"{BASE}:{relative}").strip()
    data = subprocess.check_output(["git", "-C", root, "cat-file", "blob", blob])
    # The registry records the original criterion. Only its archived version is used.
    if relative != REGISTRY and data != (root / relative).read_bytes():
        raise ValueError(f"changed ORC replay input: {relative}")
    return {"git_blob": blob, **fingerprint(data)}


def load(root):
    """Read the four compared reports and original records at exact Git identities."""
    paths = [ORIGIN / "evidence.json", ORIGIN / "check.py", ORIGIN / "protocol.json",
             CASES / "run.py", CASES / "evidence.json", DWARF / "run.py", ORC / "orc.cpp", REGISTRY]
    for report in ("RT-13-MATCHED-BACKEND-MODES.md", "RT-13-MODE-ORIGIN-REFRESH.md",
                   "RT-13-MODE-WARM-LOOP.md", "RT-13-MODE-AARCH64-PORTABILITY.md"):
        paths.append(RT / report)
    pins = {str(relative): pin_input(root, relative) for relative in paths}
    old = json.loads((root / ORIGIN / "evidence.json").read_text())
    origins = runpy.run_path(str(root / ORIGIN / "check.py"))
    subject = runpy.run_path(str(root / CASES / "run.py"))
    model = runpy.run_path(str(root / DWARF / "run.py"))
    archived_cases = json.loads((root / CASES / "evidence.json").read_text())
    for relative, digest in archived_cases["oracle_sources_sha256"].items():
        path = subject["FIXTURE"] / relative
        assert fingerprint(path.read_bytes())["sha256"] == digest
        pins[str(path.relative_to(root))] = fingerprint(path.read_bytes())
    return pins, old, origins, subject, model


def build(root, args, work, tools):
    """Use the exact old ORC helper prefix and the new bounded registration observer."""
    prefix, _ = (root / ORC / "orc.cpp").read_text().split("int main(", 1)
    source = work / "observer.cpp"
    source.write_text(prefix + (HERE / "observe.cpp").read_text())
    launcher = work / "observe"
    flags = shlex.split(run(tools / "llvm-config", "--cxxflags"))
    run(args.cxx, *flags, "-O0", "-g0", source, args.library, "-o", launcher)
    return launcher, fingerprint(source.read_bytes())


def sections_from_elf(data):
    """Read the actual symbol file's section addresses and flags independently."""
    assert data[:6] == b"\x7fELF\x02\x01" and struct.unpack_from("<H", data, 18)[0] == 62
    shoff, = struct.unpack_from("<Q", data, 40)
    width, count, name_index = struct.unpack_from("<HHH", data, 58)
    assert width == 64
    section_format = struct.Struct("<IIQQQQIIQQ")
    rows = [section_format.unpack_from(data, shoff + i * width) for i in range(count)]
    names_offset, names_size = rows[name_index][4:6]
    strings = data[names_offset:names_offset + names_size]
    result = {}
    for location, kind, flags, address, offset, size, *_ in rows:
        name = strings[location:strings.index(0, location)].decode()
        assert offset + size <= len(data) or kind == 8
        result[name] = {"kind": kind, "flags": flags, "address": address, "size": size,
                        "data": data[offset:offset + size] if kind != 8 else b""}
    return result


def inspect(path, loaded, returns, model, tools):
    """Resolve actual callback PCs from the live registered symbol file."""
    data = path.read_bytes()
    sections = sections_from_elf(data)
    layout = run(tools / "llvm-objdump", "--disassemble-symbols=probe_0", "--no-show-raw-insn", path)
    visits = re.findall(r"^\s*([0-9a-f]+):\s+(.+)$", layout, re.M)
    pcs = []
    for index, (address, instruction) in enumerate(visits[:-1]):
        if re.match(r"callq?\s+\*", instruction):
            pcs.append((int(address, 16), int(visits[index + 1][0], 16)))
    assert len(pcs) == 2, layout
    assert [fallthrough - loaded for _, fallthrough in pcs] == returns, (loaded, visits, returns)
    assert "No errors." in run(tools / "llvm-dwarfdump", "--verify", path)
    source = []
    for address, _ in pcs:
        reply = run(tools / "llvm-addr2line", "-e", path, hex(address)).strip()
        file, line = reply.rsplit(":", 1)
        assert file == model["SOURCE_FILE"]
        source.append({"file": file, "line": int(line.split()[0]), "offset": address - loaded})
    assert int(visits[0][0], 16) == loaded
    owner, = [name for name, row in sections.items()
              if row["flags"] & 4 and row["address"] <= loaded < row["address"] + row["size"]]
    return {"symbol_file": fingerprint(data), "registered_elf_base64": b64encode(data).decode("ascii"),
            "text": fingerprint(sections[owner]["data"]),
            "text_section": owner,
            "dwarf_line_table": fingerprint(sections[".debug_line"]["data"]), "callback_sites": source}


def one_session(probe, vectors, inputs, work, expected, archive, model, tools):
    """Read the two live registrations, all runtime rows and removal observations."""
    files = {label: work / f"{label}.registered.elf" for label in inputs}
    lines = iter(run(probe, vectors, inputs["base"], files["base"], inputs["edit"], files["edit"]).splitlines())
    outputs = {}
    for label in inputs:
        registered, version, action, loaded, size = next(lines).split()
        assert (registered, version, action) == ("register", "1", "1")
        observations = []
        for _ in expected:
            name, status, slot, *effects = next(lines).split()
            assert name == "check"
            observations.append({"status": int(status), "out_slot": int(slot), "effects": list(map(int, effects))})
        assert observations == expected
        _, *offsets = next(lines).split()
        assert next(lines) == "unregister 2 1"
        source = inspect(files[label], int(loaded), list(map(int, offsets)), model, tools)
        assert len(files[label].read_bytes()) == int(size)
        assert [row["line"] for row in source["callback_sites"]] == archive["expected_positions"][label]
        trace = sha256(json.dumps(observations, sort_keys=True, separators=(",", ":")).encode()).hexdigest()
        assert trace == archive["jit"][label]["orc"]["trace_sha256"]
        outputs[label] = {"loaded_entry": int(loaded), "registration_version": int(version), "register_action": int(action),
                          "callback_return_offsets": list(map(int, offsets)), "removed": True, "unregister_action": 2,
                          "cases": len(observations), "observation_sha256": trace, **source}
    assert next(lines, None) is None
    return outputs


def main():
    """Materialize both pinned revisions in one actual ORC session."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, default=Path.cwd())
    parser.add_argument("--llvm", type=Path, required=True)
    parser.add_argument("--library", type=Path, required=True)
    parser.add_argument("--cxx", type=Path, default=Path("/usr/bin/g++"))
    args = parser.parse_args()
    root, tools = args.checkout.resolve(), args.llvm.resolve()
    pins, archive, origins, subject, model = load(root)
    cases = subject["cases"]()
    expected = [origins["independent"](case) for case in cases]
    with TemporaryDirectory(prefix="llvm-registered-origins-") as folder:
        work = Path(folder)
        vectors = work / "vectors"
        vectors.write_text("".join(" ".join(map(str, case)) + "\n" for case in cases))
        assert fingerprint(vectors.read_bytes())["sha256"] == archive["input_sha256"]
        inputs = {}
        for label in ("base", "edit"):
            text = archive["source"][label]["canonicalBody"]
            ir = model["add_llvm_debug"](subject["lower"]((subject["compile_source"](text),)), model["origins"](text))
            inputs[label] = work / f"{label}.ll"
            inputs[label].write_text(ir)
            assert fingerprint(ir.encode())["sha256"] == archive["jit"][label]["orc_input_sha256"]
        probe, source = build(root, args, work, tools)
        observed = one_session(probe, vectors, inputs, work, expected, archive, model, tools)
        runtime = {"probe": fingerprint(probe.read_bytes()), "probe_source": source,
                   "library": fingerprint(args.library.read_bytes()),
                   "readers": {name: fingerprint((tools / name).read_bytes())
                               for name in ("llvm-config", "llvm-objdump", "llvm-dwarfdump", "llvm-addr2line")},
                   "compiler": run(args.cxx, "--version").splitlines()[0],
                   "llvm": run(tools / "llvm-config", "--version").strip()}
    print(json.dumps({"baseline": BASE, "pins": pins, "tools": runtime, "cases_sha256": archive["input_sha256"],
                      "phases": observed, "seed": os.environ.get("PYTHONHASHSEED")}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
