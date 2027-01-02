//! Exact guard and callee obligations for aggregate recognition. These
//! supplement the output grammar with the conditions under which each
//! field is consumed. No unknown guard is treated as a successful read.
use super::*;

fn not_call<'a>(v: &'a Expr, rule: &str) -> Result<&'a [Arg]> {
    let Expr::Not(e) = v else { return Err(bad()) };
    let Expr::Shared(c) = &**e else {
        return Err(bad());
    };
    pinned(c, rule)?;
    Ok(&c.arguments)
}
fn prefix(q: &mut Proof, v: &Expr, src: usize, a: &str, b: &str, s: &[u8]) -> Result<()> {
    let Expr::CompareBytes(false, S(i, l, r), L(text)) = v else {
        return Err(bad());
    };
    require(*i == src && text == s)?;
    q.check(l, a)?;
    q.check(r, b)
}
fn empty(q: &mut Proof, op: &Op, id: usize) -> Result<()> {
    let ExitIf(test, R(i)) = op else {
        return Err(bad());
    };
    require(*i == id)?;
    q.check(test, &format!("(= len{i} 0)"))
}
fn bounds(q: &mut Proof, op: &Op, input: usize, a: usize, b: usize) -> Result<()> {
    q.fail(op, &format!("(or (> s{a} s{b}) (> s{b} len{input}))"))
}
// Each successful wire transition consumes the exact tag followed by
// the full span returned by wire_field(), without gaps or overlaps.
fn span(q: &mut Proof, ops: &[Op], input: usize, word: usize, to: usize) -> Result<()> {
    let [offset, advance, cap] = ops else {
        return Err(bad());
    };
    let start = word + 1;
    q.start(offset, &format!("(mod (div s{word} 256) 65536)"))?;
    let e = match advance {
        Set(i, e) if *i == to => e,
        Let(_, e) if to == word + 2 => e,
        _ => return Err(bad()),
    };
    q.check(e, &format!("(+ s{start} (div s{word} 16777216))"))?;
    bounds(q, cap, input, start, to)
}
fn head(q: &mut Proof, ops: &[Op], word: usize, to: usize, at: &str, tag: u8) -> Result<()> {
    let [read, kind, _, _, _, v] = ops else {
        return Err(bad());
    };
    field(q, read, 0, at)?;
    q.fail(kind, &format!("(distinct (mod s{word} 256) {tag})"))?;
    span(q, &ops[2..5], 0, word, to)?;
    view(q, v, 0, &format!("s{}", word + 1), &format!("s{to}"))
}
fn header(q: &mut Proof, op: &Op) -> Result<()> {
    q.fail(op,"(not (and (<= 132 len0 8192) (= (at0 0) 18) (= (at0 1) 64) (= (at0 66) 26) (= (at0 67) 64)))")
}
pub(super) fn enumeration(q: &mut Proof, o: &[Op]) -> Result<()> {
    q.fail(&o[0], "(> len0 2048)")?;
    q.start(&o[2], "(mod (div s1 256) 65536)")?;
    q.fail(
        &o[3],
        "(or (distinct (mod s1 256) 18) (distinct (+ s2 (div s1 16777216)) len0))",
    )?;
    q.fail(&o[4], "(> s2 len0)")
}
pub(super) fn constant(q: &mut Proof, o: &[Op]) -> Result<()> {
    q.fail(&o[0], "(or (< len0 66) (< len1 24))")?;
    bounds(q, &o[4], 0, 4, 5)?;
    let record = crate::canonical_ast::seed_catalog::records_prefix()?;
    let platform = crate::canonical_ast::seed_catalog::platform_prefix()?;
    q.start(&o[6], &format!("(ite s2 {} {})", record.len(), platform.len()))?;
    q.fail(&o[7], "(>= s7 len6)")?;
    let (names, valid) = bin(reject(&o[8])?, "||")?;
    let (std, sys) = bin(names, "||")?;
    for (test, mode, name) in [(std, "s2", record), (sys, "(not s2)", platform)] {
        let (flag, neq) = bin(test, "&&")?;
        q.check(flag, mode)?;
        prefix(q, neq, 6, "0", "s7", name.as_bytes())?;
    }
    let [Arg::Shared(S(6, a, b)), Arg::Value(R(2))] = not_call(valid, "identifier_bytes()")? else {
        return Err(bad());
    };
    q.check(a, "s7")?;
    q.check(b, "len6")?;
    bounds(q, &o[12], 0, 9, 10)?;
    empty(q, &o[16], 12)
}

