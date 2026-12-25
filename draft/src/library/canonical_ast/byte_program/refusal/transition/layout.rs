//! Success layouts for the 322 byte launcher metadata and record
//! locations. Byte and label classifiers are separate proof premises.
use super::*;
fn copy(q: &mut Proof, op: &Op, len: usize, start: usize, base: usize) -> Result<()> {
    let Count(18, R(i), 1, body) = op else {
        return Err(bad());
    };
    require(*i == len)?;
    let [at, guard, Store(2, index, byte)] = body.as_slice() else {
        return Err(bad());
    };
    q.start(at, &format!("(+ s{start} s18)"))?;
    q.fail(guard, "(>= s19 s7)")?;
    q.check(index, &format!("(+ {base} s18)"))?;
    q.check(byte, "(at0 s19)")
}
fn compare(e: &Expr, base: &str, end: &str, slot: usize) -> Result<()> {
    let Expr::CompareBytes(false, Bytes::Slice(0, a, b), Bytes::Buffer(i)) = e else {
        return Err(bad());
    };
    require(*i == slot && term(a)? == base && term(b)? == end)
}
pub(super) fn labels(q: &mut Proof, p: &Program) -> Result<()> {
    q.variables(20, &[]);
    let o = &p.operations;
    require(o.len() == 38)?;
    q.fail(&o[0], "(< len2 322)")?;
    for (op, s) in o[1..5].iter().zip([
        r#"{"name":""#,
        r#"","selection":{"version":""#,
        r#"","entry_point":null},"snapshot_id":""#,
        "\"}\n",
    ]) {
        require(aggregate::array(op)? == s.as_bytes())?;
    }
    q.start(&o[5], "len0")?;
    q.start(&o[6], "len3")?;
    let (a, b) = bin(reject(&o[7])?, "||")?;
    q.check(a, "(> s8 s7)")?;
    compare(b, "0", "s8", 3)?;
    for (i, len) in [(8, 10), (16, 13)] {
        q.start(&o[i], "s8")?;
        let Let(false, Expr::Shared(c)) = &o[i + 1] else {
            return Err(bad());
        };
        if !guarantees(&c.reference.required_contract_hash, LABEL) {
            pinned(c, CURSOR)?;
        }
        require(
            matches!(c.arguments.as_slice(),[Arg::Shared(Bytes::Slice(0,a,b))] if matches!(**a,R(8))&&matches!(**b,Expr::Length(0))),
        )?;
        q.fail(&o[i + 2], &format!("(or (= s{len} 0) (> s{len} 128))"))?;
        let Set(8, advance) = &o[i + 3] else {
            return Err(bad());
        };
        q.check(advance, &format!("(+ s8 s{len})"))?;
    }
    q.start(&o[12], "(+ s8 len4)")?;
    let (a, b) = bin(reject(&o[13])?, "||")?;
    q.check(a, "(or (> s8 s11) (> s11 s7))")?;
    compare(b, "s8", "s11", 4)?;
    require(matches!(o[14], Set(8, R(11))))?;
    q.fail(&o[15], "(> s8 s7)")?;
    q.start(&o[20], "(+ s8 len5)")?;
    q.start(&o[21], "(+ s14 64)")?;
    q.fail(&o[22], "(or (> s8 s14) (> s14 s15) (> s15 s7))")?;
    q.fail(&o[23], "(> s14 s7)")?;
    let (x, b) = bin(reject(&o[24])?, "||")?;
    let (size, a) = bin(x, "||")?;
    q.check(size, "(distinct s7 (+ s14 64 len6))")?;
    compare(a, "s8", "s14", 5)?;
    compare(b, "s15", "len0", 6)?;
    require(
        matches!(&o[25],View(Bytes::Slice(0,l,r)) if matches!(**l,R(14))&&matches!(**r,R(15))),
    )?;
    q.fail(&o[26], "(distinct len16 64)")?;
    q.start(&o[27], "0")?;
    let Count(17, N(_, 64), 1, scan) = &o[28] else {
        return Err(bad());
    };
    let [byte, invalid] = scan.as_slice() else {
        return Err(bad());
    };
    q.start(byte, "(at16 s17)")?;
    q.fail(invalid, "(not (or (<= 48 s18 57) (<= 97 s18 102)))")?;
    let (check, cmp) = bin(reject(&o[29])?, "&&")?;
    q.check(check, "(distinct len1 0)")?;
    require(matches!(
        cmp,
        Expr::CompareBytes(false, Bytes::Buffer(1), Bytes::Buffer(16))
    ))?;
    let [Store(2, l, n), Store(2, r, m), zero, name, Set(18, z), version, Set(18, w), Count(18, N(_, 64), 1, last)] =
        &o[30..]
    else {
        return Err(bad());
    };
    q.check(l, "0")?;
    q.check(n, "(mod s10 256)")?;
    q.check(r, "129")?;
    q.check(m, "(mod s13 256)")?;
    q.start(zero, "0")?;
    copy(q, name, 10, 9, 1)?;
    q.check(z, "0")?;
    copy(q, version, 13, 12, 130)?;
    q.check(w, "0")?;
    let [Store(2, i, v)] = last.as_slice() else {
        return Err(bad());
    };
    q.check(i, "(+ 258 s18)")?;
    q.check(v, "(at16 s18)")?;
    q.check(&p.result, "true")
}
// Validation-only subtrees must leave all parser slots and output
// unchanged. No breaks, early success, out-of-scope writes or calls
// with an exclusive argument are permitted here.
fn passive(ops: &[Op]) -> Result<()> {
    for op in ops {
        match op {
            ExitIf(_, N(Bool, 0)) | Array(false, _) | Let(..) | Set(18.., _) => (),
            Count(18.., _, _, a) => passive(a)?,
            Branch(_, a, b) => {
                passive(a)?;
                passive(b)?
            }
            _ => return Err(bad()),
        }
    }
    Ok(())
}
fn lane(q: &mut Proof, expr: &Expr, source: &str) -> Result<()> {
    let Expr::Cast(U8, x) = expr else {
        return Err(bad());
    };
    let (v, m) = bin(x, "&")?;
    let (a, b) = bin(v, ">>")?;
    q.check(a, source)?;
    q.check(b, "(* s19 8)")?;
    q.check(m, "255")
}
pub(super) fn fields(q: &mut Proof, p: &Program, strict: bool) -> Result<()> {
    q.variables(23, &[3, 4]);
    let o = &p.operations;
    require(o.len() == 27)?;
    require(matches!(o[0], Let(false, _)) && matches!(o[1], Let(false, _)))?;
    require(
        aggregate::array(&o[2])?
            == [
                18, 34, 42, 50, 58, 66, 10, 18, 18, 26, 34, 18, 26, 34, 50, 58, 18, 26, 18, 26, 34,
                50, 18, 26, 34, 42, 50, 18, 26, 42, 18, 26, 34, 58, 74, 18, 26, 34, 74, 18, 26, 34,
                42, 66, 74, 18, 26, 34, 42, 58, 18, 26, 34, 42, 58, 66,
            ],
    )?;
    q.start(&o[3], "0")?;
    q.start(&o[4], "0")?;
    for (op, (test, start, n)) in o[5..18].iter().zip([
        ("(= s1 18)", 50, 6),
        ("(= s1 15)", 45, 5),
        ("(or (= s1 14) (= s1 17))", 39, 6),
        ("(and (or (= s1 14) (= s1 17)) s3)", 35, 4),
        ("(and (= s1 17) s4)", 30, 5),
        ("(= s1 10)", 27, 3),
        ("(= s1 8)", 22, 5),
        ("(or (= s1 7) (= s1 16))", 18, 4),
        ("(= s1 6)", 16, 2),
        ("(= s1 5)", 11, 5),
        ("(or (= s1 3) (= s1 4))", 8, 3),
        ("(= s1 2)", 6, 2),
        ("(= s1 1)", 0, 6),
    ]) {
        let Branch(c, y, no) = op else {
            return Err(bad());
        };
        let [Set(6, a), Set(7, b)] = y.as_slice() else {
            return Err(bad());
        };
        require(no.is_empty())?;
        q.check(c, test)?;
        q.check(a, &start.to_string())?;
        q.check(b, &n.to_string())?;
    }
    q.fail(&o[18], "(or (= s7 0) (> s7 6) (>= s6 56))")?;
    q.start(&o[19], "s7")?;
    q.start(&o[20], "len0")?;
    q.fail(&o[21], "(or (> s9 1048576) (< len2 (* 8 s8)))")?;
    q.start(&o[22], "0")?;
    q.start(&o[23], "0")?;
    for (i, mode, base, end) in [(24, 18, 40, 48), (25, 8, 24, 40)] {
        let Branch(c, y, no) = &o[i] else {
            return Err(bad());
        };
        let [cap, start, Count(12, stop, 1, ops)] = y.as_slice() else {
            return Err(bad());
        };
        require(no.is_empty() && matches!(ops.as_slice(), [Store(2, R(12), N(_, 0))]))?;
        q.check(c, &format!("(= s1 {mode})"))?;
        q.fail(cap, &format!("(< len2 {end})"))?;
        q.start(start, &base.to_string())?;
        q.check(stop, &end.to_string())?;
    }
    let Count(11, R(8), 1, body) = &o[26] else {
        return Err(bad());
    };
    let [ExitIf(done, N(Bool, 1)), guard, tag, check, Set(10, step), n, k, Count(14, N(_, 21), 7, digits), overflow, size, end, range, first, Branch(wrapped, unwrap, no), safe, kind, checks @ .., base, zero, Count(19, N(_, 4), 1, stores), Set(10, next)] =
        body.as_slice()
    else {
        return Err(bad());
    };
    q.check(
        done,
        "(and (or (and (= s1 8) (= s11 3)) (and (= s1 18) (= s11 5))) (= s10 s9))",
    )?;
    q.fail(guard, "(>= s6 len5)")?;
    q.start(tag, "(+ s6 s11)")?;
    q.fail(
        check,
        "(or (>= s12 len5) (>= s10 s9) (distinct (at0 s10) (at5 s12)))",
    )?;
    q.check(step, "(+ s10 1)")?;
    q.start(n, "0")?;
    q.start(k, "0")?;
    let [bound, byte, Set(10, inc), Set(13, join), Branch(last, final_digit, other)] =
        digits.as_slice()
    else {
        return Err(bad());
    };
    q.fail(bound, "(>= s10 s9)")?;
    q.start(byte, "(at0 s10)")?;
    q.check(inc, "(+ s10 1)")?;
    let (prev, shift) = bin(join, "|")?;
    let (low, bits) = bin(shift, "<<")?;
    q.check(prev, "s13")?;
    q.check(low, "(mod s15 128)")?;
    q.check(bits, "s14")?;
    q.check(last, "(< s15 128)")?;
    let [short, Break] = final_digit.as_slice() else {
        return Err(bad());
    };
    require(other.is_empty() && no.is_empty())?;
    q.fail(short, "(and (distinct s14 0) (= s15 0))")?;
    q.fail(overflow, "(or (>= s14 21) (> s10 s9) (> s13 1048576))")?;
    q.fail(size, "(> s13 (- s9 s10))")?;
    q.start(end, "(+ s10 s13)")?;
    q.fail(range, "(or (> s10 s15) (> s15 s9))")?;
    q.start(first, "s10")?;
    q.check(wrapped, "(and (= s1 7) (= s11 3))")?;
    let [second, test, Set(16, a), Set(13, b)] = unwrap.as_slice() else {
        return Err(bad());
    };
    q.start(second, "(+ s10 1)")?;
    q.fail(test,"(or (>= s10 s9) (>= s17 s9) (< s13 3) (> s13 129) (distinct (at0 s10) 18) (distinct (at0 s17) (- s13 2)))")?;
    q.check(a, "(+ s16 2)")?;
    q.check(b, "(- s13 2)")?;
    q.fail(safe, "(or (> s16 s15) (> s15 s9) (> s16 1048576))")?;
    init(kind)?;
    passive(checks)?;
    if strict {
        validation::mode(q, o)?;
        validation::validate(q, kind, checks)?;
    }
    q.start(base, "(* s11 8)")?;
    q.start(zero, "0")?;
    let [lo, hi, cap, Store(2, R(20), l), Store(2, R(21), h)] = stores.as_slice() else {
        return Err(bad());
    };
    q.start(lo, "(+ s18 s19)")?;
    q.start(hi, "(+ s18 4 s19)")?;
    q.fail(cap, "(or (>= s20 len2) (>= s21 len2))")?;
    lane(q, l, "s16")?;
    lane(q, h, "s13")?;
    q.check(next, "s15")?;
    q.invariant("(=> (and (<= 0 s11) (< s11 s8) (<= (* 8 s8) len2) (<= 0 s19 3)) (< (+ (* 8 s11) 4 s19) len2))");
    q.check(&p.result, "(= s10 s9)")
}
