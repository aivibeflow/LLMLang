"""Independent byte-output cases for the guarded renderer comparisons."""

import json
import struct
import sys

import bootstrap_renderer_reference as renderer
import bootstrap_scalar_own_validator_e2e as validator


def explicit_cases():
    """Exercise geometry, checked arithmetic, header, helper and arity controls."""
    cases = []
    def add(name, frame, expected, helper=False, arity=255):
        cases.append(dict(name=name, frame=list(frame), helper=helper, arity=arity, expected=list(expected)))
    for name, (frame, arity, valid) in validator.cases().items():
        if valid:
            add(name, frame, renderer.render(frame, False, arity), arity=arity)
    constant = b"LS1\x00c\0\0\0\x07"
    for length in range(9):
        add(f"length-{length}", constant[:length], b"")
    for extra in range(1, 5):
        add(f"trailing-{extra}", constant + b"\0" * extra, b"")
    add("257 records", constant[:4] + constant[4:] * 257, b"")
    add("unknown opcode", b"LSW\x02~\0\0\0\0", b"")
    for capacity in (0, 1285, 4095, 4096, 65535):
        frame = b"LSW\x02A" + capacity.to_bytes(2, "big") + b"\0\0"
        add(f"wide capacity {capacity}", frame, renderer.render(frame, False, 255) if capacity < 4096 else b"")
    at_limit = b"pub fn scalar(p0: i32, p1: i32) -> Option<i32> {\n    let v00: i32 = p\xff;\n    Some(v00)\n}\n"
    add("parameter addition exact limit", b"LSW\x02p\xcf\0\0\0", at_limit)
    add("parameter addition overflow", b"LSW\x02p\xd0\0\0\0", b"")
    for helper in (False, True):
        for arity in (0, 1, 2, 3, 255):
            for opcode in (b"c", b"C"):
                frame = b"LSW\x02" + opcode + b"\0\0\0\0"
                add(f"callee arity {arity}, helper {helper}, opcode {opcode}",
                    frame, renderer.render(frame, helper, arity), helper, arity)
    return cases


def one_record_pairs():
    """Force every opcode and repeated operand through the guarded single-record form."""
    for opcode in range(256):
        for operand in range(256):
            frame = bytes((ord("L"), ord("S"), ord("W"), 2, opcode, *([operand] * 4)))
            if opcode == ord("A") and operand * 257 >= 4096:
                expected = b""
            elif opcode == ord("p") and operand > 79:
                # The byte-valued parameter letter can exceed ASCII. The
                # renderer must still return one byte, and stops before u8
                # overflow at operand 208.
                if operand > 207:
                    expected = b""
                else:
                    expected = (
                        b"pub fn scalar(p0: i32, p1: i32) -> Option<i32> {\n"
                        b"    let v00: i32 = p" + bytes((48 + operand,))
                        + b";\n    Some(v00)\n}\n"
                    )
            else:
                expected = renderer.render(frame, False, 255)
            yield frame, False, 255, expected


def encoded_corpus():
    """Return metadata counts and the binary input/output observation fixture."""
    explicit = explicit_cases()
    reference = renderer.cases()
    output = bytearray(b"")
    for case in (*explicit, *reference):
        frame, expected = bytes(case["frame"]), bytes(case["expected"])
        output.extend(struct.pack("<HBBI", len(frame), case["helper"], case["arity"], len(expected)))
        output.extend(frame)
        output.extend(expected)
    pair_count = 0
    for frame, helper, arity, expected in one_record_pairs():
        output.extend(struct.pack("<HBBI", len(frame), helper, arity, len(expected)))
        output.extend(frame)
        output.extend(expected)
        pair_count += 1
    return (len(explicit), len(reference), pair_count), output


def main():
    if sys.argv[1:] == ["--explicit-json"]:
        print(json.dumps(explicit_cases()))
    elif sys.argv[1:] == ["--encoded-corpus"]:
        counts, output = encoded_corpus()
        print(json.dumps(counts), file=sys.stderr)
        sys.stdout.buffer.write(output)
    else:
        raise SystemExit("expected --explicit-json or --encoded-corpus")


if __name__ == "__main__":
    main()
