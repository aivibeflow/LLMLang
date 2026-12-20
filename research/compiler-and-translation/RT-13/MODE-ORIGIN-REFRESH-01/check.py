"""Measure source-origin refresh work on matched LLVM, GCC, Rust and JIT fixtures."""

import argparse
import ast
from difflib import SequenceMatcher
from hashlib import sha256
import json
from pathlib import Path
import platform
import runpy
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_text())
RT_RELATIVE = "research/compiler-and-translation/RT-13"
TOOLS = ("cc", "cxx", "rustc", "opt", "llc", "objcopy", "objdump", "dwarfdump",
         "addr2line", "readelf", "orc", "cranelift")
SOURCE_LINE = "    emit(value)\n"
SOURCE_EDIT = "    # Emit only the published result.\n\n"
INPUTS = (
    "MATCHED-BACKEND-MODES-01/run.py", "MATCHED-BACKEND-MODES-01/driver.c",
    "MATCHED-BACKEND-MODES-01/criteria.json", "JIT-SHARED-CONFORMANCE-01/run.py",
    "JIT-SHARED-CONFORMANCE-01/evidence.json", "DWARF-ORIGINS-01/run.py",
    "GENERATED-CPP-INTEGERS-01/lower_cpp.py", "GENERATED-RUST-INTEGERS-01/lower_rust.py",
    "cranelift-checked-add/run.py",
)


def independent(case):
    """Check direct signed integer range, untouched sentinel and effect order."""
    a, b, enable = case

    def signed(word):
        return int.from_bytes(word.to_bytes(4, "little"), "little", signed=True)

    if not enable:
        return {"status": 0, "out_slot": b, "effects": [a, b]}
    value = signed(a) + signed(b)
    if not -(1 << 31) <= value < (1 << 31):
        return {"status": 1, "out_slot": 0xabad1234, "effects": [a]}
    output = value & 0xffffffff
    return {"status": 0, "out_slot": output, "effects": [a, output]}


def lines(source):
    """Recover callback lines independently of the borrowed AST site extractor."""
    return [idx for idx, line in enumerate(source.splitlines(), 1)
            if line.strip() in ("emit(a)", "emit(value)")]


def changed_lines(before, after):
    """Retain exact before/after line spans for an independent churn calculation."""
    old, new = before.splitlines(), after.splitlines()
    matcher = SequenceMatcher(a=old, b=new, autojunk=False)
    return [{"operation": operation, "old_lines": old[start:stop], "new_lines": new[begin:end]}
            for operation, start, stop, begin, end in matcher.get_opcodes() if operation != "equal"]


def check_observations(profiles, args, directory, mode, artifact, payload, expected, ir=None):
    """Assert parity; omit process time because this comparison measures refresh actions."""
    rows, _, _, machine = profiles["observe"](args, directory, mode, artifact, payload, ir=ir)
    assert rows == expected, mode
    return {"cases": len(rows), "trace_sha256": profiles["sha256"](
        json.dumps(rows, sort_keys=True, separators=(",", ":")).encode()).hexdigest()}, machine


def aot(profiles, models, args, root, driver, generated, payload, expected, positions):
    """Perform a clean dual build and test reuse with retained original bytes."""
    observe = profiles["origins"]
    outcomes = {}
    for mode in profiles["AOT"]:
        paths, records = {}, {}
        for label in ("base", "edit"):
            directory = root / (mode + "-" + label)
            directory.mkdir()
            artifact, _ = profiles["build"](args, directory, mode, generated[label], driver)
            obj = directory / "probe.o"
            sidecar = artifact if "release" not in mode else profiles["split"](args, artifact)
            mapping = None
            path = models["SOURCE_FILE"]
            if mode.startswith("rust"):
                path = profiles["RUST_PATH"]
                source = generated[label][mode]
                mapping = dict(zip([models["source_line"](source, statement)
                                    for statement in ("emit(a);", "emit(value);")], positions[label], strict=True))
            found = observe(args, artifact, sidecar, path, mapping)
            assert [row["origin"] for row in found] == positions[label]
            receipt, _ = check_observations(profiles, args, directory, mode, artifact, payload, expected)
            records[label] = {
                "object": profiles["identity"](obj), "elf": profiles["identity"](artifact),
                "text": profiles["text_identity"](args, artifact),
                "generated_input": sha256(generated[label][mode].encode()).hexdigest(),
                "detached": None if artifact == sidecar else profiles["debug_link"](args, artifact, sidecar),
                "source_map": mapping, "locations": found, "observations": receipt,
            }
            paths[label] = (artifact, sidecar, path)
        old_elf, old_debug, location = paths["base"]
        edit_elf, _, _ = paths["edit"]
        old_positions = [row["origin"] for row in observe(args, old_elf, old_debug, location,
                                                          records["base"]["source_map"])]
        assert old_positions == positions["base"] and old_positions != positions["edit"]
        stale_debug = None
        if "release" in mode:
            try:
                profiles["debug_link"](args, edit_elf, old_debug)
            except ValueError as error:
                stale_debug = str(error)
            else:
                stale_debug = "accepted exact reusable sidecar"
        refreshed_reuse = None
        if mode.startswith("rust"):
            assert all(records["base"][item] == records["edit"][item] for item in ("object", "elf", "detached"))
            reused = observe(args, old_elf, old_debug, location, records["edit"]["source_map"])
            assert reused == records["edit"]["locations"]
            refreshed_reuse = {"origins": [row["origin"] for row in reused],
                               "source_map_rows_replaced": sum(records["base"]["source_map"][key] != value
                                                               for key, value in records["edit"]["source_map"].items())}
        outcomes[mode] = {"builds": records, "stale_positions": old_positions, "stale_matches": False,
                          "stale_detached_file": stale_debug, "reuse_with_refreshed_map": refreshed_reuse}
    return outcomes


