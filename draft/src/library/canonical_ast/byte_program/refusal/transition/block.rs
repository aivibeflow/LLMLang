//! A successful LZ4 sequence appends its literal bytes and then a
//! forward, possibly overlapping match from the decoded prefix.
//! At each head s4 and s5 are the two exhausted prefix lengths.
use super::*;

fn extension(q: &mut Proof, op: &Op, literal: bool) -> Result<()> {
    let Branch(needs, body, no) = op else {
        return Err(bad());
    };
    let [zero, Count(i, R(2), 1, ops)] = body.as_slice() else {
        return Err(bad());
    };
    let slot = if literal { 9 } else { 14 };
    require(no.is_empty() && *i == slot + 1)?;
    q.check(
        needs,
        &format!("(= s{slot} {})", if literal { 15 } else { 19 }),
    )?;
    q.start(zero, "0")?;
    let [bounds, current, Set(4, advance), capacity, Set(id, update), fit, done] = ops.as_slice()
    else {
        return Err(bad());
    };
    require(*id == slot)?;
    q.fail(bounds, "(>= s4 s2)")?;
    q.start(current, "(at0 s4)")?;
    q.check(advance, "(+ s4 1)")?;
    q.fail(capacity, &format!("(or (> s{slot} 1048576) (> s5 s3))"))?;
    let byte = slot + 2;
    q.check(update, &format!("(+ s{slot} s{byte})"))?;
    q.fail(fit, &format!("(> (+ s{slot} s5) s3)"))?;
    q.check(stop(done)?, &format!("(distinct s{byte} 255)"))
}

pub(super) fn decode(q: &mut Proof, p: &Program) -> Result<()> {
    q.variables(18, &[6]);
    let [len, size, capacity, source, dest, seen, init, Count(7, R(2), 1, ops)] =
        p.operations.as_slice()
    else {
        return Err(bad());
    };
    q.start(len, "len0")?;
    q.start(size, "len1")?;
    q.fail(
        capacity,
        "(or (= s2 0) (> s2 1052704) (= s3 0) (> s3 1048576))",
    )?;
    for op in [source, dest, init] {
        q.start(op, "0")?
    }
    q.start(seen, "false")?;
    q.check(&p.result, "false")?;
    let [bounds, token, Set(4, next), literal, extra, limits, room, zero, count, Count(10, R(11), 1, copy), ExitIf(last, success), space, trailer, high, check, distance, Set(4, two), valid, run, extend, range, fit, start, n, Count(15, R(16), 1, matched), Set(6, flag)] =
        ops.as_slice()
    else {
        return Err(bad());
    };
    q.fail(bounds, "(>= s4 s2)")?;
    q.start(token, "(at0 s4)")?;
    q.check(next, "(+ s4 1)")?;
    q.start(literal, "(div s8 16)")?;
    extension(q, extra, true)?;
    for op in [limits, space] {
        q.fail(op, "(or (> s4 s2) (> s5 s3))")?
    }
    q.fail(room, "(or (> (+ s4 s9) s2) (> (+ s5 s9) s3))")?;
    q.start(zero, "0")?;
    q.start(count, "s9")?;
    let [guard, Store(1, R(5), byte), Set(4, read), Set(5, write)] = copy.as_slice() else {
        return Err(bad());
    };
    q.fail(guard, "(or (>= s4 s2) (>= s5 s3))")?;
    q.check(byte, "(at0 s4)")?;
    q.check(read, "(+ 1 s4)")?;
    q.check(write, "(+ 1 s5)")?;
    q.check(last, "(= s4 s2)")?;
    q.check(success, "(and (= s5 s3) (or (not s6) (>= s9 5)))")?;
    q.fail(trailer, "(or (< (- s2 s4) 2) (< (- s3 s5) 12))")?;
    q.start(high, "(+ s4 1)")?;
    q.fail(check, "(or (>= s4 s2) (>= s12 s2))")?;
    let (lsb, shift) = bin(super::init(distance)?, "|")?;
    let (msb, bits) = bin(shift, "<<")?;
    q.check(lsb, "(at0 s4)")?;
    q.check(msb, "(at0 s12)")?;
    q.check(bits, "8")?;
    q.check(two, "(+ s4 2)")?;
    q.fail(valid, "(or (= s13 0) (> s13 s5))")?;
    q.start(run, "(+ 4 (mod s8 16))")?;
    extension(q, extend, false)?;
    q.fail(range, "(> s5 s3)")?;
    q.fail(fit, "(> (+ s14 s5) s3)")?;
    q.start(start, "0")?;
    q.start(n, "s14")?;
    let [safe, src, in_range, Store(1, R(5), value), Set(5, inc)] = matched.as_slice() else {
        return Err(bad());
    };
    q.fail(safe, "(or (> s13 s5) (>= s5 s3))")?;
    q.start(src, "(- s5 s13)")?;
    q.fail(in_range, "(>= s17 s3)")?;
    q.check(value, "(at1 s17)")?;
    q.check(inc, "(+ s5 1)")?;
    q.check(flag, "true")?;
    q.invariant("(=> (and (<= 1 s13 s5) (< s5 s3)) (and (<= 0 (- s5 s13)) (< (- s5 s13) s5) (<= (+ 1 s5) s3)))");
    Ok(())
}
