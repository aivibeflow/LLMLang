//! Successful record classification. The wire parser has already
//! established the current span. Check every additional refusal against
//! the protocol class for (mode, field). Scoped locals are deliberately
//! separate from the packing loop, which reuses their slot numbers.
use super::*;
fn compare(q: &mut Proof, e: &Expr, eq: bool, a: &str, b: &str, text: &str) -> Result<()> {
    let Expr::CompareBytes(flag, Bytes::Slice(0, l, r), Bytes::Literal(bytes)) = e else {
        return Err(bad());
    };
    require(eq == *flag && bytes == text.as_bytes())?;
    q.check(l, a)?;
    q.check(r, b)
}
pub(super) fn mode(q: &mut Proof, o: &[Op]) -> Result<()> {
    for (op, cond, n, name) in [
        (
            &o[0],
            "(and (or (= s1 14) (= s1 17)) (>= len0 84))",
            "84",
            "body_conformance",
        ),
        (
            &o[1],
            "(and (= s1 17) (>= len0 85))",
            "85",
            "public_refinement",
        ),
    ] {
        let (c, v) = bin(init(op)?, "&&")?;
        q.check(c, cond)?;
        compare(q, v, true, "68", n, name)?;
    }
    Ok(())
}
fn branch<'a>(q: &mut Proof, op: &'a Op, test: &str) -> Result<&'a [Op]> {
    let Branch(c, y, n) = op else {
        return Err(bad());
    };
    require(n.is_empty())?;
    q.check(c, test)?;
    Ok(y)
}
fn key_or_text(q: &mut Proof, kind: &Op, op: &Op) -> Result<()> {
    q.start(kind,"(or (= s11 0) (and (= s1 1) (or (= s11 2) (= s11 3))) (and (or (= s1 3) (= s1 4)) (= s11 2))
 (and (= s1 5) (< s11 3)) (and (= s1 8) (= s11 2)) (and (or (= s1 7) (= s1 16)) (= s11 1))
 (and (or (= s1 14) (= s1 17)) (distinct s11 1)) (and (or (= s1 15) (= s1 18)) (or (= s11 1) (= s11 3))))")?;
    let Branch(R(17), key, other) = op else {
        return Err(bad());
    };
    let [len, pos, Count(18, R(15), 1, scan)] = key.as_slice() else {
        return Err(bad());
    };
    q.fail(len, "(distinct s13 64)")?;
    q.start(pos, "s10")?;
    let [check, read, bad_byte] = scan.as_slice() else {
        return Err(bad());
    };
    q.fail(check, "(>= s18 s9)")?;
    q.start(read, "(at0 s18)")?;
    q.fail(bad_byte, "(not (or (<= 48 s19 57) (<= 97 s19 102)))")?;
    let [text] = other.as_slice() else {
        return Err(bad());
    };
    let [guard] = branch(
        q,
        text,
        "(not (or (and (= s1 10) (= s11 2)) (and (= s1 16) (= s11 3)) (and (= s1 18) (= s11 5))))",
    )?
    else {
        return Err(bad());
    };
    let (empty, utf) = bin(reject(guard)?, "||")?;
    q.check(empty, "(and (distinct s1 5) (= s11 1) (= s13 0))")?;
    let Expr::Not(e) = utf else { return Err(bad()) };
    let Expr::Shared(call) = &**e else {
        return Err(bad());
    };
    pinned(call, "utf8_bytes()")?;
    require(
        matches!(call.arguments.as_slice(),[Arg::Shared(Bytes::Slice(0,l,r))] if matches!(**l,R(16))&&matches!(**r,R(15))),
    )
}
fn platform(q: &mut Proof, op: &Op) -> Result<()> {
    let [name, target] = branch(q, op, "(= s1 8)")? else {
        return Err(bad());
    };
    let [prefix, test, pos, Count(19, R(15), 1, scan)] = branch(q, name, "(= s11 1)")? else {
        return Err(bad());
    };
    let namespace = crate::canonical_ast::seed_catalog::records_prefix()?;
    let width = namespace.len();
    q.start(prefix, &format!("(+ s16 {width})"))?;
    q.start(pos, &format!("(+ s16 {width})"))?;
    let (size, invalid) = bin(reject(test)?, "||")?;
    q.check(size, &format!("(or (> s16 s18) (> s18 s9) (<= s13 {width}) (> s13 64))"))?;
    compare(q, invalid, false, "s16", "s18", &namespace)?;
    let [cap, current, guard] = scan.as_slice() else {
        return Err(bad());
    };
    q.fail(cap, "(>= s19 s9)")?;
    q.start(current, "(at0 s19)")?;
    q.fail(
        guard,
        "(not (or (<= 65 s20 90) (<= 97 s20 122) (= s20 95) (and (> s19 s18) (<= 48 s20 57))))",
    )?;
    let (arch, os) = bin(reject(target)?, "||")?;
    for (e, test, value) in [(arch, "(= s11 3)", "x86_64"), (os, "(= s11 4)", "linux")] {
        let (cond, bad) = bin(e, "&&")?;
        q.check(cond, test)?;
        compare(q, bad, false, "s16", "s15", value)?;
    }
    Ok(())
}
fn refinement(q: &mut Proof, op: &Op) -> Result<()> {
    let (is_kind, no_match) = bin(reject(op)?, "&&")?;
    q.check(is_kind, "(and (or (= s1 14) (= s1 17)) (= s11 1))")?;
    let Expr::Not(e) = no_match else {
        return Err(bad());
    };
    let (some, call) = bin(e, "||")?;
    let (body, public) = bin(some, "||")?;
    for (check, predicate, text) in [
        (body, "s3", "body_conformance"),
        (public, "s4", "public_refinement"),
        (call, "(and (not s3) (not s4))", "call_compatibility"),
    ] {
        let (condition, word) = bin(check, "&&")?;
        q.check(condition, predicate)?;
        compare(q, word, true, "s10", "s15", text)?;
    }
    Ok(())
}
fn run(q: &mut Proof, op: &Op) -> Result<()> {
    let [status, empty, clock] = branch(q, op, "(or (= s1 15) (= s1 18))")? else {
        return Err(bad());
    };
    let mut e = reject(status)?;
    for state in ["ASSUMED", "PROVED_UNDER_ASSUMPTION", "VERIFIED"] {
        let (prior, test) = bin(e, "&&")?;
        compare(q, test, false, "s10", "s15", state)?;
        e = prior;
    }
    q.check(e, "(= s11 2)")?;
    q.fail(empty, "(and (= s11 5) (= s13 0))")?;
    let [size, pos, limit, flag, start, Count(18, R(15), 1, scan)] = branch(q, clock, "(= s11 4)")?
    else {
        return Err(bad());
    };
    q.fail(
        size,
        "(or (>= s10 s9) (= s13 0) (> s13 39) (and (> s13 1) (= (at0 s10) 48)))",
    )?;
    q.start(pos, "s10")?;
    require(aggregate::array(limit)? == u128::MAX.to_string().as_bytes())?;
    q.start(flag, "false")?;
    q.start(start, "0")?;
    let [cap, byte, invalid, check, Set(21, inc)] = scan.as_slice() else {
        return Err(bad());
    };
    q.fail(cap, "(or (>= s18 s9) (>= s21 39))")?;
    q.start(byte, "(at0 s18)")?;
    q.fail(invalid, "(not (<= 48 s22 57))")?;
    // The flag means a previous digit is already strictly smaller.
    let Branch(test, y, n) = check else {
        return Err(bad());
    };
    require(n.is_empty())?;
    let (full, not_less) = bin(test, "&&")?;
    q.check(full, "(= s13 39)")?;
    require(matches!(not_less,Expr::Not(x) if matches!(**x,R(20))))?;
    let [over, less] = y.as_slice() else {
        return Err(bad());
    };
    q.fail(over, "(> s22 (at19 s21))")?;
    require(matches!(
        branch(q, less, "(< s22 (at19 s21))")?,
        [Set(20, N(Bool, 1))]
    ))?;
    q.check(inc, "(+ s21 1)")
}
pub(super) fn validate(q: &mut Proof, kind: &Op, checks: &[Op]) -> Result<()> {
    let [key, binding, boundary, requires, obligation, result] = checks else {
        return Err(bad());
    };
    key_or_text(q, kind, key)?;
    platform(q, binding)?;
    for (op, test, name) in [
        (boundary, "(and (= s1 16) (= s11 2))", "syscall_boundary"),
        (requires, "(and (= s1 7) (= s11 2))", "requires"),
    ] {
        let (c, word) = bin(reject(op)?, "&&")?;
        q.check(c, test)?;
        compare(q, word, false, "s10", "s15", name)?;
    }
    refinement(q, obligation)?;
    run(q, result)
}
