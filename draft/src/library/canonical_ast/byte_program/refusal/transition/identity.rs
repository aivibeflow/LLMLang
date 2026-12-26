//! Exact material passed to each digest comparison and the two
//! distinct metadata encodings. Never infer collision resistance.
use super::*;
use std::collections::BTreeMap;
pub(super) fn check(q: &mut Proof, p: &Program, rule: &str) -> Result<()> {
    q.variables(16, &[]);
    let Expr::Shared(call) = &p.result else {
        return Err(bad());
    };
    pinned(call, if rule == HEX { COMPARE } else { HEX })?;
    match rule {
        HEX => {
            let [size, Repeat(true, N(U8, 0), 32), start, Count(3, N(Usize, 64), 1, ops)] =
                p.operations.as_slice()
            else {
                return Err(bad());
            };
            require(matches!(
                call.arguments.as_slice(),
                [Arg::Shared(Bytes::Buffer(1)), Arg::Shared(Bytes::Buffer(2))]
            ))?;
            q.fail(size, "(distinct len0 64)")?;
            q.start(start, "0")?;
            let [byte, guard, nibble, Branch(even, y, n)] = ops.as_slice() else {
                return Err(bad());
            };
            q.start(byte, "(at0 s3)")?;
            let valid = "(or (<= 48 s4 57) (<= 97 s4 102))";
            q.fail(guard, &format!("(not {valid})"))?;
            q.invariant(&format!(
                "(=> {valid} (= {} (ite (< s4 97) (- s4 48) (- s4 87))))",
                term(init(nibble)?)?
            ));
            q.check(even, "(= (mod s3 2) 0)")?;
            let ([Store(2, a, hi)], [Store(2, b, lo)]) = (y.as_slice(), n.as_slice()) else {
                return Err(bad());
            };
            let (value, count) = bin(hi, "<<")?;
            let (old, digit) = bin(lo, "|")?;
            require(matches!((value, digit), (R(5), R(5))))?;
            q.check(count, "4")?;
            q.check(old, "(at2 (div s3 2))")?;
            q.check(a, "(div s3 2)")?;
            q.check(b, "(div s3 2)")
        }
        MATERIAL => {
            let [guard, Own(false, bytes)] = p.operations.as_slice() else {
                return Err(bad());
            };
            pinned(bytes, "spg_content_bytes(arg0, arg1)")?;
            require(
                matches!(
                    bytes.arguments.as_slice(),
                    [Arg::Shared(Bytes::Buffer(0)), Arg::Shared(Bytes::Buffer(1))]
                ) && matches!(
                    call.arguments.as_slice(),
                    [Arg::Shared(Bytes::Buffer(2)), Arg::Shared(Bytes::Buffer(3))]
                ),
            )?;
            q.fail(guard, "(distinct len2 64)")
        }
        SIGNATURE => {
            let [guard, CloneBytes(Bytes::Literal(prefix)), Extend(2, Bytes::Buffer(1))] =
                p.operations.as_slice()
            else {
                return Err(bad());
            };
            let expected = format!(
                "llmlang-function-signature/v2\0{}\0sha256:{}\0",
                crate::CALLABLE_EFFECTS_LANGUAGE_VERSION,
                crate::language_component_registry_digest()
            );
            require(
                prefix == expected.as_bytes()
                    && matches!(
                        call.arguments.as_slice(),
                        [Arg::Shared(Bytes::Buffer(0)), Arg::Shared(Bytes::Buffer(2))]
                    ),
            )?;
            q.fail(guard, "(distinct len0 64)")
        }
        RUN => {
            let [guard, CloneBytes(Bytes::Literal(label)), first, Count(3, N(Usize, 5), 1, body), Push(2, end)] =
                p.operations.as_slice()
            else {
                return Err(bad());
            };
            require(
                label == b"[\"llmlang-verification-run/v2\""
                    && matches!(call.arguments.as_slice(),[Arg::Shared(Bytes::Slice(0,a,b)),Arg::Shared(Bytes::Buffer(2))] if matches!((&**a,&**b),(N(Usize,2),N(Usize,66)))),
            )?;
            q.fail(guard, "(< len0 66)")?;
            q.start(first, "1")?;
            q.check(end, "93")?;
            let [Let(_, Expr::Shared(field)), a, b, Extend(2, Bytes::Literal(comma)), stop, bounds, Extend(2, Bytes::Slice(0, l, r)), Push(2, quote)] =
                body.as_slice()
            else {
                return Err(bad());
            };
            pinned(field, FIELD)?;
            require(
                matches!(field.arguments.as_slice(),[Arg::Shared(Bytes::Buffer(1)),Arg::Value(Expr::Cast(U8,x))] if matches!(**x,R(3)))
                    && comma == b",\""
                    && matches!((&**l, &**r), (R(5), R(7))),
            )?;
            q.start(a, "(div s4 4294967296)")?;
            q.start(b, "(mod s4 4294967296)")?;
            q.start(stop, "(+ s5 s6)")?;
            q.fail(bounds, "(not (<= s5 s7 len0))")?;
            q.check(quote, "34")
        }
        _ => Err(bad()),
    }
}
pub(super) fn compare(q: &mut Proof, p: &Program) -> Result<()> {
    let [Repeat(true, N(U8, 0), size)] = p.operations.as_slice() else {
        return Err(bad());
    };
    let (ok, equal) = bin(&p.result, "&&")?;
    let Expr::Invoke(call) = ok else {
        return Err(bad());
    };
    require(
        guarantees(&call.reference.required_contract_hash, HASH)
            && call.input == 0
            && call.output == 2
            && matches!(equal, Expr::EqualBytes(2, 1)),
    )?;
    // The explicit conjunction tests all 32 produced bytes and the
    // producer status, so no failed invocation can yield a match.
    q.invariant(&format!("(= {size} 32)"));
    Ok(())
}
fn variants(v: &Expr, tails: &mut BTreeMap<u64, Vec<u8>>) -> Result<()> {
    if let Ok((a, b)) = bin(v, "||") {
        variants(a, tails)?;
        return variants(b, tails);
    }
    let (c, data) = bin(v, "&&")?;
    let (R(1), N(U8, id)) = bin(c, "==")? else {
        return Err(bad());
    };
    let Expr::CompareBytes(true, Bytes::Buffer(4), Bytes::Literal(bytes)) = data else {
        return Err(bad());
    };
    require(tails.insert(*id, bytes.clone()).is_none())
}
pub(super) fn profile(q: &mut Proof, p: &Program) -> Result<()> {
    let [Array(false, prefix), start, guard, View(Bytes::Slice(0, l, r))] = p.operations.as_slice()
    else {
        return Err(bad());
    };
    let header=format!("{{\"profile\":\"llmlang.spg.tables.v15\",\"language_version\":\"{}\",\"language_component_registry_digest\":\"{}\",\"dependencies\":",crate::CALLABLE_EFFECTS_LANGUAGE_VERSION,crate::language_component_registry_digest());
    require(
        prefix.len() == header.len()
            && prefix
                .iter()
                .zip(header.bytes())
                .all(|(x, c)| matches!(x,N(U8,b) if *b==u64::from(c))),
    )?;
    let (size, wrong) = bin(reject(guard)?, "||")?;
    require(
        matches!(wrong,Expr::CompareBytes(false,Bytes::Slice(0,a,b),Bytes::Buffer(2)) if matches!((&**a,&**b),(N(Usize,0),R(3))))
            && matches!((&**l, &**r), (R(3), Expr::Length(0))),
    )?;
    q.variables(4, &[]);
    q.start(start, "len2")?;
    q.check(size, "(< len0 s3)")?;
    let mut actual = BTreeMap::new();
    variants(&p.result, &mut actual)?;
    let profiles = [
        json!({"builtin":"0.4.32","stdlib":"0.9.41"}),
        json!({}),
        json!({"builtin":"0.4.32"}),
        json!({"builtin":"0.4.32","syscalls":"39"}),
        json!({"builtin":"0.4.32","stdlib":"0.9.42"}),
    ];
    require(
        actual.len() == profiles.len()
            && profiles.iter().enumerate().all(|(i, deps)| {
                actual.get(&(i as u64)) == Some(&format!("{deps}}}\n").into_bytes())
            }),
    )
}
pub(super) fn catalog(q: &mut Proof, p: &Program) -> Result<()> {
    let [CloneBytes(Bytes::Literal(a)), Extend(2, Bytes::Buffer(1)), Extend(2, Bytes::Literal(b)), cursor, index, quoted, end, len, Count(4, R(7), 1, scan)] =
        p.operations.as_slice()
    else {
        return Err(bad());
    };
    // Fixed protocol metadata, independent of the root snapshot parameter.
    let first=br#"{"profile":"llmlang.stage0.linux-x86_64.v1","package":{"path":"bootstrap_scalar","snapshot_id":""#;
    let dependencies = [
        (
            "builtin",
            "d0526cf34cc93eb289651b5201d37f7a698bf0cbbdc7f10014e7a1631d66ca1f",
        ),
        (
            "syscalls",
            "01727a36a17aa09cb464d3bcbc3f294534c9966636f925fd4c6d581420c01661",
        ),
        (
            "stdlib",
            "8055227a67e51e68cc31ea0679da42cea4d8a70a96dee7938c583da9506f4c1c",
        ),
    ]
    .map(|(path, id)| json!({"path":path,"snapshot_id":id}));
    let tail = format!("\"}},\"dependencies\":{}}}", json!(dependencies));
    require(a == first && b == tail.as_bytes())?;
    q.variables(9, &[5, 6]);
    for (op, value) in [
        (cursor, "0"),
        (index, "0"),
        (quoted, "false"),
        (end, "false"),
        (len, "len0"),
    ] {
        q.start(op, value)?
    }
    let [byte, Branch(keep, body, no)] = scan.as_slice() else {
        return Err(bad());
    };
    let [mismatch, Branch(quote, flip, rest), Set(6, token), Set(3, next)] = body.as_slice() else {
        return Err(bad());
    };
    let [Set(5, toggle)] = flip.as_slice() else {
        return Err(bad());
    };
    require(no.is_empty() && rest.is_empty())?;
    q.start(byte, "(at0 s4)")?;
    q.check(
        keep,
        "(or s5 (not (or (= s8 32) (= s8 9) (= s8 10) (= s8 13))))",
    )?;
    q.fail(mismatch, "(not (and (< s3 len2) (= s8 (at2 s3))))")?;
    q.check(quote, "(= s8 34)")?;
    q.check(toggle, "(not s5)")?;
    q.check(token, "(not s5)")?;
    q.check(next, "(+ 1 s3)")?;
    q.check(&p.result, "(and s6 (= s3 len2))")
}
