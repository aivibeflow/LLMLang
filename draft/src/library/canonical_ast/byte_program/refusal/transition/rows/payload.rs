//! The base64 loop emits four bytes per (possibly partial) 3-byte
//! group. Low source bits and high successor bits occupy disjoint
//! positions in each interior sextet.
use super::*;
fn span(q: &mut Proof, op: &Op, start: &str, tag: &str) -> Result<()> {
    let Let(false, Expr::Shared(c)) = op else {
        return Err(bad());
    };
    pinned(c, SPAN)?;
    let [Arg::Shared(B(0)), Arg::Value(a), Arg::Value(b)] = c.arguments.as_slice() else {
        return Err(bad());
    };
    q.check(a, start)?;
    q.check(b, tag)
}
fn join(q: &mut Proof, e: &Expr, low: &str, bits: &str, high: &str) -> Result<()> {
    let (both, mask) = bin(e, "&")?;
    q.check(mask, "63")?;
    let (shift, b) = bin(both, "|")?;
    let (a, n) = bin(shift, "<<")?;
    q.check(a, low)?;
    q.check(n, bits)?;
    q.check(b, high)
}
pub(in super::super) fn render(q: &mut Proof, p: &Program) -> Result<()> {
    q.variables(22, &[]);
    let [empty, o @ ..] = p.operations.as_slice() else {
        return Err(bad());
    };
    q.fail(empty, "(= len0 0)")?;
    require(matches!(p.result, R(12)) && o.len() == 27)?;
    span(q, &o[0], "0", "10")?;
    q.fail(&o[1], "(= s2 0)")?;
    q.start(&o[2], "(div s2 4294967296)")?;
    q.start(&o[3], "(+ s3 (mod s2 4294967296))")?;
    q.fail(&o[4], "(or (> s3 s4) (> s4 len0))")?;
    view(q, &o[5], 0, "s3", "s4")?;
    q.fail(&o[6], "(= len5 0)")?;
    q.start(&o[7], "0")?;
    q.start(&o[8], "len5")?;
    let Count(6, R(7), 1, a) = &o[9] else {
        return Err(bad());
    };
    require(a.len() == 1)?;
    q.fail(&a[0], "(or (< (at5 s6) 33) (> (at5 s6) 126))")?;
    span(q, &o[10], "s4", "18")?;
    q.start(&o[11], "(div s8 4294967296)")?;
    q.start(&o[12], "(+ s9 (mod s8 4294967296))")?;
    q.fail(&o[13], "(or (= s8 0) (distinct s10 len0))")?;
    q.fail(&o[14], "(or (> s9 s10) (> s10 len0))")?;
    view(q, &o[15], 0, "s9", "s10")?;
    require(matches!(o[16], CloneBytes(B(1))))?;
    emit(q, &o[17..18], 12, &[Text(r#"{"format":"#)])?;
    let Replace(12, c) = &o[18] else {
        return Err(bad());
    };
    pinned(c, "json_string_bytes()")?;
    require(matches!(
        c.arguments.as_slice(),
        [Arg::Shared(B(5)), Arg::Shared(B(12))]
    ))?;
    guards(&o[19..20])?;
    emit(q, &o[20..21], 12, &[Text(r#","payload":""#)])?;
    require(
        aggregate::array(&o[21])?
            == b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/",
    )?;
    q.start(&o[22], "len11")?;
    q.fail(&o[23], "(> s14 1048576)")?;
    q.start(&o[24], "0")?;
    let Count(15, R(14), 1, ops) = &o[25] else {
        return Err(bad());
    };
    let [at, done, check, m, n, x, y, z, Push(12, Expr::Index(13, first)), Push(12, Expr::Index(13, second)), Push(12, Expr::Select(c1, t1, f1)), Push(12, Expr::Select(c2, t2, f2))] =
        ops.as_slice()
    else {
        return Err(bad());
    };
    q.start(at, "(* s15 3)")?;
    q.check(stop(done)?, "(>= s16 s14)")?;
    q.fail(check, "(>= s16 len11)")?;
    q.start(m, "(+ s16 1)")?;
    q.start(n, "(+ s16 2)")?;
    q.start(x, "(at11 s16)")?;
    q.start(y, "(ite (< s17 s14) (at11 s17) 0)")?;
    q.start(z, "(ite (< s18 s14) (at11 s18) 0)")?;
    q.check(first, "(div s19 4)")?;
    join(q, second, "(mod s19 4)", "4", "(div s20 16)")?;
    q.check(c1, "(< s17 s14)")?;
    q.check(c2, "(< s18 s14)")?;
    q.check(f1, "61")?;
    q.check(f2, "61")?;
    let (Expr::Index(13, third), Expr::Index(13, last)) = (&**t1, &**t2) else {
        return Err(bad());
    };
    join(q, third, "(mod s20 16)", "2", "(div s21 64)")?;
    q.check(last, "(mod s21 64)")?;
    q.invariant("(=> (and (<= 0 s15) (< (* 3 s15) s14) (>= (* 3 (+ 1 s15)) s14)) (= (+ 1 s15) (div (+ s14 2) 3)))");
    emit(q, &o[26..], 12, &[Text("\"}")])
}
