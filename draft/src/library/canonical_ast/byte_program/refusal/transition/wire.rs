//! Packed locations and little-endian field streams. The proof treats
//! the bytecode's shifts as fixed-width bit operations. In particular,
//! low_seven_bit_groups does not claim its input is canonical.
use super::*;

fn join(q: &mut Proof, e: &Expr, hi: &str, width: u8, lo: &str) -> Result<()> {
    let (shift, l) = bin(e, "|")?;
    let (h, count) = bin(shift, "<<")?;
    q.check(h, hi)?;
    q.check(count, &width.to_string())?;
    q.check(l, lo)
}
pub(super) fn location(q: &mut Proof, p: &Program) -> Result<()> {
    q.variables(13, &[]);
    let [base, reads @ .., start, len] = p.operations.as_slice() else {
        return Err(bad());
    };
    require(reads.len() == 16)?;
    q.start(base, "(* 8 s1)")?;
    for (i, pair) in reads.chunks_exact(2).enumerate() {
        q.start(&pair[0], &format!("(+ s2 {i})"))?;
        q.fail(&pair[1], &format!("(>= s{} len0)", 3 + i))?;
    }
    // The two words use disjoint byte lanes. Each operand is read only
    // after checking its own location, including the last byte.
    for (op, first) in [(start, 3), (len, 7)] {
        let mut v = init(op)?;
        for i in (1..4).rev() {
            let (rest, lane) = bin(v, "|")?;
            let (octet, shift) = bin(lane, "<<")?;
            q.check(octet, &format!("(at0 s{})", first + i))?;
            q.check(shift, &(i * 8).to_string())?;
            v = rest;
        }
        q.check(v, &format!("(at0 s{first})"))?;
    }
    join(q, &p.result, "s11", 32, "s12")
}
pub(super) fn pack(q: &mut Proof, p: &Program) -> Result<()> {
    q.variables(13, &[]);
    let [CloneBytes(Bytes::Literal(prefix)), first, size, Count(4, R(5), 1, ops)] =
        p.operations.as_slice()
    else {
        return Err(bad());
    };
    require(prefix.is_empty() && matches!(p.result, R(3)))?;
    q.start(first, "0")?;
    q.start(size, "s2")?;
    let [Let(_, Expr::Shared(call)), begin, len, base, start, end, cap, Extend(3, Bytes::Slice(1, l, r)), stop, guard, Extend(3, Bytes::Slice(0, a, b))] =
        ops.as_slice()
    else {
        return Err(bad());
    };
    pinned(call, FIELD)?;
    require(
        matches!(call.arguments.as_slice(),[Arg::Shared(Bytes::Buffer(1)),Arg::Value(Expr::Cast(U8,x))] if matches!(**x,R(4))),
    )?;
    let Expr::Cast(Usize, part) = init(begin)? else {
        return Err(bad());
    };
    let (packed, bits) = bin(part, ">>")?;
    q.check(packed, "s6")?;
    q.check(bits, "32")?;
    q.start(len, "(mod s6 4294967296)")?;
    q.start(base, "(* 8 s4)")?;
    q.start(start, "(+ s9 4)")?;
    q.start(end, "(+ s9 8)")?;
    q.fail(cap, "(not (<= s10 s11 len1))")?;
    require(matches!(
        (&**l, &**r, &**a, &**b),
        (R(10), R(11), R(7), R(12))
    ))?;
    q.start(stop, "(+ s7 s8)")?;
    q.fail(guard, "(not (<= s7 s12 len0))")?;
    // At head i output contains exactly the first i length-prefixed
    // fields. The four length bytes are the very bytes decoded by FIELD.
    q.invariant("(=> (and (<= 0 s4) (< s4 s2) (<= s2 255)) (and (= (mod s4 256) s4) (= (+ (* s4 8) 8) (* (+ s4 1) 8))))");
    Ok(())
}
fn group(q: &mut Proof, e: &Expr, acc: usize, octet: &str, shift: &str) -> Result<()> {
    let (old, shifted) = bin(e, "|")?;
    let (lane, pos) = bin(shifted, "<<")?;
    require(matches!(old,R(i) if *i==acc))?;
    q.check(lane, &format!("(mod {octet} 128)"))?;
    q.check(pos, shift)
}
pub(super) fn number(q: &mut Proof, p: &Program) -> Result<()> {
    q.variables(4, &[]);
    let [len, guard, init, start, Count(3, R(1), 1, ops)] = p.operations.as_slice() else {
        return Err(bad());
    };
    q.start(len, "len0")?;
    q.fail(guard, "(> s1 10)")?;
    q.start(init, "0")?;
    q.start(start, "0")?;
    let [Set(2, next)] = ops.as_slice() else {
        return Err(bad());
    };
    group(q, next, 2, "(at0 s3)", "(* s3 7)")?;
    q.check(&p.result, "s2")
}
pub(super) fn decode_field(q: &mut Proof, p: &Program, span: bool) -> Result<()> {
    q.variables(8, &[]);
    let (body, limit) = if span {
        let [len, tag, start, init, zero, Count(6, N(Usize, 21), 7, ops), end, fit] =
            p.operations.as_slice()
        else {
            return Err(bad());
        };
        q.start(len, "len0")?;
        q.fail(tag, "(not (and (< s1 s3) (= (at0 s1) s2)))")?;
        q.start(start, "(+ s1 1)")?;
        q.start(init, "0")?;
        q.start(zero, "0")?;
        q.fail(end, "(or (>= s6 21) (> s4 s3))")?;
        q.fail(fit, "(> (+ s4 s5) s3)")?;
        join(q, &p.result, "s4", 32, "s5")?;
        (ops, 21)
    } else {
        let [len, guard, tag, start, Branch(wide, extra, no), init, zero, Count(6, N(Usize, 70), 7, ops), end, Branch(bytes, data, skip), scalar] =
            p.operations.as_slice()
        else {
            return Err(bad());
        };
        require(no.is_empty() && skip.is_empty())?;
        q.start(len, "len0")?;
        q.fail(guard, "(or (>= s1 s2) (= (at0 s1) 0))")?;
        q.start(tag, "(at0 s1)")?;
        q.start(start, "(+ s1 1)")?;
        q.check(wide, "(>= s3 128)")?;
        let [more, Set(4, next)] = extra.as_slice() else {
            return Err(bad());
        };
        q.fail(more, "(or (>= s4 s2) (distinct (at0 s4) 1))")?;
        q.check(next, "(+ s4 1)")?;
        q.start(init, "0")?;
        q.start(zero, "0")?;
        q.fail(end, "(or (>= s6 70) (> s4 s2))")?;
        q.check(bytes, "(= (mod s3 8) 2)")?;
        q.fail(scalar, "(distinct (mod s3 8) 0)")?;
        let [size, Return(packed)] = data.as_slice() else {
            return Err(bad());
        };
        q.fail(size, "(> (+ s4 s5) s2)")?;
        let (hi, tag) = bin(packed, "|")?;
        let (len, pos) = bin(hi, "|")?;
        for (lane, value, bits) in [(len, "s5", "24"), (pos, "s4", "8")] {
            let (x, n) = bin(lane, "<<")?;
            q.check(x, value)?;
            q.check(n, bits)?;
        }
        q.check(tag, "s3")?;
        join(q, &p.result, "s4", 8, "s3")?;
        (ops, 70)
    };
    let [bounds, read, Set(4, inc), overflow @ .., Set(5, append), Branch(last, stop, no)] =
        body.as_slice()
    else {
        return Err(bad());
    };
    q.fail(bounds, if span { "(>= s4 s3)" } else { "(>= s4 s2)" })?;
    q.start(read, "(at0 s4)")?;
    q.check(inc, "(+ s4 1)")?;
    match overflow {
        [] if span => (),
        [op] if !span => q.fail(op, "(and (= s6 63) (>= s7 2))")?,
        _ => return Err(bad()),
    }
    group(q, append, 5, "s7", "s6")?;
    require(no.is_empty())?;
    let [canonical, Break] = stop.as_slice() else {
        return Err(bad());
    };
    q.check(last, "(< s7 128)")?;
    q.fail(canonical, "(and (distinct s6 0) (= s7 0))")?;
    q.invariant(&format!("(=> (and (<= 0 s6) (< s6 {limit}) (= (mod s6 7) 0)) (and (< s6 64) (<= (+ s6 7) {limit})))"));
    Ok(())
}
