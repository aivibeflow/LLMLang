"""Bind checked signed arithmetic guards to the three exact T41 O3 entry layouts."""

import argparse
import gzip
from hashlib import sha256
import json
from pathlib import Path
import re
import runpy
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
TRACE = HERE.parent / "T41-NATIVE-READ-ORDER-01"
GENERATED = TRACE / "generated"
PROOF = HERE / "Guards.lean"


def digest(path):
    """Identify an exact retained artifact, rule or tool."""
    return sha256(path.read_bytes()).hexdigest()


def signature(rows, expected):
    """Check every mnemonic and operand of one contiguous normalization rule."""
    assert [(row["opcode"], row["operands"]) for row in rows] == expected, (rows, expected)


def branch(row, name, entry):
    """Identify the exact direct branch target in both disassembly and its short displacement."""
    assert row["opcode"] == name
    pc = row["offset"]
    target = int(row["operands"].split()[0], 16) - entry
    raw = bytes.fromhex(row["bytes"])
    opcodes = {"je": 0x74, "jns": 0x79, "jl": 0x7C, "jo": 0x70, "jne": 0x75}
    assert len(raw) == 2 and raw[0] == opcodes[name]
    expected = pc + 2 + int.from_bytes(raw[1:], "little", signed=True)
    assert target == expected
    return target


def layout(field, entry, instructions):
    """Match the initialization, signed guard sequence, and loop branch into the sign check."""
    rows = [item | {"offset": pc - entry} for pc, item in sorted(instructions.items())]
    by_offset = {row["offset"]: row for row in rows}
    assert rows[0]["offset"] == 0
    # First input value, accumulator, lower-threshold scratch, upper-threshold scratch.
    value, acc, scratch, upper_scratch = {
        "index": ("%r8", "%rdx", "%r9", "%r10"),
        "tag": ("%r9", "%r8", "%r10", "%r11"),
        "total": ("%r8", "%rax", "%r9", "%r10"),
    }[field]
    acc32 = {"%rdx": "%edx", "%r8": "%r8d", "%rax": "%eax"}[acc]
    signature(rows[:1], [("test", "%rsi,%rsi")])
    zero_return = branch(rows[1], "je", entry)
    signature(rows[2:4], [("movabs", "$0x7fffffffffffffff,%rcx"), ("mov", f"(%rdi),{value}")])
    lower_start = next(i for i, row in enumerate(rows) if row["offset"] == 32)
    initialization = {
        "index": [("dec", "%rsi"), ("xor", f"{acc32},{acc32}"), ("xor", "%eax,%eax"),
                  ("nopl", "0x0(%rax)")],
        "tag": [("mov", "$0x1,%edx"), ("xor", f"{acc32},{acc32}"), ("mov", "$0x1,%eax"), ("nop", "")],
        "total": [("mov", "$0x1,%edx"), ("xor", f"{acc32},{acc32}"), ("nopl", "0x0(%rax)")],
    }
    signature(rows[4:lower_start], initialization[field])
    lower = rows[lower_start:lower_start + 9]
    signature(lower[:1], [("test", f"{value},{value}")])
    signature(lower[2:6], [("mov", f"%rcx,{scratch}"), ("sub", f"{value},{scratch}"),
                           ("inc", scratch), ("cmp", f"{scratch},{acc}")])
    fail_lower = branch(lower[6], "jl", entry)
    signature(lower[7:8], [("add", f"{value},{acc}")])
    assert branch(lower[1], "jns", entry) == lower[7]["offset"]
    panic = branch(lower[8], "jo", entry)
    assert by_offset[panic]["opcode"] == "push"

    loop = rows[lower_start + 9:]
    index = "%rax" if field == "index" else "%rdx"
    signature(loop[:1], [("cmp", f"{index},%rsi")])
    done = branch(loop[1], "je", entry)
    memory = "0x8(%rdi,%rax,8)" if field == "index" else "(%rdi,%rdx,8)"
    signature(loop[2:3], [("mov", f"{memory},{value}")])
    upper = loop[3:]
    if field == "index":
        signature(upper[:1], [("inc", index)])
        upper = upper[1:]
    signature(upper[:7], [("test", f"{value},{value}"), ("setg", scratch + "b"),
                          ("mov", f"%rcx,{upper_scratch}"), ("sub", f"{value},{upper_scratch}"),
                          ("cmp", f"{upper_scratch},{acc}"), ("setg", upper_scratch + "b"),
                          ("and", f"{scratch}b,{upper_scratch}b")])
    decision = upper[7:]
    if field != "index":
        signature(decision[:1], [("inc", index)])
        decision = decision[1:]
    signature(decision[:1], [("cmp", f"$0x1,{upper_scratch}b")])
    assert branch(decision[1], "jne", entry) == lower[0]["offset"]
    fail_upper = decision[2]["offset"]
    assert fail_lower == fail_upper
    exits = decision[2:]
    if field in ("index", "tag"):
        signature(exits[:3], [("ret", ""), ("xor", "%eax,%eax"), ("ret", "")])
        assert done == zero_return == exits[1]["offset"]
    else:
        signature(exits[:2], [("xor", "%eax,%eax"), ("ret", "")])
        assert zero_return == exits[0]["offset"] and done == exits[1]["offset"]
    return {"lower_guard_offset": lower[0]["offset"], "upper_guard_offset": upper[0]["offset"],
            "checked_add_offset": lower[7]["offset"], "panic_offset": panic,
            "completed_offset": done, "overflow_offset": fail_lower, "empty_offset": zero_return}


