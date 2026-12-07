"""Generate and independently prove direct binary64-to-binary16 narrowing."""

import ctypes
from ctypes.util import find_library
from fractions import Fraction
from pathlib import Path
import random
import struct
import subprocess
from tempfile import TemporaryDirectory


SOURCE = Path(__file__).resolve().parents[3] / "src/server/upgrade/f16_from_f64.llm"
SIGN64 = 1 << 63
INF64 = 0x7FF0000000000000
INF16 = 0x7C00
NAN16 = 0x7E00


def binary64_encoding(number):
    converted = float(number)
    assert Fraction.from_float(converted) == number
    return int.from_bytes(struct.pack(">d", converted), "big")


def word(value, width):
    return f"#x{value:0{width // 4}x}"


def literal(value, width):
    return f"0x{value:0{width // 4}x}u{width}"


def ite(condition, yes, no):
    return f"(ite {condition} {yes} {no})"


def combine(operator, terms):
    if len(terms) == 1:
        return terms[0]
    return f"({operator} {terms[0]} {combine(operator, terms[1:])})"


def prototype(mutation=None):
    """Emit the LLMLang body and the word-level projection of each binding."""
    body = ["{"]
    smt = []

    def binding(name, width, llmlang, expression):
        body.append(f"    let {name} = {llmlang};")
        smt.append(f"(define-fun {name} () (_ BitVec {width}) {expression})")

    def choose_bits(name, domain, width, assignments):
        lines = []
        terms = []
        for mask, desired, target in assignments:
            check = f"{domain} & {literal(mask, width)} == {literal(desired, width)}"
            test = f"(= (bvand {domain} {word(mask, width)}) {word(desired, width)})"
            lines.append(f"(if {check} {{ {literal(target, 16)} }} else {{ 0u16 }})")
            terms.append(ite(test, word(target, 16), word(0, 16)))
        binding(name, 16, "\n        | ".join(lines), combine("bvor", terms))

    binding("source", 64, "bitcast::<F64, U64>(value)", "source_bits")
    binding("absolute", 64, "source & 0x7fff_ffff_ffff_ffffu64",
            "(bvand source #x7fffffffffffffff)")
    binding("sign", 16, "if source == absolute { 0u16 } else { 0x8000u16 }",
            "(ite (= source absolute) #x0000 #x8000)")
    binding("fraction", 64, "absolute & 0x000f_ffff_ffff_ffffu64",
            "(bvand absolute #x000fffffffffffff)")
    binding("significand", 64, "fraction | 0x0010_0000_0000_0000u64",
            "(bvor fraction #x0010000000000000)")

    # Move the subnormal's significant bits into the same rounding window
    # as a normal fraction. Fold all discarded bits into the sticky bit.
    first_nonzero_bin = binary64_encoding(Fraction(1, 1 << 25))
    shifts = [f"if absolute < {literal(first_nonzero_bin, 64)} {{ 0u64 }}"]
    bins = []
    for gap in range(11, 0, -1):
        next_bin = binary64_encoding(Fraction(1, 1 << (14 + gap - 1)))
        mask = (1 << gap) - 1
        shifted = f"(significand >> {gap}) | "
        shifted += f"(if significand & {literal(mask, 64)} != 0u64 {{ 1u64 }} else {{ 0u64 }})"
        shifts.append(f"else if absolute < {literal(next_bin, 64)} {{ {shifted} }}")
        sticky = ite(f"(= (bvand significand {word(mask, 64)}) {word(0, 64)})",
                     word(0, 64), word(1, 64))
        bins.append((f"(bvult absolute {word(next_bin, 64)})",
                     f"(bvor (bvlshr significand {word(gap, 64)}) {sticky})"))
    scaled = "fraction"
    for test, value in reversed(bins):
        scaled = ite(test, value, scaled)
    scaled = ite(f"(bvult absolute {word(first_nonzero_bin, 64)})", word(0, 64), scaled)
    binding("scaled", 64, "\n    ".join([*shifts, "else { fraction }"]), scaled)

    choose_bits("fraction16", "scaled", 64, [(1 << (42 + i), 1 << (42 + i), 1 << i) for i in range(10)])
    choose_bits("exponent_low", "absolute", 64, [(1 << (52 + i), 1 << (52 + i), 1 << (10 + i))
                                            for i in range(4)])
    min_normal = binary64_encoding(Fraction(1, 1 << 14))
    binding("exponent", 16, f"if absolute < {literal(min_normal, 64)} {{ 0u16 }} "
            "else if absolute >= 0x4000000000000000u64 { exponent_low | 0x4000u16 } "
            "else { exponent_low }",
            f"(ite (bvult absolute {word(min_normal, 64)}) #x0000 "
            "(ite (bvuge absolute #x4000000000000000) (bvor exponent_low #x4000) exponent_low))")
    binding("packed", 16, "exponent | fraction16", "(bvor exponent fraction16)")
    binding("remainder", 64, "scaled & 0x000003ffffffffffu64",
            "(bvand scaled #x000003ffffffffff)")

    # Ripple the carry into the exponent as needed using word operations
    # already supported by floating-point contract projection.
    choose_bits("carry", "packed", 16, [((1 << i) - 1, (1 << i) - 1, 1 << i) for i in range(15)])
    tie = " || (remainder == 0x0000020000000000u64 && packed & 1u16 != 0u16)"
    smt_tie = " (and (= remainder #x0000020000000000) (distinct (bvand packed #x0001) #x0000))"
    if mutation == "tie-down":
        tie = smt_tie = ""
    binding("nearest", 16, "if remainder > 0x0000020000000000u64"
            + tie + " { packed ^ carry } else { packed }",
            f"(ite (or (bvugt remainder #x0000020000000000){smt_tie}) (bvxor packed carry) packed)")
    cutoff = binary64_encoding(Fraction(65520))
    overflow = INF16 - 1 if mutation == "overflow-clamp" else INF16
    binding("rounded", 16, "if absolute > 0x7ff0000000000000u64 { 0x7e00u16 } "
            f"else if absolute >= {literal(cutoff, 64)} {{ sign | {literal(overflow, 16)} }} "
            "else { sign | nearest }",
            f"(ite (bvugt absolute #x7ff0000000000000) #x7e00 "
            f"(ite (bvuge absolute {word(cutoff, 64)}) (bvor sign {word(overflow, 16)}) "
            "(bvor sign nearest)))")
    body.append("    bitcast::<U16, F16>(rounded)")
    body.append("}")
    source = "\n".join(body) + "\n"

    oracle = """
(define-fun input () (_ FloatingPoint 11 53) ((_ to_fp 11 53) source_bits))
(define-fun expected () (_ FloatingPoint 5 11) ((_ to_fp 5 11) RNE input))
(define-fun result () (_ FloatingPoint 5 11) ((_ to_fp 5 11) rounded))
(assert (ite (fp.isNaN input) (distinct rounded #x7e00) (distinct result expected)))
(check-sat)
"""
    query = "\n".join(["(set-logic QF_BVFP)", "(declare-const source_bits (_ BitVec 64))",
                       *smt, oracle])
    return source, query


