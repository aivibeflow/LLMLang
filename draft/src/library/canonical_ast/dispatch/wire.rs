//! Structural checks for the anonymous postorder encoding. The named
//! re-projection additionally enforces lexical scope, moves and aliases.
use super::*;

pub(super) fn check(program: &Program) -> Result<()> {
    let mut stack: Vec<&Step> = Vec::new();
    let mut slots = if program.launch {
        vec![Arguments]
    } else {
        vec![Size, Bytes, Bytes, Bytes, Bytes, Bytes, Bytes, Bytes]
    };
    for (index, step @ Step(start, result, op)) in program.steps.iter().enumerate() {
        let split = stack.partition_point(|s| s.0 < *start);
        let children = &stack[split..];
        if children.first().is_some_and(|s| s.0 != *start) || children.is_empty() && *start != index
        {
            return Err(bad());
        }
        let args = children.iter().map(|s| s.1).collect::<Vec<_>>();
        let ty = *result;
        let valid = match op {
            Op::Slot(id) => args.is_empty() && slots.get(*id) == Some(result),
            Op::FileLoan(id) => args.is_empty() && ty == File && slots.get(*id) == Some(&File),
            Op::Local(id, _) if args.len() == 1 && ty == Unit && *id == slots.len() => {
                slots.push(args[0]);
                true
            }
            Op::Number(n) => {
                args.is_empty()
                    && match ty {
                        Flag => *n <= 1,
                        Byte => *n <= 255,
                        Small => u32::try_from(*n).is_ok(),
                        Status => i32::try_from(*n).is_ok(),
                        Wide | Size => true,
                        _ => false,
                    }
            }
            Op::Literal(_) => args.is_empty() && ty == Bytes,
            Op::Zeroes(_) => args.is_empty() && ty == Buffer,
            Op::Options => args.is_empty() && ty == Options,
            Op::List(n) => {
                *n > 0
                    && *n <= 128
                    && args.len() == *n
                    && args
                        .iter()
                        .all(|a| matches!((ty, a), (Strings, Bytes) | (Bytes, Byte)))
            }
            Op::Length => {
                matches!(
                    args.as_slice(),
                    [Bytes | Vector | Buffer | Strings | Arguments]
                ) && ty == Size
            }
            Op::At => matches!(
                (args.as_slice(), ty),
                ([Bytes | Vector | Buffer, Size], Byte) | ([Arguments | Strings, Size], Bytes)
            ),
            Op::Window(m, l, h) => {
                args.len() == 1 + usize::from(*l) + usize::from(*h)
                    && args[1..].iter().all(|a| *a == Size)
                    && if *m {
                        ty == Buffer && args[0] == Buffer
                    } else {
                        ty == Bytes && args[0].sequence()
                    }
            }
            Op::Store(id) => args == [Byte, Size] && slots.get(*id) == Some(&Buffer) && ty == Unit,
            Op::Assign(id, add) => {
                args.len() == 1
                    && slots.get(*id) == args.first()
                    && ty == Unit
                    && (!add || args[0].number())
            }
            Op::Cast => args.len() == 1 && args[0].number() && ty.number(),
            Op::Unary => args == [Flag] && ty == Flag,
            Op::Binary(s) => {
                args.len() == 2
                    && args[0] == args[1]
                    && match s.as_str() {
                        "==" | "!=" => {
                            ty == Flag && (args[0].number() || matches!(args[0], Bytes | Flag))
                        }
                        "&&" | "||" => ty == Flag && args[0] == Flag,
                        "<" | ">" | "<=" | ">=" => ty == Flag && args[0].number(),
                        "+" | "-" | "*" | "/" | "%" | ">>" | "<<" | "&" | "|" => {
                            ty.number() && ty == args[0]
                        }
                        _ => false,
                    }
            }
            Op::Break | Op::Continue => args.is_empty() && ty == Never,
            Op::Return => args == [Status] && ty == Never,
            Op::Loop => matches!(args.as_slice(), [Unit | Never]) && matches!(ty, Unit | Never),
            Op::While => matches!(args.as_slice(), [Flag, Unit | Never]) && ty == Unit,
            Op::Branch => {
                matches!(args.as_slice(), [Flag, _] | [Flag, _, _])
                    && args[1..].iter().all(|t| *t == ty || *t == Never)
            }
            Op::Match => {
                children.len() > 1
                    && children[1..]
                        .iter()
                        .all(|s| matches!(s.2, Op::Arm(_)) && (s.1 == ty || s.1 == Never))
            }
            Op::Arm(tag) => !tag.is_empty() && (args == [ty] || args.is_empty() && ty == File),
            Op::Block => {
                args.last().copied().unwrap_or(Unit) == ty
                    && args.iter().rev().skip(1).all(|a| *a == Unit)
            }
            Op::Import(name) => {
                !program.launch
                    && match name.as_str() {
                        "stdlib.io.open" => args == [Bytes, Options] && ty == Acquisition,
                        "stdlib.io.stdin" | "stdlib.io.stdout" => {
                            args.is_empty() && ty == Acquisition
                        }
                        "stdlib.io.read" => args == [File, Buffer] && ty == Read,
                        "stdlib.io.write_all" => args == [File, Bytes] && ty == Write,
                        "stdlib.to_vec" => args == [Bytes] && ty == Vector,
                        "stdlib.push_value" => args == [Vector, Byte] && ty == Unit,
                        "stdlib.extend_from_slice" => args == [Vector, Bytes] && ty == Unit,
                        _ => false,
                    }
            }
            Op::Direct(pin) => program.direct.iter().any(|r| {
                let ScalarReference::RecordDirect {
                    reference,
                    signature,
                } = r
                else {
                    return false;
                };
                reference.impl_hash == *pin
                    && Ty::of(&signature.result).ok() == Some(ty)
                    && signature.parameters.len() == args.len()
                    && signature
                        .parameters
                        .iter()
                        .zip(&args)
                        .all(|(p, a)| Ty::of(p).ok() == Some(*a))
            }),
            _ => false,
        };
        if !valid {
            return Err(invalid(format!(
                "invalid stream subtree {op:?} {args:?} -> {ty:?}"
            )));
        }
        if ty == Read {
            slots.push(Size)
        }
        stack.truncate(split);
        stack.push(step)
    }
    if stack.len() != 1 {
        return Err(bad());
    }
    Ok(())
}
