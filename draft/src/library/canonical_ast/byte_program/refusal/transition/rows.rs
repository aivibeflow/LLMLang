//! Output grammar relative to the fields selected by each decoder. Guard
//! regions can refuse but cannot emit or change the accumulated output.
//! Nested renderers are checked at their exact contract boundaries.
use super::*;
mod accept;
pub(super) mod payload;
pub(super) mod record;
use Bytes::{Buffer as B, Literal as L, Slice as S};

fn guards(ops: &[Op]) -> Result<()> {
    for op in ops {
        match op {
            Let(..) | View(_) | Array(..) | Set(_, _) | Own(false, _) => (),
            ReturnCopyIf(_, L(v)) if v.is_empty() => (),
            ExitIf(e, R(i)) if term(e)? == format!("(= len{i} 0)") => (),
            Count(_, _, _, body) => guards(body)?,
            Branch(_, a, b) => {
                guards(a)?;
                guards(b)?
            }
            _ => return Err(bad()),
        }
    }
    Ok(())
}
enum Item<'a> {
    Text(&'a str),
    Field(usize),
    Byte(u8),
}
use Item::*;
fn emit(q: &mut Proof, ops: &[Op], dst: usize, spec: &[Item]) -> Result<()> {
    require(ops.len() == spec.len())?;
    for (op, item) in ops.iter().zip(spec) {
        match (op, item) {
            (Extend(i, L(data)), Text(s)) => require(*i == dst && data == s.as_bytes())?,
            (Extend(i, B(j)), Field(src)) => require(*i == dst && j == src)?,
            (Push(i, e), Byte(b)) if *i == dst => q.check(e, &b.to_string())?,
            _ => return Err(bad()),
        }
    }
    Ok(())
}
fn begin(op: &Op, text: &str) -> Result<()> {
    require(matches!(op,CloneBytes(L(v)) if v==text.as_bytes()))
}
fn when<'a>(q: &mut Proof, op: &'a Op, test: &str) -> Result<&'a [Op]> {
    let Branch(c, a, b) = op else {
        return Err(bad());
    };
    require(b.is_empty())?;
    q.check(c, test)?;
    Ok(a)
}
fn typed(op: &Op, pred: &str) -> Result<()> {
    let Own(false, call) = op else {
        return Err(bad());
    };
    pinned(call, pred)
}
fn view(q: &mut Proof, op: &Op, source: usize, start: &str, end: &str) -> Result<()> {
    let View(S(i, a, b)) = op else {
        return Err(bad());
    };
    require(*i == source)?;
    q.check(a, start)?;
    q.check(b, end)
}
fn field(q: &mut Proof, op: &Op, src: usize, start: &str) -> Result<()> {
    let Let(false, Expr::Shared(call)) = op else {
        return Err(bad());
    };
    pinned(call, TAG)?;
    let [Arg::Shared(B(i)), Arg::Value(e)] = call.arguments.as_slice() else {
        return Err(bad());
    };
    require(*i == src)?;
    q.check(e, start)
}
fn eq(e: &Expr, i: usize, text: &str) -> Result<()> {
    require(matches!(e,Expr::CompareBytes(true,B(j),L(v)) if *j==i&&v==text.as_bytes()))
}
pub(super) fn token(q: &mut Proof, p: &Program) -> Result<()> {
    q.variables(6, &[]);
    let [zero, read, start, end, exact, range, src, base, Branch(scalar, yes, no)] =
        p.operations.as_slice()
    else {
        return Err(bad());
    };
    require(matches!(p.result, R(5)))?;
    q.fail(zero, "(= len0 0)")?;
    field(q, read, 0, "0")?;
    q.start(start, "(mod (div s1 256) 65536)")?;
    q.start(end, "(+ s2 (div s1 16777216))")?;
    q.fail(exact, "(distinct s3 len0)")?;
    q.fail(range, "(or (> s2 s3) (> s3 len0))")?;
    view(q, src, 0, "s2", "s3")?;
    begin(base, "")?;
    let (tag, mut choices) = bin(scalar, "&&")?;
    q.check(tag, "(= (mod s1 256) 10)")?;
    for name in ["U64", "U8", "I32"] {
        let (rest, last) = bin(choices, "||")?;
        eq(last, 4, name)?;
        choices = rest
    }
    eq(choices, 4, "Bool")?;
    emit(q, yes, 5, &[Byte(34), Field(4), Byte(34)])?;
    let [Branch(hash, action, other)] = no.as_slice() else {
        return Err(bad());
    };
    let (kind, valid) = bin(hash, "&&")?;
    q.check(kind, "(= (mod s1 256) 34)")?;
    let Expr::Shared(call) = valid else {
        return Err(bad());
    };
    pinned(call, "lower_hex_key()")?;
    require(other.is_empty() && matches!(call.arguments.as_slice(), [Arg::Shared(B(4))]))?;
    emit(
        q,
        action,
        5,
        &[Text(r#"{"constant_hash":""#), Field(4), Text("\"}")],
    )
}
pub(super) fn enumeration(q: &mut Proof, p: &Program, strict: bool) -> Result<()> {
    q.variables(16, &[]);
    let [prefix @ .., base, start, count, Count(6, N(_, 17), 1, ops), empty, close] =
        p.operations.as_slice()
    else {
        return Err(bad());
    };
    require(matches!(p.result, R(4)) && prefix.len() == 6)?;
    guards(prefix)?;
    if strict {
        accept::enumeration(q, prefix)?;
    }
    field(q, &prefix[1], 0, "0")?;
    view(q, &prefix[5], 0, "s2", "len0")?;
    begin(
        base,
        r#"{"copy_policy":"copyable","kind":"enum","variants":["#,
    )?;
    q.start(start, "0")?;
    q.start(count, "0")?;
    let [done, limit, read, tag, offset, Set(5, next), bounds, variant, read_name, name_tag, n, m, range, name, valid, comma, _, _, _, payload, finish] =
        ops.as_slice()
    else {
        return Err(bad());
    };
    q.check(stop(done)?, "(>= s5 len3)")?;
    q.fail(limit, "(= s6 16)")?;
    field(q, read, 3, "s5")?;
    q.fail(tag, "(distinct (mod s7 256) 18)")?;
    q.start(offset, "(mod (div s7 256) 65536)")?;
    q.check(next, "(+ s8 (div s7 16777216))")?;
    q.fail(bounds, "(or (> s8 s5) (> s5 len3))")?;
    view(q, variant, 3, "s8", "s5")?;
    field(q, read_name, 9, "0")?;
    q.fail(name_tag, "(distinct (mod s10 256) 10)")?;
    q.start(n, "(mod (div s10 256) 65536)")?;
    q.start(m, "(+ s11 (div s10 16777216))")?;
    q.fail(range, "(or (> s11 s12) (> s12 len9))")?;
    view(q, name, 9, "s11", "s12")?;
    let Expr::Not(e) = reject(valid)? else {
        return Err(bad());
    };
    let Expr::Shared(call) = &**e else {
        return Err(bad());
    };
    pinned(call, "identifier_bytes()")?;
    require(matches!(
        call.arguments.as_slice(),
        [Arg::Shared(B(13)), Arg::Value(N(Bool, 1))]
    ))?;
    let comma = when(q, comma, "(distinct s6 0)")?;
    emit(q, comma, 4, &[Byte(44)])?;
    emit(
        q,
        &ops[16..19],
        4,
        &[Text(r#"{"name":""#), Field(13), Text(r#"","payload":["#)],
    )?;
    let [parse, at, size, bound, allowed, Branch(signed, i, u)] =
        when(q, payload, "(distinct s12 len9)")?
    else {
        return Err(bad());
    };
    field(q, parse, 9, "s12")?;
    q.start(at, "(mod (div s14 256) 65536)")?;
    q.fail(size,"(or (distinct (mod s14 256) 18) (distinct (div s14 16777216) 1) (distinct (+ s15 1) len9))")?;
    q.fail(bound, "(>= s15 len9)")?;
    q.fail(
        allowed,
        "(and (distinct (at9 s15) 5) (distinct (at9 s15) 9))",
    )?;
    q.check(signed, "(= (at9 s15) 5)")?;
    emit(q, i, 4, &[Text("\"I64\"")])?;
    emit(q, u, 4, &[Text("\"U64\"")])?;
    q.fail(empty, "(= s6 0)")?;
    for op in [finish, close] {
        emit(q, std::slice::from_ref(op), 4, &[Text("]}")])?
    }
    Ok(())
}
pub(super) fn constant(q: &mut Proof, p: &Program, strict: bool) -> Result<()> {
    q.variables(17, &[2]);
    let o = &p.operations;
    require(o.len() == 33 && matches!(p.result, R(16)))?;
    guards(&o[..14])?;
    if strict {
        accept::constant(q, o)?;
    }
    for (i, n) in [(1, 1), (9, 2)] {
        let Let(false, Expr::Shared(c)) = &o[i] else {
            return Err(bad());
        };
        pinned(c, FIELD)?;
        require(matches!(c.arguments.as_slice(),[Arg::Shared(B(1)),Arg::Value(N(_,v))] if *v==n))?;
    }
    q.start(&o[2], "(div s3 4294967296)")?;
    q.start(&o[3], "(+ s4 (mod s3 4294967296))")?;
    view(q, &o[5], 0, "s4", "s5")?;
    q.start(&o[10], "(div s8 4294967296)")?;
    q.start(&o[11], "(+ s9 (mod s8 4294967296))")?;
    view(q, &o[13], 0, "s9", "s10")?;
    begin(&o[14], "")?;
    let Branch(c, y, n) = &o[15] else {
        return Err(bad());
    };
    q.check(c, "s2")?;
    for (ops, name) in [
        (y, if strict { CHECK_ENUM } else { ENUM }),
        (n, "literal_record_json()"),
    ] {
        let [Replace(12, call)] = ops.as_slice() else {
            return Err(bad());
        };
        pinned(call, name)?;
        require(matches!(call.arguments.as_slice(), [Arg::Shared(B(11))]))?;
    }
    guards(&o[16..17])?;
    view(q, &o[17], 0, "2", "66")?;
    begin(&o[18], "[\"")?;
    emit(
        q,
        &o[19..23],
        14,
        &[Field(6), Text("\","), Field(12), Byte(93)],
    )?;
    begin(&o[23], "llmlang-constant/v1\0")?;
    emit(q, &o[24..25], 15, &[Field(14)])?;
    let Expr::Not(x) = reject(&o[25])? else {
        return Err(bad());
    };
    let Expr::Shared(call) = &**x else {
        return Err(bad());
    };
    pinned(call, HEX)?;
    require(matches!(
        call.arguments.as_slice(),
        [Arg::Shared(B(13)), Arg::Shared(B(15))]
    ))?;
    begin(&o[26], r#"{"canonical_declaration":"#)?;
    emit(
        q,
        &o[27..],
        16,
        &[
            Field(12),
            Text(r#","constant_hash":""#),
            Field(13),
            Text(r#"","name":""#),
            Field(6),
            Text("\"}"),
        ],
    )
}
pub(super) fn structure(q: &mut Proof, p: &Program, strict: bool) -> Result<()> {
    q.variables(21, &[9, 14]);
    let [zero, o @ ..] = p.operations.as_slice() else {
        return Err(bad());
    };
    q.fail(zero, "(= len0 0)")?;
    require(o.len() == 37 && matches!(p.result, R(15)))?;
    guards(&o[..7])?;
    if strict {
        accept::structure(q, o)?;
    }
    view(q, &o[5], 0, "s3", "s4")?;
    begin(&o[7], "[")?;
    begin(&o[8], "[")?;
    q.start(&o[9], "0")?;
    q.start(&o[10], "false")?;
    let Count(8, N(_, 33), 1, a) = &o[11] else {
        return Err(bad());
    };
    require(a.len() == 28)?;
    field(q, &a[0], 0, "s4")?;
    q.check(stop(&a[1])?, "(distinct (mod s10 256) 18)")?;
    q.fail(&a[2], "(= s8 32)")?;
    guards(&a[3..21])?;
    typed(&a[18], TOKEN)?;
    let comma = when(q, &a[21], "(distinct s8 0)")?;
    require(comma.len() == 2)?;
    emit(q, &comma[..1], 6, &[Byte(44)])?;
    emit(q, &comma[1..], 7, &[Byte(44)])?;
    emit(
        q,
        &a[22..27],
        6,
        &[
            Text(r#"{"name":""#),
            Field(16),
            Text(r#"","type":"#),
            Field(19),
            Byte(125),
        ],
    )?;
    emit(q, &a[27..], 7, &[Field(19)])?;
    q.fail(&o[12], "(= s8 0)")?;
    emit(q, &o[13..14], 6, &[Byte(93)])?;
    emit(q, &o[14..15], 7, &[Byte(93)])?;
    guards(&o[15..25])?;
    eq(init(&o[23])?, 13, "forbidden")?;
    begin(&o[25], "{")?;
    let (last, prior) = when(q, &o[26], "s14")?.split_last().ok_or_else(bad)?;
    guards(prior)?;
    emit(
        q,
        std::slice::from_ref(last),
        15,
        &[Text(r#""cleanup":"dispose","#)],
    )?;
    q.fail(&o[27], "(distinct s4 len0)")?;
    emit(
        q,
        &o[28..35],
        15,
        &[
            Text(r#""copy_policy":""#),
            Field(13),
            Text(r#"","fields":"#),
            Field(6),
            Text(r#","name":""#),
            Field(5),
            Text(r#"","parents":[]"#),
        ],
    )?;
    let resource = when(q, &o[35], "s14")?;
    emit(
        q,
        resource,
        15,
        &[Text(
            r#","resource":{"field":"fd","profile":"linux_file_descriptor"}"#,
        )],
    )?;
    emit(q, &o[36..], 15, &[Byte(125)])
}
pub(super) fn types(q: &mut Proof, p: &Program, strict: bool) -> Result<()> {
    q.variables(13, &[1]);
    let o = &p.operations;
    require(o.len() == 25 && matches!(p.result, R(11)))?;
    guards(&o[..7])?;
    if strict {
        accept::types(q, o)?;
    }
    view(q, &o[1], 0, "2", "66")?;
    view(q, &o[2], 0, "68", "132")?;
    let a = when(q, &o[7], "s1")?;
    require(a.len() == 19 && matches!(a[18], Return(R(10))))?;
    guards(&a[..4])?;
    typed(&a[2], if strict { CHECK_STRUCTURE } else { STRUCTURE })?;
    begin(&a[4], "[\"")?;
    emit(q, &a[5..9], 8, &[Field(3), Text("\","), Field(7), Byte(93)])?;
    guards(&a[9..11])?;
    begin(&a[11], r#"{"canonical_declaration":"#)?;
    emit(
        q,
        &a[12..18],
        10,
        &[
            Field(7),
            Text(r#","struct_impl_hash":""#),
            Field(2),
            Text(r#"","type_hash":""#),
            Field(3),
            Text("\"}"),
        ],
    )?;
    guards(&o[8..11])?;
    begin(&o[11], "[")?;
    q.start(&o[12], "0")?;
    let Count(9, N(_, 33), 1, ops) = &o[13] else {
        return Err(bad());
    };
    require(ops.len() == 10)?;
    q.check(stop(&ops[0])?, "(>= s7 len0)")?;
    guards(&ops[1..8])?;
    field(q, &ops[1], 0, "s7")?;
    q.fail(&ops[2], "(or (distinct (mod s10 256) 42) (= s9 32))")?;
    typed(&ops[6], TOKEN)?;
    let comma = when(q, &ops[8], "(distinct s9 0)")?;
    emit(q, comma, 8, &[Byte(44)])?;
    emit(q, &ops[9..], 8, &[Field(12)])?;
    q.fail(&o[14], "(= s9 0)")?;
    emit(q, &o[15..16], 8, &[Byte(93)])?;
    guards(&o[16..18])?;
    begin(&o[18], r#"{"aggregate_kind":"struct","identity_hash":""#)?;
    emit(
        q,
        &o[19..],
        11,
        &[
            Field(3),
            Text(r#"","ordered_member_types":"#),
            Field(8),
            Text(r#","type_hash":""#),
            Field(2),
            Text("\"}"),
        ],
    )
}
pub(super) fn rule(q: &mut Proof, p: &Program, strict: bool) -> Result<()> {
    q.variables(17, &[8, 9]);
    let o = &p.operations;
    require(o.len() == 32 && matches!(p.result, R(12)))?;
    guards(&o[..15])?;
    if strict {
        accept::rule(q, o)?;
    }
    view(q, &o[1], 0, "2", "66")?;
    view(q, &o[2], 0, "68", "132")?;
    eq(init(&o[11])?, 7, "error_guard")?;
    eq(init(&o[12])?, 7, "error_declaration")?;
    begin(&o[15], "{")?;
    let (label, prefix) = when(q, &o[16], "(or s8 s9)")?
        .split_last()
        .ok_or_else(bad)?;
    guards(prefix)?;
    emit(
        q,
        std::slice::from_ref(label),
        11,
        &[Text(r#""error_label":"ArithmeticOverflow","#)],
    )?;
    emit(
        q,
        &o[17..20],
        11,
        &[Text(r#""kind":""#), Field(7), Byte(34)],
    )?;
    let pred = when(q, &o[20], "(not s9)")?;
    require(pred.len() == 14)?;
    guards(&pred[..10])?;
    emit(q, &pred[10..11], 11, &[Text(r#","predicate":"#)])?;
    guards(&pred[11..12])?;
    guards(&pred[13..])?;
    let Replace(11, c) = &pred[12] else {
        return Err(bad());
    };
    pinned(c, "json_string_bytes()")?;
    require(
        matches!(c.arguments.as_slice(),[Arg::Shared(S(14,a,b)),Arg::Shared(B(11))] if matches!(**a,R(16))&&matches!(**b,Expr::Length(14))),
    )?;
    q.fail(&o[21], "(distinct s10 len0)")?;
    emit(q, &o[22..23], 11, &[Byte(125)])?;
    guards(&o[23..24])?;
    begin(&o[24], r#"{"contract_hash":""#)?;
    emit(q, &o[25..27], 12, &[Field(1), Text("\",")])?;
    q.fail(&o[27], "(< len11 2)")?;
    let Extend(12, S(11, l, r)) = &o[28] else {
        return Err(bad());
    };
    q.check(l, "1")?;
    q.check(r, "(- len11 1)")?;
    emit(
        q,
        &o[29..],
        12,
        &[Text(r#","rule_hash":""#), Field(2), Text("\"}")],
    )
}
