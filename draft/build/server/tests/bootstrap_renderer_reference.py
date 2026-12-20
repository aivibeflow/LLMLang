"""Independent byte-output reference for the archived scalar renderer."""

import argparse
import json
import os
from pathlib import Path
import re
import struct
import subprocess
import tempfile

RENDERER = "bcf4453a3eca6a08e1cc5c336988377bc51d65a74c604afac9c72e1bb15a6ae3"
CONTROL = frozenset(b"bwerxsW")
EXPRESSIONS = frozenset(b"pctiqmn<=aAujkldCGR+-*")


def render(frame, helper, arity):
    """Render complete records with representable indices and allocation lengths."""
    reads = frame[2] == ord("R")
    if reads:
        header = "pub fn scalar(p0: &[u8], p1: i32) -> Option<i32> {"
    else:
        name = "fn helper" if helper else "pub fn scalar"
        parameters = ", ".join(f"p{i}: i32" for i in range(min(frame[3], 2)))
        header = f"{name}({parameters}) -> Option<i32> {{"
    lines = [header]
    in_block = False

    def variable(index):
        return f"v{index:02x}"

    for index, start in enumerate(range(4, len(frame), 5)):
        record = frame[start:start + 5]
        code = record[0]
        if code not in CONTROL and code not in EXPRESSIONS:
            return b""
        opcode = chr(code)
        first, second, third = record[1:4]
        left, right, extra = map(variable, (first, second, third))
        indent = " " * (8 if in_block else 4)
        if opcode in "bw":
            lines.append(f"    if {left} {{" if opcode == "b" else "    loop {")
            in_block = True
            continue
        if opcode in "re":
            if opcode == "r":
                lines.append(f"        return Some({left});")
            lines.append("    }")
            in_block = False
            continue
        if opcode == "x":
            lines.append(f"        if {left} {{ break; }}")
            continue
        if opcode in "sW":
            destination = (
                f"*{left}.get_mut(usize::try_from({right}).ok()?)?"
                if opcode == "W" else left
            )
            lines.append(f"{indent}{destination} = {extra if opcode == 'W' else right};")
            continue

        mutable = "mut " if opcode in "mnaA" else ""
        if opcode in "aA":
            annotation = ""
        elif opcode == "p" and reads and first == 0:
            annotation = ": &[u8]"
        elif opcode in "tqn<=":
            annotation = ": bool"
        elif opcode in "ujR":
            annotation = ": u8"
        else:
            annotation = ": i32"
        if opcode == "p":
            expression = f"p{chr(48 + first)}"
        elif opcode == "c":
            expression = f"0x{bytes(record[1:]).hex()}_u32 as i32"
        elif opcode == "t":
            expression = str(bool(first)).lower()
        elif opcode in "iqmn":
            expression = left
        elif opcode in "<=":
            operator = "<" if opcode == "<" else "=="
            expression = f"{left} {operator} {right}"
        elif opcode in "aA":
            length = first + 1 if opcode == "a" else int.from_bytes(record[1:3], "big")
            expression = f"[0_u8; 0x{length:03x}]"
        elif opcode == "u":
            expression = f"0x{first:02x}_u8"
        elif opcode == "j":
            expression = f"u8::try_from({left}).ok()?"
        elif opcode == "k":
            expression = f"i32::from({left})"
        elif opcode == "l":
            expression = f"{left}.len() as i32"
        elif opcode == "d":
            expression = (
                "{\n"
                f"{indent}    if {right} < 0 || {extra} < 0 {{ return None; }}\n"
                f"{indent}    let next = {right}.checked_add({extra})?;\n"
                f"{indent}    if next > {left}.len() as i32 {{ return None; }}\n"
                f"{indent}    next\n{indent}}}"
            )
        elif opcode == "C":
            arguments = right if arity >= 1 else ""
            if arity == 2:
                arguments += f", {extra}"
            expression = f"helper({arguments})?"
        elif opcode == "G":
            expression = (
                f"usize::try_from({right}).ok().and_then(|index| "
                f"{left}.get(index)).map_or({extra}, |byte| i32::from(*byte))"
            )
        elif opcode == "R":
            expression = f"*{left}.get(usize::try_from({right}).ok()?)?"
        else:
            operator = {"+": "add", "-": "sub", "*": "mul"}[opcode]
            expression = f"{left}.checked_{operator}({right})?"
        lines.append(f"{indent}let {mutable}{variable(index)}{annotation} = {expression};")
    lines.extend((f"    Some({variable(index)})", "}"))
    return ("\n".join(lines) + "\n").encode("ascii")


