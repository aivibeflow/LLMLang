"""Execute public Rust exports against bit and mathematical integer expectations."""
import os
import subprocess


def run(build, root, source):
    path = root/"oracle.rs"
    aliases = [f"use llmlang_native::{symbol} as {name.split('.')[1]};"
               for name, symbol in build["exports"].items()
               if name.startswith(("libm.sat_", "libm.neg_", "libm.convert_"))]
    path.write_text("\n".join(aliases) + "\n" + source)
    subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021", "--extern",
                    "llmlang_native="+build["artifact"], "-o", root/"oracle", path], check=True)
    subprocess.run([root/"oracle"], check=True, timeout=30)


def saturation(build, root):
    run(build, root, r"""
use core::mem::transmute;
fn main() {
    for x in 0..=255u8 {
        for y in 0..=255u8 {
            let a: [u8;16] = core::array::from_fn(|i| x.wrapping_add(i as u8));
            let b: [u8;16] = core::array::from_fn(|i| y.wrapping_sub(i as u8));
            let actual: [u8;16] = unsafe { transmute(sat_u8x16(transmute(a),transmute(b))) };
            assert_eq!(actual, core::array::from_fn(|i| (a[i] as u16+b[i] as u16).min(255) as u8));
        }
    }
    for x in i16::MIN..=i16::MAX {
        let a: [i16;8] = core::array::from_fn(|i| x.wrapping_add(i as i16));
        let b = [i16::MIN,-32767,-2,-1,0,1,2,i16::MAX];
        let actual: [i16;8] = unsafe { transmute(sat_i16x8(transmute(a),transmute(b))) };
        assert_eq!(actual, core::array::from_fn(|i| (a[i] as i32+b[i] as i32).clamp(-32768,32767) as i16));
    }
}
""")


def floats(build, root):
    # Decode valid extended values as signed powers of two in arbitrary
    # precision. Shift the unsigned magnitude first for truncation to zero.
    cases = [(0,0),(0,1),(0,2**63-1),(32767,2**63),(32767,2**63+1),(32767,3*2**62+5)]
    cases += [(16383+e,m) for bits in (8,16,32,64)
              for e in (-2,-1,0,bits-2,bits-1,bits)
              for m in (2**63,2**63+1,7*2**61,2**64-1)]
    lines = []
    calls = 0
    for exp, mantissa in sorted(set(cases)):
        for sign in (0,1):
            shift = max(exp,1)-16383-63
            value = (mantissa << shift if shift >= 0 else mantissa >> -shift) * (-1)**sign
            if exp == 32767:
                value = None
            raw = list(mantissa.to_bytes(8,"little")+(exp+32768*sign).to_bytes(2,"little"))
            lines.append(f"({raw}, {('None' if value is None else f'Some({value}i128)')}),")
            calls += 9
            for width in (8,16,32,64):
                if value is not None:
                    calls += int(0 <= value < 2**width) + int(-2**(width-1) <= value < 2**(width-1))
    checks = []
    for ty in ("i8","i16","i32","i64","u8","u16","u32","u64"):
        checks.append(f"""
        let expected = value.and_then(|v| {ty}::try_from(v).ok());
        assert_eq!(convert_try_to_{ty}_f80(x), expected, "{{raw:?}}");
        if let Some(n) = expected {{ assert_eq!(convert_to_{ty}_f80(x), n); }}
""")
    run(build, root, r"""
use llmlang_native::{F80,F16,F8E4M3FN,F8E5M2};
fn main() {
    for i in 0..=255u8 {
        assert_eq!(neg_f8e4m3fn(F8E4M3FN::from_bits(i)).to_bits(),i^128);
        assert_eq!(neg_f8e5m2(F8E5M2::from_bits(i)).to_bits(),i^128);
    }
    for i in 0..=65535u16 {
        assert_eq!(neg_f16(F16::from_bits(i)).to_bits(),i^32768);
    }
    for i in [0,1,0x7f800000,0x7f800001,0x7fc04321,0x7f7fffff] {
        for x in [i,i^0x80000000] {
            assert_eq!(neg_f32(f32::from_bits(x)).to_bits(),x^0x80000000);
        }
    }
    for i in [0,1,0x7ff0000000000000,0x7ff0000000000001,0x7ff8000000004321,0x7fefffffffffffff] {
        for x in [i,i^0x8000000000000000] {
            assert_eq!(neg_f64(f64::from_bits(x)).to_bits(),x^0x8000000000000000);
        }
    }
    for (mut raw, value) in [
""" + "\n".join(lines) + r"""
    ] {
        let x = unsafe { core::mem::transmute::<[u8;10], F80>(raw) };
        raw[9] ^= 128;
        assert_eq!(unsafe {core::mem::transmute::<F80,[u8;10]>(neg_f80(x))}, raw);
""" + "\n".join(checks) + "    }\n}\n")
    print("Native float comparisons", 512+65536+24+calls)
