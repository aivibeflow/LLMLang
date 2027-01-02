//! Inductive checks for a bounded count and a successful cursor. Counter
//! identities come from the return and loop expressions. A change to any
//! return, write to the counter, or loop stride must reestablish the VC.
use super::*;

fn bad() -> crate::Error {
    invalid("unsupported count or cursor proof")
}

fn safe(ops: &[Op], id: usize, cursor: bool) -> Result<()> {
    for op in ops {
        match op {
            Op::Return(Expr::Read(i)) if cursor && *i == id => (),
            Op::ExitIf(_, Expr::Number(Word::Usize, 0)) => (),
            Op::ExitIf(..) | Op::Return(..) | Op::ReturnCopyIf(..) => return Err(bad()),
            Op::Set(i, _) if *i == id => return Err(bad()),
            Op::Count(i, _, _, nested) => {
                if *i == id {
                    return Err(bad());
                }
                safe(nested, id, cursor)?;
            }
            Op::Branch(_, a, b) => {
                safe(a, id, cursor)?;
                safe(b, id, cursor)?
            }
            _ => (),
        }
    }
    Ok(())
}

pub(super) fn cursor(p: &Program) -> Result<String> {
    let [Op::Let(_, Expr::Number(Word::Usize, 0)), Op::Count(id, Expr::Number(Word::Usize, limit), 1, ops)] =
        p.operations.as_slice()
    else {
        return Err(bad());
    };
    if *id != 1 || !matches!(p.result, Expr::Number(Word::Usize, 0)) {
        return Err(bad());
    }
    let Some(Op::ExitIf(Expr::Binary(op, x, y), Expr::Number(Word::Usize, 0))) = ops.first() else {
        return Err(bad());
    };
    if op != ">=" || !matches!(**x,Expr::Read(i) if i==*id) || !matches!(**y, Expr::Length(0)) {
        return Err(bad());
    }
    safe(ops, *id, true)?;
    Ok(format!("(and (<= 0 cursor) (< cursor {limit}) (< cursor n0) (not (and (<= cursor 128) (< cursor n0))))"))
}

// The local count starts at zero and changes only at the guarded
// increment. All early returns are sentinel zero. On normal completion
// the returned one-based count fits the caller's entry capacity.
pub(super) fn entries(p: &Program) -> Result<String> {
    let Expr::Binary(add, c, one) = &p.result else {
        return Err(bad());
    };
    let Expr::Read(id) = **c else {
        return Err(bad());
    };
    if add != "+" || !matches!(**one, Expr::Number(Word::Usize, 1)) {
        return Err(bad());
    }
    let mut next = p.record.as_ref().ok_or_else(bad)?.parameters.len();
    let mut initialized = false;
    let mut divisor = None;
    for op in &p.operations {
        match op {
            Op::Let(_, e) => {
                if next == id {
                    initialized = matches!(e, Expr::Number(Word::Usize, 0))
                }
                next += 1;
            }
            Op::ExitIf(_, Expr::Number(Word::Usize, 0)) => (),
            Op::Count(i, _, _, ops) if *i != id && initialized && divisor.is_none() => {
                for (j, step) in ops.iter().enumerate() {
                    if matches!(step,Op::Set(i,_) if *i==id) {
                        if divisor.is_some() || j == 0 {
                            return Err(bad());
                        }
                        let Op::ExitIf(Expr::Binary(ge, a, b), Expr::Number(Word::Usize, 0)) =
                            &ops[j - 1]
                        else {
                            return Err(bad());
                        };
                        let Expr::Binary(div, len, width) = &**b else {
                            return Err(bad());
                        };
                        let Expr::Number(Word::Usize, width) = **width else {
                            return Err(bad());
                        };
                        if width == 0
                            || ge != ">="
                            || div != "/"
                            || !matches!(**a,Expr::Read(i) if i==id)
                            || !matches!(**len, Expr::Length(1))
                        {
                            return Err(bad());
                        }
                        let Op::Set(_, Expr::Binary(plus, v, inc)) = step else {
                            return Err(bad());
                        };
                        if plus != "+"
                            || !matches!(**v,Expr::Read(i) if i==id)
                            || !matches!(**inc, Expr::Number(Word::Usize, 1))
                        {
                            return Err(bad());
                        }
                        divisor = Some(width);
                    } else {
                        safe(std::slice::from_ref(step), id, false)?;
                    }
                }
            }
            _ => return Err(bad()),
        }
    }
    let width = divisor.ok_or_else(bad)?;
    Ok(format!("(or (> 0 (div n1 41)) (and (<= 0 cursor (div n1 41)) (< cursor (div n1 {width})) (> (+ cursor 1) (div n1 41))))"))
}