def cases():
    """Supply byte-observation cases independently of the archived implementation."""
    result = []

    def add(name, records, *, reads=False, helper=False, header_arity=2, arity=0):
        frame = bytes((ord("L"), ord("S"), ord("R" if reads else "C"), header_arity))
        frame += b"".join(bytes(record) for record in records)
        result.append(dict(
            name=name, frame=list(frame), helper=helper, arity=arity,
            expected=list(render(frame, helper, arity)),
        ))

    literal = (ord("c"), 0x01, 0x89, 0xAB, 0xFF)
    block = (ord("b"), 0x12, 0, 0, 0)
    for opcode in range(256):
        record = (opcode, 0, 0x05, 0xAB, 0xFE)
        for enclosed in (False, True):
            records = [literal, block, record] if enclosed else [literal, record]
            add(f"opcode-{opcode:02x}-block-{int(enclosed)}", records)

    for reads in (False, True):
        for helper in (False, True):
            for header_arity in (0, 1, 2, 255):
                for arity in (0, 1, 2, 255):
                    add(f"header-{reads}-{helper}-{header_arity}-{arity}",
                        [literal, (ord("p"), 0, 0, 0, 0), (ord("C"), 0, 0x28, 0xA3, 0)],
                        reads=reads, helper=helper, header_arity=header_arity, arity=arity)
    for opcode, values in (("a", (0, 255)), ("A", (1, 255, 256, 1285)), ("t", (0, 1, 255)),
                           ("p", (0, 1)), ("u", (0, 255))):
        for value in values:
            first, second = divmod(value, 256) if opcode == "A" else (value, 0)
            add(f"operand-{opcode}-{value}", [literal, (ord(opcode), first, second, 0, 0)])
    controls = [(ord(opcode), 0, 0xEF, 0xFF, 0) for opcode in "bsexwrW"]
    add("control-transitions", [literal, *controls, literal])
    for length in (1, 16, 17, 255, 256):
        add(f"index-limit-{length}", [literal] * length)
    return result


DRIVER = """
fn main() {
    use std::io::{Read, Write};
    let mut data = Vec::new();
    std::io::stdin().read_to_end(&mut data).unwrap();
    let mut output = std::io::BufWriter::new(std::io::stdout().lock());
    let mut cases = data.as_slice();
    while !cases.is_empty() {
        let size = u32::from_le_bytes(cases[..4].try_into().unwrap()) as usize;
        let result = llmlang_source_RENDERER(&cases[6..6 + size], cases[4] != 0, cases[5]);
        output.write_all(&(result.len() as u32).to_le_bytes()).unwrap();
        output.write_all(&result).unwrap();
        cases = &cases[6 + size..];
    }
    output.flush().unwrap();
}
"""


def check_native(source, corpus):
    """Run the reference corpus against a provided archived native translation unit."""
    source, replaced = re.subn(r"^fn\s+main\s*\(", "fn archived_main(", source.read_text(), flags=re.MULTILINE)
    assert replaced == 1, "expected the emitted archive entry"
    inputs = b"".join(
        struct.pack("<IBB", len(case["frame"]), case["helper"], case["arity"]) + bytes(case["frame"])
        for case in corpus
    )
    with tempfile.TemporaryDirectory(prefix="llmlang-renderer-reference-") as directory:
        source_path = Path(directory) / "renderer.rs"
        source_path.write_text(source + "\n" + DRIVER.replace("RENDERER", RENDERER))
        program = Path(directory) / "renderer"
        for level in (0, 3):
            subprocess.run(
                [os.environ.get("RUSTC", "rustc"), "--edition=2021", "-C", f"opt-level={level}",
                 "-C", "overflow-checks=yes", "-Awarnings", str(source_path), "-o", str(program)],
                timeout=60, check=True,
            )
            completed = subprocess.run([program], input=inputs, capture_output=True, timeout=15, check=True)
            cursor = 0
            for case in corpus:
                assert cursor + 4 <= len(completed.stdout), (level, case["name"])
                size, = struct.unpack_from("<I", completed.stdout, cursor)
                cursor += 4
                actual = completed.stdout[cursor:cursor + size]
                assert len(actual) == size and actual == bytes(case["expected"]), (
                    level, case["name"], actual, bytes(case["expected"]),
                )
                cursor += size
            assert cursor == len(completed.stdout) and not completed.stderr
            print(f"O{level}: {len(corpus)} archived renderer byte observations matched")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    output = parser.add_mutually_exclusive_group(required=True)
    output.add_argument("--json", action="store_true", help="write the reference corpus as JSON")
    output.add_argument("--native-source", type=Path, help="compare an archived native Rust translation unit")
    args = parser.parse_args()
    reference = cases()
    if args.json:
        print(json.dumps(reference, separators=(",", ":")))
    else:
        check_native(args.native_source, reference)


if __name__ == "__main__":
    main()
