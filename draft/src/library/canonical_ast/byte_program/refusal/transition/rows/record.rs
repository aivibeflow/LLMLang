//! Canonical material from little-endian locations. A row lists the
//! source field of each property in output order. omit_key suppresses
//! field zero, without leaving a leading or doubled comma.
use super::*;
const ROWS:&[(&str,&str)]=&[
 ("(= s1 1)","4arch 1canonical_body 3function_signature_hash 0impl_hash 5os 2provided_contract_hash"),
 ("(= s1 2)","1function_signature_content 0function_signature_hash"),
 ("(= s1 3)","2binding_hash 1version 0version_hash"),
 ("(= s1 4)","0interface_hash 1name 2public_contract_hash"),
 ("(= s1 5)","3arch 2impl_hash 1interface_hash 4os 0version_hash"),
 ("(and (= s1 8) s6)","1name 2struct_impl_hash 0version_hash"),
 ("(= s1 8)","3arch 1name 4os 2struct_impl_hash 0version_hash"),
 ("(or (= s1 7) (= s1 16))","0contract_hash 2kind 3predicate 1rule_hash"),
 ("(and (= s1 17) s5)","2caller_impl_hash 1kind 0obligation_hash 3public_contract_hash 4verification_context_hash"),
 ("(and (or (= s1 14) (= s1 17)) s4)","2caller_impl_hash 1kind 0obligation_hash 3verification_context_hash"),
 ("(or (= s1 14) (= s1 17))","3callee_impl_hash 2caller_impl_hash 4caller_required_contract_hash 1kind 0obligation_hash 5verification_context_hash"),
 ("(and (= s1 18) s7)","5certificate 4checked_at 1obligation_hash 0run_id 2status 3toolchain_digest"),
 ("(or (= s1 15) (= s1 18))","4checked_at 1obligation_hash 0run_id 2status 3toolchain_digest"),
 ("true","0contract_hash 1contract_kind")
];
fn schema(q: &mut Proof, o: &[Op]) -> Result<()> {
    let mut fields = vec![];
    let mut labels = String::new();
    let mut offsets = vec![0];
    for ((predicate, columns), op) in ROWS.iter().zip(o[11..25].iter().rev()) {
        let [Set(11, b), Set(12, n)] = when(q, op, predicate)? else {
            return Err(bad());
        };
        q.check(b, &fields.len().to_string())?;
        q.check(n, &columns.split_whitespace().count().to_string())?;
        for pair in columns.split_whitespace() {
            fields.push(pair.as_bytes()[0] - b'0');
            labels.push_str(&pair[1..]);
            offsets.push(labels.len())
        }
    }
    require(aggregate::array(&o[6])? == fields && aggregate::array(&o[8])? == labels.as_bytes())?;
    let Array(false, actual) = &o[7] else {
        return Err(bad());
    };
    require(actual.len() == offsets.len())?;
    for (value, expected) in actual.iter().zip(offsets) {
        q.check(value, &expected.to_string())?
    }
    Ok(())
}
fn special(q: &mut Proof, ops: &[Op], name: &str) -> Result<()> {
    let [Replace(15, c), ExitIf(test, R(15))] = ops else {
        return Err(bad());
    };
    pinned(c, name)?;
    require(
        matches!(c.arguments.as_slice(),[Arg::Shared(S(0,a,b)),Arg::Shared(B(15))] if matches!(**a,R(23))&&matches!(**b,R(26))),
    )?;
    q.check(test, "(= len15 0)")
}
fn string(q: &mut Proof, ops: &[Op]) -> Result<()> {
    let [Push(15, l), Count(23, R(26), 1, body), Push(15, r)] = ops else {
        return Err(bad());
    };
    q.check(l, "34")?;
    q.check(r, "34")?;
    require(body.len() == 11)?;
    q.fail(&body[0], "(>= s23 len0)")?;
    q.start(&body[1], "(at0 s23)")?;
    for (op, (n, text)) in body[2..9].iter().zip([
        (8, r"\b"),
        (9, r"\t"),
        (10, r"\n"),
        (12, r"\f"),
        (13, r"\r"),
        (34, r#"\""#),
        (92, r"\\"),
    ]) {
        let a = when(q, op, &format!("(= s27 {n})"))?;
        emit(q, a, 15, &[Text(text)])?
    }
    let [Array(false, escape), Extend(15, B(28))] = when(
        q,
        &body[9],
        "(and (<= s27 31) (not (or (= s27 8) (= s27 9) (= s27 10) (= s27 12) (= s27 13))))",
    )?
    else {
        return Err(bad());
    };
    require(escape.len() == 6)?;
    for (v, e) in escape.iter().zip([
        "92",
        "117",
        "48",
        "48",
        "(at14 (div s27 16))",
        "(at14 (mod s27 16))",
    ]) {
        q.check(v, e)?
    }
    let [Push(15, value)] = when(
        q,
        &body[10],
        "(and (> s27 31) (distinct s27 34) (distinct s27 92))",
    )?
    else {
        return Err(bad());
    };
    q.check(value, "s27")
}
fn word(q: &mut Proof, v: &Expr, id: usize, at: usize) -> Result<()> {
    let (prev, shift) = bin(v, "|")?;
    let (byte, n) = bin(shift, "<<")?;
    q.check(prev, &format!("s{id}"))?;
    q.check(byte, &format!("(at2 s{at})"))?;
    q.check(n, "(* s25 8)")
}
fn item(q: &mut Proof, body: &[Op]) -> Result<()> {
    let [cap, pos, valid, index, include] = body else {
        return Err(bad());
    };
    q.fail(cap, "(>= s11 len8)")?;
    q.start(pos, "(+ s11 s16)")?;
    q.fail(valid, "(>= s18 len8)")?;
    q.start(index, "(at8 s18)")?;
    let [comma, Set(17, seen), Push(15, quote), begin_key, finish, check, Extend(15, S(10, l, r)), colon, base, a, b, c, Count(25, N(_, 4), 1, read), range, end, bounds, Branch(certificate, y, no)] =
        when(q, include, "(or (not s3) (distinct s19 0))")?
    else {
        return Err(bad());
    };
    let sep = when(q, comma, "s17")?;
    emit(q, sep, 15, &[Byte(44)])?;
    q.check(seen, "true")?;
    q.check(quote, "34")?;
    q.start(begin_key, "(at9 s18)")?;
    q.start(finish, "(at9 (+ s18 1))")?;
    q.fail(check, "(or (> s20 s21) (> s21 len10))")?;
    q.check(l, "s20")?;
    q.check(r, "s21")?;
    emit(q, std::slice::from_ref(colon), 15, &[Text("\":")])?;
    q.start(base, "(* s19 8)")?;
    for op in [a, b, c] {
        q.start(op, "0")?
    }
    let [low, high, room, Set(23, x), Set(24, z)] = read.as_slice() else {
        return Err(bad());
    };
    q.start(low, "(+ s22 s25)")?;
    q.start(high, "(+ s22 4 s25)")?;
    q.fail(room, "(or (>= s26 len2) (>= s27 len2))")?;
    word(q, x, 23, 26)?;
    word(q, z, 24, 27)?;
    q.fail(range, "(or (> s23 4294967295) (> s24 4294967295))")?;
    q.start(end, "(+ s23 s24)")?;
    q.fail(bounds, "(or (> s23 s26) (> s26 len0))")?;
    q.check(certificate, "(and (= s1 18) (= s19 5))")?;
    special(q, y, PAYLOAD)?;
    let [Branch(boundary, n, other)] = no.as_slice() else {
        return Err(bad());
    };
    q.check(boundary, "(and (= s1 16) (= s19 3))")?;
    special(q, n, aggregate::BOUNDARY)?;
    string(q, other)
}
pub(in super::super) fn render(q: &mut Proof, p: &Program, strict: bool) -> Result<()> {
    q.variables(29, &[3, 4, 5, 6, 7, 17]);
    let o = &p.operations;
    require(o.len() == 34 && matches!(p.result, R(15)))?;
    guards(&o[..6])?;
    if strict {
        validation::mode(q, o)?;
        q.fail(&o[2], "(and (= s1 8) (< len2 29))")?;
        q.fail(&o[3], "(and (= s1 18) (< len2 47))")?;
    }
    q.start(&o[4], "(and (>= len2 29) (= (at2 28) 0))")?;
    q.start(&o[5],"(and (= s1 18) (>= len2 47) (or (distinct (at2 44) 0) (distinct (at2 45) 0) (distinct (at2 46) 0)))")?;
    schema(q, o)?;
    q.start(&o[9], "0")?;
    q.start(&o[10], "0")?;
    q.fail(&o[25], "(or (= s12 0) (> s12 6) (>= s11 59))")?;
    q.start(&o[26], "s12")?;
    require(aggregate::array(&o[27])? == b"0123456789abcdef")?;
    begin(&o[28], "{")?;
    q.start(&o[29], "0")?;
    q.start(&o[30], "false")?;
    let Count(16, R(13), 1, body) = &o[31] else {
        return Err(bad());
    };
    item(q, body)?;
    let suffix = when(q, &o[32], "(= s1 6)")?;
    emit(
        q,
        suffix,
        15,
        &[Text(r#","review_records":[],"user_request_texts":[]"#)],
    )?;
    emit(q, &o[33..], 15, &[Byte(125)])
}