def prove(query):
    library = find_library("z3")
    assert library, "libz3 is required"
    z3 = ctypes.CDLL(library)
    z3.Z3_mk_config.restype = ctypes.c_void_p
    z3.Z3_mk_context.argtypes = [ctypes.c_void_p]
    z3.Z3_mk_context.restype = ctypes.c_void_p
    z3.Z3_del_config.argtypes = [ctypes.c_void_p]
    z3.Z3_del_context.argtypes = [ctypes.c_void_p]
    z3.Z3_eval_smtlib2_string.argtypes = [ctypes.c_void_p, ctypes.c_char_p]
    z3.Z3_eval_smtlib2_string.restype = ctypes.c_char_p
    config = z3.Z3_mk_config()
    context = z3.Z3_mk_context(config)
    z3.Z3_del_config(config)
    try:
        timed_query = "(set-option :timeout 45000)\n" + query
        return z3.Z3_eval_smtlib2_string(context, timed_query.encode()).decode().strip()
    finally:
        z3.Z3_del_context(context)


def native_cases():
    finite = [struct.unpack(">e", encoding.to_bytes(2, "big"))[0] for encoding in range(INF16)]
    finite.append(65536.0)
    cases = {0, 1, INF64, INF64 + 1, SIGN64 - 1}
    for lo, hi in zip(finite, finite[1:]):
        midpoint = binary64_encoding(Fraction.from_float((lo + hi) / 2))
        cases.update((midpoint - 1, midpoint, midpoint + 1))
    cases.update(value | SIGN64 for value in tuple(cases))
    generator = random.Random(20261207)
    cases.update(generator.getrandbits(64) for _ in range(2500))
    return sorted(cases)


