//! An entry consists of 32 decoded key bytes, a little-endian u64
//! position and a one-byte consumed flag. At the outer loop head the
//! complete records are exactly the strictly ordered prefix already
//! consumed. No previous record is written by an iteration.
use super::*;

fn range(b: &Bytes, id: usize, a: usize, z: usize) -> bool {
    matches!(b,Bytes::Slice(i,l,r) if *i==id && matches!(**l,R(x) if x==a)&&matches!(**r,R(x) if x==z))
}
fn order(test: &Expr, op: &str, previous: bool) -> Result<()> {
    let Expr::Order(cmp, call) = test else {
        return Err(bad());
    };
    // records::resolve reprojects the lexicographic comparison, including
    // the actual operands and its portable signature, before linking it.
    require(cmp == op && comparator(&call.reference))?;
    let [Arg::Shared(a), Arg::Shared(b)] = call.arguments.as_slice() else {
        return Err(bad());
    };
    require(if previous {
        range(a, 1, 11, 12) && range(b, 1, 9, 13)
    } else {
        range(a, 0, 7, 8) && matches!(b, Bytes::Buffer(1))
    })
}
fn key(q: &mut Proof, ops: &[Op]) -> Result<()> {
    let [bounds, src, dst, end, byte, class, nibble, Branch(even, high, low)] = ops else {
        return Err(bad());
    };
    q.fail(bounds, "(>= s4 s2)")?;
    q.start(src, "(+ s4 s10 1)")?;
    q.start(dst, "(+ s9 (div s10 2))")?;
    q.fail(end, "(or (>= s11 s2) (>= s12 len1))")?;
    q.start(byte, "(at0 s11)")?;
    q.fail(class, "(not (or (<= 48 s13 57) (<= 97 s13 102)))")?;
    let value = term(init(nibble)?)?;
    q.invariant(&format!("(=> (or (<= 48 s13 57) (<= 97 s13 102)) (= {value} (ite (< s13 97) (- s13 48) (- s13 87))))"));
    q.check(even, "(= 0 (mod s10 2))")?;
    let ([Store(1, R(12), a)], [Store(1, R(12), b)]) = (high.as_slice(), low.as_slice()) else {
        return Err(bad());
    };
    let (h, shift) = bin(a, "<<")?;
    require(matches!(h, R(14)))?;
    q.check(shift, "4")?;
    let (saved, l) = bin(b, "|")?;
    require(matches!(saved,Expr::Index(1,i) if matches!(**i,R(12))) && matches!(l, R(14)))?;
    // Each odd digit fills the low four previously zero bits.
    q.invariant("(=> (<= 0 s10 63) (and (<= 0 (div s10 2) 31) (= (div s10 2) (div (- s10 (mod s10 2)) 2))))");
    Ok(())
}

