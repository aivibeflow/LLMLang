//! Cursor recognition and printable content identities. The loop
//! invariant for hex output is two lowercase digits per digest byte,
//! highest nibble first. Shape construction uses that same contract
//! for both domains, with independently assembled JSON envelopes.
use super::*;
use Bytes::{Buffer as B, Literal as L, Slice as S};
pub(super) fn cursor(q: &mut Proof, p: &Program) -> Result<()> {
    q.variables(3, &[]);
    let [zero, Count(1, limit, 1, body)] = p.operations.as_slice() else {
        return Err(bad());
    };
    q.start(zero, "0")?;
    q.check(limit, "129")?;
    let [short, current, Branch(quote, y, n), invalid] = body.as_slice() else {
        return Err(bad());
    };
    q.fail(short, "(>= s1 len0)")?;
    q.start(current, "(at0 s1)")?;
    q.check(quote, "(= s2 34)")?;
    let [reserved, Return(R(1))] = y.as_slice() else {
        return Err(bad());
    };
    require(n.is_empty())?;
    let (prior, two) = bin(reject(reserved)?, "||")?;
    let (empty, one) = bin(prior, "||")?;
    q.check(empty, "(= s1 0)")?;
    for (e, path) in [(one, "."), (two, "..")] {
        let Expr::CompareBytes(true, S(0, a, b), L(text)) = e else {
            return Err(bad());
        };
        require(text == path.as_bytes())?;
        q.check(a, "0")?;
        q.check(b, "s1")?;
    }
    q.fail(
        invalid,
        "(not (or (<= 97 s2 122) (<= 65 s2 90) (<= 48 s2 57) (= s2 45) (= s2 46) (= s2 95)))",
    )?;
    q.check(&p.result, "0")
}
fn digest(op: &Op, domain: &str, material: usize) -> Result<()> {
    let Own(false, c) = op else { return Err(bad()) };
    pinned(c, PRINT)?;
    require(
        matches!(c.arguments.as_slice(),[Arg::Shared(L(key)),Arg::Shared(B(i))] if key==domain.as_bytes() && *i==material),
    )
}
pub(super) fn render(q: &mut Proof, p: &Program, name: &str) -> Result<()> {
    q.variables(7, &[]);
    if name == SHAPE {
        let [CloneBytes(L(prefix)), Extend(2, B(0)), Push(2, close), shape, CloneBytes(L(open)), Extend(4, B(3)), Extend(4, L(separator)), Extend(4, B(0)), Push(4, last), ty, failure, check, len] =
            p.operations.as_slice()
        else {
            return Err(bad());
        };
        require(
            prefix == b"[\"struct\","
                && open == b"[\""
                && separator == b"\","
                && matches!(p.result, R(3)),
        )?;
        q.check(close, "93")?;
        q.check(last, "93")?;
        digest(shape, "llmlang-structure-shape/v1", 2)?;
        q.fail(failure, "(= len5 0)")?;
        digest(ty, "llmlang-structure-type/v2", 4)?;
        require(matches!(
            reject(check)?,
            Expr::CompareBytes(false, B(5), B(1))
        ))?;
        return q.fail(len, "(distinct len3 64)");
    }
    let [CloneBytes(B(0)), Extend(2, L(version)), Extend(2, B(1)), Repeat(true, N(U8, 0), 32), guard, alphabet, CloneBytes(L(empty)), start, Count(6, N(_, 32), 1, ops)] =
        p.operations.as_slice()
    else {
        return Err(bad());
    };
    require(version == b"\x002.5.8.1.1\0" && empty.is_empty() && matches!(p.result, R(5)))?;
    let Expr::Not(test) = reject(guard)? else {
        return Err(bad());
    };
    let Expr::Invoke(c) = &**test else {
        return Err(bad());
    };
    require(
        guarantees(&c.reference.required_contract_hash, HASH) && c.input == 2 && c.output == 3,
    )?;
    require(aggregate::array(alphabet)? == b"0123456789abcdef")?;
    q.start(start, "0")?;
    let [Push(5, Expr::Index(4, hi)), Push(5, Expr::Index(4, lo))] = ops.as_slice() else {
        return Err(bad());
    };
    q.check(hi, "(div (at3 s6) 16)")?;
    q.check(lo, "(mod (at3 s6) 16)")?;
    q.invariant("(=> (<= 0 (at3 s6) 255) (and (<= 0 (div (at3 s6) 16) 15) (= (at3 s6) (+ (* 16 (div (at3 s6) 16)) (mod (at3 s6) 16)))))");
    Ok(())
}