pub(super) fn types(q: &mut Proof, o: &[Op]) -> Result<()> {
    header(q, &o[0])?;
    let (a, b) = bin(reject(&o[3])?, "||")?;
    for (v, id) in [(a, 2), (b, 3)] {
        require(matches!(not_call(v,"lower_hex_key()")?,[Arg::Shared(B(i))] if *i==id))?
    }
    field(q, &o[4], 0, "132")?;
    q.start(&o[5], "(mod (div s4 256) 65536)")?;
    q.start(&o[6], "(+ s5 (div s4 16777216))")?;
    let Branch(_, y, _) = &o[7] else {
        return Err(bad());
    };
    q.fail(&y[0], "(or (distinct (mod s4 256) 42) (distinct s6 len0))")?;
    bounds(q, &y[1], 0, 5, 6)?;
    let Own(false, c) = &y[2] else {
        return Err(bad());
    };
    require(
        matches!(c.arguments.as_slice(),[Arg::Shared(S(0,a,b)),Arg::Shared(B(3))] if matches!(**a,R(5))&&matches!(**b,R(6))),
    )?;
    empty(q, &y[3], 7)?;
    let Own(false, decl) = &y[9] else {
        return Err(bad());
    };
    pinned(decl, PRINT)?;
    require(
        matches!(decl.arguments.as_slice(),[Arg::Shared(L(key)),Arg::Shared(B(8))] if key==b"llmlang-structure-declaration/v1"),
    )?;
    require(matches!(
        reject(&y[10])?,
        Expr::CompareBytes(false, B(9), B(2))
    ))?;
    bounds(q, &o[8], 0, 5, 6)?;
    let (tag, name) = bin(reject(&o[9])?, "||")?;
    q.check(tag, "(distinct (mod s4 256) 34)")?;
    prefix(q, name, 0, "s5", "s6", b"struct")?;
    q.start(&o[10], "s6")?;
    let Count(_, _, _, a) = &o[13] else {
        return Err(bad());
    };
    span(q, &a[3..6], 0, 10, 7)?;
    let Own(false, c) = &a[6] else {
        return Err(bad());
    };
    require(
        matches!(c.arguments.as_slice(),[Arg::Shared(S(0,l,r))] if matches!(**l,R(11))&&matches!(**r,R(7))),
    )?;
    empty(q, &a[7], 12)?;
    let Own(false, c) = &o[16] else {
        return Err(bad());
    };
    pinned(c, SHAPE)?;
    require(matches!(
        c.arguments.as_slice(),
        [Arg::Shared(B(8)), Arg::Shared(B(2))]
    ))?;
    require(matches!(
        reject(&o[17])?,
        Expr::CompareBytes(false, B(10), B(3))
    ))
}
pub(super) fn rule(q: &mut Proof, o: &[Op]) -> Result<()> {
    header(q, &o[0])?;
    q.start(&o[3], "0")?;
    let Count(3, N(_, 64), 1, scan) = &o[4] else {
        return Err(bad());
    };
    let [a, b, guard] = scan.as_slice() else {
        return Err(bad());
    };
    q.start(a, "(at1 s3)")?;
    q.start(b, "(at2 s3)")?;
    q.fail(
        guard,
        "(not (and (or (<= 48 s4 57) (<= 97 s4 102)) (or (<= 48 s5 57) (<= 97 s5 102))))",
    )?;
    head(q, &o[5..11], 4, 6, "132", 34)?;
    let (other, name) = bin(reject(&o[13])?, "&&")?;
    q.check(other, "(and (not s8) (not s9))")?;
    require(matches!(name,Expr::CompareBytes(false,B(7),L(s)) if s==b"ensures"))?;
    q.start(&o[14], "s6")?;
    for (index, tag, count) in [(16, 42, 8), (20, 50, 14)] {
        let Branch(_, ops, _) = &o[index] else {
            return Err(bad());
        };
        require(ops.len() == count)?;
        head(q, &ops[..6], 12, 10, "s10", tag)?;
        if index == 16 {
            require(
                matches!(reject(&ops[6])?,Expr::CompareBytes(false,B(14),L(s)) if s==b"ArithmeticOverflow"),
            )?;
        } else {
            field(q, &ops[6], 14, "0")?;
            q.fail(
                &ops[7],
                "(or (distinct (mod s15 256) 18) (= (div s15 16777216) 0))",
            )?;
            q.start(&ops[8], "(mod (div s15 256) 65536)")?;
            q.fail(&ops[9], "(distinct (+ s16 (div s15 16777216)) len14)")?;
            q.fail(&ops[11], "(> s16 len14)")?;
            empty(q, &ops[13], 11)?;
        }
    }
    require(
        matches!(not_call(reject(&o[23])?,MATERIAL)?,[Arg::Shared(L(domain)),Arg::Shared(B(11)),Arg::Shared(B(2))] if domain==b"llmlang-server-rule-v1"),
    )
}