def main():
    """Run only pinned historical inputs with the declared source edit."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, required=True)
    for name in TOOLS:
        parser.add_argument(f"--{name}", required=True, type=lambda path: Path(path).absolute())
    args = parser.parse_args()
    checkout = args.checkout.resolve()
    rt = checkout / RT_RELATIVE
    inputs = {}
    for relative in INPUTS:
        path = rt / relative
        source = subprocess.check_output(["git", "-C", checkout, "show", PLAN["baseline"] + ":" +
                                          RT_RELATIVE + "/" + relative])
        assert path.read_bytes() == source, relative
        inputs[relative] = sha256(source).hexdigest()
    profiles = runpy.run_path(str(rt / INPUTS[0]))
    for name, digest in profiles["PINS"].items():
        assert profiles["identity"](getattr(args, name))["sha256"] == digest
    prior = runpy.run_path(str(rt / "JIT-SHARED-CONFORMANCE-01/run.py"))
    models = runpy.run_path(str(rt / "DWARF-ORIGINS-01/run.py"))
    cpp = runpy.run_path(str(rt / "GENERATED-CPP-INTEGERS-01/lower_cpp.py"))
    receipt = json.loads((rt / "JIT-SHARED-CONFORMANCE-01/evidence.json").read_text())
    for path, digest in receipt["oracle_sources_sha256"].items():
        assert profiles["identity"](prior["FIXTURE"] / path)["sha256"] == digest
    source = prior["SOURCE"].replace("operation", "checked_sadd")
    assert source.count(SOURCE_LINE) == 1
    edited = source.replace(SOURCE_LINE, SOURCE_EDIT + SOURCE_LINE)
    assert ast.dump(ast.parse(source)) == ast.dump(ast.parse(edited))
    positions = {"base": lines(source), "edit": lines(edited)}
    assert positions["base"] == [2, 7] and positions["edit"] == [2, 9]
    generated = {}
    for label, text in (("base", source), ("edit", edited)):
        program = prior["compile_source"](text)
        assert list(models["origins"](text).values()) == positions[label]
        llvm = models["add_llvm_debug"](prior["lower"]((program,)), models["origins"](text))
        cxx = profiles["mapped_cpp"](cpp["lower"]((program,)), *positions[label], models["SOURCE_FILE"])
        rust = models["lower_rust"]((program,))
        generated[label] = dict(zip(profiles["AOT"], (llvm, llvm, cxx, rust), strict=True))
    changes = {mode: changed_lines(generated["base"][mode], generated["edit"][mode]) for mode in profiles["AOT"]}
    cases = prior["cases"]()
    expected = [independent(case) for case in cases]
    assert len(cases) == 4596 and prior["digest_rows"](expected) == receipt["reference_sha256"]
    payload = "".join(f"{a} {b} {enable}\n" for a, b, enable in cases)
    dataset = sha256(payload.encode()).hexdigest()
    assert dataset == receipt["input_sha256"]
    jit = {}
    with TemporaryDirectory(prefix="llmlang-origin-refresh-") as temporary:
        root = Path(temporary)
        driver = root / "driver.o"
        profiles["command"](args.cc, "-std=c17", "-O2", "-Wall", "-Wextra", "-Werror", "-c",
                            rt / "MATCHED-BACKEND-MODES-01/driver.c", "-o", driver)
        native = aot(profiles, models, args, root, driver, generated, payload, expected, positions)
        for which in ("base", "edit"):
            directory = root / ("jit-" + which)
            directory.mkdir()
            ir = generated[which][profiles["AOT"][0]]
            orc, _ = check_observations(profiles, args, directory, "llvm-orc-O3", None, payload, expected, ir)
            cranelift, machine = check_observations(profiles, args, directory, "cranelift-speed", None, payload, expected)
            jit[which] = {"orc": orc, "orc_input_sha256": sha256(ir.encode()).hexdigest(),
                          "cranelift": cranelift, "cranelift_outputs": [profiles["identity"](p) for p in machine]}
    assert jit["base"]["cranelift_outputs"] == jit["edit"]["cranelift_outputs"]
    output = {
        "baseline": PLAN["baseline"], "protocol_sha256": sha256((HERE / "protocol.json").read_bytes()).hexdigest(),
        "python": platform.python_version(), "target": [platform.system(), platform.machine(), platform.release()],
        "tool_hashes": {name: profiles["identity"](getattr(args, name)) for name in TOOLS},
        "tool_versions": {name: subprocess.check_output([getattr(args, name), "--version"], text=True).splitlines()[0]
                          for name in TOOLS if name not in profiles["PINS"]},
        "historical_inputs": inputs, "input_sha256": dataset,
        "source": {"base": {"canonicalBody": source}, "edit": {"canonicalBody": edited}},
        "expected_positions": positions, "generated_carrier_diff": changes, "aot": native, "jit": jit,
    }
    print(json.dumps(output, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
