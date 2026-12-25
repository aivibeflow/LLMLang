//! Functional conformance of the bounded SHA-256 implementation to
//! FIPS 180-4. Verify one arbitrary block, one schedule step, one
//! round and feed-forward. Byte lanes and padding are checked apart
//! from the 32-bit modular equations.
use super::*;
const INITIAL: [u32; 8] = [
    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
];
fn constants(xs: &[Expr], expected: &[u32]) -> Result<()> {
    require(
        xs.len() == expected.len()
            && xs
                .iter()
                .zip(expected)
                .all(|(a, b)| matches!(a,N(U32,v) if *v==u64::from(*b))),
    )
}
// Width is checked by the typed program. Applying low32 to a sum of
// at most five widened words distributes over addition.
fn word(e: &Expr) -> Result<String> {
    Ok(match e {
        R(i) => format!("w{i}"),
        Expr::Index(i, j) => format!("(words{i} {})", term(j)?),
        Expr::Not(x) => format!("(bvnot {})", word(x)?),
        Expr::Binary(op, l, r) => {
            let code = match op.as_str() {
                "^" => "bvxor",
                "|" => "bvor",
                "&" => "bvand",
                ">>" => "bvlshr",
                "<<" => "bvshl",
                _ => return Err(bad()),
            };
            let rhs = match **r {
                N(_, k) if k < 32 => format!("(_ bv{k} 32)"),
                _ => word(r)?,
            };
            format!("({code} {} {rhs})", word(l)?)
        }
        _ => return Err(bad()),
    })
}
fn widened(e: &Expr) -> Result<String> {
    match e {
        Expr::Cast(U64, x) => word(x),
        Expr::Binary(op, a, b) if op == "+" => {
            Ok(format!("(bvadd {} {})", widened(a)?, widened(b)?))
        }
        _ => Err(bad()),
    }
}
fn sum(e: &Expr) -> Result<String> {
    let Expr::Cast(U32, x) = e else {
        return Err(bad());
    };
    widened(x)
}
fn sigma(x: usize, a: u8, b: u8, c: u8, shift: bool) -> String {
    let rotate = |i| format!("((_ rotate_right {i}) w{x})");
    let last = if shift {
        format!("(bvlshr w{x} (_ bv{c} 32))")
    } else {
        rotate(c)
    };
    format!("(bvxor {} {} {last})", rotate(a), rotate(b))
}
fn unpack(q: &mut Proof, ops: &[Op]) -> Result<()> {
    let [at, Let(_, Expr::Select(data, byte, rest)), Store(8, address, write)] = ops else {
        return Err(bad());
    };
    q.start(at, "(+ s7 s9)")?;
    q.check(data, "(< s10 s2)")?;
    q.check(byte, "(at0 s10)")?;
    let Expr::Select(pad, bit, tail) = &**rest else {
        return Err(bad());
    };
    let Expr::Select(end, value, zero) = &**tail else {
        return Err(bad());
    };
    q.check(pad, "(= s10 s2)")?;
    q.check(bit, "128")?;
    q.check(end, "(>= s10 (- s6 8))")?;
    q.check(zero, "0")?;
    let Expr::Cast(U8, bits) = &**value else {
        return Err(bad());
    };
    let (size, shift) = bin(bits, ">>")?;
    q.check(size, "s5")?;
    q.check(shift, "(* 8 (- s6 1 s10))")?;
    q.check(address, "(div s9 4)")?;
    let (old, lane) = bin(write, "|")?;
    let (octet, pos) = bin(lane, "<<")?;
    require(matches!(octet,Expr::Cast(U32,b) if matches!(**b,R(11))))?;
    q.check(old, "(at8 (div s9 4))")?;
    q.check(pos, "(* 8 (- 3 (mod s9 4)))")
}
fn schedule(q: &mut Proof, ops: &[Op]) -> Result<()> {
    let [a, b, lo, hi, Store(8, R(10), update)] = ops else {
        return Err(bad());
    };
    q.start(a, "(at8 (- s10 15))")?;
    q.start(b, "(at8 (- s10 2))")?;
    q.invariant(&format!(
        "(and (= {} {}) (= {} {}) (= {} (bvadd (words8 (- s10 16)) w13 (words8 (- s10 7)) w14)))",
        word(init(lo)?)?,
        sigma(11, 7, 18, 3, true),
        word(init(hi)?)?,
        sigma(12, 17, 19, 10, true),
        sum(update)?
    ));
    Ok(())
}
fn compress(q: &mut Proof, ops: &[Op]) -> Result<()> {
    let [s1, ch, t1, s0, maj, Set(18, R(17)), Set(17, R(16)), Set(16, R(15)), Set(15, e), Set(14, R(13)), Set(13, R(12)), Set(12, R(11)), Set(11, a)] =
        ops
    else {
        return Err(bad());
    };
    for (actual, spec) in [
        (word(init(s1)?)?, sigma(15, 6, 11, 25, false)),
        (word(init(s0)?)?, sigma(11, 2, 13, 22, false)),
        (
            word(init(ch)?)?,
            "(bvor (bvand w15 w16) (bvand (bvnot w15) w17))".into(),
        ),
        (
            word(init(maj)?)?,
            "(bvor (bvand w11 w12) (bvand w12 w13) (bvand w11 w13))".into(),
        ),
        (
            sum(init(t1)?)?,
            "(bvadd w18 w19 w20 (words3 s10) (words8 s10))".into(),
        ),
        (sum(e)?, "(bvadd w14 w21)".into()),
        (sum(a)?, "(bvadd w21 w22 w23)".into()),
    ] {
        q.invariant(&format!("(= {actual} {spec})"));
    }
    Ok(())
}
pub(super) fn hash(q: &mut Proof, p: &Program) -> Result<()> {
    q.variables(24, &[]);
    for i in 11..=23 {
        q.decl
            .push_str(&format!("(declare-const w{i} (_ BitVec 32))\n"))
    }
    for i in [3, 4, 8, 19] {
        q.decl
            .push_str(&format!("(declare-fun words{i} (Int) (_ BitVec 32))\n"))
    }
    let [len, guard, Array(false, k), Array(true, h), bits, padded, zero, Count(7, R(6), 64, blocks), init_out, Count(8, N(Usize, 32), 1, out)] =
        p.operations.as_slice()
    else {
        return Err(bad());
    };
    constants(k, &ROUND)?;
    constants(h, &INITIAL)?;
    q.start(len, "len0")?;
    q.fail(guard, "(or (> s2 6291968) (distinct len1 32))")?;
    q.start(bits, "(* 8 s2)")?;
    let pad = term(init(padded)?)?;
    q.invariant(&format!(
        "(=> (<= 0 s2 6291968) (and (= (mod {pad} 64) 0) (<= (+ s2 9) {pad} (+ s2 72))))"
    ));
    q.start(zero, "0")?;
    let [Repeat(true, N(U32, 0), 64), first, Count(9, N(Usize, 64), 1, load), sixteen, Count(10, N(Usize, 64), 1, expand), state @ .., Set(10, N(Usize, 0)), Count(10, N(Usize, 64), 1, round), Array(false, mixed), Set(10, N(Usize, 0)), Count(10, N(Usize, 8), 1, feed)] =
        blocks.as_slice()
    else {
        return Err(bad());
    };
    q.start(first, "0")?;
    q.start(sixteen, "16")?;
    unpack(q, load)?;
    schedule(q, expand)?;
    require(state.len() == 8 && mixed.len() == 8)?;
    for (i, (a, b)) in state.iter().zip(mixed).enumerate() {
        q.start(a, &format!("(at4 {i})"))?;
        q.check(b, &format!("s{}", i + 11))?;
    }
    compress(q, round)?;
    let [Store(4, R(10), next)] = feed.as_slice() else {
        return Err(bad());
    };
    q.invariant(&format!(
        "(= {} (bvadd (words4 s10) (words19 s10)))",
        sum(next)?
    ));
    q.start(init_out, "0")?;
    let [Store(1, R(8), Expr::Cast(U8, v))] = out.as_slice() else {
        return Err(bad());
    };
    let (word, offset) = bin(v, ">>")?;
    q.check(word, "(at4 (div s8 4))")?;
    q.check(offset, "(* 8 (- 3 (mod s8 4)))")?;
    q.check(&p.result, "true")
}
const ROUND: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];
