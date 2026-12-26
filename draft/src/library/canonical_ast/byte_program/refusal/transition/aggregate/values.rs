use super::*;
fn decimal(
    q: &mut Proof,
    c: &records::Call,
    value: usize,
    signed: &str,
    owner: usize,
) -> Result<()> {
    pinned(c, DECIMAL)?;
    let [Arg::Value(R(i)), Arg::Value(test), Arg::Shared(Bytes::Buffer(j))] =
        c.arguments.as_slice()
    else {
        return Err(bad());
    };
    require(*i == value && *j == owner)?;
    q.check(test, signed)
}
fn scalar(q: &mut Proof, ops: &[Op]) -> Result<()> {
    let [start, bounds, Let(_, Expr::Shared(c)), range, Branch(boolean, flag, number)] = ops else {
        return Err(bad());
    };
    q.start(start, "(+ s22 1)")?;
    q.fail(bounds, "(> s32 s30)")?;
    pinned(c, NUMBER)?;
    require(
        matches!(c.arguments.as_slice(),[Arg::Shared(Bytes::Slice(0,l,r))] if matches!((&**l,&**r),(R(32),R(30)))),
    )?;
    q.fail(
        range,
        "(or (and (= s16 1) (>= s33 4294967296)) (and (= s16 3) (>= s33 2)))",
    )?;
    q.check(boolean, "(= s16 3)")?;
    let ([Branch(zero, f, t)], [Replace(2, n)]) = (flag.as_slice(), number.as_slice()) else {
        return Err(bad());
    };
    let ([no], [yes]) = (f.as_slice(), t.as_slice()) else {
        return Err(bad());
    };
    q.check(zero, "(= s33 0)")?;
    literal(no, b"false")?;
    literal(yes, b"true")?;
    decimal(q, n, 33, "(= s16 2)", 2)
}
fn packed(q: &mut Proof, ops: &[Op]) -> Result<()> {
    let [begin, index, len, group, Count(34, R(33), 1, body), empty, end] = ops else {
        return Err(bad());
    };
    push(q, begin, b'[')?;
    q.start(index, "0")?;
    q.start(len, "len31")?;
    q.start(group, "0")?;
    q.fail(empty, "(= s32 0)")?;
    push(q, end, b']')?;
    let [done, comma, acc, zero, Count(36, N(Usize, 35), 7, digits), bad_length, Replace(2, c)] =
        body.as_slice()
    else {
        return Err(bad());
    };
    q.check(stop(done)?, "(>= s32 s33)")?;
    optional(q, comma, "(distinct s32 0)", b',')?;
    q.start(acc, "0")?;
    q.start(zero, "0")?;
    q.fail(bad_length, "(>= s36 35)")?;
    decimal(q, c, 35, "false", 2)?;
    let [guard, load, Set(32, next), Set(35, update), stop_op] = digits.as_slice() else {
        return Err(bad());
    };
    q.fail(guard, "(>= s32 len31)")?;
    q.start(load, "(at31 s32)")?;
    q.check(next, "(+ s32 1)")?;
    let (old, group) = bin(update, "|")?;
    let (bits, shift) = bin(group, "<<")?;
    require(matches!((old, shift), (R(35), R(36))))?;
    q.check(bits, "(mod s37 128)")?;
    let [overflow, Break] = when(q, stop_op, "(< s37 128)")? else {
        return Err(bad());
    };
    q.fail(
        overflow,
        "(or (and (distinct s36 0) (= s37 0)) (>= s35 4294967296))",
    )
}
pub(super) fn check(q: &mut Proof, ops: &[Op], spec: &[Field]) -> Result<()> {
    let [string, numeric, array, map, children @ .., other] = ops else {
        return Err(bad());
    };
    let [emit, guard] = when(q, string, "(= s16 0)")? else {
        return Err(bad());
    };
    append(q, emit, guard, 31, STRING)?;
    let numbers = when(q, numeric, "(<= 1 s16 3)")?;
    scalar(q, numbers)?;
    let elements = when(q, array, "(= s16 4)")?;
    packed(q, elements)?;
    let [Replace(2, c), ExitIf(cond, R(2))] = when(q, map, MAP)? else {
        return Err(bad());
    };
    pinned(c, PAIR)?;
    let [Arg::Shared(Bytes::Buffer(31)), Arg::Value(string), Arg::Shared(Bytes::Buffer(2))] =
        c.arguments.as_slice()
    else {
        return Err(bad());
    };
    q.check(string, "(= s16 5)")?;
    q.check(cond, "(= len2 0)")?;
    let roles = spec
        .iter()
        .filter_map(|f| (f.2 >= 10).then_some(f.2))
        .collect::<std::collections::BTreeSet<_>>();
    require(children.len() == roles.len())?;
    let mut valid = String::from("(<= s16 6)");
    for (action, kind) in children.iter().zip(roles) {
        let role = SCHEMAS.get((kind - 10) as usize).ok_or_else(bad)?;
        let test = format!("(= s16 {kind})");
        let [emit, guard] = when(q, action, &test)? else {
            return Err(bad());
        };
        append(q, emit, guard, 31, role)?;
        valid = format!("(or {valid} {test})");
    }
    q.fail(other, &format!("(not {valid})"))
}
fn string_slice(q: &mut Proof, c: &records::Call, start: usize, end: usize) -> Result<()> {
    pinned(c, STRING)?;
    let [Arg::Shared(Bytes::Slice(0, a, b)), Arg::Shared(Bytes::Buffer(3))] =
        c.arguments.as_slice()
    else {
        return Err(bad());
    };
    q.check(a, &format!("s{start}"))?;
    q.check(b, &format!("s{end}"))
}
pub(in crate::canonical_ast::byte_program::refusal::transition) fn pair(
    q: &mut Proof,
    p: &Program,
) -> Result<()> {
    q.variables(11, &[1]);
    let [empty, CloneBytes(Bytes::Buffer(2)), Let(_, Expr::Shared(key)), tag, start, end, fit, nonempty, Replace(3, quote), ExitIf(failed, R(3)), Push(3, colon), Let(_, Expr::Shared(value)), strings, missing, type_check, min, begin, bounds, Let(_, Expr::Shared(num)), size, Own(false, result)] =
        p.operations.as_slice()
    else {
        return Err(bad());
    };
    q.fail(empty, "(= len0 0)")?;
    pinned(key, TAG)?;
    pinned(value, TAG)?;
    require(
        matches!(
            key.arguments.as_slice(),
            [Arg::Shared(Bytes::Buffer(0)), Arg::Value(N(Usize, 0))]
        ) && matches!(
            value.arguments.as_slice(),
            [Arg::Shared(Bytes::Buffer(0)), Arg::Value(R(6))]
        ),
    )?;
    q.fail(tag, "(distinct (mod s4 256) 10)")?;
    q.start(start, "(mod (div s4 256) 65536)")?;
    q.start(end, "(+ s5 (div s4 16777216))")?;
    q.fail(fit, "(not (<= s5 s6 len0))")?;
    q.fail(nonempty, "(= s5 s6)")?;
    string_slice(q, quote, 5, 6)?;
    q.check(failed, "(= len3 0)")?;
    q.check(colon, "58")?;
    let [t, l, r, full, valid, Replace(3, text), Return(R(3))] = when(q, strings, "s1")? else {
        return Err(bad());
    };
    q.fail(t, "(distinct (mod s7 256) 18)")?;
    q.start(l, "(mod (div s7 256) 65536)")?;
    q.start(r, "(+ s8 (div s7 16777216))")?;
    q.fail(full, "(distinct s9 len0)")?;
    q.fail(valid, "(not (<= s8 s9 len0))")?;
    string_slice(q, text, 8, 9)?;
    let [all, Push(3, zero), Return(R(3))] = when(q, missing, "(= s7 0)")? else {
        return Err(bad());
    };
    q.fail(all, "(distinct s6 len0)")?;
    q.check(zero, "48")?;
    q.fail(
        type_check,
        "(or (distinct (mod s7 256) 16) (distinct (mod (div s7 256) 65536) len0))",
    )?;
    q.fail(min, "(>= s6 len0)")?;
    q.start(begin, "(+ s6 1)")?;
    q.fail(bounds, "(> s8 len0)")?;
    pinned(num, NUMBER)?;
    require(
        matches!(num.arguments.as_slice(),[Arg::Shared(Bytes::Slice(0,a,b))] if matches!((&**a,&**b),(R(8),Expr::Length(0))))
            && matches!(p.result, R(10)),
    )?;
    q.fail(size, "(>= s9 4294967296)")?;
    decimal(q, result, 9, "false", 3)
}
