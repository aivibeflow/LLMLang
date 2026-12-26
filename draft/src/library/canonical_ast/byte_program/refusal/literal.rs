//! Canonical protobuf scalar literal -> complete JSON object.
//! Check a loop transition for arbitrary legal cursor, accumulator and
//! next byte. Prefix validity, packed low bits and output order are the
//! induction invariants. No digest or external byte transformer is assumed.
use super::*;

fn bad() -> crate::Error {
    invalid("unsupported literal record proof")
}
fn require(v: bool) -> Result<()> {
    if v {
        Ok(())
    } else {
        Err(bad())
    }
}
fn reject(op: &Op) -> Result<String> {
    let Op::ReturnCopyIf(c, Bytes::Literal(b)) = op else {
        return Err(bad());
    };
    require(b.is_empty())?;
    term(c)
}
fn term(e: &Expr) -> Result<String> {
    Ok(match e {
        Expr::Number(Word::Bool, n) => (*n != 0).to_string(),
        Expr::Number(_, n) => n.to_string(),
        Expr::Read(i) => format!("x{i}"),
        Expr::Index(0, i) if matches!(**i, Expr::Number(Word::Usize, 0..=4)) => {
            format!("b{}", term(i)?)
        }
        Expr::Index(7, i) if matches!(**i, Expr::Read(10)) => "digit".into(),
        Expr::Cast(Word::Usize | Word::U64, v) => term(v)?,
        Expr::Cast(Word::U8, v) => format!("(mod {} 256)", term(v)?),
        Expr::Not(c) => format!("(not {})", term(c)?),
        Expr::Select(c, t, f) => format!("(ite {} {} {})", term(c)?, term(t)?, term(f)?),
        Expr::Binary(op, a, b) => {
            let (l, r) = (term(a)?, term(b)?);
            let op = match op.as_str() {
                "&&" => "and",
                "||" => "or",
                "==" => "=",
                "!=" => "distinct",
                "+" | "-" | "<" | "<=" | ">" | ">=" => op.as_str(),
                "/" if r == "10" => "div",
                "%" if r == "10" => "mod",
                "&" if r == "1" || r == "127" => return Ok(format!("(mod {l} (+ {r} 1))")),
                ">>" if r == "1" => return Ok(format!("(div {l} 2)")),
                _ => return Err(bad()),
            };
            format!("({op} {l} {r})")
        }
        _ => return Err(bad()),
    })
}
fn binary<'a>(v: &'a Expr, operator: &str) -> Result<(&'a Expr, &'a Expr)> {
    let Expr::Binary(op, l, r) = v else {
        return Err(bad());
    };
    require(op == operator)?;
    Ok((l, r))
}
// At position i, scalar occupies only bits [0,7*(i-5)). Appending a
// masked group by OR is addition because the bit ranges are disjoint.
// The highest possible bit is 34. The final bound is tested separately.
fn group(body: &[Op]) -> Result<(String, String, String)> {
    let [Op::Let(_, Expr::Index(0, index)), guard, Op::Set(3, update)] = body else {
        return Err(bad());
    };
    require(matches!(**index, Expr::Read(4)))?;
    let (acc, shift) = binary(update, "|")?;
    let (value, amount) = binary(shift, "<<")?;
    let (position, width) = binary(amount, "*")?;
    require(
        matches!(acc, Expr::Read(3))
            && matches!(value, Expr::Cast(Word::U64, _))
            && term(position)? == "(- x4 5)"
            && term(width)? == "7",
    )?;
    Ok((
        reject(guard)?,
        term(value)?,
        format!("(* {} {})", term(position)?, term(width)?),
    ))
}
fn literal(op: &Op) -> Result<&[u8]> {
    let Op::Extend(5, Bytes::Literal(bytes)) = op else {
        return Err(bad());
    };
    Ok(bytes)
}
fn label(ops: &[Op]) -> Result<&[u8]> {
    let [op] = ops else { return Err(bad()) };
    literal(op)
}
pub(super) fn conditions(p: &Program) -> Result<String> {
    use Expr::{Number as N, Read as R};
    use Op::*;
    use Word::*;
    let [Let(_, Expr::Length(0)), head, Let(_, signed), kind, Let(true, N(U64, 0)), Let(true, N(Usize, 5)), Count(4, R(1), 1, groups), range, limit, CloneBytes(Bytes::Literal(prefix)), Branch(R(2), yes, no), separator, Let(true, initial), Branch(sign, minus, otherwise), Repeat(true, N(U8, 0), 20), Let(true, N(Usize, 0)), Count(8, N(Usize, 20), 1, fill), Let(true, N(Bool, 0)), Let(true, N(Usize, 0)), Count(10, N(Usize, 20), 1, print), suffix] =
        p.operations.as_slice()
    else {
        return Err(bad());
    };
    require(
        matches!(p.result, R(5))
            && otherwise.is_empty()
            && prefix == b"{\"kind\":\"literal\",\"type\":\""
            && label(yes)? == b"I32"
            && label(no)? == b"U16"
            && literal(separator)? == b"\",\"value\":\""
            && literal(suffix)? == b"\"}",
    )?;
    let [Push(5, N(U8, 45)), Set(6, increment)] = minus.as_slice() else {
        return Err(bad());
    };
    let [Store(7, address, digit), Set(6, divide)] = fill.as_slice() else {
        return Err(bad());
    };
    let [Branch(emit, write, skip)] = print.as_slice() else {
        return Err(bad());
    };
    let [Set(9, N(Bool, 1)), Push(5, Expr::Index(7, index))] = write.as_slice() else {
        return Err(bad());
    };
    require(matches!(**index, R(10)) && skip.is_empty())?;
    let (reject_group, low, width) = group(groups)?;
    let header = reject(head)?;
    let classify = term(signed)?;
    let unsupported = reject(kind)?;
    let bound = reject(range)?;
    let truncated = reject(limit)?;
    let seed = term(initial)?;
    let negative = term(sign)?;
    let inc = term(increment)?;
    let pos = term(address)?;
    let ascii = term(digit)?;
    let next = term(divide)?;
    let output = term(emit)?;
    // Quantify each transition independently. A valid varint consumes
    // exactly n-5 groups. A multi-byte encoding cannot end in a zero
    // group. Twenty division steps fill all slots, and printing skips
    // exactly the leading zeroes except the units position.
    Ok(format!("(declare-const x1 Int)
(declare-const b0 Int)(declare-const b1 Int)(declare-const b2 Int)
(declare-const b3 Int)(declare-const b4 Int)
(declare-const x2 Bool)(declare-const x3 Int)
(declare-const x4 Int)(declare-const x5 Int)
(declare-const x6 Int)(declare-const x8 Int)
(declare-const x9 Bool)(declare-const x10 Int)(declare-const digit Int)
(assert (and (>= x1 0) (<= 0 x3 34359738367) (<= 5 x4 9)
 (<= 0 x5 255) (<= 0 x6 2147483648) (<= 0 x8 19) (<= 0 x10 19) (<= 48 digit 57)))
(define-fun signed () Bool (and (= b3 4) (= b4 24)))
(define-fun unsigned () Bool (and (= b3 7) (= b4 32)))
(define-fun last () Bool (= x4 (- x1 1)))
(define-fun magnitude ((x6 Int)) Int (ite {negative} {inc} x6))
(assert (or
 (distinct (not {header}) (and (<= 6 x1 10) (= b0 10) (= (+ b1 2) x1) (= b2 8)))
 (distinct {classify} signed)
 (and (= x2 signed) (distinct (not {unsupported}) (or signed unsigned)))
 (and (<= 6 x1 10) (< x4 x1)
      (distinct (not {reject_group}) (ite last (and (< x5 128) (or (= x4 5) (> x5 0))) (>= x5 128))))
 (distinct {width} (- (* 7 x4) 35)) (distinct {low} (mod x5 128))
 (distinct (or {bound} {truncated}) (>= x3 (ite x2 4294967296 65536)))
 (and (< x3 (ite x2 4294967296 65536))
      (or (distinct {negative} (and x2 (= (mod x3 2) 1)))
          (distinct (magnitude {seed}) (ite x2 (div (+ x3 1) 2) x3))))
 (distinct {pos} (- 19 x8)) (distinct {ascii} (+ 48 (mod x6 10)))
 (distinct {next} (div x6 10))
 (distinct {output} (or x9 (> digit 48) (= x10 19)))))\n"))
}
