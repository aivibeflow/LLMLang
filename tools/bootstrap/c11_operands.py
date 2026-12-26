"""Differential inputs for the maintained parser's exclusive output parameter."""
import ctypes as c

from check_c11_leaves import Span, WORD

DRIVER = b"""
fn main() {
    use std::io::{Read, Write};
    let mut stream = Vec::new();
    std::io::stdin().read_to_end(&mut stream).unwrap();
    let mut frames = stream.as_slice();
    let mut out = Vec::new();
    while !frames.is_empty() {
        let width = frames[0] as usize;
        frames = &frames[1..];
        let mut take = || {
            let n = u16::from_le_bytes(frames[..2].try_into().unwrap()) as usize;
            let (field, rest) = frames[2..].split_at(n);
            frames = rest;
            field
        };
        let mut bytes = vec![99; width];
        let accepted = owned_call_operands(take(), take(), take(), &mut bytes).unwrap();
        out.push(accepted as u8);
        out.extend(bytes);
    }
    std::io::stdout().write_all(&out).unwrap();
}
"""


def cases(ids, contract):
    key = ids["operator"].encode()
    pin = contract.encode()
    # Mirror compiler_parser_oracle.rs, then probe every truncation and
    # each byte position of a complete input. Rejection can leave writes.
    for x, left in enumerate(("left", "right")):
        for y, right in enumerate(("left", "right")):
            for op in "+-/*":
                text = (b'{let delta=call("' + key + b'","' + pin +
                        f'",{left},{right});return delta{op}1_i32;}}'.encode())
                expected = bytes([op != "/", x, y, 0 if op == "/" else ord(op)])
                yield text, key, pin, 3, expected
                yield text, pin, key, 3, None
                yield text + b"!", key, pin, 3, bytes([0]) + expected[1:]
                for width in (0, 1, 2, 4, 8):
                    yield text, key, pin, width, bytes([0]) + b"c" * width
    for n in range(len(text) + 1):
        yield text[:n], key, pin, 3, None
        for byte in (0, 9, 32, 34, 44, 128, 255):
            yield text[:n] + bytes([byte]) + text[n + 1:], key, pin, 3, None
    for n in (0, 1, 63, 65):
        yield text, key[:n].ljust(n, b"x"), pin, 3, None
        yield text, key, pin[:n].ljust(n, b"x"), 3, None


def encode(sample):
    text, key, contract, width, _ = sample
    return bytes([width]) + b"".join(len(s).to_bytes(2, "little") + s for s in (text, key, contract))


class Writable(c.Structure):
    _fields_ = [("data", c.c_void_p), ("length", WORD)]


def exercise(lib, ids, samples):
    parse = getattr(lib, "ll_" + ids["call_operands"])
    parse.argtypes = [Span, Span, Span, Writable, c.POINTER(c.c_bool)]
    parse.restype = c.c_bool
    result = c.c_bool(True)
    shared = [Span.of(s) for s in samples[0][:3]]
    buf = c.create_string_buffer(b"ccccc")
    addr = c.addressof(buf)
    for bad in (Writable(None, 3), Writable(addr, 1 << 63)):
        assert not parse(*shared, bad, c.byref(result)) and result.value
    dst = Writable(addr + 1, 3)
    assert not parse(*shared, dst, None)
    alias = (c.c_bool * 3)(True, True, True)
    assert not parse(*shared, Writable(c.addressof(alias), 3), alias) and all(alias)
    for i in range(len(shared)):
        for offset in (0, 1, 3):
            args = shared.copy()
            args[i] = Span(c.cast(addr + offset, c.c_char_p), 2)
            assert not parse(*args, dst, c.byref(result)) and result.value
    assert buf.raw == b"ccccc\0"

    actual = bytearray()
    for text, key, pin, width, oracle in samples:
        data = (c.c_uint8 * (width + 2))(*([99] * (width + 2)))
        dst = Writable(c.addressof(data) + 1 if width else None, width)
        assert parse(Span.of(text), Span.of(key), Span.of(pin), dst, c.byref(result))
        assert data[0] == data[-1] == 99
        row = bytes([result.value, *data[1:-1]])
        if oracle is not None:
            assert row == oracle, (text, row, oracle)
        actual.extend(row)
    return actual