def python_oracle(bits):
    absolute = bits & (SIGN64 - 1)
    if absolute > INF64:
        return NAN16
    value = struct.unpack(">d", bits.to_bytes(8, "big"))[0]
    try:
        return int.from_bytes(struct.pack(">e", value), "big")
    except OverflowError:
        return INF16 | (0x8000 if bits & SIGN64 else 0)


def run_native(body):
    rust_body = body.replace("bitcast::<F64, U64>(value)", "value.to_bits()")
    rust_body = rust_body.replace("bitcast::<U16, F16>(rounded)", "rounded")
    driver = r"""
use std::io::{BufRead, Write};

fn narrow(value: f64) -> u16 BODY

fn main() {
    let mut output = std::io::BufWriter::new(std::io::stdout().lock());
    for line in std::io::stdin().lock().lines() {
        let bits = u64::from_str_radix(&line.unwrap(), 16).unwrap();
        writeln!(output, "{:04x}", narrow(f64::from_bits(bits))).unwrap();
    }
}
""".replace("BODY", rust_body)
    inputs = native_cases()
    with TemporaryDirectory(prefix="llmlang-f16-narrow-") as directory:
        root = Path(directory)
        probe = root / "probe.rs"
        executable = root / "probe"
        probe.write_text(driver, encoding="utf-8")
        subprocess.run(["rustc", "--edition=2021", str(probe), "-o", str(executable)],
                       check=True, timeout=30)
        run = subprocess.run([executable], input="".join(f"{bits:x}\n" for bits in inputs),
                             capture_output=True, text=True, check=True, timeout=30)
    actual = [int(line, 16) for line in run.stdout.splitlines()]
    assert len(actual) == len(inputs)
    for bits, output in zip(inputs, actual, strict=True):
        expected = python_oracle(bits)
        assert output == expected, (hex(bits), hex(output), hex(expected))
    midpoint = binary64_encoding(Fraction(2049, 2048))
    # A previous F32 rounding discards the low F64 bit and lands on the F16 tie.
    as_f32 = struct.unpack(">f", struct.pack(">f", struct.unpack(">d", (midpoint + 1).to_bytes(8, "big"))[0]))[0]
    assert python_oracle(midpoint + 1) == 0x3c01
    assert python_oracle(binary64_encoding(Fraction.from_float(as_f32))) == 0x3c00
    print(f"native midpoint and boundary cases: {len(inputs)}")


def main():
    reference, _ = prototype()
    assert SOURCE.read_text(encoding="utf-8") == reference, "stale generated LLMLang body"
    for mutation, outcome in ((None, "unsat"), ("tie-down", "sat"), ("overflow-clamp", "sat")):
        _, query = prototype(mutation)
        actual = prove(query)
        assert actual == outcome, (mutation, actual, outcome)
        print(f"{mutation or 'direct narrowing'}: {outcome}")
    run_native(reference)


if __name__ == "__main__":
    main()