// The field loop accumulates a list of names and type tokens, and
// remembers whether a qualifying descriptor has already been seen.
pub(super) fn structure(q: &mut Proof, o: &[Op]) -> Result<()> {
    head(q, &o[..6], 2, 4, "0", 10)?;
    let (ns, valid) = bin(reject(&o[6])?, "||")?;
    let (length, key) = bin(ns, "||")?;
    let namespace = crate::canonical_ast::seed_catalog::records_prefix()?;
    let width = namespace.len().to_string();
    q.check(length, &format!("(<= len5 {width})"))?;
    prefix(q, key, 5, "0", &width, namespace.as_bytes())?;
    let [Arg::Shared(S(5, l, r)), Arg::Value(N(Bool, 1))] = not_call(valid, "identifier_bytes()")?
    else {
        return Err(bad());
    };
    q.check(l, &width)?;
    q.check(r, "len5")?;
    let Count(_, _, _, a) = &o[11] else {
        return Err(bad());
    };
    require(a.len() == 28)?;
    span(q, &a[3..6], 0, 10, 4)?;
    view(q, &a[6], 0, "s11", "s4")?;
    field(q, &a[7], 12, "0")?;
    q.fail(&a[8], "(distinct (mod s13 256) 10)")?;
    // Slot 14 is local to this loop here and reused as a Boolean later.
    let mut local = Proof::default();
    span(&mut local, &a[9..12], 12, 13, 15)?;
    view(&mut local, &a[12], 12, "s14", "s15")?;
    q.decl.push_str("(declare-const fieldStart Int)\n");
    q.errors
        .extend(local.errors.iter().map(|e| e.replace("s14", "fieldStart")));
    require(matches!(
        not_call(reject(&a[13])?, "identifier_bytes()")?,
        [Arg::Shared(B(16)), Arg::Value(N(Bool, 1))]
    ))?;
    field(q, &a[14], 12, "s15")?;
    q.start(&a[15], "(mod (div s17 256) 65536)")?;
    q.fail(
        &a[16],
        "(or (distinct (mod s17 256) 18) (distinct (+ s18 (div s17 16777216)) len12))",
    )?;
    q.fail(&a[17], "(> s18 len12)")?;
    let Own(false, c) = &a[18] else {
        return Err(bad());
    };
    require(
        matches!(c.arguments.as_slice(),[Arg::Shared(S(12,l,r))] if matches!(**l,R(18))&&matches!(**r,Expr::Length(12))),
    )?;
    empty(q, &a[19], 19)?;
    let Branch(fd, yes, no) = &a[20] else {
        return Err(bad());
    };
    let (label, ty) = bin(fd, "&&")?;
    eq(label, 16, "fd")?;
    eq(ty, 19, "\"I32\"")?;
    require(matches!(yes.as_slice(), [Set(9, N(Bool, 1))]) && no.is_empty())?;
    let Own(false, c) = &o[15] else {
        return Err(bad());
    };
    pinned(c, SHAPE)?;
    require(matches!(
        c.arguments.as_slice(),
        [Arg::Shared(B(7)), Arg::Shared(B(1))]
    ))?;
    empty(q, &o[16], 10)?;
    head(q, &o[17..23], 11, 4, "s4", 34)?;
    let (copy, invalid) = bin(reject(&o[24])?, "&&")?;
    q.check(copy, "(not s14)")?;
    require(matches!(invalid,Expr::CompareBytes(false,B(13),L(s)) if s==b"copyable"))?;
    let Branch(_, ops, _) = &o[26] else {
        return Err(bad());
    };
    require(ops.len() == 11)?;
    for (i, word) in [(0, 16), (5, 18)] {
        field(q, &ops[i], 0, "s4")?;
        span(q, &ops[i + 1..i + 4], 0, word, 4)?;
    }
    let (first, missing) = bin(reject(&ops[4])?, "||")?;
    q.check(missing, "(not s9)")?;
    let (tag, dispose) = bin(first, "||")?;
    q.check(tag, "(distinct (mod s16 256) 50)")?;
    prefix(q, dispose, 0, "s17", "s4", b"dispose")?;
    let (tag, resource) = bin(reject(&ops[9])?, "||")?;
    q.check(tag, "(distinct (mod s18 256) 58)")?;
    prefix(
        q,
        resource,
        0,
        "s19",
        "s4",
        b"\n\x02fd\x12\x15linux_file_descriptor",
    )
}
