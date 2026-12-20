"""Replay one release/acquire handoff on pthreads and shared-memory Wasm workers."""

import argparse
from hashlib import sha256
import importlib.util
import json
from pathlib import Path
import platform
import re
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
MATRIX = HERE.parent / "TARGET-SUPPORT-MATRIX-01" / "matrix.json"
WASM_READER = HERE.parent / "JS-HOST-DESCRIPTOR-01" / "run.py"
TOOLS = ("gcc", "clang", "wasm_ld", "node", "objdump", "llvm_objdump")
EXPORTS = ["reset", "put", "take", "__stack_pointer"]


def digest(path):
    """Hash an input or output as read from disk."""
    return sha256(path.read_bytes()).hexdigest()


def run(*command, inputs=None):
    """Capture one command, allowing no silent failure or hanging handoff."""
    process = subprocess.run(command, text=True, input=inputs, capture_output=True, timeout=30)
    assert process.returncode == 0, (list(map(str, command)), process.returncode, process.stderr, process.stdout)
    return process.stdout


def histories():
    """Build input and expected results from an independent capacity-one queue."""
    cases = {}
    for label, commands in PROTOCOL["histories"].items():
        queued = None
        stored = 0
        observed = []
        for op, *args in commands:
            if op == "snap":
                observed.append([op, 0 if queued is None else queued[0], stored])
                continue
            token = args[0]
            if op == "put":
                value, publish = args[1:]
                if token not in range(1, 65536) or value not in range(65536):
                    outcome = "invalid"
                elif queued is not None:
                    outcome = "busy"
                else:
                    stored = value
                    queued = (token, value) if publish else None
                    outcome = "published" if publish else "staged"
                observed.append([op, outcome])
            elif op == "take":
                if token not in range(1, 65536):
                    observed.append([op, "invalid"])
                elif queued is None:
                    observed.append([op, "empty"])
                elif queued[0] != token:
                    observed.append([op, "wrong-token"])
                else:
                    observed.append([op, "delivered", queued[1]])
                    queued = None
            else:
                raise ValueError(op)
        cases[label] = {"commands": commands, "observed": observed}
    config = PROTOCOL["concurrent"]
    for index in range(config["trials_per_cell"]):
        token = config["token_start"] + index
        value = config["payload_start"] + index * config["payload_step"]
        cases[f"concurrent_{index:02}"] = {
            "commands": [["race", token, value, config["poll_limit"]], ["snap"]],
            "observed": [["race", "published", "delivered", value], ["snap", 0, value]],
        }
    return cases


def compare_effects(output, cases):
    """Decode the ABI status words and compare each trace with the reference."""
    names = {0: "empty", 1: "wrong-token", 2: "invalid", 3: "busy", 4: "retry", 5: "staged"}
    lines = iter(output.splitlines())
    obtained = {}
    for label, case in cases.items():
        assert next(lines) == "reset"
        trace = []
        raw = []
        for command in case["commands"]:
            op, *fields = next(lines).split()
            assert op == command[0]
            words = list(map(int, fields))
            raw.append([op, *words])
            if op == "snap":
                assert len(words) == 2
                observed = [op, *words]
            elif op == "race":
                producer, consumed = words
                assert producer == 65536 and 65536 <= consumed <= 131071, (label, words)
                observed = [op, "published", "delivered", consumed - 65536]
            else:
                value, = words
                if op == "put" and value == 65536:
                    observed = [op, "published"]
                elif op == "take" and 65536 <= value <= 131071:
                    observed = [op, "delivered", value - 65536]
                else:
                    observed = [op, names[value]]
            trace.append(observed)
        assert trace == case["observed"], (label, trace, case["observed"])
        obtained[label] = raw
    assert next(lines, None) is None
    return obtained


def function_body(disassembly, name):
    """Separate one linked function from adjacent definitions."""
    start = re.search(rf"^[0-9a-f]+ <{name}>:$", disassembly, re.MULTILINE)
    assert start, name
    tail = disassembly[start.end():]
    following = re.search(r"^[0-9a-f]+ <[^>]+>:$", tail, re.MULTILINE)
    return tail if following is None else tail[:following.start()]


def inspect_wasm(path, disassembler):
    """Check the actual import, shared limits, exports and linked U32 instructions."""
    spec = importlib.util.spec_from_file_location("wasm_fields", WASM_READER)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    read = module.WasmFields
    reader = read(path.read_bytes())
    assert reader.take(8) == b"\x00asm\x01\x00\x00\x00"
    sections = {}
    while reader.offset < len(reader.data):
        (kind,) = reader.take(1)
        payload = reader.take(reader.integer())
        if kind:
            assert kind not in sections
            sections[kind] = read(payload)
    assert {1, 2, 3, 6, 7, 10} <= sections.keys() and 5 not in sections and 8 not in sections
    imports = sections[2]
    assert imports.integer() == 1 and (imports.name(), imports.name()) == ("env", "memory")
    assert imports.take(1) == b"\x02"
    flags, minimum, maximum = [imports.integer() for _ in range(3)]
    assert flags == 3 and minimum == maximum == PROTOCOL["shared_memory"]["wasm_pages"]
    assert imports.offset == len(imports.data)
    exports = sections[7]
    actual_exports = {}
    for _ in range(exports.integer()):
        name = exports.name()
        (kind,) = exports.take(1)
        assert name not in actual_exports
        exports.integer()
        actual_exports[name] = kind
    assert actual_exports == {name: 3 if name == "__stack_pointer" else 0 for name in EXPORTS}
    disassembly = run(disassembler, "-d", path)
    instructions = {}
    for name in ("put", "take"):
        body = function_body(disassembly, name)
        instructions[name] = [list(fields) for fields in re.findall(
            r"(i32\.atomic\.[a-z.]+)\s+(\d+)", body)]
    assert instructions == {
        "put": [["i32.atomic.load", "0"], ["i32.atomic.store", "4"], ["i32.atomic.store", "0"]],
        "take": [["i32.atomic.load", "0"], ["i32.atomic.rmw.cmpxchg", "0"],
                 ["i32.atomic.load", "4"], ["i32.atomic.store", "0"]],
    }
    return {"import": ["env", "memory"], "shared": True, "pages": [minimum, maximum],
            "exports": actual_exports, "linked_u32_instructions_and_offsets": instructions}