fn decimal(q: &mut Proof, ops: &[Op]) -> Result<()> {
    let [end, bounds, current, done, invalid, digit, Branch(large, hi, lo), Set(4, advance)] = ops
    else {
        return Err(bad());
    };
    q.check(stop(end)?, "(>= s4 s3)")?;
    q.fail(bounds, "(>= s4 s2)")?;
    q.start(current, "(at0 s4)")?;
    q.check(stop(done)?, "(not (<= 48 s13 57))")?;
    q.fail(invalid, "(not (<= 48 s13 57))")?;
    q.start(digit, "(- s13 48)")?;
    let ([overflow, Set(11, high)], [Set(11, low)]) = (hi.as_slice(), lo.as_slice()) else {
        return Err(bad());
    };
    let (branch, reject, high, low) = (
        term(large)?,
        term(reject(overflow)?)?,
        term(high)?,
        term(low)?,
    );
    // The guard and both updates must implement mathematical decimal
    // accumulation over the entire unsigned range, including MAX itself.
    q.invariant(&format!(
        "(=> (and (<= 0 s11 18446744073709551615) (<= 0 s14 9))
 (let ((next (+ (* 10 s11) s14))) (and
 (= (and {branch} {reject}) (> next 18446744073709551615))
 (=> (<= next 18446744073709551615) (= (ite {branch} {high} {low}) next)))))"
    ));
    // Leading zeroes are excluded. The first twenty digits therefore
    // give at least 10^19, so a twenty-first must cause rejection.
    q.invariant("(=> (and (>= s11 10000000000000000000) (>= s14 0)) (> (+ (* 10 s11) s14) 18446744073709551615))");
    q.check(advance, "(+ s4 1)")
}
pub(super) fn entries(q: &mut Proof, p: &Program) -> Result<()> {
    q.variables(15, &[]);
    let [len, frame, end, start, count, scan, Count(6, R(3), 1, ops), overflow] =
        p.operations.as_slice()
    else {
        return Err(bad());
    };
    q.start(len, "len0")?;
    q.fail(
        frame,
        "(not (and (>= s2 3) (= (at0 0) 123) (= (at0 (- s2 2)) 125) (= (at0 (- s2 1)) 10)))",
    )?;
    q.start(end, "(- s2 2)")?;
    q.start(start, "1")?;
    q.start(count, "0")?;
    q.start(scan, "0")?;
    q.fail(overflow, "(>= s5 18446744073709551615)")?;
    q.check(&p.result, "(+ 1 s5)")?;
    let [done, capacity, quote, colon, syntax, base, zero, Count(10, N(Usize, 64), 1, hex), Branch(compare, ordered, empty), Set(4, skip), first, acc, digits, Count(12, N(Usize, 21), 1, decimal_ops), min, byte, Count(13, N(Usize, 8), 1, offset), flag, space, Store(1, R(14), clear), room, Set(5, inc), Branch(more, separator, last)] =
        ops.as_slice()
    else {
        return Err(bad());
    };
    require(empty.is_empty() && last.is_empty())?;
    q.check(stop(done)?, "(>= s4 s3)")?;
    q.fail(capacity, "(or (>= s4 s3) (>= s5 (div len1 41)))")?;
    q.start(quote, "(+ s4 65)")?;
    q.start(colon, "(+ s4 66)")?;
    q.fail(syntax,"(not (and (< s4 s2) (< s7 s2) (< s8 s2) (>= (- s3 s4) 68) (= (at0 s4) 34) (= (at0 s7) 34) (= (at0 s8) 58)))")?;
    q.start(base, "(* 41 s5)")?;
    q.start(zero, "0")?;
    key(q, hex)?;
    q.check(compare, "(distinct s5 0)")?;
    let [first_row, a, b, c, guard, ExitIf(test, N(Usize, 0))] = ordered.as_slice() else {
        return Err(bad());
    };
    q.fail(first_row, "(< s9 41)")?;
    q.start(a, "(- s9 41)")?;
    q.start(b, "(- s9 9)")?;
    q.start(c, "(+ s9 32)")?;
    q.fail(guard, "(not (and (<= s11 s12 len1) (<= s9 s13 len1)))")?;
    order(test, ">=", true)?;
    q.check(skip, "(+ s4 67)")?;
    q.fail(first, "(not (and (< s4 s2) (<= 49 (at0 s4) 57)))")?;
    q.start(acc, "0")?;
    q.start(digits, "0")?;
    decimal(q, decimal_ops)?;
    q.fail(min, "(< s11 8)")?;
    q.start(byte, "0")?;
    let [index, bounds, Store(1, R(14), Expr::Cast(U8, value))] = offset.as_slice() else {
        return Err(bad());
    };
    q.start(index, "(+ s9 s13 32)")?;
    q.fail(bounds, "(>= s14 len1)")?;
    let (word, bits) = bin(value, ">>")?;
    require(matches!(word, R(11)))?;
    q.check(bits, "(* 8 s13)")?;
    q.start(flag, "(+ s9 40)")?;
    q.fail(space, "(>= s14 len1)")?;
    q.check(clear, "0")?;
    q.fail(room, "(>= s5 (div len1 41))")?;
    q.check(inc, "(+ 1 s5)")?;
    q.check(more, "(< s4 s3)")?;
    let [comma, Set(4, step)] = separator.as_slice() else {
        return Err(bad());
    };
    q.fail(
        comma,
        "(not (and (< s4 s2) (= (at0 s4) 44) (distinct (+ s4 1) s3)))",
    )?;
    q.check(step, "(+ 1 s4)")?;
    // Each completed iteration consumes at least 68 bytes and fits
    // wholly inside capacity. The scan bound cannot cut off a valid row.
    q.invariant("(=> (and (<= 0 s5) (< s5 (div len1 41))) (<= (+ (* 41 s5) 41) len1))");
    q.invariant("(=> (and (<= 0 s6) (<= (+ s6 1) s4) (<= (+ s4 68) s3)) (and (< (+ s6 1) s3) (<= (+ s6 2) (+ s4 68))))");
    Ok(())
}
pub(super) fn search(q: &mut Proof, p: &Program) -> Result<()> {
    q.variables(13, &[]);
    let [low, high, step, Count(5, N(Usize, 64), 1, ops)] = p.operations.as_slice() else {
        return Err(bad());
    };
    q.start(low, "0")?;
    q.start(high, "(div len0 41)")?;
    q.start(step, "0")?;
    q.check(&p.result, "false")?;
    let [done, range, mid, inside, base, key_end, flag, bounds, Branch(lt, right, other)] =
        ops.as_slice()
    else {
        return Err(bad());
    };
    q.check(stop(done)?, "(>= s3 s4)")?;
    q.fail(range, "(or (> s4 (div len0 41)) (>= s3 s4))")?;
    q.start(mid, "(div (+ s3 s4) 2)")?;
    q.fail(inside, "(>= s6 (div len0 41))")?;
    q.start(base, "(* 41 s6)")?;
    q.start(key_end, "(+ 32 s7)")?;
    q.start(flag, "(+ 40 s7)")?;
    q.fail(bounds, "(not (and (<= s7 s8 len0) (< s9 len0)))")?;
    let ([Set(3, advance)], [Branch(gt, left, found)]) = (right.as_slice(), other.as_slice())
    else {
        return Err(bad());
    };
    order(lt, "<", false)?;
    order(gt, ">", false)?;
    let [Set(4, R(6))] = left.as_slice() else {
        return Err(bad());
    };
    q.check(advance, "(+ 1 s6)")?;
    // Under the parser's strictly ordered prefix invariant, either
    // excluded half contains no match. At most 64 halvings are needed.
    q.invariant(
        "(=> (and (<= 0 s3) (< s3 s4) (= s6 (div (+ s3 s4) 2)))
 (and (<= s3 s6) (< s6 s4) (<= (- s6 s3) (div (- s4 s3) 2)) (<= (- s4 s6 1) (div (- s4 s3) 2))))",
    );
    let [used, zero, start, Count(11, N(Usize, 8), 1, read), wrong, space, Store(0, R(9), mark), Return(N(Bool, 1))] =
        found.as_slice()
    else {
        return Err(bad());
    };
    q.fail(used, "(distinct (at0 s9) 0)")?;
    q.start(zero, "0")?;
    q.start(start, "0")?;
    let [at, check, Set(10, append)] = read.as_slice() else {
        return Err(bad());
    };
    q.start(at, "(+ 32 s7 s11)")?;
    q.fail(check, "(>= s12 len0)")?;
    let (acc, group) = bin(append, "|")?;
    let (octet, bits) = bin(group, "<<")?;
    require(
        matches!(acc, R(10))
            && matches!(octet,Expr::Cast(U64,x) if matches!(**x,Expr::Index(0,ref i) if matches!(**i,R(12)))),
    )?;
    q.check(bits, "(* 8 s11)")?;
    q.fail(wrong, "(distinct s10 s2)")?;
    q.fail(space, "(>= s9 len0)")?;
    q.check(mark, "1")
}