def main():
    """Verify actual captures from both builds and replay the kernel arithmetic lemmas."""
    cli = argparse.ArgumentParser(description=__doc__)
    for name in ("lean", "objdump"):
        cli.add_argument(name, type=lambda value: Path(value).resolve(strict=True))
    args = cli.parse_args()
    observer = runpy.run_path(str(TRACE / "check.py"))
    archived = json.loads((GENERATED / "entries.json").read_bytes())
    artifacts = [GENERATED / f"ordered_sum-{seed}.elf.gz" for seed in (37, 91)]
    comparison = json.loads((TRACE / "artifact-comparison.json").read_bytes())
    with TemporaryDirectory(prefix="llmlang-ordered-guards-") as directory:
        work = Path(directory)
        outcomes = []
        for packed, expected in zip(artifacts, comparison["artifact_sha256"], strict=True):
            raw = gzip.decompress(packed.read_bytes())
            assert sha256(raw).hexdigest() == expected
            path = work / packed.stem
            path.write_bytes(raw)
            fields = {}
            for name, recorded in archived.items():
                code, entry, listing = observer["load_entry"](path, args.objdump, f"llmlang_c_{name}")
                assert entry == recorded["entry"] and sha256(code).hexdigest() == recorded["entry_sha256"]
                assert listing == {int(pc): item for pc, item in recorded["instructions"].items()}
                fields[name] = layout(name, entry, listing)
            outcomes.append(fields)
    assert outcomes[0] == outcomes[1]
    proof = subprocess.check_output([str(args.lean), "-DwarningAsError=true", str(PROOF)],
                                    text=True, timeout=45).splitlines()
    assert len(proof) == 7
    assert all(re.fullmatch(r"'OrderedSum\.\w+' depends on axioms: "
                            r"\[propext, Classical\.choice, Quot\.sound\]", row) for row in proof)
    sources = (Path(__file__), PROOF, TRACE / "check.py", TRACE / "artifact-comparison.json",
               GENERATED / "entries.json", *artifacts)
    print(json.dumps({
        "matching_guard_layouts": outcomes[0], "kernel_checks": proof,
        "subject_artifact_sha256": comparison["artifact_sha256"],
        "tool_sha256": {name: digest(getattr(args, name)) for name in ("lean", "objdump")},
        "sources_sha256": {str(path.relative_to(ROOT)): digest(path) for path in sources},
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