def inspect_ir(source):
    """Extract the ordered atomic operations from the exact linked IR input."""
    orders = {}
    for name in ("put", "take"):
        # Function definitions contain no newlines in the header. Select by a bounded prefix.
        match = re.search(rf"^define [^\n]*@{name}\([^\n]*\{{\n(.*?)^\}}", source, re.MULTILINE | re.DOTALL)
        assert match, name
        orders[name] = [line.strip() for line in match[1].splitlines()
                        if "load atomic" in line or "store atomic" in line or "cmpxchg" in line]
    endings = {name: [line.rsplit(", align 4", 1)[0].split()[-1] for line in lines]
               for name, lines in orders.items()}
    assert endings == {"put": ["acquire", "monotonic", "release"],
                       "take": ["acquire", "acquire", "monotonic", "release"]}
    assert " acq_rel acquire," in orders["take"][1] and "cmpxchg weak" not in orders["take"][1]
    return orders


def main():
    """Build both native and Wasm profiles and freeze their exact observations."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in (*TOOLS, "scratch"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    assert platform.machine() == "x86_64" and platform.system() == "Linux"
    versions = {}
    for name in TOOLS:
        path = getattr(args, name).absolute()
        setattr(args, name, path)
        versions[name] = {"version": run(path, "--version").splitlines()[0], "sha256": digest(path)}
    versions["v8"] = run(args.node, "-p", "process.versions.v8").strip()
    cases = histories()
    commands = "".join("reset\n" + "\n".join(" ".join(map(str, step)) for step in case["commands"]) + "\n"
                       for case in cases.values())
    records = {}
    with TemporaryDirectory(prefix="slot-atomic-", dir=args.scratch) as temp:
        path = Path(temp)
        flags = ("-std=c11", "-Wall", "-Wextra", "-Werror")
        wasm_flags = ("--target=wasm32-unknown-unknown", "-matomics", "-mbulk-memory", "-ffreestanding")
        size = PROTOCOL["shared_memory"]["wasm_pages"] * 65536
        for opt in PROTOCOL["optimizations"]:
            native = path / f"native-{opt}"
            run(args.gcc, f"-{opt}", *flags, "-D_POSIX_C_SOURCE=200809L", "-pthread",
                HERE / "slot.c", HERE / "native.c", "-o", native)
            header = native.read_bytes()[:64]
            assert header[:6] == b"\x7fELF\x02\x01" and int.from_bytes(header[18:20], "little") == 62
            native_disassembly = run(args.objdump, "-d", "-M", "intel", native)
            cas = re.findall(r"lock cmpxchg DWORD PTR[^\n]+", function_body(native_disassembly, "take"))
            assert len(cas) == 1 and "__atomic_" not in native_disassembly
            actual = compare_effects(run(native, inputs=commands), cases)
            records[f"native-{opt}"] = {"sha256": digest(native), "bytes": native.stat().st_size,
                                       "target": "ELF64 x86-64", "inline_cas": cas, "ordered_results": actual}
            ir = path / f"wasm-{opt}.ll"
            obj = path / f"wasm-{opt}.o"
            wasm = path / f"wasm-{opt}.wasm"
            run(args.clang, *wasm_flags, *flags, f"-{opt}", "-S", "-emit-llvm", HERE / "slot.c", "-o", ir)
            ir_input = ir.read_text()
            ir_orders = inspect_ir(ir_input)
            run(args.clang, *wasm_flags, "-c", ir, "-o", obj)
            run(args.wasm_ld, "--no-entry", "--import-memory", "--shared-memory", f"--initial-memory={size}",
                f"--max-memory={size}", *(f"--export={item}" for item in EXPORTS), obj, "-o", wasm)
            profile = inspect_wasm(wasm, args.llvm_objdump)
            refused = run(args.node, HERE / "host.mjs", wasm, "unshared").strip()
            assert refused == "unshared LinkError"
            measured = compare_effects(run(args.node, HERE / "host.mjs", wasm, inputs=commands), cases)
            assert measured == actual
            records[f"wasm-{opt}"] = {"sha256": digest(wasm), "bytes": wasm.stat().st_size, "target": profile,
                                     "ir_atomic_operations": ir_orders, "unshared_control": refused,
                                     "ordered_results": measured}
        assert all(item["ordered_results"] == actual for item in records.values())
    inputs = [HERE / name for name in ("protocol.json", "slot.h", "slot.c", "native.c", "host.mjs", "run.py")]
    print(json.dumps({"study": PROTOCOL["id"], "baseline": PROTOCOL["baseline"],
                      "inputs_sha256": {str(path.relative_to(HERE.parents[3])): digest(path)
                                        for path in (*inputs, MATRIX, WASM_READER)},
                      "host": {"machine": platform.machine(), "os": platform.system(),
                               "kernel": platform.release(), "python": platform.python_version()},
                      "tools": versions, "reference": cases, "runs": records}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
